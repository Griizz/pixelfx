# src/fx/scifi

## Overview
Sci-fi props, beams, shields and teleports. `_lib.js` provides seamless loop particles (`Ghosts`), looped flashes and arc strokes.

## Interface
Effect modules (registered by id `scifi/<file>` in `src/fx/index.js`):

| Module | `meta.name` | Exports | `meta.size` | Duration | Options besides `seed` (defaults) |
|---|---|---|---|---|---|
| `emp-blast.js` | EMP blast | `meta`, `create` | [152, 116] | 3.2s one-shot | palette, fringe, radius=56 |
| `energy-core.js` | Energy core | `meta`, `drawBack`, `draw` | [112, 100] | 2.4s loop | palette, metal |
| `force-field.js` | Force field | `meta`, `act`, `drawBack`, `draw` | [184, 104] | 2.4s loop · actor | palette, sparks, radius=44 |
| `glitch.js` | Glitch | `meta`, `act`, `actorAlpha`, `draw` | [88, 64] | 2.4s loop · actor | palette |
| `hologram.js` | Hologram | `meta`, `draw` | [112, 104] | 4s loop | palette, metal, split |
| `jetpack.js` | Jetpack | `meta`, `draw` | [96, 116] | 2s loop | palette, metal, length=26 |
| `laser-grid.js` | Laser grid | `meta`, `draw` | [128, 84] | 3s loop | palette, metal |
| `scanner.js` | Scanner | `meta`, `act`, `draw` | [112, 78] | 3.2s loop · actor | palette |
| `teleporter-pad.js` | Teleporter pad | `meta`, `drawBack`, `draw` | [96, 104] | 2.4s loop | palette, metal |
| `tractor-beam.js` | Tractor beam | `meta`, `drawBack`, `draw` | [120, 132] | 3s loop | palette, hull, stone |
| `warp-in.js` | Warp in | `meta`, `act`, `actorAlpha`, `create` | [192, 168] | 3s one-shot · actor | palette, width=15 |
| `warp-out.js` | Warp out | `meta`, `act`, `actorAlpha`, `create` | [128, 168] | 2.6s one-shot · actor | palette |

`_lib.js` helpers (internal; not an effect):

- `class Ghosts(period, opts)` loop particles recomputed from birth each frame; `at(t)` returns a `Particles` of everything alive at `t` [src/fx/scifi/_lib.js:Ghosts]
- `flash(p, t, t0, x, y, r, c, k, life)` looped light flare; `since(t, t0, D)` time since `t0` modulo `D` [src/fx/scifi/_lib.js:since]
- `strokeArc(p, pts, C, k, w)` electric arc stroke [src/fx/scifi/_lib.js:strokeArc]

## Invariants
- Each effect module exports `meta` (`name`, `desc`, `tags`, `size`, `origin`, `fps: 30`, `bg`, `duration`, `loop`, `options` incl. default `seed`) [src/fx/scifi/*.js:meta]. It renders through either stateless `draw(p, t, o)`/`drawBack(p, t, o)` or a stateful `create(o)` instance; `createFx` uses whichever exists, clamps/loops `t` to `meta.duration`, and substeps `update` at ≥120 Hz [src/core/fx.js:createFx].
- Randomness is seeded only: effects derive it from `o.seed` via `Rng`/`rng`/`rand` (hash-based) [src/core/math.js:rand], [src/core/math.js:rng]; no file in `scifi/` calls `Math.random` or `Date.now`.
- Ramp options of a different length than the default are resampled to the default length before the effect sees them [src/core/fx.js:resolveOptions].
- Modules with `meta.actor` export `act` (stand-in character choreography consumed by [src/core/act.js]) and receive a stock actor in `opts.actor` [src/core/fx.js:resolveOptions].
- `Ghosts` makes loops a function of `t` alone: particles born late in the period carry into the next, so there is no seam [src/fx/scifi/_lib.js:Ghosts].
- `glitch`, `warp-in`, `warp-out` export `actorAlpha(t)` controlling stand-in visibility (`glitch` → always 0) [src/fx/scifi/glitch.js:actorAlpha], [src/core/actor.js:actorAlphaOf].

## Side Effects
- Drawing writes only into the caller's frame via the painter `p` (`color`/`light` buffers) [src/core/fx.js:painterFor]; `create(o)` instances mutate only their own particle/light state.
- No I/O, network, globals or timers.

## Verification
- Run: `npm run check`
