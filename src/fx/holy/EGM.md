# fx/holy

## Overview
Holy/healing light effects. Each `<effect>.js` is an effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds drawing/simulation helpers shared only by this category.

## Interface
Effect modules (all export `meta` with `name, desc, tags, size, origin, duration, loop, fps, options`):
- `blessing.js` — Blessing (loop, 80×128 actor): exports `meta, act, drawBack, draw`; options `palette, seed` [blessing.js:meta]
- `divine-shield.js` — Divine shield (loop, 88×84 actor): exports `meta, act, drawBack, draw`; options `palette, radius, seed` [divine-shield.js:meta]
- `feather-burst.js` — Feather burst (one-shot, 160×160): exports `meta, create`; options `palette, glow, seed` [feather-burst.js:meta]
- `halo.js` — Halo (loop, 56×80 actor): exports `meta, act, draw`; options `palette, seed` [halo.js:meta]
- `heal-aoe.js` — Healing ring (one-shot, 256×136): exports `meta, create`; options `palette, reach, seed` [heal-aoe.js:meta]
- `heal.js` — Heal (one-shot, 80×104 actor): exports `meta, act, create`; options `palette, seed` [heal.js:meta]
- `holy-pillar.js` — Holy pillar (one-shot, 192×232): exports `meta, create`; options `palette, shafts, seed` [holy-pillar.js:meta]
- `resurrection.js` — Resurrection (one-shot, 192×160 actor): exports `meta, act, create`; options `palette, ash, seed` [resurrection.js:meta]
- `smite.js` — Smite (one-shot, 224×176): exports `meta, create`; options `palette, stone, seed` [smite.js:meta]
- `sunburst.js` — Sunburst (loop, 128×128): exports `meta, draw`; options `palette, rays, seed` [sunburst.js:meta]

Shared helpers `_lib.js`: `GOLD`, `GREEN`, `ASH`, `shapeOf`, `recolor`, `toneOf`, `oval`, `FAR`, `NEAR`, `feather`, `Feathers`, `plus` [_lib.js]

## Invariants
- Module shape per `createFx` [src/core/fx.js:createFx]: either `draw(p, t, o)` (+ optional `drawBack`) at top level, or `create(o)` returning an instance with `draw`/`drawBack`/`update`; `drawBack` paints the layer behind the actor, `draw` the front.
- `t` passed to draw is `t % meta.duration` for `loop: true`, else clamped to `duration`; one-shots are `done()` at `t >= duration` [src/core/fx.js:createFx].
- `update(dt)` is sub-stepped at ≥120 Hz so simulations are frame-rate independent [src/core/fx.js:createFx].
- Options = `meta.options` defaults overlaid by caller; ramp options of different length are resampled to the default length, so effects index palette steps by number [src/core/fx.js:resolveOptions].
- Random generators are seeded from `o.seed` (10 files); no `Math.random`/`Date.now` in this directory [blessing.js,divine-shield.js,feather-burst.js, …:o.seed].
- Modules with `meta.actor` get a stock actor in `o.actor` when none is passed (`meta.actor === 2` selects the second stock actor) [src/core/fx.js:resolveOptions].

## Side Effects
- None beyond painting into the supplied painter `p`; modules perform no I/O.

## Verification
- Run: `npm run check`
