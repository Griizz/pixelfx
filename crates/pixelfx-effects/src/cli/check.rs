//! Check effects for the mistakes eyes miss (port of tools/check.mjs): missing meta, drawing outside the canvas (a warning),
//! one-shots that don't end clean, loops with a seam, randomness that isn't seeded, controls that change nothing.
//! Slow frames are noted only with `--timing`: they depend on the machine's load.
//!
//!   pixelfx check              every effect
//!   pixelfx check fire ui/level-up
//!   pixelfx check --timing fire
//!   pixelfx check --extremes fire   also bake every Num and Count control at its min and max

use super::fxlib::*;
use pixelfx::core::act::{create_act, pose_at, ActDraw, Key};
use pixelfx::core::actor::stock_actor;
use pixelfx::core::bake::Bake;
use pixelfx::core::emission::layer_emit;
use pixelfx::core::fx::{clear_frame, create_frame, create_fx, painter_for, resolve_options, Control, ControlKind, Effect, Frame, Opts};
use pixelfx::core::js::{self, Json};
use pixelfx::core::painter::Layer;
use pixelfx::core::render::{canvas, Canvas, RenderOpts};
use pixelfx::core::rig::{shortfall, Pose, PV};
use pixelfx::core::scene::BACKDROPS;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// How far past its canvas a look is baked to measure the overshoot; a drawing that reaches it is clipped there.
const REACH: usize = 256;

/// The seeds the default look is baked at to find how far it draws: other seeds throw particles elsewhere.
const SEEDS: [f64; 4] = [1.0, 2.0, 3.0, 7.0];

/// stack of a check worker: effects draw in deep recursion on some paths, and a spawned thread gets less than main
const WORKER_STACK: usize = 16 << 20;

/// Calls in an effect's source that make its frames differ from run to run.
const NONDETERMINISM: &[&str] = &["thread_rng", "rand::random", "getrandom", "RandomState", "SystemTime", "Instant::now"];

fn draw_at(fx: &Effect, origin: [f64; 2], t: f64, frame: &mut Frame, o: &Opts) {
    clear_frame(frame);
    let mut p = painter_for(frame);
    p.place(origin[0], origin[1], false, 0.0);
    if let Some(db) = fx.draw_back {
        db(&mut p, t, o);
    }
    (fx.draw.expect("draw"))(&mut p, t, o);
}

const POSE_KEYS: &str = "x y crouch lean twist turn yaw hx hy fx fy fz bx by bz ffx ffy fbx fby fzz bzz weapon sa two offWeapon sb armsFront toeF toeB face ghost wl wz pull nocked";

/// `q[k] ?? d` as a number.
fn pn(q: &Pose, k: &str, d: f64) -> f64 {
    match q.get(k) {
        None | Some(PV::Undef) => d,
        Some(v) => v.num(),
    }
}
fn hands(q: &Pose) -> [f64; 4] {
    [pn(q, "fx", 7.0), pn(q, "fy", -14.0), pn(q, "bx", -8.0), pn(q, "by", -14.0)]
}

/// An act: its data makes sense, and the body doesn't teleport when no key asked it to.
fn check_act(fx: &'static Effect, errs: &mut Vec<String>, notes: &mut Vec<String>) {
    let meta = &fx.meta;
    let a = (fx.act.unwrap())();
    let ns = js::num_to_string;
    let k: &[Key] = match &a.poses {
        Some(k) if !k.is_empty() => k,
        _ => return errs.push("act.poses is empty".into()),
    };
    let known: Vec<&str> = POSE_KEYS.split(' ').collect();
    for (i, key) in k.iter().enumerate() {
        if i > 0 && key.t < k[i - 1].t {
            errs.push(format!("act keys out of order at {}", ns(key.t)));
        }
        for (n, _) in &key.pose.0 {
            if !known.contains(n) {
                errs.push(format!("act key at {}: unknown pose field \"{n}\"", ns(key.t)));
            }
        }
    }
    // arms don't stretch: a hand asked to go further than it can falls short of where the effect needs it
    for key in k {
        let short = shortfall(&key.pose);
        if short > 3.5 {
            notes.push(format!("act: at t = {} a hand falls {} px short of where the pose wants it: step the body in", ns(key.t), js::to_fixed(short, 0)));
            break;
        }
    }
    let (first, last, d) = (k[0].t, k[k.len() - 1].t, meta.duration);
    for h in &a.hits {
        if !(h.t >= first && h.t <= js::max(last, d)) {
            errs.push(format!("act hit at {} is outside the act", ns(h.t)));
        }
        if let Some(stop) = h.stop.filter(|s| *s > 0.3) {
            notes.push(format!("act hit at {} freezes for {} s: past 0.3 s it reads as a stall", ns(h.t), ns(stop)));
        }
    }
    if meta.loop_ {
        if last != d {
            errs.push(format!("a loop's poses end at its duration ({}), not {}", ns(d), ns(last)));
        }
        if k.iter().find(|key| key.t >= 0.0).map(|key| key.t) != Some(0.0) {
            errs.push("a loop's poses need a key at t = 0".into());
        } else {
            let (pa, pb) = (pose_at(k, 0.0), pose_at(k, d));
            let (ha, hb) = (hands(&pa), hands(&pb));
            let mut all: Vec<f64> = (0..4).map(|i| (ha[i] - hb[i]).abs()).collect();
            all.push((pn(&pa, "crouch", 0.0) - pn(&pb, "crouch", 0.0)).abs());
            all.push((pn(&pa, "x", 0.0) - pn(&pb, "x", 0.0)).abs());
            let seam = js::max_n(&all);
            if seam > 2.0 {
                notes.push(format!("act's loop has a seam: the body jumps {} px from its last pose to its first", js::to_fixed(seam, 0)));
            }
        }
    } else if last < d - 1e-3 && last < 0.0 {
        errs.push("an act's poses end before the effect starts".into());
    }
    // the smooth stretches: a hand moving more than this in one 12 fps step is a pop nobody asked for
    for i in 1..k.len() {
        let (t0, t1, how) = (k[i - 1].t, k[i].t, k[i].how);
        if how == Some("snap") || t1 - t0 < 1.0 / 12.0 {
            continue;
        }
        let mut t = t0;
        while t < t1 - 1.0 / 12.0 {
            let (p, q) = (hands(&pose_at(k, t)), hands(&pose_at(k, t + 1.0 / 12.0)));
            let dd = js::max(js::hypot(p[0] - q[0], p[1] - q[1]), js::hypot(p[2] - q[2], p[3] - q[3]));
            if dd > 30.0 {
                notes.push(format!("act: a hand jumps {} px in one step at t = {}: add a key or mark it \"snap\"", js::to_fixed(dd, 0), js::to_fixed(t, 2)));
                break;
            }
            t += 1.0 / 12.0;
        }
    }
    // it runs, ends and doesn't throw
    let mut o = Opts::new();
    o.set("x", 100.0).set("y", 100.0);
    let mut inst = create_act(fx, &o);
    let mut f = create_frame(400, 300, 0, 0);
    let mut i = 0;
    while i < 900 && !inst.done() {
        inst.update(1.0 / 30.0);
        if i % 3 == 0 {
            clear_frame(&mut f);
            inst.draw(&mut f, ActDraw::default());
        }
        i += 1;
    }
    if !meta.loop_ && !inst.done() {
        errs.push("the act never ends".into());
    }
}

/// What the frames of one effect showed.
struct Scan {
    max_px: usize,
    ms: Vec<f64>,
}

fn color_px(f: &Frame) -> usize {
    f.color.iter().filter(|c| **c >> 24 != 0).count()
}

fn light_px(f: &Frame) -> usize {
    f.light.iter().filter(|c| **c & 0xffffff != 0).count()
}

impl Scan {
    /// maxPx of the frame just drawn.
    fn see(&mut self, f: &Frame) {
        self.max_px = self.max_px.max(color_px(f)).max(light_px(f));
    }
}

fn median_note(ms: &mut [f64], timing: bool, notes: &mut Vec<String>) {
    if !timing {
        return;
    }
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = ms[ms.len() >> 1];
    if med > 4.0 {
        notes.push(format!("slow: {} ms a frame", js::to_fixed(med, 1)));
    }
}

/// An effect of this binary and its source text.
type Loaded = (&'static Effect, String);
type Load = fn(&str) -> Result<Loaded, String>;

fn load_source(id: &str) -> Result<Loaded, String> {
    let fx = load_effect(id)?;
    let file = pjoin(&[&fx_dir(), &format!("{id}.rs")]);
    let src = std::fs::read_to_string(&file).map_err(|_| format!("ENOENT: no such file or directory, open '{file}'"))?;
    Ok((fx, src))
}

fn check(id: &str, load: Load, timing: bool, extremes: bool, errs: &mut Vec<String>, notes: &mut Vec<String>) -> Result<(), String> {
    let (fx, src) = load(id)?;
    check_fx(fx, &src, timing, extremes, errs, notes)
}

/// Everything `check` finds in one effect whose source is `src`.
fn check_fx(fx: &'static Effect, src: &str, timing: bool, extremes: bool, errs: &mut Vec<String>, notes: &mut Vec<String>) -> Result<(), String> {
    let meta = &fx.meta;
    // the canvas of the default look
    let Canvas { size, origin, .. } = canvas(fx, &RenderOpts::default(), meta.fps);
    // meta
    if meta.name.is_empty() {
        errs.push("meta.name missing".into());
    }
    let desc_len = meta.desc.encode_utf16().count();
    if desc_len < 12 {
        errs.push("meta.desc missing or too short".into());
    }
    if desc_len > 180 {
        notes.push(format!("desc is {desc_len} chars (keep it under 180)"));
    }
    if meta.tags.is_empty() {
        errs.push("meta.tags missing".into());
    }
    if size.iter().any(|v| v.fract() != 0.0 || !v.is_finite() || *v < 8.0 || *v > 1024.0) {
        errs.push("canvas size must be [w, h], whole pixels 8..1024".into());
    }
    if !(meta.duration > 0.0 && meta.duration <= 12.0) {
        errs.push("meta.duration must be 0..12 s".into());
    }
    if !BACKDROPS.contains(&meta.bg) {
        errs.push(format!("meta.bg must be one of {}", BACKDROPS.join(", ")));
    }
    let defaults = meta.options();
    let taken: Vec<&str> = defaults.as_object().unwrap_or(&[]).iter().map(|(k, _)| k.as_str()).filter(|k| ["x", "y", "flip", "angle", "light"].contains(k)).collect();
    if !taken.is_empty() {
        errs.push(format!("option {} is reserved for placement and glow: rename it", taken.join(", ")));
    }
    errs.extend(control_errors(&defaults, meta.controls));
    if let Some(pat) = NONDETERMINISM.iter().find(|p| src.contains(*p)) {
        errs.push(format!("uses {pat}: use rng/rand/burst/cycle so frames repeat"));
    }
    if fx.act.is_some() {
        check_act(fx, errs, notes);
    }
    if !errs.is_empty() {
        return Err(errs.join("; "));
    }

    let (w, h) = (size[0] as usize, size[1] as usize);
    let mut frame = create_frame(w, h, 0, 0);
    let mut opts = Opts::from_json(defaults.clone());
    if matches!(opts.get("seed"), None | Some(Json::Null)) {
        opts.set("seed", 1.0);
    }
    if meta.actor != 0 {
        opts.actor = Some(stock_actor(if meta.actor == 2 { 2 } else { 1 }));
    }
    let d = meta.duration;
    let n = js::max(2.0, js::round(d * meta.fps)) as usize;
    let nf = n as f64;
    let mut s = Scan { max_px: 0, ms: Vec::new() };
    if fx.create.is_none() {
        let at = |i: usize| if meta.loop_ { ((i % n) as f64 / nf) * d } else { (i as f64 / nf) * d };
        for i in 0..=n {
            let t0 = Instant::now();
            draw_at(fx, origin, at(i), &mut frame, &opts);
            s.ms.push(t0.elapsed().as_secs_f64() * 1000.0);
            s.see(&frame);
        }
        if s.max_px == 0 {
            errs.push("draws nothing".into());
        }
        // one-shots end clean
        if !meta.loop_ {
            draw_at(fx, origin, d, &mut frame, &opts);
            let left = color_px(&frame);
            if left > 0 {
                notes.push(format!("{left} px still drawn at t = duration: one-shots should end empty"));
            }
        }
        // loops have no seam: stepping from the last frame back to the first changes no more than a normal step
        if meta.loop_ {
            let mut shots = Vec::with_capacity(n);
            for i in 0..n {
                draw_at(fx, origin, (i as f64 / nf) * d, &mut frame, &opts);
                shots.push(frame.color.clone());
            }
            let step = |a: &[u32], b: &[u32]| a.iter().zip(b).filter(|(x, y)| x != y).count();
            let mut diffs: Vec<usize> = (0..n - 1).map(|i| step(&shots[i], &shots[i + 1])).collect();
            diffs.sort();
            let typical = diffs.get((diffs.len() as f64 * 0.9).floor() as usize).copied().unwrap_or(0);
            let seam = step(&shots[n - 1], &shots[0]);
            if seam > (typical * 2).max(12) {
                notes.push(format!("loop seam: {seam} px change from the last frame to the first (a normal step is {typical})"));
            }
        }
        // any palette works: a short one (resampled by resolve_options, as create_fx does) leaves no holes; a
        // palette index past the end of a short ramp panics where JS drew with an undefined color
        let mut holes = 0;
        let mut short = Opts::new();
        short.set("palette", Json::Arr(["#141024", "#5a3c8c", "#c8a0f0", "#ffffff"].iter().map(|c| Json::Str(c.to_string())).collect()));
        let short = resolve_options(meta, &short);
        for i in 0..=8 {
            let t = (i as f64 / 8.0) * d * (if meta.loop_ { 0.999 } else { 1.0 });
            if let Err(e) = catch_unwind(AssertUnwindSafe(|| draw_at(fx, origin, t, &mut frame, &short))) {
                if !panic_text(&*e).contains("index out of bounds") {
                    resume_unwind(e);
                }
                holes += 1;
            }
        }
        if holes > 0 {
            errs.push(format!("{holes} pixels drawn with an undefined color when given a 4-step palette: use fit(o.palette, n)"));
        }
        // deterministic: the same t twice gives the same frame
        let tt = d * 0.37;
        draw_at(fx, origin, tt, &mut frame, &opts);
        let once = frame.color.clone();
        draw_at(fx, origin, tt, &mut frame, &opts);
        if once != frame.color {
            errs.push("not deterministic: the same t drew different frames".into());
        }
        median_note(&mut s.ms, timing, notes);
    } else {
        // a simulation: step it in order, as a game would, and check every frame
        let mut run = |seed: Json, s: &mut Scan| -> Vec<Vec<u32>> {
            let mut o = Opts::new();
            o.set("x", origin[0]).set("y", origin[1]);
            if let Json::Obj(kv) = &opts.json {
                for (k, v) in kv {
                    o.json.set(k.clone(), v.clone());
                }
            }
            o.json.set("seed", seed);
            o.actor = opts.actor.clone();
            let mut inst = create_fx(fx, &o);
            let mut shots = Vec::with_capacity(n + 1);
            for i in 0..=n {
                if i > 0 {
                    inst.update(1.0 / meta.fps);
                }
                clear_frame(&mut frame);
                let t0 = Instant::now();
                inst.draw(&mut frame, None);
                s.ms.push(t0.elapsed().as_secs_f64() * 1000.0);
                shots.push(frame.color.clone());
                s.see(&frame);
            }
            shots
        };
        let seed = opts.get("seed").cloned().unwrap_or(Json::Null);
        let a = run(seed.clone(), &mut s);
        let b = run(seed, &mut s);
        if s.max_px == 0 {
            errs.push("draws nothing".into());
        }
        if a != b {
            errs.push("not deterministic: two runs with the same seed differ".into());
        }
        if !meta.loop_ {
            let last = &a[a.len() - 1];
            let left = last.iter().filter(|c| **c >> 24 != 0).count();
            if left > 0 {
                notes.push(format!("{left} px still drawn at t = duration: one-shots should end empty"));
            }
        }
        median_note(&mut s.ms, timing, notes);
    }
    spill_warnings(fx, &opts, &defaults, extremes, errs, notes);
    check_controls(fx, &opts, &defaults, errs);
    if fx.create.is_none() {
        check_paint_order(fx, &opts, errs);
    }
    Ok(())
}

/// How far a frame holds pixels past a `w` x `h` canvas it was baked into with `m` px around it, per side (left, top,
/// right, bottom), over every layer: a colour pixel with any alpha, or any light. Only the drawn box of each layer is
/// read, and in it only the cells outside the canvas.
fn overshoot(f: &Frame, w: usize, h: usize, m: usize) -> [usize; 4] {
    let (x1, y1) = (m + w, m + h);
    let mut over = [0; 4];
    for layer in Layer::ALL {
        let Some(r) = f.drawn_box(layer) else { continue };
        let px = f.pixels(layer);
        let lit = |c: u32| if layer == Layer::Light { c & 0xffffff != 0 } else { c >> 24 != 0 };
        let (bx0, bx1) = (r.x as usize, (r.x + r.w) as usize);
        for y in r.y as usize..(r.y + r.h) as usize {
            // rows of the canvas: the cells left and right of it; the rows above and below: all of them
            let spans = if (m..y1).contains(&y) { [(bx0, bx1.min(m)), (bx0.max(x1), bx1)] } else { [(bx0, bx1), (0, 0)] };
            for (a, b) in spans {
                for x in a..b {
                    if lit(px[y * f.w + x]) {
                        let d = [m.saturating_sub(x), m.saturating_sub(y), (x + 1).saturating_sub(x1), (y + 1).saturating_sub(y1)];
                        for (o, d) in over.iter_mut().zip(d) {
                            *o = (*o).max(d);
                        }
                    }
                }
            }
        }
    }
    over
}

/// The look of `opts` baked with `REACH` px around its canvas: its size, and per side how far any frame draws past it.
fn look_overshoot(fx: &'static Effect, opts: &Opts) -> ([usize; 2], [usize; 4]) {
    let mut bake = Bake::new(fx, &RenderOpts { options: Some(opts.clone()), margin: Some(REACH), ..Default::default() });
    let size = [bake.size().0 - REACH * 2, bake.size().1 - REACH * 2];
    let mut over = [0; 4];
    while bake.step() {
        for (o, d) in over.iter_mut().zip(overshoot(bake.frame(), size[0], size[1], REACH)) {
            *o = (*o).max(d);
        }
    }
    (size, over)
}

/// `what` drew past the canvas: the sides and how far, or None when it stays inside.
fn spill_message(what: &str, size: [usize; 2], over: [usize; 4]) -> Option<String> {
    let sides: Vec<String> = ["left", "top", "right", "bottom"]
        .iter()
        .zip(over)
        .filter(|(_, n)| *n > 0)
        .map(|(side, n)| if n >= REACH { format!("{REACH}+ px past the {side}") } else { format!("{n} px past the {side}") })
        .collect();
    (!sides.is_empty()).then(|| format!("{what}: {} of the {}x{} canvas", sides.join(", "), size[0], size[1]))
}

/// The looks `--extremes` bakes: each Num and Count control at its min and max.
fn extreme_looks(defaults: &Json, controls: &[Control]) -> Vec<(String, f64)> {
    let nums: Vec<Control> = controls.iter().filter(|c| matches!(c.kind, ControlKind::Num { .. } | ControlKind::Count { .. } | ControlKind::Glow)).copied().collect();
    option_looks(defaults, &nums).into_iter().filter_map(|(k, v)| if let Json::Num(x) = v { Some((k, x)) } else { None }).collect()
}

/// A drawing outside its canvas: the default look at seeds 1, 2, 3 and 7 and at its own default seed and, with
/// `extremes`, each Num and Count control at its min and max (other options default, seed 1), each baked with a
/// margin so the overshoot shows. A pixel on any layer past the canvas is a warning naming the seed, side and distance: the canvas is a
/// fit of the effect's reach, and what lies outside is cut off. Screen effects draw to a screen that clips by
/// design and are exempt. A look that panics is an error.
fn spill_warnings(fx: &'static Effect, opts: &Opts, defaults: &Json, extremes: bool, errs: &mut Vec<String>, warns: &mut Vec<String>) {
    if fx.meta.screen {
        return;
    }
    let at = |seed: f64| {
        let mut o = opts.clone();
        o.set("seed", seed);
        o
    };
    // the look the effect ships with is baked too, whatever its seed
    let own = match opts.get("seed") {
        Some(Json::Num(x)) if !SEEDS.contains(x) => Some(*x),
        _ => None,
    };
    for seed in SEEDS.into_iter().chain(own) {
        let (size, over) = look_overshoot(fx, &at(seed));
        warns.extend(spill_message(&format!("seed {}", js::num_to_string(seed)), size, over));
    }
    if extremes {
        for (k, x) in extreme_looks(defaults, fx.meta.controls) {
            let mut o = at(1.0);
            o.set(&k, x);
            let what = format!("{k} = {} (seed 1)", js::num_to_string(x));
            match catch_unwind(AssertUnwindSafe(|| look_overshoot(fx, &o))) {
                Ok((size, over)) => warns.extend(spill_message(&what, size, over)),
                Err(e) => errs.push(format!("{what}: panics: {}", panic_text(&*e).split('\n').next().unwrap_or(""))),
            }
        }
    }
}

/// A control whose varied looks all bake exactly the default look's frames changes nothing: an error. One bake per
/// look at the default seed, compared by a hash of every frame's pixels on every layer.
fn check_controls(fx: &'static Effect, opts: &Opts, defaults: &Json, errs: &mut Vec<String>) {
    let looks = option_looks(defaults, fx.meta.controls);
    if looks.is_empty() {
        return;
    }
    let base = look_hash(fx, opts);
    let mut moved: Vec<(String, bool)> = Vec::new();
    for (k, v) in looks {
        let mut o = opts.clone();
        o.set(&k, v);
        let differs = look_hash(fx, &o) != base;
        match moved.iter_mut().find(|(n, _)| *n == k) {
            Some((_, m)) => *m |= differs,
            None => moved.push((k, differs)),
        }
    }
    for (k, m) in moved {
        if !m {
            errs.push(format!("control {k} changes nothing at min and max"));
        }
    }
}

/// A draw-only effect paints a frame from its time alone: the default look baked in order (`step`) and baked in
/// reverse on another thread (`frame_at`, so no thread-local cache carries over) gives the same pixels. A hash of
/// each frame's layers is compared. This sees state kept per thread (`thread_local!`); state shared by the whole
/// process (a `static` cache) is the same on both threads and goes unseen.
fn check_paint_order(fx: &'static Effect, opts: &Opts, errs: &mut Vec<String>) {
    let ro = RenderOpts { options: Some(opts.clone()), ..Default::default() };
    let hash = |bake: &Bake| {
        let mut hasher = DefaultHasher::new();
        for l in Layer::ALL {
            bake.frame().pixels(l).hash(&mut hasher);
            layer_emit(bake.frame(), l).hash(&mut hasher);
        }
        hasher.finish()
    };
    let mut bake = Bake::new(fx, &ro);
    let mut forward = Vec::with_capacity(bake.frames());
    while bake.step() {
        forward.push(hash(&bake));
    }
    let reverse = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(WORKER_STACK)
            .spawn_scoped(s, || {
                let mut bake = Bake::new(fx, &ro);
                let mut out = vec![0; bake.frames()];
                for i in (0..out.len()).rev() {
                    bake.frame_at(i);
                    out[i] = hash(&bake);
                }
                out
            })
            .expect("spawn a paint-order worker")
            .join()
    });
    let reverse = reverse.unwrap_or_else(|e| resume_unwind(e));
    if let Some(i) = forward.iter().zip(&reverse).position(|(a, b)| a != b) {
        errs.push(format!("frame {i} differs when painted out of order"));
    }
}

/// A hash of every frame's pixels and emission on every layer of one bake.
fn look_hash(fx: &'static Effect, opts: &Opts) -> u64 {
    let mut hasher = DefaultHasher::new();
    let mut bake = Bake::new(fx, &RenderOpts { options: Some(opts.clone()), ..Default::default() });
    while bake.step() {
        for l in Layer::ALL {
            bake.frame().pixels(l).hash(&mut hasher);
            layer_emit(bake.frame(), l).hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// The looks to bake besides the default options, one option changed at a time, for the options that have a
/// control: its `min` and `max` (Num, Count), its flip (Flag) or each Choice value; Palette and Color stay
/// unvaried.
fn option_looks(defaults: &Json, controls: &[Control]) -> Vec<(String, Json)> {
    let mut looks = Vec::new();
    for (k, v) in defaults.as_object().unwrap_or(&[]) {
        let Some(c) = controls.iter().find(|c| c.key == k) else { continue };
        match c.kind {
            ControlKind::Num { min, max, .. } => {
                looks.push((k.clone(), Json::Num(min)));
                looks.push((k.clone(), Json::Num(max)));
            }
            ControlKind::Count { min, max } => {
                looks.push((k.clone(), Json::Num(min as f64)));
                looks.push((k.clone(), Json::Num(max as f64)));
            }
            ControlKind::Glow => {
                looks.push((k.clone(), Json::Num(0.0)));
                looks.push((k.clone(), Json::Num(2.0)));
            }
            ControlKind::Flag => {
                if let Json::Bool(b) = v {
                    looks.push((k.clone(), Json::Bool(!b)));
                }
            }
            ControlKind::Choice(vs) => looks.extend(vs.iter().map(|s| (k.clone(), Json::Str(s.to_string())))),
            ControlKind::Color | ControlKind::Palette => {}
        }
    }
    looks
}

fn is_hex(v: &Json) -> bool {
    matches!(v, Json::Str(s) if s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What is wrong with an effect's `meta.controls` against its default options.
fn control_errors(defaults: &Json, controls: &[Control]) -> Vec<String> {
    let mut errs = Vec::new();
    for (i, c) in controls.iter().enumerate() {
        let k = c.key;
        if controls[..i].iter().any(|d| d.key == k) {
            errs.push(format!("control {k} appears twice"));
            continue;
        }
        if c.label.is_empty() || c.group.is_empty() {
            errs.push(format!("control {k} needs a label and a group"));
        }
        let Some(v) = defaults.get(k) else {
            errs.push(format!("control {k} is not in meta.options"));
            continue;
        };
        let wrong = |want: &str| format!("control {k}: its default in meta.options must be {want}");
        match (c.kind, v) {
            (ControlKind::Num { min, max, step }, Json::Num(x)) => {
                if !(min < max && step > 0.0) {
                    errs.push(format!("control {k} needs min < max and step > 0"));
                } else if !(min..=max).contains(x) {
                    errs.push(format!("control {k} default {} is outside {}..{}", js::num_to_string(*x), js::num_to_string(min), js::num_to_string(max)));
                } else if ((x / step) - (x / step).round()).abs() > 1e-9 * (x / step).abs().max(1.0) {
                    errs.push(format!("control {k} default {} is not on its step grid ({}): the baked default look would differ", js::num_to_string(*x), js::num_to_string(step)));
                }
            }
            (ControlKind::Count { min, max }, Json::Num(x)) => {
                if min > max {
                    errs.push(format!("control {k} needs min <= max"));
                } else if x.fract() != 0.0 || !(min as f64..=max as f64).contains(x) {
                    errs.push(format!("control {k} default {} is not a whole number in {min}..{max}", js::num_to_string(*x)));
                }
            }
            (ControlKind::Glow, Json::Num(x)) if (0.0..=2.0).contains(x) && ((x * 10.0) - (x * 10.0).round()).abs() <= 1e-9 * (x * 10.0).abs().max(1.0) => {}
            (ControlKind::Glow, _) => errs.push(wrong("a number from 0 to 2 in steps of 0.1")),
            (ControlKind::Flag, Json::Bool(_)) => {}
            (ControlKind::Color, v) if is_hex(v) => {}
            (ControlKind::Palette, Json::Arr(a)) if !a.is_empty() && a.iter().all(is_hex) => {}
            (ControlKind::Choice(vs), Json::Str(s)) => {
                if !vs.contains(&s.as_str()) {
                    errs.push(format!("control {k} default \"{s}\" is not one of its choices"));
                }
            }
            (ControlKind::Num { .. } | ControlKind::Count { .. }, _) => errs.push(wrong("a number")),
            (ControlKind::Flag, _) => errs.push(wrong("a bool")),
            (ControlKind::Color, _) => errs.push(wrong("a \"#rrggbb\" string")),
            (ControlKind::Palette, _) => errs.push(wrong("an array of \"#rrggbb\" strings")),
            (ControlKind::Choice(_), _) => errs.push(wrong("a string")),
        }
    }
    errs
}

/// One effect's errors and notes.
type Checked = (Vec<String>, Vec<String>);

fn check_one(id: &str, load: Load, timing: bool, extremes: bool) -> Checked {
    let (mut errs, mut notes) = (Vec::new(), Vec::new());
    let res = catch_unwind(AssertUnwindSafe(|| check(id, load, timing, extremes, &mut errs, &mut notes)));
    let msg = match res {
        Ok(Ok(())) => None,
        Ok(Err(e)) => Some(e),
        Err(e) => Some(panic_text(&*e)),
    };
    if let Some(m) = msg {
        errs.push(m.split('\n').next().unwrap_or("").to_string());
    }
    (errs, notes)
}

pub fn run(args: &[String]) -> i32 {
    let (code, out) = run_with(args, |a| if a.is_empty() { all_ids() } else { resolve_ids(a) }, load_source);
    print!("{out}");
    code
}

/// `run` over the ids `ids` picks for the arguments (what is left of them once the flags are taken) and the effects
/// `load` finds: the exit code and what it prints.
fn run_with(args: &[String], ids: fn(&[String]) -> Vec<String>, load: Load) -> (i32, String) {
    let timing = args.iter().any(|a| a == "--timing");
    let extremes = args.iter().any(|a| a == "--extremes");
    let args: Vec<String> = args.iter().filter(|a| *a != "--timing" && *a != "--extremes").cloned().collect();
    let ids = ids(&args);
    // each effect's check is independent: workers take the next id, results are printed in id order
    let next = AtomicUsize::new(0);
    let results: Vec<Mutex<Option<Checked>>> = ids.iter().map(|_| Mutex::new(None)).collect();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(ids.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..workers {
            std::thread::Builder::new()
                .stack_size(WORKER_STACK)
                .spawn_scoped(s, || loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= ids.len() {
                        break;
                    }
                    *results[i].lock().unwrap() = Some(check_one(&ids[i], load, timing, extremes));
                })
                .expect("spawn a check worker");
        }
    });
    let (mut fails, mut warns) = (0, 0);
    let mut out = String::new();
    for (id, slot) in ids.iter().zip(results) {
        let (errs, notes) = slot.into_inner().unwrap().expect("every id is checked");
        if !errs.is_empty() {
            fails += 1;
        }
        if !notes.is_empty() {
            warns += 1;
        }
        let tag = if !errs.is_empty() {
            "FAIL"
        } else if !notes.is_empty() {
            "warn"
        } else {
            "ok  "
        };
        if !errs.is_empty() || !notes.is_empty() || ids.len() < 40 {
            let lines: String = errs.iter().chain(&notes).map(|s| format!("\n      {s}")).collect();
            out.push_str(&format!("{tag}  {id}{lines}\n"));
        }
    }
    out.push_str(&format!("\n{} effects: {} pass, {fails} fail, {warns} with warnings\n", ids.len(), ids.len() - fails));
    (if fails > 0 { 1 } else { 0 }, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NUM: ControlKind = ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 };
    const fn c(key: &'static str, kind: ControlKind) -> Control {
        Control { key, label: "L", group: "G", help: "", kind }
    }
    fn defaults() -> Json {
        js::json_parse(r##"{ "n": 1.5, "k": 3, "f": true, "c": "#ff8800", "p": ["#000000", "#ffffff"], "m": "b", "seed": 1 }"##).unwrap()
    }
    fn good() -> Vec<Control> {
        vec![
            c("n", NUM),
            c("k", ControlKind::Count { min: 1, max: 5 }),
            c("f", ControlKind::Flag),
            c("c", ControlKind::Color),
            c("p", ControlKind::Palette),
            c("m", ControlKind::Choice(&["a", "b"])),
        ]
    }
    fn one(ctl: Control) -> Vec<String> {
        control_errors(&defaults(), &[ctl])
    }

    #[test]
    fn good_controls_pass() {
        assert!(control_errors(&defaults(), &good()).is_empty());
    }

    #[test]
    fn bad_key_label_group() {
        assert_eq!(one(c("zz", NUM)).len(), 1);
        let both = [c("n", NUM), c("n", NUM)];
        assert_eq!(control_errors(&defaults(), &both).len(), 1);
        assert_eq!(one(Control { label: "", ..c("n", NUM) }).len(), 1);
        assert_eq!(one(Control { group: "", ..c("n", NUM) }).len(), 1);
    }

    #[test]
    fn kind_must_match_default() {
        for ctl in [
            c("f", NUM),
            c("n", ControlKind::Flag),
            c("n", ControlKind::Color),
            c("c", ControlKind::Palette),
            c("p", ControlKind::Color),
            c("n", ControlKind::Choice(&["a"])),
            c("m", ControlKind::Count { min: 0, max: 2 }),
        ] {
            assert_eq!(one(ctl).len(), 1, "{ctl:?}");
        }
    }

    #[test]
    fn ranges_and_defaults() {
        assert_eq!(one(c("n", ControlKind::Num { min: 0.0, max: 1.0, step: 0.1 })).len(), 1);
        assert_eq!(one(c("n", ControlKind::Num { min: 2.0, max: 1.0, step: 0.1 })).len(), 1);
        assert_eq!(one(c("n", ControlKind::Num { min: 0.0, max: 2.0, step: 0.0 })).len(), 1);
        assert_eq!(one(c("n", ControlKind::Count { min: 0, max: 5 })).len(), 1, "1.5 is not whole");
        assert_eq!(one(c("k", ControlKind::Count { min: 4, max: 5 })).len(), 1);
        assert_eq!(one(c("m", ControlKind::Choice(&["x", "y"]))).len(), 1);
    }

    #[test]
    fn a_glow_default_is_a_strength_from_0_to_2_in_tenths() {
        let on = |d: &str| control_errors(&js::json_parse(&format!(r#"{{ "n": {d} }}"#)).unwrap(), &[c("n", ControlKind::Glow)]).len();
        assert_eq!((on("0"), on("1"), on("0.3"), on("2")), (0, 0, 0, 0));
        assert_eq!((on("2.1"), on("-0.1"), on("0.55"), on("true")), (1, 1, 1, 1));
    }

    #[test]
    fn glow_is_baked_off_and_at_double() {
        let o = js::json_parse(r#"{ "n": 1 }"#).unwrap();
        let looks = option_looks(&o, &[c("n", ControlKind::Glow)]);
        assert_eq!(looks, vec![("n".to_string(), Json::Num(0.0)), ("n".to_string(), Json::Num(2.0))]);
        assert_eq!(extreme_looks(&o, &[c("n", ControlKind::Glow)]), vec![("n".to_string(), 0.0), ("n".to_string(), 2.0)]);
    }

    #[test]
    fn a_num_default_lies_on_its_step_grid() {
        let on = |d: &str, step: f64| {
            let o = js::json_parse(&format!(r#"{{ "n": {d} }}"#)).unwrap();
            control_errors(&o, &[c("n", ControlKind::Num { min: 0.0, max: 3.0, step })]).len()
        };
        assert_eq!(on("1.45", 0.1), 1);
        assert_eq!(on("1.45", 0.05), 0);
        assert_eq!(on("1.45", 0.01), 0);
        assert_eq!(on("0.3", 0.1), 0, "float noise is not an error");
        assert_eq!(on("2.7", 0.1), 0);
        assert_eq!(on("0.5", 0.25), 0);
        assert_eq!(on("0.6", 0.25), 1);
    }

    fn dot(p: &mut pixelfx::core::painter::Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num("used"), 0.0, 0xff00_00ff);
    }
    static DEAD: Effect = Effect {
        meta: pixelfx::core::fx::Meta {
            name: "test-dead",
            canvas: pixelfx::fixed!(size: [8.0, 8.0], origin: [4.0, 4.0]),
            duration: 0.1,
            options: r#"{ "used": 1, "dead": 1, "seed": 1 }"#,
            controls: &[
                Control { key: "used", label: "Used", group: "G", help: "", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 1.0 } },
                Control { key: "dead", label: "Dead", group: "G", help: "", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 1.0 } },
            ],
            ..pixelfx::core::fx::Meta::DEFAULT
        },
        draw: Some(dot),
        ..Effect::EMPTY
    };

    fn front_only(p: &mut pixelfx::core::painter::Painter<'_>, _t: f64, o: &Opts) {
        p.px(0.0, 0.0, 0xff00_00ff);
        p.on(Layer::Front);
        p.px(o.num("shift"), 1.0, 0xff00_ff00);
    }
    static FRONT_ONLY: Effect = Effect {
        meta: pixelfx::core::fx::Meta {
            name: "test-front-only",
            canvas: pixelfx::fixed!(size: [8.0, 8.0], origin: [4.0, 4.0]),
            duration: 0.1,
            options: r#"{ "shift": 1, "seed": 1 }"#,
            controls: &[Control { key: "shift", label: "Shift", group: "G", help: "", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 1.0 } }],
            ..pixelfx::core::fx::Meta::DEFAULT
        },
        draw: Some(front_only),
        ..Effect::EMPTY
    };

    #[test]
    fn a_control_the_effect_never_reads_is_an_error() {
        let defaults = DEAD.meta.options();
        let opts = Opts::from_json(defaults.clone());
        let mut errs = Vec::new();
        check_controls(&DEAD, &opts, &defaults, &mut errs);
        assert_eq!(errs, ["control dead changes nothing at min and max"]);
    }

    #[test]
    fn a_control_that_moves_only_a_front_layer_changes_something() {
        let defaults = FRONT_ONLY.meta.options();
        let opts = Opts::from_json(defaults.clone());
        let mut errs = Vec::new();
        check_controls(&FRONT_ONLY, &opts, &defaults, &mut errs);
        assert!(errs.is_empty(), "{errs:?}");
    }

    #[test]
    fn looks_follow_controls() {
        let looks = option_looks(&defaults(), &good());
        let of = |k: &str| looks.iter().filter(|(n, _)| n == k).map(|(_, v)| v.clone()).collect::<Vec<_>>();
        assert_eq!(of("n"), [Json::Num(0.0), Json::Num(2.0)]);
        assert_eq!(of("k"), [Json::Num(1.0), Json::Num(5.0)]);
        assert_eq!(of("f"), [Json::Bool(false)]);
        assert_eq!(of("m"), [Json::Str("a".into()), Json::Str("b".into())]);
        assert!(of("c").is_empty() && of("p").is_empty() && of("seed").is_empty());
    }

    #[test]
    fn options_without_a_control_are_not_varied() {
        assert!(option_looks(&defaults(), &[]).is_empty());
    }

    thread_local! {
        /// keyed by nothing: the first time painted sticks
        static STALE: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
    }
    fn stale(p: &mut pixelfx::core::painter::Painter<'_>, t: f64, _o: &Opts) {
        let x = STALE.with(|c| {
            let v = c.get().unwrap_or(t);
            c.set(Some(v));
            v
        });
        p.px((x * 10.0).round(), 0.0, 0xff00_00ff);
    }
    fn stateless(p: &mut pixelfx::core::painter::Painter<'_>, t: f64, _o: &Opts) {
        p.px((t * 10.0).round(), 0.0, 0xff00_00ff);
    }
    const fn timed(name: &'static str, draw: pixelfx::core::fx::DrawFn) -> Effect {
        Effect {
            meta: pixelfx::core::fx::Meta { name, desc: "a fixture that paints from a cache", tags: &["test"], canvas: pixelfx::fixed!(size: [64.0, 64.0], origin: [32.0, 32.0]), duration: 0.5, ..pixelfx::core::fx::Meta::DEFAULT },
            draw: Some(draw),
            ..Effect::EMPTY
        }
    }
    static STALE_FX: Effect = timed("test-stale", stale);
    static STATELESS_FX: Effect = timed("test-stateless", stateless);

    #[test]
    fn a_draw_only_effect_with_a_stale_cache_fails_paint_order() {
        let mut errs = Vec::new();
        check_paint_order(&STALE_FX, &Opts::from_json(STALE_FX.meta.options()), &mut errs);
        assert_eq!(errs.len(), 1, "{errs:?}");
        assert!(errs[0].ends_with("differs when painted out of order"), "{errs:?}");
    }

    #[test]
    fn a_stateless_draw_only_effect_passes_paint_order() {
        let mut errs = Vec::new();
        check_paint_order(&STATELESS_FX, &Opts::from_json(STATELESS_FX.meta.options()), &mut errs);
        assert!(errs.is_empty(), "{errs:?}");
    }

    use pixelfx::core::fx::Meta;
    use pixelfx::core::painter::Painter;

    /// An 8x8 canvas with the origin at its centre: local x -4..=3 is inside.
    const fn boxed(name: &'static str, options: &'static str, controls: &'static [Control], draw: pixelfx::core::fx::DrawFn) -> Effect {
        Effect {
            meta: Meta { name, desc: "a fixture that draws a few cells", tags: &["test"], canvas: pixelfx::fixed!(size: [8.0, 8.0], origin: [4.0, 4.0]), duration: 0.1, options, controls, ..Meta::DEFAULT },
            draw: Some(draw),
            ..Effect::EMPTY
        }
    }

    /// One cell past the right edge on Front, but only at seed 3.
    fn late(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(3.0, 0.0, 0xff00_00ff);
        if o.num("seed") == 3.0 {
            p.on(Layer::Front);
            p.px(4.0, 0.0, 0xff00_ff00);
        }
    }
    static LATE: Effect = boxed("test-late", r#"{ "seed": 1 }"#, &[], late);

    /// Cells in the corners of the canvas and light on its edge row.
    fn inside(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(-4.0, -4.0, 0xff00_00ff);
        p.px(3.0, 3.0, 0xff00_00ff);
        p.light(3.0, -4.0, 0xff00_00ff, 1.0);
    }
    static INSIDE: Effect = boxed("test-inside", r#"{ "seed": 1 }"#, &[], inside);

    /// Cells past every side by different distances, and light past the left.
    fn all_sides(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(-7.0, 0.0, 0xff00_00ff);
        p.px(0.0, -6.0, 0xff00_00ff);
        p.px(8.0, 0.0, 0xff00_00ff);
        p.px(0.0, 9.0, 0xff00_00ff);
    }
    static ALL_SIDES: Effect = boxed("test-all-sides", r#"{ "seed": 1 }"#, &[], all_sides);

    fn glow_left(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.light(-5.0, 0.0, 0xff00_00ff, 1.0);
    }
    static GLOW_LEFT: Effect = boxed("test-glow-left", r#"{ "seed": 1 }"#, &[], glow_left);

    /// Reaches `reach` cells right of the origin: inside at the default 1, 3 past the edge at the control's max 6.
    fn reach(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num("reach"), 0.0, 0xff00_00ff);
    }
    static REACHING: Effect = boxed(
        "test-reaching",
        r#"{ "reach": 1, "seed": 1 }"#,
        &[Control { key: "reach", label: "Reach", group: "G", help: "", kind: ControlKind::Num { min: 0.0, max: 6.0, step: 1.0 } }],
        reach,
    );

    /// Far off its canvas, as a screen effect's is.
    fn off_screen(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(100.0, 0.0, 0xff00_00ff);
    }
    static SCREEN: Effect = Effect {
        meta: Meta { name: "test-screen", canvas: pixelfx::fixed!(size: [8.0, 8.0], origin: [4.0, 4.0]), duration: 0.1, options: r#"{ "seed": 1 }"#, screen: true, ..Meta::DEFAULT },
        draw: Some(off_screen),
        ..Effect::EMPTY
    };

    /// The overshoot warnings of `fx`; none of the fixtures panics.
    fn spill(fx: &'static Effect, extremes: bool) -> Vec<String> {
        let defaults = fx.meta.options();
        let (mut errs, mut warns) = (Vec::new(), Vec::new());
        spill_warnings(fx, &Opts::from_json(defaults.clone()), &defaults, extremes, &mut errs, &mut warns);
        assert!(errs.is_empty(), "{errs:?}");
        warns
    }

    #[test]
    fn a_pixel_past_the_canvas_at_one_seed_only_warns_for_that_seed() {
        assert_eq!(spill(&LATE, false), ["seed 3: 1 px past the right of the 8x8 canvas"]);
    }

    #[test]
    fn a_drawing_inside_its_canvas_does_not_warn() {
        assert!(spill(&INSIDE, true).is_empty());
    }

    #[test]
    fn every_side_names_how_far_it_overshoots() {
        assert_eq!(
            spill(&ALL_SIDES, false).iter().filter(|e| e.starts_with("seed 1:")).collect::<Vec<_>>(),
            ["seed 1: 3 px past the left, 2 px past the top, 5 px past the right, 6 px past the bottom of the 8x8 canvas"]
        );
    }

    #[test]
    fn light_past_the_canvas_warns() {
        assert_eq!(spill(&GLOW_LEFT, false).len(), SEEDS.len());
        assert!(spill(&GLOW_LEFT, false)[0].contains("1 px past the left"));
    }

    #[test]
    fn a_drawing_that_reaches_the_probe_margin_says_so() {
        // local x 259 is the last column of the frame: REACH cells past the edge, and the drawing may go on
        fn edge(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
            p.px(REACH as f64 + 3.0, 0.0, 0xff00_00ff);
        }
        static EDGE: Effect = boxed("test-edge", r#"{ "seed": 1 }"#, &[], edge);
        assert_eq!(spill(&EDGE, false)[0], format!("seed 1: {REACH}+ px past the right of the 8x8 canvas"));
    }

    #[test]
    fn extremes_find_an_overshoot_the_default_look_misses() {
        assert!(spill(&REACHING, false).is_empty());
        assert_eq!(spill(&REACHING, true), ["reach = 6 (seed 1): 3 px past the right of the 8x8 canvas"]);
    }

    #[test]
    fn extremes_cover_only_num_and_count_controls() {
        let looks = extreme_looks(&defaults(), &good());
        assert_eq!(looks, [("n".to_string(), 0.0), ("n".to_string(), 2.0), ("k".to_string(), 1.0), ("k".to_string(), 5.0)]);
    }

    #[test]
    fn screen_effects_may_draw_past_their_canvas() {
        assert!(spill(&SCREEN, true).is_empty());
    }

    /// Two cells past the right edge, on every frame at every seed.
    fn outside(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(0.0, 0.0, 0xff00_00ff);
        p.px(5.0, 0.0, 0xff00_00ff);
    }
    static OUTSIDE: Effect = boxed("test-outside", r#"{ "seed": 1 }"#, &[], outside);

    /// Inside on the first frames, one cell past the bottom once a third of the effect has played.
    fn drifting(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        p.px(0.0, if t > 0.05 { 4.0 } else { 0.0 }, 0xff00_00ff);
    }
    static DRIFTING: Effect = boxed("test-drifting", r#"{ "seed": 1 }"#, &[], drifting);

    /// Past the right edge at the effect's own seed 5 only.
    fn seeded(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(0.0, 0.0, 0xff00_00ff);
        if o.num("seed") == 5.0 {
            p.px(4.0, 0.0, 0xff00_00ff);
        }
    }
    static SEED_FIVE: Effect = boxed("test-seed-five", r#"{ "seed": 5 }"#, &[], seeded);

    /// What `check_fx` finds in `fx`: its errors and notes.
    fn checked(fx: &'static Effect, extremes: bool) -> Checked {
        let (mut errs, mut notes) = (Vec::new(), Vec::new());
        check_fx(fx, "", false, extremes, &mut errs, &mut notes).unwrap_or_else(|e| errs.push(e));
        (errs, notes)
    }
    fn past(notes: Vec<String>) -> Vec<String> {
        notes.into_iter().filter(|n| n.contains("px past")).collect()
    }

    #[test]
    fn check_warns_about_a_drawing_outside_its_canvas_and_does_not_fail_it() {
        let (errs, notes) = checked(&OUTSIDE, false);
        assert!(errs.is_empty(), "{errs:?}");
        let past = past(notes);
        assert_eq!(past.len(), SEEDS.len(), "{past:?}");
        assert_eq!(past[0], "seed 1: 2 px past the right of the 8x8 canvas");
    }

    #[test]
    fn check_sees_a_frame_that_strays_only_after_the_first() {
        let (errs, notes) = checked(&DRIFTING, false);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(past(notes)[0], "seed 1: 1 px past the bottom of the 8x8 canvas");
    }

    #[test]
    fn check_bakes_the_look_at_the_effects_own_seed_too() {
        let (errs, notes) = checked(&SEED_FIVE, false);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(past(notes), ["seed 5: 1 px past the right of the 8x8 canvas"]);
    }

    #[test]
    fn check_leaves_a_drawing_that_stays_inside_without_a_warning() {
        let (errs, notes) = checked(&INSIDE, true);
        assert!(errs.is_empty() && past(notes).is_empty(), "{errs:?}");
    }

    #[test]
    fn check_finds_a_stale_cache_by_painting_out_of_order() {
        let (errs, _) = checked(&STALE_FX, false);
        assert_eq!(errs.len(), 1, "{errs:?}");
        assert!(errs[0].ends_with("differs when painted out of order"), "{errs:?}");
        assert!(checked(&STATELESS_FX, false).0.is_empty());
    }

    #[test]
    fn check_needs_extremes_to_see_a_control_that_spills_only_at_its_max() {
        assert!(past(checked(&REACHING, false).1).is_empty());
        assert_eq!(past(checked(&REACHING, true).1), ["reach = 6 (seed 1): 3 px past the right of the 8x8 canvas"]);
    }

    fn ids(_: &[String]) -> Vec<String> {
        ["test/inside", "test/outside", "test/reaching", "test/stale"].map(String::from).to_vec()
    }
    fn warned(_: &[String]) -> Vec<String> {
        ["test/inside", "test/outside"].map(String::from).to_vec()
    }
    fn load(id: &str) -> Result<Loaded, String> {
        let fx = match id {
            "test/inside" => &INSIDE,
            "test/outside" => &OUTSIDE,
            "test/reaching" => &REACHING,
            "test/stale" => &STALE_FX,
            _ => return Err(format!("no effect {id}")),
        };
        Ok((fx, String::new()))
    }
    fn run(args: &[&str], ids: fn(&[String]) -> Vec<String>) -> (i32, String) {
        run_with(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>(), ids, load)
    }

    #[test]
    fn a_warning_is_listed_but_does_not_change_the_exit_code() {
        let (code, out) = run(&[], warned);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("warn  test/outside\n") && out.contains("      seed 1: 2 px past the right of the 8x8 canvas\n"), "{out}");
    }

    #[test]
    fn an_error_from_the_paint_order_check_fails_the_run() {
        let (code, out) = run(&[], ids);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("FAIL  test/stale\n      frame 0 differs when painted out of order"), "{out}");
    }

    #[test]
    fn the_extremes_flag_reaches_the_bakes() {
        let spill = "reach = 6 (seed 1): 3 px past the right of the 8x8 canvas";
        assert!(!run(&[], ids).1.contains(spill));
        assert!(run(&["--extremes"], ids).1.contains(spill));
    }
}
