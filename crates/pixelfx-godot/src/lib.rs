//! Godot 4.7 integration of pixelfx: the game-facing [`FxServer`], the RenderingDevice and RenderingServer
//! uploaders, placements and per-layer drawing, and actor shapes.

pub mod draw;
pub mod rd;
pub mod rs;
pub mod server;
pub mod shapes;
mod sheet;

pub use draw::{Mode, Placement, PlacementError, Rotation, TargetSetId};
pub use pixelfx_baker::{BakerConfig, Route, Shape};
pub use server::{FxConfig, FxServer, FxStats, Handle, PlayId};
pub use shapes::AttachError;
