//! Baking an effect into a sprite sheet per layer, one frame at a time.

use super::fx::{clear_frame, create_split_frame, layer_rgba, Effect, Frame, FxInstance};
use super::painter::Layer;
use super::render::{canvas, edge_fade, instance, is_screen, RenderOpts};

/// An effect being baked into a sprite sheet per layer: its frames come in the order they play (`step`), or in any
/// order for a draw-only effect (`frame_at`).
pub struct Bake {
    inst: FxInstance,
    frame: Frame,
    layers: &'static [Layer],
    unlisted: Option<Layer>,
    fps: f64,
    n: usize,
    i: usize,
    fade: bool,
}

impl Bake {
    /// Uses `opts.fps`, `seed`, `margin`, `options`; the rest of `RenderOpts` is ignored (no backdrop, no actor). The
    /// canvas is the look's (`render::canvas`: `meta.geometry` of its options, else the fixed meta).
    pub fn new(effect: &'static Effect, opts: &RenderOpts) -> Bake {
        let meta = &effect.meta;
        let m = opts.margin.unwrap_or(0);
        let fps = opts.fps.unwrap_or(meta.fps);
        let g = canvas(effect, opts, fps);
        let (w, h) = (g.size[0] as usize + m * 2, g.size[1] as usize + m * 2);
        let mi = m as i32;
        let inst = instance(effect, opts);
        Bake {
            layers: meta.layers_for(&inst.options),
            inst,
            frame: create_split_frame(w, h, -mi, -mi),
            unlisted: None,
            fps,
            n: g.frames,
            i: 0,
            fade: m == 0 && !is_screen(meta),
        }
    }
    /// The layers its look draws on (`meta.layers_for` its options), in `Layer::ALL` order.
    pub fn layers(&self) -> &'static [Layer] {
        self.layers
    }
    /// The first layer a frame painted so far drew on that `layers()` doesn't list: an effect bug. Its pixels are
    /// not in the frames this yields.
    pub fn unlisted(&self) -> Option<Layer> {
        self.unlisted
    }
    /// Frame size, margin included.
    pub fn size(&self) -> (usize, usize) {
        (self.frame.w, self.frame.h)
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
    /// Paint the instance at its time into the frame, fade its edges and note a layer drawn but not listed.
    fn paint(&mut self) {
        clear_frame(&mut self.frame);
        self.inst.draw(&mut self.frame, None);
        if self.fade {
            edge_fade(&mut self.frame, 8);
        }
        if self.unlisted.is_none() {
            let f = &self.frame;
            self.unlisted = Layer::ALL.into_iter().find(|&l| !self.layers.contains(&l) && f.drawn_box(l).is_some() && holds(f, l));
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
    /// Each layer of `layers()` of `frame()` as RGBA (`w * h * 4`), in `Layer::ALL` order.
    pub fn rgba(&self) -> Vec<(Layer, Vec<u8>)> {
        self.layers.iter().map(|&l| (l, layer_rgba(&self.frame, l))).collect()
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

/// Each frame's layers as RGBA (`rgba`): exactly `layers()`, in `Layer::ALL` order. A layer drawn on but not listed
/// is left out and noted in `unlisted()`.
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
    use crate::core::fx::{create_frame, painter_for, Meta, Opts};
    use crate::core::painter::Painter;

    fn stray(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(0.0, 0.0, 0xff00_00ff);
        if o.num("stray") > 0.0 {
            p.on(Layer::Front);
            p.px(1.0, 0.0, 0xff00_ff00);
        }
    }
    const STRAY_META: Meta = Meta {
        name: "stray",
        size: [4.0, 4.0],
        options: r#"{ "stray": 0 }"#,
        layers: &[Layer::Base],
        layers_fn: Some(|o| if o.num("stray") > 0.0 { &[Layer::Base, Layer::Front] } else { &[Layer::Base] }),
        ..Meta::DEFAULT
    };
    static STRAY: Effect = Effect { meta: STRAY_META, draw: Some(stray), ..Effect::EMPTY };
    static STRAY_UNLISTED: Effect = Effect { meta: Meta { layers_fn: None, ..STRAY_META }, draw: Some(stray), ..Effect::EMPTY };

    fn stray_bake(fx: &'static Effect, stray: f64) -> Bake {
        let mut o = Opts::from_json(fx.meta.options());
        o.set("stray", stray);
        Bake::new(fx, &RenderOpts { options: Some(o), ..RenderOpts::default() })
    }

    #[test]
    fn bakes_a_layer_an_option_paints_on_unlisted() {
        let layers = |stray: f64| -> Vec<Layer> {
            let mut bake = stray_bake(&STRAY, stray);
            let frames: Vec<_> = bake.by_ref().collect();
            assert_eq!(bake.unlisted(), None);
            assert!(frames.iter().all(|f| f.iter().map(|(l, _)| *l).eq(bake.layers().iter().copied())));
            bake.layers().to_vec()
        };
        assert_eq!(layers(0.0), [Layer::Base]);
        assert_eq!(layers(1.0), [Layer::Base, Layer::Front]);
        let mut bake = stray_bake(&STRAY_UNLISTED, 1.0);
        assert!(bake.by_ref().all(|f| f.iter().map(|(l, _)| *l).eq([Layer::Base])));
        assert_eq!(bake.unlisted(), Some(Layer::Front));
    }

    /// Pixels whose place and colour follow t's bits, at a frame rate whose frame time doesn't add up exactly.
    fn drift(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        let bits = t.to_bits();
        p.px((10 + bits % 4) as f64, (10 + (bits >> 2) % 4) as f64, 0xff00_0000 | (bits >> 8) as u32 & 0xffffff);
        p.on(Layer::Front);
        p.px(10.0 + (t * 30.0) % 4.0, 12.0, 0xff00_ff00);
    }
    static DRIFT: Effect = Effect {
        meta: Meta { name: "drift", size: [24.0, 24.0], duration: 2.0, layers: &[Layer::Base, Layer::Front], ..Meta::DEFAULT },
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
}
