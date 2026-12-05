# pixelfx `shadow` effects

## Overview
Category `shadow` of the pixelfx effect library: 12 effect modules, each exporting a static `Effect` (meta + draw/create/act hooks) registered in `src/fx/index.rs`, plus category helpers in `_lib.rs`.

## Interface
- Shared helpers (mounted as `lib_`): `VOID`, `unlight`, `ring_fast`, `ring_light`, `halo`, `BlackStar`, `black_star`, `in_star`, `Pullable`, `attract`, `PK`, `Puff`, `PuffsOpts`, `PuffLight`, `Puffs`, `shard`, `Drop`, `Drops`, `Ripple`, `floor_pool` [_lib.rs]
- `black-hole` "Black hole": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Meta::DEFAULT (Base, Light)]; duration `4.0`, loop true [black-hole.rs:EFFECT]
- `curse` "Curse": `pub static EFFECT: Effect` hooks create/act; pub fns act, create; layers [Base, Front, Light]; duration `3.4`, loop false [curse.rs:EFFECT]
- `dark-explosion` "Dark explosion": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Back, Base, Front, Light]; duration `3.8`, loop false [dark-explosion.rs:EFFECT]
- `eclipse` "Eclipse": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Meta::DEFAULT (Base, Light)]; duration `4.0`, loop true [eclipse.rs:EFFECT]
- `grasping-hands` "Grasping hands": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Back, Base, Front, Light]; duration `3.1`, loop false [grasping-hands.rs:EFFECT]
- `hex-sigil` "Hex sigil": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Base, Front, Light]; duration `4.2`, loop false [hex-sigil.rs:EFFECT]
- `life-steal` "Life steal": `pub static EFFECT: Effect` hooks create/act; pub fns act, create; layers [Back, Base, Front, Light]; duration `2.2`, loop false [life-steal.rs:EFFECT]
- `necro-skulls` "Necro skulls": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Light]; duration `3.0`, loop true [necro-skulls.rs:EFFECT]
- `shadow-flames` "Shadow flames": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Back, Base, Front, Light]; duration `2.4`, loop true [shadow-flames.rs:EFFECT]
- `shadow-tendrils` "Shadow tendrils": `pub static EFFECT: Effect` hooks create; pub fns create; layers [Back, Base, Front, Light]; duration `3.2`, loop false [shadow-tendrils.rs:EFFECT]
- `soul-drain` "Soul drain": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Meta::DEFAULT (Base, Light)]; duration `3.2`, loop true [soul-drain.rs:EFFECT]
- `void-orb` "Void orb": `pub static EFFECT: Effect` hooks draw/draw_back; pub fns draw_back, draw; layers [Meta::DEFAULT (Base, Light)]; duration `3.2`, loop true [void-orb.rs:EFFECT]

## Invariants
- Each effect module exports exactly one `pub static EFFECT: Effect` built with `..Meta::DEFAULT` / `..Effect::EMPTY`, registered by path in index.rs `pub mod shadow` [src/fx/index.rs:shadow]
- `meta.layers` must list, in `Layer::ALL` order, exactly the layers the effect draws on with default options (`pixelfx check` rejects unlisted/unordered layers) [src/core/fx.rs:Meta::layers]
- `meta.options` is a JSON object literal string whose key order is preserved; option reads go through `Opts` [src/core/fx.rs:Meta::options]

## Side Effects
- Effects only write pixels into the caller-supplied `Painter`/`Frame` and mutate their own `Sim` state from `create`. There is no disk or network access [src/core/fx.rs:Effect]
- `void-orb.rs` builds a lookup table once per process in a `LazyLock` [void-orb.rs:TAB]

## Verification
- Run: `cargo test`
