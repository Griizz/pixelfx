# pixelfx `water` effects

## Overview
Category `water` of the pixelfx effect library: 12 effect modules, each exporting a static `Effect` (meta + draw/create/act hooks) registered in `src/fx/index.rs`, plus category helpers in `_lib.rs`.

## Interface
- Shared helpers (mounted as `lib_`): `WATER`, `ROCK`, `bead`, `Drop`, `Drops`, `RingOpts`, `ring`, `RippleOpts`, `Ripple`, `Ripples`, `lace`, `MistPuff`, `Mist`, `billow`, `pebble`, `rock` [_lib.rs]
- `bubbles` "Bubbles": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Light]; duration `D`, loop true [bubbles.rs:EFFECT]
- `drip` "Drip": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Light]; duration `D`, loop true [drip.rs:EFFECT]
- `fountain` "Fountain": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [fountain.rs:EFFECT]
- `geyser` "Geyser": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Back, Base, Front, Light]; duration `5.0`, loop false [geyser.rs:EFFECT]
- `rain-splash` "Rain splash": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Light]; duration `D`, loop true [rain-splash.rs:EFFECT]
- `ripples` "Ripples": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Light]; duration `D`, loop true [ripples.rs:EFFECT]
- `splash` "Splash": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Back, Base, Front, Light]; duration `2.5`, loop false [splash.rs:EFFECT]
- `water-jet` "Water jet": `pub static EFFECT: Effect` hooks draw; pub fns draw; layers [Base, Front, Light]; duration `D`, loop true [water-jet.rs:EFFECT]
- `water-orb` "Water orb": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Light]; duration `D`, loop true [water-orb.rs:EFFECT]
- `waterfall` "Waterfall": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [waterfall.rs:EFFECT]
- `wave-crash` "Wave crash": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Back, Base, Front, Light]; duration `DUR`, loop false [wave-crash.rs:EFFECT]
- `whirlpool` "Whirlpool": `pub static EFFECT: Effect` hooks draw; pub fns draw; layers [Back, Light]; duration `D`, loop true [whirlpool.rs:EFFECT]

## Invariants
- Each effect module exports exactly one `pub static EFFECT: Effect` built with `..Meta::DEFAULT` / `..Effect::EMPTY`, registered by path in index.rs `pub mod water` [src/fx/index.rs:water]
- `meta.layers` must list, in `Layer::ALL` order, exactly the layers the effect draws on with default options (`pixelfx check` rejects unlisted/unordered layers) [src/core/fx.rs:Meta::layers]
- `meta.options` is a JSON object literal string whose key order is preserved; option reads go through `Opts` [src/core/fx.rs:Meta::options]

## Side Effects
- Effects only write pixels into the caller-supplied `Painter`/`Frame` (and mutate their own `Sim` state from `create`); no disk, network, or global state [src/core/fx.rs:Effect]

## Verification
- Run: `cargo test`
