//! A helper extraction at the end of an agent turn: a new `_lib.rs` that two effects use must be mounted by the
//! game's `index.rs`, and a revert of the turn must take it out again. With the real `pixelfx` binary
//! (`target/release/pixelfx`; SKIPPED when it is not built) and `cargo build --offline` of the game's effects crate.

mod common;

use common::repo;
use pixelfx_studio::create::{cli_path, cli_status, CliStatus};
use pixelfx_studio::editor::Editor;
use pixelfx_studio::history::{Indexed, Scope};
use pixelfx_studio::project::Project;
use std::process::Command;

/// Whether the real CLI is built and newer than its sources; says SKIPPED when not (a stale one ignores `PIXELFX_FX_DIR`).
fn cli_ready() -> bool {
    match cli_status(&repo()) {
        CliStatus::Ready(_) => true,
        CliStatus::Missing => {
            eprintln!("SKIPPED: {} is not built (cargo build --release -p pixelfx-effects)", cli_path(&repo()).display());
            false
        }
        CliStatus::Stale { newer } => {
            eprintln!("SKIPPED: {} is older than {} (cargo build --release -p pixelfx-effects)", cli_path(&repo()).display(), newer.display());
            false
        }
    }
}

fn builds(g: &common::Game, name: &str) {
    let target = repo().join("target/studio/game-tests").join(name);
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())).args(["build", "--offline", "--manifest-path"]).arg(g.rust().join("fx/Cargo.toml")).env("CARGO_TARGET_DIR", target).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_turn_that_extracts_a_lib_gets_it_mounted_and_a_revert_takes_it_out_again() {
    if !cli_ready() {
        return;
    }
    let g = common::game("helper-extraction");
    let p = Project::open(&g.rust()).unwrap();
    let index = |p: &Project| {
        let mut cmd = Command::new(cli_path(&p.cli_home));
        cmd.arg("index");
        p.cli_env(&mut cmd);
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    };
    index(&p);
    let mut ed = Editor::new(&p).unwrap();
    let fx = p.fx_dir.clone();
    let (draw, linked) = (fx.join("demo/fx-draw.rs"), fx.join("demo/linked.rs"));
    let (draw_before, linked_before) = (std::fs::read_to_string(&draw).unwrap(), std::fs::read_to_string(&linked).unwrap());

    // the agent's turn: a `_lib.rs` for the folder and two effects that use it
    let pending = ed.history_mut().begin("Extract a helper", &Scope::tree()).unwrap();
    std::fs::write(fx.join("demo/_lib.rs"), "pub fn bonus() -> f64 {\n    1.0\n}\n").unwrap();
    for (f, before) in [(&draw, &draw_before), (&linked, &linked_before)] {
        std::fs::write(f, format!("{before}\npub fn bonus() -> f64 {{\n    super::lib_::bonus()\n}}\n")).unwrap();
    }
    let n = ed.history_mut().finish(pending).unwrap().expect("the turn changed files");

    // the end of the turn: the registry mounts the new lib, and the crate builds with it
    assert_eq!(ed.history().reindex_if_needed(n), Indexed::Ran);
    let mounted = g.read("rust/fx/src/fx/index.rs");
    assert!(mounted.contains("#[path = \"_lib.rs\"]\n        pub mod lib_;") || mounted.contains("#[path = \"_lib.rs\"]\n    pub mod lib_;"), "{mounted}");
    builds(&g, "helper-extraction");

    // the revert removes the helper and the registry follows
    let r = ed.revert(n, false).unwrap();
    assert_eq!(r.index, Indexed::Ran);
    assert!(!fx.join("demo/_lib.rs").exists());
    assert_eq!((std::fs::read_to_string(&draw).unwrap(), std::fs::read_to_string(&linked).unwrap()), (draw_before, linked_before));
    assert!(!g.read("rust/fx/src/fx/index.rs").contains("pub mod lib_;"), "the registry no longer mounts it");
    builds(&g, "helper-extraction");
}

#[test]
fn a_draft_filled_by_a_later_turn_gets_mounted_and_a_revert_of_that_turn_unmounts_it() {
    if !cli_ready() {
        return;
    }
    let g = common::game("draft-fill");
    let p = Project::open(&g.rust()).unwrap();
    let index = |p: &Project| {
        let mut cmd = Command::new(cli_path(&p.cli_home));
        cmd.arg("index");
        p.cli_env(&mut cmd);
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    };
    index(&p);
    let mut ed = Editor::new(&p).unwrap();
    let draft = p.fx_dir.join("sparks/pop.rs");
    let mounts = |g: &common::Game| g.read("rust/fx/src/fx/index.rs").contains("sparks/pop");

    // the creation turn leaves the placeholder empty
    let pending = ed.history_mut().begin("New effect sparks/pop", &Scope::tree()).unwrap();
    std::fs::create_dir_all(draft.parent().unwrap()).unwrap();
    std::fs::write(&draft, "").unwrap();
    let created = ed.history_mut().finish(pending).unwrap().unwrap();
    ed.history().reindex_if_needed(created);
    assert!(!mounts(&g), "an empty file is not mounted");
    builds(&g, "draft-fill");

    // a second turn writes the effect
    let pending = ed.history_mut().begin("Write it", &Scope::tree()).unwrap();
    std::fs::copy(p.fx_dir.join("demo/fx-draw.rs"), &draft).unwrap();
    let filled = ed.history_mut().finish(pending).unwrap().unwrap();
    assert_eq!(ed.history().reindex_if_needed(filled), Indexed::Ran);
    assert!(mounts(&g), "{}", g.read("rust/fx/src/fx/index.rs"));
    builds(&g, "draft-fill");

    // reverting it empties the file: the registry drops it and the crate still builds
    let r = ed.revert(filled, false).unwrap();
    assert_eq!(r.index, Indexed::Ran);
    assert_eq!(std::fs::read_to_string(&draft).unwrap(), "");
    assert!(!mounts(&g));
    builds(&g, "draft-fill");
}
