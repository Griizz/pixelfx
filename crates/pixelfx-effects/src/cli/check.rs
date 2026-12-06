//! Check effects for the mistakes eyes miss (port of tools/check.mjs): missing meta, drawing outside the canvas,
//! one-shots that don't end clean, loops with a seam, randomness that isn't seeded, slow frames.
//!
//! The layer check runs per look: the default options, then one option changed at a time (`meta.options` holds no
//! ranges or choices, so a number other than `seed` at half and twice its default, or only 1 when the default is 0,
//! and a flag flipped; colours, palettes, text and lists are not varied). Each look must draw only on the layers
//! `meta.layers_for` lists for its options.
//!
//!   pixelfx check              every effect
//!   pixelfx check fire ui/level-up

use super::fxlib::*;
use pixelfx::core::act::{create_act, pose_at, ActDraw, Key};
use pixelfx::core::actor::stock_actor;
use pixelfx::core::bake::{holds, Bake};
use pixelfx::core::fx::{clear_frame, create_frame, create_fx, js_string, painter_for, resolve_options, Effect, Frame, Opts};
use pixelfx::core::js::{self, Json};
use pixelfx::core::painter::Layer;
use pixelfx::core::render::RenderOpts;
use pixelfx::core::rig::{shortfall, Pose, PV};
use pixelfx::core::scene::BACKDROPS;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::time::Instant;

/// margin around the canvas, to catch pixels drawn outside it
const M: usize = 24;

/// seeds tried for a listed layer the usual seeds never drew on
const MORE_SEEDS: u32 = 24;

/// Calls in an effect's source that make its frames differ from run to run.
const NONDETERMINISM: &[&str] = &["thread_rng", "rand::random", "getrandom", "RandomState", "SystemTime", "Instant::now"];

fn draw_at(fx: &Effect, t: f64, frame: &mut Frame, o: &Opts) {
    clear_frame(frame);
    let mut p = painter_for(frame);
    p.place(fx.meta.origin[0], fx.meta.origin[1], false, 0.0);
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
    inside: Vec<bool>,
    fw: usize,
    max_px: usize,
    spill: usize,
    spill_light: usize,
    ms: Vec<f64>,
    b: [f64; 4],
}

impl Scan {
    fn color_in(&self, f: &Frame) -> usize {
        f.color.iter().zip(&self.inside).filter(|(c, i)| **c >> 24 != 0 && **i).count()
    }
    fn color_out(&self, f: &Frame) -> usize {
        f.color.iter().zip(&self.inside).filter(|(c, i)| **c >> 24 != 0 && !**i).count()
    }
    fn light_in(&self, f: &Frame) -> usize {
        f.light.iter().zip(&self.inside).filter(|(c, i)| **c & 0xffffff != 0 && **i).count()
    }
    fn light_out(&self, f: &Frame) -> usize {
        f.light.iter().zip(&self.inside).filter(|(c, i)| (**c & 255) + ((**c >> 8) & 255) + ((**c >> 16) & 255) > 90 && !**i).count()
    }
    fn bounds(&mut self, f: &Frame) {
        for (j, c) in f.color.iter().enumerate() {
            if c >> 24 == 0 {
                continue;
            }
            let x = (j % self.fw) as f64 - M as f64;
            let y = (j / self.fw) as f64 - M as f64;
            self.b = [js::min(self.b[0], x), js::min(self.b[1], y), js::max(self.b[2], x), js::max(self.b[3], y)];
        }
    }
    /// maxPx, spill (with bounds when it grows) and spillLight of the frame just drawn.
    fn see(&mut self, f: &Frame) {
        self.max_px = self.max_px.max(self.color_in(f)).max(self.light_in(f));
        let sp = self.color_out(f);
        if sp > self.spill {
            self.spill = sp;
            self.bounds(f);
        }
        self.spill_light = self.spill_light.max(self.light_out(f));
    }
}

fn median_note(ms: &mut [f64], notes: &mut Vec<String>) {
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = ms[ms.len() >> 1];
    if med > 4.0 {
        notes.push(format!("slow: {} ms a frame", js::to_fixed(med, 1)));
    }
}

fn check(id: &str, errs: &mut Vec<String>, notes: &mut Vec<String>) -> Result<(), String> {
    let fx = load_effect(id)?;
    let meta = &fx.meta;
    let file = pjoin(&[&fx_dir(), &format!("{id}.rs")]);
    let src = std::fs::read_to_string(&file).map_err(|_| format!("ENOENT: no such file or directory, open '{file}'"))?;
    let ns = js::num_to_string;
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
    if meta.size.iter().any(|v| v.fract() != 0.0 || !v.is_finite() || *v < 8.0 || *v > 480.0) {
        errs.push("meta.size must be [w, h], whole pixels 8..480".into());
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
    if let Some(pat) = NONDETERMINISM.iter().find(|p| src.contains(*p)) {
        errs.push(format!("uses {pat}: use rng/rand/burst/cycle so frames repeat"));
    }
    if fx.act.is_some() {
        check_act(fx, errs, notes);
    }
    if !errs.is_empty() {
        return Err(errs.join("; "));
    }

    let (w, h) = (meta.size[0] as usize, meta.size[1] as usize);
    let mut frame = create_frame(w + M * 2, h + M * 2, -(M as i32), -(M as i32));
    let fw = frame.w;
    let inside: Vec<bool> = (0..frame.color.len())
        .map(|i| {
            let (x, y) = ((i % fw) as i64 - M as i64, (i / fw) as i64 - M as i64);
            x >= 0 && y >= 0 && x < w as i64 && y < h as i64
        })
        .collect();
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
    let mut s = Scan { inside, fw, max_px: 0, spill: 0, spill_light: 0, ms: Vec::new(), b: [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY] };
    let spill_notes = |s: &Scan, notes: &mut Vec<String>| {
        if s.spill > 0 {
            notes.push(format!(
                "{} px drawn outside the {}x{} canvas (drawing spans x {}..{}, y {}..{}): grow size or move origin",
                s.spill,
                ns(meta.size[0]),
                ns(meta.size[1]),
                ns(s.b[0]),
                ns(s.b[2]),
                ns(s.b[1]),
                ns(s.b[3])
            ));
        }
        if s.spill_light > 60 {
            notes.push(format!("glow spills {} px past the canvas", s.spill_light));
        }
    };
    if fx.create.is_none() {
        let at = |i: usize| if meta.loop_ { ((i % n) as f64 / nf) * d } else { (i as f64 / nf) * d };
        for i in 0..=n {
            let t0 = Instant::now();
            draw_at(fx, at(i), &mut frame, &opts);
            s.ms.push(t0.elapsed().as_secs_f64() * 1000.0);
            s.max_px = s.max_px.max(s.color_in(&frame)).max(s.light_in(&frame));
            s.spill = s.spill.max(s.color_out(&frame));
            s.bounds(&frame);
            s.spill_light = s.spill_light.max(s.light_out(&frame));
        }
        // other seeds can throw particles further: look for spills with a few more
        for seed in [2.0, 3.0, 7.0] {
            let mut o2 = opts.clone();
            o2.set("seed", seed);
            let mut i = 0;
            while i <= n {
                draw_at(fx, at(i), &mut frame, &o2);
                let sp = s.color_out(&frame);
                if sp > s.spill {
                    s.spill = sp;
                    s.bounds(&frame);
                }
                i += 2;
            }
        }
        if s.max_px == 0 {
            errs.push("draws nothing".into());
        }
        spill_notes(&s, notes);
        // one-shots end clean
        if !meta.loop_ {
            draw_at(fx, d, &mut frame, &opts);
            let left = s.color_in(&frame);
            if left > 0 {
                notes.push(format!("{left} px still drawn at t = duration: one-shots should end empty"));
            }
        }
        // loops have no seam: stepping from the last frame back to the first changes no more than a normal step
        if meta.loop_ {
            let mut shots = Vec::with_capacity(n);
            for i in 0..n {
                draw_at(fx, (i as f64 / nf) * d, &mut frame, &opts);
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
            if let Err(e) = catch_unwind(AssertUnwindSafe(|| draw_at(fx, t, &mut frame, &short))) {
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
        draw_at(fx, tt, &mut frame, &opts);
        let once = frame.color.clone();
        draw_at(fx, tt, &mut frame, &opts);
        if once != frame.color {
            errs.push("not deterministic: the same t drew different frames".into());
        }
        median_note(&mut s.ms, notes);
    } else {
        // a simulation: step it in order, as a game would, and check every frame
        let mut run = |seed: Json, s: &mut Scan| -> Vec<Vec<u32>> {
            let mut o = Opts::new();
            o.set("x", meta.origin[0]).set("y", meta.origin[1]);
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
        for seed in [2.0, 3.0, 7.0] {
            run(Json::Num(seed), &mut s);
        }
        if s.max_px == 0 {
            errs.push("draws nothing".into());
        }
        spill_notes(&s, notes);
        if a != b {
            errs.push("not deterministic: two runs with the same seed differ".into());
        }
        if !meta.loop_ {
            let last = &a[a.len() - 1];
            let left = last.iter().zip(&s.inside).filter(|(c, i)| **c >> 24 != 0 && **i).count();
            if left > 0 {
                notes.push(format!("{left} px still drawn at t = duration: one-shots should end empty"));
            }
        }
        median_note(&mut s.ms, notes);
    }
    check_layers(fx, &opts, None, errs, notes);
    for (k, v) in option_looks(&defaults) {
        let mut o = opts.clone();
        o.set(&k, v.clone());
        check_layers(fx, &o, Some((&k, &v)), errs, notes);
    }
    Ok(())
}

/// The looks the layer check tries besides the default options, one option changed at a time. `meta.options` holds
/// only defaults, no ranges or choices, so: a number (not `seed`, which the seeds cover) at half and twice its
/// default, or only 1 when the default is 0 (a negative value may mean nothing); a flag flipped. Colours, palettes,
/// text and lists are not varied.
fn option_looks(defaults: &Json) -> Vec<(String, Json)> {
    let mut looks = Vec::new();
    for (k, v) in defaults.as_object().unwrap_or(&[]) {
        match *v {
            Json::Num(_) if k == "seed" => {}
            Json::Num(x) => {
                if x == 0.0 {
                    looks.push((k.clone(), Json::Num(1.0)));
                } else {
                    looks.push((k.clone(), Json::Num(x * 0.5)));
                    looks.push((k.clone(), Json::Num(x * 2.0)));
                }
            }
            Json::Bool(b) => looks.push((k.clone(), Json::Bool(!b))),
            _ => {}
        }
    }
    looks
}

/// One look's layers: every layer drawn with the seeds the runs of `check` use, as one seed can paint where another
/// doesn't, against the ones it lists (`meta.layers_for`). Drawing on an unlisted layer is an error; a listed layer
/// none of them reached (one rare event) gets more seeds before it's noted as unused. `with` is the option a look
/// changed from the defaults (None: the default look, whose messages say meta.layers, the usual source).
fn check_layers(fx: &'static Effect, opts: &Opts, with: Option<(&str, &Json)>, errs: &mut Vec<String>, notes: &mut Vec<String>) {
    let meta = &fx.meta;
    let mut seen = [false; 4];
    let listed = Bake::new(fx, &RenderOpts { options: Some(opts.clone()), ..Default::default() }).layers();
    let bake_seed = |seed: Option<f64>, seen: &mut [bool; 4]| {
        let mut o = opts.clone();
        if let Some(s) = seed {
            o.set("seed", s);
        }
        let mut bake = Bake::new(fx, &RenderOpts { options: Some(o), ..Default::default() });
        while bake.step() {
            for (k, &l) in Layer::ALL.iter().enumerate() {
                seen[k] = seen[k] || holds(bake.frame(), l);
            }
        }
    };
    for seed in [None, Some(2.0), Some(3.0), Some(7.0)] {
        bake_seed(seed, &mut seen);
    }
    let all_listed_seen = |seen: &[bool; 4]| Layer::ALL.iter().zip(seen).all(|(l, &s)| s || !listed.contains(l));
    for seed in 1..=MORE_SEEDS {
        if all_listed_seen(&seen) {
            break;
        }
        bake_seed(Some(seed as f64), &mut seen);
    }
    let names = |ls: &[Layer]| ls.iter().map(|l| l.name()).collect::<Vec<_>>().join(", ");
    let (pre, src) = match with {
        None => (String::new(), "meta.layers"),
        Some((k, v)) => (format!("with {k} {}: ", js_string(v)), if meta.layers_fn.is_some() { "meta.layers_fn" } else { "meta.layers" }),
    };
    if with.is_none() && listed != meta.layers {
        errs.push(format!("meta.layers_fn gives [{}] for the default options, not meta.layers [{}]", names(listed), names(meta.layers)));
    }
    let drawn: Vec<Layer> = Layer::ALL.into_iter().zip(seen).filter(|&(_, s)| s).map(|(l, _)| l).collect();
    let order: Vec<Layer> = Layer::ALL.into_iter().filter(|l| listed.contains(l)).collect();
    if order != listed {
        errs.push(format!("{pre}{src} [{}] is out of order: [{}]", names(listed), names(&order)));
    }
    let unlisted: Vec<Layer> = drawn.iter().copied().filter(|l| !listed.contains(l)).collect();
    if !unlisted.is_empty() {
        errs.push(format!("{pre}draws on [{}], missing from {src} [{}]", names(&unlisted), names(listed)));
    }
    let unused: Vec<Layer> = listed.iter().copied().filter(|l| !drawn.contains(l)).collect();
    if !unused.is_empty() {
        notes.push(format!("{pre}{src} lists [{}], not drawn on with seeds 1 to {MORE_SEEDS}", names(&unused)));
    }
}

pub fn run(args: &[String]) -> i32 {
    let ids = if !args.is_empty() { resolve_ids(args) } else { all_ids() };
    let (mut fails, mut warns) = (0, 0);
    for id in &ids {
        let (mut errs, mut notes) = (Vec::new(), Vec::new());
        let res = catch_unwind(AssertUnwindSafe(|| check(id, &mut errs, &mut notes)));
        let msg = match res {
            Ok(Ok(())) => None,
            Ok(Err(e)) => Some(e),
            Err(e) => Some(panic_text(&*e)),
        };
        if let Some(m) = msg {
            errs.push(m.split('\n').next().unwrap_or("").to_string());
        }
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
            println!("{tag}  {id}{lines}");
        }
    }
    println!("\n{} effects: {} pass, {fails} fail, {warns} with warnings", ids.len(), ids.len() - fails);
    if fails > 0 {
        1
    } else {
        0
    }
}
