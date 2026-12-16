//! Baking an effect into a sprite sheet per layer, one frame at a time.

use super::emission::layer_emit_in;
use super::fx::{clear_frame, create_split_frame, layer_rgba, layer_rgba_in, shows, Effect, Frame, FxInstance};
use super::math::Rect;
use super::painter::Layer;
use super::render::{canvas, instance, RenderOpts};

/// One layer of a baked frame cut to its drawn rect: the box of the layer's pixels with alpha above 0 (the light: any
/// colour), in frame pixels and always inside the frame. `rgba` is `rect.w * rect.h * 4` bytes of straight alpha.
/// `emit` is the layer's emission over the same rect, a byte per pixel (`emission::layer_emit_in`); `None` when
/// nothing in the layer emits this frame, and always for the light.
#[derive(Clone, Debug)]
pub struct DrawnLayer {
    pub layer: Layer,
    pub rect: Rect,
    pub rgba: Vec<u8>,
    pub emit: Option<Vec<u8>>,
}

/// An effect being baked into a sprite sheet per layer: its frames come in the order they play (`step`), or in any
/// order for a draw-only effect (`frame_at`).
pub struct Bake {
    inst: FxInstance,
    frame: Frame,
    fps: f64,
    origin: [f64; 2],
    n: usize,
    i: usize,
}

impl Bake {
    /// Uses `opts.fps`, `seed`, `margin`, `options`; the rest of `RenderOpts` is ignored (no backdrop, no actor). The
    /// canvas is the look's (`render::canvas`: `meta.canvas` of its options).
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
    /// Paint the instance at its time into the frame.
    fn paint(&mut self) {
        clear_frame(&mut self.frame);
        self.inst.draw(&mut self.frame, None);
    }
    /// The split frame of the last `step` or `frame_at`.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }
    /// Each layer of `frame()` that holds pixels as RGBA (`w * h * 4`), in `Layer::ALL` order.
    pub fn rgba(&self) -> Vec<(Layer, Vec<u8>)> {
        Layer::ALL.into_iter().filter(|&l| holds(&self.frame, l)).map(|l| (l, layer_rgba(&self.frame, l))).collect()
    }
    /// Each layer of `frame()` that holds pixels cut to its drawn rect, in `Layer::ALL` order. The painter keeps a box
    /// per layer while it paints, so this scans only that box for the pixels that show and converts only the rect
    /// they span: no canvas-sized buffer is made or read.
    pub fn drawn(&self) -> Vec<DrawnLayer> {
        let f = &self.frame;
        Layer::ALL
            .into_iter()
            .filter_map(|layer| {
                let rect = shown_box(f, layer)?;
                Some(DrawnLayer { layer, rect, rgba: layer_rgba_in(f, layer, rect), emit: layer_emit_in(f, layer, rect) })
            })
            .collect()
    }
}

/// The box of the pixels of `layer` that show, found inside the box the painter wrote; `None` when none does.
fn shown_box(f: &Frame, layer: Layer) -> Option<Rect> {
    let within = f.drawn_box(layer)?;
    let px = f.pixels(layer);
    let (x0, x1) = (within.x as usize, (within.x + within.w) as usize);
    let (mut left, mut right, mut top, mut bottom) = (usize::MAX, 0, usize::MAX, 0);
    for y in within.y as usize..(within.y + within.h) as usize {
        let row = &px[y * f.w + x0..y * f.w + x1];
        let Some(first) = row.iter().position(|&c| shows(layer, c)) else { continue };
        let last = row.iter().rposition(|&c| shows(layer, c)).expect("a row with a pixel");
        left = left.min(x0 + first);
        right = right.max(x0 + last);
        top = top.min(y);
        bottom = y;
    }
    (left != usize::MAX).then(|| Rect { x: left as i32, y: top as i32, w: (right - left + 1) as i32, h: (bottom - top + 1) as i32 })
}

/// Whether a layer of a split frame holds anything: a colour layer any alpha, the light any colour.
pub fn holds(f: &Frame, layer: Layer) -> bool {
    f.pixels(layer).iter().any(|&c| shows(layer, c))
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
    use crate::core::fx::{create_frame, painter_for, CanvasSpec, Geometry, Meta, Opts};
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
        meta: Meta { name: "stray", canvas: crate::fixed!(size: [4.0, 4.0], origin: [0.0, 0.0]), duration: 0.2, options: r#"{ "stray": 0 }"#, ..Meta::DEFAULT },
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
        meta: Meta { name: "drift", canvas: crate::fixed!(size: [24.0, 24.0], origin: [0.0, 0.0]), duration: 2.0, ..Meta::DEFAULT },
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
    fn opts(fps: Option<f64>, margin: Option<usize>) -> RenderOpts {
        RenderOpts { fps, margin, ..RenderOpts::default() }
    }

    const fn timed(duration: f64, loop_: bool) -> Meta {
        Meta { name: "timed", canvas: crate::fixed!(size: [4.0, 4.0], origin: [0.0, 0.0]), duration, loop_, ..Meta::DEFAULT }
    }
    static ONE_SHOT: Effect = Effect { meta: timed(1.0, false), ..Effect::EMPTY };

    fn seeded(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num("seed"), 0.0, RED);
    }
    static SEEDED: Effect = Effect { meta: Meta { name: "seeded", canvas: crate::fixed!(size: [8.0, 1.0], origin: [0.0, 0.0]), ..Meta::DEFAULT }, draw: Some(seeded), ..Effect::EMPTY };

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
    static TICK: Effect = Effect { meta: Meta { name: "tick", canvas: crate::fixed!(size: [8.0, 1.0], origin: [0.0, 0.0]), ..Meta::DEFAULT }, draw: Some(tick), ..Effect::EMPTY };
    static TICK_LOOP: Effect = Effect {
        meta: Meta { name: "tick-loop", canvas: crate::fixed!(size: [8.0, 1.0], origin: [0.0, 0.0]), loop_: true, ..Meta::DEFAULT },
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
        meta: Meta { name: "geo", options: r#"{ "w": 8 }"#, duration: 0.3, canvas: CanvasSpec::Fixed(geo), ..Meta::DEFAULT },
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
            canvas: crate::fixed!(size: [40.0, 40.0], origin: [10.0, 20.0]),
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
            meta: Meta { name: "base-light", canvas: crate::fixed!(size: [40.0, 40.0], origin: [10.0, 20.0]), duration: 0.0, ..Meta::DEFAULT },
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
    /// near the edge, and mid-canvas; all of it moving with t.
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
        meta: Meta { name: "stack", canvas: crate::fixed!(size: [20.0, 20.0], origin: [0.0, 0.0]), duration: 1.0, ..Meta::DEFAULT },
        draw: Some(stack),
        ..Effect::EMPTY
    };

    /// What the engine promises of a split bake against the same instance drawn flat: the same pixels covered, the
    /// same light (colours may differ where layers overlap: layer order against
    /// draw order).
    #[test]
    fn the_layers_of_a_frame_cover_what_the_flat_frame_covers_and_hold_its_light() {
        for margin in [None, Some(2)] {
            let o = opts(Some(4.0), margin);
            let mut bake = Bake::new(&STACK, &o);
            let mut inst = instance(&STACK, &o);
            let m = margin.unwrap_or(0) as i32;
            let (w, h) = bake.size();
            let mut flat = create_frame(w, h, -m, -m);
            let mut i = 0;
            while bake.step() {
                if i > 0 {
                    inst.update(1.0 / bake.fps());
                }
                clear_frame(&mut flat);
                inst.draw(&mut flat, None);
                let b = bake.frame();
                assert!(b.light == flat.light, "margin {margin:?} frame {i}: light differs");
                let mut covered = 0;
                for (k, &c) in flat.color.iter().enumerate() {
                    let layered = Layer::COLORS.iter().any(|&l| b.pixels(l)[k] >> 24 != 0);
                    assert_eq!(c >> 24 != 0, layered, "margin {margin:?} frame {i}: pixel {k}");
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

    /// Glows whose light sits on an exact tie (pixels half way out: 32 of 128, or 31 off by 1e-14), on all four layers.
    fn tied(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        for i in 0..40 {
            let e = (i as f64 - 20.0) * 4.3e-15;
            let (col, row) = ((i % 8) as f64, (i / 8) as f64);
            let x = -24.5 + 7.0 * col + e;
            p.glow(x, -28.5 + 4.0 * row, 4.0, 0xff80_8080, 1.0);
            p.glow_line(-30.0, -28.5 + i as f64 + e, 30.0, -28.5 + i as f64 + e, 4.0, 0xff80_8080, 1.0);
            p.glow_ring(x, 12.5 + 3.0 * row, 3.0, 4.0, 0xff80_8080, 1.0);
        }
        for l in [Layer::Back, Layer::Base, Layer::Front] {
            p.on(l);
            p.px(-2.0, -2.0, RED);
        }
    }
    fn tied_reach(_: &Opts) -> crate::core::extent::Extent {
        crate::core::extent::Extent::new(32.0, 32.0, 32.0, 32.0)
    }
    const TIED: Meta = Meta { name: "tied", duration: 0.0, canvas: crate::reach!(tied_reach, fit: [1.1, 1.1]), ..Meta::DEFAULT };
    static TIED_SNUG: Effect = Effect { meta: TIED, draw: Some(tied), ..Effect::EMPTY };
    static TIED_LOOSE: Effect = Effect { meta: Meta { canvas: crate::reach!(tied_reach, fit: [2.0, 2.0]), ..TIED }, draw: Some(tied), ..Effect::EMPTY };

    /// Glows and rings on exact ties near the origin (small local x or y, so that adding an origin of 35 or 64 px
    /// rounds): a glow's pixels two out and a ring's five out from the centre, a few ulps either side.
    fn tied_near(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let e = |i: i32| i as f64 * 1.1e-15;
        for (i, k) in [-3, -2, -1, 1, 2, 3].into_iter().enumerate() {
            let at = 0.5 + 9.0 * k as f64;
            p.glow(0.5 + e(i as i32 - 3), at, 4.0, 0xff80_8080, 1.0);
            p.glow(at, 0.5 + e(3 - i as i32), 4.0, 0xff80_8080, 1.0);
            p.glow(0.5 + e(i as i32 + 1), -at, 4.0, 0xffff_8040, 1.0);
        }
        for (i, at) in [-24.5, -9.5, 20.5].into_iter().enumerate() {
            p.glow_ring(0.5 + e(5 * i as i32 - 6), at, 3.0, 4.0, 0xff80_8080, 1.0);
            p.glow_ring(at, 0.5 + e(6 - 5 * i as i32), 3.0, 4.0, 0xff80_8080, 1.0);
        }
    }
    const TIED_NEAR: Meta = Meta { name: "tied-near", ..TIED };
    static TIED_NEAR_SNUG: Effect = Effect { meta: TIED_NEAR, draw: Some(tied_near), ..Effect::EMPTY };
    static TIED_NEAR_LOOSE: Effect = Effect { meta: Meta { canvas: crate::reach!(tied_reach, fit: [2.0, 2.0]), ..TIED_NEAR }, draw: Some(tied_near), ..Effect::EMPTY };

    /// The layers that carry something, after both fits drew a frame: inside the smaller box, every layer is the same
    /// in both.
    fn assert_same_inside_the_smaller_box(snug: &'static Effect, loose: &'static Effect) -> usize {
        let (mut snug, mut loose) = (Bake::new(snug, &RenderOpts::default()), Bake::new(loose, &RenderOpts::default()));
        let ((sw, sh), (lw, _)) = (snug.size(), loose.size());
        let (so, lo) = (snug.origin(), loose.origin());
        assert!(lw > sw && lo[0] != so[0] && lo[1] != so[1]);
        let (dx, dy) = ((lo[0] - so[0]) as usize, (lo[1] - so[1]) as usize);
        assert!(snug.step() && loose.step());
        let mut lit = 0;
        for l in Layer::ALL {
            let (s, b) = (snug.frame().pixels(l), loose.frame().pixels(l));
            for y in 0..sh {
                assert!(s[y * sw..(y + 1) * sw] == b[(y + dy) * lw + dx..(y + dy) * lw + dx + sw], "{} row {y}", l.name());
            }
            lit += s.iter().any(|&p| p != 0) as usize;
        }
        lit
    }

    #[test]
    fn a_larger_fit_leaves_every_layer_inside_the_smaller_box_as_it_was() {
        assert_eq!(assert_same_inside_the_smaller_box(&TIED_SNUG, &TIED_LOOSE), 4);
        // glow and glow_ring ties, which the line glows above do not reach
        assert_eq!(assert_same_inside_the_smaller_box(&TIED_NEAR_SNUG, &TIED_NEAR_LOOSE), 1);
    }

    /// A big canvas with small drawings that move: Base two pixels (a 3 x 4 box) that walks right, Front one pixel from
    /// the third frame on, the Light one pixel at the origin, and Base drawing far outside the canvas.
    fn wander(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        let i = (t * 30.0).round();
        p.px(i, -20.0, RED);
        p.px(i + 2.0, -17.0, GREEN);
        p.px(-500.0, 0.0, RED);
        if i >= 2.0 {
            p.on(Layer::Front);
            p.px(-40.0, 90.0, GREEN);
        }
        p.light(0.0, 0.0, 0xffff_ffff, 1.0);
    }
    static WANDER: Effect = Effect {
        meta: Meta { name: "wander", canvas: crate::fixed!(size: [200.0, 160.0], origin: [50.0, 50.0]), duration: 0.2, ..Meta::DEFAULT },
        draw: Some(wander),
        ..Effect::EMPTY
    };

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn drawn_gives_each_layer_the_box_of_its_pixels_and_exactly_those_bytes() {
        let mut bake = Bake::new(&WANDER, &RenderOpts::default());
        let mut i = 0;
        while bake.step() {
            let layers = bake.drawn();
            let want_front = i >= 2;
            assert_eq!(
                layers.iter().map(|l| l.layer).collect::<Vec<_>>(),
                if want_front { vec![Layer::Base, Layer::Front, Layer::Light] } else { vec![Layer::Base, Layer::Light] },
                "frame {i}: a layer nothing drew on has no entry"
            );
            let of = |l: Layer| layers.iter().find(|d| d.layer == l).unwrap();
            assert_eq!(of(Layer::Base).rect, rect(50 + i, 30, 3, 4), "frame {i}");
            assert_eq!(of(Layer::Light).rect, rect(50, 50, 1, 1));
            if want_front {
                assert_eq!(of(Layer::Front).rect, rect(10, 140, 1, 1));
            }
            for d in &layers {
                assert_eq!(d.rgba.len(), d.rect.w as usize * d.rect.h as usize * 4, "frame {i} {}", d.layer.name());
            }
            i += 1;
        }
        assert_eq!(i, 7);
    }

    #[test]
    fn the_rects_put_back_at_their_offsets_rebuild_every_layer_of_the_frame() {
        let mut bake = Bake::new(&WANDER, &RenderOpts::default());
        let (w, h) = bake.size();
        while bake.step() {
            let layers = bake.drawn();
            for l in Layer::ALL {
                let mut rebuilt = vec![0u8; w * h * 4];
                for d in layers.iter().filter(|d| d.layer == l) {
                    for row in 0..d.rect.h as usize {
                        let at = ((d.rect.y as usize + row) * w + d.rect.x as usize) * 4;
                        let n = d.rect.w as usize * 4;
                        rebuilt[at..at + n].copy_from_slice(&d.rgba[row * n..(row + 1) * n]);
                    }
                }
                assert!(rebuilt == layer_rgba(bake.frame(), l), "{}", l.name());
            }
        }
    }

    #[test]
    fn the_rect_is_cut_to_the_pixels_a_loose_painter_box_overshoots() {
        let mut bake = Bake::new(&WANDER, &RenderOpts::default());
        assert!(bake.step());
        bake.frame.mark_all();
        let layers = bake.drawn();
        let base = layers.iter().find(|d| d.layer == Layer::Base).unwrap();
        assert_eq!(base.rect, rect(50, 30, 3, 4));
        assert_eq!(base.rgba.len(), 3 * 4 * 4);
    }

    #[test]
    fn a_frame_that_draws_nothing_has_no_layers() {
        fn nothing(_p: &mut Painter<'_>, _t: f64, _o: &Opts) {}
        static NOTHING: Effect = Effect { meta: timed(0.0, false), draw: Some(nothing), ..Effect::EMPTY };
        let mut bake = Bake::new(&NOTHING, &RenderOpts::default());
        assert!(bake.step());
        assert!(bake.drawn().is_empty());
    }
    /// A glowing pixel and a plain one on Base, a raw light beside them, and a plain pixel on Front.
    fn glows(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.glowing(1.0, |p| p.px(1.0, 1.0, 0xff00_00ff));
        p.px(3.0, 1.0, 0xff00_00ff);
        p.light(5.0, 1.0, 0xffff_ffff, 1.0);
        p.on(Layer::Front);
        p.px(1.0, 1.0, 0xff00_ff00);
    }
    static GLOWS: Effect = Effect {
        meta: Meta { name: "glows", canvas: crate::fixed!(size: [8.0, 4.0], origin: [0.0, 0.0]), duration: 0.2, ..Meta::DEFAULT },
        draw: Some(glows),
        ..Effect::EMPTY
    };

    #[test]
    fn a_layer_carries_emission_bytes_over_its_rect_only_when_something_in_it_emits() {
        let mut bake = Bake::new(&GLOWS, &RenderOpts::default());
        assert!(bake.step());
        let layers = bake.drawn();
        assert_eq!(layers.iter().map(|l| l.layer).collect::<Vec<_>>(), [Layer::Base, Layer::Front, Layer::Light]);
        let base = &layers[0];
        let emit = base.emit.as_ref().expect("the glowing pixel emits");
        assert_eq!(emit.len(), (base.rect.w * base.rect.h) as usize, "a byte for every pixel of the rect");
        let (glowing, plain) = (1 - base.rect.x as usize, 3 - base.rect.x as usize);
        assert!(emit[glowing] > 0 && emit[plain] == 0);
        assert!(layers[1].emit.is_none(), "nothing on Front glows");
        assert!(layers[2].emit.is_none(), "light never has any");
        // the same effect drawn plain bakes the same colour and no emission
        let plain_fx = {
            let mut o = Opts::from_json(STRAY.meta.options());
            o.set("stray", 0.0);
            RenderOpts { options: Some(o), ..RenderOpts::default() }
        };
        let mut none = Bake::new(&STRAY, &plain_fx);
        assert!(none.step());
        assert!(none.drawn().iter().all(|l| l.emit.is_none()));
    }
}
