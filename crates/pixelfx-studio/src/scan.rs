//! The effect list: the files under `crates/pixelfx-effects/src/fx`, found by the CLI's rules.

use std::path::{Path, PathBuf};

/// Where the effects live, relative to the repository root.
pub const FX_DIR: &str = "crates/pixelfx-effects/src/fx";

/// One effect file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectEntry {
    /// `category/name`
    pub id: String,
    pub path: PathBuf,
    /// The category's `_lib.rs`, when it has one.
    pub lib_path: Option<PathBuf>,
}

impl EffectEntry {
    pub fn category(&self) -> &str {
        self.id.split_once('/').map_or("", |(c, _)| c)
    }
    pub fn name(&self) -> &str {
        self.id.split_once('/').map_or(&self.id, |(_, n)| n)
    }
}

/// The effects directory of a repository checkout.
pub fn fx_dir(repo: &Path) -> PathBuf {
    repo.join(FX_DIR)
}

/// Directory entry names in byte order of their UTF-16 code units (the CLI's `all_ids_in`).
fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map_or_else(|_| Vec::new(), |rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
    v.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    v
}

/// Every effect under `fx_dir`: a `.rs` file in a category directory, neither starting with `_`. Sorted by id.
pub fn scan(fx_dir: &Path) -> Vec<EffectEntry> {
    let mut out = Vec::new();
    for cat in names(fx_dir) {
        let dir = fx_dir.join(&cat);
        if cat.starts_with('_') || !dir.is_dir() {
            continue;
        }
        let lib = dir.join("_lib.rs");
        let lib_path = lib.is_file().then_some(lib);
        for f in names(&dir) {
            if let Some(name) = f.strip_suffix(".rs") {
                if !f.starts_with('_') {
                    out.push(EffectEntry { id: format!("{cat}/{name}"), path: dir.join(&f), lib_path: lib_path.clone() });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pixelfx-studio-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn only_effect_files_in_category_dirs() {
        let root = tmp("scan");
        for f in ["fire/torch.rs", "fire/_lib.rs", "fire/_helper.rs", "fire/notes.txt", "fire/a-b.rs", "_private/x.rs", "ice/shard.rs"] {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "").unwrap();
        }
        std::fs::write(root.join("index.rs"), "").unwrap();
        let got = scan(&root);
        let ids: Vec<&str> = got.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["fire/a-b", "fire/torch", "ice/shard"]);
        assert_eq!(got[0].lib_path.as_deref(), Some(root.join("fire/_lib.rs").as_path()));
        assert_eq!(got[2].lib_path, None);
        assert_eq!((got[1].category(), got[1].name()), ("fire", "torch"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ids_equal_the_registry() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ids: Vec<String> = scan(&fx_dir(&repo)).into_iter().map(|e| e.id).collect();
        let reg: Vec<String> = pixelfx_effects::fx::all().iter().map(|(id, _)| id.to_string()).collect();
        assert_eq!(ids.len(), 244);
        assert_eq!(ids, reg);
    }
}
