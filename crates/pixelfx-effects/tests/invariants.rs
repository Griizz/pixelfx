//! Invariants of every effect's bake, over 3 seeds and the looks `pixelfx check` tries (design item 31): nothing is
//! drawn outside `meta.layers_for`, frame counts and sizes follow the look's plan, draw-only frames come out the same
//! in any order and on any thread, and a canvas sized by `meta.geometry` leaves its outermost pixels empty.
//!
//! The whole matrix is baked once, in parallel over looks (`results`); each test reports its own failures.

use pixelfx::core::actor::stock_actor;
use pixelfx::core::bake::Bake;
use pixelfx::core::fx::{js_string, Effect, Frame, Opts};
use pixelfx::core::js::Json;
use pixelfx::core::painter::Layer;
use pixelfx::core::render::{frame_count, instance, RenderOpts};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

const SEEDS: [f64; 3] = [2.0, 3.0, 7.0];

/// Failures found, one list per test.
#[derive(Default)]
struct Failures {
    layers: Vec<String>,
    plan: Vec<String>,
    any_order: Vec<String>,
    edges: Vec<String>,
}

impl Failures {
    fn append(&mut self, o: Failures) {
        self.layers.extend(o.layers);
        self.plan.extend(o.plan);
        self.any_order.extend(o.any_order);
        self.edges.extend(o.edges);
    }
}

/// One look of one effect: its id, what changed from the defaults, and its options (seed set per bake).
struct Look {
    id: &'static str,
    fx: &'static Effect,
    with: String,
    opts: Opts,
}

/// The default look plus the option looks of `option_looks` in `src/cli/check.rs` (same rule, kept in step by
/// hand as the CLI lives in the binary): one option changed at a time, a number (not `seed`) at half and twice its
/// default, or only 1 when the default is 0; a flag flipped. Effects with an actor get the stock one, as `check`.
fn looks(id: &'static str, fx: &'static Effect) -> Vec<Look> {
    let meta = &fx.meta;
    let defaults = meta.options();
    let mut base = Opts::from_json(defaults.clone());
    if meta.actor != 0 {
        base.actor = Some(stock_actor(if meta.actor == 2 { 2 } else { 1 }));
    }
    let mut changes: Vec<(String, Json)> = Vec::new();
    for (k, v) in defaults.as_object().unwrap_or(&[]) {
        match *v {
            Json::Num(_) if k == "seed" => {}
            Json::Num(x) => {
                if x == 0.0 {
                    changes.push((k.clone(), Json::Num(1.0)));
                } else {
                    changes.push((k.clone(), Json::Num(x * 0.5)));
                    changes.push((k.clone(), Json::Num(x * 2.0)));
                }
            }
            Json::Bool(b) => changes.push((k.clone(), Json::Bool(!b))),
            _ => {}
        }
    }
    let mut out = vec![Look { id, fx, with: "default look".into(), opts: base.clone() }];
    for (k, v) in changes {
        let mut opts = base.clone();
        let with = format!("with {k} {}", js_string(&v));
        opts.set(&k, v);
        out.push(Look { id, fx, with, opts });
    }
    out
}

/// The listed layers of a frame, hashed: equal frames hash equal, and any differing pixel changes it.
fn frame_hash(f: &Frame, layers: &[Layer]) -> u64 {
    let mut h = DefaultHasher::new();
    for &l in layers {
        l.name().hash(&mut h);
        f.pixels(l).hash(&mut h);
    }
    h.finish()
}

/// The first layer with anything in the canvas's outermost row or column: a colour layer any alpha, the light any
/// colour.
fn edge_drawn(f: &Frame) -> Option<(Layer, usize, usize)> {
    let (w, h) = (f.w, f.h);
    for l in Layer::ALL {
        let px = f.pixels(l);
        if px.is_empty() {
            continue;
        }
        let drawn = |c: u32| if l == Layer::Light { c & 0xff_ffff != 0 } else { c >> 24 != 0 };
        let border = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
        for (x, y) in border {
            if drawn(px[y * w + x]) {
                return Some((l, x, y));
            }
        }
    }
    None
}

/// Bake one look at one seed and check it, adding what fails to `out`.
fn check_bake(look: &Look, seed: f64, out: &mut Failures) {
    let (fx, meta) = (look.fx, &look.fx.meta);
    let at = format!("{} {} seed {seed}", look.id, look.with);
    let mut o = look.opts.clone();
    o.set("seed", seed);
    let ro = RenderOpts { options: Some(o), ..Default::default() };

    let mut bake = Bake::new(fx, &ro);
    let listed = bake.layers();
    let (w, h) = bake.size();
    let n = bake.frames();

    // the plan: the look's geometry when the effect has one, else the fixed canvas of meta
    let placed = instance(fx, &ro);
    let origin = [placed.options.num("x"), placed.options.num("y")];
    let (size, want_origin, want_n) = match meta.geometry {
        Some(g) => {
            let g = g(&placed.options);
            (g.size, g.origin, g.frames)
        }
        None => (meta.size, meta.origin, frame_count(meta, bake.fps())),
    };
    if [w as f64, h as f64] != size || origin != want_origin || n != want_n {
        out.plan.push(format!("{at}: bakes {w}x{h} at {origin:?}, {n} frames; plan is {size:?} at {want_origin:?}, {want_n} frames"));
    }
    if bake.len() != n {
        out.plan.push(format!("{at}: iterator holds {} frames, frames() says {n}", bake.len()));
    }

    let draw_only = fx.create.is_none();
    let mut hashes = Vec::with_capacity(if draw_only { n } else { 0 });
    let (mut count, mut unlisted, mut edge) = (0, false, false);
    while let Some(layers) = bake.next() {
        let f = bake.frame();
        if !unlisted {
            if let Some(l) = bake.unlisted() {
                out.layers.push(format!("{at}: frame {count} draws on {}, not in {:?}", l.name(), listed.iter().map(|l| l.name()).collect::<Vec<_>>()));
                unlisted = true;
            }
        }
        let shapes_ok = f.w == w && f.h == h && layers.len() == listed.len() && layers.iter().zip(listed).all(|((l, px), m)| l == m && px.len() == w * h * 4);
        if !shapes_ok {
            out.plan.push(format!("{at}: frame {count} is not {w}x{h} on {listed:?}"));
        }
        if meta.geometry.is_some() && !edge {
            if let Some((l, x, y)) = edge_drawn(f) {
                out.edges.push(format!("{at}: frame {count} draws on the canvas edge at ({x}, {y}) on {}", l.name()));
                edge = true;
            }
        }
        if draw_only {
            hashes.push(frame_hash(f, listed));
        }
        count += 1;
    }
    if count != n {
        out.plan.push(format!("{at}: yields {count} frames, frames() says {n}"));
    }
    if !draw_only {
        return;
    }

    // draw-only: `frame_at` in reverse on one thread
    let mut back = Bake::new(fx, &ro);
    for i in (0..n).rev() {
        if frame_hash(back.frame_at(i), listed) != hashes[i] {
            out.any_order.push(format!("{at}: frame_at({i}) painted in reverse order differs from the {i}th step"));
            break;
        }
    }
    if let Some(l) = back.unlisted() {
        out.layers.push(format!("{at}: frame_at draws on {}, not listed", l.name()));
    }

    // ... and interleaved over two threads, each with its own bake painting every other frame
    let halves: Vec<Vec<(usize, u64)>> = std::thread::scope(|s| {
        let ro = &ro;
        let jobs: Vec<_> = (0..2)
            .map(|k| {
                s.spawn(move || {
                    let mut b = Bake::new(fx, ro);
                    (k..n).step_by(2).map(|i| (i, frame_hash(b.frame_at(i), listed))).collect()
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    if let Some((i, _)) = halves.iter().flatten().find(|&&(i, hh)| hh != hashes[i]) {
        out.any_order.push(format!("{at}: frame_at({i}) painted interleaved on two threads differs from the {i}th step"));
    }
}

/// Every look of every effect at every seed, checked once for all the tests.
static RESULTS: LazyLock<Failures> = LazyLock::new(check_all);

fn check_all() -> Failures {
    let all: Vec<Look> = pixelfx_effects::fx::all().iter().flat_map(|&(id, fx)| looks(id, fx)).collect();
    let next = AtomicUsize::new(0);
    let found = Mutex::new(Failures::default());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let mut mine = Failures::default();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(look) = all.get(i) else { break };
                    for seed in SEEDS {
                        if let Err(e) = catch_unwind(AssertUnwindSafe(|| check_bake(look, seed, &mut mine))) {
                            let msg = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                            mine.plan.push(format!("{} {} seed {seed}: panicked: {msg}", look.id, look.with));
                        }
                    }
                }
                found.lock().unwrap().append(mine);
            });
        }
    });
    let mut f = found.into_inner().unwrap();
    for v in [&mut f.layers, &mut f.plan, &mut f.any_order, &mut f.edges] {
        v.sort();
    }
    f
}

fn report(what: &str, fails: &[String]) {
    assert!(fails.is_empty(), "{} {what}:\n{}", fails.len(), fails.join("\n"));
}

/// Nothing is drawn on a layer `meta.layers_for` the look's options doesn't list, by `step` or `frame_at`.
#[test]
fn draws_only_on_listed_layers() {
    report("bakes draw on an unlisted layer", &RESULTS.layers);
}

/// A bake yields `frames()` frames of `size()` on exactly its layers, and size, origin and frame count follow the
/// look's plan: `meta.geometry` of its options when the effect has one, else the fixed `meta` canvas.
#[test]
fn frames_and_sizes_follow_the_plan() {
    report("bakes miss their plan", &RESULTS.plan);
}

/// A draw-only effect's `frame_at(i)` is its `i`th `step` frame, painted in reverse order or interleaved over two
/// threads: no state carries from one frame to the next.
#[test]
fn draw_only_frames_paint_in_any_order() {
    report("draw-only bakes differ by paint order", &RESULTS.any_order);
}

/// An effect sized by `meta.geometry` leaves the outermost row and column of its faded canvas empty on every layer.
#[test]
fn geometry_canvas_leaves_its_edge_empty() {
    report("geometry bakes draw on the canvas edge", &RESULTS.edges);
}
