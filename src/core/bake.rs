//! Baking an effect into a sprite sheet per layer, one frame at a time.

use super::fx::{clear_frame, create_split_frame, layer_rgba, Effect, Frame, FxInstance};
use super::painter::Layer;
use super::render::{edge_fade, frame_count, instance, is_screen, RenderOpts};

/// An effect being baked into a sprite sheet per layer: its frames come in the order they play.
pub struct Bake {
    inst: FxInstance,
    frame: Frame,
    fps: f64,
    n: usize,
    i: usize,
    fade: bool,
}

impl Bake {
    /// Uses `opts.fps`, `seed`, `margin`, `options`; the rest of `RenderOpts` is ignored (no backdrop, no actor).
    pub fn new(effect: &'static Effect, opts: &RenderOpts) -> Bake {
        let meta = &effect.meta;
        let m = opts.margin.unwrap_or(0);
        let (w, h) = (meta.size[0] as usize + m * 2, meta.size[1] as usize + m * 2);
        let fps = opts.fps.unwrap_or(meta.fps);
        let mi = m as i32;
        Bake {
            inst: instance(effect, opts),
            frame: create_split_frame(w, h, -mi, -mi),
            fps,
            n: frame_count(meta, fps),
            i: 0,
            fade: m == 0 && !is_screen(meta),
        }
    }
    pub fn layers(&self) -> &'static [Layer] {
        self.inst.meta.layers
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
        clear_frame(&mut self.frame);
        self.inst.draw(&mut self.frame, None);
        if self.fade {
            edge_fade(&mut self.frame, 8);
        }
        self.i += 1;
        true
    }
    /// Whether `step` fades the frame's edges (no margin and not a screen effect).
    pub fn fade(&self) -> bool {
        self.fade
    }
    /// The split frame of the last `step`.
    pub fn frame(&self) -> &Frame {
        &self.frame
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

/// Each frame's layers as RGBA (`w * h * 4`), in `Layer::ALL` order: all of `layers()`, plus any other this frame
/// drew on (an option or a seed can paint where the defaults don't), so no pixel is dropped.
impl Iterator for Bake {
    type Item = Vec<(Layer, Vec<u8>)>;
    fn next(&mut self) -> Option<Self::Item> {
        if !self.step() {
            return None;
        }
        let listed = self.layers();
        let f = &self.frame;
        Some(Layer::ALL.into_iter().filter(|&l| listed.contains(&l) || holds(f, l)).map(|l| (l, layer_rgba(f, l))).collect())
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
    static STRAY: Effect = Effect {
        meta: Meta { name: "stray", size: [4.0, 4.0], options: r#"{ "stray": 0 }"#, layers: &[Layer::Base], ..Meta::DEFAULT },
        draw: Some(stray),
        ..Effect::EMPTY
    };

    #[test]
    fn bakes_a_layer_an_option_paints_on_unlisted() {
        let layers = |stray: f64| -> Vec<Layer> {
            let mut o = Opts::from_json(STRAY.meta.options());
            o.set("stray", stray);
            let frames: Vec<_> = Bake::new(&STRAY, &RenderOpts { options: Some(o), ..RenderOpts::default() }).collect();
            assert!(frames.iter().all(|f| f.iter().map(|(l, _)| *l).eq(frames[0].iter().map(|(l, _)| *l))));
            frames[0].iter().map(|(l, _)| *l).collect()
        };
        assert_eq!(layers(0.0), [Layer::Base]);
        assert_eq!(layers(1.0), [Layer::Base, Layer::Front]);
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
