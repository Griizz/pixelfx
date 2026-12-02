# Status Effects

## Overview
Looping (mostly) status overlays on a character: burning, frozen, poisoned, stunned, etc. Leaf category of `src/fx`: each `*.js` (except `_lib.js`) is one effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds shared helpers and is not an effect.

## Interface
- Effect module shape [../../core/fx.js:createFx]: `meta` (name, desc, tags, size, origin, duration, loop, fps, options) plus either `create(o)` → `{update?, drawBack?, draw}` or top-level `drawBack(p,t,o)` / `draw(p,t,o)`. Optional `act` (actor poses/hits) and `actorAlpha(t)`.
- `bleeding.js` — Bleeding: Bleeding out. exports `meta, act, drawBack, draw`; size [60, 56], 2.4s, loop; options `palette, seed` [bleeding.js:meta]
- `burning.js` — Burning: Burning over time. exports `meta, act, actorAlpha, drawBack, draw`; size [72, 80], 1.2s, loop; options `palette, char, smoke, seed` [burning.js:meta]
- `charmed.js` — Charmed: Smitten. exports `meta, act, drawBack, draw`; size [60, 76], 2.4s, loop; options `palette, seed` [charmed.js:meta]
- `confused.js` — Confused: Head in a spin. exports `meta, act, drawBack, draw`; size [60, 78], 2.4s, loop; options `palette, marks, seed` [confused.js:meta]
- `cursed.js` — Cursed: Hexed. exports `meta, act, drawBack, draw`; size [64, 84], 2.4s, loop; options `palette, seed` [cursed.js:meta]
- `frozen.js` — Frozen: Chilled to the bone. exports `meta, act, actorAlpha, drawBack, draw`; size [72, 64], 2s, loop; options `palette, seed` [frozen.js:meta]
- `haste.js` — Haste: Sped up. exports `meta, act, drawBack, draw`; size [100, 56], 1.2s, loop; options `palette, dust, seed` [haste.js:meta]
- `petrified.js` — Petrified: Turned to stone. exports `meta, act, actorAlpha, create`; size [120, 74], 3.8s, one-shot; options `palette, seed` [petrified.js:meta]
- `poisoned.js` — Poisoned: Sick to the bone. exports `meta, act, actorAlpha, drawBack, draw`; size [72, 64], 1.6s, loop; options `palette, veins, seed` [poisoned.js:meta]
- `rage.js` — Rage: Seething. exports `meta, act, actorAlpha, drawBack, draw`; size [80, 80], 1.2s, loop; options `palette, heat, steam, seed` [rage.js:meta]
- `sleep.js` — Sleep: Fast asleep. exports `meta, act, draw`; size [60, 82], 2.4s, loop; options `palette, seed` [sleep.js:meta]
- `slowed.js` — Slowed: Dragged through time. exports `meta, act, drawBack, draw`; size [64, 76], 2.4s, loop; options `palette, seed` [slowed.js:meta]
- `stunned.js` — Stunned: Seeing stars. exports `meta, act, drawBack, draw`; size [60, 64], 2s, loop; options `palette, birds, beak, seed` [stunned.js:meta]
- `_lib.js` helpers:
  - `shape` — character shape from actor [_lib.js:shape]
  - `colorAt` — ramp sample [_lib.js:colorAt]
  - `wnoise` — looping spatial noise [_lib.js:wnoise]
  - `tnoise` — looping time noise [_lib.js:tnoise]
  - `travel` — travel helper [_lib.js:travel]
  - `LAYERS` — flame layer config [_lib.js:LAYERS]
  - `tongue` — flame tongue [_lib.js:tongue]
  - `flame` — flame puff [_lib.js:flame]
  - `smoke` — smoke puff [_lib.js:smoke]
  - `ember` — ember spark [_lib.js:ember]
  - `haze` — soft haze ellipse [_lib.js:haze]
  - `bitmap` — bitmap from string rows [_lib.js:bitmap]
  - `icon` — shaded outlined icon [_lib.js:icon]
  - `shaped` — shaped icon helper [_lib.js:shaped]
  - `starShape` — star shape [_lib.js:starShape]
  - `heartShape` — heart shape [_lib.js:heartShape]
  - `eyes` — eye positions [_lib.js:eyes]

## Invariants
- Options = `meta.options` merged with caller options; ramp options are refit to the default length [../../core/fx.js:resolveOptions].
- `t` passed to draw is wrapped modulo `duration` for loops and clamped to `duration` for one-shots [../../core/fx.js:createFx].
- `update` is stepped at ≥120 Hz regardless of caller frame rate [../../core/fx.js:createFx].
- No `Math.random` in this directory; randomness is seeded from `o.seed` (e.g. `new Rng(o.seed)`) [petrified.js:create].
- Particles are drawn from their age alone with looping noise so loops stay seamless [_lib.js:tnoise], [_lib.js:flame].

## Side Effects
- None outside the painter/frame passed in; effects only draw into `p` and mutate their own instance state.

## Verification
- Run: `npm run check`
