# GPU Pixel Effects: Proof of Concept in vsurrivor+towerdefense

* **Author:** griizz
* **Date:** 2026-12-01

## Overview

The concept tests one question inside the game vsurrivor+towerdefense: can effects with the level of detail of the pixelfx library be drawn live, by the thousand, during play?

The proposed mechanism: the CPU writes one small record per live effect (kind, position or tracked anchors, radius, palette, seed, start time) into a data texture. One instanced draw call per effect kind lets the GPU compute each shape and its motion as a formula of time and fill it into an effect grid of about 640x360 cells. Stage 1 builds the explosion and repeats it by the thousand. Stage 2 adds chain lightning, projectile trails, death bursts and muzzle flashes and compares the cost with today's CPU port. AI agents write each kind as a shader function on a shared library and preview it through Godot.

The users are the author, who needs a pass or fail answer on his own machine, and the AI agents who will write the effect kinds. The value is the answer itself: today's CPU port costs 0.12 ms per live blast and is capped at 32 blasts, so it cannot reach the wanted scale.

Seven review lenses read the concept against the game code, the JS library and the two measurement notes. Their findings follow.

Path notation used below:

* `game/…` means a path under `/home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-pixel-fx/`.
* `concepts_research.md` and `docs/AUTHORING.md` are under `/home/griizz/projects/games/tools/pixelfx/`.
* `/tmp/pfx-game-perf.md` is the game's benchmark note.

## Analysis

The reviewers found 6 blockers, 10 major findings and 6 minor findings after merging overlaps. The lens names are `egm-design`, `egm-codebase-details`, `egm-zoom-out`, `egm-comprehension`, `egm-implementation-readiness`, `egm-structural` and `egm-inventive-catalyst`.

### The central contradiction

`egm-inventive-catalyst` names it: the concept wants full freedom per effect (tracking, a new shape every time, high detail) and close to zero CPU work per frame, inside one fixed GPU pass per kind. Most findings below are places where these two wishes meet.

### Blockers

**B1. The GPU fill cost for 2,000 effects has no estimate, and it depends on a choice the concept leaves open.** (`egm-design`; also `egm-inventive-catalyst`, `egm-zoom-out`)

* Cost follows pixel area, not effect count (`concepts_research.md:79`, `:132`). A radius-20 blast visits about 40,000 cells per frame. The flash light has three times the blast radius (`game/rust/src/pixelfx/explosion.rs:269`).
* 2,000 such effects are about 80 million shader runs per frame on a grid of only 230,400 cells: roughly 350 layers drawn over each other. The research estimate that calls the load "within reach" covers 400 blasts at 60 frames per second (`concepts_research.md:99`), about one thirtieth of this.
* The concept does not say what one instance is. If one quad covers a whole effect and its shader loops over the effect's roughly 55 particles (`concepts_research.md:99`), every cell pays for all 55. If one instance is one particle or shape, there are about 300,000 instances per frame, and the per-particle work moves to the vertex shader.
* Needed before stage 1: the instance unit (per effect or per shape), a fill budget in cells per frame, and GPU time measured at 500, 1,000 and 2,000 blasts of radius 7.5, 20 and 30 (the range in `/tmp/pfx-game-perf.md:44`).
* Pattern suggested by `egm-inventive-catalyst` (segmentation): draw `effects × N` instances, where N is a fixed particle count per kind. The vertex shader derives the effect and the particle from the instance number, and each particle's start values from a hash of seed and particle number. The CPU still writes one record per effect, and each quad covers only its own shape. Trade-off: a fixed particle count per kind, and more vertices.
* Second pattern (preliminary action): put glow falloff, ramps and dither into lookup textures loaded once, so the fragment shader does no square roots or noise.

**B2. The stress scene behind the pass line does not exist and cannot be repeated.** (`egm-codebase-details`, `egm-implementation-readiness`; also `egm-structural`, `egm-comprehension`, `egm-design`)

* Endless mode caps enemies at 350 (`game/rust/src/endless.rs:34`). The pass line asks for 400.
* No launch flag starts a fixed scene (`game/rust/src/lib.rs:96-111`). Endless mode draws random numbers from Godot's unseeded `randf()` (`game/rust/src/lib.rs:11`, `:790`, `:802`), so two runs give different crowds.
* An endless run was never instrumented (`/tmp/pfx-game-perf.md:41-45`).
* Needed: a scripted scene with a fixed seed, loadout, spawn script, warm-up and duration, started by its own launch flag, with the enemy cap raised for that scene only. The same scene must run on every drawing path that is compared.

**B3. The pass line cannot be measured with what the game has.** (`egm-codebase-details`; also `egm-comprehension`, `egm-design`, `egm-implementation-readiness`, `egm-structural`, `egm-zoom-out`, `egm-inventive-catalyst`)

* The only timing in the game is the worst frame `delta` per second (`game/rust/src/lib.rs:490-497`). Nothing records GPU time, effect time on the main thread or the number of live effects.
* "Holds the display's refresh rate" names no rate. The budget is 16.7 ms at 60 Hz and 6.9 ms at 144 Hz. VSync is on (`game/godot/project.godot:13`), so the frame rate shows only that a frame fit, not how much time was left.
* "Under 1 ms of effect work on the main thread" does not say what is timed: record writes, anchor lookups, the texture upload, the instance-count update.
* `egm-zoom-out` adds that the 1 ms CPU line is close to met already under the write-once model (estimate under 0.1 ms for 400 blasts, `concepts_research.md:92`). The unknown is GPU time, and the pass line does not mention it.
* Needed: the refresh rate in Hz; a timed span around all effect work on the main thread; GPU time from `RenderingServer.viewport_set_measure_render_time` and `viewport_get_measured_render_time_gpu`; one run with VSync off to measure the margin and one with VSync on for pass or fail; average, 99th percentile and worst frame over a fixed window; results written to a file an agent can read.

**B4. Agents have no way to see their own work.** (`egm-comprehension`; also `egm-structural`, `egm-design`, `egm-implementation-readiness`, `egm-codebase-details`, `egm-inventive-catalyst`)

* The method the look comes from depends on rendering frames to files and looking at them: render a contact sheet, fix the worst thing, render again, three rounds minimum, then run a check (`docs/AUTHORING.md:196-213`).
* The concept says only that the preview "may depend on Godot". An agent cannot watch a window. The research already warns that a GPU-only renderer breaks this loop unless frames can be written to PNG without a person watching (`concepts_research.md:137`).
* Godot's `--headless` mode cannot render. Checked on Godot 4.7.2: a script that reads a `SubViewport` image under `--headless` gets no image and an error from the dummy texture storage (`servers/rendering/dummy/storage/texture_storage.h`). The preview therefore needs a session with a real renderer: a window, or `--write-movie` to a PNG sequence, started from a shell that can reach the display.
* A shader that fails to compile draws nothing and only logs a message. The agent needs that message and a failing exit code.
* Needed as a stage 1 deliverable: one command that takes kind, seed, radius, palette and a list of times, writes a PNG contact sheet and the kind's GPU time, prints shader errors and exits. Because pixels may differ between GPUs, image checks compare with a tolerance on one reference machine, not byte for byte.

**B5. No rule says how three drawing paths live side by side, or how to roll back.** (`egm-implementation-readiness`; also `egm-structural`)

* Today the texture flashes (`Shape::Blast`, `Arc`, `Death`, `Muzzle`) draw in `Game::draw` whatever the flags say (`game/rust/src/lib.rs:636-655`). With `--pixelfx`, the CPU `BlastLayer` draws blasts as well (`game/rust/src/lib.rs:480-484`, `:525-530`).
* Stage 2 needs the CPU port alive as its baseline. If stage 1 reuses or replaces `--pixelfx`, the baseline is gone. If it adds a second flag, nobody has decided what draws when both are set, and blasts can draw twice, which also distorts the measurement.
* Needed: one switch (for example `--pixelfx=cpu|gpu`, no flag meaning textures); a list of texture kinds skipped when the GPU path owns them; the new code in its own module so that rollback means deleting one directory and one branch; `game/rust/src/pixelfx/` untouched until the stage 2 comparison is written down; and a stated exit for both outcomes (which paths are deleted on pass, which on fail).

**B6. One draw call per kind loses the draw order that the colour layer needs.** (`egm-inventive-catalyst`; also `egm-design`, `egm-implementation-readiness`, `egm-comprehension`, `egm-structural`, `egm-zoom-out`)

* The light buffer adds and clamps, so order does not matter. The colour buffer is last write wins plus alpha-over, so order matters inside an effect and between effects (`concepts_research.md:55`). Today all back layers are painted, then all front layers (`game/rust/src/pixelfx/layer.rs:72-76`).
* With one draw call per kind, every instance of kind A sits above or below every instance of kind B, whatever their start times. Inside one kind, order follows the slot number. When a freed slot is reused, overlapping smoke swaps which puff is on top and the image flickers.
* Patterns suggested by `egm-inventive-catalyst`:
  * Segmentation: split each kind into fixed layers (ground, body, smoke, light) and draw layer by layer across all kinds. The rule becomes "order is fixed by layer, never by time".
  * Extraction: move as much of the look as possible into the additive light buffer. Keep colour for opaque cells only, with dither in place of partial alpha. Order then stops mattering.
* Trade-offs: more draw calls (kinds × layers); authors lose alpha-over blending; smoke must be expressed as dither.
* `egm-structural` adds that the layers must also be placed relative to game sprites. Today the effect sprite is a single child on top of everything (`game/rust/src/lib.rs:482`), so ground scorch draws over enemies.

### Major findings

**M1. Trails and tracked anchors break the "write once, formula of time" model.** (`egm-design`, `egm-inventive-catalyst`, `egm-structural`, `egm-implementation-readiness`, `egm-comprehension`, `egm-codebase-details`)

* The write-once saving holds because an explosion's particles have a closed formula and the instance buffer changes only when an effect starts or ends (`concepts_research.md:100`, `:127`). A trail is a history of past positions, not a formula. Chain lightning needs both enemy positions every frame.
* No tracking exists today: arcs copy their points at the moment of the hit (`game/rust/src/strike.rs:42-43`), and enemy indices change every step because the enemy list is compacted (`game/rust/src/battle.rs:116`, `:170`). Enemies do have a stable `EnemyId` (`game/rust/src/battle.rs:32`); projectiles may not.
* Pattern suggested (intermediary): one shared anchor table texture, written once per frame from the game's enemy and projectile lists (about 600 positions). Records store anchor slot numbers, not positions. The per-frame cost then scales with the number of objects, not the number of effects. For trails, the same pass keeps the last K positions per anchor.
* Trade-offs: slots need a generation counter so a reused slot does not pull an arc to a new enemy; one more upload per frame; history length caps trail length.
* Also needed: the rule for an anchor whose object dies or leaves the view (freeze at the last position, fade, or end), and a count of stale anchors in the debug output. This work counts inside the 1 ms.

**M2. The record layout, its units and its slot rules are an unwritten contract between Rust and every shader.** (`egm-implementation-readiness`, `egm-structural`, `egm-design`, `egm-inventive-catalyst`)

* Rust packs the record, each shader unpacks it, and no compiler checks the two against each other. A field added for one kind shifts offsets for all kinds and shows up as a visual glitch, not an error.
* Open points: texel format and packing; the unit of position and radius (world units are 1440 across, view pixels 720, cells half a view pixel: `game/rust/src/lib.rs:86-93`, `game/rust/src/pixelfx/layer.rs:17`); capacity; what happens when the texture is full; whole-texture or changed-rows upload.
* Today's rule, "a new blast removes the oldest" with `Vec::remove(0)` (`game/rust/src/pixelfx/layer.rs:52-53`), does not carry over to thousands of records.
* Needed: one layout table kept in one place with the other side derived or checked; a fixed common header plus named kind-specific slots; a slot allocator. `egm-inventive-catalyst` suggests a fixed slot array with a free list, where an expired record collapses to a zero-size quad in the vertex shader.

**M3. The game and the effect system have no defined boundary.** (`egm-structural`)

* The effect module imports the game's view constants (`game/rust/src/pixelfx/layer.rs:14`). The game converts world to view coordinates and weapon kinds to colours before each call (`game/rust/src/lib.rs:524-527`), and a second conversion lives in `game/rust/src/art.rs:182-184`. Effect data types hold game enums (`game/rust/src/strike.rs:37-48`).
* Each new kind adds another hand-written call site. Moving to a shared library later then means rewriting every call site and every kind.
* Needed now, even while the code stays in the game crate: one API (spawn, set anchor, end, advance clock), one coordinate space, plain palette values in place of game enums.

**M4. Nobody owns the clock the motion formulas read.** (`egm-structural`; also `egm-implementation-readiness`, `egm-design`, `egm-codebase-details`)

* Two clocks already disagree. The CPU layer advances on every frame, also while the battle is stopped for a reward pick (`game/rust/src/lib.rs:525-530`). The texture flashes age only inside the battle step (`game/rust/src/strike.rs:243`).
* Godot's built-in shader `TIME` keeps running during pauses and wraps after 3,600 seconds by default.
* Start time stored as 32-bit float seconds loses precision in long endless runs (about 1 ms steps after roughly 2.3 hours), and motion then jitters.
* Needed: a game clock passed in by Rust; a decision on whether effects freeze during picks; time given to shaders relative to the record's start or to a base that is reset.

**M5. Cost follows area, but the budget and its counters are left to stage 2.** (`egm-inventive-catalyst`, `egm-codebase-details`)

* Stage 1 must hold the refresh rate with 2,000 effects and has no rule for overload. Blast radii vary by a factor of four (`/tmp/pfx-game-perf.md:44`).
* Today's caps drop effects without a signal: `MAX_LIVE = 32` (`game/rust/src/pixelfx/layer.rs:19`), `MAX_FLASHES = 400` with surplus cut off (`game/rust/src/strike.rs:35`, `:248`). A passing run could mean most effects were never drawn.
* Needed: per frame, counts of effects requested, drawn and dropped with the reason, plus a rough covered-cell figure. A pass is valid only with zero drops or a stated limit.
* Patterns suggested by `egm-inventive-catalyst`: a `quality` input in every kind shader from the start, driven by measured GPU time (dynamics), and a fixed drop order per kind, glow first, then smoke, then sparks (cushioning in advance). Trade-offs: the look changes with load, and the control loop can swing unless damped.

**M6. The "cell size setting" is the stretch the game already has, and the hard cases are not covered.** (`egm-zoom-out`, `egm-structural`, `egm-implementation-readiness`, `egm-comprehension`, `egm-design`, `egm-codebase-details`, `egm-inventive-catalyst`)

* The game renders a 1280x720 view stretched with `canvas_items` and `keep` (`game/godot/project.godot:16-19`). A 640x360 grid is 2 view pixels per cell, which is already 3, 4 and 6 screen pixels at 1080p, 1440p and 4K. The setting describes one fixed grid three times.
* Sizes that are not whole multiples (1366x768, 1600x900, 2560x1080, windowed) give cells of uneven width. No setting fixes that.
* Camera movement is not covered. A grid fixed to the screen makes effects crawl against sprites when the camera moves by part of a cell. `egm-inventive-catalyst` suggests inversion: fix the grid to the world, render one cell larger than the view and shift the result by the camera's remainder.
* `egm-implementation-readiness` notes that the play area is only the middle 720x720 view pixels (`game/rust/src/lib.rs:86-88`), so a 640x360 grid spends about 44 % of its cells on the side panels.
* Needed: one rule that derives the grid from the viewport; the rounding rule for uneven scales; whether the grid is fixed to the world or the screen; whether a `SubViewport` is used or shaders snap to cells on the main canvas.

**M7. Stage 1 builds general machinery before the one measurement that decides the bet.** (`egm-zoom-out`; also `egm-codebase-details`, `egm-implementation-readiness`)

* The research rates the GPU options as estimates and names a one-day test that would replace them: one `MultiMeshInstance2D`, one shape shader, 400 blasts (`concepts_research.md:91-92`, `:103`). Stage 1 as written adds a data texture, per-kind draw calls, a resolution-scaled grid and a shared library on top.
* The explosion's run-time values (ramp, radius, seed, start time; `game/rust/src/pixelfx/explosion.rs:82`) fit into the per-instance transform, `COLOR` and `INSTANCE_CUSTOM` (`concepts_research.md:126`). A data texture is needed only for kinds with tracked anchors.
* The game has no shader code today. A library extracted from one effect is a guess at what the second effect needs.
* Recommendation: make stage 1 the one-day test at 400, 2,000 and 5,000 instances with the probes from B3. Decide record format and library after the numbers exist. Note the tension with M2 and M3, which ask for contracts early; the design document must choose which contracts are fixed before the measurement.

**M8. The comparison with the CPU port has no common load, and stage 2 mixes test and product.** (`egm-implementation-readiness`, `egm-zoom-out`, `egm-comprehension`, `egm-structural`)

* The CPU port draws only blasts and keeps at most 32 (`game/rust/src/pixelfx/layer.rs:18-19`, `:52-54`). Everything else is drawn as textures (`/tmp/pfx-game-perf.md:47-53`). A scene with 2,000 effects of five kinds cannot run on it.
* Death bursts and muzzle flashes are drawn as textures today, up to 400, and their cost was never measured (`/tmp/pfx-game-perf.md:47-53`). Moving them answers no performance question.
* Needed: the comparison stated as blasts only at fixed live counts (8, 32, 128, 400) with the cap raised; the baseline named for each other kind (the texture path); a numeric exit criterion for stage 1.

**M9. The contract for writing a kind is not described, and the existing quality bar contradicts the new rules.** (`egm-comprehension`, `egm-structural`)

* Open: the shader function's inputs and outputs, the library's function list, how many record fields a kind may use, and how a kind gets its draw call.
* Adding a kind touches a Rust enum, record packing, a shader file, a node with its material, a place in the draw order, a preview and a glossary entry. Agents will copy the previous kind and miss steps.
* `docs/AUTHORING.md:184` asks for sparks that "fall and bounce" and debris that "tumbles, bounces, settles". The concept forbids bounces off the game world. An agent given that file will follow it.
* Needed: a short authoring guide for GPU kinds with a function signature, the library list, one complete example, and the bar items that still apply; one registration table per kind (shader, record fields, layer, order, preview parameters).

**M10. Shader faults are hard to see and to reproduce.** (`egm-codebase-details`; also `egm-structural`, `egm-design`)

* In the CPU path every pixel comes from Rust code that can be stepped through. With shaders, a missing, misplaced or costly effect gives no clue from inside the game.
* The first use of each kind can stall a frame while its shader compiles; the game has no warm-up step (`game/rust/src/art.rs` only loads textures). That stall is easy to mistake for fill cost.
* Pixels may differ between GPUs, so a seed alone does not reproduce a fault.
* Needed: debug views behind a flag (quad outlines, an overdraw heat map, a cell-grid overlay, freeze time, show one effect alone); warm-up of every kind at load with the first-use frame reported separately; any shader compile error treated as a test failure; a dump of one frame's records that the preview can replay.

### Minor findings

* **Terms are undefined and collide with existing words.** `game/GLOSSARY.md` has no entry for effect, kind, record, anchor, cell or palette. In code, "flash" covers five shapes (`game/rust/src/strike.rs:37-48`) and "blast" is a damage struct (`game/rust/src/strike.rs:83`). Add the terms and map each `Shape` variant to its kind. (`egm-comprehension` rates this major; `egm-structural` and `egm-implementation-readiness` minor.)
* **The counts do not define the load.** The concept gives 400 enemies, 200 projectiles and at least 2,000 effects; the code caps are 350 enemies, 1,500 projectiles, 400 flashes and 64 fires (`concepts_research.md:74`). It is unclear whether a trail is one effect or one per segment. A table of kind, live count, radius in cells and lifetime is needed. (`egm-comprehension`, `egm-zoom-out`)
* **Spawn events depend on one battle step per frame.** `fx.blasted` is cleared at the start of each step (`game/rust/src/battle.rs:111`) and drained once per frame (`game/rust/src/lib.rs:525`). Catch-up steps would drop effects without an error. Events should go into a queue with their own timestamp. (`egm-structural`)
* **The shared library can grow into one large shader.** Each kind should include only what it uses and keep per-instance branching out of the fragment loop. (`egm-design`)
* **Live drawing is not justified per kind.** The reason for ruling out sheets (moving anchors, changing shape) holds for lightning and trails, not clearly for muzzle flashes and death bursts. (`egm-zoom-out`)
* **The reason for rejecting the multi-threaded CPU painter is not recorded.** The best estimate is 2.5 to 5 ms for 400 blasts (`concepts_research.md:89-90`), too slow for 2,000. One line in the design document closes this. (`egm-zoom-out`)

### Ideal Final Result

Assembled from `egm-inventive-catalyst`, with support from the other lenses:

* The game publishes where things are once per frame in one anchor table. Every effect reads from it.
* The CPU writes a few dozen bytes per effect when it starts and never touches the record again. Expiry is a comparison in the shader.
* The GPU fills about one fragment for each cell a shape covers, not one per cell of the whole effect per particle.
* Colour is opaque and dithered, light is additive, and layer order is a fixed table, so nothing is sorted at run time.
* The pixel grid belongs to the world, so effects do not shimmer when the camera moves.
* The effect layer has a fixed GPU budget and reduces detail in a fixed order to stay inside it.
* One preview command prints a contact sheet, and the shader under test is the shader that ships.

## Goals vs. Non-Goals

* **In-Scope Goals:**
  * A pass or fail answer on whether thousands of live effects at pixelfx detail hold the refresh rate at 1080p on the author's machine with under 1 ms of effect work on the main thread.
  * Stage 1: the explosion, repeated by the thousand.
  * Stage 2: blasts, chain lightning between tracked enemies, projectile trails, death bursts and muzzle flashes across the game; CPU and GPU time per frame compared with today's CPU port; a pixel budget with rules for what to drop.
  * Per-instance colour, radius, seed, direction, duration and strength; effects that follow moving objects and change shape.
  * A hard pixel grid with dithered fades and additive light at 1080p, 1440p and 4K.
  * Effect kinds written by AI agents on a shared shader library, with a preview that may depend on Godot.
* **Out-of-Scope Non-Goals:**
  * Carrying over any of the 244 existing JS effects.
  * Step-by-step simulation and bounces off the game world.
  * Identical pixels for the same seed on every GPU.
  * Baked sprite sheets as the main technique.
  * Platforms other than Godot 4.7 Forward+ on desktop.
  * A shared library outside the game repo before the test passes.

## Alternatives Weighed

### Rejected during ideation

* **Baked sprite sheets, the JS library's own route into Godot, including several baked sizes tinted per weapon in a shader.** Rejected by author: effects must take any radius, follow moving objects and change shape per instance without loss of quality; chain lightning is different every time. A sheet fixes radius and seed, and scaling it changes the size of its pixels. Measured memory for the JS library's effects: median 5.2 MiB per effect, uncompressed (`concepts_research.md`, section 4).
* **Carrying the 244 JS effects over, or keeping JS as the language effects are written in.** Rejected by author: none of the effects have to carry over.
* **The straight Rust port of the CPU painter, which the game has today.** Rejected on measurement: 1.6 times faster than JS for the same effect, and 0.12 ms per live blast, which is 48 ms for 400 blasts (`concepts_research.md`, section 3).
* **The same CPU painter split into strips across cores, with reworked inner loops.** Not chosen: estimated at 2.5 to 5 ms for 400 blasts, so about 12 to 25 ms for 2,000, and it shares cores with the game's projectile work. An estimate, not a measurement.
* **CPU simulation with a shape list uploaded every frame and filled by the GPU, as the end state.** Not chosen: CPU time and upload size grow with the number of shapes, about 60,000 shapes and 3.8 MB per frame for 400 blasts. An estimate, not a measurement.
* **A fixed cell size.** Rejected by author: the cell must grow with the output resolution (1080p, 1440p, 4K).
* **One effect cell per screen pixel.** Rejected by author: the cell must never be so small that the pixel look is lost.
* **Compute shaders as the first approach.** Not chosen: more machinery than instanced quads. The reviewers raise them again below as a way to bound fill cost.

### Raised in review, undecided

* **One-day measurement first** (`egm-zoom-out`, `egm-codebase-details`, `egm-implementation-readiness`): one `MultiMeshInstance2D`, one hard-coded explosion shader, instance data in `INSTANCE_CUSTOM` and `COLOR`, no data texture and no library. Reason: it replaces the estimates in `concepts_research.md:91-92` with measurements before any format is designed. Raised in review, undecided.
* **One instance per particle or shape, not per effect** (`egm-inventive-catalyst`, `egm-design`): each quad covers only its own shape, so a cell is not charged for every particle of the effect. Reason: bounds fragment cost. Raised in review, undecided.
* **Compute pass that sorts shapes into grid tiles** (`egm-design`, `egm-inventive-catalyst`): possible on Forward+ (`concepts_research.md:128`). Reason: its worst case is bounded by grid size and it can order colour writes explicitly. Cost: more machinery. Raised in review, undecided.
* **Light-only explosion for stage 1** (`egm-zoom-out`, `egm-implementation-readiness`): additive layers only, perhaps with a small opaque core. Reason: removes the draw-order problem and isolates fill cost. Raised in review, undecided.
* **Hybrid with sheets for kinds that do not vary** (`egm-design`, `egm-comprehension`, `egm-structural`, `egm-inventive-catalyst`, `egm-zoom-out`): keep textures for muzzle flashes and small death bursts, which the game already draws up to 400 at a time (`concepts_research.md:136`). Reason: fewer kinds to write and less fill. Raised in review, undecided.
* **Keep the CPU simulation and let the GPU only fill** (`egm-zoom-out`): the existing `explosion.rs` update costs 0.08 ms and emits shapes each frame. Reason: separates "is GPU fill fast enough" from "can motion be a formula". Cost: about 1 ms of CPU at 400 blasts (`concepts_research.md:91`), so it is a measuring step only. Raised in review, undecided.
* **Godot built-ins for some kinds** (`egm-zoom-out`): `GPUParticles2D` with pixel snapping for trails and sparks; a `Line2D` or mesh strip with a jitter shader for chain lightning. Reason: avoids custom instancing and a general anchor format. Raised in review, undecided.
* **Grid over the play area only, 360x360 cells** (`egm-implementation-readiness`): Reason: removes the resolution setting and almost halves the fill. Raised in review, undecided.
* **Snap to cells on the main canvas, no `SubViewport`** (`egm-structural`): Reason: removes the extra viewport and the composite step. Cost: blending between effects happens at screen resolution and light needs its own pass. Raised in review, undecided.
* **Half-resolution light buffer** (`egm-design`): for example 320x180, scaled up. Reason: glows are the likely main cost (`/tmp/pfx-game-perf.md:39`) and soft light hides the lower resolution. Raised in review, undecided.
* **One shader for all kinds, branching on the record's kind** (`egm-structural`): Reason: one registration point, and draw order equals record order. Cost: one large shader every agent edits, and branching on the GPU. Raised in review, undecided.
* **CPU twin of the shape library for previews** (`egm-comprehension`): renders PNGs without a GPU. Cost: two implementations to keep in step (`concepts_research.md:137`). `egm-structural` and `egm-inventive-catalyst` argue against it. Raised in review, undecided.
* **Multi-threaded CPU painter as a second baseline** (`egm-codebase-details`, `egm-design`): the strip-parallel idea in `/tmp/pfx-game-perf.md` §5. Reason: cheap to measure and gives a second reference. Too slow to be the end state. Raised in review, undecided.
* **Godot's profiler and custom monitors in place of a hand-made overlay** (`egm-codebase-details`): `Performance.add_custom_monitor` for live counts. Raised in review, undecided.

## Key Decisions & Staging for Next Steps

### Decisions already fixed

* The test runs inside the game repo; a shared library comes only after it passes.
* Godot 4.7, Forward+ renderer, desktop only.
* Motion is a formula of time in shaders. No step-by-step simulation, no bounces off the game world.
* Baked sprite sheets are ruled out as the main technique, because effects must follow moving objects and change shape.
* The look is a hard pixel grid with dithered fades and additive light. Pixels may differ between GPUs for the same seed.
* None of the 244 JS effects must carry over.
* AI agents write the effects; a preview is required and may depend on Godot.
* Two stages: the explosion by the thousand, then the whole game with a CPU and GPU comparison. The pixel budget belongs to stage 2.
* Pass line: the endless-mode stress scene (400 enemies, 200 projectiles with trails, chain lightning, at least 2,000 live effects) holds the display's refresh rate at 1080p on a Ryzen 7 7800X3D with a Radeon RX 6900 XT, with under 1 ms of effect work on the main thread.
* Baseline: the Rust CPU port at 0.12 ms per live blast.

### Open questions to answer before a design document

Measurement and pass line

1. Which refresh rate defines "holds": 60, 144 or 165 Hz? Is the pass judged with VSync and adaptive sync on? (`egm-codebase-details`, `egm-comprehension`, `egm-design`, `egm-implementation-readiness`, `egm-structural`, `egm-inventive-catalyst`)
2. Which statistic decides the pass (average, 99th percentile, worst frame), over how many seconds, after how much warm-up? (`egm-codebase-details`, `egm-implementation-readiness`)
3. What GPU time is acceptable for the effect passes, and how is it measured? (`egm-zoom-out`, `egm-inventive-catalyst`, `egm-design`)
4. What does "effect work on the main thread" cover: anchor lookups, the texture upload, the instance-count update? (`egm-codebase-details`, `egm-implementation-readiness`, `egm-comprehension`)
5. What is the stress scene: seed source, loadout, launch flag, duration, and the mix of kinds with count, radius and lifetime? Who builds it, and in which stage? (`egm-comprehension`, `egm-zoom-out`, `egm-implementation-readiness`, `egm-structural`, `egm-design`)
6. Is a pass with dropped effects valid? Where do results go so runs can be compared across commits? (`egm-codebase-details`)
7. Must the result hold on any machine other than the author's? (`egm-zoom-out`, `egm-design`)

Rendering model

8. Is one instance one effect or one shape? What is the fill budget in cells per frame, and what is dropped first? (`egm-design`)
9. Does the alpha-over colour layer survive, or is the look additive light plus opaque dithered cells? If colour stays, is order fixed by layer or by start time? (`egm-inventive-catalyst`, `egm-zoom-out`, `egm-implementation-readiness`, `egm-comprehension`, `egm-design`)
10. Where do the effect layers sit among the game's sprites and the side panels? (`egm-structural`)
11. Is the grid fixed to the world or the screen, and what does the camera do (scroll, zoom, shake)? (`egm-design`, `egm-inventive-catalyst`)
12. Is the cell size ever meant to differ from 2 view pixels? If not, can "setting" be dropped? What happens at window sizes that are not a whole multiple of 640x360? (`egm-structural`, `egm-comprehension`, `egm-zoom-out`, `egm-implementation-readiness`)
13. Does the grid cover the whole view or the play area only? `SubViewport` or snapping in the shader? (`egm-implementation-readiness`)

Records, anchors and time

14. In which unit are position and radius given, and who owns the conversion? (`egm-structural`, `egm-comprehension`)
15. What is the record layout, its capacity per kind, and the rule when it is full in stage 1? (`egm-design`, `egm-structural`, `egm-inventive-catalyst`, `egm-codebase-details`)
16. Which record fields are written once and which every frame? How many records change per frame, and how long are trails? (`egm-comprehension`, `egm-design`, `egm-zoom-out`)
17. How does a record refer to a tracked enemy or projectile? Do projectiles have stable ids? What happens when the anchored object dies, leaves the view or its slot is reused? (`egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`, `egm-inventive-catalyst`)
18. May trails read a history buffer of past positions, or must they be formulas of the projectile's own motion? (`egm-inventive-catalyst`)
19. Which clock drives effects, and do they freeze during reward picks and on game over? (`egm-structural`, `egm-implementation-readiness`)

Authoring and preview

20. Which exact command does an agent run to see a kind, what files come back, and how long does it take? `--headless` is ruled out (see B4). Can a windowed run be started from an agent's shell on the author's machine without a person, and may it open a window on the desktop? (`egm-comprehension`, `egm-design`, `egm-codebase-details`, `egm-structural`, `egm-implementation-readiness`, `egm-inventive-catalyst`, `egm-zoom-out`)
21. What is the shader function signature, and which parts of `docs/AUTHORING.md` still apply? (`egm-comprehension`)
22. How are changes to the shared library checked against every existing kind when exact pixel matches are not required? (`egm-structural`)

Rollout

23. What is the launch-flag scheme for the texture, CPU and GPU paths, and what draws when more than one is set? (`egm-implementation-readiness`)
24. Does the work continue on `feature/pixel-fx` or a new branch? (`egm-implementation-readiness`)
25. What is the stage 2 baseline for kinds the CPU port never drew? (`egm-comprehension`, `egm-structural`)
26. When the test passes or fails, which drawing paths are deleted and when? Does `game/rust/src/pixelfx/` stay as a reference? (`egm-structural`, `egm-zoom-out`, `egm-codebase-details`)
