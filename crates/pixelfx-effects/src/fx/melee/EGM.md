# melee

## Overview
Melee weapon-swing effects (slashes, smashes, thrusts) with an actor `Act`, plus shared swing/smear/rock helpers in `_lib.rs`. Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- Shared helpers, mounted by `src/fx/index.rs` as `lib_` via `#[path = "_lib.rs"]`: `Swing`, `through`, `on_swing`, `Travel`, `travel`, `plane`, `smear`, `trace`, `glow_along`, `slash`, `slash_end`, `shavings`, `Stone`, `stone`, `rock`, `Crack`, `cracks`, `Spike`, `star`, `sliver`, `along` [_lib.rs]
- `claw-swipe.rs` "Claw swipe": `EFFECT` + `act`, `create` [claw-swipe.rs:EFFECT]
- `dagger-flurry.rs` "Dagger flurry": `EFFECT` + `act`, `create` [dagger-flurry.rs:EFFECT]
- `double-slash.rs` "Double slash": `EFFECT` + `act`, `create` [double-slash.rs:EFFECT]
- `hammer-smash.rs` "Hammer smash": `EFFECT` + `act`, `create` [hammer-smash.rs:EFFECT]
- `heavy-cleave.rs` "Heavy cleave": `EFFECT` + `act`, `create` [heavy-cleave.rs:EFFECT]
- `scythe-reap.rs` "Scythe reap": `EFFECT` + `act`, `create` [scythe-reap.rs:EFFECT]
- `spear-sweep.rs` "Spear sweep": `EFFECT` + `act`, `create` [spear-sweep.rs:EFFECT]
- `spin-slash.rs` "Spin slash": `EFFECT` + `act`, `create` [spin-slash.rs:EFFECT]
- `sword-slash.rs` "Sword slash": `EFFECT` + `act`, `create` [sword-slash.rs:EFFECT]
- `thrust.rs` "Thrust": `EFFECT` + `act`, `create` [thrust.rs:EFFECT]
- `uppercut.rs` "Uppercut": `EFFECT` + `act`, `create` [uppercut.rs:EFFECT]
- `whip-crack.rs` "Whip crack": `EFFECT` + `act`, `create` [whip-crack.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); pixel output is checked by core unit tests, a golden reference set and `pixelfx review` against a git revision [src/core/render.rs:RenderOpts]

## Side Effects
- Lazily initialised `LazyLock` palette/shape statics are computed once per process [_lib.rs:LazyLock]

## Verification
- Run: `cargo test`
