# fx/arcane

## Overview
Arcane/magic spell effects (beams, missiles, orbs, blinks, portals, rune circles, time stop) plus shared arc/glyph/mote helpers. Each `*.rs` file is one effect (id `arcane/<file-stem>`) registered in `src/fx/index.rs`; `_lib.rs` holds helpers shared within the category.

## Interface
- `_lib.rs` (mounted as `arcane::lib_`): shared helpers `bayer`, `tone`, `mote`, `streak`, `ArcPath`, `ArcOpts`, `arc`, `ArcCols`, `draw_arc`, `floor_ring`, `GLYPHS`, `glyph`, `SIGILS`, `sigil`, `shades`, `squeezed` [arcane/_lib.rs:bayer]
- `arcane/arcane-beam` — "Arcane beam": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `act`, `draw` [arcane/arcane-beam.rs:EFFECT]
- `arcane/arcane-missiles` — "Arcane missiles": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `act`, `create` [arcane/arcane-missiles.rs:EFFECT]
- `arcane/arcane-orb` — "Arcane orb": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Light]); pub fns `draw_back`, `draw` [arcane/arcane-orb.rs:EFFECT]
- `arcane/blink-in` — "Blink in": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `act`, `actor_alpha`, `create` [arcane/blink-in.rs:EFFECT]
- `arcane/blink-out` — "Blink out": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `act`, `actor_alpha`, `create` [arcane/blink-out.rs:EFFECT]
- `arcane/magic-circle-cast` — "Magic circle cast": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [arcane/magic-circle-cast.rs:EFFECT]
- `arcane/mana-burst` — "Mana burst": `pub static EFFECT: Effect` (loop=false, layers=[Base, Front, Light]); pub fns `create` [arcane/mana-burst.rs:EFFECT]
- `arcane/portal` — "Portal": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Light]); pub fns `draw_back`, `draw` [arcane/portal.rs:EFFECT]
- `arcane/rune-circle` — "Rune circle": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Light]); pub fns `draw_back`, `draw` [arcane/rune-circle.rs:EFFECT]
- `arcane/spell-charge` — "Spell charge": `pub static EFFECT: Effect` (loop=true, layers=Meta::DEFAULT); pub fns `act`, `draw` [arcane/spell-charge.rs:EFFECT]
- `arcane/star-fall` — "Star fall": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [arcane/star-fall.rs:EFFECT]
- `arcane/time-stop` — "Time stop": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [arcane/time-stop.rs:EFFECT]

## Invariants
- Every effect file exports `pub static EFFECT: Effect` whose hooks (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are wired to the module's pub fns [src/core/fx.rs:Effect]
- Effects are registered only through the generated `src/fx/index.rs` (file mounted via `#[path]`, `_lib.rs` as `lib_`); do not hand-edit it — run `pixelfx index` after adding/renaming a file [src/fx/index.rs:REGISTRY]
- `meta.layers` must list exactly the layers an effect draws on, in layer order; `pixelfx check` rejects unlisted/unordered layers [src/core/fx.rs:Meta::layers]
- Files without explicit `layers` use `..Meta::DEFAULT`: `spell-charge.rs` [src/core/fx.rs:Meta::DEFAULT]

## Side Effects
- None beyond drawing into the caller-supplied `&mut Painter` / sim state; no file, network, or global-state access in this directory [grep: no std::fs/println/static mut/Mutex/unsafe in src/fx/arcane]

## Verification
- Run: `cargo test`
