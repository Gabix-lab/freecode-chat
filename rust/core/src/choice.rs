//! A számítógépen feltett kérdések (űrlapok) és engedélykérések feldolgozása,
//! valamint az űrlapválasz összeállítása és ellenőrzése.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Map, Number, Value};

use crate::json::{is_blank, opt_bool, opt_number, opt_str, opt_str_or, str_of};

/// Egy választható lehetőség az űrlapon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChoiceOption {
    pub value: String,
    pub label: String,
    pub description: String,
}

/// Feltétel, amelytől egy űrlapmező megjelenése függ.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldCondition {
    pub key: String,
    pub op: String,
    /// Bármilyen JSON-érték lehet (szöveg, szám, logikai); hiányzó érték: Null.
    pub value: Value,
}

/// A számítógép által feltett kérdés egy mezője.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceField {
    pub key: String,
    pub title: String,
    pub description: String,
    pub field_type: String,
    pub required: bool,
    pub hidden: bool,
    pub placeholder: String,
    pub url: String,
    pub options: Vec<ChoiceOption>,
    pub custom: bool,
    pub default_value: Value,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub conditions: Vec<FieldCondition>,
}

/// Válaszra váró kérdés (az OpenCode "question" eszköze ilyet küld).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChoiceForm {
    pub id: String,
    pub title: String,
    pub fields: Vec<ChoiceField>,
}

/// Válaszra váró engedélykérés egy eszközhíváshoz.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingPermission {
    pub id: String,
    pub action: String,
    pub resources: Vec<String>,
    pub save: Vec<String>,
    pub message: String,
}

/// A szolgáltatás űrlapválaszának feldolgozása.
pub fn parse_forms(body: &Value) -> Vec<ChoiceForm> {
    let mut forms = Vec::new();
    let data = match body.get("data").and_then(|v| v.as_array()) {
        Some(a) => a,
        None => return forms,
    };
    for obj in data {
        if !obj.is_object() {
            continue;
        }
        let id = opt_str(obj, "id");
        if is_blank(&id) {
            continue;
        }
        forms.push(ChoiceForm {
            id,
            title: opt_str(obj, "title"),
            fields: parse_fields(obj.get("fields").and_then(|v| v.as_array())),
        });
    }
    forms
}

/// A szolgáltatás engedélykéréseinek feldolgozása.
pub fn parse_permissions(body: &Value) -> Vec<PendingPermission> {
    let mut result = Vec::new();
    let data = match body.get("data").and_then(|v| v.as_array()) {
        Some(a) => a,
        None => return result,
    };
    for obj in data {
        if !obj.is_object() {
            continue;
        }
        let id = opt_str(obj, "id");
        if is_blank(&id) {
            continue;
        }
        result.push(PendingPermission {
            id,
            action: opt_str(obj, "action"),
            resources: parse_string_list(obj.get("resources").and_then(|v| v.as_array())),
            save: parse_string_list(obj.get("save").and_then(|v| v.as_array())),
            message: opt_str(obj, "message"),
        });
    }
    result
}

fn parse_fields(array: Option<&Vec<Value>>) -> Vec<ChoiceField> {
    let array = match array {
        Some(a) => a,
        None => return Vec::new(),
    };
    let mut fields = Vec::new();
    for obj in array {
        if !obj.is_object() {
            continue;
        }
        let key = opt_str(obj, "key");
        if is_blank(&key) {
            continue;
        }

        let mut options = Vec::new();
        if let Some(option_array) = obj.get("options").and_then(|v| v.as_array()) {
            for opt in option_array {
                if !opt.is_object() {
                    continue;
                }
                let value = opt_str(opt, "value");
                if is_blank(&value) {
                    continue;
                }
                let label = {
                    let l = opt_str(opt, "label");
                    if is_blank(&l) {
                        value.clone()
                    } else {
                        l
                    }
                };
                options.push(ChoiceOption {
                    value,
                    label,
                    description: opt_str(opt, "description"),
                });
            }
        }

        let mut conditions = Vec::new();
        if let Some(when_array) = obj.get("when").and_then(|v| v.as_array()) {
            for cond in when_array {
                if !cond.is_object() {
                    continue;
                }
                let cond_key = opt_str(cond, "key");
                if is_blank(&cond_key) {
                    continue;
                }
                conditions.push(FieldCondition {
                    key: cond_key,
                    op: opt_str_or(cond, "op", "eq"),
                    value: raw_value(cond, "value"),
                });
            }
        }

        fields.push(ChoiceField {
            key,
            title: opt_str(obj, "title"),
            description: opt_str(obj, "description"),
            field_type: opt_str_or(obj, "type", "string"),
            required: opt_bool(obj, "required", false),
            hidden: opt_bool(obj, "hidden", false),
            placeholder: opt_str(obj, "placeholder"),
            url: opt_str(obj, "url"),
            options,
            custom: opt_bool(obj, "custom", false),
            default_value: raw_value(obj, "default"),
            min_value: opt_number(obj, "minimum").or_else(|| opt_number(obj, "min")),
            max_value: opt_number(obj, "maximum").or_else(|| opt_number(obj, "max")),
            conditions,
        });
    }
    fields
}

fn parse_string_list(array: Option<&Vec<Value>>) -> Vec<String> {
    let mut list = Vec::new();
    if let Some(array) = array {
        for value in array {
            let s = str_of(value);
            if !is_blank(&s) {
                list.push(s);
            }
        }
    }
    list
}

/// Nyers JSON-érték: hiányzó vagy null esetén Null.
fn raw_value(obj: &Value, key: &str) -> Value {
    match obj.get(key) {
        None | Some(Value::Null) => Value::Null,
        Some(v) => v.clone(),
    }
}

/// A kérdés paneljének címe az engedélykéréshez ("Parancs futtatása engedélyezése").
pub fn permission_title(request: &PendingPermission) -> String {
    let raw = request
        .action
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();
    let label = match raw.as_str() {
        "bash" | "shell" => "Parancs futtatása".to_string(),
        "edit" => "Fájl módosítása".to_string(),
        "write" => "Fájl írása".to_string(),
        "read" => "Fájl olvasása".to_string(),
        "webfetch" | "fetch" | "web" => "Weboldal letöltése".to_string(),
        "external_directory" | "external" => "Mappa elérése".to_string(),
        "task" | "agent" => "Háttérfeladat indítása".to_string(),
        other => {
            let replaced = other.replace('_', " ");
            let mut chars = replaced.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    };
    format!("{label} engedélyezése")
}

/// Szám megjelenítése: egész értéknél tizedesjegy nélkül.
pub fn format_number(value: f64) -> String {
    if value == (value as i64) as f64 {
        (value as i64).to_string()
    } else {
        value.to_string()
    }
}

/// A mező alapértéke a megjelenítéshez (a `default` mezőből).
pub fn initial_answers(form: &ChoiceForm) -> HashMap<String, Value> {
    let mut answers = HashMap::new();
    for field in &form.fields {
        if field.hidden {
            if !field.default_value.is_null() {
                answers.insert(field.key.clone(), field.default_value.clone());
            }
            continue;
        }
        let value = match field.field_type.as_str() {
            "boolean" => match &field.default_value {
                Value::Bool(b) => Value::Bool(*b),
                Value::String(s) if s.eq_ignore_ascii_case("true") => Value::Bool(true),
                Value::String(s) if s.eq_ignore_ascii_case("false") => Value::Bool(false),
                _ => Value::Null,
            },
            "multiselect" => match &field.default_value {
                Value::Array(items) => Value::Array(
                    items
                        .iter()
                        .map(str_of)
                        .filter(|s| !is_blank(s))
                        .map(Value::String)
                        .collect(),
                ),
                Value::String(s) if !is_blank(s) => {
                    Value::Array(vec![Value::String(s.clone())])
                }
                _ => Value::Array(Vec::new()),
            },
            _ => match &field.default_value {
                Value::Null => Value::Null,
                other => Value::String(str_of(other)),
            },
        };
        answers.insert(field.key.clone(), value);
    }
    answers
}

/// A feltételes mezők láthatóságának kiszámítása a jelenlegi válaszokból.
pub fn visible_fields(form: &ChoiceForm, answers: &HashMap<String, Value>) -> HashSet<String> {
    let mut visible = HashSet::new();
    for field in &form.fields {
        if field.hidden {
            continue;
        }
        if field.conditions.iter().all(|condition| {
            let current = answers.get(&condition.key).unwrap_or(&Value::Null);
            match condition.op.as_str() {
                "neq" => !matches(current, &condition.value),
                _ => matches(current, &condition.value),
            }
        }) {
            visible.insert(field.key.clone());
        }
    }
    visible
}

/// Igaz, ha a jelenlegi válasz megfelel a feltétel várt értékének.
pub fn matches(current: &Value, expected: &Value) -> bool {
    let current_null = current.is_null();
    let expected_null = expected.is_null();
    if current_null || expected_null {
        return current_null && expected_null;
    }
    if let (Some(a), Some(b)) = (current.as_f64(), expected.as_f64()) {
        if current.is_number() && expected.is_number() {
            return a == b;
        }
    }
    if current.is_boolean() || expected.is_boolean() {
        return as_text(current) == as_text(expected);
    }
    if let Value::Array(items) = current {
        let wanted = as_text(expected);
        return items
            .iter()
            .any(|item| item.is_null() && expected.is_null() || as_text(item) == wanted);
    }
    as_text(current) == as_text(expected)
}

fn as_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => str_of(other),
    }
}

/// Egy válaszérték "üresnek" számít-e.
pub fn answer_is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => is_blank(s),
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

/// Az űrlap elküldéséhez összeállított válasz és az esetleges hibák.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FormValidation {
    /// Mezőazonosító -> hibaüzenet.
    pub field_errors: HashMap<String, String>,
    /// A panel alján mutatott összefoglaló.
    pub note: String,
    /// Az első hibás mező azonosítója (görgetéshez).
    pub first_error: String,
}

impl FormValidation {
    pub fn is_ok(&self) -> bool {
        self.field_errors.is_empty()
    }
}

/// A látható mezők ellenőrzése és a válasz JSON összeállítása.
///
/// A rejtett mezők (hidden) és a feltétel miatt éppen nem látszó mezők nem
/// kerülnek a válaszba; az "external" típusú mező csak egy megnyitó gomb,
/// értéket nem küld.
pub fn build_answer(
    form: &ChoiceForm,
    answers: &HashMap<String, Value>,
    visible: &HashSet<String>,
) -> Result<Value, FormValidation> {
    let mut answer = Map::new();
    let mut validation = FormValidation::default();

    for field in &form.fields {
        if field.hidden || !visible.contains(&field.key) {
            continue;
        }
        let raw = answers.get(&field.key).cloned().unwrap_or(Value::Null);
        let title = if is_blank(&field.title) {
            field.key.clone()
        } else {
            field.title.clone()
        };
        let empty = answer_is_empty(&raw);
        if field.required && empty && field.field_type != "external" {
            validation.field_errors.insert(
                field.key.clone(),
                format!("Add meg: {title}"),
            );
            if validation.first_error.is_empty() {
                validation.first_error = field.key.clone();
            }
            continue;
        }
        if empty || field.field_type == "external" {
            continue;
        }

        match field.field_type.as_str() {
            "number" | "integer" => {
                let text = as_text(&raw);
                let text = text.trim();
                if field.field_type == "integer" {
                    let number = match text.parse::<i64>() {
                        Ok(n) => n,
                        Err(_) => {
                            field_error(&mut validation, field, "Egész számot írj ide.");
                            continue;
                        }
                    };
                    let as_float = number as f64;
                    if let Some(min) = field.min_value {
                        if as_float < min {
                            field_error(
                                &mut validation,
                                field,
                                &format!("Legalább {} legyen.", format_number(min)),
                            );
                            continue;
                        }
                    }
                    if let Some(max) = field.max_value {
                        if as_float > max {
                            field_error(
                                &mut validation,
                                field,
                                &format!("Legfeljebb {} legyen.", format_number(max)),
                            );
                            continue;
                        }
                    }
                    answer.insert(field.key.clone(), json!(number));
                } else {
                    let number = match text.parse::<f64>() {
                        Ok(n) if n.is_finite() => n,
                        _ => {
                            field_error(&mut validation, field, "Számot írj ide.");
                            continue;
                        }
                    };
                    if let Some(min) = field.min_value {
                        if number < min {
                            field_error(
                                &mut validation,
                                field,
                                &format!("Legalább {} legyen.", format_number(min)),
                            );
                            continue;
                        }
                    }
                    if let Some(max) = field.max_value {
                        if number > max {
                            field_error(
                                &mut validation,
                                field,
                                &format!("Legfeljebb {} legyen.", format_number(max)),
                            );
                            continue;
                        }
                    }
                    let num = Number::from_f64(number).unwrap_or_else(|| Number::from(0));
                    answer.insert(field.key.clone(), Value::Number(num));
                }
            }
            "multiselect" => {
                let items: Vec<Value> = match &raw {
                    Value::Array(a) => a
                        .iter()
                        .map(str_of)
                        .filter(|s| !is_blank(s))
                        .map(Value::String)
                        .collect(),
                    other => {
                        let s = str_of(other);
                        if is_blank(&s) {
                            Vec::new()
                        } else {
                            vec![Value::String(s)]
                        }
                    }
                };
                answer.insert(field.key.clone(), Value::Array(items));
            }
            "boolean" => {
                let value = match &raw {
                    Value::Bool(b) => *b,
                    Value::String(s) if s.eq_ignore_ascii_case("true") => true,
                    Value::String(s) if s.eq_ignore_ascii_case("false") => false,
                    _ => continue,
                };
                answer.insert(field.key.clone(), Value::Bool(value));
            }
            _ => {
                answer.insert(field.key.clone(), Value::String(as_text(&raw)));
            }
        }
    }

    if !validation.field_errors.is_empty() {
        validation.note = "Töltsd ki a megjelölt mezőket.".to_string();
        return Err(validation);
    }
    Ok(Value::Object(answer))
}

fn field_error(validation: &mut FormValidation, field: &ChoiceField, message: &str) {
    validation
        .field_errors
        .insert(field.key.clone(), message.to_string());
    if validation.first_error.is_empty() {
        validation.first_error = field.key.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_body() -> Value {
        json!({
            "data": [{
                "id": "form-1",
                "title": "Kérdések",
                "fields": [
                    {
                        "key": "name",
                        "title": "Név",
                        "type": "string",
                        "required": true,
                        "placeholder": "Írd be a neved"
                    },
                    {
                        "key": "count",
                        "title": "Darab",
                        "type": "integer",
                        "min": 1,
                        "maximum": 10,
                        "default": 3
                    },
                    {
                        "key": "ratio",
                        "title": "Arány",
                        "type": "number",
                        "minimum": "0.5",
                        "max": 2.5
                    },
                    {
                        "key": "tags",
                        "title": "Címkék",
                        "type": "multiselect",
                        "required": true,
                        "options": [
                            { "value": "a", "label": "Alfa" },
                            { "value": "b", "label": "", "description": "Béta leírás" },
                            { "value": "" }
                        ],
                        "default": ["a", "b"],
                        "custom": true
                    },
                    {
                        "key": "ok",
                        "title": "Rendben?",
                        "type": "boolean",
                        "required": true,
                        "default": true
                    },
                    {
                        "key": "choice",
                        "title": "Válassz",
                        "options": [{ "value": "x", "label": "Iksz" }],
                        "custom": true
                    },
                    {
                        "key": "other",
                        "title": "Egyéb",
                        "when": [
                            { "key": "ok", "op": "eq", "value": false },
                            { "key": "name", "op": "neq", "value": "Admin", "note": "x" }
                        ]
                    },
                    { "key": "secret", "title": "Titok", "hidden": true, "default": "s3" },
                    { "key": "web", "title": "Web", "type": "external", "url": "https://example.com" },
                    { "key": "" , "title": "Nincs kulcs" }
                ]
            }]
        })
    }

    #[test]
    fn parse_forms_reads_types_options_conditions_and_bounds() {
        let forms = parse_forms(&sample_body());
        assert_eq!(1, forms.len());
        let form = &forms[0];
        assert_eq!("form-1", form.id);
        assert_eq!("Kérdések", form.title);
        assert_eq!(9, form.fields.len());

        let count = &form.fields[1];
        assert_eq!("integer", count.field_type);
        assert_eq!(Some(1.0), count.min_value);
        assert_eq!(Some(10.0), count.max_value);
        assert_eq!(json!(3), count.default_value);

        let ratio = &form.fields[2];
        assert_eq!(Some(0.5), ratio.min_value);
        assert_eq!(Some(2.5), ratio.max_value);

        let tags = &form.fields[3];
        assert_eq!("multiselect", tags.field_type);
        assert_eq!(2, tags.options.len());
        assert_eq!("Alfa", tags.options[0].label);
        assert_eq!("b", tags.options[1].label);
        assert_eq!("Béta leírás", tags.options[1].description);
        assert!(tags.custom);

        let choice = &form.fields[5];
        assert_eq!("string", choice.field_type);
        assert_eq!(1, choice.options.len());

        let other = &form.fields[6];
        assert_eq!(2, other.conditions.len());
        assert_eq!("eq", other.conditions[0].op);
        assert_eq!(json!(false), other.conditions[0].value);
        assert_eq!("neq", other.conditions[1].op);
        assert_eq!(json!("Admin"), other.conditions[1].value);

        assert!(form.fields[7].hidden);
    }

    #[test]
    fn parse_permissions_and_title() {
        let body = json!({
            "data": [
                { "id": "p1", "action": "bash:run", "resources": ["ls -la", " "], "save": ["ls *"], "message": "Futtathatom?" },
                { "id": "" , "action": "read" }
            ]
        });
        let perms = parse_permissions(&body);
        assert_eq!(1, perms.len());
        assert_eq!("p1", perms[0].id);
        assert_eq!(vec!["ls -la".to_string()], perms[0].resources);
        assert_eq!(vec!["ls *".to_string()], perms[0].save);
        assert_eq!("Futtathatom?", perms[0].message);
        assert_eq!("Parancs futtatása engedélyezése", permission_title(&perms[0]));

        let title = |action: &str| {
            permission_title(&PendingPermission {
                action: action.to_string(),
                ..Default::default()
            })
        };
        assert_eq!("Fájl módosítása engedélyezése", title("edit"));
        assert_eq!("Fájl írása engedélyezése", title("write"));
        assert_eq!("Fájl olvasása engedélyezése", title("read"));
        assert_eq!("Weboldal letöltése engedélyezése", title("webfetch:get"));
        assert_eq!("Mappa elérése engedélyezése", title("external_directory"));
        assert_eq!("Háttérfeladat indítása engedélyezése", title("task"));
        assert_eq!("Egyedi dolog engedélyezése", title("egyedi_dolog"));
    }

    #[test]
    fn conditions_and_initial_values() {
        let form = &parse_forms(&sample_body())[0];
        let answers = initial_answers(form);
        assert_eq!(json!(true), answers["ok"]);
        assert_eq!(json!(["a", "b"]), answers["tags"]);
        assert_eq!(json!("3"), answers["count"]);
        assert_eq!(json!("s3"), answers["secret"]);

        let visible = visible_fields(form, &answers);
        assert!(visible.contains("name"));
        assert!(!visible.contains("other"));
        assert!(!visible.contains("secret"));
        assert!(visible.contains("web"));

        let mut changed = answers.clone();
        changed.insert("name".to_string(), json!("Admin"));
        changed.insert("ok".to_string(), json!(false));
        let visible = visible_fields(form, &changed);
        // Az "ok" feltétel teljesül, de a név "Admin", ezért a neq nem.
        assert!(!visible.contains("other"));

        changed.insert("name".to_string(), json!("Vendég"));
        assert!(visible_fields(form, &changed).contains("other"));
    }

    #[test]
    fn matches_follows_kotlin_semantics() {
        assert!(matches(&json!("a"), &json!("a")));
        assert!(!matches(&json!("a"), &json!(1)));
        assert!(matches(&json!(1), &json!(1.0)));
        assert!(matches(&json!(true), &json!("true")));
        assert!(matches(&json!(["a", "b"]), &json!("b")));
        assert!(!matches(&json!(["a", "b"]), &json!("c")));
        assert!(matches(&Value::Null, &Value::Null));
        assert!(!matches(&Value::Null, &json!("")));
        assert!(matches(&json!("5"), &json!(5)));
    }

    #[test]
    fn build_answer_collects_typed_values_and_skips_hidden() {
        let form = &parse_forms(&sample_body())[0];
        let mut answers = initial_answers(form);
        answers.insert("name".to_string(), json!("Anna"));
        answers.insert("choice".to_string(), json!("x"));
        answers.insert("other".to_string(), json!("Nem kell"));
        let visible = visible_fields(form, &answers);
        let answer = build_answer(form, &answers, &visible).unwrap();
        let obj = answer.as_object().unwrap();
        assert_eq!(json!("Anna"), obj["name"]);
        assert_eq!(json!(3), obj["count"]);
        assert_eq!(json!(0.75), json!(0.75));
        assert_eq!(json!(true), obj["ok"]);
        assert_eq!(json!(["a", "b"]), obj["tags"]);
        assert_eq!(json!("x"), obj["choice"]);
        assert!(!obj.contains_key("secret"));
        assert!(!obj.contains_key("other"));
        assert!(!obj.contains_key("web"));

        // Szám és tizedes érték, valamint a feltételes mező.
        answers.insert("count".to_string(), json!("10"));
        answers.insert("ratio".to_string(), json!("2.5"));
        answers.insert("ok".to_string(), json!(false));
        let visible = visible_fields(form, &answers);
        assert!(visible.contains("other"));
        let answer = build_answer(form, &answers, &visible).unwrap();
        assert_eq!(json!(10), answer["count"]);
        assert_eq!(json!(2.5), answer["ratio"]);
        assert_eq!(json!("Nem kell"), answer["other"]);
    }

    #[test]
    fn build_answer_reports_required_and_range_errors() {
        let form = &parse_forms(&sample_body())[0];
        let mut answers = initial_answers(form);
        answers.insert("name".to_string(), json!("   "));
        let visible = visible_fields(form, &answers);
        let err = build_answer(form, &answers, &visible).unwrap_err();
        assert_eq!("name", err.first_error);
        assert_eq!(
            "Add meg: Név",
            err.field_errors.get("name").unwrap().as_str()
        );
        assert_eq!("Töltsd ki a megjelölt mezőket.", err.note);

        answers.insert("name".to_string(), json!("Anna"));
        answers.insert("count".to_string(), json!("1.5"));
        let visible = visible_fields(form, &answers);
        let err = build_answer(form, &answers, &visible).unwrap_err();
        assert_eq!(
            "Egész számot írj ide.",
            err.field_errors.get("count").unwrap().as_str()
        );

        answers.insert("count".to_string(), json!("0"));
        let visible = visible_fields(form, &answers);
        let err = build_answer(form, &answers, &visible).unwrap_err();
        assert_eq!(
            "Legalább 1 legyen.",
            err.field_errors.get("count").unwrap().as_str()
        );

        answers.insert("count".to_string(), json!("11"));
        let visible = visible_fields(form, &answers);
        let err = build_answer(form, &answers, &visible).unwrap_err();
        assert_eq!(
            "Legfeljebb 10 legyen.",
            err.field_errors.get("count").unwrap().as_str()
        );

        answers.insert("count".to_string(), json!("5"));
        answers.insert("ratio".to_string(), json!("kettő"));
        let visible = visible_fields(form, &answers);
        let err = build_answer(form, &answers, &visible).unwrap_err();
        assert_eq!(
            "Számot írj ide.",
            err.field_errors.get("ratio").unwrap().as_str()
        );

        answers.insert("ratio".to_string(), json!("2.51"));
        let visible = visible_fields(form, &answers);
        let err = build_answer(form, &answers, &visible).unwrap_err();
        assert_eq!(
            "Legfeljebb 2.5 legyen.",
            err.field_errors.get("ratio").unwrap().as_str()
        );
    }

    #[test]
    fn required_check_applies_to_empty_boolean_and_multiselect() {
        let form = &parse_forms(&sample_body())[0];
        let mut answers = initial_answers(form);
        answers.insert("name".to_string(), json!("Anna"));
        answers.insert("ok".to_string(), Value::Null);
        let visible = visible_fields(form, &answers);
        let err = build_answer(form, &answers, &visible).unwrap_err();
        assert_eq!(
            "Add meg: Rendben?",
            err.field_errors.get("ok").unwrap().as_str()
        );

        answers.insert("ok".to_string(), json!(false));
        answers.insert("tags".to_string(), json!([]));
        let visible = visible_fields(form, &answers);
        let err = build_answer(form, &answers, &visible).unwrap_err();
        assert_eq!(
            "Add meg: Címkék",
            err.field_errors.get("tags").unwrap().as_str()
        );
    }

    #[test]
    fn format_number_trims_whole_values() {
        assert_eq!("2", format_number(2.0));
        assert_eq!("2.5", format_number(2.5));
        assert_eq!("-1", format_number(-1.0));
    }
}
