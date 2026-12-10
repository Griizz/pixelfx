# lightning

## Overview
Lightning/electric effects (bolts, arcs, coils, storm) plus shared bolt geometry and stroke helpers in `_lib.rs`. Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- Shared helpers, mounted by `src/fx/index.rs` as `lib_` via `#[path = "_lib.rs"]`: `VOLT`, `PLASMA`, `SOOT`, `SOOT2`, `Path`, `Bolt`, `zigzag`, `bowed`, `bend`, `StrokeOpts`, `stroke`, `crackle`, `trace`, `scorch`, `heat`, `FlightOpts`, `FLOOR0`, `flight`, `spark`, `puff`, `frame_rng` [_lib.rs]
- `ball-lightning.rs` "Ball lightning": `EFFECT` + `draw` [ball-lightning.rs:EFFECT]
- `chain-lightning.rs` "Chain lightning": `EFFECT` + `act`, `create` [chain-lightning.rs:EFFECT]
- `charge-up.rs` "Charge up": `EFFECT` + `act`, `create` [charge-up.rs:EFFECT]
- `electrified.rs` "Electrified": `EFFECT` + `act`, `draw_back`, `draw` [electrified.rs:EFFECT]
- `lightning-strike.rs` "Lightning strike": `EFFECT` + `create` [lightning-strike.rs:EFFECT]
- `plasma-ball.rs` "Plasma ball": `EFFECT` + `draw` [plasma-ball.rs:EFFECT]
- `spark-arc.rs` "Spark arc": `EFFECT` + `draw` [spark-arc.rs:EFFECT]
- `storm-cloud.rs` "Storm cloud": `EFFECT` + `draw` [storm-cloud.rs:EFFECT]
- `tesla-coil.rs` "Tesla coil": `EFFECT` + `draw` [tesla-coil.rs:EFFECT]
- `thunderclap.rs` "Thunderclap": `EFFECT` + `act`, `create` [thunderclap.rs:EFFECT]
- `zap-hit.rs` "Zap hit": `EFFECT` + `create` [zap-hit.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); pixel output is checked by core unit tests, a golden reference set and `pixelfx review` against a git revision [src/core/render.rs:RenderOpts]

## Side Effects
- `_lib.rs` keeps a `thread_local!` scratch buffer reused across calls [_lib.rs:thread_local GRID]
- Lazily initialised `LazyLock` palette/shape statics are computed once per process [_lib.rs:LazyLock] [tesla-coil.rs:LazyLock]

## Verification
- Run: `cargo test`
