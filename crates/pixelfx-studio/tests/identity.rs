//! The identity invariant: the generated preview crate at default options renders, on every plane of every frame,
//! the same bytes as the registry `Bake` of `pixelfx_effects::fx`, at default options and at a non-default seed.

mod common;

use common::*;
use pixelfx_studio::preview::build_preview;
use pixelfx_studio::scan::{fx_dir, scan};
use pixelfx_studio::supervisor::Supervisor;
use std::time::Duration;

/// What the sample must cover, by name: draw-only and sim, a chain, `screen_meta!`, `geometry`,
/// `thread_local`/`LazyLock`, and the two the design names.
const BASE: &[(&str, &str)] = &[
    ("explosions/big-explosion", "sim, 4 layers, thread-local rig"),
    ("impacts/impact-frame", "sim, constants in Meta"),
    ("moves/arrow-shot", "chain"),
    ("transitions/iris", "screen_meta!"),
    ("fire/fire-tornado", "draw-only, option-dependent layers"),
    ("projectiles/laser-bolt", "geometry"),
    ("explosions/small-explosion", "geometry, sim"),
    ("lightning/tesla-coil", "thread_local"),
    ("scifi/force-field", "draw-only, LazyLock"),
    ("pickups/gem-spin", "draw-only, thread_local"),
];

/// The base sample: every kind the design names. Which layers an effect draws on is only known by baking it, and the
/// comparison is plane by plane, so the sample needs one effect per kind, not one per layer combination.
fn sample() -> Vec<(String, String)> {
    BASE.iter().map(|(id, why)| (id.to_string(), why.to_string())).collect()
}

fn check(id: &str) {
    let entry = scan(&fx_dir(&repo())).into_iter().find(|e| e.id == id).unwrap();
    let b = build_preview(&repo(), &entry).unwrap();
    assert!(b.result.success, "{id} did not build:\n{}", b.result.diagnostics.iter().map(|d| d.rendered.as_str()).collect::<String>());
    let mut sup = Supervisor::spawn(b.result.executable.as_ref().unwrap(), Duration::from_secs(120)).unwrap();
    sup.wait_ready(Duration::from_secs(60)).unwrap();
    for (n, seed) in [None, Some(1234.0)].into_iter().enumerate() {
        if let Err(e) = compare_with_registry(id, &mut sup, n as u32 + 1, seed) {
            panic!("{id} seed {seed:?}: {e}");
        }
    }
}

#[test]
fn the_generated_crate_at_defaults_equals_the_registry_bake() {
    if !have_cargo() {
        return;
    }
    let sample = sample();
    eprintln!("identity sample: {}", sample.iter().map(|(id, why)| format!("{id} [{why}]")).collect::<Vec<_>>().join(", "));
    let t = std::time::Instant::now();
    let failures: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = sample
            .iter()
            .map(|(id, why)| {
                s.spawn(move || {
                    let r = std::panic::catch_unwind(|| check(id));
                    r.err().map(|e| format!("{id} ({why}): {}", e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()))
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
    });
    eprintln!("identity: {} effects in {:?}", sample.len(), t.elapsed());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_sample_has_the_kinds_the_design_names() {
    let sample = sample();
    let ids: Vec<&str> = sample.iter().map(|(id, _)| id.as_str()).collect();
    let sim = |id: &str| pixelfx_effects::fx::get(id).unwrap().create.is_some();
    assert!(ids.iter().any(|id| sim(id)) && ids.iter().any(|id| !sim(id)), "sims and draw-only");
    // every effect has a geometry; these two grow their canvas with an option
    assert!(ids.contains(&"projectiles/laser-bolt") && ids.contains(&"explosions/small-explosion"), "geometry");
    assert!(ids.contains(&"moves/arrow-shot") && ids.contains(&"transitions/iris"));
    assert!(scan(&fx_dir(&repo())).len() == 244);
}
