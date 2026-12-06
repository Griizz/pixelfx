# pixelfx `weather` effects

## Overview
Category `weather` of the pixelfx effect library: 12 effect modules, each exporting a static `Effect` (meta + draw/create/act hooks) registered in `src/fx/index.rs`, plus category helpers in `_lib.rs`.

## Interface
- Shared helpers (mounted as `lib_`): `Bx`, `box_`, `Clip`, `clip`, `PassOut`, `pass`, `RowBuf`, `rows`, `bayer`, `Field`, `field`, `sample`, `trips`, `Branch`, `tree`, `sparkle_q`, `wave`, `SplashCol`, `splash`, `crown` [_lib.rs]
- `aurora` "Aurora": `pub static EFFECT: Effect` hooks draw; pub fns draw; layers [Meta::DEFAULT (Base, Light)]; duration `D`, loop true [aurora.rs:EFFECT]
- `blizzard` "Blizzard": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [blizzard.rs:EFFECT]
- `cherry-blossoms` "Cherry blossoms": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [cherry-blossoms.rs:EFFECT]
- `clouds` "Clouds": `pub static EFFECT: Effect` hooks draw; pub fns draw; layers [Meta::DEFAULT (Base, Light)]; duration `D`, loop true [clouds.rs:EFFECT]
- `falling-leaves` "Falling leaves": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [falling-leaves.rs:EFFECT]
- `fireflies` "Fireflies": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Base, Front, Light]; duration `D`, loop true [fireflies.rs:EFFECT]
- `fog` "Fog": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Front, Light]; duration `D`, loop true [fog.rs:EFFECT]
- `god-rays` "God rays": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Front, Light]; duration `D`, loop true [god-rays.rs:EFFECT]
- `rain` "Rain": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [rain.rs:EFFECT]
- `shooting-stars` "Shooting stars": `pub static EFFECT: Effect` hooks draw; pub fns draw; layers [Meta::DEFAULT (Base, Light)]; duration `D`, loop true [shooting-stars.rs:EFFECT]
- `snow` "Snow": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [snow.rs:EFFECT]
- `storm` "Storm": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Front, Light]; duration `D`, loop true [storm.rs:EFFECT]

## Invariants
- Each effect module exports exactly one `pub static EFFECT: Effect` built with `..Meta::DEFAULT` / `..Effect::EMPTY`, registered by path in index.rs `pub mod weather` [src/fx/index.rs:weather]
- `meta.layers` must list, in `Layer::ALL` order, exactly the layers the effect draws on with default options (`pixelfx check` rejects unlisted/unordered layers) [src/core/fx.rs:Meta::layers]
- `meta.options` is a JSON object literal string whose key order is preserved; option reads go through `Opts` [src/core/fx.rs:Meta::options]

## Side Effects
- Effects only write pixels into the caller-supplied `Painter`/`Frame` and mutate their own `Sim` state from `create`. There is no disk or network access [src/core/fx.rs:Effect]
- `_lib.rs` keeps two thread-local caches: the `ROW` scratch row buffer that `rows` reuses, and `FIELDS`, which caches each `field` result by its key (seed, w, h, cells) and never evicts [_lib.rs:ROW] [_lib.rs:FIELDS]
- `aurora.rs` computes its profile once per process in a `LazyLock` [aurora.rs:PROF]

## Verification
- Run: `cargo test`
