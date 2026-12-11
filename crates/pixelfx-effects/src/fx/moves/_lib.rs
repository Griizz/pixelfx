//! Shared by the moves: the reach of a chain of cues, from the canvas of each child effect.

use pixelfx::core::bounds::sweep;
use pixelfx::core::*;

/// What `cue`'s effect covers while its cue moves anywhere in `x` and `y` (each `[lo, hi]`, in cells from the move's
/// origin): the child's own canvas, fit and pad included (what it bakes by itself), swept. The cue's options are
/// resolved like `chain` does; a flipped cue's child is mirrored about its origin. A move sets `fit: [1.0, 1.0]`,
/// so each child keeps its own fit inside it.
pub fn cue_reach(cue: &Cue, x: [f64; 2], y: [f64; 2]) -> Extent {
    let mut opts = Opts::new();
    for (k, v) in &cue.opts {
        opts.json.set(k.clone(), v.clone());
    }
    let own = cue.fx.meta.canvas.extent(&resolve_options(&cue.fx.meta, &opts));
    sweep(if cue.flip { Extent { l: own.r, r: own.l, ..own } } else { own }, x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reaches 4 cells left of its origin and 36 right.
    static LOPSIDED: Effect = Effect { meta: Meta { name: "lopsided", canvas: pixelfx::fixed!(size: [40.0, 10.0], origin: [4.0, 2.0]), ..Meta::DEFAULT }, ..Effect::EMPTY };

    #[test]
    fn a_flipped_cue_reaches_the_other_way() {
        let at = |cue: Cue| cue_reach(&cue, [0.0; 2], [0.0; 2]);
        assert_eq!(at(Cue::new(&LOPSIDED)), Extent::new(4.0, 2.0, 36.0, 8.0));
        assert_eq!(at(Cue::new(&LOPSIDED).flip(true)), Extent::new(36.0, 2.0, 4.0, 8.0));
    }
}
