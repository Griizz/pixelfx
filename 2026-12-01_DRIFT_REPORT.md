# EGM Drift Report (2026-12-01)

Scope: the 28 `EGM.md` contracts written by `egm-bootstrap`. Five fresh-context reviewers checked them against the source. Entries marked **fixed** were corrected in the contract after the review. Unmarked entries are code-side notes that need a human decision.

## EGM.md

- The effect module contract said "`draw`/`drawBack` or `create(o)`", which reads as if a module could export only `drawBack`. `loadEffect` requires `draw` or `create` (`tools/lib/fxlib.mjs:40-41`). **fixed**
- "Tool output goes to gitignored `records/`" is true only for the default output. `render.mjs --out` and `act.mjs --out` write elsewhere. **fixed**

## src/EGM.md

No drift detected.

## src/fx/EGM.md

No drift detected.

## src/core/EGM.md

- "No I/O, network, or global state beyond these caches" was wrong. The code has more module-level state:
  - `act.js`: `DUMMY`, `REST_MASK`, `REST_PX`, `NEAREST`.
  - `rig.js`: scratch buffers, the mutable flags `clipBody`, `clipWeapon`, `curFrameIndex`, `curDim` and `onlyPart`, plus `REST_FRAMES` and `CACHE`.

  **fixed**
- The `chain` seed is `(o.seed ?? 1) + i`, not `o.seed + index`. After drawing, `chain` restores `tx, ty, fx, cs, sn, fade, lightK` but not `layer` (`chain.js:15,25`). **fixed**
- Coverage gaps, all **fixed**:
  - The `createFx` instance's `meta`, `options` and `t` getter were not listed.
  - `Painter`'s raw-write and draw methods and its `fade`/`lightK`/`layer` fields were not listed.
  - `Rng`'s methods were not listed.

## tools/EGM.md

No drift detected.
- Code-side note: the header comment of `tools/new.mjs` says it "renders it once". The code only writes the file and prints hints. Either the comment or the code needs updating.

## tools/lib/EGM.md

No drift detected.

## gallery/EGM.md

No drift detected. Minor details the contract leaves out:
- the 0.25×/0.5×/1× playback-speed control
- the reduced-motion tile seeking to 40% of the duration
- the Google Fonts `<link>` kept in `dist/page/index.html`

## src/fx/{arcane,critters,explosions,fire,holy,ice,impacts}/EGM.md

- "Modules with `meta.actor` **and `act`** get a stock actor" was wrong. `resolveOptions` checks only `meta.actor && !opts.actor` (`src/core/fx.js:42`). **fixed** in all seven files.

## src/fx/{lightning,melee,moves,nature,pickups,projectiles,scifi}/EGM.md

No drift detected.

## src/fx/shadow/EGM.md

- `necro-skulls.js` was missing its options (`palette, bone, seed`). **fixed**

## src/fx/spawn/EGM.md

- The seeding invariant cited `[curse.js:create]`, a file in `shadow/`. It now cites `coin-drop.js:create`. **fixed** (this was found during the bootstrap's own verification pass)

## src/fx/status/EGM.md

- Options were missing for `burning`, `confused`, `rage` and `stunned`. **fixed**
- The seeding invariant cited `[curse.js:create]` from `shadow/`. **fixed**

## src/fx/transitions/EGM.md

- `slash-wipe.js` was missing its options (`palette, sparks, seed`). **fixed**
- The `H` export and `screenMeta`'s `bg: "sky"` were not listed. **fixed**
- The seeding invariant cited `[curse.js:create]` from `shadow/`. **fixed**

## src/fx/ui/EGM.md

- Options were missing for `achievement`, `countdown` and `quest-complete`. **fixed**
- The seeding invariant cited `[curse.js:create]` from `shadow/`. **fixed**

## src/fx/water/EGM.md

- The seeding invariant cited `[curse.js:create]` from `shadow/`. **fixed**

## src/fx/weather/EGM.md

- None of the 12 effects listed their options. **fixed**
- "Randomness is hash-based `rand` only" was not exact: `_lib.js:tree` takes an `Rng`. **fixed**
- The seeding invariant cited `[curse.js:create]` from `shadow/`. **fixed**
