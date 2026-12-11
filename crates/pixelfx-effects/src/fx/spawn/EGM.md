# pixelfx `spawn` effects

## Overview
Category `spawn` of the pixelfx effect library: 10 effect modules, each exporting a static `Effect` (meta + draw/create/act hooks) registered in `src/fx/index.rs`, plus category helpers in `_lib.rs`.

## Interface
- Shared helpers (mounted as `lib_`): `BodyPx`, `Body`, `body_of`, `RimPx`, `rim_of`, `back_peak`, `back_dip`, `flames` [_lib.rs]
- `coin-drop` "Coin drop": `pub static EFFECT: Effect` hooks create; pub fns create; duration `3.0`, loop false [coin-drop.rs:EFFECT]
- `disintegrate` "Disintegrate": `pub static EFFECT: Effect` hooks create/act/actor_alpha; pub fns act, actor_alpha, create; duration `3.4`, loop false [disintegrate.rs:EFFECT]
- `dissolve-burn` "Dissolve burn": `pub static EFFECT: Effect` hooks create/act/actor_alpha; pub fns act, actor_alpha, create; duration `DUR`, loop false [dissolve-burn.rs:EFFECT]
- `egg-hatch` "Egg hatch": `pub static EFFECT: Effect` hooks create; pub fns create; duration `DUR`, loop false [egg-hatch.rs:EFFECT]
- `poof` "Poof": `pub static EFFECT: Effect` hooks create; pub fns create; duration `1.6`, loop false [poof.rs:EFFECT]
- `respawn-beam` "Respawn beam": `pub static EFFECT: Effect` hooks create/act/actor_alpha; pub fns act, actor_alpha, create; duration `2.5`, loop false [respawn-beam.rs:EFFECT]
- `shatter-death` "Shatter death": `pub static EFFECT: Effect` hooks create/act/actor_alpha; pub fns act, actor_alpha, create; duration `DUR`, loop false [shatter-death.rs:EFFECT]
- `soul-rise` "Soul rise": `pub static EFFECT: Effect` hooks create/act/actor_alpha; pub fns act, actor_alpha, create; duration `DUR`, loop false [soul-rise.rs:EFFECT]
- `spawn-portal` "Spawn portal": `pub static EFFECT: Effect` hooks create; pub fns create; duration `3.8`, loop false [spawn-portal.rs:EFFECT]
- `summon-rise` "Summon rise": `pub static EFFECT: Effect` hooks create; pub fns create; duration `DUR`, loop false [summon-rise.rs:EFFECT]

## Invariants
- Each effect module exports exactly one `pub static EFFECT: Effect` built with `..Meta::DEFAULT` / `..Effect::EMPTY`, registered by path in index.rs `pub mod spawn` [src/fx/index.rs:spawn]
- `meta.options` is a JSON object literal string whose key order is preserved; option reads go through `Opts` [src/core/fx.rs:Meta::options]

## Side Effects
- Effects only write pixels into the caller-supplied `Painter`/`Frame` and mutate their own `Sim` state from `create`. There is no disk or network access [src/core/fx.rs:Effect]
- `summon-rise.rs` builds its beast sprite once per process in a `LazyLock` [summon-rise.rs:BEAST]

## Verification
- Run: `cargo test`
