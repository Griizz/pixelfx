# GPU Pixel Effects: Proof of Concept in vsurrivor+towerdefense, Round 2 (Screen-Wide Pass)

* **Author:** griizz
* **Date:** 2026-12-01

## Overview

The concept tests one question inside the game vsurrivor+towerdefense: can effects with the level of detail of the pixelfx library be drawn live, by the thousand, with a GPU cost that does not grow with their number?

The proposed mechanism is a screen-wide pass. One shader, shared by all effect kinds, runs once for each cell of a 640×360 effect grid. The grid is cut into tiles of 16×16 cells. Each frame the CPU writes a record for each new effect, updates a table of tracked positions and builds, for every tile, a list of the effects that reach it. For each cell the shader walks its tile's list from the newest effect to the oldest, skips effects whose radius does not reach the cell, calls the kind's function with the cell's position and the effect's age, lays the returned colour under what it already has and adds the returned light. It stops when the cell is opaque and the light is at full, or after N effects (N = 16 to start). Each kind is a function of position and age. Particles come from cutting the space around the centre into sectors, one particle per sector, with its values taken from a hash of seed and sector number.

The work has two stages. Stage 1 draws one explosion three ways (today's CPU port, plain instanced quads, the screen-wide pass) in one scripted, seeded scene at 400, 2,000 and 5,000 live blasts and records CPU and GPU time. Stage 2 adds chain lightning, trails, death bursts and muzzle flashes on the path that won.

The users are the author, who needs a pass or fail answer on his own machine, and the AI agents who will write the effect kinds.

How round 2 came about: round 1 proposed one record per live effect and one instanced draw call per effect kind, with the GPU computing every shape and its motion. Its review found that 2,000 blasts are about 80 million shader runs per frame with no estimate of GPU time, that one draw call per kind loses the draw order the colour layer needs, that the pass line could not be measured and that agents could not see their work. The author asked for an approach with fewer shader runs per frame. Round 2 replaces the instanced draw calls with the screen-wide pass, turns stage 1 into a three-way measurement, states the pass line in milliseconds with VSync off and allows agent previews in a Godot window.

Seven review lenses read the round 2 concept against the game code, the JS library, the research notes and the round 1 brief. Their findings follow.

Path notation used below:

* `game/…` means a path under `/home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-pixel-fx/`.
* `concepts_research.md` and `docs/AUTHORING.md` are under `/home/griizz/projects/games/tools/pixelfx/`.
* `/tmp/pfx-game-perf.md` is the game's benchmark note.
* `concept.md` is the round 2 concept, `/tmp/egm-brainstorm-r2/concept.md`. "Round 1" labels (B1 to B6, M1 to M10) refer to `/tmp/egm-brainstorm-r2/concepts_brief_round1.md`.

## Analysis

The reviewers found 12 blockers, 12 major findings and 9 minor findings after merging overlaps. The lens names are `egm-design`, `egm-codebase-details`, `egm-zoom-out`, `egm-comprehension`, `egm-implementation-readiness`, `egm-structural` and `egm-inventive-catalyst`. A merged finding carries the highest severity any lens gave it; where the ratings differed, the finding says so.

No reviewer built or ran anything. Every number below that is not cited to a file is a reviewer's own estimate. Where reviewers computed the same quantity and got different results, the range is given with the name of who computed each value.

### Blockers

**R2-B1. At the pass-line load the per-tile cap drops most of the scene, and the pass line sets no limit on drops.** (All seven lenses, all rated blocker.)

* The pass line asks for 2,000 live blasts in under 3 ms and says only that dropped effects "are counted and reported" (`concept.md:33`). The pass gets its fixed cost by stopping after N = 16 effects per cell (`concept.md:13`). With no limit on drops, the pass meets the time at any count, because its GPU work is the same at 2,000 and at 20,000. `egm-zoom-out`: the claim under test is then true by definition of the cap and needs no measurement.
* There are two caps and the concept names one. The loop stops at N = 16 (`concept.md:13`); the research sizes the list at 32 entries per tile (`concepts_research.md:162`). It is not stated whether N counts list entries read or effects that passed the radius test.
* The research's own figures overflow the list: 34,000 entries for 2,000 blasts against a texture that holds 40×23×32 = 29,440 (`concepts_research.md:162`; `egm-design`).
* The research assumes about 17 tiles per blast. The explosion draws further out than that figure allows: the flash light has 3 times the blast radius for 0.35 s (`game/rust/src/pixelfx/explosion.rs:17`, `:267-269`), sparks come to rest up to 2.2 times the radius out (`:100`), shrapnel up to 1.8 times (`:104`), smoke about 2 times (`:94-95`).
* Tiles touched by one blast of radius 20, as each lens computed it:

  | Bound used | Tiles per blast | Computed by |
  |---|---|---|
  | Research assumption | 17 | `concepts_research.md:162` |
  | Blast radius only (1×) | 10 | `egm-inventive-catalyst` |
  | Bound that shrinks with age | 27 | `egm-inventive-catalyst` |
  | Bound that shrinks with age | 29 to 30 | `egm-implementation-readiness` |
  | Bound that shrinks with age | 30 to 35 | `egm-codebase-details` |
  | Bound that shrinks with age | about 34 | `egm-design` |
  | Fixed bound of 3× radius | 52 | `egm-inventive-catalyst` |
  | Fixed bound of 3× radius | 57 to 72 | `egm-codebase-details` |
  | Fixed bound of 3× radius, box test | 72 | `egm-design` |
  | Fixed bound of 3× radius | 60 to 80 | `egm-structural` |

* List entries per tile at 2,000 live blasts of radius 20, mean, as each lens computed it:

  | Assumptions | Entries per tile | Computed by |
  |---|---|---|
  | Research's 34,000 entries over all 920 tiles | 37 | `egm-zoom-out`, `egm-comprehension`, `egm-structural`, `egm-codebase-details` |
  | Research's 34,000 entries over the play area only | 64 (529 tiles) to 67 (506 tiles) | `egm-structural` (64); `egm-design`, `egm-zoom-out`, `egm-codebase-details` (67) |
  | Blast radius only as bound, whole grid | 22 | `egm-implementation-readiness` |
  | Bound shrinking with age, blasts over the whole 640×360 grid | 65 | `egm-implementation-readiness` |
  | Bound shrinking with age, blasts in the play area (529 tiles) | 104 (largest tile 154) | `egm-inventive-catalyst` |
  | Bounds of 40 to 60 cells, blasts in the play area | 120 to 140 | `egm-codebase-details` |
  | Bound following age, play area (506 tiles) | 134 | `egm-design` |
  | Fixed 3× bound, box test, play area | 285 | `egm-design` |

  The full range is 22 to 285 against a loop cap of 16 and a list of 32. The lenses count the play area as 506 tiles (`egm-design`, `egm-codebase-details`: 22.5 × 22.5) or 529 (`egm-structural`, `egm-inventive-catalyst`: 23 × 23).
* Share of list entries that do not fit at 2,000 blasts of radius 20: 75 % over a cap of 16 and 51 % over 32 (`egm-implementation-readiness`); 85 % and 69 % (`egm-inventive-catalyst`); "between half and nine tenths" with a list of 32 (`egm-design`); "four of five blasts" (`egm-codebase-details`). At 400 blasts of radius 20 the cap of 16 is already reached in 78 % of play-area tiles (`egm-inventive-catalyst`); at radius 7.5 and 400 blasts nothing is dropped (`egm-inventive-catalyst`, `egm-implementation-readiness`).
* The load cannot be shown as separate blasts on any path. 2,000 discs of radius 20 cover each of the 129,600 play-area cells about 19 times with their bodies alone (`egm-zoom-out`, `egm-structural`, `egm-inventive-catalyst`); spread over the whole grid the figure is 11 (`egm-implementation-readiness`); counting bounding circles it is 78 (`egm-codebase-details`).
* Drops cannot all be counted. The list cut happens on the CPU and can be counted. The N cap acts inside the fragment shader, per cell, and a shader cannot add to a counter (`egm-design`, `egm-codebase-details`, `egm-comprehension`).
* "Dropped effect" has no unit: a list entry that did not fit, an effect missing from at least one tile, or an effect missing everywhere (`egm-design`, `egm-comprehension`, `egm-implementation-readiness`).
* The three paths then draw different pictures. The CPU port and the quads draw every blast; the pass draws at most N per cell. `egm-inventive-catalyst`: the pass's time at 2,000 and 5,000 will match its time at about 400 to 500 blasts of radius 20.
* Needed before stage 1:
  * Both caps named, with the meaning of N.
  * A definition of "dropped" and a limit that makes a run valid.
  * The scene's blast radii, placement area and spawn rate (R2-B3), because density decides the result more than the renderer does.
  * Per frame, written to the result file: live effects, entries wanted, entries written, entries dropped, tiles at the cap, longest list wanted (`egm-codebase-details`).
  * A debug mode of the same shader that shows, per cell, entries walked and effects evaluated (`egm-design`, `egm-codebase-details`).
* Open disagreement on how to judge a valid run: a largest share of dropped (effect, tile) entries (`egm-codebase-details`, `egm-zoom-out`, `egm-comprehension`, `egm-structural`); the share of cells whose colour differs from the same frame rendered with the caps lifted (`egm-design`, `egm-inventive-catalyst`); "no effect younger than X s missing from any tile" (`egm-implementation-readiness`); or the same drop rule applied to all three paths so they draw the same set (`egm-zoom-out`, `egm-structural`, `egm-implementation-readiness`). Also open: list capacity equal to N so every drop is counted on the CPU (`egm-codebase-details`), or longer lists with two limits, entries read and effects evaluated (`egm-inventive-catalyst`).

**R2-B2. "One explosion drawn three ways" is not defined, and the sector rule cannot draw today's fireballs.** (`egm-codebase-details`, `egm-inventive-catalyst`, `egm-comprehension` rate this a blocker; `egm-design` and `egm-implementation-readiness` rate it major; `egm-structural` raises it inside its blocker on the comparison.)

* The whole description of sectors is one sentence (`concept.md:16`). The research adds that a cell evaluates its own sector and the two next to it, "so the cost per cell does not depend on the particle count" (`concepts_research.md:164`). That holds only while a particle is narrower than its sector.
* Today's fireballs start within 0.3 × radius of the centre and are 0.28 to 0.45 × radius in size (`game/rust/src/pixelfx/explosion.rs:88-89`), with a glow of twice the drawn radius plus 2 (`:231`). There are 15 at radius 20 (`:87`), so a sector is 24° wide.
  * `egm-inventive-catalyst`: 100 % of fireballs are wider than the three sectors a cell reads at 0 s, 97 % at 0.1 s, 64 % at 0.2 s, 35 % at 0.3 s (with every fireball centred in its sector: 100 %, 67 %, 22 %, 8 %).
  * `egm-design`: during the first 0.15 s a cell inside the blast lies under 6 to 7 of the 15 glows; three sectors reach about half of them.
  * `egm-codebase-details`: three sectors cover a disc only when its distance from the centre is at least 1.7 times its radius, which is 9 to 14 cells for the disc and 20 to 32 cells for the glow.
  * A fireball cut at a sector edge shows as a straight radial line.
* One spark per sector fits the motion but removes gaps and clumps: free angles give a largest gap of 57° on average at radius 20, one per sector at most 30° (`egm-inventive-catalyst`). The quality bar asks for "many small events, each varied in size, speed, timing and life" (`docs/AUTHORING.md:188`).
* Parts of today's explosion that are not a function of position and age as written (`egm-codebase-details`, `egm-comprehension`):
  * Smoke left by a dying fireball is created during the update, on a 50 % chance drawn from the shared generator, at the fireball's last position with 30 % of its speed (`game/rust/src/pixelfx/explosion.rs:124-126`).
  * Motion under drag is stepped (`:128-131`); a formula gives a slightly different place.
  * Sparks are two 1-cell lines drawn with an integer line walk; "distance to a line" gives doubled or broken cells on diagonals. The quality bar starts from 1 px lines (`docs/AUTHORING.md:176`).
  * Particle counts grow with the radius (`game/rust/src/pixelfx/explosion.rs:87`, `:93`, `:99`, `:103`), so the sector count is per instance, not per kind.
  * Scorch, ring and flash are not particles; the concept does not say that plain functions of distance and age are allowed next to sectors.
* The CPU port stays a stepped simulation, the quads need a formula per particle, the pass needs sectors. The same seed gives three layouts. The look test compares the new path with "today's" (`concept.md:33`), so a fail cannot be told apart from "the redesign is weaker" (`egm-codebase-details`).
* Steps per evaluation of the explosion function: the research assumes 50 to 150 (`concepts_research.md:171`). `egm-design` estimates about 500 with three sectors per particle type and about 1,400 with all fire and smoke sectors tested. `egm-inventive-catalyst` puts a loop over all large particles at about 30 disc tests, "the same order" as the research's 50 to 150. `egm-codebase-details` calls the research figure unsupported for this effect without giving its own.
* Needed: the particle model of the test explosion written down before measuring (elements, counts per radius, how many sectors a cell tests, the rule for particles wider than a sector, the order where two overlap); a stated tolerance between the three paths (same count, positions, radii, colours and start times; pictures compared by eye); the number of particle tests per evaluation recorded next to GPU time.
* Open disagreement on the remedy: a short loop over the few large particles plus sectors for the many small ones (`egm-inventive-catalyst`); `egm-codebase-details` says every way out (a loop near the centre, smaller fireballs, more sectors) changes the bet; fire as a moving noise field with no discrete fireballs is a third option with a different look (`egm-inventive-catalyst`).

**R2-B3. The scripted scene is named and not defined.** (`egm-implementation-readiness`, `egm-codebase-details` rate this a blocker; `egm-comprehension` and `egm-structural` include it in their blockers; `egm-design` rates its part major.)

* The whole definition is "one scripted, seeded scene at 400, 2,000 and 5,000 live blasts" (`concept.md:9`).
* A blast lives 1.6 s (`game/rust/src/pixelfx/explosion.rs:12`), so holding N live needs 250, 1,250 and 3,125 new blasts per second.
* The frame step is Godot's real `delta` (`game/rust/src/lib.rs:489-490`). The CPU port would take about 240 ms per frame at 2,000 blasts and 600 ms at 5,000 (0.12 ms per blast, `concept.md:37`). A scene driven by wall-clock time gives each path a different sequence of blasts.
* Not stated: blast radii (the game's range is 7.5 to 30 cells, `/tmp/pfx-game-perf.md:44`; area and tile count differ by a factor of up to 16 across it), placement (whole grid or the middle 360×360 cells, `game/rust/src/lib.rs:86-88`), colours, whether the battle with enemies runs underneath, the seed source, warm-up, measured frames, how the run ends and where results are written.
* The battle cannot be part of a seeded scene as it is: the live game draws from unseeded `randf()` (`game/rust/src/lib.rs:711`, `:776`, `:790`, `:802`, `:822`).
* No launch flag starts such a scene (`game/rust/src/lib.rs:95-111`).
* What exists and can be reused (`egm-codebase-details`, `egm-zoom-out`): a seeded generator without a Godot dependency (`game/rust/src/pixelfx/math.rs`), a flag-with-value pattern (`game/rust/src/lib.rs:103`), and a two-call interface on the effect layer, `blast(pos, radius, color)` and `update(dt)` (`game/rust/src/pixelfx/layer.rs:51`, `:62`).
* Needed: a blasts-only scene that does not go through the battle; one spawn interface with one back end per path; a fixed time step per frame (Godot's `--fixed-fps`, per `egm-codebase-details` and `egm-implementation-readiness`, read from the Godot 4.7 command-line reference); a written spawn rule with radii, area and rate; one launch line per run; a result file with a stated format.
* `egm-comprehension` asks for a second, small scene (1, 8 and 32 blasts, same seeds and radii, side by side) for the look check, because detail cannot be seen at 2,000.

**R2-B4. What "under 3 ms of CPU plus GPU time" covers is not defined.** (`egm-codebase-details` rates this a blocker; `egm-implementation-readiness` major; `egm-design` and `egm-zoom-out` minor; `egm-comprehension` and `egm-structural` include it in their blockers.)

* The game's only timing is the worst frame `delta` per second (`game/rust/src/lib.rs:489-497`). The game has no shader, no `SubViewport` and no `RenderingServer` call today (`egm-codebase-details`).
* The GPU probe the research names, `RenderingServer.viewport_get_measured_render_time_gpu` (`concepts_research.md:173`), measures one viewport and must be switched on per viewport. The three paths use different viewports: the pass draws into a `SubViewport` and is then drawn over the scene in the root viewport; the CPU port has no viewport of its own, so its GPU cost sits inside the root viewport with the rest of the game (`game/rust/src/pixelfx/layer.rs:79-80`, `game/rust/src/lib.rs:482`).
* CPU time has the same gap. A timer around the Rust effect code does not cover the time Godot spends preparing draws, which is where a path with hundreds of thousands of instances would pay.
* Godot's reference warns that a lightly loaded GPU lowers its clock and then reports longer times (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, from the Godot documentation). The CPU leg leaves the GPU idle.
* VSync is on in the project and the window is exclusive fullscreen at the monitor's size (`game/godot/project.godot:13`, `:15`). The concept says "VSync off" and "at 1080p" without saying how either is set or confirmed. The project file notes that this machine ignored VSync requests under XWayland (`game/godot/project.godot:11`).
* Not stated: the statistic (average, 99th percentile, worst frame), the number of frames, the warm-up. The CPU baseline's worst frame is twice its average (3.88 ms against 7.96 ms, `/tmp/pfx-game-perf.md:33`).
* The 3 ms has no source. The author says a frame rate is not the goal (`concept.md:29`), so it is not derived from a frame budget (`egm-zoom-out`, `egm-design`). CPU and GPU time run in parallel, so their sum is a budget, not a frame time (`egm-design`).
* A failed shader compile draws nothing. A timing run would then report a low time for an empty picture (`egm-implementation-readiness`).
* Needed:
  * The CPU spans named: record writes, position table, list build, each upload, Godot's render CPU time for the effect viewport.
  * The GPU figure defined as effect viewport plus root viewport, minus a run of the same scene with effects off. This needs a fourth run with no effects (`egm-implementation-readiness`, `egm-structural`, `egm-codebase-details`).
  * Statistic and window; the first frame's shader compile kept out of the window.
  * A run header: commit, path, live count, radius, seed, N, list length, tile size, window size, VSync mode read back from the engine, build profile.
  * A check that something was drawn, and a failing exit code when the log holds a shader error.
  * The launch line: `--disable-vsync`, `--windowed --resolution 1920x1080`, `--quit-after`, `--log-file` (flags named by `egm-codebase-details` and `egm-implementation-readiness` from the Godot 4.7 command-line reference).

**R2-B5. Stage 1 has no exit rule: "whichever path won" is not defined.** (`egm-implementation-readiness`; also `egm-structural`, `egm-comprehension`.)

* Cases the concept does not cover (`concept.md:9`, `:33`): two paths under 3 ms; the pass under 3 ms while it drops most effects and the quads draw everything in more time; a path that meets the time and fails the look, or the reverse; no path under 3 ms.
* The 400 and 5,000 counts have no role in the pass line.
* The CPU port cannot win: about 240 ms per frame at 2,000 from the measured 3.88 ms for 32 (`/tmp/pfx-game-perf.md:33`). The concept lists it as one of three equal paths.
* The look is judged "to the author's eye" with no stated material: which radius, which moments of the 1.6 s, one blast or the crowd, which path next to which.
* Needed: a table with one row per outcome and, per row, the next step and the code that is deleted; the measure and the count that decide; the CPU port named as a reference for the look and the per-blast cost, run at 32, 128 and 400 only (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`); the stage 1 result and decision written into the repo before stage 2 code starts.

**R2-B6. The "plain instanced quads" path is not defined, and the round 1 blockers come back with it.** (`egm-implementation-readiness` rates this a blocker; `egm-zoom-out`, `egm-comprehension`, `egm-codebase-details`, `egm-design`, `egm-inventive-catalyst` major.)

* Round 1's B1 asked whether one instance is one effect or one shape. The research says the question "disappears" for the pass (`concepts_research.md:161`). It remains for the quads leg (`concept.md:9`).
* The two answers are different programs. One quad per effect is 2,000 to 5,000 instances and about 80 million shader runs at 2,000 (`concepts_research.md:142`), each as costly as one evaluation in the pass. One quad per shape is about 150 shapes per blast (`concepts_research.md:99`), so 300,000 instances at 2,000, each cheap.
* Also open for this leg: CPU simulation with shapes uploaded each frame or a formula in the shader (`concepts_research.md:91-92`); how colour order is kept (round 1 B6); whether it draws into the same 640×360 target with the same output format.
* `egm-zoom-out` and `egm-implementation-readiness`: the number this leg produces depends on these choices more than on anything measured, so the way it is built can decide the comparison.
* Needed: a definition of the quads leg at the same level as the pass, or its removal from stage 1.
* Open disagreement on the variant:
  * One quad per effect that calls the same kind function as the pass, sized to the bound, drawn into the same target (`egm-design`, `egm-implementation-readiness`). Both GPU paths then run the same code per evaluation, and the measurement isolates tile lists against the rasteriser.
  * One quad per shape, fed by a second painter that appends an instance per drawing call from the existing simulation, with `explosion.rs` unchanged (`egm-zoom-out`). It keeps the draw order and can be built in about a day, but its CPU cost alone is about 4.5 ms at 2,000 by `egm-zoom-out`'s estimate.
  * One `MultiMesh` in draw order into the same target, or the leg dropped (`egm-codebase-details`).
  * `egm-inventive-catalyst` proposes cheap tests of the pass first and accepts that the quads may never be measured.

**R2-B7. The pass is built before the measurement that decides whether it is needed, and stage 1 builds the explosion three times before the first number.** (`egm-zoom-out` rates this a blocker; `egm-inventive-catalyst`, `egm-design`, `egm-implementation-readiness` major.)

* The reason for the pass is unmeasured. The 80 million figure is 2,000 × 40,000 cell visits; the 40,000 comes from dividing 0.12 ms by an assumed 3 ns per visited pixel, marked "(inference)" (`concepts_research.md:79`), and the section that proposes the pass says "Nothing in this section is measured" (`concepts_research.md:142`). The 40,000 is near the peak of one blast, not its average over 1.6 s (`egm-zoom-out`).
* Fewer shader runs is not less arithmetic. Two lenses computed the comparison and got different results:
  * `egm-zoom-out`, with the research's 50 to 150 steps per evaluation: the pass at its cap is 3.7 million evaluations (`concepts_research.md:159`), so 185 to 555 million steps per frame; quads at 2,000 blasts are 800 to 1,600 million. The gain is 1.4 to 9 times at 2,000. At 400 blasts the quads need 160 to 320 million steps, below the pass at its cap.
  * `egm-design`, with its own 500 to 1,400 steps per evaluation and the side panels left out: the pass at its cap is 1.0 to 2.9 thousand million steps per frame against 0.8 to 1.6 thousand million for the quads. By that count the pass is not cheaper.
* Stage 1 as written needs the explosion as a CPU simulation, as formulas for quads and as a function of position, plus a records texture, tile lists, a tracked-position table and a shader meant for all kinds. Round 1's M7 asked for the one-day quads test first.
* Parts that stage 1 does not need (`egm-zoom-out`, `egm-design`, `egm-structural`): the tracked-position table (a blast has a fixed position); the "one shader for all kinds" decision (stage 1 has one kind); the CPU leg at 2,000 and 5,000; the 5,000 point on the pass, which measures only list building and drops.
* Needed: a decision on the order of work in stage 1, with a gate after each step that can stop the bet.
* Open disagreement on what comes first:
  * `egm-zoom-out`: quads first (stage 1a) at 400 and 2,000 with and without a drop rule; the pass (stage 1b) only if 1a misses the pass line. If the author wants the pass whatever the quads show, drop the quads leg. Before any tile list, one shader with a fixed loop over 16 stacked blasts gives the pass's worst-case time and the look of sectors.
  * `egm-inventive-catalyst`: three throwaway steps: a dummy kind with a set number of steps and every list filled to the cap; a histogram of entries per tile from logged blast positions of a real run; the look test on the CPU painter. Then write the explosion only for paths still alive.
  * `egm-design`: keep the scene, and measure the pass by fill level (every tile holding 1, 4, 16 and 32 entries) in addition to live count.
  * `egm-implementation-readiness`: keep both GPU paths with a shared kind function, and run the comparison twice, once at equal output (all paths draw only what survived the cap) and once at full output.

**R2-B8. The kind function's inputs and outputs cannot carry what the explosion draws today.** (`egm-comprehension` rates this a blocker; `egm-codebase-details`, `egm-inventive-catalyst`, `egm-implementation-readiness`, `egm-design`, `egm-structural` major.)

* The function "gets back colour, alpha and light" (`concept.md:13`): one colour, one alpha, one light per effect per cell. Today's explosion paints up to ten things per cell in a fixed order (`game/rust/src/pixelfx/explosion.rs:138-159`).
* Back and front across effects. Today all back layers (scorch, smoke) of all blasts are painted first, then all front layers (`game/rust/src/pixelfx/layer.rs:72-76`). With one result per effect walked newest first, a newer blast's scorch and smoke cover an older blast's fire. The concept does not say whether this change of look is intended. Six lenses raise it.
* Two kinds of alpha. `put` makes an opaque pixel dithered away below alpha 1 (`game/rust/src/pixelfx/painter.rs:104-111`); `blend_px` is true blending for smoke (`:127`). The look requirement names both (`concept.md:27`) and the quality bar forbids dithered smoke (`docs/AUTHORING.md:183`). One returned alpha does not say which is meant.
* Dither is indexed by the absolute cell (`game/rust/src/pixelfx/painter.rs:105`). The function receives only the position relative to the effect (`concept.md:13`). For an effect that follows a moving object the pattern would move with it.
* "Light" is not defined as a number or a colour, and "the light is at full" has no definition (see R2-M1).
* Where the 8-step colour ramp comes from is not stated. It is built on the CPU today, and the record list has one "colour" (`concept.md:23`).
* Units are missing: position in cells or view pixels, whole or fractional; age in seconds or as a share of the duration (`egm-comprehension`).
* Needed: the signature written in full. Four lenses suggest the same shape: inputs absolute cell, relative position, age and record; outputs back colour, front colour and light, with two running results in the loop joined at the end, and dither resolved inside the function (`egm-codebase-details`, `egm-implementation-readiness`, `egm-inventive-catalyst`, `egm-comprehension`). Cost: a second colour sum, and the early stop waits until the front result is opaque. `egm-codebase-details` suggests keeping the ramp on the CPU and writing it once per weapon colour into a palette texture row.

**R2-B9. Each kind has a second half on the CPU that the concept does not describe.** (`egm-structural` rates this a blocker; `egm-design`, `egm-implementation-readiness`, `egm-comprehension`, `egm-inventive-catalyst` major.)

* To list an effect in a tile the CPU must know where the kind can draw at its current age. The shader's skip test uses "the effect's radius" (`concept.md:13`) and needs the same value. No single radius describes the explosion: scorch stays inside the blast radius, sparks reach 2.2 times, the flash light 3 times for the first 0.35 s (`game/rust/src/pixelfx/explosion.rs:100`, `:267-269`).
* A bound that follows age is a second function per kind, written in Rust, that must agree with the shader function. Too small, and the shape is cut along a 16-cell tile edge with no error. Too large, and list places are wasted. No compiler connects the two.
* Adding a kind touches: the kind number in Rust and in the shader, record packing, the bound in Rust, the shader function, the dispatch in the shared loop and the preview. The concept lists none of these places.
* Needed:
  * One registration table per kind from which both sides are derived or checked: kind number, record fields used, bound as a function of age or a fixed worst case, duration, shader function name.
  * The bound written by the CPU into the record or the list entry each frame, so the shader's skip test and the list build read one value (`egm-structural`, `egm-design`). `egm-design` suggests one four-float texel per entry holding position, bound and record number, which makes the bounds test one texture read.
  * A debug view that draws the bound and marks cells where a kind returned output outside it; `egm-inventive-catalyst` suggests the preview check this by rendering with and without the bound test.

**R2-B10. None of the three data layouts is written down, and one stated size contradicts the stated format.** (`egm-implementation-readiness` rates this a blocker; `egm-structural` major; `egm-design`, `egm-inventive-catalyst`, `egm-codebase-details` minor.)

* The concept names records, tracked positions and tile lists as "float data textures read with `texelFetch`" (`concept.md:17`) and gives no field list, texel format, size or capacity for any of them. Round 1's M2 covered one texture; there are now three.
* The research's list size, 40×23 tiles × 32 entries in about 59 KB (`concepts_research.md:162`), is 2 bytes per entry. A 16-bit float holds whole numbers exactly only up to 2,048, so record numbers at the 5,000 test point would point at the wrong record. 32-bit floats make the list about 118 KB. Five lenses raise this.
* Not stated: where a tile's entry count is stored; the meaning of the last tile row (360 / 16 = 22.5); whether "newest" means start time or record number; the unit of position and radius (today cells, converted at `game/rust/src/pixelfx/layer.rs:57-58` after a conversion in the caller at `game/rust/src/lib.rs:526`); capacity, the rule when full and how a slot is freed; whether direction, duration and strength (`concept.md:23`) have fields in stage 1.
* A whole-texture upload of 921,600 bytes was measured at 0.03 to 0.04 ms (`/tmp/pfx-game-perf.md:25`), so uploading records and lists whole each frame is affordable. The concept's "write one record per effect when it starts" (`concept.md:7`) may lead an implementer to build a partial-update scheme that is not needed (`egm-implementation-readiness`).
* Needed: one table per texture with format, width, height and each field's texel, channel, unit and writer; the capacity and the full rule; a test that writes known values and reads them back through the shader, including record 4,999. `egm-implementation-readiness` suggests records kept in a ring in start order, so the record number is the age order and the lists need no sorting.

**R2-B11. One premultiplied target gives the whole effect image one depth among the game's sprites.** (`egm-structural` rates this a blocker; `egm-inventive-catalyst` major; `egm-design` minor; `egm-codebase-details` notes it.)

* The game draws burning ground under the enemies (`game/rust/src/lib.rs:592-596`), then enemies (`:598-601`), then flashes (`:636-654`). The explosion's scorch and smoke are its back layer, meant to lie on the ground (`game/rust/src/pixelfx/explosion.rs:137-145`). Today the effect sprite is one child on top of all of this (`game/rust/src/lib.rs:482`), so scorch covers enemies. Round 1 raised this under B6.
* A `canvas_item` shader has one colour output. One target drawn over the scene (`concept.md:17`) makes that fault permanent. Ground marks under enemies and light over them need two targets, which means running the pass twice.
* The UI sits on its own `CanvasLayer` added later (`game/rust/src/lib.rs:1173`) and stays on top.
* Needed before stage 1: one depth or two. Two means two passes, each with the full fixed cost, which doubles the number stage 1 is meant to produce. If one: state that all effects draw above all sprites and either remove ground elements from the test explosion or accept scorch over enemies in writing. Name the node that owns the composite and its place in the tree.
* Pattern from `egm-inventive-catalyst`: one taller target with two regions drawn at two depths, each region reading only the entries tagged for it. It doubles the fixed number of shader runs.

**R2-B12. Four things now draw a blast and no switch exists.** (`egm-implementation-readiness` rates this a blocker as part of its scene finding; `egm-codebase-details` and `egm-structural` rate it major. Round 1 B5, worse.)

* `--pixelfx` is a yes/no flag tested with an exact match (`game/rust/src/lib.rs:111`, `:480`). A value such as `--pixelfx=gpu` would turn the CPU path off without a warning (`egm-codebase-details`).
* The texture flash for a blast is drawn whatever the flags say (`game/rust/src/lib.rs:636-641`). With `--pixelfx` every blast is drawn twice today. With two more paths there are four drawers.
* The CPU layer keeps at most 32 blasts and removes the oldest with `Vec::remove(0)` (`game/rust/src/pixelfx/layer.rs:19`, `:52-54`). It must be changed to take part, and the concept does not say how the baseline may be edited without losing it as a baseline.
* The layer field is one concrete type (`game/rust/src/lib.rs:448`).
* Needed: one flag with a value (`cpu`, `quads`, `pass`, and `off` for the zero line of R2-B4), with a warning on unknown values; whether the bare `--pixelfx` keeps its meaning; the texture blast skipped when a pixel path owns blasts; each GPU path in its own module behind the spawn interface of R2-B3; the CPU module changed only by making its cap a parameter; the project file untouched; the deletion list per outcome from R2-B5.

### Major findings

**R2-M1. The ceiling counts evaluations, not work, and the early stop will seldom trigger.** (`egm-design`, `egm-inventive-catalyst`, `egm-codebase-details`, `egm-comprehension`, `egm-zoom-out`)

* "At most 230,400 × N effect evaluations" (`concept.md:14`) leaves out the bounds test that every cell runs for every listed effect: with 32 entries, 64 to 96 dependent texture reads per cell in a full tile whether or not anything is drawn (`egm-design`). The research names this (`concepts_research.md:169`).
* The loop stops when "the cell is opaque and the light is at full" (`concept.md:13`). Light adds per channel and clamps (`game/rust/src/pixelfx/painter.rs:114-123`) and has the weapon's colour, so one channel fills late. `egm-design`: for a red weapon the blue channel fills only after about three full-strength lights. `egm-codebase-details`: for the default fire colour the cell needs more than twice the full-strength flash light before blue reaches 255. In crowded tiles most cells walk the whole list. "Most cells see 0 to 3 effects" (`concepts_research.md:159`) describes a sparse scene.
* A covered cell still calls each kind's whole function to use only its light. Light is the larger share of the work: about 24,000 of 40,000 cell visits per blast (`concepts_research.md:144`), and it is what stretches the bound and fills the lists (R2-B1).
* The cost of one evaluation has no limit. One kind with a slow function raises the worst case for every cell.
* 44 % of the cells are side panels with empty lists, so the worst case is about 129,600 × N (`egm-design`).
* `egm-design` estimates that the worst case probably fits in 3 ms on the RX 6900 XT and would not on integrated graphics. The GPU figure it uses is quoted from memory and was not checked.
* Needed: the ceiling stated as cells × (list length × bounds tests + N × the dearest kind's cost); one cost figure per kind (GPU time with every tile filled to the cap with that kind) as the gate for accepting a kind; a decision on whether light behind an opaque cell may be dropped, which would let opacity alone end the loop.
* Alternative raised by four lenses: take the light out of the ordered pass (see "Raised in review, undecided").

**R2-M2. At the cap the picture breaks along tile edges, effects vanish in the middle of a fade, and "newest first" drops long-lived kinds first.** (`egm-design`, `egm-comprehension`, `egm-implementation-readiness`, `egm-structural`, `egm-inventive-catalyst`, `egm-codebase-details`)

* The list is cut per tile. An effect that is listed in one tile and not in the next ends at a straight line 16 cells long, and the line moves each time a newer effect touches the tile.
* When a new effect enters a full tile, the oldest listed one disappears there in one frame. `egm-implementation-readiness`: with 65 entries per tile a blast is pushed off a tile's list about 0.4 s after it starts. Round 1's flicker came from reused slots; round 2 removes that cause and adds this one.
* One key decides both what is on top and what is dropped. Long-lived effects are the oldest by construction: burning ground lasts 2 s (`game/rust/src/strike.rs:26`), a trail is older than every flash around it. Small frequent kinds (up to 400 flashes today, `game/rust/src/strike.rs:35`) can fill a tile's places and remove an explosion or a trail from it.
* Blasts started in the same frame share one start time (`game/rust/src/lib.rs:525`). Without a second sort key their order can change between frames.
* Stage 1 has one kind, so none of this is exercised before the path is chosen (`egm-structural`).
* Needed: a second, stable sort key (the record number); a rule for what is cut first that is not start time alone; drop counters per kind; a debug view that tells a cap drop from a fault in a kind function.
* Options, not agreed: places reserved per class of kind (`egm-design`); a survival class per kind for dropping and start time for order (`egm-inventive-catalyst`); a fixed layer per kind, then start time (`egm-structural`); cutting whole effects with a short fade in place of single tiles (`egm-design`); a fade in the shader for the last entries of a list (`egm-implementation-readiness`).

**R2-M3. Thin, long shapes are listed by a circle.** (`egm-inventive-catalyst`, `egm-design`, `egm-comprehension`, `egm-structural`)

* The skip test is a radius (`concept.md:13`); lightning and trails are a line through tracked points (`concept.md:16`). The research lists the waste as a risk with no answer (`concepts_research.md:169`).
* `egm-design`: a chain 300 cells long has a bounding circle that touches about 280 tiles, more than half the play area. `egm-inventive-catalyst`: a Tesla Coil chain of 6 jumps (`game/rust/src/arsenal.rs:256`), 125 cells end to end, touches about 60 tiles while the bolt crosses about 15; listed per jump, each circle touches about 11 tiles and the jump crosses 4 to 5. The two lenses use different chain lengths.
* Every cell in a listed tile pays a bounds test, and the bolt takes one of the tile's places.
* The concept does not say whether a chain is one effect or one per jump, how the jagged path comes from seed and age, or how many points an effect may use.
* Needed: one list entry per line segment with a capsule (distance to the segment) as bound, decided in stage 1 because it fixes the list entry format. Trade-off: more entries per long effect, and a bolt can be dropped in part.

**R2-M4. Stage 1 chooses the path on the kind that suits the pass best, and stage 2 forces one winner on kinds that do not share a best path.** (`egm-zoom-out`, `egm-implementation-readiness`, `egm-structural`)

* The stage 1 winner is decided by a large, round, overlapping effect. Muzzle flashes and death bursts are small, short and many: in the pass each takes one of a tile's places and makes all 256 cells of the tile run its bounds test. Lightning and trails are the weak case for tiles (R2-M3).
* Death bursts and muzzle flashes are drawn as textures today, up to 400, and their cost was never measured (`/tmp/pfx-game-perf.md:47-53`). Round 1's question whether live drawing is justified per kind is not answered.
* If the quads win stage 1, round 1's B6 and B1 return in stage 2 and the concept no longer has an answer for them (`egm-structural`).
* Stage 2 has no baseline for kinds the CPU port never drew. Trails do not exist in the game: `Shape` has blast, pulse, arc, death and muzzle only (`game/rust/src/strike.rs:37-48`).
* Needed: stage 2 picks a path per kind and leaves death bursts and muzzle flashes on textures unless a measurement shows a reason to move them (`egm-zoom-out`); one line-shaped test kind in stage 1, a segment between two fixed points, or a statement that the stage 1 choice is provisional (`egm-implementation-readiness`, `egm-structural`).

**R2-M5. The CPU list build grows with the number of effects, and its estimate is low.** (`egm-design` rates this major; `egm-inventive-catalyst` minor; `egm-implementation-readiness` includes it in a major finding.)

* The 0.2 ms (`concept.md:18`) rests on 34,000 entries (`concepts_research.md:162`), about 6 ns per entry, unmeasured.
* With the bounds of R2-B1, at the same rate per entry:

  | Live blasts | Research | `egm-inventive-catalyst` | `egm-design` |
  |---|---|---|---|
  | 2,000 | 0.2 ms | 0.3 to 0.6 ms | 0.4 to 0.85 ms |
  | 5,000 | not given | 0.8 to 1.5 ms | 1.0 to 2.1 ms |

  Entries handled at 2,000: 68,000 to 145,000 (`egm-design`), 60,000 to 144,000 (`egm-codebase-details`), about 60,000 (`egm-implementation-readiness`).
* Effects that follow an object need its position on the CPU every frame to be listed in the right tiles. Round 1's "write once, then never touch the record" no longer describes the CPU side (`egm-design`).
* The build needs effects in start order. With reused record slots, slot order is not start order, so the build needs its own ordered structure or a sort every frame.
* Needed: the build timed on its own and reported next to GPU time.
* A conflict named by `egm-inventive-catalyst`: walking effects newest first and stopping once every tile is full caps the build (also suggested by `egm-design`), but the "leftover light" pattern for dropped entries needs the rejected entries. The two cannot both be had in full.

**R2-M6. One shader for all kinds gives no isolation between the agents who write them.** (`egm-inventive-catalyst`, `egm-structural`, `egm-codebase-details`, `egm-comprehension` rate this major; `egm-design` minor.)

* "A compile error in one kind stops every effect. The shader grows with each kind." (`concepts_research.md:170`). The concept adopts the single shader (`concept.md:7`) and names no measure against this.
* The concept gives no file layout, dispatch rule or helper list. If every agent edits one file, two agents conflict, and a helper changed for one kind changes every kind.
* One GPU time for the pass cannot be split by kind. The JS library's bar has a per-effect limit, "under 2 ms a frame" with a checker (`docs/AUTHORING.md:196`); nothing replaces it.
* `egm-inventive-catalyst` cites Godot's shader preprocessor documentation as saying that all run-time branches are compiled and can slow a shader, so adding a kind can slow every other kind. This was not re-checked for this brief.
* Stage 1 measures a shader with one kind and no branch, so its number is a lower bound for stage 2 (`egm-structural`).
* One gain: a single shader compiles once at load, which removes the first-use stall per kind from round 1's M10.
* Needed: one include file per kind with one entry function of a fixed signature; dispatch and kind numbers generated from the registration table of R2-B9; a preview build that holds only the kind under test and fails on a compile error; a "this kind only" switch so each kind is timed alone; a rule that the game keeps running without the effect layer when the shader fails; a dump of one frame's records, tracked table and tile lists that the preview can load. `egm-structural` asks that stage 1 measure with a dispatch over at least two kinds, even if the second is a stub.

**R2-M7. Nobody owns the tracked-position table, and its rules run against the game's data.** (`egm-structural`, `egm-comprehension`, `egm-implementation-readiness`; `egm-codebase-details` minor)

* The concept says the CPU "updates a table of tracked positions" (`concept.md:7`, `:18`). It does not say which module writes it, who assigns rows, when a row is freed, how a record points into it or how many points one effect may use.
* Enemies have a stable id (`game/rust/src/lib.rs:131-134`) and are removed inside the battle step (`game/rust/src/battle.rs:116`). Projectiles have no id of their own (`game/rust/src/projectile.rs:111-136`), so a trail cannot refer to a projectile today.
* A trail needs past positions. Sampled once per frame, a trail's length in cells depends on the frame rate (`egm-structural`).
* Table size depends on whether the projectile count is the 200 of the requirements (`concept.md:22`) or the code limit of 1,500 (`concepts_research.md:74`).
* Needed: the effect system owns the table and hands out handles (track, move, release); a stated rule for a released row (stays readable until the last effect that refers to it ends, or the record copies the last position); history sampled on the effect clock at a fixed interval; a stable id or stored handle for projectiles; the table left out of stage 1.

**R2-M8. The clock is still unowned, and now the CPU and the shader must agree on it within one frame.** (`egm-structural` rates this major; `egm-implementation-readiness` minor; `egm-design`, `egm-codebase-details` note it as open.)

* Kinds are functions of "position and age" (`concept.md:16`). The concept does not say where "now" comes from. Round 1's M4 is unchanged in the text.
* The CPU now reads age too: to end records, to compute bounds for the lists and to order them. If the shader reads Godot's `TIME` and the CPU reads its own sum of `delta`, effects are listed for tiles they no longer cover.
* The two existing clocks still disagree: the CPU layer advances every frame (`game/rust/src/lib.rs:524-528`), the texture flashes only inside the battle step (`game/rust/src/strike.rs:243-245`).
* Needed: one effect clock owned by the effect system, advanced by one call per frame with a step the game chooses (zero while frozen); the same value used for the list build and passed to the shader in that frame; start times stored on that clock, with the base reset before 32-bit float precision matters. For stage 1 a fixed step is enough.

**R2-M9. The single premultiplied target is not what the CPU port shows today, and the Godot settings it needs are unstated.** (`egm-codebase-details`, `egm-implementation-readiness` rate this major; `egm-design`, `egm-inventive-catalyst`, `egm-zoom-out` minor.)

* Today light is not added to the scene. The composite turns light into colour whose alpha is the larger of the colour alpha and the brightest light channel (`game/rust/src/pixelfx/painter.rs:42-66`), and the sprite uses default blending. The new target adds light to the scene (`concept.md:17`). Over a bright floor the paths give different brightness for the same blast, on both GPU paths, for a reason unrelated to particles.
* The shader inside the `SubViewport` must write its values unblended. With the default blend its output is multiplied by its alpha, and a cell with light and no colour comes out empty. The concept names a blend mode only for the outer draw. Four lenses infer this from Godot's documented blend formula; none ran it.
* Also unstated: a transparent background for the `SubViewport`; nearest filtering on the node that shows it (the game sets the default filter to linear with mipmaps, `game/rust/src/lib.rs:457-459`, and today's sprite overrides it, `game/rust/src/pixelfx/layer.rs:44`); the update mode; where the shader file lives and how the material gets its textures; what happens when no effect is live (today the sprite is hidden and the frame skipped, `game/rust/src/pixelfx/layer.rs:67-70`).
* Needed: these settings in the concept, confirmed in Godot; and either the CPU leg changed to the same premultiplied output or the difference accepted in writing before the look is judged.

**R2-M10. Agent previews are permitted and still not specified.** (`egm-comprehension`, `egm-implementation-readiness` rate this major; `egm-inventive-catalyst` minor. Round 1 B4, partly resolved.)

* "Agents may open a Godot window on the author's desktop" (`concept.md:25`) gives no command, no output file, no way to get shader compile errors back and no place in a stage. An agent cannot watch a window.
* Godot's `--headless` mode cannot render. Checked on Godot 4.7.2: a script that reads a `SubViewport` image under `--headless` gets no image and an error from the dummy texture storage (`servers/rendering/dummy/storage/texture_storage.h`). The preview therefore needs a session with a real renderer.
* The game starts in exclusive fullscreen (`game/godot/project.godot:15`), so an agent's preview takes the display, and several agents compete for it (`egm-inventive-catalyst`).
* An agent gets no cost budget for its function and no reading of its cost (`egm-comprehension`).
* Needed: a decision whether the preview command is a stage 1 deliverable, with inputs (kind, seed, radius, colour, times) and outputs (PNG files, log, exit code, the kind's time). `egm-implementation-readiness` and `egm-codebase-details`: the stage 1 scene and the preview need the same parts, so one harness with `--fixed-fps`, `--quit-after` and `--write-movie` or an image save on fixed frames serves both.
* `egm-inventive-catalyst` suggests running previews in a compositor without an output and reports that `gamescope` on this machine lists a `headless` backend. It was not tested with Godot.

**R2-M11. The pass replaces the way effects are written, and that cost is not counted.** (`egm-zoom-out`; also `egm-comprehension`, `egm-codebase-details`, `egm-structural` under round 1 M9.)

* Every effect must become one closed function of position and age with a bounded cost per cell. Nobody has written an effect this way. The library's method is drawing shapes with a painter after spawning particles (`docs/AUTHORING.md:16`, `:157-163`), and the game's explosion follows it (`game/rust/src/pixelfx/explosion.rs:138-159`).
* A kind that cannot be written as such a function (free particles that cross each other, anything with state) has no place in the pass. With quads, the painter's shape list is the interface and both styles can feed it.
* "None of the 244 existing JS effects have to carry over" (`concept.md:26`) gives up the effects. It does not say the painter vocabulary and the agents' working method are given up too.
* `docs/AUTHORING.md:184` still asks for sparks that "fall and bounce", and its render and check commands (`docs/AUTHORING.md:207`, `:213`) do not apply. The concept does not say which parts of that file agents follow.
* Needed: the stage 1 result reports, per path, how the explosion had to be rewritten and how long it took; a short authoring guide with the signature, the helper list and one complete example kind. `egm-comprehension` suggests shader helpers that read like today's drawing calls (`disc`, `ring`, `segment`), so agents translate a known style.

**R2-M12. The load behind "thousands" is still a wish, and it now decides the design.** (`egm-zoom-out` rates this major; round 1 rated it minor. Also `egm-inventive-catalyst`.)

* 2,000 live blasts of 1.6 s mean 1,250 new blasts per second. No endless run was ever instrumented (`/tmp/pfx-game-perf.md:41-45`). The only evidence is the phrase "by the hundred" (`game/rust/src/strike.rs:30`).
* If the real peak is a few hundred live blasts, quads at 400 (16 million fragments, `concepts_research.md:99`) may meet 3 ms with no cap and no new way of writing effects. If it is several thousand, most blasts are hidden behind newer ones and a drop rule is needed on any path.
* Needed: a count of `battle.fx.blasted` per frame (`game/rust/src/lib.rs:525`) in one late endless run, with peak rate, radii and positions logged, before either GPU path. `egm-inventive-catalyst` asks for a histogram of entries per tile and hits per cell from the same log.

### Minor findings

* **R2-N1. Tile size and caps have no stated reason and no owner.** A circle of radius 20 touches 11 tiles holding 2,800 cells and covers 1,257, so more than half of its bounds tests fail; for a radius of 4 it is about nine in ten (`egm-design`). Tiles of 8 cells cut that waste and multiply entries per effect by about two to three. Make tile size (8, 16, 32), list length and N constants that stage 1 varies, and report every result with the values it was measured with. (`egm-design`, `egm-codebase-details`, `egm-inventive-catalyst`, `egm-implementation-readiness`)
* **R2-N2. The bounds test may save less on a GPU than a count per cell suggests.** GPUs run fragments in groups that share one instruction stream; if any cell of a group is inside an effect's radius, the whole group steps through the kind's function. This is an inference, not a measurement. (`egm-design`)
* **R2-N3. The pass has a fixed cost with nothing on screen, and 44 % of its cells are side panels.** The play area is the middle 720 of 1,280 view pixels (`game/rust/src/lib.rs:86-88`). 360 is not a multiple of 16, so the last tile row is half a tile. Stop updating the viewport when no effect is live. Reviewers differ on how much the panels matter: `egm-design` and `egm-zoom-out` say their lists are empty and they cost almost nothing; `egm-structural` says a 360×360 grid changes the measured result by almost half and must be decided before the measurement. (`egm-inventive-catalyst`, `egm-structural`, `egm-zoom-out`, `egm-design`, `egm-comprehension`, `egm-implementation-readiness`)
* **R2-N4. New terms are undefined or collide with existing ones.** `game/GLOSSARY.md` has no entry for effect, kind, record, cell, tile, sector, tracked position, cap or "winning path". "Cell" already names the enemy lookup grid in `game/rust/src/strike.rs`, "tile" a UI panel texture, "blast" a damage struct (`game/rust/src/strike.rs:83`), and "kind" has three meanings in code. (`egm-comprehension`, `egm-structural`, `egm-implementation-readiness`, `egm-codebase-details`)
* **R2-N5. The baseline is weaker than the concept states.** The 0.12 ms per blast is an offline benchmark that "has not been timed in-game" (`/tmp/pfx-game-perf.md:35`), and its probes are not in the repository, so it cannot be re-run. "About 90 % painting" (`concept.md:37`) was split out on the deleted side-view effect (`/tmp/pfx-game-perf.md:11-20`); the current effect was timed as one figure (`/tmp/pfx-game-perf.md:28`). Stage 1 will produce the first in-game figure. (`egm-codebase-details`, `egm-implementation-readiness`)
* **R2-N6. The requirement counts do not match the code.** The requirement says 400 enemies (`concept.md:22`); endless mode stops at 350 (`game/rust/src/endless.rs:34`). Stage 1 no longer depends on this; stage 2 does. A forked chain is many two-point arcs in one frame, so one chain can fill the tile lists along its path. (`egm-codebase-details`)
* **R2-N7. "At 1080p" reads as if resolution changes the work.** The pass always runs at 640×360 (`concept.md:24`); only the final stretch scales with the window. Say whether 1080p is only the window size for the measurement. (`egm-comprehension`, `egm-design`)
* **R2-N8. Spawn events still depend on one battle step per frame.** `fx.blasted` is cleared at the start of each step (`game/rust/src/battle.rs:111`) and drained once per frame, only when the layer exists (`game/rust/src/lib.rs:524-526`). The scripted scene avoids this only if it calls the spawn interface directly. Faint light also sums differently: the CPU drops light below 0.004 and truncates each add (`game/rust/src/pixelfx/painter.rs:114-123`); a float sum keeps it. (`egm-structural`, `egm-codebase-details`)
* **R2-N9. The single premultiplied target is not specific to the pass.** A quad that writes light with alpha 0 and a quad that writes colour times alpha can share one target under `blend_premul_alpha`, drawn in instance order. If instance order is draw order in Godot, round 1's B6 is solvable on quads too, and the pass loses one of its two reasons. Not verified in Godot. (`egm-zoom-out`)

### Status of round 1 findings

Status is the merged reading of the lenses that reported on each finding. Where they differ, the row says so.

| Label | Round 1 finding | Status after round 2 | What is still needed |
|---|---|---|---|
| B1 | GPU fill cost for 2,000 effects has no estimate; the instance unit is open | Partly resolved | The pass has a ceiling in evaluations. GPU time is still not estimated, steps per evaluation are assumed (R2-B2, R2-M1), the ceiling is reached by dropping (R2-B1), and the instance unit is open for the quads leg (R2-B6). |
| B2 | The stress scene does not exist and cannot be repeated | Partly resolved (`egm-design`, `egm-comprehension`, `egm-structural`); `egm-codebase-details` and `egm-implementation-readiness` say open | A scripted, seeded scene is named. Flag, spawn rule, radii, placement, fixed step, duration and output are missing (R2-B3). The whole-game scene of stage 2 still needs the `randf()` sites and the 350 cap changed. |
| B3 | The pass line cannot be measured | Partly resolved (`egm-design`, `egm-structural`, `egm-zoom-out` say mostly; `egm-zoom-out` adds one part is worse) | Milliseconds and VSync off are stated. Spans, viewports, zero line, statistic, window and result file are open (R2-B4). With a cap and no drop limit the line no longer separates pass from fail (R2-B1). |
| B4 | Agents have no way to see their own work | Partly resolved (`egm-inventive-catalyst` says left open) | A window is allowed. No command, PNG output, error path or stage (R2-M10). One broken kind now blanks every preview (R2-M6). |
| B5 | No rule for three drawing paths side by side, or for rollback | Worse | Four drawers of a blast, no switch, no exit per outcome (R2-B12, R2-B5). |
| B6 | One draw call per kind loses the draw order | Partly resolved | Order between effects and kinds on the pass is fixed by the loop, and slot reuse no longer swaps effects. Open: back and front across effects (R2-B8), ties and drops by tile (R2-M2), placement among sprites (R2-B11), order on the quads leg (R2-B6). |
| M1 | Trails and tracked anchors break the write-once model | Partly resolved (`egm-comprehension`, `egm-implementation-readiness` say open; `egm-inventive-catalyst` says resolved in principle) | A shared table is adopted. Owner, row lifetime, history, projectile ids and the rule for a dead object are open (R2-M7); lines need their own bound (R2-M3). |
| M2 | Record layout, units and slot rules are an unwritten contract | Worse (`egm-design`, `egm-implementation-readiness`, `egm-structural`); other lenses say open | Three textures in place of one, none written; an index format that cannot hold 5,000; a per-kind bound in Rust that must match the shader (R2-B10, R2-B9). |
| M3 | The game and the effect system have no defined boundary | Open | Not addressed. The three-way test needs it as the spawn interface (R2-B3). `game/rust/src/pixelfx/layer.rs:14` still imports game constants. |
| M4 | Nobody owns the clock | Open (`egm-structural` says worse) | Not addressed; the CPU now reads age too (R2-M8). |
| M5 | Cost follows area; budget and counters left to stage 2 | Partly resolved | A hard budget and a drop count now exist in stage 1. No limit, no unit, no drop order, and shader-side drops cannot be counted (R2-B1, R2-M2). |
| M6 | The "cell size setting" is the existing stretch; hard cases not covered | Partly resolved | One fixed 640×360 grid is stated. Window sizes that are not a whole multiple and the side panels are open (R2-N3). The world-or-screen question is withdrawn: the game has no moving camera (`game/rust/src/lib.rs:92-93`; `egm-inventive-catalyst`, `egm-structural`). |
| M7 | Stage 1 builds general machinery before the deciding measurement | Partly resolved (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`); `egm-zoom-out` and `egm-inventive-catalyst` say worse | Stage 1 is now a measurement, but it builds three versions of the explosion and most of the pass's machinery before the first number (R2-B7). |
| M8 | No common load with the CPU port; stage 2 mixes test and product | Partly resolved (`egm-design` says open; `egm-codebase-details` says resolved for stage 1 once the cap of 32 is lifted) | Blasts only at fixed counts on all paths. The CPU port cannot run the high counts, the three pictures differ, and stage 2 has no baseline for other kinds (R2-B3, R2-B5, R2-M4). |
| M9 | The contract for writing a kind is not described; the quality bar contradicts the new rules | Worse (`egm-comprehension`, `egm-codebase-details`, `egm-structural`); `egm-implementation-readiness` says open, `egm-inventive-catalyst` partly resolved | The contract is now a position function built from sectors plus a CPU bound, described in one sentence (R2-B8, R2-B9, R2-B2, R2-M11). |
| M10 | Shader faults are hard to see and to reproduce | Open (`egm-structural` says worse; `egm-design`, `egm-codebase-details`, `egm-inventive-catalyst` say mixed) | One gain: one compile at load. One loss: a compile error blanks every effect, and a tile fault looks like a kind fault. No debug view, warm-up or error check is in the concept (R2-M6, R2-B4). |

Round 1's minor findings: undefined terms is worse (R2-N4); "the counts do not define the load" is now major (R2-M12); "live drawing is not justified per kind" is open and sharper (R2-M4); spawn events per battle step is open (R2-N8); "the shared library can grow into one large shader" is now the design (R2-M6); the reason for rejecting the multi-threaded CPU painter is recorded under "Rejected during ideation" and closed.

### Inventive contradictions and suggested patterns

`egm-inventive-catalyst` reads round 2 as moving the round 1 conflict between effect count and cost to new places. Each row names what is wanted on both sides, the pattern suggested to remove the conflict, and its price.

| Contradiction | Pattern | Trade-off |
|---|---|---|
| A hard limit on work per cell, and effects that never visibly vanish (R2-B1) | *Segmentation:* list colour and light separately; colour needs order and a small bound, light needs neither. | Two lists and two bounds per effect. |
| Same | *Dynamics:* count the cap in hits per cell, not entries per tile; lists of variable length with two limits, entries read (for example 64) and kinds evaluated (for example 8). | One more indirection and spread texture reads. |
| Same | *Blessing in disguise:* do not delete what does not fit; the CPU adds each rejected entry's light to one leftover value per tile. Under lasting overflow, effects that start in full tiles get a shorter smoke and scorch tail, chosen once at the start. | Leftover light has no shape; a seam can show at tile borders; the CPU needs each kind's light strength as a second formula; the look depends on load. Conflicts with stopping the list build early (R2-M5). |
| Same | *Self-service check:* render the same seeded frame with and without the cap and count differing cells. | Needs a slow reference mode, a larger list store and a tolerance the author sets. |
| Free, overlapping particles, and a cost per cell that does not depend on their number (R2-B2) | *Segmentation by size:* a short loop over the few large particles, walked from the top of the draw order down and stopped at the first opaque hit; sectors for the many small ones. | Cost depends on the count of large particles again, with a fixed ceiling (20 fireballs at radius 30); agents learn two building blocks. |
| Same | *Dynamics inside the sector:* the hash decides whether a sector holds 0, 1 or 2 particles, with a free angle inside it. | Up to twice as many particles read per cell. |
| Same | *Preliminary action:* write the explosion as a function of position and age on the CPU painter, which can already run a function per cell (`game/rust/src/pixelfx/painter.rs:176`), and compare contact sheets with today's explosion before any shader exists. | A second implementation. `egm-inventive-catalyst` says it must be thrown away after the test or it becomes the CPU twin round 1 argued against; `egm-codebase-details` wants to keep it as the shared specification and the agents' PNG source. Left open. |
| One loop, one stop rule and one target, and early stops, light at its own detail and ground marks under enemies (R2-M1, R2-B11) | *Extraction:* each kind is two functions, `colour` and `light`; the loop calls both until the cell is opaque and only `light` after. | Shared particle code runs twice on cells that need both. |
| Same | *Segmentation:* light in its own unordered list or a coarser grid sampled once per cell. | A second target ends the single-target composite. |
| One sort key for what is on top and what is dropped (R2-M2) | *Extraction:* two keys. A survival class per kind decides what stays; start time decides order among those that stay. | The CPU needs one pass per class or a small sort per tile; the class table needs an owner. |
| One pass over all kinds, and kinds written, compiled and measured alone (R2-M6) | *Segmentation* and *cushioning in advance:* one include file per kind; a preview build with only the kind under test; the full shader compiled as a gate before a kind is merged; the CPU half as a table row. | A list file or generator to keep; timing of the single-kind build differs from timing inside the full shader; a table cannot express every bound. |
| One bound shape for all kinds, and long thin shapes (R2-M3) | *Segmentation:* one list entry per line segment with a capsule bound. | More entries per long effect; a bolt can be dropped in part. |
| Certainty from a three-way comparison, and a fast, cheap answer (R2-B7) | *Cheap dispensables:* a dummy kind at the cap, a histogram from a logged run, the CPU look test. | A dummy kind has no branches or texture reads like a real one; the quads may never be measured. |

Two smaller patterns from the same lens: a lasting target for the slow tail (smoke and scorch after 0.9 s are stamped into a target that fades), which cuts each blast's time in the lists by about 40 % and puts state on the GPU; and spawn-time relief, where the game picks a shorter variant of an effect in full areas, as it already caps fires and aftershocks at 64 (`game/rust/src/strike.rs:29-33`).

### Ideal Final Result

Assembled from `egm-inventive-catalyst`, with support from the other lenses:

* The cap exists and nobody can find it in the picture. What is cut is hidden behind newer effects or below one colour step by measurement, and what does not fit turns into a coarser glow, not a hole.
* Particle count matters only on cells where particles overlap, and there the topmost one ends the search.
* A cell stops paying for colour once it is covered, and pays for light at the resolution light needs.
* What is on top follows time; what survives follows what the player needs to read.
* A line costs the tiles it crosses, not the circle around it.
* An agent adds one file and one table row, and one preview command reports whether the kind compiles, stays inside its bound and fits its time budget. The shader under test is the shader that ships.
* The worst-case cost of the pass is one number, known before any effect is written.
* All paths in a comparison draw the same set of effects from one spawn interface, on one clock, and the result file says what was drawn and what was not.

## Goals vs. Non-Goals

* **In-Scope Goals:**
  * A pass or fail answer on whether pixelfx-level detail can be drawn live for thousands of effects with a GPU cost that does not grow with their number.
  * Stage 1: one explosion drawn three ways (CPU port, plain instanced quads, screen-wide pass) in one scripted, seeded scene at 400, 2,000 and 5,000 live blasts, with CPU and GPU time recorded.
  * Stage 2: chain lightning, trails, death bursts and muzzle flashes on the path that won.
  * Pass line: 2,000 live blasts in under 3 ms of CPU plus GPU time per frame at 1080p on the author's machine, VSync off, with an explosion that looks as detailed as today's to the author; dropped effects counted and reported.
  * Per-instance colour, radius, seed, direction, duration and strength; effects that follow moving objects and change shape.
  * A hard pixel grid with dithered fades, additive light and translucent smoke; cells of 3, 4 and 6 screen pixels at 1080p, 1440p and 4K.
  * Effect kinds written by AI agents, with a preview that may depend on Godot and may open a window on the author's desktop.
* **Out-of-Scope Non-Goals:**
  * Carrying over any of the 244 existing JS effects.
  * A target frame rate.
  * Identical pixels for the same seed on every GPU.
  * Baked sprite sheets as the main technique.
  * MultiMesh, compute shaders and a depth buffer inside the screen-wide pass.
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
* **The round 1 concept itself: one instanced draw call per effect kind, shapes and motion computed on the GPU, no limit on layers per cell.** Set aside by author after the round 1 review, which found about 80 million shader runs per frame at 2,000 blasts with no estimate of GPU time; the author asked for an approach with fewer shader runs. It stays in stage 1 as a measured path.

### Raised in review, undecided

* **Quads first, with a gate before the pass** (`egm-zoom-out`): measure instanced quads at 400 and 2,000, with and without the game's own "keep the newest K" rule (`game/rust/src/strike.rs:246-249`), and build the pass only if they miss the pass line. Reason: the pass's reason is an unmeasured estimate, and the quads leg is the one-day test round 1 asked for. Carried over from round 1 ("one-day measurement first"). Raised in review, undecided.
* **Worst-case shader before any pass machinery** (`egm-zoom-out`, `egm-inventive-catalyst`, `egm-design`): one shader with a fixed loop over 16 stacked blasts, or a dummy kind with a set number of steps and every list filled to the cap, or tiles filled to 1, 4, 16 and 32 entries. Reason: it gives the pass's worst-case GPU time, the number the design rests on, without tile lists or a finished explosion. Raised in review, undecided.
* **The quad variant: per effect with the shared kind function, or per shape from the CPU simulation** (`egm-design`, `egm-implementation-readiness` for the first; `egm-zoom-out` for the second). Reason for the first: both GPU paths run the same code per evaluation. Reason for the second: `explosion.rs` stays unchanged, draw order is kept and free particles stay possible; its CPU cost grows with the number of shapes. Carried over from round 1 ("one instance per particle or shape" and "keep the CPU simulation and let the GPU only fill"). Raised in review, undecided.
* **Light out of the ordered pass** (`egm-design`, `egm-codebase-details`, `egm-structural`, `egm-inventive-catalyst`, `egm-zoom-out`): draw light as additive quads or in its own pass, possibly at half or quarter resolution. Reason: light needs no order (`concepts_research.md:55`), is about 60 % of the cell visits (`concepts_research.md:144`) and is what stretches the bound to 3 times the radius; without it the colour bound is near 1.2 to 2 times the radius and stopping at the first opaque cell works. Cost: two targets and two mechanisms, and a look question if light is coarser than colour. Carried over from round 1 ("half-resolution light buffer"). Raised in review, undecided.
* **Explosion as a closed function in Rust first, drawn by the existing painter** (`egm-codebase-details`, `egm-inventive-catalyst`): tests the look of the new particle model without a GPU and gives PNG files. Kept as the shared specification and agents' PNG source (`egm-codebase-details`) or thrown away after the test (`egm-inventive-catalyst`). `egm-comprehension` would write the stage 1 shader explosion as the reference example. Carried over from round 1 ("CPU twin of the shape library for previews"), which `egm-structural` and `egm-inventive-catalyst` argued against. Raised in review, undecided.
* **Two results from the kind function, ground and front, kept as two sums in one walk** (`egm-implementation-readiness`, `egm-codebase-details`, `egm-comprehension`, `egm-inventive-catalyst`, `egm-structural`). Reason: keeps today's rule that all scorch and smoke lies under all fire. Cost: a second colour sum and a later early stop; `egm-structural` counts up to twice the fixed work if it means two targets. Raised in review, undecided.
* **Bounds and record number in the list entry** (`egm-design`, `egm-structural`): one four-float texel per entry. Reason: one read per bounds test and one source for a kind's extent. Cost: the list grows to about 471 KB. Raised in review, undecided.
* **Lines listed per segment with a capsule bound** (`egm-design`, `egm-inventive-catalyst`). Reason: a line then costs the tiles it crosses. Raised in review, undecided.
* **Drop rules other than "oldest per tile"** (`egm-design`, `egm-structural`, `egm-inventive-catalyst`, `egm-implementation-readiness`): reserved places per class, a survival class per kind, a fixed layer per kind, whole effects cut with a fade, leftover light per tile. See R2-M2. Raised in review, undecided.
* **Comparison at equal output and at full output** (`egm-implementation-readiness`; `egm-zoom-out` and `egm-structural` ask for the same drop rule on all paths). Reason: one run answers "which is faster for the same work", the other "what does the cap cost in missing effects". Raised in review, undecided.
* **Pass for blasts only; textures, quads or Godot built-ins for the rest** (`egm-zoom-out`): keep small and thin kinds off the tile lists; `GPUParticles2D` or mesh strips for trails and lightning. Reason: every extra kind competes for the same per-tile cap. Carried over from round 1 ("hybrid with sheets" and "Godot built-ins for some kinds"). Raised in review, undecided.
* **Count the real load first** (`egm-zoom-out`, `egm-inventive-catalyst`): log blasts per frame with positions and radii in one late endless run. Reason: it decides whether a cap is needed at all. Raised in review, undecided.
* **Grid over the play area only, 360×360 cells** (`egm-codebase-details`, `egm-structural`, `egm-inventive-catalyst`, `egm-zoom-out`). Reason: the cap then covers 44 % fewer cells. Cost: glows no longer spill over the panels, and the tile count is not whole. Carried over from round 1. Raised in review, undecided.
* **Tile size and caps as test parameters; smaller or two tile sizes** (`egm-design`, `egm-codebase-details`, `egm-inventive-catalyst`): 8-cell tiles for small effects, 64-cell tiles for wide light. Raised in review, undecided.
* **Records in a ring in start order; `FORMAT_RF` and `FORMAT_RGBAF` uploaded whole each frame** (`egm-implementation-readiness`). Reason: no sorting, exact indices, no partial-update code. Raised in review, undecided.
* **One shader per layer group** (`egm-structural`): ground kinds, body kinds, light. Reason: a compile error stops one group and each shader stays short. Cost: two or three full-grid passes. Raised in review, undecided.
* **The shader hash written with unsigned integers** (`egm-codebase-details`): a port of the existing integer hash gives the same particle layout on every GPU. Raised in review, undecided.
* **Fire as a noise field, and a lasting target for smoke and scorch** (`egm-inventive-catalyst`). Reason: cost independent of particle count; about 40 % less time in the lists. Cost: a different look; state on the GPU. Raised in review, undecided.
* **A compute pass that builds the tile lists** (`egm-design`): kept in reserve, worth its machinery only if the measured CPU build exceeds about 1 ms. Carried over from round 1 in reduced form. Raised in review, undecided.
* **Godot's own tools before a hand-made overlay** (`egm-codebase-details`): `--gpu-profile`, per-viewport render times, `Performance.add_custom_monitor` for live count and drops. Carried over from round 1. Raised in review, undecided.
* **One harness for timing and preview; previews in a compositor without an output** (`egm-implementation-readiness`, `egm-codebase-details`; `egm-inventive-catalyst` for the compositor). Raised in review, undecided.

Dropped from the round 1 list: "one shader for all kinds, branching on the record's kind" (adopted by the round 2 concept); "snap to cells on the main canvas, no `SubViewport`" (the concept now fixes a `SubViewport`); "light-only explosion for stage 1" (the draw-order problem it avoided is handled by the loop order; the split of light from colour replaces it); "multi-threaded CPU painter as a second baseline" (no round 2 lens raised it, and its rejection is recorded above).

## Key Decisions & Staging for Next Steps

### Decisions already fixed

* The test runs inside the game repo; a shared library comes only after it passes.
* Godot 4.7, Forward+ renderer, desktop.
* Scale wanted: thousands of live effects; about 400 enemies and 200 projectiles on screen; chain lightning, explosions, particle trails; a very high level of detail per effect.
* Per instance, at run time: colour, radius, seed, direction, duration, strength. Effects follow moving objects and change shape. Baked sprite sheets are ruled out for this reason.
* The effect grid is 640×360 over the game's 1280×720 view, which is already stretched to the window: cells of 3, 4 and 6 screen pixels at 1080p, 1440p and 4K.
* The look is a hard pixel grid with dithered fades, additive light and translucent smoke. The same seed need not give identical pixels on every GPU.
* None of the 244 JS effects must carry over.
* AI agents write the effects. A preview is required and may depend on Godot. Godot's `--headless` mode cannot render (checked on 4.7.2), so agents may open a Godot window on the author's desktop.
* A target frame rate is not the goal; performance is to be optimised regardless.
* Mechanism under test: the screen-wide pass, as a `ColorRect` in a 640×360 `SubViewport` with a `canvas_item` shader, data in float textures read with `texelFetch`, one premultiplied target drawn over the scene with `blend_premul_alpha`. No MultiMesh, compute shader or depth buffer in that pass. Tiles of 16×16 cells and N = 16 are starting values.
* Two stages: a three-way measurement of one explosion at 400, 2,000 and 5,000 live blasts in one scripted, seeded scene; then chain lightning, trails, death bursts and muzzle flashes on the path that won.
* Pass line: the winning path draws 2,000 live blasts in under 3 ms of CPU plus GPU time per frame at 1080p on a Ryzen 7 7800X3D with a Radeon RX 6900 XT, VSync off, and the explosion still looks as detailed as today's to the author's eye. Effects dropped by the per-tile cap are counted and reported.
* Baseline: the Rust CPU port at 0.12 ms per live blast (3.88 ms for 32), capped at 32 blasts.

### Open questions to answer before a design document

Cap and drops

1. Is a frame with dropped effects a pass? If so, what is the limit and its unit: list entries, effects missing from a tile, or cells that differ from the picture with the caps lifted? (all seven lenses)
2. Is N a limit on entries read or on effects evaluated? Is the list length of 32 a second cap, and is it fixed? (`egm-design`, `egm-implementation-readiness`, `egm-inventive-catalyst`, `egm-comprehension`, `egm-codebase-details`)
3. How are drops counted when the shader cannot report back? (`egm-comprehension`, `egm-design`, `egm-codebase-details`)
4. Do the other two paths get the same drop rule? (`egm-zoom-out`, `egm-structural`, `egm-implementation-readiness`)
5. What may be cut first when a tile is full: the oldest, the weakest, or a fixed order by kind? Which effects must never be dropped (trails, lightning that shows a hit, beams)? (`egm-design`, `egm-inventive-catalyst`, `egm-structural`)

Scene and measurement

6. Which radii, placement area (play square or whole grid), colours and spawn rate define 400, 2,000 and 5,000 live blasts? Is the battle running underneath, or is the scene empty? (all seven lenses)
7. Does the scene advance by a fixed time step on all paths? How many frames are warm-up and how many are measured? (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-comprehension`, `egm-structural`)
8. Which times are summed into the 3 ms: the Rust effect code, Godot's render CPU time, the effect viewport's GPU time, the draw over the scene? Is it the cost of effects alone (frame with effects minus frame without)? Which statistic decides? (`egm-implementation-readiness`, `egm-structural`, `egm-codebase-details`, `egm-design`, `egm-comprehension`, `egm-zoom-out`)
9. Where does 3 ms come from? (`egm-zoom-out`, `egm-design`)
10. How is the window set to 1080p on a machine that runs exclusive fullscreen, and how is "VSync off" confirmed? (`egm-codebase-details`, `egm-implementation-readiness`)
11. Has anyone counted blasts per second in a late endless run? May that count come before stage 1? (`egm-zoom-out`, `egm-inventive-catalyst`)
12. Must the result hold on any GPU weaker than the RX 6900 XT? (`egm-design`; round 1 question 7, still open)
13. Where do results go so runs can be compared across commits? (`egm-codebase-details`, `egm-implementation-readiness`; round 1 question 6, still open)

Stage 1 shape and exit

14. If quads with a "newest K" rule meet the pass line, is the screen-wide pass still wanted? If yes, for what reason other than the 80 million estimate? (`egm-zoom-out`)
15. What is one instance in the quads leg: a whole blast or one shape? CPU simulation or formula? Does it share the kind function and the target with the pass? (`egm-zoom-out`, `egm-design`, `egm-implementation-readiness`, `egm-comprehension`, `egm-codebase-details`)
16. Is the CPU port expected to run at 2,000 and 5,000, or only at lower counts as a reference? May it be rewritten to the closed-form model for the comparison? (`egm-implementation-readiness`, `egm-codebase-details`, `egm-design`)
17. What decides "won" when two paths pass, or none does? Which paths are deleted in each case, and does `game/rust/src/pixelfx/` stay as a reference? (`egm-implementation-readiness`, `egm-structural`, `egm-comprehension`; round 1 question 26, still open)
18. Does "the same explosion" mean the same particles on all three paths? May the explosion's body differ from today's discrete fireballs if it is "as detailed"? (`egm-codebase-details`, `egm-inventive-catalyst`)
19. On what material is the look judged: which radius, which moments, one blast or the crowd, which path as the reference? (`egm-implementation-readiness`, `egm-comprehension`, `egm-codebase-details`, `egm-inventive-catalyst`)
20. Does stage 2 have to put every kind on the winning path, or may each kind use the path that suits it? (`egm-zoom-out`)
21. Which flag selects the path, does the bare `--pixelfx` keep its meaning, and is the texture flash off when a pixel path is on? (`egm-codebase-details`, `egm-implementation-readiness`; round 1 question 23, still open)

Kind contract

22. What exactly does a kind function receive and return: names, types, units? Is light a colour or a number? (`egm-comprehension`, `egm-codebase-details`)
23. Must an older blast's fire stay above a newer blast's scorch and smoke, as today, or is newest-on-top per effect accepted? (`egm-codebase-details`, `egm-comprehension`, `egm-implementation-readiness`, `egm-structural`, `egm-inventive-catalyst`, `egm-design`)
24. Who dithers, and how does an agent ask for a dithered fade as opposed to true blending? (`egm-comprehension`, `egm-codebase-details`)
25. How many sectors and sector layers does the explosion use, what is the rule for particles wider than a sector, and may a kind use plain functions of distance and age next to sectors? (`egm-comprehension`, `egm-implementation-readiness`)
26. Which radius does the skip test use? Is the bound fixed per kind or does it follow age, and who writes it for each kind? What bounds lightning and trails? (`egm-design`, `egm-comprehension`, `egm-implementation-readiness`)
27. Must light from an effect behind an opaque cell still be added? May light be coarser than colour or go to its own pass? (`egm-design`, `egm-inventive-catalyst`)
28. Is giving up the painter way of writing effects acceptable, or does "none of the 244 effects carry over" mean only the effects? Which parts of `docs/AUTHORING.md` still apply? (`egm-zoom-out`, `egm-comprehension`; round 1 question 21, still open)
29. Where does the shader source live, how does a kind's function get into the one shader, and how many files may an agent touch to add a kind? How many kinds are expected in the end, 5 or 50 and more? (`egm-codebase-details`, `egm-structural`, `egm-inventive-catalyst`)
30. How are changes to shared shader code checked against every existing kind? (`egm-structural`; round 1 question 22, still open)

Data, tracked positions and time

31. What is the format of each data texture, and what is the largest record index a list entry must hold? Does the record hold one colour, eight, or a ramp index? Do direction, duration and strength get fields in stage 1? (`egm-structural`, `egm-implementation-readiness`)
32. In which unit are position and radius given, and who owns the conversion? (`egm-comprehension`, `egm-structural`; round 1 question 14, still open)
33. Does stage 1 build the tracked-position table, upload an empty one, or leave it out? (`egm-implementation-readiness`, `egm-zoom-out`, `egm-structural`, `egm-design`)
34. Which module owns the tracked-position table, and what happens to a row when its enemy or projectile is removed while an arc or trail still refers to it? Who stores past positions for trails? (`egm-structural`, `egm-comprehension`, `egm-inventive-catalyst`; round 1 questions 17 and 18, still open)
35. Do projectiles get a stable id? Is the count 200 or up to the code limit of 1,500? (`egm-structural`, `egm-codebase-details`, `egm-implementation-readiness`)
36. Which clock gives "age", and does it stop during reward picks and after game over? (`egm-structural`, `egm-implementation-readiness`; round 1 question 19, still open)

Placement and grid

37. Must scorch, ground smoke and burning ground lie under the enemies, or may every effect draw above every sprite? (`egm-structural`, `egm-design`, `egm-inventive-catalyst`; round 1 question 10, still open)
38. Does the grid cover the whole view or the play square only, including the top-down field where the side panels are transparent? (`egm-structural`, `egm-implementation-readiness`; round 1 question 13, still open)
39. What happens at window sizes that are not a whole multiple of 640×360? (round 1 question 12, still open; noted as open by `egm-design`, `egm-zoom-out`, `egm-comprehension`, `egm-structural`)

Preview

40. Which command does an agent run for a preview, and what comes back (PNG, errors, cost)? Is that command a stage 1 deliverable? (`egm-comprehension`, `egm-implementation-readiness`; round 1 question 20, still open)
41. May previews run in a compositor without an output, away from the desktop? (`egm-inventive-catalyst`)
