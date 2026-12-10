//! The identity invariant: the generated preview crate at default options renders, on every plane of every frame,
//! the same bytes as the registry `Bake` of `pixelfx_effects::fx`, at default options and at a non-default seed.

mod common;

use common::*;
use pixelfx::core::painter::Layer;
use pixelfx::core::render::frame_count;
use pixelfx_studio::preview::build_preview;
use pixelfx_studio::scan::{fx_dir, scan};
use pixelfx_studio::supervisor::Supervisor;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// What the sample must cover, by name: draw-only and sim, a chain, `screen_meta!`, `layers_fn`, `geometry`,
/// `thread_local`/`LazyLock`, and the two the design names.
const BASE: &[(&str, &str)] = &[
    ("explosions/big-explosion", "sim, 4 layers, thread-local rig"),
    ("impacts/impact-frame", "sim, constants in Meta"),
    ("moves/arrow-shot", "chain"),
    ("transitions/iris", "screen_meta!"),
    ("fire/fire-tornado", "draw-only, layers_fn"),
    ("projectiles/laser-bolt", "geometry"),
    ("explosions/small-explosion", "geometry, sim"),
    ("lightning/tesla-coil", "thread_local"),
    ("scifi/force-field", "draw-only, LazyLock"),
    ("pickups/gem-spin", "draw-only, thread_local"),
];

fn layers_key(l: &[Layer]) -> String {
    l.iter().map(|l| l.name()).collect::<Vec<_>>().join("+")
}

/// The base sample plus, for each `meta.layers` combination of the catalogue it lacks, the cheapest effect with it.
fn sample() -> Vec<(String, String)> {
    let all = pixelfx_effects::fx::all();
    let mut have: BTreeSet<String> = BASE.iter().map(|(id, _)| layers_key(pixelfx_effects::fx::get(id).unwrap().meta.layers)).collect();
    let mut out: Vec<(String, String)> = BASE.iter().map(|(id, why)| (id.to_string(), why.to_string())).collect();
    let mut cheapest: BTreeMap<String, (f64, &str)> = BTreeMap::new();
    for (id, e) in all {
        let m = &e.meta;
        // chains pull in the whole registry crate: keep them to the one in the base sample
        if id.starts_with("moves/") {
            continue;
        }
        let cost = m.size[0] * m.size[1] * frame_count(m, m.fps) as f64;
        let c = cheapest.entry(layers_key(m.layers)).or_insert((cost, id));
        if cost < c.0 {
            *c = (cost, id);
        }
    }
    for (key, (_, id)) in cheapest {
        if have.insert(key.clone()) {
            out.push((id.to_string(), format!("layers {key}")));
        }
    }
    out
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
    // the sample covers what the design lists and every layers combination of the catalogue
    let combos: BTreeSet<String> = pixelfx_effects::fx::all().iter().map(|(_, e)| layers_key(e.meta.layers)).collect();
    let covered: BTreeSet<String> = sample.iter().map(|(id, _)| layers_key(pixelfx_effects::fx::get(id).unwrap().meta.layers)).collect();
    assert_eq!(covered, combos);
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
    let kinds = |id: &str| {
        let e = pixelfx_effects::fx::get(id).unwrap();
        (e.create.is_some(), e.meta.geometry.is_some(), e.meta.layers_fn.is_some())
    };
    assert!(ids.iter().any(|id| kinds(id).0) && ids.iter().any(|id| !kinds(id).0), "sims and draw-only");
    assert!(ids.iter().any(|id| kinds(id).1), "geometry");
    assert!(ids.iter().any(|id| kinds(id).2), "layers_fn");
    assert!(ids.contains(&"moves/arrow-shot") && ids.contains(&"transitions/iris"));
    assert!(scan(&fx_dir(&repo())).len() == 244);
}
