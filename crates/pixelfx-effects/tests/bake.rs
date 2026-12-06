//! Baking every effect: the layers split what the one sheet holds, and each bake lists every layer it draws on.

use pixelfx::core::bake::Bake;
use pixelfx::core::fx::{clear_frame, create_frame, Effect, Frame};
use pixelfx::core::painter::Layer;
use pixelfx::core::render::{edge_fade, instance, RenderOpts};

/// Every frame of the effect baked, beside the same frame drawn flat.
fn each_frame(fx: &'static Effect, opts: &RenderOpts, mut check: impl FnMut(&Frame, &Frame)) {
    let mut bake = Bake::new(fx, opts);
    let mut inst = instance(fx, opts);
    let (w, h) = bake.size();
    let mut flat = create_frame(w, h, 0, 0);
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
        check(bake.frame(), &flat);
        i += 1;
    }
    assert_eq!(i, bake.frames());
}

/// Each effect with its default options and the seeds `pixelfx check` bakes.
fn each_seed(mut f: impl FnMut(&str, &'static Effect, &RenderOpts)) {
    for &(id, fx) in pixelfx_effects::fx::all() {
        for seed in [None, Some(2.0), Some(3.0), Some(7.0)] {
            f(id, fx, &RenderOpts { seed, ..RenderOpts::default() });
        }
    }
}

/// The layers split what the one sheet holds without losing or adding a pixel or any light: together they
/// cover exactly its pixels, and the light layer is its light. (Colours can differ where layers overlap, as
/// the sheet stacks in draw order and the layers in layer order.)
#[test]
fn layers_hold_what_the_sheet_holds() {
    each_seed(|id, fx, opts| {
        let seed = opts.seed;
        each_frame(fx, opts, |b, f| {
            assert!(b.light == f.light, "{id} seed {seed:?}: light differs");
            for (i, &c) in f.color.iter().enumerate() {
                let layered = Layer::COLORS.iter().any(|&l| b.pixels(l)[i] >> 24 != 0);
                assert_eq!(c >> 24 != 0, layered, "{id} seed {seed:?}: pixel {i}");
            }
        });
    });
}

/// A bake's `layers()` list every layer it draws on, whatever the seed, in `Layer::ALL` order.
#[test]
fn meta_lists_the_layers_drawn() {
    let at = |l: Layer| Layer::ALL.iter().position(|&a| a == l);
    each_seed(|id, fx, opts| {
        let mut bake = Bake::new(fx, opts);
        let listed = bake.layers();
        assert!(listed.windows(2).all(|w| at(w[0]) < at(w[1])), "{id}: layers out of order");
        while bake.step() {}
        assert_eq!(bake.unlisted(), None, "{id} seed {:?}: draws on a layer not in its layers", opts.seed);
    });
}

/// A geometry effect baked at another frame rate plays its whole length: its frame count follows the rate, as the
/// fixed-canvas effects' `frame_count` does.
#[test]
fn geometry_frames_follow_the_frame_rate() {
    use pixelfx::core::render::frame_count;
    let fx = pixelfx_effects::fx::get("explosions/small-explosion").unwrap();
    assert!(fx.meta.geometry.is_some());
    for fps in [fx.meta.fps, 60.0, 12.0] {
        let bake = Bake::new(fx, &RenderOpts { fps: Some(fps), ..Default::default() });
        assert_eq!(bake.frames(), frame_count(&fx.meta, fps), "at {fps} fps");
    }
}
