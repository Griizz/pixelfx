mod common;

use common::*;
use pixelfx_studio::preview::{build_preview, generate, shared_target_dir, Source};
use pixelfx_studio::scan::EffectEntry;
use pixelfx_studio::rewrite::{apply_edits, TextEdit};

/// A scratch effect file under `target/studio-tests/`, as the id `scratch/<name>`.
fn scratch(name: &str, src: &str) -> EffectEntry {
    let dir = repo().join("target/studio-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.rs"));
    std::fs::write(&path, src).unwrap();
    EffectEntry { id: format!("scratch/{name}"), path, lib_paths: Vec::new(), draft: false }
}

const HEAD: &str = "use pixelfx::core::*;\npub static EFFECT: Effect = Effect { meta: Meta { name: \"s\", canvas: fixed!(size: [8.0, 8.0], origin: [4.0, 4.0]), options: \"{}\", ..Meta::DEFAULT }, draw: Some(draw), ..Effect::EMPTY };\n";

#[test]
fn a_generated_crate_builds_on_its_own_outside_the_repo_workspace() {
    if !have_cargo() {
        return;
    }
    let entry = fixture("fx_draw");
    let (b, exe) = build(&entry);
    let manifest = std::fs::read_to_string(b.preview.dir.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("\n[workspace]\n"));
    assert!(!manifest.contains("pixelfx-effects"), "no chain, no registry dependency");
    assert!(b.preview.dir.starts_with(repo().join("target/studio")));
    assert!(exe.starts_with(shared_target_dir(&repo())), "{exe:?}");
    assert!(exe.is_file());
    // the effect is copied as written (nothing to rewrite here), into the folder its id names
    assert_eq!(std::fs::read_to_string(b.preview.dir.join("src/fx/fixtures/fx-draw.rs".replace('-', "_"))).unwrap(), std::fs::read_to_string(&entry.path).unwrap());
}

#[test]
fn a_type_error_is_reported_at_the_original_line_and_column() {
    if !have_cargo() {
        return;
    }
    let src = format!("{HEAD}fn draw(p: &mut Painter<'_>, t: f64, _o: &Opts) {{\n    p.px(0.0, 0.0, 0xffff_ffff);\n    let k = 1.5 * t; let s: u8 = true; let _ = (k, s);\n}}\n");
    let entry = scratch("type_error", &src);
    let p = generate(&pixelfx(), &entry).unwrap();
    let r = p.spawn_build().unwrap().finish();
    assert!(!r.success);
    let d = r.first_error().expect("an error");
    assert_eq!(d.source, Source::Effect);
    assert_eq!(d.file.as_deref(), Some(entry.path.as_path()));
    let want_col = src.lines().nth(4).unwrap().find("true").unwrap() + 1;
    assert_eq!((d.line, d.column), (5, want_col), "{}", d.rendered);
    assert_eq!(d.end_column, want_col + "true".len());
    assert!(d.message.contains("mismatched types"));
}

#[test]
fn a_file_with_its_own_error_reports_that_error() {
    if !have_cargo() {
        return;
    }
    let src = format!("{HEAD}fn draw(p: &mut Painter<'_>, _t: f64, _o: &Opts) {{\n    p.px(missing_name, 0.0, 0xffff_ffff);\n}}\n");
    let entry = scratch("own_error", &src);
    let b = build_preview(&pixelfx(), &entry).unwrap();
    assert!(!b.result.success);
    assert_eq!(b.result.first_error().map(|d| d.line), Some(4));
    // a file that does not parse at all still reaches rustc, whose message is the one shown
    let entry = scratch("no_parse", &format!("{HEAD}fn draw( {{\n"));
    let b = build_preview(&pixelfx(), &entry).unwrap();
    assert!(!b.result.success && b.result.first_error().is_some());
}

#[test]
fn a_changed_effect_rebuilds_the_effect_only() {
    if !have_cargo() {
        return;
    }
    let src = format!("{HEAD}fn draw(p: &mut Painter<'_>, t: f64, _o: &Opts) {{\n    p.disc(0.0, 0.0, 2.5 + t, hex(\"#ff8800\"), 0.9);\n}}\n");
    let entry = scratch("literal", &src);
    let (first, _) = build(&entry);
    assert!(first.result.artifacts.iter().any(|a| a.name == "pixelfx"));
    // write-back of one value, then the rebuild a save triggers
    let at = src.find("2.5").unwrap();
    std::fs::write(&entry.path, apply_edits(&src, &[TextEdit { span: at..at + 3, text: "3.5".into() }]).unwrap()).unwrap();
    let (second, _) = build(&entry);
    let fresh = |n: &str| second.result.artifacts.iter().find(|a| a.name == n).map(|a| a.fresh);
    assert_eq!(fresh("pixelfx"), Some(true), "pixelfx must come from the shared target dir: {:?}", second.result.artifacts);
    assert_eq!(fresh("serde_json"), Some(true));
    assert_eq!(fresh("studio-scratch-literal"), Some(false));
}
