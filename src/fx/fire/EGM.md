# fx/fire

## Overview
Fire, flames and burning props. Each `<effect>.js` is an effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds drawing/simulation helpers shared only by this category.

## Interface
Effect modules (all export `meta` with `name, desc, tags, size, origin, duration, loop, fps, options`):
- `brazier.js` — Brazier (loop, 112×148): exports `meta, draw`; options `palette, iron, seed` [brazier.js:meta]
- `campfire.js` — Campfire (loop, 128×128): exports `meta, draw`; options `palette, wood, height, seed` [campfire.js:meta]
- `candle.js` — Candle (loop, 56×76): exports `meta, draw`; options `palette, root, wax, brass, seed` [candle.js:meta]
- `fire-breath.js` — Fire breath (loop, 160×116): exports `meta, draw`; options `palette, spread, speed, seed` [fire-breath.js:meta]
- `fire-ring.js` — Fire ring (one-shot, 224×128 actor): exports `meta, act, create`; options `palette, reach, seed` [fire-ring.js:meta]
- `fire-tornado.js` — Fire tornado (loop, 120×152): exports `meta, draw`; options `palette, height, seed` [fire-tornado.js:meta]
- `fireball.js` — Fireball (loop, 136×56): exports `meta, draw`; options `palette, radius, speed, seed` [fireball.js:meta]
- `flame-pillar.js` — Flame pillar (one-shot, 184×256): exports `meta, create`; options `palette, stone, height, seed` [flame-pillar.js:meta]
- `flamethrower.js` — Flamethrower (loop, 184×104): exports `meta, draw`; options `palette, pilot, reach, speed, seed` [flamethrower.js:meta]
- `meteor.js` — Meteor (one-shot, 272×232): exports `meta, create`; options `palette, stone, rock, seed` [meteor.js:meta]
- `spirit-flame.js` — Spirit flame (loop, 80×124): exports `meta, draw`; options `palette, seed` [spirit-flame.js:meta]
- `torch.js` — Torch (loop, 72×120): exports `meta, draw`; options `palette, wood, iron, seed` [torch.js:meta]

Shared helpers `_lib.js`: `pnoise`, `noiseFor`, `looped`, `flicker`, `hotFirst`, `LAYERS`, `BIG_LAYERS`, `BACK_LAYERS`, `flameTongue`, `flameBlade`, `solid`, `soft`, `firePuff`, `lick`, `smokePuff`, `ember`, `spark`, `drift`, `sparkAt`, `floorLight`, `simDraw`, `burn` [_lib.js]

## Invariants
- Module shape per `createFx` [src/core/fx.js:createFx]: either `draw(p, t, o)` (+ optional `drawBack`) at top level, or `create(o)` returning an instance with `draw`/`drawBack`/`update`; `drawBack` paints the layer behind the actor, `draw` the front.
- `t` passed to draw is `t % meta.duration` for `loop: true`, else clamped to `duration`; one-shots are `done()` at `t >= duration` [src/core/fx.js:createFx].
- `update(dt)` is sub-stepped at ≥120 Hz so simulations are frame-rate independent [src/core/fx.js:createFx].
- Options = `meta.options` defaults overlaid by caller; ramp options of different length are resampled to the default length, so effects index palette steps by number [src/core/fx.js:resolveOptions].
- Random generators are seeded from `o.seed` (12 files); no `Math.random`/`Date.now` in this directory [brazier.js,campfire.js,candle.js, …:o.seed].
- Modules with `meta.actor` get a stock actor in `o.actor` when none is passed (`meta.actor === 2` selects the second stock actor) [src/core/fx.js:resolveOptions].

## Side Effects
- None beyond painting into the supplied painter `p`; modules perform no I/O.

## Verification
- Run: `npm run check`
