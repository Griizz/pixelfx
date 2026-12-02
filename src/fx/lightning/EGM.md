# src/fx/lightning

## Overview
Electric effects: bolts, arcs, plasma, storms. Shared bolt inking and trajectories live in `_lib.js`.

## Interface
Effect modules (registered by id `lightning/<file>` in `src/fx/index.js`):

| Module | `meta.name` | Exports | `meta.size` | Duration | Options besides `seed` (defaults) |
|---|---|---|---|---|---|
| `ball-lightning.js` | Ball lightning | `meta`, `draw` | [136, 104] | 4s loop | palette, sparks |
| `chain-lightning.js` | Chain lightning | `meta`, `act`, `create` | [248, 104] | 1.8s one-shot · actor | palette, sparks |
| `charge-up.js` | Charge up | `meta`, `act`, `create` | [272, 184] | 2.7s one-shot · actor | palette, sparks, charge=1.6 |
| `electrified.js` | Electrified | `meta`, `act`, `drawBack`, `draw` | [108, 92] | 2s loop · actor | palette, sparks |
| `lightning-strike.js` | Lightning strike | `meta`, `create` | [240, 264] | 3s one-shot | palette, sparks |
| `plasma-ball.js` | Plasma ball | `meta`, `draw` | [112, 104] | 3s loop | palette, tendrils=9 |
| `spark-arc.js` | Spark arc | `meta`, `draw` | [124, 120] | 2s loop | palette, sparks |
| `storm-cloud.js` | Storm cloud | `meta`, `draw` | [168, 176] | 3s loop | palette, sparks, cloud, rain |
| `tesla-coil.js` | Tesla coil | `meta`, `draw` | [224, 136] | 2.4s loop | palette, sparks, copper, steel |
| `thunderclap.js` | Thunderclap | `meta`, `act`, `create` | [288, 156] | 1.9s one-shot · actor | palette, sparks, reach=104 |
| `zap-hit.js` | Zap hit | `meta`, `create` | [144, 112] | 0.9s one-shot | palette |

`_lib.js` helpers (internal; not an effect):

- `VOLT` (8-step blue ramp), `PLASMA` (4-step spark ramp), `SOOT`, `SOOT2` [src/fx/lightning/_lib.js:VOLT]
- `zigzag(R, x0,y0,x1,y1, jag, forks, w, depth)` forking bolt that thins as it splits; `bowed(...)` bowed arc; `bend(b, fn)` displace a bolt [src/fx/lightning/_lib.js:zigzag]
- `stroke(p, b, k, C, s, o)` ink a bolt (halo, body, core, light); `crackle(p, b, k, C, glowK, a)` thin crackle; `trace(p, pts, c, a, from, to)` [src/fx/lightning/_lib.js:stroke]
- `scorch(p, cx, cy, rx, T0, fade, ry)` and `heat(T)` (fire-ramp color by temperature, 0 below 0.06) [src/fx/lightning/_lib.js:scorch], [src/fx/lightning/_lib.js:heat]
- `flight(x, y, vx, vy, age, {g, drag, floor, bounce})` closed-form trajectory for loops; `spark(...)`, `puff(...)` [src/fx/lightning/_lib.js:flight]
- `frameRng(seed, f, salt)` per-frame RNG; re-exports `rand, rng, hash, Rng, clamp` [src/fx/lightning/_lib.js:frameRng]

## Invariants
- Each effect module exports `meta` (`name`, `desc`, `tags`, `size`, `origin`, `fps: 30`, `bg`, `duration`, `loop`, `options` incl. default `seed`) [src/fx/lightning/*.js:meta]. It renders through either stateless `draw(p, t, o)`/`drawBack(p, t, o)` or a stateful `create(o)` instance; `createFx` uses whichever exists, clamps/loops `t` to `meta.duration`, and substeps `update` at ≥120 Hz [src/core/fx.js:createFx].
- Randomness is seeded only: effects derive it from `o.seed` via `Rng`/`rng`/`rand` (hash-based) [src/core/math.js:rand], [src/core/math.js:rng]; no file in `lightning/` calls `Math.random` or `Date.now`.
- Ramp options of a different length than the default are resampled to the default length before the effect sees them [src/core/fx.js:resolveOptions].
- Modules with `meta.actor` export `act` (stand-in character choreography consumed by [src/core/act.js]) and receive a stock actor in `opts.actor` [src/core/fx.js:resolveOptions].
- Loop effects (`ball-lightning`, `plasma-ball`, `spark-arc`, `storm-cloud`, `tesla-coil`, `electrified`) reseed per animation frame with `rng(o.seed, salt, f)`, so a loop is a function of `t` alone [src/fx/lightning/ball-lightning.js:draw], [src/fx/lightning/storm-cloud.js:draw].

## Side Effects
- Drawing writes only into the caller's frame via the painter `p` (`color`/`light` buffers) [src/core/fx.js:painterFor]; `create(o)` instances mutate only their own particle/light state.
- No I/O, network, globals or timers.

## Verification
- Run: `npm run check`
