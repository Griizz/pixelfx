# fx/explosions

## Overview
One-shot explosions with smoke/debris sims. Each `<effect>.js` is an effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds drawing/simulation helpers shared only by this category.

## Interface
Effect modules (all export `meta` with `name, desc, tags, size, origin, duration, loop, fps, options`):
- `barrel-explosion.js` — Barrel explosion (one-shot, 300×240): exports `meta, create`; options `palette, barrel, seed` [barrel-explosion.js:meta]
- `big-explosion.js` — Big explosion (one-shot, 360×300): exports `meta, create`; options `palette, stone, seed` [big-explosion.js:meta]
- `cartoon-pow.js` — Cartoon POW (one-shot, 184×144): exports `meta, create`; options `palette, text, seed` [cartoon-pow.js:meta]
- `dirt-explosion.js` — Dirt explosion (one-shot, 260×240): exports `meta, create`; options `palette, fire, seed` [dirt-explosion.js:meta]
- `firework-burst.js` — Firework burst (one-shot, 240×248): exports `meta, create`; options `palette, core, seed` [firework-burst.js:meta]
- `firework-rocket.js` — Firework rocket (one-shot, 300×300): exports `meta, create`; options `palette, tips, seed` [firework-rocket.js:meta]
- `grenade.js` — Grenade (one-shot, 300×200): exports `meta, create`; options `palette, body, seed` [grenade.js:meta]
- `implosion.js` — Implosion (one-shot, 208×184): exports `meta, create`; options `palette, seed` [implosion.js:meta]
- `nuke.js` — Nuke (one-shot, 400×320): exports `meta, create`; options `palette, dust, seed` [nuke.js:meta]
- `plasma-explosion.js` — Plasma explosion (one-shot, 224×200): exports `meta, create`; options `palette, accent, seed` [plasma-explosion.js:meta]
- `small-explosion.js` — Explosion (one-shot, 300×240): exports `meta, create`; options `palette, stone, size, seed` [small-explosion.js:meta]
- `smoke-bomb.js` — Smoke bomb (one-shot, 260×176): exports `meta, create`; options `palette, canister, sparks, seed` [smoke-bomb.js:meta]

Shared helpers `_lib.js`: `OUTLINE`, `SOOT`, `SOOT2`, `stone`, `fireRamp`, `fireBall`, `drawPs`, `draft`, `cull`, `fadeEdges`, `pool`, `haze`, `heatRamp`, `scorch`, `rock`, `glowDome`, `trail`, `drawDirt`, `crater`, `dome`, `lobe`, `Plume`, `Column` [_lib.js]

## Invariants
- Module shape per `createFx` [src/core/fx.js:createFx]: either `draw(p, t, o)` (+ optional `drawBack`) at top level, or `create(o)` returning an instance with `draw`/`drawBack`/`update`; `drawBack` paints the layer behind the actor, `draw` the front.
- `t` passed to draw is `t % meta.duration` for `loop: true`, else clamped to `duration`; one-shots are `done()` at `t >= duration` [src/core/fx.js:createFx].
- `update(dt)` is sub-stepped at ≥120 Hz so simulations are frame-rate independent [src/core/fx.js:createFx].
- Options = `meta.options` defaults overlaid by caller; ramp options of different length are resampled to the default length, so effects index palette steps by number [src/core/fx.js:resolveOptions].
- Random generators are seeded from `o.seed` (12 files); no `Math.random`/`Date.now` in this directory [barrel-explosion.js,big-explosion.js,cartoon-pow.js, …:o.seed].
- Modules with `meta.actor` get a stock actor in `o.actor` when none is passed (`meta.actor === 2` selects the second stock actor) [src/core/fx.js:resolveOptions].

## Side Effects
- None beyond painting into the supplied painter `p`; modules perform no I/O.

## Verification
- Run: `npm run check`
