# src/fx/pickups

## Overview
Collectible item loops (coins, gems, hearts, keys, potions) and reward one-shots. `_lib.js` builds outlined sprites in a scratch layer, plus shadows, glints and gem/coin renderers.

## Interface
Effect modules (registered by id `pickups/<file>` in `src/fx/index.js`):

| Module | `meta.name` | Exports | `meta.size` | Duration | Options besides `seed` (defaults) |
|---|---|---|---|---|---|
| `chest-open.js` | Chest open | `meta`, `create` | [176, 112] | 4.6s one-shot | palette, wood, coins=12 |
| `coin-spin.js` | Coin spin | `meta`, `drawBack`, `draw` | [56, 56] | 1.6s loop | palette |
| `collect-burst.js` | Collect burst | `meta`, `create` | [112, 108] | 1.35s one-shot | palette |
| `crystal-shard.js` | Crystal shard | `meta`, `drawBack`, `draw` | [64, 76] | 3.2s loop | palette |
| `gem-spin.js` | Gem spin | `meta`, `drawBack`, `draw` | [64, 64] | 2.4s loop | palette |
| `heart-pickup.js` | Heart pickup | `meta`, `drawBack`, `draw` | [56, 60] | 1.2s loop | palette |
| `key-glint.js` | Key glint | `meta`, `drawBack`, `draw` | [72, 60] | 2s loop | palette |
| `loot-beam.js` | Loot beam | `meta`, `drawBack`, `draw` | [96, 176] | 2.4s loop | palette |
| `potion.js` | Potion | `meta`, `drawBack`, `draw` | [56, 72] | 2.4s loop | palette |
| `power-star.js` | Power star | `meta`, `drawBack`, `draw` | [88, 84] | 1.6s loop | palette |
| `xp-orb.js` | XP orb | `meta`, `drawBack`, `draw` | [72, 56] | 1.8s loop | palette |

`_lib.js` helpers (internal; not an effect):

- `fit(palette, n=8)` palette as ≥n steps without blending (short ramps stretched, a 7-step ramp repeats its brightest) [src/fx/pickups/_lib.js:fit]
- `class Layer` scratch frame for building outlined sprites [src/fx/pickups/_lib.js:Layer]
- `shadow`, `blobShadow`, `pool` floor shading; `twinkle`, `glint` sparkles; `bob(ph, amp, n, off)` [src/fx/pickups/_lib.js:blobShadow], [src/fx/pickups/_lib.js:bob]
- `pillow(L, x0,y0,x1,y1, sdf, color, {bevel, light, clip})` + `heartSdf(...)` bevelled SDF shapes [src/fx/pickups/_lib.js:pillow]
- `coin`, `coin3d`, `gemlet`, `brilliant({...})`, `prism({...})`, `drawGem(L, p, g, x, y, spin, C, {...})` coin/gem renderers [src/fx/pickups/_lib.js:drawGem]

## Invariants
- Each effect module exports `meta` (`name`, `desc`, `tags`, `size`, `origin`, `fps: 30`, `bg`, `duration`, `loop`, `options` incl. default `seed`) [src/fx/pickups/*.js:meta]. It renders through either stateless `draw(p, t, o)`/`drawBack(p, t, o)` or a stateful `create(o)` instance; `createFx` uses whichever exists, clamps/loops `t` to `meta.duration`, and substeps `update` at ≥120 Hz [src/core/fx.js:createFx].
- Randomness is seeded only: effects derive it from `o.seed` via `Rng`/`rng`/`rand` (hash-based) [src/core/math.js:rand], [src/core/math.js:rng]; no file in `pickups/` calls `Math.random` or `Date.now`.
- Ramp options of a different length than the default are resampled to the default length before the effect sees them [src/core/fx.js:resolveOptions].
- Modules with `meta.actor` export `act` (stand-in character choreography consumed by [src/core/act.js]) and receive a stock actor in `opts.actor` [src/core/fx.js:resolveOptions].

## Side Effects
- Drawing writes only into the caller's frame via the painter `p` (`color`/`light` buffers) [src/core/fx.js:painterFor]; `create(o)` instances mutate only their own particle/light state.
- `Layer` allocates its own scratch frame via `createFrame` [src/fx/pickups/_lib.js:Layer].
- No I/O, network, globals or timers.

## Verification
- Run: `npm run check`
