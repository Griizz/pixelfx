# fx/ice

## Overview
Ice and frost effects. Each `<effect>.js` is an effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds drawing/simulation helpers shared only by this category.

## Interface
Effect modules (all export `meta` with `name, desc, tags, size, origin, duration, loop, fps, options`):
- `blizzard-vortex.js` — Blizzard vortex (loop, 128×116): exports `meta, drawBack, draw`; options `palette, height, seed` [blizzard-vortex.js:meta]
- `freeze.js` — Freeze (one-shot, 176×128 actor): exports `meta, act, create`; options `palette, seed` [freeze.js:meta]
- `frost-breath.js` — Frost breath (loop, 184×104): exports `meta, drawBack, draw`; options `palette, spread, power, seed` [frost-breath.js:meta]
- `frost-nova.js` — Frost nova (one-shot, 288×192 actor): exports `meta, act, create`; options `palette, reach, seed` [frost-nova.js:meta]
- `ice-crystal.js` — Ice crystal (loop, 96×100): exports `meta, drawBack, draw`; options `palette, height, seed` [ice-crystal.js:meta]
- `ice-lance.js` — Ice lance (loop, 176×64): exports `meta, draw`; options `palette, length, seed` [ice-lance.js:meta]
- `ice-shatter.js` — Ice shatter (one-shot, 224×112): exports `meta, create`; options `palette, seed` [ice-shatter.js:meta]
- `ice-spikes.js` — Ice spikes (one-shot, 264×112): exports `meta, create`; options `palette, reach, height, seed` [ice-spikes.js:meta]
- `icicle-fall.js` — Icicle fall (one-shot, 152×120): exports `meta, create`; options `palette, seed` [icicle-fall.js:meta]
- `snowflake-burst.js` — Snowflake burst (one-shot, 140×120): exports `meta, create`; options `palette, count, seed` [snowflake-burst.js:meta]

Shared helpers `_lib.js`: `inPoly`, `centroid`, `splitPoly`, `iceOf`, `glassPoly`, `Panes`, `blade`, `flakeDesign`, `snowflake`, `endBy`, `fractures`, `drawFractures` [_lib.js]

## Invariants
- Module shape per `createFx` [src/core/fx.js:createFx]: either `draw(p, t, o)` (+ optional `drawBack`) at top level, or `create(o)` returning an instance with `draw`/`drawBack`/`update`; `drawBack` paints the layer behind the actor, `draw` the front.
- `t` passed to draw is `t % meta.duration` for `loop: true`, else clamped to `duration`; one-shots are `done()` at `t >= duration` [src/core/fx.js:createFx].
- `update(dt)` is sub-stepped at ≥120 Hz so simulations are frame-rate independent [src/core/fx.js:createFx].
- Options = `meta.options` defaults overlaid by caller; ramp options of different length are resampled to the default length, so effects index palette steps by number [src/core/fx.js:resolveOptions].
- Random generators are seeded from `o.seed` (10 files); no `Math.random`/`Date.now` in this directory [blizzard-vortex.js,freeze.js,frost-breath.js, …:o.seed].
- Modules with `meta.actor` get a stock actor in `o.actor` when none is passed (`meta.actor === 2` selects the second stock actor) [src/core/fx.js:resolveOptions].

## Side Effects
- None beyond painting into the supplied painter `p`; modules perform no I/O.

## Verification
- Run: `npm run check`
