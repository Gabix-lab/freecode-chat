//! Hálózati segédfüggvények: bázis-URL jelöltek, hibaszövegek, URL-kódolás.
//! (A tényleges HTTP-hívások az Android app `net` moduljában vannak.)

use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};

use crate::json::opt_str;
use serde_json::Value;

/// URL-paraméter kódolása.
pub fn enc(value: &str) -> String {
    utf8_percent_encode(value, NON_ALPHANUMERIC).to_string()
}

/// A megadott címből kiinduló lehetséges bázis-URL-ek, a legvalószínűbbel
/// kezdve. IP-s vagy saját portos címnél (pl. Tailscale) sima http,
/// egyébként https az első – mindkettőt kipróbáljuk.
pub fn candidate_bases(host: &str) -> Vec<String> {
    let raw = host.trim();
    if raw.is_empty() {
        return Vec::new();
    }
    if raw.starts_with("http://") || raw.starts_with("https://") {
        let base = raw.trim_end_matches('/').to_string();
        let flipped = if let Some(rest) = base.strip_prefix("https://") {
            format!("http://{rest}")
        } else {
            format!("https://{}", base.strip_prefix("http://").unwrap_or(&base))
        };
        return vec![base, flipped];
    }
    let bare = raw.trim_end_matches('/');
    let looks_like_ip = is_ipv4_with_optional_port(bare);
    let port = bare
        .rfind(':')
        .and_then(|idx| bare[idx + 1..].parse::<u32>().ok());
    // A saját portos cím (pl. 100.x.y.z:4096) sima http-n szól.
    let prefer_http = looks_like_ip || matches!(port, Some(p) if p != 443);
    if prefer_http {
        vec![format!("http://{bare}"), format!("https://{bare}")]
    } else {
        vec![format!("https://{bare}"), format!("http://{bare}")]
    }
}

fn is_ipv4_with_optional_port(s: &str) -> bool {
    let host_part = match s.rfind(':') {
        Some(idx) => {
            let port = &s[idx + 1..];
            if port.is_empty() || port.len() > 5 || !port.chars().all(|c| c.is_ascii_digit()) {
                return false;
            }
            &s[..idx]
        }
        None => s,
    };
    let parts: Vec<&str> = host_part.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
}

pub fn normalize_host(host: &str) -> String {
    candidate_bases(host).into_iter().next().unwrap_or_default()
}

/// A megjelenítésre szánt cím (séma nélkül).
pub fn connection_label(host: &str) -> String {
    let h = normalize_host(host);
    h.strip_prefix("http://")
        .or_else(|| h.strip_prefix("https://"))
        .unwrap_or(&h)
        .to_string()
}

/// Emberi hibaüzenet a HTTP-státuszból (a szerver `message` mezőjével).
pub fn error_message(code: u16, raw: &str) -> String {
    let detail = serde_json::from_str::<Value>(raw)
        .map(|v| opt_str(&v, "message"))
        .unwrap_or_default();
    match code {
        401 => "Lejárt a kapcsolat. Párosítsd újra a számítógéppel.".to_string(),
        502 | 503 | 504 => {
            "A számítógépen futó szerver nem válaszol. Indítsd újra az Inditas.bat-ot.".to_string()
        }
        404 => "A beszélgetés már nem létezik a gépen.".to_string(),
        409 => "Ezt a kérést már megválaszolták, vagy már nem érvényes.".to_string(),
        _ if !detail.trim().is_empty() => format!("{} ({code})", detail.trim()),
        _ => format!("Szerverhiba: {code}"),
    }
}
