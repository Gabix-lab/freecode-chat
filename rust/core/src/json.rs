//! Az `org.json.JSONObject.opt*` viselkedését utánzó segédfüggvények.
//! A szerver válaszaiban előfordul, hogy egy szám vagy logikai érték helyén
//! szöveg jön, ezért ugyanúgy lazán olvasunk, ahogy a Kotlin app tette.

use serde_json::Value;

/// Bármilyen JSON-érték szöveges alakja (az `optString` mintájára).
pub fn str_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// `optString(key)`: hiányzó vagy null értéknél üres szöveg.
pub fn opt_str(v: &Value, key: &str) -> String {
    match v.get(key) {
        None | Some(Value::Null) => String::new(),
        Some(x) => str_of(x),
    }
}

/// `optString(key, fallback)`: hiányzó vagy null értéknél a megadott alapérték.
pub fn opt_str_or(v: &Value, key: &str, fallback: &str) -> String {
    match v.get(key) {
        None | Some(Value::Null) => fallback.to_string(),
        Some(x) => str_of(x),
    }
}

/// `optLong(key, fallback)`.
pub fn opt_long(v: &Value, key: &str, fallback: i64) -> i64 {
    match v.get(key) {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .unwrap_or(fallback),
        Some(Value::String(s)) => s
            .trim()
            .parse::<i64>()
            .ok()
            .or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64))
            .unwrap_or(fallback),
        _ => fallback,
    }
}

/// `optInt(key, fallback)`.
pub fn opt_int(v: &Value, key: &str, fallback: i64) -> i64 {
    opt_long(v, key, fallback)
}

/// `optBoolean(key, fallback)`.
pub fn opt_bool(v: &Value, key: &str, fallback: bool) -> bool {
    match v.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => fallback,
    }
}

/// Szám olvasása számként vagy szövegként (a `number()` segédfüggvény mintájára).
pub fn opt_number(v: &Value, key: &str) -> Option<f64> {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

pub fn is_blank(s: &str) -> bool {
    s.trim().is_empty()
}
