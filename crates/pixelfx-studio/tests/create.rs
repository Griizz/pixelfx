//! What the agent is told to run for a new effect, against the real `pixelfx` binary (`target/release/pixelfx`; the tests
//! say SKIPPED when it is not built): Studio's name rule against the CLI's, and the index command of the creation
//! message in a game with a nested folder. The logic around the turn is tested in `src/create.rs` and `tests/sessions.rs`.

mod common;

use common::repo;
use pixelfx_studio::create::{cli_path, cli_status, make_folder, valid_part, validate, Invalid, NewEffect};
use pixelfx_studio::host_tools::index_command;
use pixelfx_studio::project::{Kind, Project};
use pixelfx_studio::scan::{scan, tree, FX_DIR};
use std::path::PathBuf;
use std::process::Command;

/// Whether `target/release/pixelfx` is built and current; prints SKIPPED when it is not.
fn cli_ready() -> bool {
    match cli_status(&repo()).explain() {
        None => true,
        Some(why) => {
            eprintln!("SKIPPED: the CLI is not usable ({why}); cargo build --release -p pixelfx-effects");
            false
        }
    }
}

/// A scratch repository with one effect and the real CLI.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Option<Scratch> {
        let real = cli_path(&repo());
        if !cli_ready() {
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

/// Studio's module and link rules against the CLI's `new` in a game's effects directory, on one table: `setup` files
/// (`->` makes a symlink to the folder after it), then the id.
#[test]
fn studio_refuses_the_module_names_and_links_the_cli_refuses_and_only_those() {
    let real = cli_path(&repo());
    if !cli_ready() {
        return;
    }
    let table: &[(&[&str], &str)] = &[
        (&[], "fire/ember"),
        (&[], "fire/self"),
        (&[], "fire/super"),
        (&[], "fire/crate"),
        (&[], "fire/loop"),
        (&[], "fire/2-fast"),
        (&["fire/_lib.rs"], "fire/lib-"),
        (&[], "fire/lib-"),
        (&["fire/a_b.rs"], "fire/a-b"),
        (&["fire/a-b.rs"], "fire/a-b"),
        (&["fire/guns/x.rs"], "fire/guns"),
        (&["fire/guns.rs"], "fire/guns/x"),
        (&["fire/guns/_lib.rs"], "fire/guns"),
        (&["a_b/y.rs"], "a-b/x"),
        // a clash already in the tree: the index refuses whatever is added
        (&["fire/a-b.rs", "fire/a_b.rs"], "fire/ember"),
        (&["fire/guns.rs", "fire/guns/x.rs"], "weapons/ember"),
        (&["fire/_lib.rs", "fire/lib-.rs"], "fire/ember"),
        (&["deep/er/_lib.rs", "deep/er/lib-.rs"], "fire/ember"),
        (&["fire/Bad.rs"], "fire/ember"),
        (&["Bad/x.rs"], "fire/ember"),
        (&["fire/a b.rs"], "fire/ember"),
        (&["fire/ok_name.rs", "fire/fine-name.rs"], "fire/ember"),
        (&["other/x.rs", "fire->other"], "fire/ember"),
        (&["other/x.rs", "fire/deep->other"], "fire/deep/ember"),
    ];
    for (i, (setup, id)) in table.iter().enumerate() {
        let dir = std::env::temp_dir().join(format!("pixelfx-studio-create-rules-{}-{i}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fx = dir.join("fx");
        std::fs::create_dir_all(&fx).unwrap();
        for f in *setup {
            if let Some((link, to)) = f.split_once("->") {
                std::fs::create_dir_all(fx.join(link).parent().unwrap()).unwrap();
                std::os::unix::fs::symlink(fx.join(to), fx.join(link)).unwrap();
            } else {
                std::fs::create_dir_all(fx.join(f).parent().unwrap()).unwrap();
                std::fs::write(fx.join(f), "// x\n").unwrap();
            }
        }
        let (folder, name) = id.rsplit_once('/').unwrap();
        let req = NewEffect { folder: folder.into(), name: name.into(), looping: false, description: "d".into(), references: Vec::new() };
        let studio = validate(&req, &tree(&fx), Kind::Game);
        let out = Command::new(&real).args(["new", id]).env("PIXELFX_FX_DIR", &fx).current_dir(&dir).output().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(studio.is_ok(), out.status.success(), "{setup:?} {id}: Studio said {studio:?}, the CLI {:?}: {}", out.status.code(), String::from_utf8_lossy(&out.stderr));
    }
}

#[test]
fn a_symlinked_folder_is_refused_for_an_effect_and_for_a_folder_and_nothing_is_written_through_it() {
    let dir = std::env::temp_dir().join(format!("pixelfx-studio-create-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (fx, outside) = (dir.join("fx"), dir.join("outside"));
    std::fs::create_dir_all(fx.join("other")).unwrap();
    std::fs::write(fx.join("other/x.rs"), "// x\n").unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, fx.join("fire")).unwrap();
    let req = NewEffect { folder: "fire".into(), name: "ember".into(), looping: false, description: "d".into(), references: Vec::new() };
    assert!(matches!(validate(&req, &tree(&fx), Kind::Game), Err(Invalid::Link(_))));
    let req = NewEffect { folder: "fire/deep".into(), ..req };
    assert!(matches!(validate(&req, &tree(&fx), Kind::Game), Err(Invalid::Link(_))));
    let project = Project::pixelfx(&dir);
    let project = Project { kind: Kind::Game, fx_dir: fx.clone(), ..project };
    let err = make_folder(&project, &tree(&fx), "fire/deep").unwrap_err();
    assert!(err.contains("link"), "{err}");
    assert!(!outside.join("deep").exists());
    assert!(std::fs::read_dir(&outside).unwrap().next().is_none(), "nothing went through the link");
    let _ = std::fs::remove_dir_all(&dir);
}

// -- a game

/// A fixture game whose CLI is the real one in this repository; `None` (SKIPPED) when it is not built.
fn game_project(name: &str) -> Option<(common::Game, Project)> {
    if !cli_ready() {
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
    // a space in the path: the command of the message must survive it
    let Some((g, p)) = game_project("create index") else { return };
    let nested = p.fx_dir.join("weapons/guns/smg.rs");
    std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
    std::fs::copy(p.fx_dir.join("demo/fx-draw.rs"), &nested).unwrap();
    // exactly the text of the creation message, as the agent's shell runs it from the project root
    let out = Command::new("sh").arg("-c").arg(index_command(&p)).current_dir(&p.root).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let index = g.read("rust/fx/src/fx/index.rs");
    assert!(index.contains("\"weapons/guns/smg\"") && index.contains("\"demo/fx-draw\"") && !index.contains("pub mod categories;"), "{index}");
    let ids: Vec<String> = scan(&p.fx_dir).into_iter().map(|e| e.id).collect();
    assert_eq!(ids, ["demo/fx-draw", "demo/linked", "weapons/guns/smg"]);
    builds(&g, "index");
}
