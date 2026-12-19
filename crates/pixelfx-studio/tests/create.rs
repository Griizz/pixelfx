//! What the agent is told to run for a new effect, against the real `pixelfx` binary (`target/release/pixelfx`; the tests
//! say SKIPPED when it is not built): Studio's name rule against the CLI's, and the index command of the creation
//! message in a game with a nested folder. The logic around the turn is tested in `src/create.rs` and `tests/sessions.rs`.

mod common;

use common::repo;
use pixelfx_studio::create::{cli_path, valid_part};
use pixelfx_studio::project::{Kind, Project};
use pixelfx_studio::scan::{scan, FX_DIR};
use std::path::PathBuf;
use std::process::Command;

/// A scratch repository with one effect and the real CLI.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Option<Scratch> {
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
        Some(Scratch(dir))
    }

    fn cli(&self, args: &[&str]) -> std::process::Output {
        Command::new(cli_path(&self.0)).args(args).current_dir(&self.0).env_remove("PIXELFX_FX_DIR").env("PIXELFX_ROOT", &self.0).output().unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn studio_refuses_the_names_the_cli_refuses_and_only_those() {
    let Some(s) = Scratch::new("names") else { return };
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

// -- a game

/// A fixture game whose CLI is the real one in this repository; `None` (SKIPPED) when it is not built.
fn game_project(name: &str) -> Option<(common::Game, Project)> {
    if !cli_path(&repo()).is_file() {
        eprintln!("SKIPPED: {} is not built (cargo build --release -p pixelfx-effects)", cli_path(&repo()).display());
        return None;
    }
    let g = common::game(name);
    let p = Project::open(&g.rust()).expect("the fixture game opens");
    assert_eq!(p.kind, Kind::Game);
    assert!(p.library.is_some(), "the library effects come from this checkout");
    Some((g, p))
}

/// `cargo build --offline` of the game's effects crate: the registry and every copied file compile.
fn builds(g: &common::Game, name: &str) {
    let target = repo().join("target/studio/game-tests").join(name);
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["build", "--offline", "--manifest-path"])
        .arg(g.rust().join("fx/Cargo.toml"))
        .env("CARGO_TARGET_DIR", target)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn the_index_command_of_the_creation_message_lists_an_effect_the_agent_wrote_in_a_nested_folder() {
    let Some((g, p)) = game_project("create-index") else { return };
    let nested = p.fx_dir.join("weapons/guns/smg.rs");
    std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
    std::fs::copy(p.fx_dir.join("demo/fx-draw.rs"), &nested).unwrap();
    // as the agent runs it: the CLI of the pixelfx checkout, pointed at the game's effects
    let mut cmd = Command::new(cli_path(&p.cli_home));
    cmd.arg("index");
    p.cli_env(&mut cmd);
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let index = g.read("rust/fx/src/fx/index.rs");
    assert!(index.contains("\"weapons/guns/smg\"") && index.contains("\"demo/fx-draw\"") && !index.contains("pub mod categories;"), "{index}");
    let ids: Vec<String> = scan(&p.fx_dir).into_iter().map(|e| e.id).collect();
    assert_eq!(ids, ["demo/fx-draw", "demo/linked", "weapons/guns/smg"]);
    builds(&g, "index");
}
