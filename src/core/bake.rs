//! Baking an effect into a sprite sheet per layer, one frame at a time.

use super::fx::{clear_frame, create_split_frame, layer_rgba, Effect, Frame, FxInstance};
use super::painter::Layer;
use super::render::{canvas, edge_fade, instance, RenderOpts};

/// An effect being baked into a sprite sheet per layer: its frames come in the order they play (`step`), or in any
/// order for a draw-only effect (`frame_at`).
pub struct Bake {
    inst: FxInstance,
    frame: Frame,
    fps: f64,
    origin: [f64; 2],
    n: usize,
    i: usize,
    fade: bool,
}

impl Bake {
    /// Uses `opts.fps`, `seed`, `margin`, `options`; the rest of `RenderOpts` is ignored (no backdrop, no actor). The
    /// canvas is the look's (`render::canvas`: `meta.geometry` of its options).
    pub fn new(effect: &'static Effect, opts: &RenderOpts) -> Bake {
        let meta = &effect.meta;
        let m = opts.margin.unwrap_or(0);
        let fps = opts.fps.unwrap_or(meta.fps);
        let g = canvas(effect, opts, fps);
        let (w, h) = (g.size[0] as usize + m * 2, g.size[1] as usize + m * 2);
        let mi = m as i32;
        let inst = instance(effect, opts);
        Bake {
            inst,
            frame: create_split_frame(w, h, -mi, -mi),
            fps,
            origin: g.origin,
            n: g.frames,
            i: 0,
            fade: m == 0 && !meta.screen,
        }
    }
    /// Frame size, margin included.
    pub fn size(&self) -> (usize, usize) {
        (self.frame.w, self.frame.h)
    }
    /// The effect's origin in the look's canvas, margin not included (`Rendered::pivot`).
    pub fn origin(&self) -> [f64; 2] {
        self.origin
    }
    pub fn fps(&self) -> f64 {
        self.fps
    }
    /// How many frames it bakes in all.
    pub fn frames(&self) -> usize {
        self.n
    }
    /// Paint the next frame into `frame()`; false after the last.
    pub fn step(&mut self) -> bool {
        if self.i >= self.n {
            return false;
        }
        if self.i > 0 {
            self.inst.update(1.0 / self.fps);
        }
        self.paint();
        self.i += 1;
        true
    }
    /// Paint frame `i` (< `frames()`) into `frame()` of a draw-only effect, bit-identical to the `i`th `step`, in
    /// any order and apart from `step`.
    pub fn frame_at(&mut self, i: usize) -> &Frame {
        assert!(i < self.n, "{}: frame {i} of {}", self.inst.meta.name, self.n);
        // the same sum `step` reaches by adding the frame time i times
        let dt = 1.0 / self.fps;
        let mut t = 0.0;
        for _ in 0..i {
            t += dt;
        }
        self.inst.seek(t);
        self.paint();
        &self.frame
    }
    /// Paint the instance at its time into the frame and fade its edges.
    fn paint(&mut self) {
        clear_frame(&mut self.frame);
        self.inst.draw(&mut self.frame, None);
        if self.fade {
            edge_fade(&mut self.frame, 8);
        }
    }
    /// Whether `step` fades the frame's edges (no margin and not a screen effect).
    pub fn fade(&self) -> bool {
        self.fade
    }
    /// The split frame of the last `step` or `frame_at`.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }
    /// Each layer of `frame()` that holds pixels as RGBA (`w * h * 4`), in `Layer::ALL` order.
    pub fn rgba(&self) -> Vec<(Layer, Vec<u8>)> {
        Layer::ALL.into_iter().filter(|&l| holds(&self.frame, l)).map(|l| (l, layer_rgba(&self.frame, l))).collect()
    }
}

/// Whether a layer of a split frame holds anything: a colour layer any alpha, the light any colour.
pub fn holds(f: &Frame, layer: Layer) -> bool {
    let px = f.pixels(layer);
    if layer == Layer::Light {
        px.iter().any(|c| c & 0xffffff != 0)
    } else {
        px.iter().any(|c| c >> 24 != 0)
    }
}

/// Each frame's layers as RGBA (`rgba`): those that hold pixels, in `Layer::ALL` order.
impl Iterator for Bake {
    type Item = Vec<(Layer, Vec<u8>)>;
    fn next(&mut self) -> Option<Self::Item> {
        if !self.step() {
            return None;
        }
        Some(self.rgba())
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.n - self.i;
        (left, Some(left))
    }
}
impl ExactSizeIterator for Bake {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fx::{create_frame, painter_for, Geometry, Meta, Opts};
    use crate::core::painter::Painter;
    use crate::core::testkit::{art, drawn};

    /// Paints Base always; Front only with the option on, and then only in frames from the second on.
    fn stray(p: &mut Painter<'_>, t: f64, o: &Opts) {
        p.px(0.0, 0.0, 0xff00_00ff);
        if o.num("stray") > 0.0 && t > 0.0 {
            p.on(Layer::Front);
            p.px(1.0, 0.0, 0xff00_ff00);
        }
    }
    static STRAY: Effect = Effect {
        meta: Meta { name: "stray", geometry: crate::fixed!(size: [4.0, 4.0], origin: [0.0, 0.0]), duration: 0.2, options: r#"{ "stray": 0 }"#, ..Meta::DEFAULT },
        draw: Some(stray),
        ..Effect::EMPTY
    };

    fn stray_bake(stray: f64) -> Bake {
        let mut o = Opts::from_json(STRAY.meta.options());
        o.set("stray", stray);
        Bake::new(&STRAY, &RenderOpts { options: Some(o), ..RenderOpts::default() })
    }

    #[test]
    fn yields_a_layer_an_option_paints_on_only_in_the_looks_and_frames_that_draw_on_it() {
        let layers = |stray: f64| -> Vec<Vec<Layer>> {
            stray_bake(stray).map(|f| f.iter().map(|(l, _)| *l).collect()).collect()
        };
        assert!(layers(0.0).iter().all(|f| f == &[Layer::Base]));
        let with = layers(1.0);
        assert!(with.len() > 1);
        assert_eq!(with[0], [Layer::Base]);
        assert!(with[1..].iter().all(|f| f == &[Layer::Base, Layer::Front]));
    }

    /// Pixels whose place and colour follow t's bits, at a frame rate whose frame time doesn't add up exactly.
    fn drift(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        let bits = t.to_bits();
        p.px((10 + bits % 4) as f64, (10 + (bits >> 2) % 4) as f64, 0xff00_0000 | (bits >> 8) as u32 & 0xffffff);
        p.on(Layer::Front);
        p.px(10.0 + (t * 30.0) % 4.0, 12.0, 0xff00_ff00);
    }
    static DRIFT: Effect = Effect {
        meta: Meta { name: "drift", geometry: crate::fixed!(size: [24.0, 24.0], origin: [0.0, 0.0]), duration: 2.0, ..Meta::DEFAULT },
        draw: Some(drift),
        ..Effect::EMPTY
    };

    #[test]
    fn frame_at_paints_what_step_paints() {
        let opts = RenderOpts { fps: Some(7.0), ..RenderOpts::default() };
        let mut seq = Bake::new(&DRIFT, &opts);
        let mut steps = Vec::new();
        while seq.step() {
            steps.push(seq.frame().clone());
        }
        assert!(steps.iter().all(|f| holds(f, Layer::Base) && holds(f, Layer::Front)));
        let mut at = Bake::new(&DRIFT, &opts);
        assert_eq!(steps.len(), at.frames());
        // backwards, so no frame follows the one before it
        for i in (0..steps.len()).rev() {
            let f = at.frame_at(i);
            for l in Layer::ALL {
                assert!(f.pixels(l) == steps[i].pixels(l), "frame {i} {}", l.name());
            }
        }
    }

    #[test]
    fn on_sorts_pixels() {
        let red = 0xff00_00ff;
        let mut f = create_split_frame(4, 4, 0, 0);
        {
            let mut p = painter_for(&mut f);
            p.on(Layer::Back);
            p.px(1.0, 2.0, red);
        }
        let i = 2 * 4 + 1;
        assert_eq!(f.pixels(Layer::Back)[i], red);
        assert_eq!(f.pixels(Layer::Base)[i], 0);
        assert_eq!(f.pixels(Layer::Front)[i], 0);
        let mut g = create_frame(4, 4, 0, 0);
        {
            let mut p = painter_for(&mut g);
            p.on(Layer::Back);
            p.px(1.0, 2.0, red);
        }
        assert_eq!(g.color[i], red);
        assert!(g.pixels(Layer::Back).is_empty());
    }

    const RED: u32 = 0xff00_00ff;
    const GREEN: u32 = 0xff00_ff00;
    /// A light of (r, g, b) = (200, 100, 255).
    const LIGHT: u32 = 0x00ff_64c8;

    /// `w` x `h` rows of `.` with a `#` at each of `set`.
    fn rows(w: usize, h: usize, set: &[(usize, usize)]) -> String {
        (0..h).map(|y| (0..w).map(|x| if set.contains(&(x, y)) { '#' } else { '.' }).collect::<String>()).collect::<Vec<_>>().join("\n")
    }
    fn rgba_at(buf: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * w + x) * 4;
        buf[i..i + 4].try_into().unwrap()
    }
    fn layer_buf(bake: &Bake, l: Layer) -> Vec<u8> {
        bake.rgba().into_iter().find(|(k, _)| *k == l).unwrap().1
    }
    fn opts(fps: Option<f64>, margin: Option<usize>) -> RenderOpts {
        RenderOpts { fps, margin, ..RenderOpts::default() }
    }

    const fn timed(duration: f64, loop_: bool) -> Meta {
        Meta { name: "timed", geometry: crate::fixed!(size: [4.0, 4.0], origin: [0.0, 0.0]), duration, loop_, ..Meta::DEFAULT }
    }
    static ONE_SHOT: Effect = Effect { meta: timed(1.0, false), ..Effect::EMPTY };

    fn seeded(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num("seed"), 0.0, RED);
    }
    static SEEDED: Effect = Effect { meta: Meta { name: "seeded", geometry: crate::fixed!(size: [8.0, 1.0], origin: [0.0, 0.0]), ..Meta::DEFAULT }, draw: Some(seeded), ..Effect::EMPTY };

    #[test]
    fn bake_hands_its_seed_to_the_effect() {
        let marked = |seed: f64| {
            let mut bake = Bake::new(&SEEDED, &RenderOpts { seed: Some(seed), ..RenderOpts::default() });
            assert!(bake.step());
            art(bake.frame(), Layer::Base)
        };
        assert_eq!((marked(2.0), marked(6.0)), (rows(8, 1, &[(2, 0)]), rows(8, 1, &[(6, 0)])));
    }

    #[test]
    fn iterates_exactly_its_frames_then_stops() {
        let mut bake = Bake::new(&ONE_SHOT, &opts(Some(4.0), None));
        assert_eq!(bake.fps(), 4.0);
        assert_eq!(bake.len(), 5);
        assert!(bake.next().is_some());
        assert!(bake.next().is_some());
        assert_eq!(bake.len(), 3);
        assert_eq!(bake.by_ref().count(), 3);
        assert_eq!(bake.len(), 0);
        assert!(!bake.step());
        assert!(bake.next().is_none());
    }

    fn tick(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        p.px((t * 4.0).round(), 0.0, RED);
    }
    static TICK: Effect = Effect { meta: Meta { name: "tick", geometry: crate::fixed!(size: [8.0, 1.0], origin: [0.0, 0.0]), ..Meta::DEFAULT }, draw: Some(tick), ..Effect::EMPTY };
    static TICK_LOOP: Effect = Effect {
        meta: Meta { name: "tick-loop", geometry: crate::fixed!(size: [8.0, 1.0], origin: [0.0, 0.0]), loop_: true, ..Meta::DEFAULT },
        draw: Some(tick),
        ..Effect::EMPTY
    };

    #[test]
    fn step_paints_frame_i_at_time_i_over_fps() {
        let xs = |fx: &'static Effect, fps: f64| -> Vec<String> {
            let mut bake = Bake::new(fx, &opts(Some(fps), None));
            let mut out = Vec::new();
            while bake.step() {
                out.push(art(bake.frame(), Layer::Base));
            }
            out
        };
        // 4 fps: frame i is at t = i / 4, so the effect draws at x = i; a one-shot's 1 s adds the frame at t = 1
        assert_eq!(xs(&TICK, 4.0), (0..5).map(|i| rows(8, 1, &[(i, 0)])).collect::<Vec<_>>());
        assert_eq!(xs(&TICK_LOOP, 4.0), (0..4).map(|i| rows(8, 1, &[(i, 0)])).collect::<Vec<_>>());
        // 2 fps: frame i is at t = i / 2
        assert_eq!(xs(&TICK, 2.0), [0, 2, 4].map(|x| rows(8, 1, &[(x, 0)])));
    }

    fn geo(o: &Opts) -> Geometry {
        let w = o.num("w");
        Geometry { size: [w, 6.0], origin: [w / 2.0, 5.0] }
    }
    /// A mark on the origin on Base, and one on Front a row above it that moves right one pixel per 0.1 s.
    fn geo_draw(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        p.px(0.0, 0.0, RED);
        p.on(Layer::Front);
        p.px((t * 10.0).round(), -1.0, GREEN);
    }
    static GEO: Effect = Effect {
        meta: Meta { name: "geo", options: r#"{ "w": 8 }"#, duration: 0.3, geometry: geo, ..Meta::DEFAULT },
        draw: Some(geo_draw),
        ..Effect::EMPTY
    };
    fn geo_opts(w: f64, fps: Option<f64>, margin: Option<usize>) -> RenderOpts {
        let mut o = Opts::new();
        o.set("w", w);
        RenderOpts { fps, margin, options: Some(o), ..RenderOpts::default() }
    }

    #[test]
    fn canvas_and_frame_count_follow_the_geometry_of_the_options() {
        // the defaults of the options: 8 wide; the frames of 0.3 s at 30 fps
        let mut bake = Bake::new(&GEO, &RenderOpts::default());
        assert_eq!((bake.size(), bake.frames()), ((8, 6), 10));
        assert!(bake.step());
        // drawn on the origin of the look: (w / 2, 5)
        assert_eq!(art(bake.frame(), Layer::Base), rows(8, 6, &[(4, 5)]));
        assert_eq!(art(bake.frame(), Layer::Front), rows(8, 6, &[(4, 4)]));
        // other options, other canvas
        let mut bake = Bake::new(&GEO, &geo_opts(10.0, None, None));
        assert_eq!((bake.size(), bake.frames()), ((10, 6), 10));
        assert!(bake.step());
        assert_eq!(art(bake.frame(), Layer::Base), rows(10, 6, &[(5, 5)]));
    }

    #[test]
    fn frames_follow_the_duration_at_another_fps() {
        // 0.3 s one-shot: 9 frames and the last one at 30 fps, 3 and the last one at 10 fps
        let bake = Bake::new(&GEO, &geo_opts(8.0, Some(10.0), None));
        assert_eq!((bake.frames(), bake.fps()), (4, 10.0));
        assert_eq!(Bake::new(&GEO, &geo_opts(8.0, Some(30.0), None)).frames(), 10);
    }

    #[test]
    fn margin_widens_the_frame_on_each_side_and_shifts_the_drawing() {
        let mut bake = Bake::new(&GEO, &geo_opts(8.0, None, Some(3)));
        assert_eq!(bake.size(), (14, 12));
        assert!(bake.step());
        assert_eq!(art(bake.frame(), Layer::Base), rows(14, 12, &[(7, 8)]));
        assert_eq!(art(bake.frame(), Layer::Front), rows(14, 12, &[(7, 7)]));
        // a fixed canvas as well
        let bake = Bake::new(&TICK, &opts(None, Some(2)));
        assert_eq!(bake.size(), (12, 5));
    }

    #[test]
    fn frame_at_paints_what_step_paints_for_a_geometry_with_margin_and_fps() {
        for margin in [None, Some(3)] {
            let o = geo_opts(8.0, Some(10.0), margin);
            let mut seq = Bake::new(&GEO, &o);
            let mut steps = Vec::new();
            while seq.step() {
                steps.push(seq.frame().clone());
            }
            assert_eq!(steps.len(), 4);
            let m = margin.unwrap_or(0);
            let mut at = Bake::new(&GEO, &o);
            // out of order: 2, 0, 3, 1
            for i in [2, 0, 3, 1] {
                let f = at.frame_at(i);
                // the moving mark is where the frame's time puts it
                assert_eq!(art(f, Layer::Front), rows(f.w, f.h, &[(4 + i + m, 4 + m)]), "margin {margin:?} frame {i}");
                for l in Layer::ALL {
                    assert!(f.pixels(l) == steps[i].pixels(l), "margin {margin:?} frame {i} {}", l.name());
                }
            }
        }
    }

    /// Light at four distances from the left edge (0, 3, 7 and 8 pixels) and a colour pixel at the edge.
    fn glow(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(1.0, 0.0, RED);
        for (x, y) in [(0.0, 0.0), (3.0, 3.0), (7.0, 12.0), (8.0, 8.0)] {
            p.light(x, y, LIGHT, 1.0);
        }
    }
    static GLOW: Effect = Effect {
        meta: Meta { name: "glow", geometry: crate::fixed!(size: [24.0, 24.0], origin: [0.0, 0.0]), duration: 0.0, ..Meta::DEFAULT },
        draw: Some(glow),
        ..Effect::EMPTY
    };
    static GLOW_SCREEN: Effect = Effect {
        meta: Meta { name: "glow-screen", screen: true, geometry: crate::fixed!(size: [320.0, 180.0], origin: [0.0, 0.0]), duration: 0.0, ..Meta::DEFAULT },
        draw: Some(glow),
        ..Effect::EMPTY
    };

    #[test]
    fn edge_fade_eases_the_light_in_the_last_eight_pixels_and_leaves_colour_alone() {
        let mut bake = Bake::new(&GLOW, &opts(None, None));
        assert!(bake.fade());
        assert!(bake.step());
        let light = layer_buf(&bake, Layer::Light);
        // smoothstep of (distance + 0.5) / 8 of each channel: 0.0112, 0.4067, 0.9888, and none at 8
        assert_eq!(rgba_at(&light, 24, 0, 0), [2, 1, 3, 255]);
        assert_eq!(rgba_at(&light, 24, 3, 3), [81, 41, 104, 255]);
        assert_eq!(rgba_at(&light, 24, 7, 12), [198, 99, 252, 255]);
        assert_eq!(rgba_at(&light, 24, 8, 8), [200, 100, 255, 255]);
        assert_eq!(rgba_at(&layer_buf(&bake, Layer::Base), 24, 1, 0), [255, 0, 0, 255]);
    }

    #[test]
    fn no_edge_fade_with_a_margin_or_for_a_screen_effect() {
        let mut bake = Bake::new(&GLOW, &opts(None, Some(3)));
        assert!(!bake.fade());
        assert!(bake.step());
        // the corner light is now 3 pixels in, untouched
        assert_eq!(rgba_at(&layer_buf(&bake, Layer::Light), 30, 3, 3), [200, 100, 255, 255]);
        let mut bake = Bake::new(&GLOW_SCREEN, &opts(None, None));
        assert!(!bake.fade());
        assert!(bake.step());
        assert_eq!(rgba_at(&layer_buf(&bake, Layer::Light), 320, 0, 0), [200, 100, 255, 255]);
    }

    /// One mark per layer, side by side well inside the canvas: a half-transparent one on Base.
    fn all_four(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.on(Layer::Back);
        p.px(0.0, 0.0, RED);
        p.on(Layer::Base);
        p.px(1.0, 0.0, 0x8033_2211);
        p.on(Layer::Front);
        p.px(2.0, 0.0, 0xff44_5566);
        p.light(3.0, 0.0, 0x0030_2010, 1.0);
    }
    static ALL_FOUR: Effect = Effect {
        meta: Meta {
            name: "all-four",
            geometry: crate::fixed!(size: [40.0, 40.0], origin: [10.0, 20.0]),
            duration: 0.0,
            ..Meta::DEFAULT
        },
        draw: Some(all_four),
        ..Effect::EMPTY
    };

    #[test]
    fn rgba_is_one_straight_alpha_buffer_per_layer_in_layer_order() {
        let mut bake = Bake::new(&ALL_FOUR, &opts(None, None));
        assert!(bake.step());
        assert_eq!(drawn(bake.frame()), Layer::ALL);
        let got = bake.rgba();
        assert_eq!(got.iter().map(|(l, _)| *l).collect::<Vec<_>>(), Layer::ALL);
        let expect = [
            (Layer::Back, 10, [0xff, 0x00, 0x00, 0xff]),
            // colour layers keep their straight alpha: not premultiplied
            (Layer::Base, 11, [0x11, 0x22, 0x33, 0x80]),
            (Layer::Front, 12, [0x66, 0x55, 0x44, 0xff]),
            // light comes out opaque
            (Layer::Light, 13, [0x10, 0x20, 0x30, 0xff]),
        ];
        for ((l, buf), (el, x, px)) in got.iter().zip(expect) {
            assert_eq!(*l, el);
            let mut want = vec![0u8; 40 * 40 * 4];
            want[(20 * 40 + x) * 4..][..4].copy_from_slice(&px);
            assert!(buf == &want, "{}", l.name());
        }
        // the iterator yields the same buffers
        let mut it = Bake::new(&ALL_FOUR, &opts(None, None));
        assert!(it.next().unwrap() == got);
    }

    #[test]
    fn rgba_holds_only_the_layers_the_look_drew_on() {
        fn base_and_light(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
            p.px(1.0, 0.0, 0xff00_00ff);
            p.light(3.0, 0.0, 0x0030_2010, 1.0);
        }
        static BASE_LIGHT: Effect = Effect {
            meta: Meta { name: "base-light", geometry: crate::fixed!(size: [40.0, 40.0], origin: [10.0, 20.0]), duration: 0.0, ..Meta::DEFAULT },
            draw: Some(base_and_light),
            ..Effect::EMPTY
        };
        let mut bake = Bake::new(&BASE_LIGHT, &opts(None, None));
        assert!(bake.step());
        assert_eq!(bake.rgba().iter().map(|(l, _)| *l).collect::<Vec<_>>(), [Layer::Base, Layer::Light]);
    }

    #[test]
    fn holds_counts_any_alpha_of_a_colour_layer_but_any_colour_of_the_light() {
        let mut f = create_split_frame(2, 1, 0, 0);
        assert!(Layer::ALL.iter().all(|&l| !holds(&f, l)));
        {
            let mut p = painter_for(&mut f);
            p.on(Layer::Back);
            p.px(0.0, 0.0, 0x0100_0000); // alpha 1, black
            p.on(Layer::Front);
            p.px(0.0, 0.0, 0x00ff_ffff); // white, no alpha
        }
        assert!(holds(&f, Layer::Back));
        assert!(!holds(&f, Layer::Front));
        assert!(!holds(&f, Layer::Base));
        // the light's alpha doesn't count, its colour does
        f.light[0] = 0xff00_0000;
        assert!(!holds(&f, Layer::Light));
        f.light[1] = 0x0000_0001;
        assert!(holds(&f, Layer::Light));
    }

    /// Colour drawn Front first, then Back and Base over the same pixels, half transparent; light on the left edge,
    /// in the fade, and mid-canvas; all of it moving with t.
    fn stack(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        let x = (t * 4.0).round();
        p.on(Layer::Front);
        p.px(x, 2.0, 0x80ff_0000);
        p.px(x, 3.0, 0x80ff_0000);
        p.on(Layer::Back);
        p.px(x, 2.0, 0x8000_ff00);
        p.on(Layer::Base);
        p.px(x + 1.0, 3.0, 0x8000_00ff);
        p.light(0.0, x, LIGHT, 1.0);
        p.light(4.0, x, LIGHT, 0.5);
        p.light(10.0, 10.0, LIGHT, 1.0);
    }
    static STACK: Effect = Effect {
        meta: Meta { name: "stack", geometry: crate::fixed!(size: [20.0, 20.0], origin: [0.0, 0.0]), duration: 1.0, ..Meta::DEFAULT },
        draw: Some(stack),
        ..Effect::EMPTY
    };

    /// What the engine promises of a split bake against the same instance drawn flat: the same pixels covered, the
    /// same light, and the same edge fade on the light (colours may differ where layers overlap: layer order against
    /// draw order).
    #[test]
    fn the_layers_of_a_frame_cover_what_the_flat_frame_covers_and_hold_its_light() {
        for fade_margin in [None, Some(2)] {
            let o = opts(Some(4.0), fade_margin);
            let mut bake = Bake::new(&STACK, &o);
            let mut inst = instance(&STACK, &o);
            let m = fade_margin.unwrap_or(0) as i32;
            let (w, h) = bake.size();
            let mut flat = create_frame(w, h, -m, -m);
            let mut i = 0;
            while bake.step() {
                if i > 0 {
                    inst.update(1.0 / bake.fps());
                }
                clear_frame(&mut flat);
                inst.draw(&mut flat, None);
                if bake.fade() {
                    edge_fade(&mut flat, 8);
                }
                let b = bake.frame();
                assert!(b.light == flat.light, "margin {fade_margin:?} frame {i}: light differs");
                let mut covered = 0;
                for (k, &c) in flat.color.iter().enumerate() {
                    let layered = Layer::COLORS.iter().any(|&l| b.pixels(l)[k] >> 24 != 0);
                    assert_eq!(c >> 24 != 0, layered, "margin {fade_margin:?} frame {i}: pixel {k}");
                    covered += layered as usize;
                }
                assert!(covered >= 2 && drawn(b).len() == 4, "the test effect draws on every layer");
                i += 1;
            }
            assert_eq!(i, 5);
        }
    }

    /// Bakes run on their own threads (the baker's workers), each owning its instance: interleaved bakes of one
    /// effect, one thread each, come out as bakes run alone.
    #[test]
    fn bakes_of_one_effect_are_independent_and_move_between_threads() {
        fn is_send<T: Send>() {}
        is_send::<Bake>();
        let opts = RenderOpts { fps: Some(7.0), ..RenderOpts::default() };
        let alone: Vec<Frame> = {
            let mut b = Bake::new(&DRIFT, &opts);
            (0..b.frames()).map(|i| b.frame_at(i).clone()).collect()
        };
        let halves: Vec<Vec<(usize, Frame)>> = std::thread::scope(|s| {
            let (opts, n) = (&opts, alone.len());
            let jobs: Vec<_> = (0..2)
                .map(|k| {
                    s.spawn(move || {
                        let mut b = Bake::new(&DRIFT, opts);
                        (k..n).step_by(2).map(|i| (i, b.frame_at(i).clone())).collect()
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for (i, f) in halves.iter().flatten() {
            for l in Layer::ALL {
                assert!(f.pixels(l) == alone[*i].pixels(l), "frame {i} {}", l.name());
            }
        }
        assert_eq!(halves.iter().map(Vec::len).sum::<usize>(), alone.len());
    }
}
