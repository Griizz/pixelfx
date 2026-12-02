# Screen Transitions

## Overview
Full-screen 320x180 wipes; origin top-left. Leaf category of `src/fx`: each `*.js` (except `_lib.js`) is one effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds shared helpers and is not an effect.

## Interface
- Effect module shape [../../core/fx.js:createFx]: `meta` (name, desc, tags, size, origin, duration, loop, fps, options) plus either `create(o)` → `{update?, drawBack?, draw}` or top-level `drawBack(p,t,o)` / `draw(p,t,o)`. Optional `act` (actor poses/hits) and `actorAlpha(t)`.
- `blinds.js` — Blinds: Slats catch the light edge-on. exports `meta, create`; size [320, 180], 2.0s, one-shot; options `palette, seed` [blinds.js:meta]
- `burn-away.js` — Burn away: The screen burns in from its edges behind a ragged ember line of licking flames. exports `meta, create`; size [320, 180], 3s, one-shot; options `palette, seed` [burn-away.js:meta]
- `crt-off.js` — CRT off: The picture squeezes into a white-hot glowing line. exports `meta, draw`; size [320, 180], 2.0s, one-shot; options `palette, seed` [crt-off.js:meta]
- `diamond-wipe.js` — Diamond wipe: A wave of faceted diamonds swells across the screen. exports `meta, draw`; size [320, 180], 2.0s, one-shot; options `palette, seed` [diamond-wipe.js:meta]
- `glitch-wipe.js` — Glitch wipe: Torn bands of black stutter across the screen. exports `meta, draw`; size [320, 180], 1.8s, one-shot; options `palette, split, seed` [glitch-wipe.js:meta]
- `iris.js` — Iris: A lit iris closes onto a warm spotlight where dust drifts. exports `meta, create`; size [320, 180], 2.2s, one-shot; options `palette, focus, seed` [iris.js:meta]
- `pixel-dissolve.js` — Pixel dissolve: Clumps of blocks wink in. exports `meta, draw`; size [320, 180], 2.2s, one-shot; options `palette, seed` [pixel-dissolve.js:meta]
- `shatter-wipe.js` — Shatter wipe: A dark glass pane drops over the screen and bounces. exports `meta, create`; size [320, 180], 2.8s, one-shot; options `palette, seed` [shatter-wipe.js:meta]
- `slash-wipe.js` — Slash wipe: A white-hot blade edge slices across the screen. exports `meta, create`; size [320, 180], 1.7s, one-shot; options `palette, sparks, seed` [slash-wipe.js:meta]
- `star-iris.js` — Star iris: A five-point star iris spins shut on the middle of the screen. exports `meta, create`; size [320, 180], 2.2s, one-shot; options `palette, focus, seed` [star-iris.js:meta]
- `_lib.js` helpers:
  - `W`, `H` — screen size 320×180 [_lib.js:W], [_lib.js:H]
  - `screenMeta` — shared meta builder: size [W,H], origin [0,0], loop false, fps 30, `bg: "sky"`, options `{color:'#0b0a10', seed:1, ...}` [_lib.js:screenMeta]
  - `clipTo` — painter clipped to the screen [_lib.js:clipTo]
  - `rect` — filled rect [_lib.js:rect]
  - `fillConvex` — convex polygon fill [_lib.js:fillConvex]
  - `halfPlane` — clip polygon by half-plane [_lib.js:halfPlane]
  - `field` — precomputed scalar field [_lib.js:field]
  - `pixels` — per-pixel access [_lib.js:pixels]
  - `glint` — sparkle glint [_lib.js:glint]
  - `lifeLeft` — remaining life helper [_lib.js:lifeLeft]

## Invariants
- Options = `meta.options` merged with caller options; ramp options are refit to the default length [../../core/fx.js:resolveOptions].
- `t` passed to draw is wrapped modulo `duration` for loops and clamped to `duration` for one-shots [../../core/fx.js:createFx].
- `update` is stepped at ≥120 Hz regardless of caller frame rate [../../core/fx.js:createFx].
- No `Math.random` in this directory; randomness is seeded from `o.seed` (e.g. `new Rng(o.seed)`) [blinds.js:create].
- Each transition covers the screen in `o.color` by ~45% of its duration, holds, then uncovers so the last frame is empty [_lib.js:screenMeta] (file header).
- All metas come from `screenMeta` (one-shot, 320x180, origin 0,0) [_lib.js:screenMeta].
- Drawing outside the screen is dropped [_lib.js:clipTo].

## Side Effects
- None outside the painter/frame passed in; effects only draw into `p` and mutate their own instance state.

## Verification
- Run: `npm run check`
