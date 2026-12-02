# fx/arcane

## Overview
Arcane/magic spells. Each `<effect>.js` is an effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds drawing/simulation helpers shared only by this category.

## Interface
Effect modules (all export `meta` with `name, desc, tags, size, origin, duration, loop, fps, options`):
- `arcane-beam.js` — Arcane beam (loop, 264×100 actor): exports `meta, act, draw`; options `palette, seed` [arcane-beam.js:meta]
- `arcane-missiles.js` — Arcane missiles (one-shot, 240×116 actor): exports `meta, act, create`; options `palette, seed` [arcane-missiles.js:meta]
- `arcane-orb.js` — Arcane orb (loop, 136×112): exports `meta, drawBack, draw`; options `palette, seed` [arcane-orb.js:meta]
- `blink-in.js` — Blink in (one-shot, 136×96 actor): exports `meta, act, actorAlpha, create`; options `palette, seed` [blink-in.js:meta]
- `blink-out.js` — Blink out (one-shot, 136×96 actor): exports `meta, act, actorAlpha, create`; options `palette, seed` [blink-out.js:meta]
- `magic-circle-cast.js` — Magic circle cast (one-shot, 200×220): exports `meta, create`; options `palette, seed` [magic-circle-cast.js:meta]
- `mana-burst.js` — Mana burst (one-shot, 208×150): exports `meta, create`; options `palette, seed` [mana-burst.js:meta]
- `portal.js` — Portal (loop, 152×116): exports `meta, drawBack, draw`; options `palette, width, height, seed` [portal.js:meta]
- `rune-circle.js` — Rune circle (loop, 136×100): exports `meta, drawBack, draw`; options `palette, seed` [rune-circle.js:meta]
- `spell-charge.js` — Spell charge (loop, 120×86 actor): exports `meta, act, draw`; options `palette, seed` [spell-charge.js:meta]
- `star-fall.js` — Star fall (one-shot, 232×172): exports `meta, create`; options `palette, seed` [star-fall.js:meta]
- `time-stop.js` — Time stop (one-shot, 196×136): exports `meta, create`; options `palette, seed` [time-stop.js:meta]

Shared helpers `_lib.js`: `bayer`, `tone`, `mote`, `streak`, `arc`, `drawArc`, `floorRing`, `GLYPHS`, `glyph`, `SIGILS`, `sigil`, `shades`, `squeezed` [_lib.js]

## Invariants
- Module shape per `createFx` [src/core/fx.js:createFx]: either `draw(p, t, o)` (+ optional `drawBack`) at top level, or `create(o)` returning an instance with `draw`/`drawBack`/`update`; `drawBack` paints the layer behind the actor, `draw` the front.
- `t` passed to draw is `t % meta.duration` for `loop: true`, else clamped to `duration`; one-shots are `done()` at `t >= duration` [src/core/fx.js:createFx].
- `update(dt)` is sub-stepped at ≥120 Hz so simulations are frame-rate independent [src/core/fx.js:createFx].
- Options = `meta.options` defaults overlaid by caller; ramp options of different length are resampled to the default length, so effects index palette steps by number [src/core/fx.js:resolveOptions].
- Random generators are seeded from `o.seed` (12 files); no `Math.random`/`Date.now` in this directory [arcane-beam.js,arcane-missiles.js,arcane-orb.js, …:o.seed].
- Modules with `meta.actor` get a stock actor in `o.actor` when none is passed (`meta.actor === 2` selects the second stock actor) [src/core/fx.js:resolveOptions].

## Side Effects
- None beyond painting into the supplied painter `p`; modules perform no I/O.

## Verification
- Run: `npm run check`
