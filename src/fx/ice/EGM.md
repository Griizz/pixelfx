# fx/ice

## Overview
Ice/frost effects (freeze, frost nova, ice shatter/spikes/lance, icicle fall, ...) plus shared polygon-pane/fracture/snowflake helpers. Each `*.rs` file is one effect (id `ice/<file-stem>`) registered in `src/fx/index.rs`; `_lib.rs` holds helpers shared within the category.

## Interface
- `_lib.rs` (mounted as `ice::lib_`): shared helpers `in_poly`, `Centroid`, `centroid`, `split_poly`, `ice_of`, `glass_poly`, `Pane`, `Panes`, `PaneEv`, `BladeOpts`, `blade`, `FlakeDesign`, `flake_design`, `FlakeOpts`, `snowflake`, `end_by`, `FracOpts`, `fractures`, `DrawFracOpts`, `draw_fractures` [ice/_lib.rs:in_poly]
- `ice/blizzard-vortex` — "Blizzard vortex": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Front, Light]); pub fns `draw_back`, `draw` [ice/blizzard-vortex.rs:EFFECT]
- `ice/freeze` — "Freeze": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `act`, `create` [ice/freeze.rs:EFFECT]
- `ice/frost-breath` — "Frost breath": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw_back`, `draw` [ice/frost-breath.rs:EFFECT]
- `ice/frost-nova` — "Frost nova": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `act`, `create` [ice/frost-nova.rs:EFFECT]
- `ice/ice-crystal` — "Ice crystal": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Light]); pub fns `draw_back`, `draw` [ice/ice-crystal.rs:EFFECT]
- `ice/ice-lance` — "Ice lance": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [ice/ice-lance.rs:EFFECT]
- `ice/ice-shatter` — "Ice shatter": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [ice/ice-shatter.rs:EFFECT]
- `ice/ice-spikes` — "Ice spikes": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [ice/ice-spikes.rs:EFFECT]
- `ice/icicle-fall` — "Icicle fall": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [ice/icicle-fall.rs:EFFECT]
- `ice/snowflake-burst` — "Snowflake burst": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Light]); pub fns `create` [ice/snowflake-burst.rs:EFFECT]

## Invariants
- Every effect file exports `pub static EFFECT: Effect` whose hooks (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are wired to the module's pub fns [src/core/fx.rs:Effect]
- Effects are registered only through the generated `src/fx/index.rs` (file mounted via `#[path]`, `_lib.rs` as `lib_`); do not hand-edit it — run `pixelfx index` after adding/renaming a file [src/fx/index.rs:REGISTRY]
- `meta.layers` must list exactly the layers an effect draws on, in layer order; `pixelfx check` rejects unlisted/unordered layers [src/core/fx.rs:Meta::layers]

## Side Effects
- None beyond drawing into the caller-supplied `&mut Painter` / sim state; no file, network, or global-state access in this directory [grep: no std::fs/println/static mut/Mutex/unsafe in src/fx/ice]

## Verification
- Run: `cargo test`
