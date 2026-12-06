# pixelfx `status` effects

## Overview
Category `status` of the pixelfx effect library: 13 effect modules, each exporting a static `Effect` (meta + draw/create/act hooks) registered in `src/fx/index.rs`, plus category helpers in `_lib.rs`.

## Interface
- Shared helpers (mounted as `lib_`): `Shape`, `shape`, `color_at`, `wnoise`, `tnoise`, `travel`, `LAYERS`, `tongue`, `flame`, `smoke`, `ember`, `haze`, `bitmap`, `icon`, `shaped`, `star_shape`, `heart_shape`, `Eye`, `eyes`, `v8_sort` [_lib.rs]
- `bleeding` "Bleeding": `pub static EFFECT: Effect` hooks draw/draw_back/act; pub fns act, draw_back, draw; layers [Back, Base, Light]; duration `D`, loop true [bleeding.rs:EFFECT]
- `burning` "Burning": `pub static EFFECT: Effect` hooks draw/draw_back/act/actor_alpha; pub fns act, actor_alpha, draw_back, draw; layers [Base, Front, Light]; duration `D`, loop true [burning.rs:EFFECT]
- `charmed` "Charmed": `pub static EFFECT: Effect` hooks draw/draw_back/act; pub fns act, draw_back, draw; layers [Back, Base, Light]; duration `D`, loop true [charmed.rs:EFFECT]
- `confused` "Confused": `pub static EFFECT: Effect` hooks draw/draw_back/act; pub fns act, draw_back, draw; layers [Meta::DEFAULT (Base, Light)]; duration `D`, loop true [confused.rs:EFFECT]
- `cursed` "Cursed": `pub static EFFECT: Effect` hooks draw/draw_back/act; pub fns act, draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [cursed.rs:EFFECT]
- `frozen` "Frozen": `pub static EFFECT: Effect` hooks draw/draw_back/act/actor_alpha; pub fns act, actor_alpha, draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [frozen.rs:EFFECT]
- `haste` "Haste": `pub static EFFECT: Effect` hooks draw/draw_back/act; pub fns act, draw_back, draw; layers [Base, Front, Light]; duration `D`, loop true [haste.rs:EFFECT]
- `petrified` "Petrified": `pub static EFFECT: Effect` hooks create/act/actor_alpha; pub fns act, actor_alpha, create; layers [Base, Front, Light]; duration `3.8`, loop false [petrified.rs:EFFECT]
- `poisoned` "Poisoned": `pub static EFFECT: Effect` hooks draw/draw_back/act/actor_alpha; pub fns act, actor_alpha, draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [poisoned.rs:EFFECT]
- `rage` "Rage": `pub static EFFECT: Effect` hooks draw/draw_back/act/actor_alpha; pub fns act, actor_alpha, draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [rage.rs:EFFECT]
- `sleep` "Sleep": `pub static EFFECT: Effect` hooks draw/act; pub fns act, draw; layers [Meta::DEFAULT (Base, Light)]; duration `D`, loop true [sleep.rs:EFFECT]
- `slowed` "Slowed": `pub static EFFECT: Effect` hooks draw/draw_back/act; pub fns act, draw_back, draw; layers [Back, Base, Light]; duration `D`, loop true [slowed.rs:EFFECT]
- `stunned` "Stunned": `pub static EFFECT: Effect` hooks draw/draw_back/act; pub fns act, draw_back, draw; layers [Back, Base, Light]; duration `D`, loop true [stunned.rs:EFFECT]

## Invariants
- Each effect module exports exactly one `pub static EFFECT: Effect` built with `..Meta::DEFAULT` / `..Effect::EMPTY`, registered by path in index.rs `pub mod status` [src/fx/index.rs:status]
- `meta.layers` must list, in `Layer::ALL` order, exactly the layers the effect draws on with default options (`pixelfx check` rejects unlisted/unordered layers) [src/core/fx.rs:Meta::layers]
- `meta.options` is a JSON object literal string whose key order is preserved; option reads go through `Opts` [src/core/fx.rs:Meta::options]

## Side Effects
- Effects only write pixels into the caller-supplied `Painter`/`Frame` (and mutate their own `Sim` state from `create`); no disk, network, or global state [src/core/fx.rs:Effect]

## Verification
- Run: `cargo test`
