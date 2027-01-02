//! Cross-platform versioned save/load slot persistence with strict slot
//! sanitization, size quotas, and atomic writes.
use crate::library::atomic;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const MAX_SLOTS: usize = 16;
pub const MAX_SLOT_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SaveEnvelope {
    pub version: u32,
    pub updated_at: u64,
    pub data: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SaveMeta {
    pub version: u32,
    pub updated_at: u64,
    pub bytes: usize,
}

pub fn valid_slot(slot: &str) -> bool {
    (1..=32).contains(&slot.len())
        && slot.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Slot store backed either by a sandboxed disk directory (interactive desktop
/// & standalone builds) or pure in-memory storage (headless probe & tests).
#[derive(Default)]
pub struct SaveStore {
    root: Option<PathBuf>,
    memory: BTreeMap<String, Vec<u8>>,
}

impl SaveStore {
    pub fn memory() -> Self {
        Self::default()
    }

    pub fn directory(dir: PathBuf) -> Self {
        Self { root: Some(dir), memory: BTreeMap::new() }
    }

    pub fn for_project(project_root: &Path, standalone: bool, title: &str) -> Self {
        if standalone {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut h = DefaultHasher::new();
            title.hash(&mut h);
            let dir = crate::library::data_dir(&crate::library::home().join("Documents"), "Saves")
                .join(format!("game-{:016x}", h.finish()));
            Self::directory(dir)
        } else {
            Self::directory(project_root.join(".forge").join("saves"))
        }
    }

    fn slot_path(&self, slot: &str) -> Option<PathBuf> {
        self.root.as_ref().map(|r| r.join(format!("{slot}.json")))
    }

    pub fn keys(&self) -> Vec<String> {
        if let Some(root) = &self.root {
            let mut out = Vec::new();
            if let Ok(entries) = fs::read_dir(root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file()
                        && path.extension().and_then(|e| e.to_str()) == Some("json")
                        && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                        && valid_slot(stem)
                    {
                        out.push(stem.to_owned());
                    }
                }
            }
            out.sort();
            out
        } else {
            self.memory.keys().cloned().collect()
        }
    }

    pub fn set(&mut self, slot: &str, data: Value, version: u32) -> Result<bool> {
        ensure!(valid_slot(slot), "Invalid save slot name");
        let envelope = SaveEnvelope { version: version.max(1), updated_at: now_secs(), data };
        let encoded = serde_json::to_vec(&envelope)?;
        ensure!(encoded.len() <= MAX_SLOT_BYTES, "Save slot exceeds 256 KiB limit");

        let existing = self.keys();
        if !existing.iter().any(|k| k == slot) {
            ensure!(existing.len() < MAX_SLOTS, "Save slot limit reached");
        }

        if let Some(path) = self.slot_path(slot) {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            atomic(&path, &encoded)?;
        } else {
            self.memory.insert(slot.to_owned(), encoded);
        }
        Ok(true)
    }

    fn read_raw(&self, slot: &str) -> Option<Vec<u8>> {
        if !valid_slot(slot) {
            return None;
        }
        if let Some(path) = self.slot_path(slot) {
            let meta = fs::metadata(&path).ok()?;
            if !meta.is_file() || meta.len() as usize > MAX_SLOT_BYTES {
                return None;
            }
            fs::read(path).ok()
        } else {
            self.memory.get(slot).cloned()
        }
    }

    pub fn get(&self, slot: &str) -> Option<Value> {
        let raw = self.read_raw(slot)?;
        serde_json::from_slice::<SaveEnvelope>(&raw).ok().map(|e| e.data)
    }

    pub fn meta(&self, slot: &str) -> Option<SaveMeta> {
        let raw = self.read_raw(slot)?;
        let bytes = raw.len();
        let env = serde_json::from_slice::<SaveEnvelope>(&raw).ok()?;
        Some(SaveMeta { version: env.version, updated_at: env.updated_at, bytes })
    }

    pub fn del(&mut self, slot: &str) -> bool {
        if !valid_slot(slot) {
            return false;
        }
        if let Some(path) = self.slot_path(slot) {
            fs::remove_file(path).is_ok()
        } else {
            self.memory.remove(slot).is_some()
        }
    }

    pub fn clear(&mut self) {
        if let Some(root) = &self.root {
            for slot in self.keys() {
                let _ = fs::remove_file(root.join(format!("{slot}.json")));
            }
        } else {
            self.memory.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn disk_save_roundtrip_version_and_deletion() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut store = SaveStore::directory(tmp.path().join("saves"));
        assert!(store.keys().is_empty());
        assert!(store.set("slot_1", json!({"hp": 80, "level": 3, "items": ["key"]}), 2)?);
        assert_eq!(store.keys(), vec!["slot_1"]);
        assert_eq!(store.get("slot_1"), Some(json!({"hp": 80, "level": 3, "items": ["key"]})));
        let meta = store.meta("slot_1").unwrap();
        assert_eq!(meta.version, 2);
        assert!(meta.bytes > 20);
        // Re-open from disk to prove durability
        let reopened = SaveStore::directory(tmp.path().join("saves"));
        assert_eq!(reopened.get("slot_1"), Some(json!({"hp": 80, "level": 3, "items": ["key"]})));
        assert!(store.del("slot_1"));
        assert!(store.get("slot_1").is_none());
        Ok(())
    }

    #[test]
    fn rejects_path_traversal_oversize_and_slot_overflow() -> Result<()> {
        let mut store = SaveStore::memory();
        for bad in ["", "../etc", "a/b", "slot.json", "a b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"] {
            assert!(store.set(bad, json!(1), 1).is_err(), "should reject {bad}");
        }
        let huge = "x".repeat(MAX_SLOT_BYTES + 10);
        assert!(store.set("big", json!(huge), 1).is_err());
        for i in 0..MAX_SLOTS {
            assert!(store.set(&format!("s{i}"), json!(i), 1)?);
        }
        assert!(store.set("overflow", json!(99), 1).is_err());
        // Overwriting an existing slot stays allowed at capacity.
        assert!(store.set("s0", json!(123), 1)?);
        store.clear();
        assert!(store.keys().is_empty());
        Ok(())
    }
}
