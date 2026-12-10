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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::act::{key, Act, Hit, TargetDef};
    use crate::core::painter::Painter;
    use crate::core::rig::Pose;

    const RED: u32 = 0xff00_00ff;
    const GREEN: u32 = 0xff00_ff00;
    /// A light of (r, g, b) = (200, 100, 255), opaque.
    const LIT: u32 = 0xffff_64c8;

    const fn meta(w: f64, h: f64, duration: f64, loop_: bool) -> Meta {
        Meta { name: "fixture", size: [w, h], origin: [0.0, 0.0], duration, loop_, ..Meta::DEFAULT }
    }
    fn opts(fps: Option<f64>, margin: Option<usize>) -> RenderOpts {
        RenderOpts { fps, margin, bg: Some("none".into()), ..RenderOpts::default() }
    }
    fn rgba_at(buf: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * w + x) * 4;
        buf[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn is_screen_means_16_9_and_at_least_320_wide() {
        let screen = |w: f64, h: f64| is_screen(&meta(w, h, 1.0, false));
        assert!(screen(320.0, 180.0));
        assert!(screen(1920.0, 1080.0));
        // within 0.05 of 16:9 (1.778) either way
        assert!(screen(320.0, 176.0));
        assert!(screen(320.0, 185.0));
        assert!(!screen(320.0, 174.0));
        assert!(!screen(320.0, 187.0));
        // too narrow, or another shape
        assert!(!screen(319.0, 179.0));
        assert!(!screen(160.0, 90.0));
        assert!(!screen(640.0, 480.0));
    }

    #[test]
    fn frame_count_is_duration_times_fps_plus_the_last_frame_of_a_one_shot() {
        assert_eq!(frame_count(&meta(1.0, 1.0, 1.0, false), 30.0), 31);
        assert_eq!(frame_count(&meta(1.0, 1.0, 1.0, true), 30.0), 30);
        assert_eq!(frame_count(&meta(1.0, 1.0, 2.5, false), 10.0), 26);
        // 1.5 frames round up to 2
        assert_eq!(frame_count(&meta(1.0, 1.0, 0.05, true), 30.0), 2);
        // never fewer than one
        assert_eq!(frame_count(&meta(1.0, 1.0, 0.0, false), 30.0), 1);
        assert_eq!(frame_count(&meta(1.0, 1.0, 0.0, true), 30.0), 1);
        assert_eq!(frame_count(&meta(1.0, 1.0, 0.01, true), 30.0), 1);
    }

    fn geo(o: &Opts) -> Geometry {
        let w = o.num("w");
        Geometry { size: [w, 6.0], origin: [w / 2.0, 5.0], frames: o.num("frames") as usize }
    }
    static GEO: Effect = Effect {
        meta: Meta { name: "geo", options: r#"{ "w": 8, "frames": 7 }"#, geometry: Some(geo), ..Meta::DEFAULT },
        ..Effect::EMPTY
    };
    static GEO_LOOP: Effect = Effect { meta: Meta { loop_: true, ..GEO.meta }, ..Effect::EMPTY };
    static FIXED: Effect = Effect { meta: Meta { origin: [3.0, 4.0], ..meta(16.0, 9.0, 2.0, false) }, ..Effect::EMPTY };

    #[test]
    fn canvas_is_the_fixed_meta_without_a_geometry() {
        assert_eq!(canvas(&FIXED, &RenderOpts::default(), 30.0), Geometry { size: [16.0, 9.0], origin: [3.0, 4.0], frames: 61 });
        assert_eq!(canvas(&FIXED, &RenderOpts::default(), 10.0).frames, 21);
    }

    #[test]
    fn canvas_follows_the_geometry_of_the_resolved_options() {
        // the defaults
        assert_eq!(canvas(&GEO, &RenderOpts::default(), 30.0), Geometry { size: [8.0, 6.0], origin: [4.0, 5.0], frames: 7 });
        // the caller's options over them
        let mut o = Opts::new();
        o.set("w", 20.0);
        let g = canvas(&GEO, &RenderOpts { options: Some(o), ..RenderOpts::default() }, 30.0);
        assert_eq!((g.size, g.origin, g.frames), ([20.0, 6.0], [10.0, 5.0], 7));
    }

    #[test]
    fn a_geometrys_frames_are_for_the_meta_fps_and_follow_another_fps_by_their_length() {
        let frames = |fx: &'static Effect, fps: f64| canvas(fx, &RenderOpts::default(), fps).frames;
        // 7 frames of a one-shot are 6 / 30 s; a loop's 7 are 7 / 30 s
        assert_eq!(frames(&GEO, 30.0), 7);
        assert_eq!(frames(&GEO, 10.0), 3);
        assert_eq!(frames(&GEO, 60.0), 13);
        assert_eq!(frames(&GEO_LOOP, 30.0), 7);
        // 7 / 30 s at 60 fps
        assert_eq!(frames(&GEO_LOOP, 60.0), 14);
        // 7 / 30 s at 10 fps is 2.33 frames
        assert_eq!(frames(&GEO_LOOP, 10.0), 2);
    }

    fn tick(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        p.px((t * 4.0).round(), 0.0, RED);
    }
    static TICK: Effect = Effect { meta: Meta { fps: 4.0, ..meta(8.0, 2.0, 1.0, false) }, draw: Some(tick), ..Effect::EMPTY };
    static TICK_LOOP: Effect = Effect { meta: Meta { fps: 4.0, ..meta(8.0, 2.0, 1.0, true) }, draw: Some(tick), ..Effect::EMPTY };

    #[test]
    fn render_frames_plays_a_one_shot_and_its_last_frame_at_one_step_per_frame() {
        let r = render_frames(&TICK, &opts(None, None));
        assert_eq!((r.n, r.frames.len(), r.fps), (5, 5, 4.0));
        assert_eq!(r.frames.iter().map(|f| f.t).collect::<Vec<_>>(), [0.0, 0.25, 0.5, 0.75, 1.0]);
        // frame i is drawn at t = i / 4: the effect marks x = i
        for (i, f) in r.frames.iter().enumerate() {
            let marked: Vec<usize> = (0..8 * 2).filter(|&k| f.raw[k] != 0).collect();
            assert_eq!(marked, [i], "frame {i}");
            assert_eq!(f.raw[i], RED);
        }
    }

    #[test]
    fn render_frames_plays_a_loop_without_repeating_its_first_frame() {
        let r = render_frames(&TICK_LOOP, &opts(None, None));
        assert_eq!(r.n, 4);
        assert_eq!(r.frames.iter().map(|f| f.t).collect::<Vec<_>>(), [0.0, 0.25, 0.5, 0.75]);
    }

    #[test]
    fn render_frames_at_another_fps_changes_the_count_and_the_times_the_effect_is_drawn_at() {
        let r = render_frames(&TICK, &opts(Some(2.0), None));
        assert_eq!((r.n, r.fps), (3, 2.0));
        assert_eq!(r.frames.iter().map(|f| f.t).collect::<Vec<_>>(), [0.0, 0.5, 1.0]);
        // t = 0, 0.5, 1: x = 0, 2, 4
        for (f, x) in r.frames.iter().zip([0, 2, 4]) {
            assert_eq!((0..8 * 2).filter(|&k| f.raw[k] != 0).collect::<Vec<_>>(), [x]);
        }
    }

    #[test]
    fn render_frames_adds_the_margin_on_each_side_and_shifts_the_drawing() {
        let r = render_frames(&TICK, &opts(None, Some(2)));
        assert_eq!((r.w, r.h, r.margin), (12, 6, 2));
        assert_eq!(r.pivot, [0.0, 0.0]);
        let marked: Vec<usize> = (0..12 * 6).filter(|&k| r.frames[1].raw[k] != 0).collect();
        // frame 1: x = 1, which the margin moves to (3, 2)
        assert_eq!(marked, [2 * 12 + 3]);
        assert_eq!(r.frames[1].raw.len(), 12 * 6);
        assert_eq!(r.frames[1].color.len(), 12 * 6 * 4);
    }

    #[test]
    fn render_frames_rgba_is_over_the_backdrop_or_transparent() {
        // "black" is opaque black wherever nothing is drawn, "none" is transparent
        let mut o = opts(None, None);
        o.bg = Some("black".into());
        let f = &render_frames(&TICK, &o).frames[0];
        assert_eq!(rgba_at(&f.color, 8, 0, 0), [255, 0, 0, 255]);
        assert_eq!(rgba_at(&f.color, 8, 5, 1), [0, 0, 0, 255]);
        // the bare effect stays on transparency whatever the backdrop
        assert_eq!(rgba_at(&f.clear, 8, 0, 0), [255, 0, 0, 255]);
        assert_eq!(rgba_at(&f.clear, 8, 5, 1), [0, 0, 0, 0]);
        let f = &render_frames(&TICK, &opts(None, None)).frames[0];
        assert_eq!(rgba_at(&f.color, 8, 5, 1), [0, 0, 0, 0]);
    }

    fn glow(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.light(0.0, 0.0, 0x00ff_64c8, 1.0);
        p.light(3.0, 3.0, 0x00ff_64c8, 1.0);
    }
    static GLOW: Effect = Effect { meta: meta(24.0, 24.0, 0.0, false), draw: Some(glow), ..Effect::EMPTY };
    static GLOW_SCREEN: Effect = Effect { meta: meta(320.0, 180.0, 0.0, false), draw: Some(glow), ..Effect::EMPTY };

    #[test]
    fn render_frames_fades_the_light_at_the_edges_only_without_margin_and_off_screen() {
        let r = render_frames(&GLOW, &opts(None, None));
        let l = &r.frames[0].light;
        // 0 and 3 pixels from the edge: smoothstep of (d + 0.5) / 8 of each channel, alpha kept
        assert_eq!(l[0], 0xff03_0102);
        assert_eq!(l[3 * 24 + 3], 0xff68_2951);
        // a margin: nothing is faded, the lights moved in by it
        let l = &render_frames(&GLOW, &opts(None, Some(3))).frames[0].light;
        assert_eq!((l[3 * 30 + 3], l[6 * 30 + 6]), (LIT, LIT));
        // a screen effect: nothing is faded
        let l = &render_frames(&GLOW_SCREEN, &opts(None, None)).frames[0].light;
        assert_eq!(l[0], LIT);
    }

    // ---- edge_fade

    fn lit_frame(w: usize, h: usize, at: &[(usize, usize, u32)]) -> Frame {
        let mut f = create_frame(w, h, 0, 0);
        for &(x, y, c) in at {
            f.light[y * w + x] = c;
        }
        f
    }
    /// `LIT` after the fade at 0, 3 and 7 pixels in with e = 8: smoothstep of (d + 0.5) / 8 per channel.
    const EE0: u32 = 0xff03_0102;
    const EE3: u32 = 0xff68_2951;
    const EE7: u32 = 0xfffc_63c6;

    #[test]
    fn edge_fade_scales_the_light_by_a_smoothstep_of_the_distance_to_the_nearest_edge() {
        let mut f = lit_frame(20, 20, &[(0, 10, LIT), (3, 10, LIT), (7, 10, LIT), (8, 10, LIT), (10, 10, LIT), (11, 10, LIT), (12, 10, LIT)]);
        edge_fade(&mut f, 8);
        assert_eq!(f.light[10 * 20], EE0);
        assert_eq!(f.light[10 * 20 + 3], EE3);
        assert_eq!(f.light[10 * 20 + 7], EE7);
        // from the e-th pixel on, nothing changes
        assert_eq!(f.light[10 * 20 + 8], LIT);
        assert_eq!(f.light[10 * 20 + 10], LIT);
        // on the far side the band starts 8 pixels from the right edge: x = 11 is the 8th, x = 12 the 7th
        assert_eq!(f.light[10 * 20 + 11], LIT);
        assert_eq!(f.light[10 * 20 + 12], EE7);
    }

    #[test]
    fn edge_fade_is_the_same_from_every_side_and_by_the_nearer_edge_at_a_corner() {
        let mut f = lit_frame(20, 20, &[(19, 10, LIT), (10, 0, LIT), (10, 19, LIT), (0, 0, LIT), (19, 19, LIT), (3, 0, LIT), (16, 19, LIT)]);
        edge_fade(&mut f, 8);
        for (x, y) in [(19, 10), (10, 0), (10, 19), (0, 0), (19, 19)] {
            assert_eq!(f.light[y * 20 + x], EE0, "({x}, {y})");
        }
        // (3, 0) is 3 from the left but 0 from the top; (16, 19) 3 from the right, 0 from the bottom
        assert_eq!(f.light[3], EE0);
        assert_eq!(f.light[19 * 20 + 16], EE0);
        let mut g = lit_frame(20, 20, &[(3, 3, LIT), (16, 16, LIT)]);
        edge_fade(&mut g, 8);
        assert_eq!((g.light[3 * 20 + 3], g.light[16 * 20 + 16]), (EE3, EE3));
    }

    #[test]
    fn edge_fade_keeps_alpha_and_leaves_colour_and_unlit_pixels() {
        let mut f = lit_frame(20, 20, &[(0, 10, 0x80ff_64c8), (0, 5, 0xff00_0000)]);
        f.color[10 * 20] = RED;
        edge_fade(&mut f, 8);
        assert_eq!(f.light[10 * 20], 0x8003_0102);
        // alpha alone is no light
        assert_eq!(f.light[5 * 20], 0xff00_0000);
        assert_eq!(f.color[10 * 20], RED);
    }

    #[test]
    fn edge_fade_takes_the_width_of_the_band_as_a_parameter_and_fades_a_canvas_narrower_than_it() {
        // e = 4: 3 pixels in is u = 3.5 / 4
        let mut f = lit_frame(20, 20, &[(3, 10, LIT), (4, 10, LIT)]);
        edge_fade(&mut f, 4);
        assert_eq!(f.light[10 * 20 + 3], 0xfff4_60bf);
        assert_eq!(f.light[10 * 20 + 4], LIT);
        // 6 x 6 is within 2 of an edge everywhere (e = 8): the middle is 2 in
        let mut f = lit_frame(6, 6, &[(3, 3, LIT)]);
        edge_fade(&mut f, 8);
        assert_eq!(f.light[3 * 6 + 3], 0xff3b_172e);
    }

    // ---- backdrop, actor, and the two passes

    fn order_back(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num("bx"), o.num("by"), RED);
    }
    fn order_front(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num("fx"), o.num("fy"), GREEN);
    }
    const ORDER_META: Meta = Meta { origin: [12.0, 20.0], actor: 1, ..meta(24.0, 24.0, 0.0, false) };
    static ORDER: Effect = Effect { meta: ORDER_META, draw_back: Some(order_back), draw: Some(order_front), ..Effect::EMPTY };
    static ORDER_NO_ACTOR: Effect = Effect { meta: Meta { actor: 0, ..ORDER_META }, draw_back: Some(order_back), draw: Some(order_front), ..Effect::EMPTY };
    static ACTOR_ONLY: Effect = Effect { meta: ORDER_META, ..Effect::EMPTY };

    /// The pixel (x, y) of the canvas as options for `ORDER`: its back mark at `back`, its front mark at `front`.
    fn order_opts(back: (usize, usize), front: (usize, usize)) -> RenderOpts {
        let mut o = Opts::new();
        // marks are drawn relative to the origin (12, 20)
        o.set("bx", back.0 as f64 - 12.0).set("by", back.1 as f64 - 20.0);
        o.set("fx", front.0 as f64 - 12.0).set("fy", front.1 as f64 - 20.0);
        RenderOpts { options: Some(o), ..opts(None, None) }
    }

    #[test]
    fn the_actor_is_drawn_between_the_back_and_the_front_pass() {
        // two pixels the stand-in covers fully
        let alone = render_frames(&ACTOR_ONLY, &opts(None, None)).frames.remove(0);
        let covered: Vec<usize> = (0..24 * 24).filter(|&i| alone.color[i * 4 + 3] == 255).collect();
        assert!(covered.len() > 2);
        let (p, q) = (covered[0], *covered.last().unwrap());
        assert_ne!(p, q);
        let xy = |i: usize| (i % 24, i / 24);
        let f = &render_frames(&ORDER, &order_opts(xy(p), xy(q))).frames[0];
        // behind the actor: the back mark is covered; in front: the front mark covers it
        assert_eq!(rgba_at(&f.color, 24, xy(p).0, xy(p).1), rgba_at(&alone.color, 24, xy(p).0, xy(p).1));
        assert_eq!(rgba_at(&f.color, 24, xy(q).0, xy(q).1), [0, 255, 0, 255]);
        // nothing else changed
        for i in 0..24 * 24 {
            if i != q {
                assert_eq!(f.color[i * 4..i * 4 + 4], alone.color[i * 4..i * 4 + 4], "pixel {i}");
            }
        }
    }

    #[test]
    fn the_bare_effect_has_both_passes_in_draw_order_and_no_actor() {
        let alone = render_frames(&ACTOR_ONLY, &opts(None, None)).frames.remove(0);
        let covered: Vec<usize> = (0..24 * 24).filter(|&i| alone.color[i * 4 + 3] == 255).collect();
        let (p, q) = (covered[0], *covered.last().unwrap());
        let xy = |i: usize| (i % 24, i / 24);
        let f = &render_frames(&ORDER, &order_opts(xy(p), xy(q))).frames[0];
        // not split: both marks on the one buffer, the actor not in it
        assert_eq!((0..24 * 24).filter(|&i| f.raw[i] != 0).collect::<Vec<_>>(), {
            let mut v = vec![p, q];
            v.sort();
            v
        });
        assert_eq!((f.raw[p], f.raw[q]), (RED, GREEN));
        assert_eq!(rgba_at(&f.clear, 24, xy(p).0, xy(p).1), [255, 0, 0, 255]);
        assert_eq!(rgba_at(&f.clear, 24, xy(q).0, xy(q).1), [0, 255, 0, 255]);
        assert_eq!(f.clear.chunks(4).filter(|c| c[3] != 0).count(), 2);
        // both marks on one pixel: the front one is on top
        let f = &render_frames(&ORDER, &order_opts(xy(p), xy(p))).frames[0];
        assert_eq!(f.raw[p], GREEN);
        assert_eq!(rgba_at(&f.color, 24, xy(p).0, xy(p).1), [0, 255, 0, 255]);
    }

    #[test]
    fn an_effect_without_an_actor_or_a_render_without_one_shows_the_back_pass_uncovered() {
        let alone = render_frames(&ACTOR_ONLY, &opts(None, None)).frames.remove(0);
        let p = (0..24 * 24).find(|&i| alone.color[i * 4 + 3] == 255).unwrap();
        let o = order_opts((p % 24, p / 24), (0, 0));
        let f = &render_frames(&ORDER_NO_ACTOR, &o).frames[0];
        assert_eq!(rgba_at(&f.color, 24, p % 24, p / 24), [255, 0, 0, 255]);
        let o = RenderOpts { no_actor: true, ..o };
        let f = &render_frames(&ORDER, &o).frames[0];
        assert_eq!(rgba_at(&f.color, 24, p % 24, p / 24), [255, 0, 0, 255]);
        assert_eq!(f.color.chunks(4).filter(|c| c[3] != 0).count(), 2);
    }

    // ---- what RenderOpts hands on

    fn seeded(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num_or("seed", 0.0), 0.0, RED);
    }
    static SEEDED: Effect = Effect { meta: meta(8.0, 1.0, 0.0, false), draw: Some(seeded), ..Effect::EMPTY };

    #[test]
    fn render_frames_hands_its_seed_to_the_effect() {
        let marked = |seed: f64| {
            let f = &render_frames(&SEEDED, &RenderOpts { seed: Some(seed), ..opts(None, None) }).frames[0];
            (0..8).filter(|&k| f.raw[k] != 0).collect::<Vec<_>>()
        };
        assert_eq!((marked(3.0), marked(5.0)), (vec![3], vec![5]));
    }

    fn actor_in(t: f64, _o: &Opts) -> f64 {
        if t < 0.5 {
            0.0
        } else {
            1.0
        }
    }
    const ACTOR_IN_META: Meta = Meta { origin: [12.0, 20.0], actor: 1, fps: 4.0, ..meta(24.0, 24.0, 1.0, false) };
    static ACTOR_IN: Effect = Effect { meta: ACTOR_IN_META, actor_alpha: Some(actor_in), ..Effect::EMPTY };
    static ACTOR_IN_LOOP: Effect = Effect { meta: Meta { loop_: true, ..ACTOR_IN_META }, actor_alpha: Some(actor_in), ..Effect::EMPTY };

    #[test]
    fn the_actor_appears_in_the_frame_where_the_effect_first_asks_for_it() {
        let shown = |fx: &'static Effect| render_frames(fx, &opts(None, None)).frames.iter().map(|f| f.color.chunks(4).any(|c| c[3] != 0)).collect::<Vec<_>>();
        // frames at 0, 0.25, 0.5, 0.75 and (a one-shot) 1 s: the actor is there from 0.5 s on
        assert_eq!(shown(&ACTOR_IN), [false, false, true, true, true]);
        assert_eq!(shown(&ACTOR_IN_LOOP), [false, false, true, true]);
    }

    fn actor_until(t: f64, _o: &Opts) -> f64 {
        if t <= 0.9 {
            1.0
        } else {
            0.0
        }
    }
    static ACTOR_UNTIL: Effect = Effect { meta: Meta { origin: [12.0, 20.0], actor: 1, fps: 4.0, ..meta(24.0, 24.0, 0.9, false) }, actor_alpha: Some(actor_until), ..Effect::EMPTY };

    /// A one-shot's last frame can lie past its duration (frames at 0 to 1 s for 0.9 s); the effect is asked for
    /// its alpha at the duration, not past it. (A loop's wrapped time cannot be told from the raw one here: its
    /// last frame always lies before the duration.)
    #[test]
    fn the_actor_alpha_of_a_one_shots_last_frame_is_asked_at_the_duration() {
        let shown = render_frames(&ACTOR_UNTIL, &opts(None, None)).frames.iter().map(|f| f.color.chunks(4).any(|c| c[3] != 0)).collect::<Vec<_>>();
        assert_eq!(shown, [true; 5]);
    }

    #[test]
    fn the_actor_is_mirrored_with_the_flip_option() {
        let seen = |flip: bool| {
            let mut o = Opts::new();
            o.set("flip", flip);
            let f = &render_frames(&ACTOR_ONLY, &RenderOpts { options: Some(o), ..opts(None, None) }).frames[0];
            (0..24 * 24).map(|i| f.color[i * 4 + 3] != 0).collect::<Vec<bool>>()
        };
        let (plain, flipped) = (seen(false), seen(true));
        assert!(plain.iter().any(|&b| b));
        assert_ne!(plain, flipped, "the figure is not its own mirror image, or this proves nothing");
        // about the line between the cells either side of its feet, x = 12 on this canvas
        let mirrored: Vec<bool> = (0..24 * 24).map(|i| plain[i / 24 * 24 + 23 - i % 24]).collect();
        assert_eq!(flipped, mirrored);
    }

    // ---- render_act

    fn act_mark(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num_or("seed", 0.0), -30.0 + o.num_or("dy", 0.0), GREEN);
    }
    const ACT_META: Meta = Meta { origin: [8.0, 8.0], ..meta(16.0, 16.0, 1.0, false) };
    const fn acted(meta: Meta, act: fn() -> crate::core::act::Act) -> Effect {
        Effect { meta, draw: Some(act_mark), act: Some(act), ..Effect::EMPTY }
    }
    static ACTED: Effect = acted(ACT_META, || Act { targets: vec![TargetDef { x: Some(40.0) }], ..Act::DEFAULT });
    static ACTED_LOOP: Effect = acted(Meta { loop_: true, ..ACT_META }, || Act { poses: Some(vec![key(-0.5, Pose::new()), key(1.5, Pose::new())]), ..Act::DEFAULT });
    static ACTED_HIT: Effect = acted(ACT_META, || Act { hits: vec![Hit { t: 0.5, stop: Some(0.25), ..Hit::DEFAULT }], ..Act::DEFAULT });
    static ACTED_SHAKE: Effect = acted(ACT_META, || Act { hits: vec![Hit { t: 0.25, shake: Some(0.5), amp: Some(6.0), ..Hit::DEFAULT }], ..Act::DEFAULT });

    /// Only the effect's one pixel: no actor, no target, on transparency.
    fn act_opts(fps: f64) -> RenderOpts {
        RenderOpts { fps: Some(fps), bg: Some("none".into()), no_actor: true, no_target: true, ..RenderOpts::default() }
    }
    fn lit_cells(rgba: &[u8], w: usize) -> Vec<(usize, usize)> {
        rgba.chunks(4).enumerate().filter(|(_, c)| c[3] != 0).map(|(i, _)| (i % w, i / w)).collect()
    }

    #[test]
    fn render_act_sizes_the_canvas_from_the_acts_bounds_and_pad_and_puts_the_feet_at_the_pivot() {
        let b = crate::core::act::act_bounds(&ACTED);
        let narrow = render_act(&ACTED, &act_opts(8.0));
        // the default pad is 6 px all round
        assert_eq!((narrow.w, narrow.h), ((b[2] - b[0] + 12.0) as usize, (b[3] - b[1] + 12.0) as usize));
        assert_eq!(narrow.pivot, [6.0 - b[0], 6.0 - b[1]]);
        assert_eq!((narrow.margin, narrow.fps), (0, 8.0));
        let wide = render_act(&ACTED, &RenderOpts { pad: Some(10.0), ..act_opts(8.0) });
        assert_eq!((wide.w, wide.h), (narrow.w + 8, narrow.h + 8));
        assert_eq!(wide.pivot, [narrow.pivot[0] + 4.0, narrow.pivot[1] + 4.0]);
        // the effect's pixel is drawn 30 above the feet
        for r in [&narrow, &wide] {
            assert_eq!(lit_cells(&r.frames[0].clear, r.w), [(r.pivot[0] as usize, r.pivot[1] as usize - 30)]);
        }
    }

    #[test]
    fn render_act_plays_a_one_shot_to_its_end_and_holds_the_last_pose() {
        let n = |o: RenderOpts| render_act(&ACTED, &o).n;
        // the first frame, then 8 steps of 1/8 s to the end of the act at 1 s, then 0.3 s held: 3 frames
        assert_eq!(n(act_opts(8.0)), 1 + 8 + 3);
        let r = render_act(&ACTED, &act_opts(8.0));
        assert_eq!((r.frames.len(), r.n), (12, 12));
        assert_eq!(r.frames.iter().map(|f| f.t).collect::<Vec<_>>(), (0..12).map(|i| i as f64 / 8.0).collect::<Vec<_>>());
        assert_eq!(n(RenderOpts { hold: Some(0.0), ..act_opts(8.0) }), 9);
        assert_eq!(n(RenderOpts { hold: Some(1.0), ..act_opts(8.0) }), 9 + 8);
        // `seconds` cuts it short: 0.5 s is 4 steps, and the hold follows
        assert_eq!(n(RenderOpts { seconds: Some(0.5), ..act_opts(8.0) }), 1 + 4 + 3);
    }

    #[test]
    fn render_act_runs_a_loop_for_two_laps_from_its_windup_and_holds_nothing() {
        let r = render_act(&ACTED_LOOP, &act_opts(8.0));
        // the windup starts the clock at -0.5 s; two laps of 1 s on top of that are 2.5 s, 20 steps
        assert_eq!(r.n, 21);
        assert_eq!((r.frames[0].t, r.frames[20].t), (-0.5, 2.0));
    }

    #[test]
    fn render_act_marks_the_frames_frozen_on_a_hit() {
        let r = render_act(&ACTED_HIT, &act_opts(8.0));
        // the hit at 0.5 s holds the act for 0.25 s: two frozen frames, and the clock stands still for a third
        assert_eq!((0..r.n).filter(|&i| r.frames[i].frozen).collect::<Vec<_>>(), [4, 5]);
        assert_eq!([3, 4, 5, 6, 7].map(|i| r.frames[i].t), [0.375, 0.5, 0.5, 0.5, 0.625]);
        // 1 s of act and the three extra frames of the freeze, one more than it took, and the hold
        assert_eq!(r.n, 1 + 10 + 3);
    }

    #[test]
    fn render_act_throws_color_by_the_shake_and_leaves_clear_where_it_is() {
        let r = render_act(&ACTED_SHAKE, &act_opts(8.0));
        let home = lit_cells(&r.frames[0].clear, r.w);
        assert_eq!(home.len(), 1);
        // the same act run alongside says how far each frame is thrown
        let mut o = Opts::new();
        o.set("x", r.pivot[0]).set("y", r.pivot[1]);
        let mut a = create_act(&ACTED_SHAKE, &o);
        let mut thrown = 0;
        for (i, f) in r.frames.iter().enumerate().take(9) {
            if i > 0 {
                a.update(1.0 / 8.0);
            }
            let [sx, sy] = a.shake();
            assert_eq!(lit_cells(&f.clear, r.w), home, "frame {i}: clear is the picture before the shake");
            let to = ((home[0].0 as f64 + sx) as usize, (home[0].1 as f64 + sy) as usize);
            assert_eq!(lit_cells(&f.color, r.w), [to], "frame {i}, thrown by ({sx}, {sy})");
            thrown += usize::from(sx != 0.0 || sy != 0.0);
        }
        assert!(thrown >= 2, "{thrown} frames thrown");
    }

    #[test]
    fn render_act_leaves_out_the_actor_and_the_target_when_told_to() {
        let lit = |no_actor: bool, no_target: bool| {
            let r = render_act(&ACTED, &RenderOpts { no_actor, no_target, ..act_opts(8.0) });
            lit_cells(&r.frames[0].clear, r.w).len()
        };
        let (neither, actor, target, both) = (lit(true, true), lit(false, true), lit(true, false), lit(false, false));
        assert_eq!(neither, 1);
        assert!(actor > 100 && target > 100, "actor {actor}, target {target}");
        assert!(both > actor && both > target, "both {both}");
    }

    #[test]
    fn render_act_hands_its_seed_and_options_to_the_effect() {
        let mut o = Opts::new();
        o.set("dy", 4.0);
        let r = render_act(&ACTED, &RenderOpts { seed: Some(5.0), options: Some(o), ..act_opts(8.0) });
        assert_eq!(lit_cells(&r.frames[0].clear, r.w), [(r.pivot[0] as usize + 5, r.pivot[1] as usize - 30 + 4)]);
    }
}
