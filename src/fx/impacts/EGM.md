# fx/impacts

## Overview
Hit and impact effects. Each `<effect>.js` is an effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds drawing/simulation helpers shared only by this category.

## Interface
Effect modules (all export `meta` with `name, desc, tags, size, origin, duration, loop, fps, options`):
- `blunt-hit.js` — Blunt hit (one-shot, 128×88): exports `meta, create`; options `palette, warm, dust, clod, height, seed` [blunt-hit.js:meta]
- `bullet-impact.js` — Bullet impact (one-shot, 152×100): exports `meta, create`; options `palette, stone, height, seed` [bullet-impact.js:meta]
- `crit-hit.js` — Critical hit (one-shot, 216×136): exports `meta, create`; options `palette, height, aim, seed` [crit-hit.js:meta]
- `ground-slam.js` — Ground slam (one-shot, 288×208): exports `meta, create`; options `palette, stone, reach, seed` [ground-slam.js:meta]
- `heavy-landing.js` — Heavy landing (one-shot, 176×80 actor): exports `meta, act, create`; options `palette, stone, seed` [heavy-landing.js:meta]
- `hit-flash.js` — Hit flash (one-shot, 80×64 actor): exports `meta, act, create`; options `palette, lines, side, seed` [hit-flash.js:meta]
- `hit-spark.js` — Hit spark (one-shot, 136×80): exports `meta, create`; options `palette, height, aim, seed` [hit-spark.js:meta]
- `impact-frame.js` — Impact frame (one-shot, 320×180): exports `meta, create`; options `palette, lines, seed` [impact-frame.js:meta]
- `parry.js` — Parry (one-shot, 200×112): exports `meta, create`; options `palette, height, seed` [parry.js:meta]
- `ricochet.js` — Ricochet (one-shot, 232×84): exports `meta, create`; options `palette, stone, seed` [ricochet.js:meta]
- `shield-block.js` — Shield block (one-shot, 148×104 actor): exports `meta, act, create`; options `palette, sparks, seed` [shield-block.js:meta]

Shared helpers `_lib.js`: `SOOT`, `OUTLINE`, `stone`, `spikes`, `star`, `brokenRing`, `makeCracks`, `drawCracks`, `frontCrescent`, `dustRing`, `rockShape`, `rock` [_lib.js]

## Invariants
- Module shape per `createFx` [src/core/fx.js:createFx]: either `draw(p, t, o)` (+ optional `drawBack`) at top level, or `create(o)` returning an instance with `draw`/`drawBack`/`update`; `drawBack` paints the layer behind the actor, `draw` the front.
- `t` passed to draw is `t % meta.duration` for `loop: true`, else clamped to `duration`; one-shots are `done()` at `t >= duration` [src/core/fx.js:createFx].
- `update(dt)` is sub-stepped at ≥120 Hz so simulations are frame-rate independent [src/core/fx.js:createFx].
- Options = `meta.options` defaults overlaid by caller; ramp options of different length are resampled to the default length, so effects index palette steps by number [src/core/fx.js:resolveOptions].
- Random generators are seeded from `o.seed` (11 files); no `Math.random`/`Date.now` in this directory [blunt-hit.js,bullet-impact.js,crit-hit.js, …:o.seed].
- Modules with `meta.actor` get a stock actor in `o.actor` when none is passed (`meta.actor === 2` selects the second stock actor) [src/core/fx.js:resolveOptions].

## Side Effects
- None beyond painting into the supplied painter `p`; modules perform no I/O.

## Verification
- Run: `npm run check`
