# Weather Effects

## Overview
Full-canvas 320x180 ambient weather loops. Leaf category of `src/fx`: each `*.js` (except `_lib.js`) is one effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds shared helpers and is not an effect.

## Interface
- Effect module shape [../../core/fx.js:createFx]: `meta` (name, desc, tags, size, origin, duration, loop, fps, options) plus either `create(o)` → `{update?, drawBack?, draw}` or top-level `drawBack(p,t,o)` / `draw(p,t,o)`. Optional `act` (actor poses/hits) and `actorAlpha(t)`.
- `aurora.js` — Aurora: Rippling curtains of green-to-violet light over a starfield. exports `meta, draw`; size [320, 180], 12s, loop; options `palette, upper, seed` [aurora.js:meta]
- `blizzard.js` — Blizzard: Snow driven almost flat by a gale. exports `meta, drawBack, draw`; size [320, 180], 8s, loop; options `palette, seed` [blizzard.js:meta]
- `cherry-blossoms.js` — Cherry blossoms: Pink petals flutter down on a spring breeze. exports `meta, drawBack, draw`; size [320, 180], 10s, loop; options `palette, seed` [cherry-blossoms.js:meta]
- `clouds.js` — Clouds: Layers of clouds drift past a bright moon at night. exports `meta, draw`; size [320, 180], 12s, loop; options `palette, seed` [clouds.js:meta]
- `falling-leaves.js` — Falling leaves: Autumn leaves swing down through the air. exports `meta, drawBack, draw`; size [320, 180], 10s, loop; options `palette, reds, golds, seed` [falling-leaves.js:meta]
- `fireflies.js` — Fireflies: Fireflies wander over a meadow at night. exports `meta, drawBack, draw`; size [320, 180], 12s, loop; options `palette, grass, seed` [fireflies.js:meta]
- `fog.js` — Fog: Slow banks of moonlit fog at three depths drift past each other. exports `meta, drawBack, draw`; size [320, 180], 12s, loop; options `palette, seed` [fog.js:meta]
- `god-rays.js` — God rays: Shafts of light slant down from high on the left. exports `meta, drawBack, draw`; size [320, 180], 10s, loop; options `palette, seed` [god-rays.js:meta]
- `rain.js` — Rain: Slanted rain at four depths. exports `meta, drawBack, draw`; size [320, 180], 8s, loop; options `palette, density, seed` [rain.js:meta]
- `shooting-stars.js` — Shooting stars: Meteors burn across a starry sky. exports `meta, draw`; size [320, 180], 10s, loop; options `palette, sky, seed` [shooting-stars.js:meta]
- `snow.js` — Snow: Snow at three depths in a gusty breeze. exports `meta, drawBack, draw`; size [320, 180], 12s, loop; options `palette, seed` [snow.js:meta]
- `storm.js` — Storm: Driving rain at two depths under a churning cloud deck. exports `meta, drawBack, draw`; size [320, 180], 10s, loop; options `palette, bolt, seed` [storm.js:meta]
- `_lib.js` helpers:
  - `box` — canvas bounds in local coords from meta [_lib.js:box]
  - `clip` — painter limited to the canvas [_lib.js:clip]
  - `pass` — fast per-pixel shader over rows [_lib.js:pass]
  - `rows` — row iterator [_lib.js:rows]
  - `bayer` — 4x4 Bayer dither [_lib.js:bayer]
  - `field` — tiling noise bake that scrolls a whole tile per loop [_lib.js:field]
  - `sample` — sample a field [_lib.js:sample]
  - `trips` — particles that fall a whole number of times per loop [_lib.js:trips]
  - `tree` — branching lightning path [_lib.js:tree]
  - `wave` — wave fn [_lib.js:wave]
  - `splash` — rain splash [_lib.js:splash]
  - `crown` — splash crown [_lib.js:crown]

## Invariants
- Options = `meta.options` merged with caller options; ramp options are refit to the default length [../../core/fx.js:resolveOptions].
- `t` passed to draw is wrapped modulo `duration` for loops and clamped to `duration` for one-shots [../../core/fx.js:createFx].
- `update` is stepped at ≥120 Hz regardless of caller frame rate [../../core/fx.js:createFx].
- No `Math.random` in this directory; randomness is keyed on `o.seed`, mostly via hash-based `rand(seed, …)`, plus an `Rng` passed to `tree` [_lib.js:trips], [_lib.js:tree], [rain.js:draw].
- Everything is a pure function of t (no simulation state) so loops tile [_lib.js] header, [_lib.js:trips], [_lib.js:field].
- Drawing is clipped to the canvas [_lib.js:clip].

## Side Effects
- None outside the painter/frame passed in; effects only draw into `p` and mutate their own instance state.

## Verification
- Run: `npm run check`
