//! A letöltött nyers üzenetekből megjeleníthető sorok építése.
//!
//! A JSON feldolgozása csak akkor fut, amikor a szerverről új üzenet érkezik
//! (`set_messages`). A tokenenként érkező élő szöveg illesztésekor (`rows`)
//! csak az érintett (általában az utolsó) buborékot építjük újra, a többi
//! sort változatlanul újrahasználjuk.

use serde_json::Value;

use crate::json::{is_blank, opt_str, opt_str_or};
use crate::live_stream::LiveTexts;
use crate::models::{ChatRow, ToolRow};
use crate::session_parser::tool_detail;

struct Part {
    id: String,
    texts: Vec<String>,
    tools: Vec<ToolRow>,
}

enum Segment {
    Simple(ChatRow),
    Assistant(Vec<Part>),
}

#[derive(Default)]
pub struct ChatRowBuilder {
    segments: Vec<Segment>,
    base_rows: Vec<Option<ChatRow>>,
}

impl ChatRowBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// A nyers üzenetlista feldolgozása. `newest_first` esetén legújabb elöl.
    pub fn set_messages(&mut self, items: &[Value], newest_first: bool) {
        let mut out: Vec<Segment> = Vec::new();
        let mut current: Option<Vec<Part>> = None;

        let flush = |out: &mut Vec<Segment>, current: &mut Option<Vec<Part>>| {
            if let Some(group) = current.take() {
                if group
                    .iter()
                    .any(|p| !p.texts.is_empty() || !p.tools.is_empty())
                {
                    out.push(Segment::Assistant(group));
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
                    flush(&mut out, &mut current);
                    let text = opt_str(m, "text");
                    if !is_blank(&text) {
                        out.push(Segment::Simple(ChatRow::User {
                            key: opt_str(m, "id"),
                            text,
                        }));
                    }
                }
                "assistant" => {
                    let id = opt_str(m, "id");
                    let group = current.get_or_insert_with(Vec::new);
                    let mut texts = Vec::new();
                    let mut tools = Vec::new();
                    if let Some(content) = m.get("content").and_then(|v| v.as_array()) {
                        for part in content {
                            if !part.is_object() {
                                continue;
                            }
                            match opt_str(part, "type").as_str() {
                                "text" => {
                                    let t = opt_str(part, "text").trim().to_string();
                                    if !t.is_empty() {
                                        texts.push(t);
                                    }
                                }
                                "tool" => {
                                    let state = part.get("state").cloned().unwrap_or(Value::Null);
                                    let name = opt_str_or(part, "name", "tool");
                                    tools.push(ToolRow {
                                        status: opt_str_or(&state, "status", ""),
                                        detail: tool_detail(&name, state.get("input")),
                                        name,
                                    });
                                }
                                _ => {}
                            }
                        }
                    }
                    group.push(Part { id, texts, tools });
                }
                "idle" => {
                    flush(&mut out, &mut current);
                    if opt_str(m, "outcome") == "failed" {
                        let err = m
                            .get("error")
                            .map(|e| opt_str(e, "message"))
                            .unwrap_or_default();
                        out.push(Segment::Simple(ChatRow::Notice {
                            key: opt_str(m, "id"),
                            text: if is_blank(&err) {
                                "A futás hibával állt le.".to_string()
                            } else {
                                err
                            },
                            is_error: true,
                        }));
                    }
                }
                "system" => {}
                _ => {}
            }
        }
        flush(&mut out, &mut current);

        self.base_rows = out
            .iter()
            .map(|segment| match segment {
                Segment::Simple(row) => Some(row.clone()),
                Segment::Assistant(parts) => build_assistant(parts, None),
            })
            .collect();
        self.segments = out;
    }

    /// A megjelenítendő sorok. Ha van élő (tokenenként érkező) szöveg, az
    /// érintett buborék a szerveren már elmentett régi szövege helyett az
    /// élőt kapja; a még nem mentett válasz a lista végére kerül.
    pub fn rows(&self, live_texts: Option<&LiveTexts>) -> Vec<ChatRow> {
        let live_texts = match live_texts {
            Some(l) if !l.is_empty() => l,
            _ => return self.base_rows.iter().filter_map(|r| r.clone()).collect(),
        };
        let mut out: Vec<ChatRow> = Vec::with_capacity(self.base_rows.len() + live_texts.len());
        let mut seen: Vec<String> = Vec::new();
        for (i, segment) in self.segments.iter().enumerate() {
            match segment {
                Segment::Assistant(parts) => {
                    let affected = parts.iter().any(|p| live_texts.contains_key(&p.id));
                    if affected {
                        for p in parts {
                            if live_texts.contains_key(&p.id) && !seen.contains(&p.id) {
                                seen.push(p.id.clone());
                            }
                        }
                        if let Some(row) = build_assistant(parts, Some(live_texts)) {
                            out.push(row);
                        }
                    } else if let Some(row) = &self.base_rows[i] {
                        out.push(row.clone());
                    }
                }
                Segment::Simple(_) => {
                    if let Some(row) = &self.base_rows[i] {
                        out.push(row.clone());
                    }
                }
            }
        }
        // Olyan élő válasz, amely még nem szerepel a szerver üzenetlistájában.
        for (id, blocks) in live_texts {
            if seen.contains(id) {
                continue;
            }
            let texts = live_texts_of(blocks);
            if texts.is_empty() {
                continue;
            }
            out.push(ChatRow::Assistant {
                key: id.clone(),
                texts,
                tools: Vec::new(),
            });
        }
        out
    }
}

fn build_assistant(parts: &[Part], live_texts: Option<&LiveTexts>) -> Option<ChatRow> {
    let mut texts = Vec::new();
    let mut tools = Vec::new();
    for part in parts {
        match live_texts.and_then(|lt| lt.get(&part.id)) {
            Some(live) => texts.extend(live_texts_of(live)),
            None => texts.extend(part.texts.iter().cloned()),
        }
        tools.extend(part.tools.iter().cloned());
    }
    if texts.is_empty() && tools.is_empty() {
        return None;
    }
    Some(ChatRow::Assistant {
        key: parts.first().map(|p| p.id.clone()).unwrap_or_default(),
        texts,
        tools,
    })
}

fn live_texts_of(blocks: &std::collections::BTreeMap<u32, String>) -> Vec<String> {
    blocks
        .values()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_stream::BlockMap;
    use crate::session_parser::parse_messages_from_list;
    use serde_json::json;

    fn user(id: &str, text: &str) -> Value {
        json!({ "id": id, "type": "user", "text": text })
    }

    fn assistant(id: &str, text: &str, tool: Option<&str>) -> Value {
        let mut content = Vec::new();
        if !text.is_empty() {
            content.push(json!({ "type": "text", "text": text }));
        }
        if let Some(t) = tool {
            content.push(json!({
                "type": "tool", "name": t,
                "state": { "status": "completed" }
            }));
        }
        json!({ "id": id, "type": "assistant", "content": content })
    }

    fn sample() -> Vec<Value> {
        vec![
            user("u1", "Szia"),
            assistant("a1", "Első válasz", Some("shell")),
            user("u2", "Még egy kérdés"),
            assistant("a2", "Második válasz", None),
            json!({ "id": "i1", "type": "idle", "outcome": "failed", "error": { "message": "Elszállt a futás" } }),
        ]
    }

    #[test]
    fn same_rows_as_server_parser_in_both_orders() {
        let raw = sample();
        let mut builder = ChatRowBuilder::new();
        builder.set_messages(&raw, false);
        assert_eq!(parse_messages_from_list(&raw, false, None), builder.rows(None));

        let rev: Vec<Value> = raw.iter().rev().cloned().collect();
        let mut builder = ChatRowBuilder::new();
        builder.set_messages(&rev, true);
        assert_eq!(parse_messages_from_list(&rev, true, None), builder.rows(None));
    }

    #[test]
    fn live_text_updates_only_affected_bubble() {
        let raw = sample();
        let mut builder = ChatRowBuilder::new();
        builder.set_messages(&raw, false);
        let mut blocks = BlockMap::new();
        blocks.insert(0, "Élő szöveg".to_string());
        let mut live = LiveTexts::new();
        live.insert("a2".to_string(), blocks);
        let rows = builder.rows(Some(&live));
        assert_eq!(rows[0], parse_messages_from_list(&raw, false, None)[0]);
        match &rows[3] {
            ChatRow::Assistant { texts, .. } => assert_eq!(vec!["Élő szöveg".to_string()], *texts),
            other => panic!("unexpected: {other:?}"),
        }
        assert!(matches!(rows.last().unwrap(), ChatRow::Notice { .. }));
    }

    #[test]
    fn empty_live_answer_shows_no_bubble() {
        let mut builder = ChatRowBuilder::new();
        builder.set_messages(&[user("u1", "Szia")], false);
        let mut blocks = BlockMap::new();
        blocks.insert(0, "   ".to_string());
        let mut live = LiveTexts::new();
        live.insert("m-new".to_string(), blocks);
        let rows = builder.rows(Some(&live));
        assert_eq!(1, rows.len());
        assert!(matches!(rows[0], ChatRow::User { .. }));
    }
}
