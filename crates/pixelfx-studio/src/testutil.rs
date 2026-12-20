//! Helpers for the unit tests of the editing modules.

use std::path::{Path, PathBuf};

/// A scratch directory, removed when dropped.
pub struct Tmp(pub PathBuf);

impl Tmp {
    pub fn new(name: &str) -> Tmp {
        let d = std::env::temp_dir().join(format!("pixelfx-studio-{name}-{}-{}", std::process::id(), std::thread::current().name().unwrap_or("t").replace("::", "-")));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
    pub fn join(&self, p: impl AsRef<Path>) -> PathBuf {
        self.0.join(p)
    }
    /// Write `text` to `rel`, creating its directories.
    pub fn put(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p
    }
    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.0.join(rel)).unwrap()
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The repository this crate is part of.
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// A game project rooted at `root`: its effects crate `game-fx` in `fx/`, linked as `game_fx` when `linked`.
pub fn game_project(root: &Path, linked: bool) -> crate::project::Project {
    use crate::project::{Kind, Lib, Project};
    let fx_lib = linked.then(|| Lib { package: "game-fx".into(), ident: "game_fx".into(), dep: format!("{{ path = {:?} }}", root.join("fx").display().to_string()) });
    Project { kind: Kind::Game, name: "game".into(), root: root.to_path_buf(), fx_dir: root.join("fx/src/fx"), engine: "{ path = \"/engine\" }".into(), fx_lib, fx_package: "game-fx".into(), effects_lib: None, cli_home: root.to_path_buf(), library: None }
}
