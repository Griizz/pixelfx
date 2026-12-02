# src/fx/moves

## Overview
Full character moves: each module choreographs the stand-in actor (`act`) and sequences effects from other categories (projectiles, impacts, melee, fire, ice, arcane, holy, nature, explosions, lightning) with `chain`.

## Interface
Effect modules (registered by id `moves/<file>` in `src/fx/index.js`):

| Module | `meta.name` | Exports | `meta.size` | Duration | Composes (via `chain`) |
|---|---|---|---|---|---|
| `arrow-shot.js` | Arrow shot | `meta`, `act`, `create` | [300, 74] | 1.9s one-shot · actor | `projectiles/arrow`, `impacts/hit-spark` |
| `dash-strike.js` | Dash strike | `meta`, `act`, `create` | [372, 156] | 2.3s one-shot · actor | `melee/sword-slash`, `impacts/crit-hit` |
| `earth-stomp.js` | Earth stomp | `meta`, `act`, `create` | [290, 142] | `STOMP + 3.4`s one-shot · actor | `nature/earth-spike` |
| `fireball-throw.js` | Fireball throw | `meta`, `act`, `create` | [356, 244] | `HIT + 5.4`s one-shot · actor | `arcane/spell-charge`, `fire/fireball`, `explosions/small-explosion` |
| `ground-pound.js` | Ground pound | `meta`, `act`, `create` | [304, 204] | `LAND + 3.2`s one-shot · actor | `impacts/ground-slam` |
| `holy-smite.js` | Holy smite | `meta`, `act`, `create` | [252, 182] | 2.8s one-shot · actor | `holy/smite` |
| `ice-lance-throw.js` | Ice lance throw | `meta`, `act`, `create` | [310, 136] | `HIT + 3.2`s one-shot · actor | `arcane/spell-charge`, `ice/ice-lance`, `ice/snowflake-burst` |
| `lightning-call.js` | Lightning call | `meta`, `act`, `create` | [290, 266] | 3s one-shot · actor | `lightning/lightning-strike` |
| `meteor-call.js` | Meteor call | `meta`, `act`, `create` | [380, 240] | `HIT - 0.62 + 5`s one-shot · actor | `arcane/magic-circle-cast`, `fire/meteor` |
| `pistol-shots.js` | Pistol shots | `meta`, `act`, `create` | [378, 76] | 2.6s one-shot · actor | `projectiles/muzzle-pistol`, `projectiles/bullet-tracer`, `impacts/hit-spark` |
| `rocket-launcher.js` | Rocket launcher | `meta`, `act`, `create` | [480, 244] | `HIT + 5.4`s one-shot · actor | `projectiles/muzzle-shotgun`, `projectiles/rocket`, `explosions/small-explosion` |
| `sword-combo.js` | Sword combo | `meta`, `act`, `create` | [264, 150] | `FINISH + 1.6`s one-shot · actor | `melee/sword-slash`, `melee/double-slash`, `melee/heavy-cleave` |

## Invariants
- Each effect module exports `meta` (`name`, `desc`, `tags`, `size`, `origin`, `fps: 30`, `bg`, `duration`, `loop`, `options` incl. default `seed`) [src/fx/moves/*.js:meta]. It renders through either stateless `draw(p, t, o)`/`drawBack(p, t, o)` or a stateful `create(o)` instance; `createFx` uses whichever exists, clamps/loops `t` to `meta.duration`, and substeps `update` at ≥120 Hz [src/core/fx.js:createFx].
- Randomness is seeded only: effects derive it from `o.seed` via `Rng`/`rng`/`rand` (hash-based) [src/core/math.js:rand], [src/core/math.js:rng]; no file in `moves/` calls `Math.random` or `Date.now`.
- Modules with `meta.actor` export `act` (stand-in character choreography consumed by [src/core/act.js]) and receive a stock actor in `opts.actor` [src/core/fx.js:resolveOptions].
- Moves are compositions: `create = chain([...cues])` over effects from other categories; cue i gets `seed = (o.seed ?? 1) + i` and position relative to the move's origin [src/core/chain.js:chain]. Only option is `seed` [src/fx/moves/*.js:meta].
- There is no `_lib.js`; changing an imported effect's timing/size changes the move.

## Side Effects
- Drawing writes only into the caller's frame via the painter `p` (`color`/`light` buffers) [src/core/fx.js:painterFor]; `create(o)` instances mutate only their own particle/light state.
- No I/O, network, globals or timers.

## Verification
- Run: `npm run check`
