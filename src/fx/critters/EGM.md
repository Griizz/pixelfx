# fx/critters

## Overview
Looping animated creatures. Each `<effect>.js` is an effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds drawing/simulation helpers shared only by this category.

## Interface
Effect modules (all export `meta` with `name, desc, tags, size, origin, duration, loop, fps, options`):
- `bat.js` — Bat (loop, 112×80): exports `meta, draw`; options `palette, eyes, seed` [bat.js:meta]
- `bird.js` — Bird (loop, 112×80): exports `meta, draw`; options `palette, breast, seed` [bird.js:meta]
- `butterfly.js` — Butterfly (loop, 128×88): exports `meta, draw`; options `palette, spots, seed` [butterfly.js:meta]
- `eyeball.js` — Eyeball (loop, 96×108): exports `meta, draw, drawBack`; options `palette, flesh, iris, hover, seed` [eyeball.js:meta]
- `fish-school.js` — Fish school (loop, 136×80): exports `meta, draw`; options `palette, stripe, seed` [fish-school.js:meta]
- `flying-skull.js` — Flying skull (loop, 96×132): exports `meta, draw, drawBack`; options `palette, bone, hover, floor, seed` [flying-skull.js:meta]
- `frog.js` — Frog (loop, 112×88): exports `meta, draw, drawBack`; options `palette, belly, seed` [frog.js:meta]
- `ghost.js` — Ghost (loop, 96×100): exports `meta, draw, drawBack`; options `palette, hover, seed` [ghost.js:meta]
- `jellyfish.js` — Jellyfish (loop, 96×120): exports `meta, draw`; options `palette, glow, seed` [jellyfish.js:meta]
- `slime.js` — Slime (loop, 112×88): exports `meta, draw, drawBack`; options `palette, hop, seed` [slime.js:meta]
- `snake.js` — Snake (loop, 136×56): exports `meta, draw, drawBack`; options `palette, belly, seed` [snake.js:meta]
- `wisp.js` — Wisp (loop, 128×104): exports `meta, draw, drawBack`; options `palette, hover, seed` [wisp.js:meta]

Shared helpers `_lib.js`: `shift`, `curve`, `lnoise`, `spring`, `toss`, `Grid`, `Swarm`, `tongue`, `firePuff`, `bubble`, `shadow`, `bounce` [_lib.js]

## Invariants
- Module shape per `createFx` [src/core/fx.js:createFx]: either `draw(p, t, o)` (+ optional `drawBack`) at top level, or `create(o)` returning an instance with `draw`/`drawBack`/`update`; `drawBack` paints the layer behind the actor, `draw` the front.
- `t` passed to draw is `t % meta.duration` for `loop: true`, else clamped to `duration`; one-shots are `done()` at `t >= duration` [src/core/fx.js:createFx].
- `update(dt)` is sub-stepped at ≥120 Hz so simulations are frame-rate independent [src/core/fx.js:createFx].
- Options = `meta.options` defaults overlaid by caller; ramp options of different length are resampled to the default length, so effects index palette steps by number [src/core/fx.js:resolveOptions].
- Random generators are seeded from `o.seed` (12 files); no `Math.random`/`Date.now` in this directory [bat.js,bird.js,butterfly.js, …:o.seed].
- Modules with `meta.actor` get a stock actor in `o.actor` when none is passed (`meta.actor === 2` selects the second stock actor) [src/core/fx.js:resolveOptions].

## Side Effects
- None beyond painting into the supplied painter `p`; modules perform no I/O.

## Verification
- Run: `npm run check`
