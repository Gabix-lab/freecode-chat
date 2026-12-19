//! A már betöltött beszélgetések és a lista gyorsítótára.
//!
//! A cél, hogy egy beszélgetés újranyitásakor ne törlődjön ki és ne töltődjön
//! le újra minden: azonnal a korábban betöltött üzenetek jelennek meg, a
//! háttérben pedig csak a legutóbbi pár üzenetet kérjük le. A gyorsítótár
//! memóriában és a telefon belső tárhelyén is megmarad.
//!
//! A fájlok a megadott gyorsítótár-mappában (`chat_cache`) vannak; összesen
//! néhány MB-ot foglalnak, a legrégebben használt beszélgetések fájlja
//! törlődik, ha sok gyűlne össze.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use crate::events::now_millis;
use crate::json::{opt_long, opt_str};

const VERSION: i64 = 1;
pub const DIR_NAME: &str = "chat_cache";

/// Ennyi beszélgetés marad a lemezen; a legrégebben használt törlődik.
pub const MAX_FILES: usize = 15;

/// A gyorsítótár összes mérete; e fölött a legrégebbi fájlok mennek.
pub const MAX_BYTES: u64 = 12 * 1024 * 1024;

/// Memóriában ennyi beszélgetést tartunk gyorsan elérhetően.
pub const MAX_MEMORY: usize = 6;

/// A lista gyorsítótárának fájlneve.
pub const SESSIONS_FILE: &str = "sessions_cache.json";

/// Egy beszélgetés elmentett állapota: a betöltött üzenetek és a folytatási
/// kurzor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CachedChat {
    pub messages: Vec<Value>,
    pub older_cursor: Option<String>,
    /// Mikor mentettük el (ez alapján döntjük el, mennyit kérjünk le).
    pub saved_at: i64,
}

/// A beszélgetések fájlos és memóriabeli gyorsítótára.
pub struct MessageCache {
    dir: PathBuf,
    /// Legrégebben használt elöl, a legutóbb használt a végén.
    memory: Vec<(String, CachedChat)>,
}

impl MessageCache {
    pub fn new(cache_dir: &Path) -> Self {
        Self {
            dir: cache_dir.join(DIR_NAME),
            memory: Vec::new(),
        }
    }

    /// Csak a memóriában lévő példány (gyors, fájlolvasás nélkül).
    pub fn load_memory(&mut self, session_id: &str) -> Option<CachedChat> {
        if session_id.trim().is_empty() {
            return None;
        }
        if let Some(pos) = self.memory.iter().position(|(id, _)| id == session_id) {
            let (_, cached) = self.memory.remove(pos);
            let copy = cached.clone();
            self.memory.push((session_id.to_string(), cached));
            return Some(copy);
        }
        None
    }

    /// A korábban elmentett állapot, ha van.
    pub fn load(&mut self, session_id: &str) -> Option<CachedChat> {
        if session_id.trim().is_empty() {
            return None;
        }
        if let Some(cached) = self.load_memory(session_id) {
            return Some(cached);
        }
        let file = self.file_path(session_id);
        if !file.is_file() {
            return None;
        }
        let cached = match read_file(&file) {
            Some(c) if !c.messages.is_empty() => c,
            _ => {
                let _ = fs::remove_file(&file);
                return None;
            }
        };
        // A legutóbbi használat ideje dönti el, melyik fájl maradjon meg.
        touch(&file);
        self.remember(session_id, cached.clone());
        Some(cached)
    }

    /// Elmenti a beszélgetés jelenlegi állapotát. Üres listát nem mentünk,
    /// hogy egy hibás betöltés ne írja felül a jó gyorsítótárat.
    pub fn save(&mut self, session_id: &str, messages: &[Value], older_cursor: Option<&str>) {
        if session_id.trim().is_empty() || messages.is_empty() {
            return;
        }
        let snapshot = CachedChat {
            messages: messages.to_vec(),
            older_cursor: older_cursor
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty()),
            saved_at: now_millis(),
        };
        self.remember(session_id, snapshot.clone());
        write_file(&self.dir, session_id, &snapshot);
    }

    /// A beszélgetés törlésekor a gyorsítótára is törlődik.
    pub fn remove(&mut self, session_id: &str) {
        self.memory.retain(|(id, _)| id != session_id);
        let _ = fs::remove_file(self.file_path(session_id));
    }

    /// Minden gyorsítótár törlése (pl. kapcsolat törlésekor).
    pub fn clear(&mut self) {
        self.memory.clear();
        let _ = fs::remove_dir_all(&self.dir);
    }

    /// Csak a memóriabeli példányok eldobása (teszthez / újraindítás után).
    pub fn clear_memory(&mut self) {
        self.memory.clear();
    }

    fn remember(&mut self, session_id: &str, cached: CachedChat) {
        self.memory.retain(|(id, _)| id != session_id);
        self.memory.push((session_id.to_string(), cached));
        while self.memory.len() > MAX_MEMORY {
            self.memory.remove(0);
        }
    }

    fn file_path(&self, session_id: &str) -> PathBuf {
        self.dir.join(file_name_for(session_id))
    }
}

/// A beszélgetéshez tartozó fájlnév: a SHA-1 lenyomat hex alakban.
pub fn file_name_for(session_id: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(session_id.as_bytes());
    format!("{}.json", hex::encode(hasher.finalize()))
}

fn encode(cached: &CachedChat) -> String {
    let root = json!({
        "v": VERSION,
        "cursor": cached.older_cursor.clone().unwrap_or_default(),
        "savedAt": cached.saved_at,
        "messages": cached.messages,
    });
    root.to_string()
}

fn read_file(file: &Path) -> Option<CachedChat> {
    let raw = fs::read_to_string(file).ok()?;
    let root: Value = serde_json::from_str(&raw).ok()?;
    if !root.is_object() || opt_long(&root, "v", 0) != VERSION {
        return None;
    }
    let cursor = {
        let c = opt_str(&root, "cursor");
        if c.trim().is_empty() {
            None
        } else {
            Some(c)
        }
    };
    let saved_at = opt_long(&root, "savedAt", 0);
    let array = root.get("messages")?.as_array()?;
    let messages: Vec<Value> = array
        .iter()
        .filter(|v| v.is_object())
        .cloned()
        .collect();
    Some(CachedChat {
        messages,
        older_cursor: cursor,
        saved_at,
    })
}

fn write_file(dir: &Path, session_id: &str, snapshot: &CachedChat) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let file = dir.join(file_name_for(session_id));
    if fs::write(&file, encode(snapshot)).is_err() {
        return;
    }
    touch(&file);
    prune(dir);
}

fn touch(file: &Path) {
    if let Ok(handle) = fs::OpenOptions::new().write(true).open(file) {
        let _ = handle.set_modified(SystemTime::now());
    }
}

/// Régi vagy túl nagy gyorsítótár-fájlok törlése, hogy ne hízzon el.
fn prune(dir: &Path) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().ends_with(".json") {
            continue;
        }
        let meta = match entry.metadata() {
            Ok(m) if m.is_file() => m,
            _ => continue,
        };
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        files.push((entry.path(), meta.len(), modified));
    }
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    let mut index = 0;
    while files.len() - index > MAX_FILES || total > MAX_BYTES {
        if index >= files.len() {
            break;
        }
        total = total.saturating_sub(files[index].1);
        let _ = fs::remove_file(&files[index].0);
        index += 1;
    }
}

// --- Beszélgetéslista gyorsítótára ---

/// A lista és a projektgyökerek utolsó ismert állapota.
#[derive(Clone, Debug, PartialEq)]
pub struct ListSnapshot {
    pub sessions_raw: String,
    pub roots_raw: String,
    pub saved_at: i64,
}

/// A mentett lista betöltése; ha nincs vagy hibás, None.
pub fn load_list(cache_dir: &Path) -> Option<ListSnapshot> {
    let path = cache_dir.join(SESSIONS_FILE);
    let raw = fs::read_to_string(path).ok()?;
    let root: Value = serde_json::from_str(&raw).ok()?;
    if !root.is_object() || opt_long(&root, "v", 0) != VERSION {
        return None;
    }
    let sessions = opt_str(&root, "sessions");
    if sessions.trim().is_empty() {
        return None;
    }
    Some(ListSnapshot {
        sessions_raw: sessions,
        roots_raw: opt_str(&root, "roots"),
        saved_at: opt_long(&root, "savedAt", 0),
    })
}

/// A lista és a gyökerek elmentése. Üres listát nem mentünk.
pub fn save_list(cache_dir: &Path, sessions_raw: &str, roots_raw: &str) {
    if sessions_raw.trim().is_empty() {
        return;
    }
    if fs::create_dir_all(cache_dir).is_err() {
        return;
    }
    let root = json!({
        "v": VERSION,
        "savedAt": now_millis(),
        "sessions": sessions_raw,
        "roots": roots_raw,
    });
    let _ = fs::write(cache_dir.join(SESSIONS_FILE), root.to_string());
}

pub fn clear_list(cache_dir: &Path) {
    let _ = fs::remove_file(cache_dir.join(SESSIONS_FILE));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "freecode-core-test-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn file_name_is_sha1_hex() {
        // "abc" SHA-1 = a9993e364706816aba3e25717850c26c9cd0d89d
        assert_eq!(
            "a9993e364706816aba3e25717850c26c9cd0d89d.json",
            file_name_for("abc")
        );
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = temp_dir("roundtrip");
        let mut cache = MessageCache::new(&dir);
        assert!(cache.load("s1").is_none());

        let messages = vec![json!({ "id": "m1", "type": "user", "text": "Szia" })];
        cache.save("s1", &messages, Some("cursor-1"));

        // Fájl a lemezen, és új példánnyal is betölthető.
        let file = dir.join(DIR_NAME).join(file_name_for("s1"));
        assert!(file.is_file());

        let mut fresh = MessageCache::new(&dir);
        let loaded = fresh.load("s1").unwrap();
        assert_eq!(messages, loaded.messages);
        assert_eq!(Some("cursor-1".to_string()), loaded.older_cursor);
        assert!(loaded.saved_at > 0);
        // Memóriában is ott van már.
        assert!(fresh.load_memory("s1").is_some());

        // Üres lista nem írja felül.
        fresh.save("s1", &[], None);
        let still = fresh.load_memory("s1").unwrap();
        assert_eq!(1, still.messages.len());
        assert_eq!(Some("cursor-1".to_string()), still.older_cursor);

        fresh.remove("s1");
        assert!(fresh.load_memory("s1").is_none());
        assert!(!file.exists());
        fresh.clear();
        assert!(!dir.join(DIR_NAME).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_or_old_files_are_deleted() {
        let dir = temp_dir("invalid");
        let cache_dir = dir.join(DIR_NAME);
        fs::create_dir_all(&cache_dir).unwrap();
        let file = cache_dir.join(file_name_for("bad"));
        fs::write(&file, r#"{"v":0,"messages":[{"id":"m"}]}"#).unwrap();
        let mut cache = MessageCache::new(&dir);
        assert!(cache.load("bad").is_none());
        assert!(!file.exists());

        fs::write(&file, r#"{"v":1,"messages":[]}"#).unwrap();
        assert!(cache.load("bad").is_none());
        assert!(!file.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn memory_keeps_most_recent_entries() {
        let dir = temp_dir("memory");
        let mut cache = MessageCache::new(&dir);
        for i in 0..(MAX_MEMORY + 2) {
            let id = format!("s{i}");
            cache.save(&id, &[json!({ "id": id })], None);
        }
        assert!(cache.load_memory("s0").is_none());
        assert!(cache.load_memory("s1").is_none());
        assert!(cache.load_memory("s2").is_some());
        // A legutóbb olvasott nem esik ki.
        cache.load_memory("s2");
        cache.save("s-new", &[json!({ "id": "n" })], None);
        assert!(cache.load_memory("s2").is_some());
        assert!(cache.load_memory("s3").is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_keeps_at_most_max_files() {
        let dir = temp_dir("prune");
        let mut cache = MessageCache::new(&dir);
        for i in 0..(MAX_FILES + 4) {
            cache.save(
                &format!("session-{i}"),
                &[json!({ "id": format!("m{i}") })],
                None,
            );
        }
        let count = fs::read_dir(dir.join(DIR_NAME))
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
            .count();
        assert_eq!(MAX_FILES, count);
        // Az utolsóként mentett fájl megvan.
        assert!(dir
            .join(DIR_NAME)
            .join(file_name_for(&format!("session-{}", MAX_FILES + 3)))
            .is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_cache_roundtrip_and_clear() {
        let dir = temp_dir("list");
        assert!(load_list(&dir).is_none());
        save_list(&dir, r#"{"data":[{"id":"s1"}]}"#, r#"[{"id":"p1"}]"#);
        let snap = load_list(&dir).unwrap();
        assert_eq!(r#"{"data":[{"id":"s1"}]}"#, snap.sessions_raw);
        assert_eq!(r#"[{"id":"p1"}]"#, snap.roots_raw);
        assert!(snap.saved_at > 0);

        // Üres lista nem írja felül.
        save_list(&dir, "  ", "[]");
        assert_eq!(r#"{"data":[{"id":"s1"}]}"#, load_list(&dir).unwrap().sessions_raw);

        // Hibás verzió nem érvényes.
        fs::write(dir.join(SESSIONS_FILE), r#"{"v":9,"sessions":"{}"}"#).unwrap();
        assert!(load_list(&dir).is_none());

        save_list(&dir, "{}", "");
        clear_list(&dir);
        assert!(load_list(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
