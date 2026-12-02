# Water Effects

## Overview
Water surfaces, droplets, jets and falls seen at a low angle. Leaf category of `src/fx`: each `*.js` (except `_lib.js`) is one effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds shared helpers and is not an effect.

## Interface
- Effect module shape [../../core/fx.js:createFx]: `meta` (name, desc, tags, size, origin, duration, loop, fps, options) plus either `create(o)` → `{update?, drawBack?, draw}` or top-level `drawBack(p,t,o)` / `draw(p,t,o)`. Optional `act` (actor poses/hits) and `actorAlpha(t)`.
- `bubbles.js` — Bubbles: Bubbles stream up from a vent of pebbles. exports `meta, drawBack, draw`; size [104, 112], 4s, loop; options `palette, seed` [bubbles.js:meta]
- `drip.js` — Drip: A bead swells under a wet stone tip and catches the light. exports `meta, drawBack, draw`; size [72, 88], 1.6s, loop; options `palette, height, source, seed` [drip.js:meta]
- `fountain.js` — Fountain: A stone basin. exports `meta, drawBack, draw`; size [120, 104], 2s, loop; options `palette, seed` [fountain.js:meta]
- `geyser.js` — Geyser: A pool heaves and burbles faster and faster. exports `meta, create`; size [184, 168], 5s, one-shot; options `palette, height, seed` [geyser.js:meta]
- `rain-splash.js` — Rain splash: A low close-up on one puddle in the rain. exports `meta, drawBack, draw`; size [176, 80], 2.4s, loop; options `palette, seed` [rain-splash.js:meta]
- `ripples.js` — Ripples: A drop plinks on still dark water and rings spread out across it at a low angle. exports `meta, drawBack, draw`; size [136, 52], 2s, loop; options `palette, seed` [ripples.js:meta]
- `splash.js` — Splash: A stone drops into still water. exports `meta, create`; size [176, 100], 2.5s, one-shot; options `palette, stone, seed` [splash.js:meta]
- `water-jet.js` — Water jet: A pressurised stream blasts right. exports `meta, draw`; size [188, 80], 1s, loop; options `palette, length, seed` [water-jet.js:meta]
- `water-orb.js` — Water orb: A sphere of water floats and wobbles. exports `meta, drawBack, draw`; size [100, 108], 3s, loop; options `palette, radius, seed` [water-orb.js:meta]
- `waterfall.js` — Waterfall: A river pours from a notch in a rock outcrop. exports `meta, drawBack, draw`; size [144, 136], 2s, loop; options `palette, height, width, ledge, seed` [waterfall.js:meta]
- `wave-crash.js` — Wave crash: A swell rolls in and steepens. exports `meta, create`; size [224, 104], 3.2s, one-shot; options `palette, seed` [wave-crash.js:meta]
- `whirlpool.js` — Whirlpool: Seen from above. exports `meta, draw`; size [128, 84], 3s, loop; options `palette, seed` [whirlpool.js:meta]
- `_lib.js` helpers:
  - `WATER` — water ramp (default `palette`) [_lib.js:WATER]
  - `ROCK` — wet stone ramp [_lib.js:ROCK]
  - `bead` — droplet sprite with motion tail [_lib.js:bead]
  - `Drops` — droplets that land with rings [_lib.js:Drops]
  - `ring` — surface ring [_lib.js:ring]
  - `Ripples` — ripple trains [_lib.js:Ripples]
  - `lace` — lacy foam [_lib.js:lace]
  - `Mist` — mist particles [_lib.js:Mist]
  - `billow` — foam billow [_lib.js:billow]
  - `pebble` — wet pebble [_lib.js:pebble]
  - `rock` — rock shape [_lib.js:rock]

## Invariants
- Options = `meta.options` merged with caller options; ramp options are refit to the default length [../../core/fx.js:resolveOptions].
- `t` passed to draw is wrapped modulo `duration` for loops and clamped to `duration` for one-shots [../../core/fx.js:createFx].
- `update` is stepped at ≥120 Hz regardless of caller frame rate [../../core/fx.js:createFx].
- No `Math.random` in this directory; randomness is seeded from `o.seed` (e.g. `new Rng(o.seed)`) [geyser.js:create].

## Side Effects
- None outside the painter/frame passed in; effects only draw into `p` and mutate their own instance state.

## Verification
- Run: `npm run check`
