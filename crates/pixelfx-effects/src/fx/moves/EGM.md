# moves

## Overview
Composite character moves that chain effects from other categories (melee, projectiles, fire, ice, lightning, …) with an actor `Act`. `_lib.rs` holds `cue_reach`, the reach of a cue's child (mirrored when the cue is flipped). Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- `arrow-shot.rs` "Arrow shot": `EFFECT` + `act`, `create`; reuses `crate::fx::impacts::hit_spark as spark`, `crate::fx::projectiles::arrow` [arrow-shot.rs:EFFECT]
- `dash-strike.rs` "Dash strike": `EFFECT` + `act`, `create`; reuses `crate::fx::impacts::crit_hit as crit`, `crate::fx::melee::sword_slash as slash` [dash-strike.rs:EFFECT]
- `earth-stomp.rs` "Earth stomp": `EFFECT` + `act`, `create`; reuses `crate::fx::nature::earth_spike as spike` [earth-stomp.rs:EFFECT]
- `fireball-throw.rs` "Fireball throw": `EFFECT` + `act`, `create`; reuses `crate::fx::arcane::spell_charge as charge`, `crate::fx::explosions::small_explosion as blast`, `crate::fx::fire::fireball` [fireball-throw.rs:EFFECT]
- `ground-pound.rs` "Ground pound": `EFFECT` + `act`, `create`; reuses `crate::fx::impacts::ground_slam as slam` [ground-pound.rs:EFFECT]
- `holy-smite.rs` "Holy smite": `EFFECT` + `act`, `create`; reuses `crate::fx::holy::smite` [holy-smite.rs:EFFECT]
- `ice-lance-throw.rs` "Ice lance throw": `EFFECT` + `act`, `create`; reuses `crate::fx::arcane::spell_charge as charge`, `crate::fx::ice::{ice_lance as lance, snowflake_burst as burst}` [ice-lance-throw.rs:EFFECT]
- `lightning-call.rs` "Lightning call": `EFFECT` + `act`, `create`; reuses `crate::fx::lightning::lightning_strike as strike` [lightning-call.rs:EFFECT]
- `meteor-call.rs` "Meteor call": `EFFECT` + `act`, `create`; reuses `crate::fx::arcane::magic_circle_cast as circle`, `crate::fx::fire::meteor` [meteor-call.rs:EFFECT]
- `pistol-shots.rs` "Pistol shots": `EFFECT` + `act`, `create`; reuses `crate::fx::impacts::hit_spark`, `crate::fx::projectiles::{bullet_tracer as tracer, muzzle_pistol as muzzle}` [pistol-shots.rs:EFFECT]
- `rocket-launcher.rs` "Rocket launcher": `EFFECT` + `act`, `create`; reuses `crate::fx::explosions::small_explosion as blast`, `crate::fx::projectiles::{muzzle_shotgun as muzzle, rocket}` [rocket-launcher.rs:EFFECT]
- `sword-combo.rs` "Sword combo": `EFFECT` + `act`, `create`; reuses `crate::fx::melee::{double_slash as double, heavy_cleave as cleave, sword_slash as slash}` [sword-combo.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); pixel output is checked by core unit tests, a golden reference set and `pixelfx review` against a git revision [src/core/render.rs:RenderOpts]

## Side Effects
- None

## Verification
- Run: `cargo test`
