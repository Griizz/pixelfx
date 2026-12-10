# scifi

## Overview
Sci-fi effects (warps, force fields, holograms, beams) plus shared ghost/flash/arc helpers in `_lib.rs`. Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- Shared helpers, mounted by `src/fx/index.rs` as `lib_` via `#[path = "_lib.rs"]`: `GhostsOpts`, `GhostSpec`, `Ghosts`, `flash`, `since`, `stroke_arc` [_lib.rs]
- `emp-blast.rs` "EMP blast": `EFFECT` + `create` [emp-blast.rs:EFFECT]
- `energy-core.rs` "Energy core": `EFFECT` + `draw_back`, `draw` [energy-core.rs:EFFECT]
- `force-field.rs` "Force field": `EFFECT` + `act`, `draw_back`, `draw` [force-field.rs:EFFECT]
- `glitch.rs` "Glitch": `EFFECT` + `act`, `actor_alpha`, `draw` [glitch.rs:EFFECT]
- `hologram.rs` "Hologram": `EFFECT` + `draw` [hologram.rs:EFFECT]
- `jetpack.rs` "Jetpack": `EFFECT` + `draw` [jetpack.rs:EFFECT]
- `laser-grid.rs` "Laser grid": `EFFECT` + `draw` [laser-grid.rs:EFFECT]
- `scanner.rs` "Scanner": `EFFECT` + `act`, `draw` [scanner.rs:EFFECT]
- `teleporter-pad.rs` "Teleporter pad": `EFFECT` + `draw_back`, `draw` [teleporter-pad.rs:EFFECT]
- `tractor-beam.rs` "Tractor beam": `EFFECT` + `draw_back`, `draw` [tractor-beam.rs:EFFECT]
- `warp-in.rs` "Warp in": `EFFECT` + `act`, `actor_alpha`, `create` [warp-in.rs:EFFECT]
- `warp-out.rs` "Warp out": `EFFECT` + `act`, `actor_alpha`, `create` [warp-out.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); pixel output is checked by core unit tests, a golden reference set and `pixelfx review` against a git revision [src/core/render.rs:RenderOpts]

## Side Effects
- `force-field.rs` caches built shells in a `thread_local!` `HashMap` [force-field.rs:SHELLS]

## Verification
- Run: `cargo test`
