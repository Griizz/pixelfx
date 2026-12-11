# src

## Overview

Crate wiring. The root `pixelfx` crate is `src/lib.rs`: the engine (`core`) and a few re-exports (`Actor`, `Anchors`, `Bake`, `Placements`, `ShapeId`, `Rect`). The effects, the binary and the browser API live in the `pixelfx-effects` crate: its `lib.rs` exposes the effect registry (`fx`) and a wasm32-only browser API (`wasm`), and its `main.rs` is a thin binary entry point that hands the process arguments to the CLI. References below to `lib.rs`, `main.rs` and `wasm.rs` other than `[src/lib.rs:core]` are files in `crates/pixelfx-effects/src/`.

## Interface

- `[src/lib.rs:core]`: `pub mod core`, the engine, in the root crate. See [`./core/EGM.md`](./core/EGM.md).
- `[src/lib.rs:fx]` (pixelfx-effects): `#[path = "fx/index.rs"] pub mod fx`, the effect registry and every effect module. See [`../crates/pixelfx-effects/src/fx/EGM.md`](../crates/pixelfx-effects/src/fx/EGM.md).
- `[src/lib.rs:wasm]` (pixelfx-effects): `pub mod wasm`, compiled only for `target_arch = "wasm32"`.
- `[src/main.rs:main]` (pixelfx-effects): collects `std::env::args().skip(1)` and calls `std::process::exit(cli::main(&args))`. `cli` is a private binary module. See [`../crates/pixelfx-effects/src/cli/EGM.md`](../crates/pixelfx-effects/src/cli/EGM.md).
- `[crates/pixelfx-effects/src/wasm.rs:catalog]`: `#[wasm_bindgen] pub fn catalog() -> String`. Returns JSON with the keys `effects`, `categories`, `pal`, `backdrops`.
- `[crates/pixelfx-effects/src/wasm.rs:Live]`: `#[wasm_bindgen] pub struct Live`, the live player behind a gallery canvas:
  - `new(id, w, h) -> Result<Live, JsError>` (constructor)
  - `start(acted, options) -> Result<(), JsError>`
  - `backdrop(kind, ground)`
  - `view(view) -> Result<(), JsError>`
  - `update(dt)`, `t()`, `done()`, `shake_x()`, `shake_y()`
  - `render(actor)`
  - `pixels_ptr() -> *const u8`
- `[crates/pixelfx-effects/src/wasm.rs:sheet_frames]`: `sheet_frames(id, options) -> Result<SheetFrames, JsError>`. Every frame of a flat sprite sheet, concatenated as RGBA, each cropped to the cell `w` × `h` (see `layer_frames`). `[crates/pixelfx-effects/src/wasm.rs:SheetFrames]` has the getters `w`, `h`, `pivot_x`, `pivot_y` and `take_pixels()`.
- `[crates/pixelfx-effects/src/wasm.rs:layer_frames]`: `layer_frames(id, options) -> Result<LayerFrames, JsError>`. `[crates/pixelfx-effects/src/wasm.rs:LayerFrames]` exposes the getter `layers() -> Vec<String>`, the names of the layers the effect drew on, the cell (`w`, `h`, `pivot_x`, `pivot_y`) and `take_pixels() -> Vec<u8>`. The cell is the union of the drawn pixels of all frames and layers plus 1 px, clamped to the canvas (`render::Crop::fit`); the pivot is the effect's origin in it. The catalog's `meta` carries no layers: they exist only after a bake.

## Invariants

- `[src/lib.rs:wasm]`: the `wasm` module and every `#[wasm_bindgen]` export exist only on wasm32. Native builds and the binary never compile them.
- `[crates/pixelfx-effects/src/wasm.rs:effect]`: an unknown effect id returns `JsError("no effect {id}")`. This applies to `Live::new`, `sheet_frames`, and `layer_frames`.
- `[crates/pixelfx-effects/src/wasm.rs:opts]`: `options` must be a JSON object. Anything else returns the parse error or `JsError("options must be an object")`.
- `[crates/pixelfx-effects/src/wasm.rs:Live::view]`: a valid view is `"sheet"`, `"layered"`, or a layer name from `Layer::ALL`. Anything else returns `JsError("no view {view}")`. The frame is rebuilt as split or flat only when the requested mode differs from `frame.is_split()`.
- `[crates/pixelfx-effects/src/wasm.rs:Live::backdrop]`: `kind == "none"` clears the backdrop. Any other kind calls `scene::backdrop`.
- `[crates/pixelfx-effects/src/wasm.rs:Live::new]`: the RGBA buffer is `w*h*4` bytes, allocated once and never resized. `pixels_ptr` stays valid while the `Live` lives.
- `[crates/pixelfx-effects/src/wasm.rs:Live::render]`: draw order is back pass, then the stand-in actor, then the front pass. The actor is drawn only when `meta.actor != 0`, the `actor` argument is true, and the instance is an effect, not an act (an act draws its own actor).
- `[crates/pixelfx-effects/src/wasm.rs:sheet_frames]`: frame count is `max(1, round(duration*fps) + (loop ? 0 : 1))`. The simulation steps `1/fps` between frames and does not step before frame 0.
- `[crates/pixelfx-effects/src/wasm.rs:layer_frames]`: the layers are the ones the bake drew on, in `Layer::ALL` order; empty layers are left out. A layer first drawn at frame `i` is padded with `i` empty frames in front.
- `[crates/pixelfx-effects/src/wasm.rs:LayerFrames::take_pixels]`: moves the buffer out (`std::mem::take`). A second call returns an empty `Vec`.

## Side Effects

- `[src/main.rs:main]`: reads the process arguments and ends the process through `std::process::exit` with the CLI's return code.
- `[crates/pixelfx-effects/src/wasm.rs:Live::render]`: clears and redraws the frame, then composites it into the RGBA buffer that JavaScript reads through `pixels_ptr`.
- `[crates/pixelfx-effects/src/wasm.rs:Live::start]` / `[crates/pixelfx-effects/src/wasm.rs:Live::update]`: replace or advance the effect or act instance.
- `[src/lib.rs]`: None. Both crates' `lib.rs` only declare modules and re-exports.

## Verification

- Run: `cargo test --workspace`
- WASM build: `cargo build --release -p pixelfx-effects --lib --target wasm32-unknown-unknown`
