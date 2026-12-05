# pixelfx `ui` effects

## Overview
Category `ui` of the pixelfx effect library: 12 effect modules, each exporting a static `Effect` (meta + draw/create/act hooks) registered in `src/fx/index.rs`, plus category helpers in `_lib.rs`.

## Interface
- Shared helpers (mounted as `lib_`): `Letter`, `Word`, `spell`, `WordItem`, `WordStyle`, `draw_word`, `tint_actor`, `light_actor`, `halo_actor`, `PanelCol`, `PanelOpts`, `panel`, `HEART`, `heart_pal`, `shake` [_lib.rs]
- `achievement` "Achievement": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Meta::DEFAULT (Base, Light)]; duration `DUR`, loop false [achievement.rs:EFFECT]
- `coin-collect` "Coin collect": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Back, Base, Front, Light]; duration `DUR`, loop false [coin-collect.rs:EFFECT]
- `combo-counter` "Combo counter": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `1.45`, loop false [combo-counter.rs:EFFECT]
- `confetti` "Confetti": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Back, Base, Front, Light]; duration `DUR`, loop false [confetti.rs:EFFECT]
- `countdown` "Countdown": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `DUR`, loop false [countdown.rs:EFFECT]
- `crit-number` "Crit number": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `DUR`, loop false [crit-number.rs:EFFECT]
- `damage-number` "Damage number": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `DUR`, loop false [damage-number.rs:EFFECT]
- `exclamation` "Exclamation": `pub static EFFECT: Effect` hooks create/act; pub fns act, create; layers [Meta::DEFAULT (Base, Light)]; duration `DUR`, loop false [exclamation.rs:EFFECT]
- `health-bar-hit` "Health bar hit": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `2.0`, loop false [health-bar-hit.rs:EFFECT]
- `heart-lost` "Heart lost": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `DUR`, loop false [heart-lost.rs:EFFECT]
- `level-up` "Level up": `pub static EFFECT: Effect` hooks create/act; pub fns act, create; layers [Back, Base, Front, Light]; duration `DUR`, loop false [level-up.rs:EFFECT]
- `quest-complete` "Quest complete": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Meta::DEFAULT (Base, Light)]; duration `DUR`, loop false [quest-complete.rs:EFFECT]

## Invariants
- Each effect module exports exactly one `pub static EFFECT: Effect` built with `..Meta::DEFAULT` / `..Effect::EMPTY`, registered by path in index.rs `pub mod ui` [src/fx/index.rs:ui]
- `meta.layers` must list, in `Layer::ALL` order, exactly the layers the effect draws on with default options (`pixelfx check` rejects unlisted/unordered layers) [src/core/fx.rs:Meta::layers]
- `meta.options` is a JSON object literal string whose key order is preserved; option reads go through `Opts` [src/core/fx.rs:Meta::options]

## Side Effects
- Effects only write pixels into the caller-supplied `Painter`/`Frame` and mutate their own `Sim` state from `create`. There is no disk or network access [src/core/fx.rs:Effect]
- `level-up.rs` builds its strands once per process in a `LazyLock` [level-up.rs:STRANDS]

## Verification
- Run: `cargo test`
