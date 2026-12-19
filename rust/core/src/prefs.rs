//! A kapcsolat adatai és a felhasználói beállítások, valamint a vágólapra
//! másolt szövegből a cím és a párosító kód kiemelése.

use std::collections::BTreeSet;

/// A beállítások fájlneve az Android SharedPreferences-ben.
pub const PREFS_FILE: &str = "freecode_lan_prefs";
pub const KEY_HOST: &str = "host";
pub const KEY_TOKEN: &str = "token";
pub const KEY_AUTO_RUN: &str = "auto_run_commands";
pub const KEY_NEW_CHAT_DIR: &str = "new_chat_dir";
pub const KEY_LAST_HOST: &str = "last_host";
pub const KEY_COLLAPSED_GROUPS: &str = "collapsed_groups";

/// A tárolt beállítások (platformfüggetlen modell).
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub host: String,
    pub token: String,
    pub auto_run_commands: bool,
    pub new_chat_dir: String,
    pub last_host: String,
    pub collapsed_groups: BTreeSet<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            host: String::new(),
            token: String::new(),
            auto_run_commands: true,
            new_chat_dir: String::new(),
            last_host: String::new(),
            collapsed_groups: BTreeSet::new(),
        }
    }
}

impl Prefs {
    /// Be van-e állítva a kapcsolat (cím és token).
    pub fn is_paired(&self) -> bool {
        !self.host.trim().is_empty() && !self.token.trim().is_empty()
    }

    /// A párosítás mentése (a cím és a token frissítése).
    pub fn save_pairing(&mut self, host: &str, token: &str) {
        self.host = host.to_string();
        self.token = token.to_string();
    }

    /// A kapcsolat törlése: a cím és a token törlődik, a többi beállítás
    /// (pl. az utolsó cím és az auto-run) megmarad.
    pub fn clear_pairing(&mut self) {
        self.host.clear();
        self.token.clear();
    }

    /// A felhasználó által összecsukott mappacsoportok beállítása.
    pub fn set_group_collapsed(&mut self, key: &str, collapsed: bool) {
        if collapsed {
            self.collapsed_groups.insert(key.to_string());
        } else {
            self.collapsed_groups.remove(key);
        }
    }

    pub fn is_group_collapsed(&self, key: &str) -> bool {
        self.collapsed_groups.contains(key)
    }

    /// A párosítás űrlapján előtöltendő cím: az utolsó használt, vagy a mentett.
    pub fn prefill_host(&self) -> String {
        let last = self.last_host.trim();
        if !last.is_empty() {
            last.to_string()
        } else {
            self.host.trim().to_string()
        }
    }
}

// --- Cím és kód kiemelése a vágólap szövegéből ---

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-'
}

fn is_host_token(token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    match token.find(':') {
        None => token.chars().all(is_word_char),
        Some(idx) => {
            let host = &token[..idx];
            let port = &token[idx + 1..];
            !host.is_empty()
                && host.chars().all(is_word_char)
                && (1..=5).contains(&port.len())
                && port.chars().all(|c| c.is_ascii_digit())
        }
    }
}

/// A szövegben lévő webcím, IP-cím, vagy egy magában álló gépnév.
pub fn extract_host(text: &str) -> String {
    // 1. http:// vagy https:// kezdetű webcím.
    let lower = text.to_ascii_lowercase();
    let mut best: Option<usize> = None;
    for marker in ["http://", "https://"] {
        if let Some(pos) = lower.find(marker) {
            best = Some(best.map_or(pos, |b| b.min(pos)));
        }
    }
    if let Some(start) = best {
        let rest = &text[start..];
        let prefix_len = if rest.starts_with("https://") { 8 } else { 7 };
        let end_rel = rest
            .char_indices()
            .find(|&(_, ch)| {
                ch.is_whitespace() || matches!(ch, '"' | '\'' | '<' | '>')
            })
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        if end_rel > prefix_len {
            let candidate = rest[..end_rel]
                .trim_end_matches(|c| matches!(c, '/' | '.' | ',' | ')' | ']'));
            if !candidate.is_empty() {
                return candidate.to_string();
            }
        }
    }

    // 2. Tailscale/IP-s cím: 100.65.212.101:4096 vagy ugyanez port nélkül.
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_digit()) {
            if let Some(end) = match_ipv4(text, i) {
                return text[i..end].to_string();
            }
        }
        i += 1;
    }

    // 3. "Szerver címe: valami:4096" alakú sor a gépről kimásolt szövegben.
    let chars: Vec<char> = text.chars().collect();
    let mut k = 0;
    while k < chars.len() {
        if let Some(value) = match_host_label(&chars, k) {
            if !value.is_empty() {
                return value;
            }
        }
        k += 1;
    }

    // 4. Egy magában álló gépnév (esetleg porttal).
    let single = text.trim();
    if !single.contains(' ') && is_host_token(single) {
        return single.to_string();
    }
    String::new()
}

/// IPv4-cím (esetleg porttal) egyezése a megadott bájttól; a minta vége.
fn match_ipv4(s: &str, start: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut pos = start;
    for part in 0..4 {
        let begin = pos;
        while pos < b.len() && b[pos].is_ascii_digit() && pos - begin < 3 {
            pos += 1;
        }
        if pos == begin {
            return None;
        }
        if part < 3 {
            if pos >= b.len() || b[pos] != b'.' {
                return None;
            }
            pos += 1;
        }
    }
    // A szám után nem állhat újabb számjegy.
    if pos < b.len() && b[pos].is_ascii_digit() {
        return None;
    }
    let ip_end = pos;
    if pos < b.len() && b[pos] == b':' {
        let digit_start = pos + 1;
        let mut e = digit_start;
        while e < b.len() && b[e].is_ascii_digit() {
            e += 1;
        }
        let count = e - digit_start;
        if (1..=5).contains(&count) {
            return Some(e);
        }
    }
    Some(ip_end)
}

/// "címe: gép:port" alakú rész egyezése a megadott karakternél.
fn match_host_label(chars: &[char], start: usize) -> Option<String> {
    let at = |idx: usize| chars.get(idx).copied();
    let first = at(start)?;
    if !matches!(first, 'c' | 'C') {
        return None;
    }
    let second = at(start + 1)?;
    if !matches!(second, 'i' | 'I' | 'í' | 'Í') {
        return None;
    }
    let third = at(start + 2)?;
    if !matches!(third, 'm' | 'M') {
        return None;
    }
    let mut pos = start + 3;
    if matches!(at(pos), Some('e' | 'E')) {
        pos += 1;
    }
    while matches!(at(pos), Some(c) if c.is_whitespace()) {
        pos += 1;
    }
    if !matches!(at(pos), Some(':' | '=')) {
        return None;
    }
    pos += 1;
    while matches!(at(pos), Some(c) if c.is_whitespace()) {
        pos += 1;
    }
    let word_start = pos;
    while matches!(at(pos), Some(c) if is_word_char(c)) {
        pos += 1;
    }
    if pos == word_start {
        return None;
    }
    let mut value: String = chars[word_start..pos].iter().collect();
    // Opcionális port a név után.
    if matches!(at(pos), Some(':')) {
        let digit_start = pos + 1;
        let mut e = digit_start;
        while e < chars.len() && chars[e].is_ascii_digit() {
            e += 1;
        }
        let count = e - digit_start;
        if count >= 1 && count <= 5 {
            value.push(':');
            value.extend(chars[digit_start..e].iter());
        }
    }
    Some(value)
}

/// Párosító kód: a "kód:" felirat után, vagy magában álló hosszú sor.
pub fn extract_code(text: &str) -> String {
    // 1. "kód: valami" alakú rész.
    let chars: Vec<char> = text.chars().collect();
    let mut k = 0;
    while k < chars.len() {
        if let Some(value) = match_code_label(&chars, k) {
            let trimmed = value.trim_end_matches(|c| c == '.' || c == ',');
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        k += 1;
    }

    // 2. Egy magában álló, legalább 8 karakteres kód.
    let single = text.trim();
    let is_code = |s: &str, min: usize| {
        s.len() >= min
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    if !single.contains(' ') && is_code(single, 8) {
        return single.to_string();
    }

    // 3. A gépén kiírt sorok közül az utolsó hosszú, szóköz nélküli darab.
    text.split('\n')
        .map(|line| line.trim())
        .filter(|line| is_code(line, 16))
        .last()
        .unwrap_or("")
        .to_string()
}

/// "kód: érték" alakú rész egyezése a megadott karakternél.
fn match_code_label(chars: &[char], start: usize) -> Option<String> {
    let at = |idx: usize| chars.get(idx).copied();
    let first = at(start)?;
    if !matches!(first, 'k' | 'K') {
        return None;
    }
    let second = at(start + 1)?;
    if !matches!(second, 'ó' | 'Ó' | 'o' | 'O') {
        return None;
    }
    let third = at(start + 2)?;
    if !matches!(third, 'd' | 'D') {
        return None;
    }
    let mut pos = start + 3;
    while matches!(at(pos), Some(c) if c.is_whitespace()) {
        pos += 1;
    }
    if !matches!(at(pos), Some(':' | '=')) {
        return None;
    }
    pos += 1;
    while matches!(at(pos), Some(c) if c.is_whitespace()) {
        pos += 1;
    }
    let value_start = pos;
    while matches!(at(pos), Some(c) if !c.is_whitespace()) {
        pos += 1;
    }
    if pos == value_start {
        return None;
    }
    Some(chars[value_start..pos].iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_pairing_and_groups() {
        let mut prefs = Prefs::default();
        assert!(!prefs.is_paired());
        assert!(prefs.auto_run_commands);
        prefs.last_host = "http://100.65.212.101:4096".to_string();
        assert_eq!("http://100.65.212.101:4096", prefs.prefill_host());
        prefs.save_pairing("http://100.65.212.101:4096", "tok");
        assert!(prefs.is_paired());
        assert_eq!("http://100.65.212.101:4096", prefs.prefill_host());
        prefs.set_group_collapsed("p:1", true);
        assert!(prefs.is_group_collapsed("p:1"));
        prefs.set_group_collapsed("p:1", false);
        assert!(!prefs.is_group_collapsed("p:1"));

        prefs.clear_pairing();
        assert!(!prefs.is_paired());
        assert_eq!("", prefs.host);
        assert_eq!("", prefs.token);
        // Az utolsó cím megmarad az újrapárosításhoz.
        assert_eq!("http://100.65.212.101:4096", prefs.prefill_host());

        let other = Prefs::default();
        assert_eq!("", other.prefill_host());
    }

    #[test]
    fn extract_host_from_server_output() {
        let text = "Freecode szerver fut.\nSzerver címe: 100.65.212.101:4096\nPárosító kód: AbCdEfGh12345678\n";
        assert_eq!("100.65.212.101:4096", extract_host(text));
    }

    #[test]
    fn extract_host_variants() {
        assert_eq!(
            "https://example.com:8443/path",
            extract_host("Nyisd meg: https://example.com:8443/path.")
        );
        assert_eq!(
            "http://100.65.212.101:4096",
            extract_host("Cím: http://100.65.212.101:4096/")
        );
        assert_eq!(
            "100.65.212.101:4096",
            extract_host("100.65.212.101:4096")
        );
        assert_eq!(
            "100.65.212.101",
            extract_host("Szerver: 100.65.212.101")
        );
        assert_eq!("gep.local:4096", extract_host("Címe: gep.local:4096"));
        assert_eq!("gep.local:4096", extract_host("cim: gep.local:4096"));
        assert_eq!("gep", extract_host("CIM=gep"));
        assert_eq!("my-pc.local:4096", extract_host("  my-pc.local:4096  "));
        assert_eq!("", extract_host("nincs itt semmi"));
        assert_eq!("", extract_host(""));
        // Az IP elsőbbséget élvez a feliratos résszel szemben.
        assert_eq!(
            "192.168.1.20:4096",
            extract_host("Szerver címe: 192.168.1.20:4096")
        );
    }

    #[test]
    fn extract_code_variants() {
        assert_eq!(
            "AbCdEfGh12345678",
            extract_code("Párosító kód: AbCdEfGh12345678")
        );
        assert_eq!("QWERTY12", extract_code("KÓD: QWERTY12."));
        assert_eq!("ABC12345", extract_code("ABC12345"));
        assert_eq!("abcd-1234_xyz", extract_code("kód=abcd-1234_xyz"));
        assert_eq!(
            "AbCdEfGh12345678",
            extract_code("Szerver fut\nSzerver címe: 100.65.212.101:4096\nAbCdEfGh12345678")
        );
        assert_eq!("", extract_code("nincs itt kód"));
        assert_eq!("", extract_code("rövid"));
        // Legalább 8 karakter kell a magában álló kódhoz.
        assert_eq!("", extract_code("ABC1234"));
    }

    #[test]
    fn host_and_code_from_same_pasted_text() {
        let text = "Freecode elindult!\nSzerver címe: 100.65.212.101:4096\nPárosító kód: Kd92LmXq7RtZ\n";
        assert_eq!("100.65.212.101:4096", extract_host(text));
        assert_eq!("Kd92LmXq7RtZ", extract_code(text));
    }
}
