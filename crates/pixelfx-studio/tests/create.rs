//! Creating an effect with the real `pixelfx` binary (`target/release/pixelfx`; the tests say SKIPPED when it is not
//! built) in a scratch repository: Studio's name rule against the CLI's, the scaffolds `new` writes with and without
//! `--loop`, and a revert that puts the tracked files back. The logic around the CLI is tested with a stand-in in
//! `src/create.rs`.

mod common;

use common::repo;
use pixelfx_studio::create::{cli_path, valid_part, Creation, Finished, NewEffect};
use pixelfx_studio::edit::hash;
use pixelfx_studio::editor::Editor;
use pixelfx_studio::scan::{fx_dir, scan, FX_DIR};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

/// A scratch repository: one effect, and (with `tracked`) the README and catalog of this repository, which the CLI's
/// `index` rewrites.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str, tracked: bool) -> Option<Scratch> {
        let real = cli_path(&repo());
        if !real.is_file() {
            eprintln!("SKIPPED: {} is not built (cargo build --release -p pixelfx-effects)", real.display());
            return None;
        }
        let dir = std::env::temp_dir().join(format!("pixelfx-studio-create-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let put = |rel: &str, text: &[u8]| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        put(&format!("{FX_DIR}/fire/torch.rs"), b"// torch\n");
        put(&format!("{FX_DIR}/index.rs"), b"");
        std::fs::create_dir_all(dir.join("target/release")).unwrap();
        std::fs::copy(&real, dir.join("target/release/pixelfx")).unwrap();
        if tracked {
            put("README.md", &std::fs::read(repo().join("README.md")).unwrap());
            put("docs/CATALOG.md", &std::fs::read(repo().join("docs/CATALOG.md")).unwrap());
        }
        let s = Scratch(dir);
        if tracked {
            // the registry, catalog and README as this binary writes them: what a revert's `index` gives back
            let out = s.cli(&["index"]);
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        }
        Some(s)
    }

    fn cli(&self, args: &[&str]) -> std::process::Output {
        Command::new(cli_path(&self.0)).args(args).current_dir(&self.0).env("PIXELFX_ROOT", &self.0).output().unwrap()
    }

    fn tracked(&self) -> Vec<Option<u64>> {
        [&format!("{FX_DIR}/index.rs"), "README.md", "docs/CATALOG.md"].iter().map(|r| std::fs::read(self.0.join(r)).ok().map(|b| hash(&b))).collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn create(ed: &mut Editor, s: &Scratch, category: &str, name: &str, looping: bool) -> Finished {
    let mut c = Creation::start(ed, &s.0, NewEffect { category: category.into(), name: name.into(), looping }).unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(done) = c.poll(ed) {
            return done;
        }
        assert!(Instant::now() < end, "the CLI did not end");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn studio_refuses_the_names_the_cli_refuses_and_only_those() {
    let Some(s) = Scratch::new("names", false) else { return };
    let names = ["frost-ring", "a", "2-fast", "-x-", "a--b", "x1", "Frost", "frost ring", "frost_ring", "a/b", "", "é", "ab.rs", "UPPER", "x\ty"];
    for name in names {
        let out = s.cli(&["new", &format!("fire/{name}")]);
        assert_eq!(valid_part(name), out.status.success(), "`{name}`: the CLI said {:?}: {}", out.status.code(), String::from_utf8_lossy(&out.stderr));
    }
    for category in ["Fire", "fire-2", "", "fire ice"] {
        let out = s.cli(&["new", &format!("{category}/probe")]);
        assert_eq!(valid_part(category), out.status.success(), "category `{category}`");
    }
}

#[test]
fn a_scaffold_with_and_without_loop_and_a_revert_of_each() {
    let Some(s) = Scratch::new("flow", true) else { return };
    let base = s.tracked();
    assert!(base.iter().all(Option::is_some));
    let mut ed = Editor::new(&s.0).unwrap();

    assert!(matches!(create(&mut ed, &s, "fire", "ember", false), Finished::Created { entry: Some(1), .. }));
    assert!(matches!(create(&mut ed, &s, "fire", "glint", true), Finished::Created { entry: Some(2), .. }));
    let shot = std::fs::read_to_string(s.0.join(FX_DIR).join("fire/ember.rs")).unwrap();
    let looped = std::fs::read_to_string(s.0.join(FX_DIR).join("fire/glint.rs")).unwrap();
    assert!(shot.contains("loop_: false") && shot.contains("name: \"Ember\""), "{shot}");
    assert!(looped.contains("loop_: true") && looped.contains("name: \"Glint\""), "{looped}");
    assert_ne!(shot, looped, "--loop picks the looping template");
    let ids: Vec<String> = scan(&fx_dir(&s.0)).into_iter().map(|e| e.id).collect();
    assert_eq!(ids, ["fire/ember", "fire/glint", "fire/torch"]);
    assert_eq!(ed.history().entries().iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), ["New effect fire/ember", "New effect fire/glint"]);

    // the registry lists the new effects; an existing id is refused with the CLI's words
    let registry = std::fs::read_to_string(s.0.join(FX_DIR).join("index.rs")).unwrap();
    assert!(registry.contains("\"fire/ember\"") && registry.contains("\"fire/glint\""));
    let again = s.cli(&["new", "fire/ember"]);
    assert_eq!(again.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&again.stderr).ends_with("fire/ember.rs already exists\n"), "{}", String::from_utf8_lossy(&again.stderr));

    ed.revert(2, false).unwrap();
    assert!(!s.0.join(FX_DIR).join("fire/glint.rs").exists() && s.0.join(FX_DIR).join("fire/ember.rs").exists());
    ed.revert(1, false).unwrap();
    assert!(!s.0.join(FX_DIR).join("fire/ember.rs").exists());
    assert_eq!(s.tracked(), base, "index.rs, README.md and docs/CATALOG.md are byte for byte what they were");
}
