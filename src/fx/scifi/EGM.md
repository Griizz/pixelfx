# scifi

## Overview
Sci-fi effects (warps, force fields, holograms, beams) plus shared ghost/flash/arc helpers in `_lib.rs`. Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- Shared helpers, mounted by `src/fx/index.rs` as `lib_` via `#[path = "_lib.rs"]`: `GhostsOpts`, `GhostSpec`, `Ghosts`, `flash`, `since`, `stroke_arc` [_lib.rs]
- `emp-blast.rs` "EMP blast": `EFFECT` + `create`; layers Back, Base, Front, Light [emp-blast.rs:EFFECT]
- `energy-core.rs` "Energy core": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Front, Light [energy-core.rs:EFFECT]
- `force-field.rs` "Force field": `EFFECT` + `act`, `draw_back`, `draw`; layers Back, Base, Front, Light [force-field.rs:EFFECT]
- `glitch.rs` "Glitch": `EFFECT` + `act`, `actor_alpha`, `draw`; layers unset (Meta::DEFAULT) [glitch.rs:EFFECT]
- `hologram.rs` "Hologram": `EFFECT` + `draw`; layers unset (Meta::DEFAULT) [hologram.rs:EFFECT]
- `jetpack.rs` "Jetpack": `EFFECT` + `draw`; layers Base, Front, Light [jetpack.rs:EFFECT]
- `laser-grid.rs` "Laser grid": `EFFECT` + `draw`; layers Back, Base, Front, Light [laser-grid.rs:EFFECT]
- `scanner.rs` "Scanner": `EFFECT` + `act`, `draw`; layers unset (Meta::DEFAULT) [scanner.rs:EFFECT]
- `teleporter-pad.rs` "Teleporter pad": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Light [teleporter-pad.rs:EFFECT]
- `tractor-beam.rs` "Tractor beam": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Front, Light [tractor-beam.rs:EFFECT]
- `warp-in.rs` "Warp in": `EFFECT` + `act`, `actor_alpha`, `create`; layers Back, Base, Front, Light [warp-in.rs:EFFECT]
- `warp-out.rs` "Warp out": `EFFECT` + `act`, `actor_alpha`, `create`; layers Back, Base, Front, Light [warp-out.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- `meta.layers` must list exactly the layers the effect draws on with default options; `pixelfx check` rejects drawing on unlisted layers [src/core/fx.rs:Meta.layers]; files leaving it unset: glitch.rs, hologram.rs, scanner.rs
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); golden tests pin pixel output [src/core/render.rs:RenderOpts]

## Side Effects
- `force-field.rs` caches built shells in a `thread_local!` `HashMap` [force-field.rs:SHELLS]

## Verification
- Run: `cargo test`
