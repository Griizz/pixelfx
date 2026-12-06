# pixelfx `transitions` effects

## Overview
Category `transitions` of the pixelfx effect library: 10 effect modules, each exporting a static `Effect` (meta + draw/create/act hooks) registered in `src/fx/index.rs`, plus category helpers in `_lib.rs`.

## Interface
- Shared helpers (mounted as `lib_`): `W`, `H`, `WU`, `HU`, `Clip`, `rect`, `fill_convex`, `half_plane`, `Field`, `Pixels`, `glint`, `life_left` [_lib.rs]
- `blinds` "Blinds": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Meta::DEFAULT (Base, Light)]; duration `D`, loop false (default) [blinds.rs:EFFECT]
- `burn-away` "Burn away": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `D`, loop false (default) [burn-away.rs:EFFECT]
- `crt-off` "CRT off": `pub static EFFECT: Effect` hooks draw; pub fns draw; layers [Meta::DEFAULT (Base, Light)]; duration `2.0`, loop false (default) [crt-off.rs:EFFECT]
- `diamond-wipe` "Diamond wipe": `pub static EFFECT: Effect` hooks draw; pub fns draw; layers [Meta::DEFAULT (Base, Light)]; duration `2.0`, loop false (default) [diamond-wipe.rs:EFFECT]
- `glitch-wipe` "Glitch wipe": `pub static EFFECT: Effect` hooks draw; pub fns draw; layers [Meta::DEFAULT (Base, Light)]; duration `1.8`, loop false (default) [glitch-wipe.rs:EFFECT]
- `iris` "Iris": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `D`, loop false (default) [iris.rs:EFFECT]
- `pixel-dissolve` "Pixel dissolve": `pub static EFFECT: Effect` hooks draw; pub fns draw; layers [Meta::DEFAULT (Base, Light)]; duration `2.2`, loop false (default) [pixel-dissolve.rs:EFFECT]
- `shatter-wipe` "Shatter wipe": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `D`, loop false (default) [shatter-wipe.rs:EFFECT]
- `slash-wipe` "Slash wipe": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `D`, loop false (default) [slash-wipe.rs:EFFECT]
- `star-iris` "Star iris": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Meta::DEFAULT (Base, Light)]; duration `D`, loop false (default) [star-iris.rs:EFFECT]

## Invariants
- Each effect module exports exactly one `pub static EFFECT: Effect` built with `..Meta::DEFAULT` / `..Effect::EMPTY`, registered by path in index.rs `pub mod transitions` [src/fx/index.rs:transitions]
- `meta.layers` must list, in `Layer::ALL` order, exactly the layers the effect draws on with default options (`pixelfx check` rejects unlisted/unordered layers) [src/core/fx.rs:Meta::layers]
- `meta.options` is a JSON object literal string whose key order is preserved; option reads go through `Opts` [src/core/fx.rs:Meta::options]

## Side Effects
- Effects only write pixels into the caller-supplied `Painter`/`Frame` (and mutate their own `Sim` state from `create`); no disk, network, or global state [src/core/fx.rs:Effect]

## Verification
- Run: `cargo test`
