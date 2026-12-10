# nature

## Overview
Earth, plant and poison effects plus shared rock/spike/leaf/drop/gas helpers in `_lib.rs`. Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- Shared helpers, mounted by `src/fx/index.rs` as `lib_` via `#[path = "_lib.rs"]`: `stone_shape`, `draw_rock`, `Notch`, `SpikeLook`, `SpikeOpts`, `draw_spike`, `spike_look`, `spike_crack`, `floor_crack`, `draw_leaf`, `Drop`, `Drops`, `gas_puff`, `bubble`, `GasPuff`, `GasAt`, `Gas` [_lib.rs]
- `acid-splash.rs` "Acid splash": `EFFECT` + `create` [acid-splash.rs:EFFECT]
- `boulder.rs` "Boulder": `EFFECT` + `create` [boulder.rs:EFFECT]
- `earth-spike.rs` "Earth spike": `EFFECT` + `create` [earth-spike.rs:EFFECT]
- `healing-bloom.rs` "Healing bloom": `EFFECT` + `create` [healing-bloom.rs:EFFECT]
- `leaf-storm.rs` "Leaf storm": `EFFECT` + `act`, `draw_back`, `draw` [leaf-storm.rs:EFFECT]
- `poison-cloud.rs` "Poison cloud": `EFFECT` + `draw_back`, `draw` [poison-cloud.rs:EFFECT]
- `quake.rs` "Quake": `EFFECT` + `create` [quake.rs:EFFECT]
- `root-snare.rs` "Root snare": `EFFECT` + `act`, `create` [root-snare.rs:EFFECT]
- `spore-burst.rs` "Spore burst": `EFFECT` + `create` [spore-burst.rs:EFFECT]
- `thorns.rs` "Thorns": `EFFECT` + `create` [thorns.rs:EFFECT]
- `tornado.rs` "Tornado": `EFFECT` + `draw_back`, `draw` [tornado.rs:EFFECT]
- `toxic-puddle.rs` "Toxic puddle": `EFFECT` + `draw_back`, `draw` [toxic-puddle.rs:EFFECT]
- `vine-whip.rs` "Vine whip": `EFFECT` + `create` [vine-whip.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); pixel output is checked by core unit tests, a golden reference set and `pixelfx review` against a git revision [src/core/render.rs:RenderOpts]

## Side Effects
- None

## Verification
- Run: `cargo test`
