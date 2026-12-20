//! `studio_check` on a `_lib.rs` compiles the whole effects crate: an error in any effect fails it, whether or not
//! the helper map knows that effect uses the helper.

mod common;

use common::*;
use pixelfx_studio::host_bridge::check_crate_build;
use pixelfx_studio::host_tools::BuildStatus;
use pixelfx_studio::project::Project;
use pixelfx_studio::rpc::CancelToken;

#[test]
fn the_crate_check_fails_for_an_effect_the_helper_map_does_not_know() {
    if !have_cargo() {
        return;
    }
    let g = nested_game("helper-check");
    let p = Project::open(&g.dir).unwrap();
    let ok = check_crate_build(&p, &CancelToken::default());
    assert_eq!(ok.status, BuildStatus::Ok, "{ok:?}");

    // a mounted effect that reaches the helper by a path the map does not read, and is wrong
    let other = "use pixelfx::core::*;\n\npub static EFFECT: Effect = Effect {\n    meta: Meta { name: \"Other\", canvas: fixed!(size: [32.0, 24.0], origin: [16.0, 12.0]), duration: 0.5, fps: 10.0, options: \"{}\", ..Meta::DEFAULT },\n    draw: Some(draw),\n    ..Effect::EMPTY\n};\n\nfn draw(p: &mut Painter<'_>, _t: f64, _o: &Opts) {\n    p.disc(0.0, 0.0, crate::fx::weapons::lib_::base_radius() + \"x\", hex(\"#ff8800\"), 0.9);\n}\n";
    std::fs::write(g.rust().join("fx/src/fx/weapons/other.rs"), other).unwrap();
    let index = g.read("rust/fx/src/fx/index.rs").replace("    #[path = \"sword.rs\"]", "    #[path = \"other.rs\"]\n    pub mod other;\n    #[path = \"sword.rs\"]");
    std::fs::write(g.rust().join("fx/src/fx/index.rs"), index).unwrap();
    let bad = check_crate_build(&p, &CancelToken::default());
    assert_eq!(bad.status, BuildStatus::Failed, "{bad:?}");
    assert!(bad.errors.iter().any(|e| e.file.as_deref().is_some_and(|f| f.ends_with("weapons/other.rs")) && e.line > 0), "{:?}", bad.errors);

    // and an error in the helper itself is reported in the helper file
    std::fs::remove_file(g.rust().join("fx/src/fx/weapons/other.rs")).unwrap();
    let index = g.read("rust/fx/src/fx/index.rs").replace("    #[path = \"other.rs\"]\n    pub mod other;\n", "");
    std::fs::write(g.rust().join("fx/src/fx/index.rs"), index).unwrap();
    let lib = g.read("rust/fx/src/fx/weapons/_lib.rs").replace("BASE_R\n", "BASE_R + \"x\"\n");
    std::fs::write(g.rust().join("fx/src/fx/weapons/_lib.rs"), lib).unwrap();
    let bad = check_crate_build(&p, &CancelToken::default());
    assert_eq!(bad.status, BuildStatus::Failed, "{bad:?}");
    assert!(bad.errors.iter().any(|e| e.file.as_deref().is_some_and(|f| f.ends_with("weapons/_lib.rs"))), "{:?}", bad.errors);
}
