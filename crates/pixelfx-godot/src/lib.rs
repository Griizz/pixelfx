//! Godot 4.7 integration of pixelfx: the game-facing [`FxServer`], the RenderingDevice and RenderingServer
//! uploaders, placements and per-layer drawing, and actor shapes.

pub mod draw;
mod emit;
pub mod rd;
pub mod rs;
pub mod server;
pub mod shapes;
mod sheet;

pub use draw::{EMIT_SCALE_MAX, Mode, Placement, PlacementError, Rotation, TargetSetId};
/// The engine crate, so a game gets `Effect`, `Opts` and the rest without a dependency line of its own.
pub use pixelfx;
pub use pixelfx::Anchors;
pub use pixelfx_baker::{BakerConfig, Route, Shape};
pub use server::{FxConfig, FxServer, FxStats, Handle, PlayId};
pub use shapes::AttachError;
