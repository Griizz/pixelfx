# src

## Overview
The publishable library: the shared runtime and the effects drawn with it. `package.json` exports `.` → `core/index.js`, `./core/*` → `core/*.js` and `./fx/*` → `fx/*.js`. Effects depend on `core`; `core` does not import `fx`.

## Subdirectories & Boundaries
- core: [./core/EGM.md](./core/EGM.md) - Runtime: seeded math, ABGR colors and ramps, `Painter` over two-buffer frames, particle sims, `createFx`, `composite`, stock actor and rig, `createAct`, `chain`, fonts, backdrops.
- fx: [./fx/EGM.md](./fx/EGM.md) - 244 effect modules in 21 categories, the generated `effects` registry and `categories`.
