//! pixelfx: code-driven pixel art effects (Rust port of the JS library).

pub mod core;

pub use core::actor::{Actor, Anchors};
pub use core::bake::Bake;
pub use core::fx::{Placements, ShapeId};
pub use core::math::Rect;
