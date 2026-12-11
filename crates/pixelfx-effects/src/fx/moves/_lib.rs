//! Shared by the moves: the canvas of a chain of cues, from the geometry of each child effect.

use pixelfx::core::bounds::sweep;
use pixelfx::core::*;

/// What `cue`'s effect covers while its cue moves anywhere in `x` and `y` (each `[lo, hi]`, in cells from the move's
/// origin): the child's own geometry box, swept. The cue's options are resolved like `chain` does.
pub fn cue_reach(cue: &Cue, x: [f64; 2], y: [f64; 2]) -> Extent {
    let mut opts = Opts::new();
    for (k, v) in &cue.opts {
        opts.json.set(k.clone(), v.clone());
    }
    let g = (cue.fx.meta.geometry)(&resolve_options(&cue.fx.meta, &opts));
    let (s, h) = (g.size, g.origin);
    sweep(Extent::new(h[0], h[1], s[0] - h[0], s[1] - h[1]), x, y)
}
