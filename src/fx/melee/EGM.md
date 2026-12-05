# melee

## Overview
Melee weapon-swing effects (slashes, smashes, thrusts) with an actor `Act`, plus shared swing/smear/rock helpers in `_lib.rs`. Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- Shared helpers, mounted by `src/fx/index.rs` as `lib_` via `#[path = "_lib.rs"]`: `Swing`, `through`, `on_swing`, `Travel`, `travel`, `plane`, `smear`, `trace`, `glow_along`, `slash`, `slash_end`, `shavings`, `Stone`, `stone`, `rock`, `Crack`, `cracks`, `Spike`, `star`, `sliver`, `along` [_lib.rs]
- `claw-swipe.rs` "Claw swipe": `EFFECT` + `act`, `create`; layers Base, Front, Light [claw-swipe.rs:EFFECT]
- `dagger-flurry.rs` "Dagger flurry": `EFFECT` + `act`, `create`; layers Base, Front, Light [dagger-flurry.rs:EFFECT]
- `double-slash.rs` "Double slash": `EFFECT` + `act`, `create`; layers Base, Front, Light [double-slash.rs:EFFECT]
- `hammer-smash.rs` "Hammer smash": `EFFECT` + `act`, `create`; layers Back, Base, Front, Light [hammer-smash.rs:EFFECT]
- `heavy-cleave.rs` "Heavy cleave": `EFFECT` + `act`, `create`; layers Back, Base, Front, Light [heavy-cleave.rs:EFFECT]
- `scythe-reap.rs` "Scythe reap": `EFFECT` + `act`, `create`; layers Back, Base, Front, Light [scythe-reap.rs:EFFECT]
- `spear-sweep.rs` "Spear sweep": `EFFECT` + `act`, `create`; layers Back, Base, Front, Light [spear-sweep.rs:EFFECT]
- `spin-slash.rs` "Spin slash": `EFFECT` + `act`, `create`; layers Back, Base, Front, Light [spin-slash.rs:EFFECT]
- `sword-slash.rs` "Sword slash": `EFFECT` + `act`, `create`; layers Base, Front, Light [sword-slash.rs:EFFECT]
- `thrust.rs` "Thrust": `EFFECT` + `act`, `create`; layers Base, Front, Light [thrust.rs:EFFECT]
- `uppercut.rs` "Uppercut": `EFFECT` + `act`, `create`; layers Base, Front, Light [uppercut.rs:EFFECT]
- `whip-crack.rs` "Whip crack": `EFFECT` + `act`, `create`; layers Base, Front, Light [whip-crack.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- `meta.layers` must list exactly the layers the effect draws on with default options; `pixelfx check` rejects drawing on unlisted layers [src/core/fx.rs:Meta.layers]
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); golden tests pin pixel output [src/core/render.rs:RenderOpts]

## Side Effects
- Lazily initialised `LazyLock` palette/shape statics are computed once per process [_lib.rs:LazyLock]

## Verification
- Run: `cargo test`
