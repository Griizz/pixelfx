# Pixel Effects Baked on Demand, with a Fast Live Painter

* **Author:** griizz
* **Date:** 2026-12-01

## Overview

The game vsurrivor+towerdefense (Godot 4.7, Forward+, Rust through godot-rust 0.5.6) draws explosions as pixel art painted in code. The author wants these effects to stay dynamic: pixel-exact at any radius, coloured at run time, varied by seed, and changed by mods and artifacts during a run. He also wants thousands of them on screen. Painting every live blast on the CPU every frame cost 0.12 ms per blast, which holds about 83 blasts in a 10 ms frame.

The refined concept has two parts.

**A fast live painter.** The existing CPU painter, reworked so that it draws the same pixels 2.3 times faster on one thread and about 13 times faster on 16 threads. The effect code that agents write stays as it is: Rust code that spawns particles and draws shapes through the painter.

**Sprite sheets baked on demand.** The first time a blast of a given effect, radius, colour and mod set appears, the live painter bakes it on worker threads into three sheets (ground, front, light) for about four seeds. Until the sheets are ready, that blast is painted live. After that, every blast of that kind is three textured quads and picks one of the seeds at random. When a mod or artifact changes the size or colour, a new set is baked once.

The live painter therefore has three jobs: it bakes the sheets, it covers a blast while its sheets are being baked, and it draws effects that cannot be baked because their shape depends on the game each frame (chain lightning between moving enemies, trails, beams).

The users are the author, and the AI agents who write effects. For agents nothing changes in how an effect is written.

How the concept got here: three GPU designs were reviewed by seven lenses each and none survived whole (see "Alternatives Weighed"). The author then asked for the cost of a single effect to be cut first. Measurements, not a further review, produced this concept. **It has not been through a multi-lens review.**

Paths used below:

* `game/…` is under `/home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-pixel-fx/`. Line numbers refer to commit `3a7b3d2`. Another agent is changing that worktree.
* `evidence/…` is `brainstorm_evidence/` next to this brief, in `/home/griizz/projects/games/tools/pixelfx/`.
* `concepts_research.md` is next to this brief.

## Update 2026-12-02: decisions and proof of concept

This section is newer than the rest of the brief and wins where they disagree.

### What changed in the game

* The Rust painter and `--pixelfx` were removed from the game by commit `acc0427`. `game/rust/src/pixelfx/` at commit `3a7b3d2` no longer exists on `main`; the worktree `feature-pixel-fx` is gone.
* The game plays explosions from sheets baked ahead of time by `art/pixel/bake.mjs` from `art/pixelfx/src/fx/combat/explosion.js`: 17 kinds, 10 radii, 3 variants, 30 frames per second, scaled to the blast's radius. One sheet per blast; light is baked in and reaches about 1.05 times the radius.
* The art grid is 1280×720, one art pixel per logical pixel. Blast radii are 15 to 72 art pixels.
* The game runs fullscreen and scales the canvas in steps of 0.5, so quads are rasterised at the screen's resolution.

### Decisions by the author

* The proof of concept is judged in the game, against the sheets it plays today, with the same weapons and artifacts. The author judges the look by eye.
* **Streamed bake replaces the live cover.** The first blast of a kind, radius and variant starts a bake. Its first frame is painted at once on the main thread; the rest are painted on a worker thread and uploaded as they arrive. The blast plays from its sheet from the first frame, so there is no switch from live to baked.
* Baking while the game runs stays. Baking when a weapon changes is the same code called earlier and has lower priority for this game.
* 30 and 60 frames per second are both tried.
* The live painter in the frame (chain lightning, trails, beams) is not part of the proof of concept.

### What was built

In the worktree `/home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-fx-bake/` (branch `feature/fx-bake` off `main` at `2e2147f`, not committed):

* `rust/src/pixelfx/`: the painter from `evidence/pfx-opt/`, and `explosion.js` ported to Rust. A test compares its frames with the sheets on disk for all 17 kinds at radii 10, 24, 48 and 96, every variant: 78 million pixels, none differ.
* `rust/src/pixelfx/bake.rs`: bakes a blast frame by frame at any whole radius, as one sheet (the look of today's sheets) or as ground, front and light.
* `rust/src/fxbake.rs`: the cache. A sheet's texture is created on the GPU without data; each frame is uploaded on its own and copied into its cell on the GPU. It is drawn by the game's existing sheet code, in order with the other effects. This replaced the planned array texture and `MultiMesh`, which would have needed a shader and its own draw order.
* Launch flags: `--fx-bake` (one sheet), `--fx-bake=layers` (three passes, light added on top), `--fx-fps=60`, `--fx-stats` (a line of costs every 5 s), `--fx-storm=N` (N blasts a second of every kind and size, the same every run).

### What was measured

On the author's desktop (Ryzen 7 7800X3D), in the game's test mode with no weapons, in a 1280×720 window rendered off screen. "Effects CPU" is the time in the game's effect code per frame; GPU is Godot's measured render time of the viewport.

Steady state, every sheet already loaded or baked:

| Blasts alive | Path | Effects CPU | GPU |
|---|---|---|---|
| about 380 | Today's sheets | 0.09 ms | 0.16 ms |
| about 380 | Baked, one sheet | 0.09 ms | 0.16 ms |
| about 380 | Baked, three layers | 0.25 to 0.32 ms | 0.28 ms |
| about 1,900 | Today's sheets | 0.39 ms | 0.36 ms |
| about 1,900 | Baked, one sheet | 0.50 to 0.60 ms | 0.44 ms |
| about 1,900 | Baked, one sheet, 60 fps | 0.45 to 0.52 ms | 0.46 ms |
| about 1,900 | Baked, three layers | 1.13 ms | 0.86 ms |

First 5 seconds, while sheets are loaded or baked (the storm asks for all 408 combinations of kind, radius and variant):

| Blasts a second | Path | Worst frame, effects CPU | Notes |
|---|---|---|---|
| 40 | Today's sheets | 31.6 ms | Loading sheets from disk |
| 40 | Baked, one sheet | 0.7 ms | 120 sheet sets; first frame 0.4 ms; a whole sheet within 81 ms |
| 40 | Baked, three layers | 1.8 ms | 109 sheet sets |
| 300 | Today's sheets | 257 ms | |
| 300 | Baked, one sheet | 6.8 ms | 408 sheet sets, 6.1 ms of it upload |
| 300 | Baked, one sheet, 60 fps | 13.6 ms | |
| 300 | Baked, three layers | 65 ms | |
| 1,500 | Today's sheets | 601 ms | |
| 1,500 | Baked, one sheet | 125 ms | 110 ms of it upload; a whole sheet took up to 342 ms |
| 1,500 | Baked, three layers | 386 ms | |

Texture memory for all 408 sheet sets: 769 MiB as one sheet at 30 fps, 1,458 MiB at 60 fps, 2,306 MiB as three layers. Frames are not trimmed.

Pictures of the same blasts on the three paths: `evidence/poc/storm40_old_one_three.png` and `evidence/poc/zoom_old_one_three.png` (left to right: today's sheets, baked as one sheet, baked as three layers).

### What the proof of concept shows and what is open

* Baking at the blast's own radius while the game runs works, and the baked blast is the one `bake.mjs` would write for that radius.
* Once baked, a blast costs about what a sheet from disk costs: the same at 380 blasts alive, 1.2 to 1.5 times as much at 1,900 (cause not looked into). Three layers cost about three times a sheet from disk.
* The first use of a sheet is cheaper baked than loaded from disk.
* **Open: memory.** There is no limit and no eviction. Trimming frames to what they draw is not built.
* **A budget for uploads per frame was tried** (`--fx-upload-ms=N`; frames over it wait for the next game frame, a frame of each sheet in turn). At 300 blasts a second with all 408 sheet sets new, the worst frame's upload fell from 7.8 ms to 1.0 ms (budget 1 ms) and 3.3 ms (budget 3 ms); a whole sheet then took up to 353 ms and 95 ms instead of 84 ms. At 1,500 a second a 1 ms budget stretched a whole sheet to 1.8 s, longer than a blast plays. The worst frame stayed at 23 ms with or without a budget there: it is the first frames of many new sheets painted in one game frame, not the upload. The worst frames vary a lot from run to run (27 ms and 125 ms without a budget at 1,500 a second).
* **Only one upload route was built:** each frame through a small texture, copied on the GPU into the sheet. An array texture with a layer per frame, and one upload of the whole sheet, were not built and not compared.
* **With real weapons the load is small.** Test mode with mortar, cluster bomb and missile launcher, Volatile and Wide Blast, 25 s: about 2 blasts a second, 8 sheet sets in 14 MiB (9 sets in 44 MiB as three layers), first frame at most 0.46 ms, a whole sheet within 53 ms, at most 0.27 ms of upload in a frame (0.67 ms as three layers).
* **A storm of few different blasts** (`--fx-storm-looks=6`: a new kind and radius joins every 0.1 s; the run had 4 different ones, 12 sheet sets, 26 MiB as one sheet and 77 MiB as three layers). Worst frame of the effect code in the first 5 seconds, at 300 and at 1,500 blasts a second: today's sheets 24 ms and 25 ms, baked as one sheet 1.1 ms and 1.1 ms, baked as three layers 2.4 ms and 3.0 ms. First frame at most 0.6 ms, a whole sheet within 69 ms, at most 0.9 ms of upload in a frame (2.6 ms as three layers). The 408-set storm above is a worst case that a fight does not produce.
* **Open: bakes share the thread pool with the game's projectiles.** Not measured together.
* **Open: the look of three layers.** The light is added on the GPU and is not snapped to the palette, so glows are smooth where today's are banded. The author has to judge it.
* **Not measured:** fullscreen at 1440p or 4K, a real endless run, and drawing into a 1280×720 `SubViewport`. With one sheet per blast the quads are the size of today's, so a `SubViewport` only matters for a design with wide light.

## Analysis

### What was measured

All figures are from a standalone copy of the game's effect code (`evidence/pfx-opt/`, run with `cargo run --release`), on a Ryzen 7 7800X3D (8 cores, 16 threads), 640×360 effect grid, 60 Hz. Nothing was measured inside the game.

Where the time went in the game's painter (32 live blasts, radius 20):

| Part | Share of paint time |
|---|---|
| Smoke | 49 % |
| Scorch | 20 % |
| Fire | 18 % |
| Flash | 9 % |
| Sparks, shrapnel, ring | 4 % |

The live painter, per frame, against the committed code:

| Live blasts | Radius | Committed | 1 thread | 16 threads | Per blast, 16 threads |
|---|---|---|---|---|---|
| 1 | 20 | 0.29 ms | 0.055 ms | 0.079 ms | 0.079 ms |
| 32 | 7.5 | 0.78 ms | 0.41 ms | 0.21 ms | 0.0066 ms |
| 32 | 20 | 4.16 ms | 1.73 ms | 0.59 ms | 0.018 ms |
| 32 | 30 | 9.98 ms | 3.75 ms | 1.01 ms | 0.032 ms |
| 400 | 20 | 42.0 ms | 19.1 ms | 3.35 ms | 0.0084 ms |
| 1,000 | 20 | 101.9 ms | not run | 7.46 ms | 0.0075 ms |

The output of the reworked painter shows no visible difference from the committed one in seven test scenes, including one with random radii and origins past every frame edge.

Thread scaling at 400 blasts: 19.3 ms on 1 thread, 4.6 ms on 8, 3.8 ms on 12, 3.3 ms on 16.

One bake (ground, front and light for one seed, 30 frames per second, one worker thread):

| Blast radius | One bake | All 4 seeds ready after | Memory for 4 seeds |
|---|---|---|---|
| 8 | 0.9 ms | 1.6 ms | 0.5 MiB |
| 12 | 1.4 ms | 2.3 ms | 1.3 MiB |
| 20 | 3.4 ms | 4.7 ms | 3.6 MiB |
| 30 | 7.7 ms | 10.6 ms | 8.4 MiB |
| 45 | 18.4 ms | 20.3 ms | 19.2 MiB |

A simulated fight (6 weapons with radii 8 to 40, a random seed per blast):

| Blasts alive | Painted live while sheets baked | CPU per frame once baked | Cache |
|---|---|---|---|
| 400 | 43 of 1,500 | 0.004 ms to list 748 quads | 24 sheet sets, 32 MiB |
| 2,000 | 67 of 7,499 | 0.023 ms to list 3,745 quads | 24 sheet sets, 32 MiB |

### How the live painter got faster

All of these keep the pixels identical (`evidence/faster_painter_threads.patch`, against `game/rust/src/pixelfx/painter.rs` and `explosion.rs`):

* Shapes fill each row from the left edge to the right edge of the shape. Before, every pixel of the bounding box was tested.
* Fire circles are plain row fills. Smoke blended over an empty pixel skips the division.
* The scorch's set of pixels and each pixel's random number are worked out once per blast, not every frame.
* Glows skip the outer part that is too faint to add anything.
* Clearing and compositing touch only the box that was drawn in.
* The frame is cut into horizontal bands, one per thread. Every thread paints every blast in the same order, clipped to its band, so the picture equals the single-thread one. Compositing runs across threads as well.

### How baking on demand works

Built in `evidence/sheets.rs`, measured with `evidence/bench_sheets_main.rs`:

* **Key:** radius in whole effect pixels, colour, seed number. Mods that change the look have to become part of the key.
* **Three sheets per key,** so that overlapping blasts look as they do live: ground (scorch and smoke), front (fire, sparks, ring, flash) and light. They are drawn in three passes over all blasts: every ground, then every front, then every light with additive blending.
* **A cache.** A request for a missing key starts a bake on a worker thread and returns nothing; the caller paints that blast live. Finished bakes are taken in once per frame.
* **Frames are trimmed** to the pixels they draw. Packing them into a texture and drawing the quads is not built.

### Risks and gaps

Ordered by how much they can hurt.

1. **Nothing is measured on the GPU or inside the game.** The CPU figure for baked blasts is the work to decide which quads to draw. Drawing them in three passes is unbuilt. The other agent's branch draws one quad per blast from sheets and a code comment claims 512 blasts for about 0.1 ms of CPU and 0.35 ms of GPU; that figure was not verified (`evidence/worktree_note.md`).
2. **The baked picture was not compared with the live one.** The three passes follow the painter's order, but the GPU blends smoke with its own formula, and light in the live painter loses a fraction on every addition. Small differences where blasts overlap are likely.
3. **Memory grows with radius squared, and light is most of it,** because light reaches three times the blast radius. One weapon at radius 45 needs 19 MiB for four seeds. There is no size limit and no eviction yet.
4. **Every blast from one sheet is the same picture.** Variety comes only from the number of seeds baked. Mirroring or rotating a sheet is not a clean substitute: each fireball's bright core is drawn up and to the left (`game/rust/src/pixelfx/explosion.rs:227-229`), so a turned blast is lit from a different side than its neighbours.
5. **The thread figures assume the effects get every core.** The game uses all cores for projectiles already (`game/rust/Cargo.toml`, `rayon`). Whether the two compete was not measured.
6. **With few blasts, threads cost more than they save:** one blast takes 0.079 ms on 16 threads and 0.055 ms on one. No rule for small counts exists.
7. **Sheets play in steps of 1/30 s.** Baking at 60 frames per second doubles bake time and memory.
8. **Cost of the live painter still follows area.** A radius-30 blast costs about four times a radius-20 one.
9. **The scorch cache holds for one origin per blast.** It is filled on first use and assumes the blast does not move.
10. **Not compiled in the game.** `composite` now needs the same output buffer every frame and a mutable frame; `layer.rs` and `sheet.rs` in the game call it.
11. **What was tried and left out:** keeping light as floats so the glow loop handles several pixels at a time. It gained about 15 % and changed about 4 % of the pixels visibly (`evidence/pfx-opt/float_light_version/`).

### Earlier review findings that still apply

From the three review rounds (`evidence/concepts_brief_round1.md`, `_round2.md`, `_round3.md`):

* The real load is unknown. No endless run was ever counted; "thousands" is a wish (round 3, R3-B4).
* 2,000 blasts of radius 20 cover every cell of the 360×360 play area about 19 times. No renderer can show that as separate blasts (round 2, R2-B1).
* No launch flag selects the drawer, and the texture flash for a blast draws whatever the flags say (`game/rust/src/lib.rs:636-641`; round 3, R3-M11).
* Agents need a command that writes pictures of an effect. Godot's `--headless` mode cannot render: checked on Godot 4.7.2, a `SubViewport` image cannot be read under `--headless`. The CPU painter can write pictures without Godot, which this concept keeps.
* Nobody owns the clock that effects read; the game's effects advance during reward picks while the battle stands still (round 3, R3-M9).

### Ideal Final Result

* An agent writes an effect once, as painter code. The same code bakes sheets, paints live and renders preview pictures.
* A blast that has been seen before costs three quads. A blast that is new costs one bake, off the main thread, and nothing is visible of the switch from live to baked.
* The cost per frame depends on how many different effects appear, not on how many are alive.
* Memory has a ceiling, and what is evicted is what has not been used.
* Effects that depend on the game each frame are painted live, on all cores, and are few and thin.

## Goals vs. Non-Goals

* **In-Scope Goals:**
  * Explosions that are pixel-exact at any radius, coloured at run time, varied by seed and changed by mods and artifacts, at a CPU cost that does not grow with the number alive.
  * Sheets baked on demand on worker threads: ground, front and light, about four seeds per key, one picked at random per blast.
  * The fast, multi-threaded live painter in the game, as baker, as cover while a bake runs, and for effects that cannot be baked.
  * Three draw passes in Godot (ground, front, light added on top), measured on the GPU.
  * A cache with a memory limit and eviction.
  * A count of the real load in endless runs.
  * Effects written by AI agents as painter code, with previews rendered on the CPU.
* **Out-of-Scope Non-Goals:**
  * Baking every combination of size, colour and seed ahead of time.
  * Fixed baked sizes scaled to other radii, which changes the size of the pixels.
  * A GPU renderer that computes effects in shaders (the three reviewed concepts).
  * Carrying over any of the 244 JS effects; identical pixels for one seed on every GPU; a target frame rate.
  * Platforms other than Godot 4.7 Forward+ on desktop; a shared library before this works in the game.

## Alternatives Weighed

### Rejected during ideation

* **Sprite sheets baked ahead of time, the JS library's own route into Godot.** Rejected by author: sizes and colours change with mods and artifacts during a run, and baking every combination is too complicated. Baking on demand replaces it.
* **Sheets at five fixed radii, scaled to the blast's radius** (what the other agent's branch draws, `evidence/worktree_note.md`). Rejected by author: scaling changes the size of the pixels; effects must be pixel-exact at any size.
* **Mirrored and rotated copies of one sheet for variety.** Not chosen: fireballs are lit from the upper left, so turned copies are lit from the wrong side. Several seeds are baked instead.
* **Light kept as floats in the live painter.** Not chosen on measurement: about 15 % faster, about 4 % of pixels visibly different.
* **The straight Rust port of the CPU painter, as it is in the game.** Rejected on measurement: 0.12 ms per live blast.
* **Round 1 concept: one instanced draw call per effect kind, shapes and motion computed on the GPU.** Set aside by author after its review found about 80 million shader runs per frame at 2,000 blasts with no measured GPU time, and no way to keep draw order.
* **Round 2 concept: one shader run per cell that loops over the effects listed for the cell's tile, with a cap per tile.** Set aside by author after its review found that the cap drops 75 % to 90 % of the entries at 2,000 blasts and that the approach cannot draw today's fireballs.
* **Round 3 concept: screen-wide layers per component type, each a summed field.** Set aside after its review found that summed fire loses each fireball's shape, heat and weapon colour. One part held up in review and is not part of this concept: light as one coarse summed layer.
* **Carrying the 244 JS effects over, or keeping JS as the language effects are written in.** Rejected by author: none of the effects have to carry over.
* **One effect cell per screen pixel, or a fixed cell size.** Rejected by author: the cell grows with the output resolution and must never be so small that the pixel look is lost. A 640×360 grid over the game's 1280×720 view gives cells of 3, 4 and 6 screen pixels at 1080p, 1440p and 4K.

### Open, undecided

* **One light sheet in a smaller format.** Light is most of the memory. A single-channel sheet tinted at draw time, or light at half size, would cut it. Not tried.
* **Palette sheets recoloured in a shader,** so that colour leaves the key. The effect mixes colours continuously for smoke (`game/rust/src/pixelfx/explosion.rs:193`), so this needs a check.
* **Single-thread painting below a small blast count,** to avoid the thread hand-off.
* **Light as one coarse summed layer for the live path** (round 3, R3-M1). Only matters if many blasts stay live.

## Key Decisions & Staging for Next Steps

### Decisions

Confirmed by the author:

* Effects stay dynamic: pixel-exact at any radius, colour at run time, seeds for variety, changed by mods and artifacts.
* Sheets are baked on demand, not ahead of time, and regenerated once when an effect changes.
* Three sheets per effect: ground, front, light. About four seeds, one picked at random per blast.
* The live painter stays, runs on all cores, and paints a blast until its sheets are ready.
* Agents write effects as painter code. A preview is required.
* Godot 4.7, Forward+, desktop. The code lives in the game repo.

Fixed by measurement:

* Bake at 30 frames per second, radius rounded to whole effect pixels.
* The reworked painter replaces the committed one; its output is the same.

### Order of work

1. **Apply the painter patch in the game** (`evidence/faster_painter_threads.patch`), adapt `layer.rs` to paint in bands as `evidence/threads_example_mod.rs` shows, and confirm it compiles and looks the same. Coordinate with the agent working in that worktree.
2. **Add the cache and baker** (`evidence/sheets.rs`). Replace the fixed-size sheets in the branch.
3. **Build the three draw passes in Godot:** pack trimmed frames into textures, draw ground, front, and light with additive blending. Measure GPU and CPU time in the game with 400 and 2,000 blasts.
4. **Compare pictures:** the same blasts painted live and drawn from sheets, alone and overlapping.
5. **Give the cache a memory limit** and evict what was used longest ago. Decide the limit from step 3.
6. **Count the real load:** log every blast with time, position, radius and weapon in endless runs.
7. **Measure the painter together with the game's own multi-threaded work,** and add the single-thread rule for small counts.
8. **Paint the first effect that cannot be baked** (chain lightning between moving enemies) with the live painter.

### Open questions

1. How do mods and artifacts enter the cache key: as named fields, or as a hash of the effect's parameters?
2. How much memory may the cache use, and may a blast fall back to live painting when its sheets were evicted?
3. Is 30 frames per second acceptable for baked effects, or must they play at 60?
4. Are four seeds enough variety, and is the number the same for small and large blasts?
5. Must baked and live blasts look identical, or is "no visible switch" enough?
6. Which flag selects the drawer, and is the texture flash switched off when this path draws a blast?
7. Which clock do effects read, and do they stop during reward picks?
8. Does the fresh session review this concept with the seven lenses before building, or build step 1 to 3 first and review with numbers?

### Files a fresh session needs

* `concepts_research.md`: measurements of the JS library and the game's port, Godot facts with sources, the three reviewed GPU options.
* `evidence/pfx-opt/`: the standalone benchmark crate. `src/reference/` is the committed painter, `src/pixelfx/` the threaded one with `sheets.rs`, `single_thread_version/` the same without threads, `float_light_version/` the rejected variant.
* `evidence/faster_painter.patch` and `evidence/faster_painter_threads.patch`: the painter changes against commit `3a7b3d2`.
* `evidence/sheets.rs`, `evidence/threads_example_mod.rs`, `evidence/bench_main.rs`, `evidence/bench_sheets_main.rs`.
* `evidence/concepts_brief_round1.md`, `_round2.md`, `_round3.md`: the three reviewed concepts with all findings.
* `evidence/pfx-game-perf.md`, `evidence/worktree_note.md`: the game agent's benchmark notes and what its branch was doing.
