//! Rendering an effect's frames the way the tools do (port of `renderFrames`, `renderAct`, `edgeFade`,
//! `isScreen` and `shifted` from tools/lib/fxlib.mjs).

use super::act::{act_bounds, create_act, ActDraw};
use super::actor::{actor_alpha_of, draw_actor, stock_actor};
use super::fx::{clear_frame, composite, create_frame, create_fx, painter_for, resolve_options, Bg, Effect, Frame, FxInstance, Geometry, Meta, Opts};
use super::js::{self, Json};
use super::painter::Pass;
use super::scene::backdrop;

/// `renderFrames` / `renderAct` options.
#[derive(Clone, Debug, Default)]
pub struct RenderOpts {
    pub fps: Option<f64>,
    pub seed: Option<f64>,
    /// backdrop kind, or "none"
    pub bg: Option<String>,
    pub margin: Option<usize>,
    /// options passed to the effect
    pub options: Option<Opts>,
    /// `actor: false` leaves the stand-in character out
    pub no_actor: bool,
    /// `target: false` (acts)
    pub no_target: bool,
    /// acts: seconds to run, padding, hold at the end
    pub seconds: Option<f64>,
    pub pad: Option<f64>,
    pub hold: Option<f64>,
}

/// One rendered frame.
#[derive(Clone, Debug)]
pub struct RenderedFrame {
    pub t: f64,
    /// RGBA over the backdrop (acts: shaken)
    pub color: Vec<u8>,
    /// RGBA on transparency (acts: the unshaken picture)
    pub clear: Vec<u8>,
    /// the bare effect's color and light buffers (renderFrames only)
    pub raw: Vec<u32>,
    pub light: Vec<u32>,
    /// acts: frozen on a hit
    pub frozen: bool,
}

#[derive(Clone, Debug)]
pub struct Rendered {
    pub w: usize,
    pub h: usize,
    pub fps: f64,
    pub n: usize,
    pub frames: Vec<RenderedFrame>,
    pub margin: usize,
    /// acts: where the feet are
    pub pivot: [f64; 2],
}

/// Full-screen effects: 16:9 and at least 320 wide.
pub fn is_screen(meta: &Meta) -> bool {
    meta.size[0] >= 320.0 && (meta.size[0] / meta.size[1] - 16.0 / 9.0).abs() < 0.05
}

/// Ease the light out over the last e pixels of the canvas, in place. (JS default e = 8.)
pub fn edge_fade(f: &mut Frame, e: usize) {
    let (w, h) = (f.w as i64, f.h as i64);
    let e = e as i64;
    for y in 0..h {
        let ey = y.min(h - 1 - y);
        let mut x = 0;
        while x < w {
            let ee = ey.min(x).min(w - 1 - x);
            if ee >= e {
                x = w - 1 - e + 1;
                continue;
            }
            let i = (y * w + x) as usize;
            let l = f.light[i];
            if l & 0xffffff != 0 {
                let u = (ee as f64 + 0.5) / e as f64;
                let k = u * u * (3.0 - 2.0 * u);
                let ch = |s: u32| js::round(((l >> s) & 255) as f64 * k) as u32;
                f.light[i] = (l & 0xff00_0000) | ch(0) | (ch(8) << 8) | (ch(16) << 16);
            }
            x += 1;
        }
    }
}

fn bg_buf(kind: &str, w: usize, h: usize, ground: f64) -> Option<Vec<u32>> {
    (kind != "none").then(|| backdrop(kind, w, h, ground))
}

/// How many frames an effect plays at `fps`: a loop's duration, a one-shot's plus its last frame.
pub fn frame_count(meta: &Meta, fps: f64) -> usize {
    js::max(1.0, js::round(meta.duration * fps) + (if meta.loop_ { 0.0 } else { 1.0 })) as usize
}

/// The seed, options and actor of `opts`, as the effect's options (not resolved, no position).
fn user_opts(opts: &RenderOpts) -> Opts {
    let mut o = Opts::new();
    if let Some(s) = opts.seed {
        o.set("seed", s);
    }
    if let Some(extra) = &opts.options {
        if let Json::Obj(kv) = &extra.json {
            for (k, v) in kv {
                o.json.set(k.clone(), v.clone());
            }
        }
        o.actor = extra.actor.clone();
    }
    o
}

/// The canvas of a look at `fps`: `meta.geometry` of its resolved options when the effect has one, else the fixed
/// `meta.size`, `meta.origin` and `frame_count`. A geometry's frame count is for `meta.fps`; at another `fps` it is
/// converted through the length it stands for, the way `frame_count` turns `meta.duration` into frames.
pub fn canvas(effect: &'static Effect, opts: &RenderOpts, fps: f64) -> Geometry {
    let meta = &effect.meta;
    match meta.geometry {
        Some(g) => {
            let mut g = g(&resolve_options(meta, &user_opts(opts)));
            if fps != meta.fps {
                let last = if meta.loop_ { 0.0 } else { 1.0 };
                let seconds = (g.frames as f64 - last) / meta.fps;
                g.frames = js::max(1.0, js::round(seconds * fps) + last) as usize;
            }
            g
        }
        None => Geometry { size: meta.size, origin: meta.origin, frames: frame_count(meta, fps) },
    }
}

/// A live instance of the effect at the origin of its canvas, with the seed, options and actor of `opts`.
pub fn instance(effect: &'static Effect, opts: &RenderOpts) -> FxInstance {
    let [ox, oy] = canvas(effect, opts, effect.meta.fps).origin;
    let mut o = user_opts(opts);
    o.set("x", ox).set("y", oy);
    create_fx(effect, &o)
}

/// Render an effect's frames (`renderFrames(fx, opts)`).
pub fn render_frames(effect: &'static Effect, opts: &RenderOpts) -> Rendered {
    let meta = &effect.meta;
    let fps = opts.fps.unwrap_or(meta.fps);
    let Geometry { size: [ww, hh], origin: [ox, oy], frames: n } = canvas(effect, opts, fps);
    let (ww, hh) = (ww as usize, hh as usize);
    let m = opts.margin.unwrap_or(0);
    let w = ww + m * 2;
    let h = hh + m * 2;
    let mi = m as i32;
    let mut shown = create_frame(w, h, -mi, -mi);
    let mut bare = create_frame(w, h, -mi, -mi);
    let bg_kind = opts.bg.as_deref().unwrap_or(meta.bg);
    let bg = bg_buf(bg_kind, w, h, oy + m as f64);
    let flip = opts.options.as_ref().is_some_and(|x| x.flag("flip"));
    let mut inst = instance(effect, opts);
    let actor = (meta.actor != 0 && !opts.no_actor).then(|| inst.options.actor.clone().unwrap_or_else(|| stock_actor(1)));
    let fade = m == 0 && !is_screen(meta);
    let mut frames = Vec::with_capacity(n);
    for i in 0..n {
        if i > 0 {
            inst.update(1.0 / fps);
        }
        // `shown` has the backdrop and the stand-in actor; `bare` is the effect alone
        clear_frame(&mut shown);
        clear_frame(&mut bare);
        inst.draw(&mut bare, None);
        inst.draw(&mut shown, Some(Pass::Back));
        if let Some(actor) = &actor {
            let t = if meta.loop_ { inst.t() % meta.duration } else { js::min(inst.t(), meta.duration) };
            let a = actor_alpha_of(effect, t, &inst.options);
            let mut p = painter_for(&mut shown);
            p.place(ox, oy, flip, 0.0);
            draw_actor(&mut p, actor, a);
        }
        inst.draw(&mut shown, Some(Pass::Front));
        if fade {
            edge_fade(&mut bare, 8);
            edge_fade(&mut shown, 8);
        }
        let mut color = vec![0u8; w * h * 4];
        composite(&shown, &mut color, bg.as_deref().map_or(Bg::None, Bg::Buf), 1.0);
        let mut clear = vec![0u8; w * h * 4];
        composite(&bare, &mut clear, Bg::None, 1.0);
        frames.push(RenderedFrame { t: i as f64 / fps, color, clear, raw: bare.color.clone(), light: bare.light.clone(), frozen: false });
    }
    Rendered { w, h, fps, n, frames, margin: m, pivot: [ox, oy] }
}

fn shifted(rgba: &[u8], w: usize, h: usize, sx: f64, sy: f64) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let xx = js::max(0.0, js::min(w as f64 - 1.0, x as f64 - sx)) as usize;
            let yy = js::max(0.0, js::min(h as f64 - 1.0, y as f64 - sy)) as usize;
            let d = (y * w + x) * 4;
            let s = (yy * w + xx) * 4;
            out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    out
}

/// An effect acted out (`renderAct(fx, opts)`): the character, the target, the freeze, the shake.
pub fn render_act(effect: &'static Effect, opts: &RenderOpts) -> Rendered {
    let meta = &effect.meta;
    let fps = opts.fps.unwrap_or(60.0);
    let b = act_bounds(effect);
    let pad = opts.pad.unwrap_or(6.0);
    let w = (b[2] - b[0] + pad * 2.0) as usize;
    let h = (b[3] - b[1] + pad * 2.0) as usize;
    let x = pad - b[0];
    let y = pad - b[1];
    let mut frame = create_frame(w, h, 0, 0);
    let bg_kind = opts.bg.as_deref().unwrap_or(meta.bg);
    let bg = bg_buf(bg_kind, w, h, y);
    let mut o = Opts::new();
    o.set("x", x).set("y", y);
    if let Some(s) = opts.seed {
        o.set("seed", s);
    }
    if let Some(extra) = &opts.options {
        if let Json::Obj(kv) = &extra.json {
            for (k, v) in kv {
                o.json.set(k.clone(), v.clone());
            }
        }
        o.actor = extra.actor.clone();
    }
    let mut act = create_act(effect, &o);
    let secs = opts.seconds.unwrap_or(if meta.loop_ { meta.duration * 2.0 - act.t() } else { 8.0 });
    let max = js::round(secs * fps);
    let mut frames = Vec::new();
    let draw = ActDraw { body: !opts.no_actor, target: !opts.no_target };
    let mut show = |act: &mut super::act::ActInstance, frame: &mut Frame| {
        clear_frame(frame);
        act.draw(frame, draw);
        let mut rgba = vec![0u8; w * h * 4];
        composite(frame, &mut rgba, bg.as_deref().map_or(Bg::None, Bg::Buf), 1.0);
        let [sx, sy] = act.shake();
        let color = if sx != 0.0 || sy != 0.0 { shifted(&rgba, w, h, sx, sy) } else { rgba.clone() };
        frames.push(RenderedFrame { t: act.t(), frozen: act.frozen(), color, clear: rgba, raw: Vec::new(), light: Vec::new() });
    };
    show(&mut act, &mut frame);
    let mut i = 0.0;
    while i < max && !act.done() {
        act.update(1.0 / fps);
        show(&mut act, &mut frame);
        i += 1.0;
    }
    // a beat on the end, so a video doesn't cut off the last pose
    if !meta.loop_ {
        let hold = opts.hold.unwrap_or(0.3);
        let mut i = 0.0;
        while i < fps * hold {
            act.update(1.0 / fps);
            show(&mut act, &mut frame);
            i += 1.0;
        }
    }
    let n = frames.len();
    Rendered { w, h, fps, n, frames, margin: 0, pivot: [x, y] }
}
