//! Effects as the baker sees them: identity and the plan of a bake.

use pixelfx::core::Layer;
use pixelfx::core::fx::Effect;

/// An effect's identity: the address of its `&'static Effect`, unique and free to compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EffectId(usize);

impl EffectId {
    pub fn of(effect: &'static Effect) -> EffectId {
        EffectId(effect as *const Effect as usize)
    }
}

/// What one bake produces: canvas size and origin (the effect's pivot inside the canvas, in canvas pixels), frame
/// count and rate, whether it loops, and the layers this look draws on (in `Layer::ALL` order).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub size: [u32; 2],
    pub origin: [i32; 2],
    pub frames: usize,
    pub fps: f64,
    pub looping: bool,
    pub layers: &'static [Layer],
}
