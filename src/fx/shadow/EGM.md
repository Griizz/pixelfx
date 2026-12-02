# Shadow Effects

## Overview
Dark-magic / void effects (black holes, curses, tendrils, skulls). Leaf category of `src/fx`: each `*.js` (except `_lib.js`) is one effect module consumed by `createFx` in `src/core/fx.js`; `_lib.js` holds shared helpers and is not an effect.

## Interface
- Effect module shape [../../core/fx.js:createFx]: `meta` (name, desc, tags, size, origin, duration, loop, fps, options) plus either `create(o)` → `{update?, drawBack?, draw}` or top-level `drawBack(p,t,o)` / `draw(p,t,o)`. Optional `act` (actor poses/hits) and `actorAlpha(t)`.
- `black-hole.js` — Black hole: A tilted disk of banded rings turns round a black hole. exports `meta, drawBack, draw`; size [184, 132], 4s, loop; options `palette, rock, seed` [black-hole.js:meta]
- `curse.js` — Curse: Wisps gather over the head. exports `meta, act, create`; size [112, 124], 3.4s, one-shot; options `palette, bone, seed` [curse.js:meta]
- `dark-explosion.js` — Dark explosion: Motes swirl into a pulsing core. exports `meta, create`; size [280, 248], 3.8s, one-shot; options `palette, seed` [dark-explosion.js:meta]
- `eclipse.js` — Eclipse: A black moon over the sun. exports `meta, drawBack, draw`; size [160, 144], 4s, loop; options `palette, pearl, seed` [eclipse.js:meta]
- `grasping-hands.js` — Grasping hands: Shadow arms burst up out of a dark pool with a splash. exports `meta, create`; size [200, 116], 3.1s, one-shot; options `palette, seed` [grasping-hands.js:meta]
- `hex-sigil.js` — Hex sigil: A burning pen traces a cursed sigil in the air. exports `meta, create`; size [168, 128], 4.2s, one-shot; options `palette, seed` [hex-sigil.js:meta]
- `life-steal.js` — Life steal: A target on the right is struck and bleeds red orbs. exports `meta, act, create`; size [184, 100], 2.2s, one-shot; options `palette, dark, seed` [life-steal.js:meta]
- `necro-skulls.js` — Necro skulls: Spectral skulls circle a cold green flame on a tilted orbit. exports `meta, drawBack, draw`; size [136, 116], 3s, loop; options `palette, bone, seed` [necro-skulls.js:meta]
- `shadow-flames.js` — Shadow flames: Inside-out fire on the floor. exports `meta, drawBack, draw`; size [104, 112], 2.4s, loop; options `palette, seed` [shadow-flames.js:meta]
- `shadow-tendrils.js` — Shadow tendrils: A dark pool opens on the floor. exports `meta, create`; size [208, 130], 3.2s, one-shot; options `palette, seed` [shadow-tendrils.js:meta]
- `soul-drain.js` — Soul drain: Pale souls are torn loose on the right and dragged down a funnel of streaks into a black crystal vessel. exports `meta, drawBack, draw`; size [208, 120], 3.2s, loop; options `palette, soul, seed` [soul-drain.js:meta]
- `void-orb.js` — Void orb: A black orb hangs in the air. exports `meta, drawBack, draw`; size [168, 160], 3.2s, loop; options `palette, seed` [void-orb.js:meta]
- `_lib.js` helpers:
  - `VOID` — 8-step void palette ramp (default `palette`) [_lib.js:VOID]
  - `unlight` — strip light inside a box where `dark(x,y)`; call last so black shapes stay black [_lib.js:unlight]
  - `ringFast` — thin ring visiting only band pixels [_lib.js:ringFast]
  - `ringLight` — light hugging a circle, optional `keep` mask [_lib.js:ringLight]
  - `halo` — light ring round a black disc [_lib.js:halo]
  - `blackStar` — black star shape [_lib.js:blackStar]
  - `inStar` — point-in-star test [_lib.js:inStar]
  - `attract` — swirling pull of particles toward a point [_lib.js:attract]
  - `PK` — puff kinds [_lib.js:PK]
  - `Puffs` — lit smoke / violet flame puff particles [_lib.js:Puffs]
  - `shard` — obsidian sliver draw [_lib.js:shard]
  - `Drops` — ink drop particles [_lib.js:Drops]
  - `floorPool` — dark floor pool with ripples [_lib.js:floorPool]

## Invariants
- Options = `meta.options` merged with caller options; ramp options are refit to the default length [../../core/fx.js:resolveOptions].
- `t` passed to draw is wrapped modulo `duration` for loops and clamped to `duration` for one-shots [../../core/fx.js:createFx].
- `update` is stepped at ≥120 Hz regardless of caller frame rate [../../core/fx.js:createFx].
- No `Math.random` in this directory; randomness uses seeded `Rng`/noise driven by `o.seed` or fixed seeds (e.g. `new Rng(o.seed)`) [curse.js:create].
- `unlight` must run after all glow/spark draws in a box, else black shapes get lit [_lib.js:unlight].

## Side Effects
- None outside the painter/frame passed in; effects only draw into `p` and mutate their own instance state.

## Verification
- Run: `npm run check`
