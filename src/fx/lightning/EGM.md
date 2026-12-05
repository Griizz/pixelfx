# lightning

## Overview
Lightning/electric effects (bolts, arcs, coils, storm) plus shared bolt geometry and stroke helpers in `_lib.rs`. Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- Shared helpers, mounted by `src/fx/index.rs` as `lib_` via `#[path = "_lib.rs"]`: `VOLT`, `PLASMA`, `SOOT`, `SOOT2`, `Path`, `Bolt`, `zigzag`, `bowed`, `bend`, `StrokeOpts`, `stroke`, `crackle`, `trace`, `scorch`, `heat`, `FlightOpts`, `FLOOR0`, `flight`, `spark`, `puff`, `frame_rng` [_lib.rs]
- `ball-lightning.rs` "Ball lightning": `EFFECT` + `draw`; layers Base, Front, Light [ball-lightning.rs:EFFECT]
- `chain-lightning.rs` "Chain lightning": `EFFECT` + `act`, `create`; layers Back, Base, Front, Light [chain-lightning.rs:EFFECT]
- `charge-up.rs` "Charge up": `EFFECT` + `act`, `create`; layers Base, Front, Light [charge-up.rs:EFFECT]
- `electrified.rs` "Electrified": `EFFECT` + `act`, `draw_back`, `draw`; layers Back, Base, Front, Light [electrified.rs:EFFECT]
- `lightning-strike.rs` "Lightning strike": `EFFECT` + `create`; layers Back, Base, Front, Light [lightning-strike.rs:EFFECT]
- `plasma-ball.rs` "Plasma ball": `EFFECT` + `draw`; layers unset (Meta::DEFAULT) [plasma-ball.rs:EFFECT]
- `spark-arc.rs` "Spark arc": `EFFECT` + `draw`; layers Base, Front, Light [spark-arc.rs:EFFECT]
- `storm-cloud.rs` "Storm cloud": `EFFECT` + `draw`; layers Base, Front, Light [storm-cloud.rs:EFFECT]
- `tesla-coil.rs` "Tesla coil": `EFFECT` + `draw`; layers Back, Base, Front, Light [tesla-coil.rs:EFFECT]
- `thunderclap.rs` "Thunderclap": `EFFECT` + `act`, `create`; layers Back, Base, Front, Light [thunderclap.rs:EFFECT]
- `zap-hit.rs` "Zap hit": `EFFECT` + `create`; layers Back, Base, Front, Light [zap-hit.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- `meta.layers` must list exactly the layers the effect draws on with default options; `pixelfx check` rejects drawing on unlisted layers [src/core/fx.rs:Meta.layers]; files leaving it unset: plasma-ball.rs
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); golden tests pin pixel output [src/core/render.rs:RenderOpts]

## Side Effects
- `_lib.rs` keeps a `thread_local!` scratch buffer reused across calls [_lib.rs:thread_local GRID]
- Lazily initialised `LazyLock` palette/shape statics are computed once per process [_lib.rs:LazyLock] [tesla-coil.rs:LazyLock]

## Verification
- Run: `cargo test`
