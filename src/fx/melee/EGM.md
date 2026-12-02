# src/fx/melee

## Overview
Weapon swing effects (slashes, thrusts, smashes) with stand-in character choreography. `_lib.js` models swings on a tilted circle plus floor cracks and rocks.

## Interface
Effect modules (registered by id `melee/<file>` in `src/fx/index.js`):

| Module | `meta.name` | Exports | `meta.size` | Duration | Options besides `seed` (defaults) |
|---|---|---|---|---|---|
| `claw-swipe.js` | Claw swipe | `meta`, `act`, `create` | [128, 96] | 0.9s one-shot · actor | palette, sparks |
| `dagger-flurry.js` | Dagger flurry | `meta`, `act`, `create` | [148, 104] | 0.95s one-shot · actor | palette, sparks |
| `double-slash.js` | Double slash | `meta`, `act`, `create` | [164, 108] | 0.8s one-shot · actor | palette, sparks |
| `hammer-smash.js` | Hammer smash | `meta`, `act`, `create` | [208, 112] | 2.0s one-shot · actor | palette, stone |
| `heavy-cleave.js` | Heavy cleave | `meta`, `act`, `create` | [208, 116] | 1.9s one-shot · actor | palette, stone |
| `scythe-reap.js` | Scythe reap | `meta`, `act`, `create` | [184, 116] | 2.1s one-shot · actor | palette |
| `spear-sweep.js` | Spear sweep | `meta`, `act`, `create` | [216, 84] | 1.5s one-shot · actor | palette, sparks, stone |
| `spin-slash.js` | Spin slash | `meta`, `act`, `create` | [208, 104] | 0.8s one-shot · actor | palette, sparks, radius=46 |
| `sword-slash.js` | Sword slash | `meta`, `act`, `create` | [136, 104] | 0.75s one-shot · actor | palette, sparks, radius=42 |
| `thrust.js` | Thrust | `meta`, `act`, `create` | [196, 76] | 0.75s one-shot · actor | palette, sparks, reach=66 |
| `uppercut.js` | Uppercut | `meta`, `act`, `create` | [132, 128] | 0.85s one-shot · actor | palette, outline, sparks |
| `whip-crack.js` | Whip crack | `meta`, `act`, `create` | [192, 80] | 0.85s one-shot · actor | palette, sparks, length=76 |

`_lib.js` helpers (internal; not an effect):

- `swing(o)` swing descriptor (circle `R` round `cx,cy`, squash `sy`, `rot`, `a0`, `dir`, ...) [src/fx/melee/_lib.js:swing]; `through(x, y, th, dir, R, span, at, extra)` swing passing a point [src/fx/melee/_lib.js:through]
- `onSwing(s, r, u)`, `travel(s, u)`, `plane(s, x, y)` geometry on the tilted circle [src/fx/melee/_lib.js:onSwing]
- `smear(p, s, u0, u1, wMax, fn, half, pad)`, `trace(...)` dotted trace, `glowAlong(...)`, `slash(p, s, t, half)`, `slashEnd(s)` crescent recipes [src/fx/melee/_lib.js:smear], [src/fx/melee/_lib.js:slash]
- `shavings(ps, R, s, n, colors, from)` sparks off a swing; `star(...)`, `sliver(...)` impact shapes [src/fx/melee/_lib.js:shavings]
- `stone(c)`, `rock(p, b, st)`, `cracks(R, x0, n, reach, depth, bias)`, `along(pts, len, fn)` floor debris/cracks [src/fx/melee/_lib.js:cracks]

## Invariants
- Each effect module exports `meta` (`name`, `desc`, `tags`, `size`, `origin`, `fps: 30`, `bg`, `duration`, `loop`, `options` incl. default `seed`) [src/fx/melee/*.js:meta]. It renders through either stateless `draw(p, t, o)`/`drawBack(p, t, o)` or a stateful `create(o)` instance; `createFx` uses whichever exists, clamps/loops `t` to `meta.duration`, and substeps `update` at ≥120 Hz [src/core/fx.js:createFx].
- Randomness is seeded only: effects derive it from `o.seed` via `Rng`/`rng`/`rand` (hash-based) [src/core/math.js:rand], [src/core/math.js:rng]; no file in `melee/` calls `Math.random` or `Date.now`.
- Ramp options of a different length than the default are resampled to the default length before the effect sees them [src/core/fx.js:resolveOptions].
- Modules with `meta.actor` export `act` (stand-in character choreography consumed by [src/core/act.js]) and receive a stock actor in `opts.actor` [src/core/fx.js:resolveOptions].
- All 12 melee effects are one-shot `create(o)` effects with `meta.actor: 2` and an `act` export [src/fx/melee/*.js:meta].

## Side Effects
- Drawing writes only into the caller's frame via the painter `p` (`color`/`light` buffers) [src/core/fx.js:painterFor]; `create(o)` instances mutate only their own particle/light state.
- No I/O, network, globals or timers.

## Verification
- Run: `npm run check`
