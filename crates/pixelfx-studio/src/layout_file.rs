//! The dock layout on disk: one JSON file under `target/studio/`, the only thing Studio stores outside the preview
//! crates and the session history. A missing or unreadable file is no layout, never an error.

use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};

pub fn path(repo: &Path) -> PathBuf {
    crate::preview::studio_dir(repo).join("layout.json")
}

/// Write `value` to `path` so a reader never sees half of it.
pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, path)
}

/// The saved value, or `None` when there is none or it does not parse as a `T`.
pub fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pixelfx-studio-layout-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_saved_layout_loads_back_and_replaces_the_old_one() {
        let dir = tmp("roundtrip");
        let p = dir.join("nested/layout.json");
        save(&p, &json!({"version": 1, "a": [1, 2]})).unwrap();
        save(&p, &json!({"version": 2})).unwrap();
        assert_eq!(load::<Value>(&p), Some(json!({"version": 2})));
        assert!(!p.with_extension("json.tmp").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_or_broken_file_is_no_layout() {
        let dir = tmp("broken");
        let p = dir.join("layout.json");
        assert_eq!(load::<Value>(&p), None);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&p, "{not json").unwrap();
        assert_eq!(load::<Value>(&p), None);
        std::fs::write(&p, "[1]").unwrap();
        assert_eq!(load::<std::collections::BTreeMap<String, u8>>(&p), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_file_lives_under_target_studio() {
        assert_eq!(path(Path::new("/r")), Path::new("/r/target/studio/layout.json"));
    }
}
