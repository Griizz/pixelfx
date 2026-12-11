//! Shared by the moves: the reach of a chain of cues, from the canvas of each child effect.

use pixelfx::core::bounds::sweep;
use pixelfx::core::*;

/// What `cue`'s effect covers while its cue moves anywhere in `x` and `y` (each `[lo, hi]`, in cells from the move's
/// origin): the child's own canvas, fit and pad included (what it bakes by itself), swept. The cue's options are
/// resolved like `chain` does. A move sets `fit: [1.0, 1.0]`, so each child keeps its own fit inside it.
pub fn cue_reach(cue: &Cue, x: [f64; 2], y: [f64; 2]) -> Extent {
    let mut opts = Opts::new();
    for (k, v) in &cue.opts {
        opts.json.set(k.clone(), v.clone());
    }
    sweep(cue.fx.meta.canvas.extent(&resolve_options(&cue.fx.meta, &opts)), x, y)
}
