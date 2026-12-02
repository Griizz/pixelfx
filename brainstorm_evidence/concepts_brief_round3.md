# Live Pixel Effects on the GPU: Proof of Concept in vsurrivor+towerdefense

* **Author:** griizz
* **Date:** 2026-12-01

## Overview

The author wants a dynamic effect system: explosions and most other effects are drawn live, so that they are pixel-exact at any radius, take their colour at run time and differ by seed. Baked sprite sheets are for effects that are always the same. The proof of concept answers one question: can such a system run inside the game with reasonable performance?

Three concepts were reviewed by seven lenses each, and none survived whole. What survived, and the order of work that follows from it, is under "Outcome after three rounds" in the last section. The rest of this overview and the analysis describe the last concept reviewed, the author's layers per component type.

The round 3 concept tested one question inside the game vsurrivor+towerdefense: can all effects be drawn through a small, fixed set of screen-wide layers, so that more effects do not add draw calls and the look stays acceptable?

There are five layers, one per component type: ground marks, smoke, fire, sparks and lines, light. An effect is a list of components (records) written once when it starts. Each layer adds its live components into a field with one instanced draw call and additive blending: light at 160×90, smoke at 320×180, fire and sparks at 640×360. One function per layer (the resolve step) then turns the summed field into pixels on the 640×360 effect grid. Scorch and old smoke are stamped once into a target that is never cleared and fades.

Before anything is built, one late endless run is logged to count real blasts per frame. Stage 1 builds light and fire for the explosion; the look is judged from pictures next to today's explosion and the cost from GPU time at the counted load, at 400 and at 2,000 blasts. Stage 2 adds the other layers and kinds (chain lightning, trails, death bursts, muzzle flashes). The users are the author, who needs a yes or no on his own machine, and the AI agents who will write the effects.

How the concept got here. Round 1 proposed one instanced draw call per effect kind; its review found about 80 million shader runs per frame at 2,000 blasts with no estimate of GPU time. Round 2 proposed a screen-wide pass with a list of effects per 16×16 tile and a cap per tile; its review found that at 2,000 blasts the cap drops 75 % to 90 % of the list entries, so the fixed cost came from not drawing. Round 3, proposed by the author, replaces the per-cell loop with summed fields per layer. Seven lenses reviewed it; their findings follow.

Path notation:

* `game/…` is a path under `/home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-pixel-fx/`. Line numbers refer to commit `3a7b3d2`; the worktree changed during the review.
* `concepts_research.md` and `docs/AUTHORING.md` are under `/home/griizz/projects/games/tools/pixelfx/`; `/tmp/pfx-game-perf.md` is the game's benchmark note (copy: `brainstorm_evidence/pfx-game-perf.md`).
* `concept.md` is `/tmp/egm-brainstorm-r3/concept.md`. Labels R2-… refer to `brainstorm_evidence/concepts_brief_round2.md`, which also holds the round 1 labels (B1 to B6, M1 to M10).
* `godot:…` is a file in the Godot engine repository.

## Analysis

After merging overlaps the reviewers found 11 blockers, 13 major findings and 12 minor findings. A merged finding carries the highest severity any lens gave it. No reviewer built or ran anything; every number not cited to a file is a reviewer's estimate. Godot facts in three reports were read from engine source of versions other than 4.7: `egm-design` from `master`, `egm-codebase-details` from `4.5-stable`, `egm-implementation-readiness` from `4.5-stable` and `master`. `egm-zoom-out` and `egm-inventive-catalyst` read the `master` class reference. Each such fact needs one confirming test on 4.7.

### Blockers

**R3-B1. Summed fire cannot keep a fireball's shape, its heat or its weapon's colour.** (`egm-inventive-catalyst`, `egm-design`, `egm-codebase-details` blocker; `egm-implementation-readiness` blocker for the colour part; `egm-comprehension` major; `egm-structural`, `egm-zoom-out` minor.)
* Shape: 15 fireballs start within 0.3 × radius of the centre (`game/rust/src/pixelfx/explosion.rs:87-90`). `egm-inventive-catalyst` estimates 22 % to 32 % of fire cells at or above the top ramp step at 32 to 400 live blasts and 86 % at 2,000. A sum also fills the dark gap between two balls that would read as a rim.
* Heat: today a fireball's ramp step comes from its own age (`explosion.rs:220`). In a sum, several cooling fireballs on one cell read as one hot one. The top step is white for every weapon (`explosion.rs:34`), so a full field is white.
* Colour: the game has 16 weapon colours and up to 6 weapons at once (`game/rust/src/arsenal.rs:279-297`). A sum gives the strength-weighted mean: Flamethrower with Orbiter gives a grey rose, Laser with Railgun a grey (`egm-design`, `egm-inventive-catalyst`). Today no colour pixel mixes, because `put` overwrites (`game/rust/src/pixelfx/painter.rs:104-111`). The give-up list names "an 8-step ramp per effect" (`concept.md:32`), not mixed colours.
* Needed: stage 1 with one colour and one blast shows none of this, so its pictures need two and six weapon colours overlapping and old embers under a new blast; one sentence that accepts mixed colours or forbids them.
* Open disagreement on the remedy: fire drawn as ordered opaque instances over summed light and smoke (`egm-design`, `egm-inventive-catalyst`; needs instance order confirmed as draw order in a Godot `MultiMesh`); a power in the falloff, add `falloff^p` and take the root in the resolve (`egm-inventive-catalyst`; faint values lose precision in 16 bits); one channel per equipped weapon slot (`egm-design`; fire fill doubles); a largest-value blend through `RenderingDevice` (`egm-inventive-catalyst`; a hand-written pipeline); light as the only field with colour drawn as today (`egm-zoom-out`).

**R3-B2. The field as described cannot be built with one Godot blend mode, and "strength" and "full" have no value.** (`egm-codebase-details`, `egm-implementation-readiness`, `egm-comprehension` blocker; `egm-design` inside its blocker.)
* `concept.md:23` asks for strength plus three hue channels, all additive. `blend_add` multiplies colour by the written alpha and adds alpha squared to alpha (`godot:servers/rendering/renderer_rd/storage_rd/material_storage.cpp:664-672`, source 4.5 and `master`). `blend_premul_alpha` with alpha 0 adds colour and leaves alpha alone. Either way one target sums three channels, not four. Keeping heat apart from coverage needs a second target and a second instanced draw (`egm-design`, `egm-codebase-details`).
* "Hue" is a full colour: `ramp(c)` takes RGB (`explosion.rs:25-36`), and weapon colours include grey and brown (`arsenal.rs:281`, `:286`).
* No field value is named for the top ramp step, so nobody can choose a strength, and a wrong one gives a white blob or nothing with no error (`egm-comprehension`). A float field does not clamp, so "full" exists only in the resolve.
* Needed: per layer, the meaning of each channel, the blend mode, the alpha the shader writes, the formula the resolve uses and the value that counts as full; a small Godot test that adds known values and reads them back.
* Open disagreement on the layout: colour × strength in three channels with strength read as the largest (`egm-codebase-details`, `egm-implementation-readiness`); three channels plus a strength channel that the resolve divides by (`egm-comprehension`), which the blend finding above rules out for one target; a palette texture row per weapon colour (`egm-codebase-details`, `egm-design`).

**R3-B3. The pass line can be met by a picture that shows nothing, and "nothing dropped" contradicts the thinning the concept allows.** (`egm-design` blocker; `egm-comprehension`, `egm-structural`, `egm-inventive-catalyst`, `egm-implementation-readiness`, `egm-zoom-out` major. Successor of R2-B1.)
* At 2,000 live blasts of radius 20 in the play area `egm-design` computes 14 fire discs on every cell, 46 smoke discs per smoke texel and 87 lights per light texel. The picture is one flat bright area, which `docs/AUTHORING.md:177` calls "almost always wrong". No picture at the counted load is asked for.
* "With nothing dropped" (`concept.md:48`) is true of any additive design: a blast added to a full field changes no pixel. Round 2's objection returns as: the cost is met by drawing what cannot be seen.
* `concept.md:24` then allows a CPU density count to thin out new components. That is a drop outside any counter. It needs a second model of the fields on the CPU that must agree with the shaders, which is R2-B9 again (`egm-structural`, `egm-implementation-readiness`, `egm-design`). The decision is made once at spawn for records that live up to 1.7 s (`egm-design`).
* Needed: the pass line names what must stay readable at 1× and 2× the counted load; pictures at both loads belong to the look judgement; thinning is off in stage 1, or defined, counted and limited.
* Open disagreement: remove thinning until a measurement shows a need (`egm-design`, `egm-zoom-out`, `egm-structural`, `egm-implementation-readiness`); keep it as a count of starts per area with a counter in the result file (`egm-structural`); thinning in the vertex shader from last frame's field, with no CPU model (`egm-inventive-catalyst`).

**R3-B4. The count is not defined, and no decision depends on its result.** (`egm-zoom-out`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-comprehension` blocker; `egm-design` major; `egm-structural`, `egm-inventive-catalyst` minor. Successor of R2-M12, R2-B3, R2-B7.)
* The whole definition is "count real blasts per frame" (`concept.md:9`). `fx.blasted` holds blasts started since the last battle step (`game/rust/src/strike.rs:303`, `game/rust/src/battle.rs:111`) and is drained only with `--pixelfx` (`game/rust/src/lib.rs:524-526`). That is a rate, and it depends on `delta`; the pass line speaks of load.
* "Live blast" has no single meaning: 1.6 s in the CPU port (`explosion.rs:12`), 0.35 s for the flash light (`:17`), at most 0.7 s for fire (`:89`). "Peak" has no window. Cost follows area, and radii span 7.5 to 30 cells (`/tmp/pfx-game-perf.md:43-44`), a factor of 16; overlap follows position. Neither is logged.
* The game caps what is counted: aftershocks and fires at 64, flashes at 400 (`strike.rs:29-35`, `:246-249`), enemies at 350 (`game/rust/src/endless.rs:34`). Pulses are not in the list (`strike.rs:308-314`). Stage 2's kinds get no count.
* One run is one sample: endless uses unseeded `randf()` (`lib.rs:776`, `:802`), and the game's tests use 32 seeds because runs split (`endless.rs:596-598`). Loadout, artifacts, player and "late" are unstated. A logger that reads the list on frames frozen by a reward pick writes the same blasts again (`egm-implementation-readiness`).
* Nothing branches on the result. The only comparison is the CPU port at 0.12 ms per blast, which any GPU path beats (`egm-zoom-out`). If twice the peak is about 25 live blasts, today's port is at the pass line (`egm-implementation-readiness`).
* Needed: the log record (game time, position, radius, weapon kind) and a header; flashes logged per shape before the caps; "peak" as a formula; how twice the peak is produced; thresholds, written before the run, that name the path to try for each range.
* Open disagreement on where to count: the existing test harness `play(bot, seed, field, first, until)` at a fixed 1/60 s over 32 seeds, with one live run to confirm (`endless.rs:379`, `:568-594`; `egm-implementation-readiness`); a live run with `--endless --autopick` and without `--pixelfx` (`egm-codebase-details`, `egm-zoom-out`).

**R3-B5. How records reach the GPU is not designed: no layout, capacity, full rule or upload path.** (`egm-design`, `egm-implementation-readiness` blocker; `egm-codebase-details`, `egm-structural` major; `egm-comprehension` inside a blocker. Successor of R2-B10, R2-M5.)
* Records per blast of radius 20, with one record per drawn thing per layer: 113 to 137 (`egm-design`), about 115 (`egm-codebase-details`), about 110 (`egm-comprehension`, `egm-structural`), about 140 (`egm-inventive-catalyst`). The research counted 55 particles (`concepts_research.md:99`); the difference is one glow record per fireball, spark and shrapnel piece.
* Buffer at 2,000 live blasts: 226,000 to 274,000 records, 14.5 to 17.5 MB at 64 bytes each (`egm-design`); about 240,000 slots and 15 MB, of which about 70,000 live at once (`egm-codebase-details`); about 220,000 records (`egm-comprehension`). New records per frame at 60 Hz: 2,350 to 2,850 (`egm-design`), about 2,300 (`egm-structural`), about 2,400 (`egm-codebase-details`).
* `MultiMesh.buffer` uploads the whole buffer on every call; the per-instance setters upload dirty blocks of 512 and need three engine calls per record, about 7,000 to 8,500 per frame (`godot:servers/rendering/renderer_rd/storage_rd/mesh_storage.cpp`; `egm-design`, `egm-codebase-details`). The only measured upload is 0.92 MB in 0.03 to 0.04 ms (`/tmp/pfx-game-perf.md:25`); scaled, the whole buffer is 0.5 to 0.75 ms per frame.
* A 2D instance has 16 floats, 8 of them in the transform. The record of `concept.md:21` has no seed, direction, layer, curve or second end point, and does not fit (`egm-implementation-readiness`). A write-once record is never removed: every slot costs vertex work, live or not, and when the write position wraps onto a live record the component vanishes and nothing counts it.
* Needed: one table per layer with each field's slot, unit and writer; capacity derived from the counted rate; the full rule with a counter; the upload path timed alone before any shader is written.
* Open disagreement on the store: one ring per layer in start order (`egm-design`); a float data texture indexed by `INSTANCE_ID` (`egm-implementation-readiness`); a texture array with pages (`egm-design`); one record per particle drawn once per layer, which halves records (`egm-codebase-details`); `GPUParticles2D` (R3-M13).

**R3-B6. Stage 1 tests two of five layers, and several parts of today's explosion have no layer.** (`egm-structural`, `egm-codebase-details` blocker; `egm-comprehension` inside a blocker; `egm-design`, `egm-zoom-out` major. R2-M4 again.)
* Light and fire are 24 % to 29 % of the records and about 60 % of the fragments (`egm-design`), two of at least five resolves, and no lasting target. Not exercised: the half-size field, translucent smoke, thin lines, ground under enemies, delayed starts, anything that follows an object.
* Parts with no fit (`egm-codebase-details`, `egm-structural`, `egm-comprehension`): the shock ring, a band of fixed width (`explosion.rs:235-243`); the flash disc (`:260-266`); shrapnel that ends as a dark chip (`:204`), which additive blending cannot draw; the scorch's ragged edge and its cooling (`:164-187`).
* Needed: a table in the concept with one row per part of the explosion and a decision (layer, dropped, redesigned); a CPU-port mode that draws only the stage 1 parts, since the port has no such switch (`explosion.rs:138-160`) and the pictures would compare two parts with eight.
* Open disagreement on stage 1's size: smaller, with the look judged on the CPU first (R3-B7) and each layer decided alone (`egm-zoom-out`); larger, with one member of each structural class: coarse field, full field, thin instances, ground target, one following component (`egm-structural`); or two layers with the three missing resolves run as stubs so the fixed cost is the stage 2 one (`egm-structural`).

**R3-B7. The look judgement has no picture set, no resolve function to judge and no stop rule.** (`egm-comprehension`, `egm-implementation-readiness` blocker; `egm-zoom-out`, `egm-inventive-catalyst` major.)
* The resolve step is one sentence of ingredients joined by "or" (`concept.md:18`), with no thresholds, band rule, noise scale or output format, and no clause for light. A 1-cell rim (`docs/AUTHORING.md:176`) needs the field's slope as well as its value. The implementer designs the look.
* A "no" ends the approach (`concept.md:48`). It cannot be told apart from "this resolve function was weak" or "smoke, ring and sparks are missing". No number of tuning rounds is set; the library asks for at least three (`docs/AUTHORING.md:211`).
* The game cannot write a picture; its only image read is a UI texture (`game/rust/src/theme.rs:250`). Radii, moments, colours, one blast or a crowd are unstated. The answer needs no GPU: a float array and a per-cell function run in the existing painter (`painter.rs:161`) or in the library with `tools/render.mjs` (`docs/AUTHORING.md:207`).
* Needed: about ten lines per stage 1 layer (inputs, steps, constants, output, blend); a fixed picture set with seeds, radii 7.5, 20 and 30, colours and times; the order count, CPU look test, author's answer, then GPU code.
* Open disagreement: the CPU reference is thrown away after the gate (`egm-inventive-catalyst`, `egm-implementation-readiness`) or kept as the agents' headless preview (`egm-comprehension`).

**R3-B8. The Godot node setup is not given, and the open choices change the cost or give wrong output without an error.** (`egm-implementation-readiness` blocker; `egm-codebase-details`, `egm-design`, `egm-structural` major. Successor of R2-B11, R2-M9.)
* "230,400 cells per layer" (`concept.md:18`) holds only if each resolve draws into its own 640×360 `SubViewport`. The stretch mode is `canvas_items` (`game/godot/project.godot:18`), so a resolve on a node in the root runs per screen pixel: 2.07 million at 1080p, 8.3 million at 4K. Each resolved layer is then blended over the window: five layers are 10.4 million fragments at 1080p and 41.5 million at 4K, more than the accumulate step at 2,000 blasts (`egm-design`).
* Target count: four `SubViewport`s in stage 1; eight to twelve in stage 2 (`egm-codebase-details`, `egm-structural`, `egm-implementation-readiness`). Their per-frame CPU cost is unmeasured. A resolve rendered before its field shows last frame's field.
* `use_hdr_2d` converts vertex colours and the clear colour from sRGB to linear (`godot:servers/rendering/renderer_rd/shaders/canvas.glsl:101-103`, source 4.5), so a strength sent through `COLOR` is bent. Clear, filter and update mode are unstated.
* The game draws floor, burning ground, enemies and flashes in one `draw` on one canvas item (`lib.rs:553-680`). "Under enemies" means between `lib.rs:596` and `:598`: the draw is split into two nodes, or the ground target is drawn as a texture inside it.
* Needed: one table with a row per node (parent, size, format, clear, update mode, transform, blend, filter) and the change to `Game::draw`.
* Open disagreement: one resolve per layer (concept); one combined resolve for the layers above the enemies (`egm-design`, `egm-implementation-readiness`); one resolve for all fields with two results (`egm-structural`, at the price of one shader for all layers again).

**R3-B9. What "under 3 ms" covers is still undefined, stage 1 has no share of it, and most outcomes have no exit row.** (`egm-implementation-readiness` blocker; `egm-structural` inside a blocker; `egm-comprehension`, `egm-design`, `egm-zoom-out` major. Successor of R2-B4, R2-B5.)
* `concept.md:9` says GPU time; `concept.md:48` says CPU plus GPU. The GPU probe reads one viewport; no sum over all effect viewports plus the root is named, and no run with effects off to subtract. CPU spans, statistic, frame count, warm-up and launch line are unstated. VSync is on and the window is fullscreen (`project.godot:12-15`).
* A shader that fails to compile draws nothing and measures fast. The 3 ms is tested on two layers of five, the 400 and 2,000 runs have no role in the pass line, and the 3 ms still has no source (`egm-zoom-out`).
* Missing rows: look yes and cost over the line; cost under on two layers and a projected miss on five; fire look no and light field yes (`egm-zoom-out`); cost met only with thinning on.
* Needed: the sum and the spans; stage 1's share of the 3 ms or a second pass line after stage 2; a table with one row per outcome, the next step and the code removed.

**R3-B10. Write-once records cannot follow a moving object or emit over time, and the requirement stands.** (`egm-structural` blocker; `egm-implementation-readiness`, `egm-comprehension`, `egm-inventive-catalyst` major; `egm-design` notes it. R2-M7, worse.)
* `concept.md:38` requires effects that follow moving objects; `concept.md:21` fixes position and velocity at the start. Round 2's tracked-position table is gone. Beams are redrawn each frame from live positions (`lib.rs:603-621`).
* Needed, before the stage 1 record store is built, because the choice decides it: the record classes named, each with an owner and a write rule, and what happens when the followed object dies.
* Open disagreement: three classes, fixed, following (rewritten each frame through a handle) and emitted on a fixed interval (`egm-structural`); or the object drops write-once components as it moves (`egm-inventive-catalyst`), which makes spacing depend on the frame rate unless dropped per distance.

**R3-B11. A fixed set of layers is an art style, and the requirements still describe the goal it replaces.** (`egm-zoom-out` blocker; `egm-comprehension`, `egm-inventive-catalyst`, `egm-structural` major. Successor of R2-M11.)
* "A very high level of detail per effect" (`concept.md:37`) stands next to giving up "a look per effect" (`concept.md:30`). The author is asked only whether merged fire is acceptable.
* Agents now write spawn lists; the look sits in five shared resolve functions. The concept does not say what agents write, what a preview shows or which parts of `docs/AUTHORING.md` hold (`:184` still asks for sparks that bounce). The library treats summing as a choice per effect (`src/fx/lightning/storm-cloud.js:42-81`, under `/home/griizz/projects/games/tools/pixelfx/`).
* Needed: the requirement list rewritten to match; the layer defined as "a target with a fixed place in the order", with a summed field as one way to fill it.

### Major findings

**R3-M1. Most of the saving comes from light; the fire field saves no fill and causes the losses in look.** (`egm-design`, `egm-zoom-out`)
* Share of the saved cell visits that comes from the light layer: 73 %, 22,500 of 30,750 (`egm-zoom-out`, from the research's estimates at `concepts_research.md:206-212`); 71 %, 5,291 of 7,460 fragments per blast (derived from `egm-design`'s replay of `explosion.rs`: light 5,644 to 353, smoke 3,005 to 751, fire 915 before and after).
* Light is already a clamped sum (`painter.rs:114-123`), so a light field changes no rule of the look. All five give-ups come from summing fire.

**R3-M2. Fill still grows with count × radius² and has no ceiling; the research compares peaks.** (`egm-design`, `egm-inventive-catalyst`, `egm-comprehension`)
* Field texels written per blast of radius 20 per frame, averaged over its life: about 2,100 (`egm-design`, heaviest frame about 6,600); about 1,600 (`egm-inventive-catalyst`); the research's 5,250 is near the peak (`concepts_research.md:208-214`). At 2,000 blasts: 4.2 million, about 13 million in a burst (`egm-design`); 3.2 million (`egm-inventive-catalyst`); 10 million (research). At radius 30 `egm-design` gets 5,640 per blast.
* All light for the play area lands on 8,100 texels with 87 to 400 blends each; whether the GPU keeps its fill rate there is unmeasured.
* Needed: a fragment budget per layer and a CPU counter of summed component area, reported next to GPU time.

**R3-M3. Lasting targets fade per frame, hold one fade rule and add state on the GPU.** (all seven lenses)
* A fade per frame follows the frame rate, and the timed run has VSync off. In a 16-bit float a factor closer to 1 than about 0.9995 rounds back, so the fade stalls at high frame rates (`egm-design`, `egm-inventive-catalyst`).
* Today's scorch glows, cools to soot and then fades (`explosion.rs:166-185`); one stamp with one fade cannot show that. Stamped smoke stops swelling (`:191`).
* "Stamped once" needs a draw in exactly one frame, a second append path. A frame is no longer a function of records and time, which matters for previews, pause and reset (`lib.rs:710`). Needed: the fade from the time step, the stamp rule, the clear rule, an owner.
* Open disagreement: leave lasting targets out, with scorch as a long-lived record in a half-size ground field (`egm-structural`, `egm-zoom-out`); a fixed tick with one factor per channel for heat and soot (`egm-design`, `egm-inventive-catalyst`); a stored stamp time that the resolve turns into any curve (`egm-inventive-catalyst`).

**R3-M4. Small components fall between the texels of a coarse field.** (`egm-design`, `egm-codebase-details`, `egm-inventive-catalyst`, `egm-comprehension`)
* Spark glows have radius 3 cells and shrapnel glows 4 to 5 (`explosion.rs:254`, `:212`), about one texel of the 160×90 field, so they flicker as they move. They are 32 of the 48 light records per blast. At blast radius 7.5 fireball glows and smoke puffs are one to three texels.
* Read with nearest filtering the light field gives 4×4-cell blocks; with linear filtering, a slope the resolve must band. The concept does not say.
* Open disagreement: no quad under two texels, with strength scaled (`egm-design`); small glows drawn in the full-size layer (`egm-codebase-details`, `egm-design`); two or three sizes of each field, chosen by component size (`egm-inventive-catalyst`).

**R3-M5. The sparks-and-lines layer is a different mechanism and is not described.** (`egm-codebase-details`, `egm-comprehension` major; `egm-structural`, `egm-inventive-catalyst`, `egm-design` minor. Successor of R2-M3.)
* It has no field and no resolve (`concept.md:22`), yet the ring needs dither (`explosion.rs:242`). It needs a shape switch per instance, and a line record needs two end points.
* A rotated 1-cell quad breaks or doubles cells on diagonals; today's lines are an integer walk (`painter.rs:206-227`). Dark or opaque pixels need mix blending and bring order back.
* Needed: the layer named as a second mechanism with its own record and blend rules; line primitives weighed (`egm-codebase-details`, `egm-design`).

**R3-M6. Smoke as a sum matches today only with a stated transfer function.** (`egm-codebase-details`; also `egm-comprehension`, `egm-design`)
* Today smoke is an "over" blend (`painter.rs:127-138`). If each puff adds `−ln(1−a)` and the resolve shows `1 − exp(−sum)`, coverage is the same (`egm-codebase-details`, by algebra). Colour by age per puff (`explosion.rs:193`) needs a second sum.
* `concept.md:18` leaves "dither threshold or translucency" open; `docs/AUTHORING.md:183` forbids dithered smoke.

**R3-M7. One effect kind is split over four places, and life curves have no place.** (`egm-structural`, `egm-inventive-catalyst`, `egm-codebase-details`; `egm-design` minor. Successor of R2-M6.)
* The places: the component list in Rust, each layer's vertex shader, the falloff texture, the resolve function. The record is the only link, with one size and one strength. Today five light envelopes exist (`explosion.rs:269`, `:231`, `:254`, `:212`, `:181`), fire grows then shrinks (`:221`) and smoke swells (`:191-192`). A fireball is two records, body and glow, that must move alike in two shaders.
* An edit to one resolve function changes every effect, and GPU time cannot be split by kind; the per-effect limit of `docs/AUTHORING.md:196` has no replacement.
* Needed: a record contract with units; motion and age code in one shared shader include; one owner for layer functions with reference pictures re-rendered on change. `egm-inventive-catalyst` suggests a curve texture with a row number in the record.

**R3-M8. Nobody owns the set of layers, and the five do not hold what the game draws.** (`egm-structural`; `egm-zoom-out` inside its blocker)
* A new material is a new layer (`concept.md:30`): a store, a draw, a target, two shaders, a place in the global order and among the sprites, and 230,400 more resolve cells. Not one of the five today: frost (`game/GLOSSARY.md:192`), shockwave rings (`lib.rs:629-634`), beams (`:603-621`), death bursts in the enemy's colour (`:649-651`).
* Needed: one layer table from which Rust and the scene set-up read; a limit on layers.

**R3-M9. The clock is still unowned and has more readers.** (`egm-structural`, `egm-implementation-readiness` major; `egm-design`, `egm-codebase-details`, `egm-comprehension` note it. R2-M8.)
* Readers: every layer's vertex shader, delayed starts, the fade, the stamp, the "layer is empty" test. Godot's `TIME` runs through reward picks (`endless.rs:248-250`) and wraps; the CPU effects advance on real `delta` (`lib.rs:524-528`).
* Needed: one effect clock owned by the effect system, advanced once per frame with a step the game chooses, published as one global shader value; a restart rule; a fixed step for measurements.

**R3-M10. Nothing lets a person see why a frame looks wrong or costs too much.** (`egm-codebase-details`; `egm-comprehension`)
* The game's only figure is the worst frame `delta` per second (`lib.rs:491-497`). The concept names no counter or view for fields, ring or thinning.
* Needed in stage 1: per layer and frame, live records, records written, thinned and overwritten; the largest field value and the share of cells above the top step; GPU time per viewport; a key that shows one raw field; a failing exit code when a layer's shader fails.

**R3-M11. No switch selects the drawer, and the texture flash draws under every path.** (`egm-implementation-readiness`, `egm-codebase-details` major; `egm-structural` open. R2-B12.)
* `--pixelfx` is an exact-match flag (`lib.rs:111`, `:480`). The texture flash for a blast is drawn whatever the flags say (`lib.rs:636-641`). The committed CPU layer keeps 32 blasts (`game/rust/src/pixelfx/layer.rs:19`).
* The repo has no shader and no `SubViewport` today; where shader source lives and what happens on a compile error are unstated.
* Needed: one flag with a value and a warning on unknown values; the project file untouched, so a rollback is the removal of one module and its flags.

**R3-M12. The preview is still only permitted, and one effect alone no longer shows what the player sees.** (`egm-comprehension` major; five other lenses report R2-M10 open.)
* `concept.md:40` gives no command, output file or error path. Godot's `--headless` mode cannot render: checked on Godot 4.7.2 by reading a `SubViewport` image under `--headless` (no image; error from `servers/rendering/dummy/storage/texture_storage.h`).
* Needed, because an effect's look now depends on its neighbours and, with lasting targets, on the frames before it: a command that writes PNG files for one effect and for 8 and 32 overlapping ones, prints field statistics and warns on components too small for their field.

**R3-M13. The accumulate step rebuilds parts of `GPUParticles2D`.** (`egm-zoom-out` major; `egm-codebase-details` lists it as an engine feature to weigh.)
* `emit_particle` spawns single particles from code, `ParticleProcessMaterial` has damping and curves, and a sub-emitter at a particle's end matches "smoke left by a dying fireball". The simulation is stepped on the GPU, so no record upload and no closed formula.
* Not verified: calls per frame one system accepts, behaviour when `amount` is full, a sub-emitter that fires for half the particles. Facts read from Godot `master` and 4.5, not 4.7.
* Needed: the concept names the option and says why hand-made records are preferred, or tries it first.

### Minor findings

* **Terms collide.** "Layer" is already `Layer::{Back, Front}` (`game/rust/src/pixelfx/mod.rs:18-21`), `BlastLayer` (`layer.rs:23`) and `CanvasLayer`; "field" is the enum `Field` (`game/rust/src/field.rs:40`) and a word `game/GLOSSARY.md:13-15` says to avoid. R2-N4, worse. (`egm-comprehension`, `egm-structural`, `egm-implementation-readiness`, `egm-codebase-details`)
* **Side panels are 44 % of every field and resolve** (`lib.rs:86-88`). R2-N3; `egm-zoom-out` says worse, since each resolve pays for all cells. (`egm-zoom-out`, `egm-codebase-details`, `egm-structural`)
* **The baseline is an offline figure** with probes not in the repo (`/tmp/pfx-game-perf.md:35`). R2-N5. (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`)
* **"At 1080p"** reads as if window size changed the work; it does if the resolve runs in the root. R2-N7. (`egm-comprehension`, `egm-implementation-readiness`)
* **Window sizes** that are not a whole multiple of 640×360 give uneven cells (`project.godot:19`). (`egm-codebase-details`)
* **Top-left lighting is lost.** Cores and highlights are shifted up and left today (`explosion.rs:227-229`); bands from a centred disc are concentric. An off-centre falloff texture or a slope read restores it. (`egm-codebase-details`, `egm-inventive-catalyst`)
* **Same seed, different layout.** The 50 % smoke roll is drawn at a fireball's death (`explosion.rs:124`); deciding it at the start changes later draws. Acceptable for a look judged by eye; say so. (`egm-codebase-details`)
* **The falloff lookup texture** has no size or curve and may not be cheaper than three arithmetic steps in a fragment shader. (`egm-zoom-out`, `egm-implementation-readiness`)
* **The concept states the fixed cost and leaves out the growing one**, and does not map the author's words to the mechanism. (`egm-comprehension`)
* **Two give-ups are not losses against today**: all smoke already lies under all fire (`layer.rs:72-74`), and the ramp is a function of one colour. A clamp per channel also turns strong light white, today and in the concept. (`egm-inventive-catalyst`)
* **Fields and lasting targets live in screen cells**, correct for a fixed camera (`lib.rs:92-93`) and a limit for a shared library. Stage 2 lists trails, which the game does not have (`strike.rs:37-48`); the cost of texture flashes was never measured (`/tmp/pfx-game-perf.md:47-55`). (`egm-structural`, `egm-zoom-out`)
* **The worktree changed during the review.** Reviewers saw an uncommitted `pfx_bench.rs` (radius-20 blasts spread evenly, real `delta`, root viewport only) and a blast limit of 4,096, later 512. The concept names neither. (`egm-structural`, `egm-inventive-catalyst`, `egm-design`)

### Where the lenses converge

Only steps that at least three lenses reach independently.

1. **Log each blast with game time, position, radius and weapon kind, and define "peak" as a formula.** (`egm-design`, `egm-codebase-details`, `egm-zoom-out`, `egm-comprehension`, `egm-implementation-readiness`, `egm-inventive-catalyst`) Cost follows area and overlap follows position. Flashes per shape before the caps belong in the same log (`egm-codebase-details`, `egm-zoom-out`, `egm-structural`).
2. **Write down, before the run, which result of the count changes what is built.** (`egm-zoom-out`, `egm-implementation-readiness`, `egm-design`) Otherwise the count is only a multiplier.
3. **Replay the logged stream at 1× and 2× as the stage 1 scene.** (`egm-design`, `egm-zoom-out`, `egm-implementation-readiness`, `egm-comprehension`) Positions, radii and timing then come from the game.
4. **Judge the look from CPU pictures before any GPU code.** (`egm-zoom-out`, `egm-implementation-readiness`, `egm-inventive-catalyst`, `egm-comprehension`) The question that can end the approach needs no viewport or record store.
5. **Compare like with like: map every part of today's explosion to a layer or to "dropped", and show today's port with only the stage 1 parts.** (`egm-codebase-details`, `egm-comprehension`, `egm-structural`, `egm-zoom-out`, `egm-implementation-readiness`, `egm-inventive-catalyst`)
6. **Run stage 1 with no thinning.** (`egm-design`, `egm-zoom-out`, `egm-structural`, `egm-implementation-readiness`, `egm-inventive-catalyst`) "Nothing dropped" then holds, and no CPU model of the fields is needed.
7. **State the channel layout and blend mode per field and confirm them with a read-back test.** (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-comprehension`)
8. **Write the record table with capacity and full rule, and time the upload path alone.** (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`)
9. **Give stage 1 a share of the 3 ms or add a second pass line after stage 2, with one exit row per outcome.** (`egm-design`, `egm-zoom-out`, `egm-implementation-readiness`, `egm-structural`, `egm-comprehension`)
10. **Define GPU time as the sum over all effect viewports plus the root, minus a run with effects off.** (`egm-design`, `egm-implementation-readiness`, `egm-structural`, `egm-codebase-details`)
11. **Keep fire's order as an option: show ordered fire over a summed light field next to summed fire, and decide each layer alone.** (`egm-design`, `egm-inventive-catalyst`, `egm-zoom-out`) Light gives most of the saving and none of the losses.
12. **Compute every fade from the time step on one effect clock owned by the effect system.** (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`, `egm-inventive-catalyst`)

### What the game branch is trying meanwhile

Observed by the brief's caller on 2026-12-01 by reading uncommitted files in the game worktree; nothing was run.

* `game/rust/src/pixelfx/sheet.rs` (new) bakes the CPU explosion at run time, per weapon colour, at five radii (8, 12, 18, 27, 40 effect pixels) and 30 frames per second, into one image per colour and size.
* `game/rust/src/pixelfx/layer.rs` draws one textured quad per live blast: the closest baked radius scaled to the blast's radius, mirrored by a counter. The cap is raised to 512 live blasts.
* A comment there states 512 blasts cost "about 0.1 ms of CPU and 0.35 ms of GPU". The method is not in the file; this is that agent's claim. If it holds, 512 blasts cost about 0.45 ms against about 61 ms on the committed CPU port and against the 3 ms line.
* This route gives up: one seed per colour and size (plus four mirrorings), a constant pixel size when a sheet is scaled, video memory per colour and size, and any effect whose shape depends on the game world.
* For blasts, which neither follow objects nor change shape, the earlier rejection of baked sheets no longer describes what is being built. For chain lightning and trails it stands.

### Earlier findings still open

| Label | Finding | Status after round 3 | Still needed |
|---|---|---|---|
| B1 | No estimate of GPU fill cost | Partly resolved | Estimates exist, none measured, no ceiling (R3-M2) |
| B2, R2-B3 | Stress scene undefined | Open | Replay of the log, fixed step, radii, placement (R3-B4) |
| B3, R2-B4 | Pass line cannot be measured | Worse (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`); others open | Sum over more viewports, spans, statistic, share (R3-B9) |
| B4, R2-M10 | Agents cannot see their work | Open | Preview command; crowd preview (R3-M12) |
| B5, R2-B12 | No switch, no rollback | Open | Flag with value; texture flash off (R3-M11) |
| R2-B5 | No exit rule | Partly resolved | Rows other than look "no" (R3-B9, R3-B4) |
| B6, R2-B8, R2-B11 | Draw order; placement among sprites | Partly resolved | Node plan, split of `Game::draw`, channels (R3-B8, R3-B2) |
| R2-B1, M5 | Cap drops; no budget or counters | Partly resolved | Saturation, thinning and ring wrap uncounted (R3-B3, R3-M10) |
| R2-B2 | Explosion undefined | Partly resolved (`egm-design`, `egm-structural`: resolved) | Parts with no layer; fireballs in a sum (R3-B6, R3-B1) |
| R2-B9 | CPU half per kind | Mostly resolved | Returns with thinning or a CPU motion formula (R3-B3, R3-M7) |
| M2, R2-B10 | Data layouts unwritten | Open | Record and field tables (R3-B5, R3-B2) |
| M1, R2-M7 | Tracked positions | Worse (`egm-comprehension`, `egm-structural`); others open | Record classes for following and emitting (R3-B10) |
| R2-M3 | Thin shapes | Open in a new form (`egm-design`, `egm-inventive-catalyst`: resolved) | Line record, blend, raster rule (R3-M5) |
| M4, R2-M8 | Clock unowned | Open | One effect clock (R3-M9) |
| M7, R2-B7, R2-M12 | Built before measured; load is a wish | Partly resolved | Count defined and given a gate; look gate before the build (R3-B4, R3-B7) |
| M8, R2-M4 | Stage 1 on the best-suited case | Open | Stage 1 scope; counts and baselines for stage 2 kinds (R3-B6) |
| R2-M6 | One shader, no isolation | Partly resolved | Shared resolve functions need an owner (R3-M7) |
| R2-M9 | Target settings; light as alpha today | Open (`egm-design`: worse) | Settings table; CPU side shown the same way (R3-B8) |
| M9, R2-M11 | Authoring contract | Partly resolved to open, changed | What agents write; requirements updated (R3-B11) |
| M10 | Shader faults hard to see | Open | Failing exit code, debug views (R3-M10) |
| M3 | Game and effect system boundary | Not reported on in round 3 | `blast` and `update` (`layer.rs:51`, `:62`) named as the spawn interface |
| M6, R2-N3 to N8 | Window sizes, panels, terms, baseline, counts against code, "1080p", spawn per battle step | Open; R2-N3 and R2-N4 worse | See minor findings and R3-B4 |

Round 3 resolves or removes: R2-B6 (quads leg removed), R2-M1, R2-M2 and R2-M5 (no loop, tiles or list build), and R2-N1, R2-N2 and R2-N9 (tile and single-target questions that no longer apply).

### Inventive contradictions and suggested patterns

From `egm-inventive-catalyst`. Its reading: the concept treats "every layer is a plain sum" as a law; it suits light, is close for smoke and is wrong for fire.

| Contradiction | Pattern | Trade-off |
|---|---|---|
| A combine rule without order, and fireballs that stay readable (R3-B1) | *Preliminary action:* add `falloff^p` (p about 4), take the root in the resolve. | Faint values near the smallest 16-bit float; a ball under a hotter one disappears; look unproven. |
| Same | *Segmentation:* fire as opaque instances in start order; light and smoke stay sums. | Depends on unverified instance order; two record buffers at ring wrap; no merged flame. |
| Same | *Extraction:* read the field's slope in the resolve and shift bands up and left. | Two more reads per cell; highlights follow lobes, not balls. |
| Same | Largest-value blend through `RenderingDevice`. | A pipeline outside Godot's materials; a different preview path. |
| One colour per cell, and effects that keep their colour (R3-B1) | *Segmentation:* a channel layout and combine rule per layer: light a plain RGB sum, smoke density plus weak tint, fire power weights. | A seam where two heats are equal; three layouts to keep in step. |
| Coarse fields, and small components that keep their place (R3-M4) | *Segmentation by size:* two or three sizes of a field; a component goes where its radius is at least three texels. | One more target, draw and resolve read per size; a component keeps its class for life. |
| One look and curve per layer, and detail per effect (R3-M7, R3-B11) | *Preliminary action:* a curve texture, row number in the record. *Extraction:* the resolve reads a material table. | A texture read per vertex; tables need an owner; can grow into one large shader. |
| Everything drawn, and a cost that does not grow (R3-B3, R3-M2) | Measure with no thinning first. *Self-service:* the vertex shader collapses a quad where last frame's field is past full. | One frame late; can flicker near the limit. |
| A tail that costs one stamp, and a tail with its own course (R3-M3) | *Segmentation by channel:* one factor per channel. *Dynamics:* fade on a fixed tick. For scorch: store the stamp time, newest wins. | Exponential fades only; a skipped tick loses stamps; a stored time needs more than 16 bits. |
| A look gate, and no GPU build before it (R3-B7) | *Cheap dispensables:* CPU contact sheets of sum, power sum and slope highlight at 1, 8 and 32 blasts. | Throwaway code; rounding differs from a shader. |
| Write-once records, and effects that follow objects (R3-B10) | *Inversion:* the object drops write-once components as it moves. | 200 projectiles at 60 per second are 12,000 records per second; spacing follows the frame rate. |

A bound the lens names, not a contradiction: a rule without order that writes a fixed number of values per cell keeps the identity of at most that many contributions. A sum keeps none, a largest-value rule one. Work cannot fall below the number of cells that visibly change.

### Ideal Final Result

From `egm-inventive-catalyst`, with support from the other lenses:

* A cell shows the hottest fireball that reaches it, with that ball's rim and colour; nothing is sorted on the CPU.
* Colours mix in light, where mixing is correct, and nowhere else.
* A component costs about the same number of field texels at any radius, and none is narrower than three texels.
* A new look is data an agent adds without touching code other effects use.
* Nothing is thinned; the cost is free of the count only where more contributions cannot be seen.
* Any frame can be rendered from records and one clock value.
* The count decides what is built, and the pass line says what must stay readable at the counted load.

## Goals vs. Non-Goals

* **In-Scope Goals:**
  * A yes or no on whether a dynamic effect system can run inside the game with reasonable performance: live explosions that are pixel-exact at any radius, coloured at run time and varied by seed.
  * A count of the real load from logged endless runs, with the thresholds that choose a path written down before the runs.
  * A look judgement from CPU pictures before any GPU code: light from a coarse summed layer, and smoke summed against smoke ordered.
  * Stage 1 on the GPU: the light layer plus ordered colour for the explosion, replayed from the logged blasts at one and two times the counted load.
  * Stage 2: effects whose shape depends on the game (chain lightning, trails, beams) and effects that follow moving objects.
  * A hard pixel grid with dithered fades and additive light; cells of 3, 4 and 6 screen pixels at 1080p, 1440p and 4K.
  * Effects written by AI agents, with a preview that may depend on Godot.
* **Out-of-Scope Non-Goals:**
  * A summed fire field: merged fireballs and one mixed colour per cell (set aside after round 3, R3-B1).
  * Baking every combination of size, colour and seed. Baked sheets stay allowed for effects that are always the same.
  * Tile lists, caps per tile and sectors (round 2).
  * Carrying over any of the 244 JS effects; a target frame rate; identical pixels for one seed on every GPU.
  * Platforms other than Godot 4.7 Forward+ on desktop; a shared library before the test passes.

## Alternatives Weighed

### Rejected during ideation

* **Baked sprite sheets, the JS library's own route into Godot.** Rejected by author for effects that must follow moving objects or change shape, such as chain lightning and trails. For blasts the author's game branch is now trying sheets baked at run time in five sizes (see "What the game branch is trying meanwhile"), so for blasts this is no longer rejected; it is an open alternative.
* **Carrying the 244 JS effects over, or keeping JS as the language effects are written in.** Rejected by author: none of the effects have to carry over.
* **The straight Rust port of the CPU painter, which the game has today.** Rejected on measurement: 1.6 times faster than JS for the same effect, and 0.12 ms per live blast, which is 48 ms for 400 blasts (`concepts_research.md`, section 3).
* **The same CPU painter split into strips across cores, with reworked inner loops.** Not chosen: estimated at 2.5 to 5 ms for 400 blasts, so about 12 to 25 ms for 2,000, and it shares cores with the game's projectile work. An estimate, not a measurement.
* **CPU simulation with a shape list uploaded every frame and filled by the GPU, as the end state.** Not chosen: CPU time and upload size grow with the number of shapes, about 60,000 shapes and 3.8 MB per frame for 400 blasts. An estimate, not a measurement.
* **A fixed cell size.** Rejected by author: the cell must grow with the output resolution (1080p, 1440p, 4K).
* **One effect cell per screen pixel.** Rejected by author: the cell must never be so small that the pixel look is lost.
* **Compute shaders as the first approach.** Not chosen: more machinery than instanced quads, and available only in the Forward+ and Mobile renderers.
* **The round 1 concept itself: one instanced draw call per effect kind, shapes and motion computed on the GPU, no limit on layers per cell.** Set aside by author after the round 1 review, which found about 80 million shader runs per frame at 2,000 blasts with no estimate of GPU time; the author asked for an approach with fewer shader runs. Its instanced draw survives in round 3 as the accumulate step of each layer.
* **The round 2 concept (one shader run per cell looping over the effects listed for the cell's tile, a cap per tile, effects as functions of position built from sectors).** Set aside by author after the round 2 review, which found that at 2,000 blasts the cap drops 75 % to 90 % of the list entries and that sectors cannot draw today's fireballs; the author proposed layers per component type instead.

### Raised in review, undecided

* **Count with a gate, then choose** (`egm-zoom-out`, `egm-implementation-readiness`, `egm-design`): up to about 50 live blasts a reworked painter may do; a few hundred may need only a light field. Reason: the give-ups are the price of a scale nobody has measured.
* **Look test on the CPU or in the library before stage 1** (`egm-zoom-out`, `egm-implementation-readiness`, `egm-inventive-catalyst`, `egm-comprehension`). Reason: R3-B7. Carried over from round 2 ("explosion as a closed function in Rust first").
* **Light field only, colour drawn as today** (`egm-zoom-out`), or **fields for light and smoke with fire, sparks and ring as ordered instances** (`egm-design`, `egm-inventive-catalyst`). Reason: R3-M1; keeps fireballs, colours and ramps. Cost: fire does not merge; instance order unverified.
* **Fire by power sum, by weapon-slot channels, by largest-value blend, or hottest-wins through a depth test** (`egm-inventive-catalyst`, `egm-design`). See R3-B1. The depth route needs a 3D viewport or a `RenderingDevice` target.
* **Summed fields computed on the CPU** (`egm-zoom-out`). Reason: the saving comes from summing coarse and resolving once, not from the GPU. May meet 3 ms at a few hundred blasts; an inference.
* **`GPUParticles2D` for the accumulate step** (`egm-zoom-out`, `egm-codebase-details`). See R3-M13. `CanvasGroup` and `BackBufferCopy` cannot make coarse fields (`egm-codebase-details`).
* **Engine glow for light** (`egm-zoom-out`): `use_hdr_2d` with a `WorldEnvironment` glow. Cost: light follows fire and cannot be set per effect; unchecked in a 640×360 `SubViewport`.
* **Variants raised inside findings:** record stores (`egm-design`, `egm-implementation-readiness`, `egm-codebase-details`; R3-B5); one combined resolve (`egm-design`, `egm-implementation-readiness`, `egm-structural`; R3-B8); no lasting targets, or lasting targets on a fixed tick (`egm-structural`, `egm-zoom-out`; `egm-design`, `egm-inventive-catalyst`; R3-M3); field sizes by component size (`egm-inventive-catalyst`; R3-M4); stage 1 by structural class, record classes by who owns the time, layers as a data table (`egm-structural`; R3-B6, R3-B10, R3-M8); the count in the existing test harness (`egm-implementation-readiness`; R3-B4).
* **Authoring aids** (`egm-comprehension`): strength in resolve units; a few falloff shapes chosen by a record field; constructors named after today's painter calls.
* **Sheets baked at run time** (`egm-inventive-catalyst`; see the worktree note). Keeps today's look at one textured quad per blast. Cost: scaling changes the cell size, against `concept.md:39`; no following, no change of shape.
* **Grid over the play area only, 360×360 cells** (`egm-codebase-details`, `egm-zoom-out`). Carried over from round 2; it now cuts every field and resolve by 44 %.
* **Texture flashes or built-ins for small kinds** (`egm-zoom-out`), and **one harness for timing, pictures and preview** (`egm-implementation-readiness`), with frame time with effects minus frame time without as the deciding number. Both carried over from round 2: death bursts and muzzle flashes stay on textures unless a measurement shows a reason.

Dropped from the round 2 list: quads first, the worst-case shader, the quad variant, two results from the kind function, bounds in the list entry, capsule bounds for lines, drop rules, the comparison at equal output, tile size as a parameter, the unsigned shader hash, fire as a noise field, Godot's profiling tools before a hand-made overlay and the compute pass for tile lists, because the pass, its lists and the quads leg are gone or no round 3 lens raised them again; light on its own path, one shader per layer group, the lasting target and counting the load first, because the round 3 concept adopts them. Records in a ring now sit under R3-B5.

## Key Decisions & Staging for Next Steps

### Outcome after three rounds

Decided by the author after the round 3 review:

* Explosions and most effects stay live: pixel-exact at any radius, colour set at run time, a seed per instance. Baking every combination of size, colour and seed is ruled out as too much.
* Baked sheets are allowed for effects that are always the same.
* The proof of concept evaluates whether such a dynamic system can keep reasonable performance. A target frame rate is still not the goal. "Reasonable" has no number yet; the 3 ms line below stands until the author replaces it.

What survived the three reviews, confirmed by the author when the brief was finalized:

* **Light becomes one coarse summed layer.** Light is already a clamped sum today (`game/rust/src/pixelfx/painter.rs:114-123`), so nothing in the look changes, and it carries 71 % to 73 % of the estimated saving in fill (R3-M1).
* **Colour keeps its order.** Fire, sparks, rings and shrapnel are drawn in order, as the painter draws them today. That keeps separate fireballs, the weapon's colour and the ramp per blast.
* **Smoke is undecided:** a sum with the transfer function of R3-M6, or ordered as today. Pictures decide.
* **How ordered colour reaches the GPU is the open bet.** The candidates are the round 1 mechanism (instanced shapes in start order, with the CPU still simulating and `explosion.rs` unchanged) and write-once records placed in the vertex shader. Round 1's findings B1 and B6 apply: the fill is unmeasured, and instance order as draw order is unverified in Godot.

Order of work, taken from "Where the lenses converge":

1. Log every blast with game time, position, radius and weapon kind, and flashes per shape before the caps, over several endless runs. Define "peak" as a formula. (step 1)
2. Before those runs, write down which counted load leads to which path: a reworked CPU painter, the light layer alone, or colour on the GPU as well. (step 2)
3. Make CPU pictures and let the author judge: today's explosion next to the same explosion with light from a quarter-size summed field, and smoke summed next to smoke ordered; at 1, 8 and 32 overlapping blasts, radii 7.5, 20 and 30, two and six weapon colours. (steps 4, 5, 11)
4. In Godot 4.7, read back known values through each blend mode, confirm that instance order is draw order, and time the record upload alone. (steps 7, 8)
5. Stage 1 on the GPU: replay the logged blasts at one and two times the counted load, with no thinning; GPU time as the sum over the effect viewports and the root, minus a run with effects off; one effect clock; one exit row per outcome. (steps 3, 6, 9, 10, 12)
6. Stage 2: chain lightning, trails, beams and effects that follow moving objects.

### Decisions as the round 3 concept stated them

Where a line below conflicts with the outcome above, the outcome holds: the five-layer mechanism, the summed fire field and the list of things given up are no longer decisions.

* Scale wanted: thousands of live effects; about 400 enemies and 200 projectiles on screen; chain lightning, explosions, particle trails; a very high level of detail per effect.
* Per instance, at run time: colour, radius, seed, direction, duration, strength. Effects follow moving objects and change shape.
* The effect grid is 640×360 over the game's 1280×720 view: cells of 3, 4 and 6 screen pixels at 1080p, 1440p and 4K.
* Look: hard pixel grid, dithered fades, additive light. The same seed need not give identical pixels on every GPU.
* AI agents write the effects. A preview is required and may depend on Godot; agents may open a Godot window on the author's desktop.
* None of the 244 JS effects must carry over. A target frame rate is not the goal.
* Godot 4.7, Forward+, desktop. The code lives in the game repo until the test passes.
* Mechanism under test: five layers in fixed order (ground marks, smoke, fire, sparks and lines, light), each its own target; write-once component records; one additive instanced draw per layer into a 16-bit field; one resolve function per layer; a lasting target for slow tails.
* Knowingly given up: order inside a layer, a look per effect, separate fireballs, an 8-step ramp per effect, step-by-step simulation and bounces.
* Order of work: count one late endless run; stage 1 with light and fire; stage 2 with the rest.
* Pass line: the author judges from the stage 1 pictures whether merged, banded fire is acceptable, and a "no" ends the approach. On cost, twice the counted peak load is drawn in under 3 ms of CPU plus GPU time per frame at 1080p on a Ryzen 7 7800X3D with a Radeon RX 6900 XT, VSync off, with nothing dropped.
* Baseline: the Rust CPU port at 0.12 ms per live blast (3.88 ms for 32), about 90 % of it painting pixels, capped at 32 blasts. It is the only comparison in stage 1.

### Open questions to answer before a design document

The count

1. Which run is counted: live game or test harness, which loadout, artifacts, field and player, how many runs, and are the game's caps (64, 64, 400, 350) lifted? (`egm-implementation-readiness`, `egm-codebase-details`)
2. Is "peak" a rate or a number alive at once, over which window, and is area part of it? (`egm-comprehension`, `egm-implementation-readiness`, `egm-design`)
3. Which counted peak stops the GPU work or changes it? Below which number is a faster painter or a light field alone enough? (`egm-zoom-out`, `egm-implementation-readiness`, `egm-design`)
4. Does the log include death bursts, muzzle flashes and arcs, before the caps? (`egm-structural`, `egm-codebase-details`)
5. Does stage 1 replay the logged blasts, and how is the load doubled? (`egm-implementation-readiness`, `egm-design`)

Look

6. Is the wish merged fire, or is merged fire the price of drawing without order? May fire use a different combine rule from light and smoke? (`egm-inventive-catalyst`)
7. Must a blast keep its weapon's colour where other weapons' blasts overlap it? (`egm-design`, `egm-inventive-catalyst`, `egm-implementation-readiness`)
8. Is fire strength heat, or coverage with an averaged heat? At what value is a layer full? (`egm-codebase-details`, `egm-comprehension`)
9. Which parts of today's explosion are in the stage 1 pictures on both sides, and where do the ring, the flash disc and dark shrapnel go? (`egm-codebase-details`, `egm-comprehension`, `egm-structural`, `egm-zoom-out`, `egm-implementation-readiness`)
10. May the look be judged from CPU or library pictures before any shader? (`egm-zoom-out`, `egm-inventive-catalyst`)
11. How many tuning rounds does the resolve get before the author's "no" is final, and who tunes? (`egm-comprehension`, `egm-implementation-readiness`)
12. Is smoke translucent in alpha steps, as the quality bar says, or dithered? (`egm-codebase-details`)
13. Is "a very high level of detail per effect" withdrawn, or does it now mean detail per material? (`egm-zoom-out`, `egm-comprehension`)

Pass line

14. Is a play area that is one flat bright mass at twice the peak a pass if it takes under 3 ms? (`egm-design`)
15. Is the 3 ms decided after stage 1 or after stage 2? What share may two layers use? (`egm-structural`, `egm-design`, `egm-zoom-out`, `egm-implementation-readiness`)
16. Does "nothing dropped" forbid thinning and ring overwrite? May thinning leave stage 1? (all lenses except `egm-codebase-details` ask the second; `egm-codebase-details` asks the first)
17. What happens when the look passes and the cost does not, or the fire look fails and the light field passes? (`egm-implementation-readiness`, `egm-zoom-out`)
18. Can the 400 and 2,000 runs fail the test? (`egm-comprehension`)
19. Does stage 1 compare against the run-time sheets in the worktree? (`egm-inventive-catalyst`)
20. Must the result hold at 4K and on a GPU weaker than the RX 6900 XT? (`egm-design`; round 2 question 12, still open)

Records, time and following

21. How does an effect written once follow a moving enemy or projectile, and which stage 2 effects must follow as opposed to being dropped behind? (`egm-structural`, `egm-comprehension`, `egm-design`, `egm-inventive-catalyst`, `egm-codebase-details`)
22. Does each layer have one fixed curve for size and strength over life, or does each component bring its own? (`egm-comprehension`)
23. Is `GPUParticles2D` excluded for a reason, or not yet considered? (`egm-codebase-details`, `egm-zoom-out`)
24. Does the stage 1 record store have to serve stage 2? May it be a rule that the CPU never needs a component's position after writing it? (`egm-structural`)
25. Which clock gives "the time", and does it stop during a reward pick and after game over? (`egm-structural`, `egm-codebase-details`, `egm-inventive-catalyst`; round 2 question 36, still open)

Layers, targets and authoring

26. Does each resolve draw into its own 640×360 target, into one shared target, or in the root? Are fields and resolves 640×360 or the 360×360 play area? (`egm-implementation-readiness`, `egm-codebase-details`)
27. Is the lasting target one target under the enemies or one each for ground marks and smoke, and is "old smoke" in the proof of concept? (`egm-comprehension`, `egm-structural`)
28. Must scorch lie under the enemies in stage 1, and may `Game::draw` be split into two nodes? (`egm-structural`)
29. What do agents write: spawn lists only, curve rows, or resolve code? Who may change a layer's resolve function, and how are existing effects checked afterwards? How many layers are expected in the end? (`egm-zoom-out`, `egm-inventive-catalyst`, `egm-comprehension`, `egm-structural`)
30. Which flag selects the drawer, which command gives an agent a preview and what comes back, and is a shared library still an aim? (`egm-implementation-readiness`, `egm-comprehension`, `egm-zoom-out`; round 2 questions 21 and 40, still open)
