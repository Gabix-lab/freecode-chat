//! A beszélgetések mappánkénti csoportosítása.

use std::collections::HashMap;

use crate::models::SessionSummary;

/// A mappa nélküli beszélgetések kulcsa (nem ütközik valódi azonosítóval).
pub const UNFILED_KEY: &str = "\u{0}unfiled";
pub const DEFAULT_UNFILED_NAME: &str = "Mappa nélkül";

const PROJECT_PREFIX: &str = "p:";
const DIRECTORY_PREFIX: &str = "d:";

/// Egy mappa (a gép egyik projektje) alá tartozó beszélgetések.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionGroup {
    /// A csoport azonosítója (projekt vagy mappa); ezt jegyzi meg az összecsukás.
    pub key: String,
    /// A mappa neve (az útvonal utolsó eleme).
    pub name: String,
    /// A szülőmappa útvonala, halvány felirathoz. Üres, ha nincs.
    pub parent: String,
    /// A csoport legfrissebb beszélgetésének ideje.
    pub updated_at: i64,
    /// A csoport beszélgetései, legfrissebb elöl.
    pub sessions: Vec<SessionSummary>,
}

/// Csoportokba rendezés. A gép projektjei (`roots`: projektazonosító ->
/// gyökérmappa) szerint csoportosítunk, hogy ugyanazok legyenek a csoportok,
/// mint a gépen. Ha egy beszélgetéshez nincs projekt, a mappája alapján kerül
/// csoportba. A csoportok a legfrissebb beszélgetés szerint csökkenő
/// sorrendben jönnek, a csoportokon belül is a legfrissebb elöl.
pub fn from(
    sessions: &[SessionSummary],
    roots: &HashMap<String, String>,
    unfiled_name: &str,
) -> Vec<SessionGroup> {
    struct Bucket {
        key: String,
        sessions: Vec<SessionSummary>,
        paths: Vec<String>,
    }

    let mut buckets: Vec<Bucket> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for session in sessions {
        let key = key_for(&session.directory, &session.project_id);
        let pos = match index.get(&key) {
            Some(&pos) => pos,
            None => {
                let pos = buckets.len();
                index.insert(key.clone(), pos);
                buckets.push(Bucket {
                    key,
                    sessions: Vec::new(),
                    paths: Vec::new(),
                });
                pos
            }
        };
        buckets[pos].sessions.push(session.clone());
        if !session.directory.trim().is_empty() {
            let norm = normalize(&session.directory);
            if !buckets[pos].paths.contains(&norm) {
                buckets[pos].paths.push(norm);
            }
        }
    }

    let mut groups: Vec<SessionGroup> = buckets
        .into_iter()
        .map(|bucket| {
            let mut sorted = bucket.sessions;
            sorted.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));

            let project_id = bucket
                .key
                .strip_prefix(PROJECT_PREFIX)
                .unwrap_or("");
            let root = roots
                .get(project_id)
                .filter(|r| !r.trim().is_empty())
                .map(|r| normalize(r));
            // A gyökér az irányadó; ha nincs, a csoport legrövidebb útvonala.
            let path = root
                .unwrap_or_else(|| {
                    bucket
                        .paths
                        .iter()
                        .min_by_key(|p| p.chars().count())
                        .cloned()
                        .unwrap_or_default()
                });

            let (name, parent) = if bucket.key == UNFILED_KEY || path.is_empty() {
                (unfiled_name.to_string(), String::new())
            } else {
                (name_of(&path), parent_of(&path))
            };

            let updated_at = sorted.iter().map(|s| s.updated_at).max().unwrap_or(0);
            SessionGroup {
                key: bucket.key,
                name,
                parent,
                updated_at,
                sessions: sorted,
            }
        })
        .collect();

    groups.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    groups
}

/// A csoport kulcsa: a projekt, ha van; különben a mappa.
pub fn key_for(directory: &str, project_id: &str) -> String {
    let project = project_id.trim();
    if !project.is_empty() {
        return format!("{PROJECT_PREFIX}{project}");
    }
    if directory.trim().is_empty() {
        return UNFILED_KEY.to_string();
    }
    format!("{DIRECTORY_PREFIX}{}", normalize(directory))
}

/// Egységes útvonal: perjel egységesítés, felesleges záró elválasztó levágása.
pub fn normalize(directory: &str) -> String {
    let mut dir = directory.trim().replace('/', "\\");
    while dir.chars().count() > 3 && dir.ends_with('\\') {
        dir.pop();
    }
    if dir == "\\" {
        dir.clear();
    }
    dir
}

/// Az útvonal utolsó eleme, pl. C:\Users\A\projekt -> projekt.
pub fn name_of(path: &str) -> String {
    if path.trim().is_empty() || path == UNFILED_KEY {
        return DEFAULT_UNFILED_NAME.to_string();
    }
    let parts: Vec<&str> = path.split('\\').filter(|p| !p.is_empty()).collect();
    match parts.last() {
        Some(last) => last.to_string(),
        None => path.to_string(),
    }
}

/// A szülőmappa, pl. C:\Users\A\projekt -> C:\Users\A.
/// A meghajtó gyökerénél nincs értelmes szülő, ezért üres.
pub fn parent_of(path: &str) -> String {
    if path.trim().is_empty() || path == UNFILED_KEY {
        return String::new();
    }
    let chars: Vec<char> = path.chars().collect();
    if chars.len() == 3 && chars[1] == ':' && chars[2] == '\\' {
        return String::new();
    }
    match path.rfind('\\') {
        None | Some(0) => {
            if chars.len() == 2 && chars[1] == ':' {
                format!("{path}\\")
            } else {
                String::new()
            }
        }
        Some(index) => {
            let parent = &path[..index];
            let pchars: Vec<char> = parent.chars().collect();
            if pchars.len() == 2 && pchars[1] == ':' {
                format!("{parent}\\")
            } else {
                parent.to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, directory: &str, updated_at: i64, project_id: &str) -> SessionSummary {
        SessionSummary {
            id: id.to_string(),
            title: id.to_string(),
            directory: directory.to_string(),
            updated_at,
            project_id: project_id.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn groups_by_folder_newest_group_first() {
        let groups = from(
            &[
                session("a", "C:\\projektek\\Alfa", 100, ""),
                session("b", "C:\\projektek\\Beta", 300, ""),
                session("c", "C:\\projektek\\Alfa", 200, ""),
            ],
            &HashMap::new(),
            DEFAULT_UNFILED_NAME,
        );
        assert_eq!(2, groups.len());
        assert_eq!("Beta", groups[0].name);
        assert_eq!(1, groups[0].sessions.len());
        assert_eq!("Alfa", groups[1].name);
        let ids: Vec<&str> = groups[1].sessions.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(vec!["c", "a"], ids);
    }

    #[test]
    fn slash_and_trailing_separator_do_not_split_group() {
        let groups = from(
            &[
                session("a", "C:/Users/User/projekt", 10, ""),
                session("b", "C:\\Users\\User\\projekt\\", 20, ""),
                session("c", "C:\\Users\\User\\projekt", 30, ""),
            ],
            &HashMap::new(),
            DEFAULT_UNFILED_NAME,
        );
        assert_eq!(1, groups.len());
        assert_eq!(3, groups[0].sessions.len());
        assert_eq!("projekt", groups[0].name);
        assert_eq!("C:\\Users\\User", groups[0].parent);
    }

    #[test]
    fn unfiled_sessions_get_their_own_group() {
        let groups = from(
            &[
                session("a", "", 10, ""),
                session("b", "   ", 20, ""),
                session("c", "C:\\projekt", 30, ""),
            ],
            &HashMap::new(),
            "Nincs mappa",
        );
        assert_eq!(2, groups.len());
        assert_eq!(key_for("C:\\projekt", ""), groups[0].key);
        assert_eq!("projekt", groups[0].name);
        let unfiled = groups.last().unwrap();
        assert_eq!("Nincs mappa", unfiled.name);
        assert_eq!("", unfiled.parent);
        assert_eq!(UNFILED_KEY, unfiled.key);
        assert_eq!(2, unfiled.sessions.len());
    }

    #[test]
    fn project_root_controls_grouping_and_key_stays_stable() {
        let mut roots = HashMap::new();
        roots.insert("proj-1".to_string(), "C:\\Users\\User\\projekt".to_string());
        let sessions = vec![
            session("a", "C:\\Users\\User\\projekt\\app\\src", 10, "proj-1"),
            session("b", "C:\\Users\\User\\projekt", 30, "proj-1"),
            session("c", "C:\\Users\\User\\masik", 20, "proj-2"),
        ];
        let without = from(&sessions[..1], &HashMap::new(), DEFAULT_UNFILED_NAME);
        assert_eq!("src", without[0].name);

        let groups = from(&sessions, &roots, DEFAULT_UNFILED_NAME);
        assert_eq!(2, groups.len());
        let projekt = groups.iter().find(|g| g.name == "projekt").unwrap();
        assert_eq!(2, projekt.sessions.len());
        assert_eq!("C:\\Users\\User", projekt.parent);
        assert_eq!(key_for("", "proj-1"), projekt.key);
        assert_eq!(without[0].key, projekt.key);
        assert!(groups.iter().any(|g| g.name == "masik"));
    }

    #[test]
    fn name_and_parent_from_path() {
        assert_eq!("projekt", name_of("C:\\Users\\User\\Documents\\projekt"));
        assert_eq!("C:\\Users\\User\\Documents", parent_of("C:\\Users\\User\\Documents\\projekt"));
        assert_eq!("C:\\", parent_of("C:\\projekt"));
        assert_eq!("C:", name_of("C:\\"));
        assert_eq!("", parent_of("C:\\"));
        assert_eq!("", parent_of("projekt"));
        assert!(from(&[], &HashMap::new(), DEFAULT_UNFILED_NAME).is_empty());
    }
}
