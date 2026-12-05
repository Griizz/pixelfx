# fx/explosions

## Overview
One-shot explosion effects (small/big/barrel/nuke, fireworks, grenade, implosion, smoke bomb) plus shared plume/column/rock/soot helpers. Each `*.rs` file is one effect (id `explosions/<file-stem>`) registered in `src/fx/index.rs`; `_lib.rs` holds helpers shared within the category.

## Interface
- `_lib.rs` (mounted as `explosions::lib_`): shared helpers `outline`, `soot`, `Stone`, `stone`, `fire_ramp`, `fire_ball`, `draw_ps`, `DraftOpts`, `draft`, `cull`, `fade_edges`, `pool`, `haze`, `heat_ramp`, `scorch`, `TrailPt`, `Rock`, `Rocks`, `rock`, `NO_BOX`, `glow_dome`, `trail`, `draw_dirt`, `crater`, `dome`, `lobe`, `PlumeOpts`, `PlumeLobe`, `PlumeShape`, `LobeAt`, `Plume`, `ColumnOpts`, `ColumnLobe`, `Column` [explosions/_lib.rs:outline]
- `explosions/barrel-explosion` — "Barrel explosion": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [explosions/barrel-explosion.rs:EFFECT]
- `explosions/big-explosion` — "Big explosion": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [explosions/big-explosion.rs:EFFECT]
- `explosions/cartoon-pow` — "Cartoon POW": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [explosions/cartoon-pow.rs:EFFECT]
- `explosions/dirt-explosion` — "Dirt explosion": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [explosions/dirt-explosion.rs:EFFECT]
- `explosions/firework-burst` — "Firework burst": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [explosions/firework-burst.rs:EFFECT]
- `explosions/firework-rocket` — "Firework rocket": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [explosions/firework-rocket.rs:EFFECT]
- `explosions/grenade` — "Grenade": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [explosions/grenade.rs:EFFECT]
- `explosions/implosion` — "Implosion": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [explosions/implosion.rs:EFFECT]
- `explosions/nuke` — "Nuke": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [explosions/nuke.rs:EFFECT]
- `explosions/plasma-explosion` — "Plasma explosion": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Light]); pub fns `create` [explosions/plasma-explosion.rs:EFFECT]
- `explosions/small-explosion` — "Explosion": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [explosions/small-explosion.rs:EFFECT]
- `explosions/smoke-bomb` — "Smoke bomb": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [explosions/smoke-bomb.rs:EFFECT]

## Invariants
- Every effect file exports `pub static EFFECT: Effect` whose hooks (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are wired to the module's pub fns [src/core/fx.rs:Effect]
- Effects are registered only through the generated `src/fx/index.rs` (file mounted via `#[path]`, `_lib.rs` as `lib_`); do not hand-edit it — run `pixelfx index` after adding/renaming a file [src/fx/index.rs:REGISTRY]
- `meta.layers` must list exactly the layers an effect draws on, in layer order; `pixelfx check` rejects unlisted/unordered layers [src/core/fx.rs:Meta::layers]

## Side Effects
- None beyond drawing into the caller-supplied `&mut Painter` / sim state; no file, network, or global-state access in this directory [grep: no std::fs/println/static mut/Mutex/unsafe in src/fx/explosions]

## Verification
- Run: `cargo test`
