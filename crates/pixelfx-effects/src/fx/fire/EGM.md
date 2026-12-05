# fx/fire

## Overview
Fire effects (torch, campfire, candle, fireball, flamethrower, meteor, fire tornado, ...) plus shared flame/noise/burn helpers. Each `*.rs` file is one effect (id `fire/<file-stem>`) registered in `src/fx/index.rs`; `_lib.rs` holds helpers shared within the category.

## Interface
- `_lib.rs` (mounted as `fire::lib_`): shared helpers `pnoise`, `NoiseFor`, `noise_for`, `looped`, `flicker`, `hot_first`, `Layers`, `LAYERS`, `BIG_LAYERS`, `BACK_LAYERS`, `flame_tongue`, `flame_blade`, `solid`, `soft`, `fire_puff`, `lick`, `smoke_puff`, `ember`, `spark`, `drift`, `spark_at`, `floor_light`, `sim_draw`, `BurnOpts`, `TongueDef`, `Burn`, `burn` [fire/_lib.rs:pnoise]
- `fire/brazier` — "Brazier": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [fire/brazier.rs:EFFECT]
- `fire/campfire` — "Campfire": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [fire/campfire.rs:EFFECT]
- `fire/candle` — "Candle": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [fire/candle.rs:EFFECT]
- `fire/fire-breath` — "Fire breath": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [fire/fire-breath.rs:EFFECT]
- `fire/fire-ring` — "Fire ring": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `act`, `create` [fire/fire-ring.rs:EFFECT]
- `fire/fire-tornado` — "Fire tornado": `pub static EFFECT: Effect` (loop=true, layers=[Back, Base, Front, Light]); pub fns `draw` [fire/fire-tornado.rs:EFFECT]
- `fire/fireball` — "Fireball": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [fire/fireball.rs:EFFECT]
- `fire/flame-pillar` — "Flame pillar": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [fire/flame-pillar.rs:EFFECT]
- `fire/flamethrower` — "Flamethrower": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [fire/flamethrower.rs:EFFECT]
- `fire/meteor` — "Meteor": `pub static EFFECT: Effect` (loop=false, layers=[Back, Base, Front, Light]); pub fns `create` [fire/meteor.rs:EFFECT]
- `fire/spirit-flame` — "Spirit flame": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [fire/spirit-flame.rs:EFFECT]
- `fire/torch` — "Torch": `pub static EFFECT: Effect` (loop=true, layers=[Base, Front, Light]); pub fns `draw` [fire/torch.rs:EFFECT]

## Invariants
- Every effect file exports `pub static EFFECT: Effect` whose hooks (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are wired to the module's pub fns [src/core/fx.rs:Effect]
- Effects are registered only through the generated `src/fx/index.rs` (file mounted via `#[path]`, `_lib.rs` as `lib_`); do not hand-edit it — run `pixelfx index` after adding/renaming a file [src/fx/index.rs:REGISTRY]
- `meta.layers` must list exactly the layers an effect draws on, in layer order; `pixelfx check` rejects unlisted/unordered layers [src/core/fx.rs:Meta::layers]

## Side Effects
- Effects draw only into the caller-supplied `&mut Painter` and their own sim state. There is no file or network access [src/core/fx.rs:Effect]
- `_lib.rs` holds a lazily initialised colour static, computed once per process [_lib.rs:SMOKE1]

## Verification
- Run: `cargo test`
