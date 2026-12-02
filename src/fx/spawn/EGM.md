# Spawn & Death Effects

## Overview
Appear/disappear effects; several break up, burn or copy the actor's own body pixels. Leaf category of `src/fx`: each `*.js` (except `_lib.js`) is one effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds shared helpers and is not an effect.

## Interface
- Effect module shape [../../core/fx.js:createFx]: `meta` (name, desc, tags, size, origin, duration, loop, fps, options) plus either `create(o)` → `{update?, drawBack?, draw}` or top-level `drawBack(p,t,o)` / `draw(p,t,o)`. Optional `act` (actor poses/hits) and `actorAlpha(t)`.
- `coin-drop.js` — Coin drop: An enemy goes up in a soft poof and gold coins spin out of it. exports `meta, create`; size [160, 88], 3s, one-shot [coin-drop.js:meta]
- `disintegrate.js` — Disintegrate: The character crackles with light. exports `meta, act, actorAlpha, create`; size [176, 100], 3.4s, one-shot [disintegrate.js:meta]
- `dissolve-burn.js` — Dissolve burn: An ember seam lights at the feet and climbs the body. exports `meta, act, actorAlpha, create`; size [96, 112], 3.6s, one-shot [dissolve-burn.js:meta]
- `egg-hatch.js` — Egg hatch: A speckled egg rocks three times. exports `meta, create`; size [120, 96], 3.1s, one-shot [egg-hatch.js:meta]
- `poof.js` — Poof: A cartoon death poof. exports `meta, create`; size [112, 92], 1.6s, one-shot [poof.js:meta]
- `respawn-beam.js` — Respawn beam: A guide line drops. exports `meta, act, actorAlpha, create`; size [128, 150], 2.5s, one-shot [respawn-beam.js:meta]
- `shatter-death.js` — Shatter death: Frost races up the body and seals it in faceted ice. exports `meta, act, actorAlpha, create`; size [172, 96], 3.3s, one-shot [shatter-death.js:meta]
- `soul-rise.js` — Soul rise: The body's outline flares and dims. exports `meta, act, create, actorAlpha`; size [96, 140], 3.2s, one-shot [soul-rise.js:meta]
- `spawn-portal.js` — Spawn portal: A rift tears open on the floor and swirls. exports `meta, create`; size [208, 150], 3.8s, one-shot [spawn-portal.js:meta]
- `summon-rise.js` — Summon rise: A rune circle burns into the floor. exports `meta, create`; size [176, 116], 4.6s, one-shot [summon-rise.js:meta]
- `_lib.js` helpers:
  - `bodyOf` — actor body as pixel list `{list,w,h,x,y,on,cell}` (feet at 0,0); falls back to ramp `C` shading when `actor.pixels` absent [_lib.js:bodyOf]
  - `rimOf` — cells just outside the body rim [_lib.js:rimOf]

## Invariants
- Options = `meta.options` merged with caller options; ramp options are refit to the default length [../../core/fx.js:resolveOptions].
- `t` passed to draw is wrapped modulo `duration` for loops and clamped to `duration` for one-shots [../../core/fx.js:createFx].
- `update` is stepped at ≥120 Hz regardless of caller frame rate [../../core/fx.js:createFx].
- No `Math.random` in this directory; randomness is seeded from `o.seed` (e.g. `new Rng(o.seed)`) [coin-drop.js:create].
- Body-based effects read `o.actor.mask` (and optional `o.actor.pixels`) [_lib.js:bodyOf].
- `actorAlpha(t)` exports tell the host how visible the real actor is at time t (e.g. hidden after the flash) [disintegrate.js:actorAlpha].

## Side Effects
- None outside the painter/frame passed in; effects only draw into `p` and mutate their own instance state.

## Verification
- Run: `npm run check`
