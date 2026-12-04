//! pixelfx: code-driven pixel art effects (Rust port of the JS library).

pub mod core;
#[path = "fx/index.rs"]
pub mod fx;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
