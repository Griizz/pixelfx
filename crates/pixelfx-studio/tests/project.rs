mod common;

use common::*;
use pixelfx_studio::editor::Editor;
use pixelfx_studio::preview::build_preview;
use pixelfx_studio::project::{Kind, Project};
use pixelfx_studio::scan::scan;
use pixelfx_studio::supervisor::{Outcome, Supervisor};
use pixelfx_studio::protocol::Plane;
use std::time::Duration;

#[test]
fn a_game_opens_from_its_root_its_godot_folder_or_inside_its_effects_crate() {
    if !have_cargo() {
        return;
    }
    let g = game("open");
    for from in [g.dir.clone(), g.dir.join("godot"), g.dir.join("rust/fx/src")] {
        let p = Project::open(&from).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
        assert_eq!((p.kind, p.root.as_path(), p.fx_dir.as_path()), (Kind::Game, g.rust().as_path(), g.rust().join("fx/src/fx").as_path()), "{}", from.display());
        assert_eq!(p.name, "fixture-game");
        let ids: Vec<String> = scan(&p.fx_dir).into_iter().map(|e| e.id).collect();
        assert_eq!(ids, ["demo/fx-draw", "demo/linked"]);
    }
}

#[test]
fn a_games_effects_preview_against_its_engine_and_chain_through_its_crate() {
    if !have_cargo() {
        return;
    }
    let g = game("preview");
    let p = Project::open(&g.dir).unwrap();
    let entries = scan(&p.fx_dir);
    let draw = build_preview(&p, &entries[0]).unwrap();
    assert!(draw.result.success, "{}", draw.result.diagnostics.iter().map(|d| d.rendered.as_str()).collect::<String>());
    assert!(!draw.preview.chains);
    let mut sup = Supervisor::spawn(draw.result.executable.as_ref().unwrap(), Duration::from_secs(120)).unwrap();
    sup.wait_ready(Duration::from_secs(60)).unwrap();
    match sup.render_blocking(request(1, &[], &[Plane::Base])).unwrap() {
        Outcome::Done { planes, .. } => assert!(planes.iter().any(|f| !lit(f).is_empty()), "nothing was drawn"),
        other => panic!("{other:?}"),
    }
    let linked = build_preview(&p, &entries[1]).unwrap();
    assert!(linked.result.success, "{}", linked.result.diagnostics.iter().map(|d| d.rendered.as_str()).collect::<String>());
    assert!(linked.preview.chains, "it linked the effects crate");
}

#[test]
fn saving_in_a_game_writes_its_effect_file_and_keeps_scratch_under_its_workspace() {
    if !have_cargo() {
        return;
    }
    let g = game("save");
    let p = Project::open(&g.dir).unwrap();
    let mut ed = Editor::new(&p).unwrap();
    ed.open(&scan(&p.fx_dir)[0]).unwrap();
    assert!(ed.set_option("radius", None, serde_json::json!(5.5)).is_some());
    ed.save();
    assert!(g.read("rust/fx/src/fx/demo/fx-draw.rs").contains("\"radius\": 5.5"));
    assert!(g.rust().join("target/studio/history").is_dir());
}

#[test]
fn a_three_level_effect_previews_with_its_inherited_helpers_and_errors_in_a_lib_map_back() {
    if !have_cargo() {
        return;
    }
    let g = nested_game("nested");
    let p = Project::open(&g.dir).unwrap();
    let entries = scan(&p.fx_dir);
    let by = |id: &str| entries.iter().find(|e| e.id == id).unwrap_or_else(|| panic!("no {id}")).clone();
    assert!(entries.iter().any(|e| e.id == "weapons/guns/smg") && entries.iter().any(|e| e.id == "weapons/sword"));
    let smg = &by("weapons/guns/smg");
    assert_eq!((smg.category(), smg.name(), smg.lib_paths.len()), ("weapons/guns", "smg", 2));
    // `super::super::lib_::base_radius()` and `super::lib_::muzzle()` (which inherits `base_radius`) resolve as written
    let b = build_preview(&p, smg).unwrap();
    assert!(b.result.success, "{}", b.result.diagnostics.iter().map(|d| d.rendered.as_str()).collect::<String>());
    let mut sup = Supervisor::spawn(b.result.executable.as_ref().unwrap(), Duration::from_secs(120)).unwrap();
    sup.wait_ready(Duration::from_secs(60)).unwrap();
    let area = |sup: &mut Supervisor| match sup.render_blocking(request(1, &[], &[Plane::Base])).unwrap() {
        Outcome::Done { planes, .. } => planes.iter().map(|f| lit(f).len()).max().unwrap_or(0),
        other => panic!("{other:?}"),
    };
    let smg_area = area(&mut sup);
    assert!(smg_area > 0, "nothing was drawn");
    // a glob import of the folder's lib, one level up
    let sword = build_preview(&p, &by("weapons/sword")).unwrap();
    assert!(sword.result.success, "{}", sword.result.diagnostics.iter().map(|d| d.rendered.as_str()).collect::<String>());
    let mut sup2 = Supervisor::spawn(sword.result.executable.as_ref().unwrap(), Duration::from_secs(120)).unwrap();
    sup2.wait_ready(Duration::from_secs(60)).unwrap();
    assert!(area(&mut sup2) > 0);
    // a mistake in the inherited lib is reported in that file, at its line
    let lib = g.rust().join("fx/src/fx/weapons/guns/_lib.rs");
    std::fs::write(&lib, "pub use super::super::lib_::*;\n\npub fn muzzle() -> f64 {\n    let bad: u8 = true;\n    base_radius() + 1.0\n}\n").unwrap();
    let broken = build_preview(&p, smg).unwrap();
    assert!(!broken.result.success);
    let d = broken.result.first_error().expect("an error");
    assert_eq!((d.source, d.file.as_deref(), d.line), (pixelfx_studio::preview::Source::Lib, Some(lib.as_path()), 4), "{}", d.rendered);
}
