//! pixelfx-effects: the example effects, CLI catalog and wasm gallery entry.

#[path = "fx/index.rs"]
pub mod fx;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
