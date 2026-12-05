# fx/critters

## Overview
Looping animated creature sprites (bat, bird, slime, ghost, wisp, ...) plus shared motion/sprite-grid/swarm helpers. Each `*.rs` file is one effect (id `critters/<file-stem>`) registered in `src/fx/index.rs`; `_lib.rs` holds helpers shared within the category.

## Interface
- `_lib.rs` (mounted as `critters::lib_`): shared helpers `shift`, `curve`, `lnoise`, `spring`, `Toss`, `toss`, `GOut`, `GridSpriteOpts`, `Grid`, `Swarm`, `tongue`, `fire_puff`, `bubble`, `shadow`, `Bounce`, `bounce` [critters/_lib.rs:shift]
- `critters/bat` — "Bat": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [critters/bat.rs:EFFECT]
- `critters/bird` — "Bird": `pub static EFFECT: Effect` (loop=true, layers=Meta::DEFAULT); pub fns `draw` [critters/bird.rs:EFFECT]
- `critters/butterfly` — "Butterfly": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [critters/butterfly.rs:EFFECT]
- `critters/eyeball` — "Eyeball": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Light]); pub fns `draw`, `draw_back` [critters/eyeball.rs:EFFECT]
- `critters/fish-school` — "Fish school": `pub static EFFECT: Effect` (loop=true, layers=Meta::DEFAULT); pub fns `draw` [critters/fish-school.rs:EFFECT]
- `critters/flying-skull` — "Flying skull": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Front, Light]); pub fns `draw`, `draw_back` [critters/flying-skull.rs:EFFECT]
- `critters/frog` — "Frog": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Front, Light]); pub fns `draw`, `draw_back` [critters/frog.rs:EFFECT]
- `critters/ghost` — "Ghost": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Front, Light]); pub fns `draw`, `draw_back` [critters/ghost.rs:EFFECT]
- `critters/jellyfish` — "Jellyfish": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [critters/jellyfish.rs:EFFECT]
- `critters/slime` — "Slime": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Front, Light]); pub fns `draw`, `draw_back` [critters/slime.rs:EFFECT]
- `critters/snake` — "Snake": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Front, Light]); pub fns `draw`, `draw_back` [critters/snake.rs:EFFECT]
- `critters/wisp` — "Wisp": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Light]); pub fns `draw`, `draw_back` [critters/wisp.rs:EFFECT]

## Invariants
- Every effect file exports `pub static EFFECT: Effect` whose hooks (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are wired to the module's pub fns [src/core/fx.rs:Effect]
- Effects are registered only through the generated `src/fx/index.rs` (file mounted via `#[path]`, `_lib.rs` as `lib_`); do not hand-edit it — run `pixelfx index` after adding/renaming a file [src/fx/index.rs:REGISTRY]
- `meta.layers` must list exactly the layers an effect draws on, in layer order; `pixelfx check` rejects unlisted/unordered layers [src/core/fx.rs:Meta::layers]
- Files without explicit `layers` use `..Meta::DEFAULT`: `bird.rs`, `fish-school.rs` [src/core/fx.rs:Meta::DEFAULT]

## Side Effects
- None beyond drawing into the caller-supplied `&mut Painter` / sim state; no file, network, or global-state access in this directory [grep: no std::fs/println/static mut/Mutex/unsafe in src/fx/critters]

## Verification
- Run: `cargo test`
