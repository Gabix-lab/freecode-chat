//! A szolgáltatás válaszainak feldolgozása: beszélgetések, üzenetek,
//! projektek.

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::json::{is_blank, opt_bool, opt_long, opt_number, opt_str, opt_str_or, str_of};
use crate::live_stream::LiveTexts;
use crate::models::{ChatRow, SessionSummary, ToolRow};

/// A szolgáltatás beszélgetéslistájának feldolgozása.
pub fn parse_sessions(json: &Value) -> Vec<SessionSummary> {
    let mut result = Vec::new();
    let data = match json.get("data").and_then(|v| v.as_array()) {
        Some(a) => a,
        None => return result,
    };
    for s in data {
        if !s.is_object() {
            continue;
        }
        let time = s.get("time").cloned().unwrap_or(Value::Null);
        let busy = opt_long(&time, "busy", 0);
        let idle = opt_long(&time, "idle", 0);
        let dir = s
            .get("location")
            .map(|l| opt_str(l, "directory"))
            .unwrap_or_default();
        let model = s.get("model").cloned().unwrap_or(Value::Null);
        let title = {
            let t = opt_str(s, "title");
            if t.trim().is_empty() {
                "Névtelen beszélgetés".to_string()
            } else {
                t
            }
        };
        let updated = {
            let u = time.get("updated");
            if u.is_some() && !u.unwrap().is_null() {
                opt_long(&time, "updated", 0)
            } else {
                opt_long(&time, "created", 0)
            }
        };
        result.push(SessionSummary {
            id: opt_str(s, "id"),
            title,
            directory: dir,
            updated_at: updated,
            running: busy > idle,
            allow_all: is_allow_all(s.get("permissions")),
            agent: opt_str(s, "agent"),
            model_provider: opt_str(&model, "providerID"),
            model_id: opt_str(&model, "id"),
            project_id: opt_str(s, "projectID"),
        });
    }
    result
}

/// Igaz, ha a szabálylista gyakorlatilag mindent enged.
pub fn is_allow_all(permissions: Option<&Value>) -> bool {
    let rules: Vec<&Value> = match permissions {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(Value::Object(_)) => vec![permissions.unwrap()],
        _ => return false,
    };
    if rules.is_empty() {
        return false;
    }
    let mut has_wildcard_allow = false;
    for rule in rules {
        if !rule.is_object() {
            return false;
        }
        if opt_str(rule, "effect") != "allow" {
            return false;
        }
        let action = opt_str(rule, "action");
        let resource = opt_str(rule, "resource");
        if action == "*" && resource == "*" {
            has_wildcard_allow = true;
        }
    }
    has_wildcard_allow
}

/// A szolgáltatás üzenetlistáját emberi olvasásra szánt sorokká alakítja.
/// `newest_first` esetén a lista legújabb elöl van, ezért fordítva dolgozzuk
/// fel. `live_texts`: az éppen érkező válasz szövege üzenetazonosítónként és
/// blokkonként; ha egy üzenethez van élő szöveg, az szerepel a szerveren már
/// elmentett szöveg helyett.
pub fn parse_messages_from_list(
    items: &[Value],
    newest_first: bool,
    live_texts: Option<&LiveTexts>,
) -> Vec<ChatRow> {
    let mut rows: Vec<ChatRow> = Vec::new();
    let mut current: Option<(String, Vec<String>, Vec<ToolRow>)> = None;
    let mut seen_live: Vec<String> = Vec::new();

    let flush = |rows: &mut Vec<ChatRow>,
                 current: &mut Option<(String, Vec<String>, Vec<ToolRow>)>| {
        if let Some((key, texts, tools)) = current.take() {
            if !(texts.is_empty() && tools.is_empty()) {
                rows.push(ChatRow::Assistant { key, texts, tools });
            }
        }
    };

    let count = items.len();
    let indices: Vec<usize> = if newest_first {
        (0..count).rev().collect()
    } else {
        (0..count).collect()
    };
    for i in indices {
        let m = &items[i];
        match opt_str(m, "type").as_str() {
            "user" => {
                flush(&mut rows, &mut current);
                let text = opt_str(m, "text");
                if !is_blank(&text) {
                    rows.push(ChatRow::User {
                        key: opt_str(m, "id"),
                        text,
                    });
                }
            }
            "assistant" => {
                let id = opt_str(m, "id");
                if current.is_none() {
                    current = Some((id.clone(), Vec::new(), Vec::new()));
                }
                let entry = current.as_mut().unwrap();
                let live = live_texts.and_then(|lt| lt.get(&id));
                if live.is_some() && !seen_live.contains(&id) {
                    seen_live.push(id.clone());
                }
                if let Some(content) = m.get("content").and_then(|v| v.as_array()) {
                    for part in content {
                        if !part.is_object() {
                            continue;
                        }
                        match opt_str(part, "type").as_str() {
                            "text" => {
                                // Élő szöveg esetén a szerver régi szövege nem kell.
                                if live.is_none() {
                                    let t = opt_str(part, "text").trim().to_string();
                                    if !t.is_empty() {
                                        entry.1.push(t);
                                    }
                                }
                            }
                            "tool" => {
                                let state = part.get("state").cloned().unwrap_or(Value::Null);
                                let name = opt_str_or(part, "name", "tool");
                                entry.2.push(ToolRow {
                                    status: opt_str_or(&state, "status", ""),
                                    detail: tool_detail(&name, state.get("input")),
                                    name,
                                });
                            }
                            _ => {}
                        }
                    }
                }
                if let Some(blocks) = live {
                    for block in blocks.values() {
                        let t = block.trim().to_string();
                        if !t.is_empty() {
                            entry.1.push(t);
                        }
                    }
                }
            }
            "idle" => {
                flush(&mut rows, &mut current);
                if opt_str(m, "outcome") == "failed" {
                    let err = m
                        .get("error")
                        .map(|e| opt_str(e, "message"))
                        .unwrap_or_default();
                    rows.push(ChatRow::Notice {
                        key: opt_str(m, "id"),
                        text: if is_blank(&err) {
                            "A futás hibával állt le.".to_string()
                        } else {
                            err
                        },
                        is_error: true,
                    });
                }
            }
            "system" => {}
            _ => {}
        }
    }
    // Olyan élő válasz, amely még nem szerepel a szerver üzenetlistájában.
    if let Some(live_texts) = live_texts {
        for (id, blocks) in live_texts {
            if seen_live.contains(id) {
                continue;
            }
            let texts: Vec<String> = blocks
                .values()
                .map(|b| b.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
            if texts.is_empty() {
                continue;
            }
            flush(&mut rows, &mut current);
            rows.push(ChatRow::Assistant {
                key: id.clone(),
                texts,
                tools: Vec::new(),
            });
        }
    }
    flush(&mut rows, &mut current);
    rows
}

/// A JSON `data` tömbjéből álló üzenetlista feldolgozása.
pub fn parse_messages(json: &Value, newest_first: bool) -> Vec<ChatRow> {
    let items: Vec<Value> = json
        .get("data")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter(|x| x.is_object()).cloned().collect())
        .unwrap_or_default();
    parse_messages_from_list(&items, newest_first, None)
}

/// Az élő szöveget ráilleszti a nyers üzenetlistára (pl. gyorsítótárba
/// mentéskor): a már meglévő üzenet szövegrészeit lecseréli, a még nem
/// ismert üzenethez újat készít. A bemeneti listát nem módosítja.
pub fn apply_live(messages: &[Value], live: Option<&LiveTexts>) -> Vec<Value> {
    let live = match live {
        Some(l) if !l.is_empty() => l,
        _ => return messages.to_vec(),
    };
    let mut result: Vec<Value> = Vec::with_capacity(messages.len() + live.len());
    let mut seen: Vec<String> = Vec::new();
    for msg in messages {
        let id = opt_str(msg, "id");
        let blocks = live.get(&id);
        if blocks.is_none() || opt_str(msg, "type") != "assistant" {
            result.push(msg.clone());
            continue;
        }
        seen.push(id.clone());
        let mut content: Vec<Value> = Vec::new();
        for t in blocks.unwrap().values().map(|b| b.trim()).filter(|t| !t.is_empty()) {
            content.push(json!({ "type": "text", "text": t }));
        }
        if let Some(old) = msg.get("content").and_then(|v| v.as_array()) {
            for part in old {
                if opt_str(part, "type") == "text" {
                    continue;
                }
                content.push(part.clone());
            }
        }
        let mut copy = msg.clone();
        if let Value::Object(map) = &mut copy {
            map.insert("content".to_string(), Value::Array(content));
        }
        result.push(copy);
    }
    for (id, blocks) in live {
        if seen.contains(id) {
            continue;
        }
        let texts: Vec<&str> = blocks
            .values()
            .map(|b| b.trim())
            .filter(|t| !t.is_empty())
            .collect();
        if texts.is_empty() {
            continue;
        }
        let content: Vec<Value> = texts
            .iter()
            .map(|t| json!({ "type": "text", "text": t }))
            .collect();
        let mut msg = Map::new();
        msg.insert("id".to_string(), Value::String(id.clone()));
        msg.insert("type".to_string(), Value::String("assistant".to_string()));
        msg.insert(
            "time".to_string(),
            json!({ "created": crate::events::now_millis() }),
        );
        msg.insert("content".to_string(), Value::Array(content));
        result.push(Value::Object(msg));
    }
    result
}

/// A projektek gyökérmappái: azonosító -> útvonal. Ha a válasz hibás vagy
/// üres, üres térkép jön.
pub fn parse_project_roots(raw: &str) -> HashMap<String, String> {
    let mut result = HashMap::new();
    if let Ok(Value::Array(array)) = serde_json::from_str::<Value>(raw) {
        for project in array {
            if !project.is_object() {
                continue;
            }
            let id = opt_str(&project, "id").trim().to_string();
            let canonical = opt_str(&project, "canonical").trim().to_string();
            if !id.is_empty() && !canonical.is_empty() {
                result.insert(id, canonical);
            }
        }
    }
    result
}

/// Egy eszközhívás rövid részlete (parancs, fájlútvonal stb.).
pub fn tool_detail(name: &str, input: Option<&Value>) -> String {
    let input = match input {
        Some(v) if v.is_object() => v,
        _ => return String::new(),
    };
    let candidates: &[&str] = match name {
        "shell" | "bash" => &["command", "description"],
        "read" | "write" | "edit" => &["filePath", "path", "file"],
        "grep" => &["pattern"],
        "glob" | "list" => &["pattern", "path"],
        "webfetch" => &["url"],
        "task" => &["description"],
        _ => &[
            "filePath",
            "path",
            "command",
            "description",
            "pattern",
            "url",
            "query",
        ],
    };
    for key in candidates {
        let v = opt_str(input, key);
        let v = v.trim();
        if !v.is_empty() {
            let single_line = v.replace('\r', "").replace('\n', " ⏎ ");
            return if single_line.chars().count() > 90 {
                let cut: String = single_line.chars().take(90).collect();
                format!("{cut}…")
            } else {
                single_line
            };
        }
    }
    String::new()
}

/// Egy nyers üzenet szövegrészei (a szerveren tárolt állapot szerint).
pub fn stored_texts(msg: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(content) = msg.get("content").and_then(|v| v.as_array()) {
        for part in content {
            if opt_str(part, "type") == "text" {
                let t = opt_str(part, "text").trim().to_string();
                if !t.is_empty() {
                    out.push(t);
                }
            }
        }
    }
    out
}

/// Az ügynök és a modell átvétele a legutóbbi beszélgetésből új beszélgetéshez.
pub fn template_payload(template: Option<&SessionSummary>) -> Option<Value> {
    let t = template?;
    if t.agent.is_empty() && t.model_id.is_empty() {
        return None;
    }
    let mut obj = Map::new();
    if !t.agent.is_empty() {
        obj.insert("agent".to_string(), Value::String(t.agent.clone()));
    }
    if !t.model_id.is_empty() && !t.model_provider.is_empty() {
        obj.insert(
            "model".to_string(),
            json!({ "id": t.model_id, "providerID": t.model_provider }),
        );
    }
    Some(Value::Object(obj))
}

/// Egy üzenet `opt_number` segédfüggvénye (a modul belső használatához).
#[allow(dead_code)]
fn _unused_number(v: &Value, key: &str) -> Option<f64> {
    opt_number(v, key)
}

#[allow(dead_code)]
fn _unused_bool(v: &Value, key: &str) -> bool {
    opt_bool(v, key, false)
}

#[allow(dead_code)]
fn _unused_str_of(v: &Value) -> String {
    str_of(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_stream::BlockMap;
    use serde_json::json;

    fn assistant(id: &str, text: &str, tool: Option<&str>) -> Value {
        let mut content = Vec::new();
        if !text.is_empty() {
            content.push(json!({ "type": "text", "text": text }));
        }
        if let Some(t) = tool {
            content.push(json!({
                "type": "tool",
                "name": t,
                "state": { "status": "completed" }
            }));
        }
        json!({ "id": id, "type": "assistant", "content": content })
    }

    fn user(id: &str, text: &str) -> Value {
        json!({ "id": id, "type": "user", "text": text })
    }

    #[test]
    fn live_text_replaces_server_text_and_keeps_tool() {
        let raw = vec![user("u1", "Szia"), assistant("m1", "Régi részlet", Some("shell"))];
        let mut blocks = BlockMap::new();
        blocks.insert(0, "Most már teljes válasz.".to_string());
        let mut live = LiveTexts::new();
        live.insert("m1".to_string(), blocks);
        let rows = parse_messages_from_list(&raw, false, Some(&live));
        assert_eq!(2, rows.len());
        match &rows[1] {
            ChatRow::Assistant { texts, tools, .. } => {
                assert_eq!(vec!["Most már teljes válasz.".to_string()], *texts);
                assert_eq!(1, tools.len());
                assert_eq!("shell", tools[0].name);
            }
            other => panic!("unexpected row: {other:?}"),
        }
    }

    #[test]
    fn unseen_live_answer_is_appended() {
        let raw = vec![user("u1", "Szia")];
        let mut blocks = BlockMap::new();
        blocks.insert(0, "Éppen írom".to_string());
        let mut live = LiveTexts::new();
        live.insert("m-new".to_string(), blocks);
        let rows = parse_messages_from_list(&raw, false, Some(&live));
        assert_eq!(2, rows.len());
        match &rows[1] {
            ChatRow::Assistant { key, texts, .. } => {
                assert_eq!("m-new", key);
                assert_eq!(vec!["Éppen írom".to_string()], *texts);
            }
            other => panic!("unexpected row: {other:?}"),
        }
    }

    #[test]
    fn apply_live_patches_cached_messages() {
        let raw = vec![user("u1", "Szia"), assistant("m1", "", None)];
        let mut blocks = BlockMap::new();
        blocks.insert(0, "Kész válasz.".to_string());
        let mut live = LiveTexts::new();
        live.insert("m1".to_string(), blocks);
        let patched = apply_live(&raw, Some(&live));
        let rows = parse_messages_from_list(&patched, false, None);
        match &rows[1] {
            ChatRow::Assistant { texts, .. } => assert_eq!(vec!["Kész válasz.".to_string()], *texts),
            other => panic!("unexpected row: {other:?}"),
        }
    }

    #[test]
    fn allow_all_detection() {
        assert!(is_allow_all(Some(&json!([
            { "action": "*", "resource": "*", "effect": "allow" }
        ]))));
        assert!(is_allow_all(Some(&json!({ "action": "*", "resource": "*", "effect": "allow" }))));
        assert!(!is_allow_all(Some(&json!([]))));
        assert!(!is_allow_all(Some(&json!([
            { "action": "*", "resource": "*", "effect": "deny" }
        ]))));
        assert!(!is_allow_all(None));
    }

    #[test]
    fn sessions_and_project_roots_parse() {
        let body = json!({
            "data": [{
                "id": "s1",
                "title": "",
                "projectID": "p1",
                "agent": "build",
                "location": { "directory": "C:\\proj" },
                "time": { "created": 100, "updated": 200, "busy": 5, "idle": 3 },
                "model": { "id": "m", "providerID": "prov" },
                "permissions": [{ "action": "*", "resource": "*", "effect": "allow" }]
            }]
        });
        let sessions = parse_sessions(&body);
        assert_eq!(1, sessions.len());
        let s = &sessions[0];
        assert_eq!("Névtelen beszélgetés", s.title);
        assert_eq!(200, s.updated_at);
        assert!(s.running);
        assert!(s.allow_all);
        assert_eq!("build", s.agent);
        assert_eq!("prov", s.model_provider);
        assert_eq!("m", s.model_id);
        assert_eq!("p1", s.project_id);

        let roots = parse_project_roots(r#"[{"id":"p1","canonical":"C:\\proj"},{"id":"","canonical":"x"}]"#);
        assert_eq!(Some(&"C:\\proj".to_string()), roots.get("p1"));
        assert_eq!(1, roots.len());
    }

    #[test]
    fn failed_idle_becomes_notice() {
        let raw = vec![
            user("u1", "Szia"),
            assistant("a1", "Válasz", None),
            json!({ "id": "i1", "type": "idle", "outcome": "failed", "error": { "message": "Elszállt" } }),
        ];
        let rows = parse_messages_from_list(&raw, false, None);
        assert_eq!(3, rows.len());
        assert!(matches!(&rows[2], ChatRow::Notice { text, is_error: true, .. } if text == "Elszállt"));
    }
}
