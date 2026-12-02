# src/fx/nature

## Overview
Earth, plant, wind and poison effects. `_lib.js` provides stones, spikes, leaves, droplets and gas.

## Interface
Effect modules (registered by id `nature/<file>` in `src/fx/index.js`):

| Module | `meta.name` | Exports | `meta.size` | Duration | Options besides `seed` (defaults) |
|---|---|---|---|---|---|
| `acid-splash.js` | Acid splash | `meta`, `create` | [184, 116] | 2.8s one-shot | palette |
| `boulder.js` | Boulder | `meta`, `create` | [264, 120] | 2.3s one-shot | palette, sparks, size=11 |
| `earth-spike.js` | Earth spike | `meta`, `create` | [272, 150] | 3.4s one-shot | palette, glow, height=62 |
| `healing-bloom.js` | Healing bloom | `meta`, `create` | [124, 120] | 3.3s one-shot | palette, petal, heart |
| `leaf-storm.js` | Leaf storm | `meta`, `act`, `drawBack`, `draw` | [112, 104] | 2.4s loop · actor | palette, leaves |
| `poison-cloud.js` | Poison cloud | `meta`, `drawBack`, `draw` | [256, 100] | 4s loop | palette, spread=1 |
| `quake.js` | Quake | `meta`, `create` | [288, 104] | 3.1s one-shot | palette, glow, reach=118 |
| `root-snare.js` | Root snare | `meta`, `act`, `create` | [128, 96] | 2.7s one-shot · actor | palette, glow |
| `spore-burst.js` | Spore burst | `meta`, `create` | [212, 132] | 3.2s one-shot | palette, cap, stem |
| `thorns.js` | Thorns | `meta`, `create` | [232, 92] | 2.4s one-shot | palette, glow, soil, count=6 |
| `tornado.js` | Tornado | `meta`, `drawBack`, `draw` | [196, 168] | 2s loop | palette, dust, leaves, height=112 |
| `toxic-puddle.js` | Toxic puddle | `meta`, `drawBack`, `draw` | [176, 100] | 4s loop | palette, sheen, width=42 |
| `vine-whip.js` | Vine whip | `meta`, `create` | [216, 128] | 1.4s one-shot | palette, thorn, soil |

`_lib.js` helpers (internal; not an effect):

- `stoneShape(R, n)` irregular unit stone; `drawRock(p, x, y, s, a, pts, S, alpha, white)` [src/fx/nature/_lib.js:stoneShape], [src/fx/nature/_lib.js:drawRock]
- `drawSpike(p, x, base, h, w, lean, sp, S, opts)`, `spikeLook(R)`, `spikeCrack(R, u0, v0, dir)`, `floorCrack(R, side, len)` [src/fx/nature/_lib.js:drawSpike]
- `drawLeaf(p, x, y, len, wid, ang, fl, pal, alpha)` [src/fx/nature/_lib.js:drawLeaf]
- `class Drops` droplets; `class Gas` drifting gas puffs with lit cap; `gasPuff(...)`, `bubble(...)` [src/fx/nature/_lib.js:Drops], [src/fx/nature/_lib.js:Gas]

## Invariants
- Each effect module exports `meta` (`name`, `desc`, `tags`, `size`, `origin`, `fps: 30`, `bg`, `duration`, `loop`, `options` incl. default `seed`) [src/fx/nature/*.js:meta]. It renders through either stateless `draw(p, t, o)`/`drawBack(p, t, o)` or a stateful `create(o)` instance; `createFx` uses whichever exists, clamps/loops `t` to `meta.duration`, and substeps `update` at ≥120 Hz [src/core/fx.js:createFx].
- Randomness is seeded only: effects derive it from `o.seed` via `Rng`/`rng`/`rand` (hash-based) [src/core/math.js:rand], [src/core/math.js:rng]; no file in `nature/` calls `Math.random` or `Date.now`.
- Ramp options of a different length than the default are resampled to the default length before the effect sees them [src/core/fx.js:resolveOptions].
- Modules with `meta.actor` export `act` (stand-in character choreography consumed by [src/core/act.js]) and receive a stock actor in `opts.actor` [src/core/fx.js:resolveOptions].

## Side Effects
- Drawing writes only into the caller's frame via the painter `p` (`color`/`light` buffers) [src/core/fx.js:painterFor]; `create(o)` instances mutate only their own particle/light state.
- No I/O, network, globals or timers.

## Verification
- Run: `npm run check`
