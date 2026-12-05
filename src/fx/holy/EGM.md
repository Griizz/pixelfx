# fx/holy

## Overview
Holy/light effects (heal, blessing, halo, divine shield, smite, resurrection, ...) plus shared feather/shape/recolor helpers. Each `*.rs` file is one effect (id `holy/<file-stem>`) registered in `src/fx/index.rs`; `_lib.rs` holds helpers shared within the category.

## Interface
- `_lib.rs` (mounted as `holy::lib_`): shared helpers `GOLD`, `GREEN`, `ASH`, `Shape`, `shape_of`, `recolor`, `tone_of`, `oval`, `FAR`, `NEAR`, `feather`, `Feather`, `FeatherAdd`, `Feathers`, `plus` [holy/_lib.rs:GOLD]
- `holy/blessing` — "Blessing": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Front, Light]); pub fns `act`, `draw_back`, `draw` [holy/blessing.rs:EFFECT]
- `holy/divine-shield` — "Divine shield": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Light]); pub fns `act`, `draw_back`, `draw` [holy/divine-shield.rs:EFFECT]
- `holy/feather-burst` — "Feather burst": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [holy/feather-burst.rs:EFFECT]
- `holy/halo` — "Halo": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Front, Light]); pub fns `act`, `draw` [holy/halo.rs:EFFECT]
- `holy/heal-aoe` — "Healing ring": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Light]); pub fns `create` [holy/heal-aoe.rs:EFFECT]
- `holy/heal` — "Heal": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Light]); pub fns `act`, `create` [holy/heal.rs:EFFECT]
- `holy/holy-pillar` — "Holy pillar": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [holy/holy-pillar.rs:EFFECT]
- `holy/resurrection` — "Resurrection": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `act`, `create` [holy/resurrection.rs:EFFECT]
- `holy/smite` — "Smite": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [holy/smite.rs:EFFECT]
- `holy/sunburst` — "Sunburst": `pub static EFFECT: Effect` (loop=true, layers=Meta::DEFAULT); pub fns `draw` [holy/sunburst.rs:EFFECT]

## Invariants
- Every effect file exports `pub static EFFECT: Effect` whose hooks (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are wired to the module's pub fns [src/core/fx.rs:Effect]
- Effects are registered only through the generated `src/fx/index.rs` (file mounted via `#[path]`, `_lib.rs` as `lib_`); do not hand-edit it — run `pixelfx index` after adding/renaming a file [src/fx/index.rs:REGISTRY]
- `meta.layers` must list exactly the layers an effect draws on, in layer order; `pixelfx check` rejects unlisted/unordered layers [src/core/fx.rs:Meta::layers]
- Files without explicit `layers` use `..Meta::DEFAULT`: `sunburst.rs` [src/core/fx.rs:Meta::DEFAULT]

## Side Effects
- None beyond drawing into the caller-supplied `&mut Painter` / sim state; no file, network, or global-state access in this directory [grep: no std::fs/println/static mut/Mutex/unsafe in src/fx/holy]

## Verification
- Run: `cargo test`
