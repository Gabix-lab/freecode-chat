//! Az éppen érkező válasz szövegének gyűjtése tokenenkénti (delta) eseményekből.
//!
//! A szerver az élő szöveget kis darabokban (delta) küldi, blokkonként és
//! sorszámonként. Itt áll össze a teljes szöveg, majd a megjelenítés ezt
//! illeszti a már ismert üzenetekhez.

use std::collections::BTreeMap;

/// üzenetazonosító -> (szövegblokk sorszáma -> szöveg).
pub type BlockMap = BTreeMap<u32, String>;
pub type LiveTexts = BTreeMap<String, BlockMap>;

#[derive(Default)]
pub struct LiveStream {
    blocks: LiveTexts,
    cached_snapshot: Option<LiveTexts>,
    snapshot_valid: bool,
}

impl LiveStream {
    pub fn new() -> Self {
        Self::default()
    }

    fn changed(&mut self) {
        self.snapshot_valid = false;
        self.cached_snapshot = None;
    }

    /// Új szövegrészlet hozzáfűzése.
    pub fn delta(&mut self, message_id: &str, ordinal: u32, delta: &str) {
        if message_id.trim().is_empty() || delta.is_empty() {
            return;
        }
        self.blocks
            .entry(message_id.to_string())
            .or_default()
            .entry(ordinal)
            .or_default()
            .push_str(delta);
        self.changed();
    }

    /// A lezárt szövegblokk végleges szövege (a delták helyébe).
    pub fn set_text(&mut self, message_id: &str, ordinal: u32, text: &str) {
        if message_id.trim().is_empty() {
            return;
        }
        if text.is_empty() {
            if let Some(map) = self.blocks.get_mut(message_id) {
                map.remove(&ordinal);
                if map.is_empty() {
                    self.blocks.remove(message_id);
                }
                self.changed();
            }
            return;
        }
        self.blocks
            .entry(message_id.to_string())
            .or_default()
            .insert(ordinal, text.to_string());
        self.changed();
    }

    /// Egy üzenet élő szövegének eldobása (amikor a szerver már eltárolta).
    pub fn remove(&mut self, message_id: &str) {
        if self.blocks.remove(message_id).is_some() {
            self.changed();
        }
    }

    pub fn has(&self, message_id: &str) -> bool {
        self.blocks.contains_key(message_id)
    }

    pub fn ids(&self) -> Vec<String> {
        self.blocks.keys().cloned().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn clear(&mut self) {
        if !self.blocks.is_empty() {
            self.changed();
        }
        self.blocks.clear();
    }

    /// Pillanatkép a megjelenítéshez; None, ha épp nincs élő szöveg.
    pub fn snapshot(&mut self) -> Option<&LiveTexts> {
        if self.blocks.is_empty() {
            return None;
        }
        if !self.snapshot_valid {
            self.cached_snapshot = Some(self.blocks.clone());
            self.snapshot_valid = true;
        }
        self.cached_snapshot.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deltas_assemble_per_block_in_order() {
        let mut live = LiveStream::new();
        live.delta("m1", 1, "második ");
        live.delta("m1", 0, "Első ");
        live.delta("m1", 0, "mondat.");
        live.delta("m1", 1, "blokk.");
        let snap = live.snapshot().unwrap();
        assert_eq!("Első mondat.", snap["m1"][&0]);
        assert_eq!("második blokk.", snap["m1"][&1]);
    }

    #[test]
    fn final_text_overrides_deltas_and_remove_clears() {
        let mut live = LiveStream::new();
        live.delta("m1", 0, "részlet");
        live.set_text("m1", 0, "Végleges szöveg.");
        assert_eq!("Végleges szöveg.", live.snapshot().unwrap()["m1"][&0]);
        live.remove("m1");
        assert!(live.is_empty());
        assert!(live.snapshot().is_none());
    }
}
