# fx/impacts

## Overview
Hit/impact feedback effects (hit spark, crit hit, parry, ground slam, ricochet, ...) plus shared spike/crack/dust-ring/rock helpers. Each `*.rs` file is one effect (id `impacts/<file-stem>`) registered in `src/fx/index.rs`; `_lib.rs` holds helpers shared within the category.

## Interface
- `_lib.rs` (mounted as `impacts::lib_`): shared helpers `SOOT`, `OUTLINE`, `Stone`, `stone`, `Spike`, `SpikeOpts`, `spikes`, `star`, `RingSeg`, `broken_ring`, `Crack`, `CrackOpts`, `make_cracks`, `draw_cracks`, `front_crescent`, `DustRingOpts`, `dust_ring`, `rock_shape`, `rock`, `RockExtra`, `bits_update` [impacts/_lib.rs:SOOT]
- `impacts/blunt-hit` — "Blunt hit": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [impacts/blunt-hit.rs:EFFECT]
- `impacts/bullet-impact` — "Bullet impact": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [impacts/bullet-impact.rs:EFFECT]
- `impacts/crit-hit` — "Critical hit": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [impacts/crit-hit.rs:EFFECT]
- `impacts/ground-slam` — "Ground slam": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [impacts/ground-slam.rs:EFFECT]
- `impacts/heavy-landing` — "Heavy landing": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `act`, `create` [impacts/heavy-landing.rs:EFFECT]
- `impacts/hit-flash` — "Hit flash": `pub static EFFECT: Effect` (loop=false, layers=Meta::DEFAULT); pub fns `act`, `create` [impacts/hit-flash.rs:EFFECT]
- `impacts/hit-spark` — "Hit spark": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [impacts/hit-spark.rs:EFFECT]
- `impacts/impact-frame` — "Impact frame": `pub static EFFECT: Effect` (loop=false, layers=[Base]); pub fns `create` [impacts/impact-frame.rs:EFFECT]
- `impacts/parry` — "Parry": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [impacts/parry.rs:EFFECT]
- `impacts/ricochet` — "Ricochet": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [impacts/ricochet.rs:EFFECT]
- `impacts/shield-block` — "Shield block": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `act`, `create` [impacts/shield-block.rs:EFFECT]

## Invariants
- Every effect file exports `pub static EFFECT: Effect` whose hooks (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are wired to the module's pub fns [src/core/fx.rs:Effect]
- Effects are registered only through the generated `src/fx/index.rs` (file mounted via `#[path]`, `_lib.rs` as `lib_`); do not hand-edit it — run `pixelfx index` after adding/renaming a file [src/fx/index.rs:REGISTRY]
- `meta.layers` must list exactly the layers an effect draws on, in layer order; `pixelfx check` rejects unlisted/unordered layers [src/core/fx.rs:Meta::layers]
- Files without explicit `layers` use `..Meta::DEFAULT`: `hit-flash.rs` [src/core/fx.rs:Meta::DEFAULT]

## Side Effects
- None beyond drawing into the caller-supplied `&mut Painter` / sim state; no file, network, or global-state access in this directory [grep: no std::fs/println/static mut/Mutex/unsafe in src/fx/impacts]

## Verification
- Run: `cargo test`
