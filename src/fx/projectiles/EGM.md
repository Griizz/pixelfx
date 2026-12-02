# src/fx/projectiles

## Overview
Projectiles in flight (loops) and firing/impact one-shots (muzzle flashes, cannon, missiles). `_lib.js` provides steady emitters, smoke, sparks, flashes and casings.

## Interface
Effect modules (registered by id `projectiles/<file>` in `src/fx/index.js`):

| Module | `meta.name` | Exports | `meta.size` | Duration | Options besides `seed` (defaults) |
|---|---|---|---|---|---|
| `arrow.js` | Arrow | `meta`, `draw` | [112, 32] | 0.6s loop | palette, wood, steel, wind |
| `bullet-tracer.js` | Bullet tracer | `meta`, `draw` | [200, 40] | 0.6s loop | palette, smoke, length=120, speed=520 |
| `cannonball.js` | Cannon shot | `meta`, `create` | [208, 116] | 3.8s one-shot | palette, smoke, iron, height=12 |
| `energy-disc.js` | Energy disc | `meta`, `draw` | [120, 52] | 0.5s loop | palette, size=9, teeth=8, speed=220 |
| `flare.js` | Signal flare | `meta`, `create` | [152, 232] | 5s one-shot | palette, smoke, height=150 |
| `homing-missile.js` | Homing missile | `meta`, `create` | [248, 140] | 3.8s one-shot | palette, metal, smoke, stone |
| `laser-bolt.js` | Laser bolt | `meta`, `draw` | [128, 32] | 0.5s loop | palette, length=40 |
| `magic-missile.js` | Magic missile | `meta`, `create` | [208, 112] | 1.9s one-shot | palette, height=26, reach=112 |
| `muzzle-pistol.js` | Pistol shot | `meta`, `create` | [96, 72] | 1.8s one-shot | palette, brass, smoke, height=26 |
| `muzzle-shotgun.js` | Shotgun blast | `meta`, `create` | [160, 88] | 3.2s one-shot | palette, smoke, shell, height=26 |
| `muzzle-smg.js` | SMG burst | `meta`, `draw` | [112, 72] | 1s loop | palette, brass, smoke, height=26 |
| `plasma-shot.js` | Plasma shot | `meta`, `draw` | [144, 60] | 0.8s loop | palette, size=6, speed=200 |
| `rocket.js` | Rocket | `meta`, `draw` | [288, 76] | 1.2s loop | palette, metal, paint, smoke, speed=120 |

`_lib.js` helpers (internal; not an effect):

- `beat(t, period, n, seed, life, fn)` steady emitter: particle i born at `i*period/n`, seamless over `period` [src/fx/projectiles/_lib.js:beat]
- `wake(x, y, vx, vy, age, V, k, g)` motion in the projectile's frame [src/fx/projectiles/_lib.js:wake]
- `puff(...)`, `cloud(p, list, R, WR, {dens, max, clip, lit})`, `class Smoke` smoke puffs/clouds [src/fx/projectiles/_lib.js:Smoke]
- `spark(...)` speed-stretched spark; `flashShape(r, f, {...})`, `flash(p, x, y, a, L, C, seed)` muzzle-flash lobes [src/fx/projectiles/_lib.js:flash]
- `casing(x, y, vx, vy, va, age, g, floor, bounce, a0)`, `drawCasing(p, k, B, fade)` bouncing brass [src/fx/projectiles/_lib.js:casing]
- `turnSprite(p, rows, pal, x, y, ang, px, py, a)`, `pixelShape(x0, y0, w, h, build)` outlined pixel sprites [src/fx/projectiles/_lib.js:turnSprite]

## Invariants
- Each effect module exports `meta` (`name`, `desc`, `tags`, `size`, `origin`, `fps: 30`, `bg`, `duration`, `loop`, `options` incl. default `seed`) [src/fx/projectiles/*.js:meta]. It renders through either stateless `draw(p, t, o)`/`drawBack(p, t, o)` or a stateful `create(o)` instance; `createFx` uses whichever exists, clamps/loops `t` to `meta.duration`, and substeps `update` at ≥120 Hz [src/core/fx.js:createFx].
- Randomness is seeded only: effects derive it from `o.seed` via `Rng`/`rng`/`rand` (hash-based) [src/core/math.js:rand], [src/core/math.js:rng]; no file in `projectiles/` calls `Math.random` or `Date.now`.
- Ramp options of a different length than the default are resampled to the default length before the effect sees them [src/core/fx.js:resolveOptions].
- Modules with `meta.actor` export `act` (stand-in character choreography consumed by [src/core/act.js]) and receive a stock actor in `opts.actor` [src/core/fx.js:resolveOptions].
- Directional loop projectiles (`arrow`, `bullet-tracer`, `energy-disc`, `laser-bolt`, `plasma-shot`, `rocket`) emit trails through `beat`, which reuses the same rng every period so the loop has no seam [src/fx/projectiles/_lib.js:beat].

## Side Effects
- Drawing writes only into the caller's frame via the painter `p` (`color`/`light` buffers) [src/core/fx.js:painterFor]; `create(o)` instances mutate only their own particle/light state.
- No I/O, network, globals or timers.

## Verification
- Run: `npm run check`
