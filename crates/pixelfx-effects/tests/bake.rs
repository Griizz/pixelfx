//! Baking every effect: the layers split what the one sheet holds, and `meta.layers` lists every layer drawn.

use pixelfx::core::bake::{holds, Bake};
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

/// `meta.layers` lists every layer an effect draws on, whatever the seed, in `Layer::ALL` order.
#[test]
fn meta_lists_the_layers_drawn() {
    let at = |l: Layer| Layer::ALL.iter().position(|&a| a == l);
    each_seed(|id, fx, opts| {
        let listed = fx.meta.layers;
        assert!(listed.windows(2).all(|w| at(w[0]) < at(w[1])), "{id}: meta.layers out of order");
        let mut bake = Bake::new(fx, opts);
        while bake.step() {
            for l in Layer::ALL {
                assert!(listed.contains(&l) || !holds(bake.frame(), l), "{id} seed {:?}: draws on {}, not in meta.layers", opts.seed, l.name());
            }
        }
    });
}
