# UI / HUD Effects

## Overview
Game-feel UI pops: damage numbers, combo counters, toasts, HUD hearts and bars. Leaf category of `src/fx`: each `*.js` (except `_lib.js`) is one effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds shared helpers and is not an effect.

## Interface
- Effect module shape [../../core/fx.js:createFx]: `meta` (name, desc, tags, size, origin, duration, loop, fps, options) plus either `create(o)` → `{update?, drawBack?, draw}` or top-level `drawBack(p,t,o)` / `draw(p,t,o)`. Optional `act` (actor poses/hits) and `actorAlpha(t)`.
- `achievement.js` — Achievement: A toast slides in on speed lines and settles. exports `meta, create`; size [220, 72], 2.4s, one-shot; options `palette, ribbon, title, text, seed` [achievement.js:meta]
- `coin-collect.js` — Coin collect: A coin bursts into a fountain of spinning coins that hang. exports `meta, create`; size [176, 116], 2.45s, one-shot; options `palette, count, from, seed` [coin-collect.js:meta]
- `combo-counter.js` — Combo counter: x5 COMBO rockets in on streaming speed lines. exports `meta, create`; size [208, 100], 1.45s, one-shot; options `palette, count, label, seed` [combo-counter.js:meta]
- `confetti.js` — Confetti: Two party poppers bang one after the other. exports `meta, create`; size [200, 140], 3.4s, one-shot; options `palette, seed` [confetti.js:meta]
- `countdown.js` — Countdown: 3. exports `meta, create`; size [152, 136], 3.1s, one-shot; options `palette, go, from, word, seed` [countdown.js:meta]
- `crit-number.js` — Crit number: CRIT 128! slams in huge and white over a jagged starburst with a hard shake and speed lines. exports `meta, create`; size [152, 120], 1.5s, one-shot; options `palette, text, label, seed` [crit-number.js:meta]
- `damage-number.js` — Damage number: A red -27 punches out of a hit spark. exports `meta, create`; size [76, 68], 1.05s, one-shot; options `palette, text, seed` [damage-number.js:meta]
- `exclamation.js` — Exclamation: A bold ! springs up off the hero's head. exports `meta, act, create`; size [84, 104], 1.4s, one-shot; options `palette, seed` [exclamation.js:meta]
- `health-bar-hit.js` — Health bar hit: A segmented health bar takes a hit. exports `meta, create`; size [160, 64], 2.0s, one-shot; options `palette, from, to, seed` [health-bar-hit.js:meta]
- `heart-lost.js` — Heart lost: A HUD heart is hit. exports `meta, create`; size [96, 88], 1.5s, one-shot; options `palette, seed` [heart-lost.js:meta]
- `level-up.js` — Level up: Gold gathers at the feet and bursts up as a pillar of light round the hero. exports `meta, act, create`; size [176, 138], 3.2s, one-shot; options `palette, text, seed` [level-up.js:meta]
- `quest-complete.js` — Quest complete: A stitched ribbon unrolls from the middle. exports `meta, create`; size [204, 92], 2.6s, one-shot; options `palette, ribbon, text, seed` [quest-complete.js:meta]
- `_lib.js` helpers:
  - `spell` — layout a string in a pixel font [_lib.js:spell]
  - `drawWord` — draw spelled big word with finish [_lib.js:drawWord]
  - `tintActor` — flash/tint the actor [_lib.js:tintActor]
  - `lightActor` — light the actor with rim [_lib.js:lightActor]
  - `haloActor` — halo round the actor [_lib.js:haloActor]
  - `panel` — HUD plate [_lib.js:panel]
  - `HEART` — heart bitmap [_lib.js:HEART]
  - `heartPal` — heart palette [_lib.js:heartPal]
  - `shake` — whole-pixel shake offset [_lib.js:shake]

## Invariants
- Options = `meta.options` merged with caller options; ramp options are refit to the default length [../../core/fx.js:resolveOptions].
- `t` passed to draw is wrapped modulo `duration` for loops and clamped to `duration` for one-shots [../../core/fx.js:createFx].
- `update` is stepped at ≥120 Hz regardless of caller frame rate [../../core/fx.js:createFx].
- No `Math.random` in this directory; randomness is seeded from `o.seed` (e.g. `new Rng(o.seed)`) [achievement.js:create].
- `shake` yields whole-pixel offsets [_lib.js:shake].

## Side Effects
- None outside the painter/frame passed in; effects only draw into `p` and mutate their own instance state.

## Verification
- Run: `npm run check`
