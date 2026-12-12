# Test rework: cheap, modular tests for pixelfx

Brief of 2026-12-10 for the agent that owns this work. You work in the worktree `/home/griizz/projects/games/tools/pixelfx-test-rework`, branch `feature/test-rework`. First step: save this brief as `docs/designs/test-rework.md` and extend it into the design as you go (add "Design", "Open questions" and "Changes made during implementation" sections).

## Why

The owner's verdict on the current tests, which this work has to answer:

- The whole suite is too expensive to run. The golden suite takes about 10 minutes (577 s measured). `pixelfx check` took 14 min 19 s before it ran on all cores and takes 1 min 50 s now.
- It tests that none of 244 effects ever changes. Change is sometimes wanted, for example when the core changes. Such a comparison is useful as a benchmark you run on purpose. It must not be the default, and it must not be 244 effects.
- The system the effects are built on is hardly tested by itself. Tests should be modular, not end to end.
- Layers are the example. "Assign a layer, and the pixels that are calculated land on that layer" must be one consistent mechanism with one unit test. It must not need 244 effects times many option values.

## What the code shows

- Layer routing already is one mechanism: `Painter::on(Layer)` (`src/core/painter.rs`) sets the layer and every pixel painted after it lands there; glow and light go to Light whatever the layer. It has no unit test.
- The combinatorial checks exist because layers are stated a second time by hand: `meta.layers`, or `meta.layers_fn` in 32 effects. `Bake::unlisted` and the baker's `BakeError::UnlistedLayer` fail a bake when drawing and list disagree. Whether they agree depends on option values, so `check` renders every control at its min and max, and `tests/invariants.rs` bakes a matrix of looks.
- Unit tests per core file: `painter.rs` 0 (1,462 lines), `act.rs` 0 (1,205), `sim.rs` 0 (836), `fx.rs` 0 (790), `render.rs` 0, `color.rs` 0, `particles.rs` 0, `chain.rs` 0, `bake.rs` 3.
- 390 pixel goldens (244 `render__*`, 73 `act__*`, 73 `actsheet__*`) were the parity tool of the JavaScript port. The port is finished.
- `fx/` is 89,800 lines: 11,000 in 20 shared category helpers (`_lib.rs`), the rest per-effect drawing code of about 320 lines each. That is content. It is not restructured in this work.
- The `check_all` golden is unstable: `check` prints "slow: N ms a frame" depending on machine load.

## Decided (do not reopen)

1. Order: unit-test the core, then one source for layers, then goldens on demand.
2. Effects are not rebuilt into named parts. `Painter::on` stays the single layer assignment.
3. This branch is based on `feature/studio` (`c7cb968`) and is rebased onto it at the end. The Studio is developed in the main checkout (`/home/griizz/projects/games/tools/pixelfx`) at the same time: touch `crates/pixelfx-studio` only where an API change forces it, and list those places in your report. Never edit the main checkout.

## Stages

Each stage: design the open points first, ask the owner where a decision is theirs, write tests first, review, commit on this branch.

### Stage 1: unit tests for the core

Small fixtures (frames of a few pixels, fixture effects), no effect from `fx/`. They become what `cargo test --workspace` runs by default, in seconds.

Must cover:

- **Layer routing:** after `p.on(L)` each painter primitive writes only to L; glow and light go to Light from any layer; `on` does nothing in a frame that is not split; `FxInstance::draw` and `Particles::draw` restore the caller's layer.
- **Painter:** each primitive pixel-exact on a small frame; `place` (flip, rotation), clip, fade, `Pass`; the fast paths against the plain path.
- **Sim and particles:** the same seed gives the same frames; `update` and `seek` agree for draw-only effects.
- **Bake:** frame count and size from the look's geometry, `frame_at` in any order equals `step`, edge fade and margin, RGBA per layer.
- **Options and colour:** `resolve_options`, a named palette resampled to the option's length, control step rounding, hex parsing.
- **Acts, chains, rig:** what a consumer can observe; say in the design what is left out and why.

`src/core/js.rs` stays byte-identical. A test must catch a bug a consumer would see; no tests of wiring or of constants.

### Stage 2: one source for layers

Goal: no hand-written layer list that can disagree with the drawing. Then delete `layers_fn`, `Bake::unlisted`, `BakeError::UnlistedLayer`, the min/max looks and layer checks in `check`, and `draws_only_on_listed_layers` in `tests/invariants.rs`.

This needs a design, because the list is read before a bake has painted anything:

- `src/core/bake.rs:32` (`Bake::layers`)
- `crates/pixelfx-baker/src/effect.rs:41,89,132` (plan, memory estimate), `baker.rs:657` (sheet packing)
- `crates/pixelfx-godot/src/rd.rs:379,393`, `server.rs:301,535,798,812` (budget, readiness, draw records)
- `crates/pixelfx-effects/src/cli/fxlib.rs:546,580`, `src/wasm.rs:251`, `cli/check.rs`
- `crates/pixelfx-studio/src/model.rs`, `protocol.rs` (reads `meta.layers` from source text)

Weigh at least: (a) layers come only from what was drawn, the plan allows all four and empty layers are skipped when packing; (b) `meta.layers` stays as generated catalog data that nothing enforces. Put the options, their cost for the Godot plugin, and a recommendation to the owner before implementing.

Also decide with the owner what `check` keeps. Cheap and static: the control rules (`control_errors`). Needs renders: "a control changes nothing at its min and max" (today an error; all 244 effects pass it). Drop the load-dependent "slow" note from anything a golden compares.

### Stage 3: goldens on demand

- Default suite: the CLI text cases plus about 12 reference effects, one per structural pattern (draw-only, sim, chain, screen effect, `geometry`, act). `crates/pixelfx-studio/tests/identity.rs` already names such a sample.
- The full 244 becomes a command the owner runs on purpose after a core change. It lists the effects whose pixels changed and writes an old-vs-new contact sheet for review. It is a review tool, not a pass/fail gate.
- Update the root `EGM.md` invariant "Output is deterministic and pinned by exact goldens" and the per-directory `EGM.md` files to the new contract.

## Expectations

- Default `cargo test --workspace`: under a minute after the build. `pixelfx check` of all effects: under 30 seconds. These are targets; confirm or correct them in the design with measurements.
- Stages 1 and 2 move no pixel. Prove it by running the existing full golden suite once at the end of each stage (`cargo test --release -p pixelfx-effects --test golden`, about 10 minutes; filter with `GOLDEN_FILTER=<substr>`, report in `target/golden-report.txt`). While iterating use the filter; never run the full suite or the full `check` between edits.
- A pixel change, if one turns out to be needed, goes to the owner as an old-vs-new contact sheet to accept or decline. `GOLDEN_BLESS=1` rewrites images only. Text goldens are edited by hand and reviewed.
- `cargo clippy --workspace --all-targets -- -D warnings` stays clean, also `cargo clippy -p pixelfx-studio --all-targets --features gui -- -D warnings`.

## Rules

- Read `EGM.md` (root, then the directory you work in) before editing.
- Questions to the owner go through the `ask` tool, one at a time, each with the explanation needed to decide.
- Ask before adding a dependency; pure Rust only. Do not push. Do not change `.github/workflows/`. CI runs `pixelfx check` and `build-gallery`, not `cargo test`.
- Commit on `feature/test-rework` per stage, subject `area: what changed` with `- ` bullets in the body, as in `git log`.
- Never take screenshots and never use grim or xdg portals: they open a dialog on this desktop that cannot be dismissed.
- Report at the end of each stage and when stuck: what changed, the checks run with their results, and the wall time of `cargo test --workspace` and `pixelfx check` before and after.

## Design

### Stage 1: unit tests for the core

- Tests live in an inline `#[cfg(test)] mod tests` at the end of the file they test, as `bake.rs` already does. Fixture effects are `static Effect` values built from `Meta { .., ..Meta::DEFAULT }` inside that module; nothing from `fx/`.
- `src/core/testkit.rs` (`#[cfg(test)]` only) holds what several modules share: `art(frame, layer)` draws a layer as `#`/`.` rows, so a shape is asserted as a picture; `drawn(frame)` lists the layers holding pixels.
- Expected pixels are derived by hand from what a primitive promises (its cover, its colour, its alpha), never captured from a run. A test that would only pin today's output is a golden in disguise and is not written.
- Fast paths are tested against the per-pixel path by drawing the same shape twice: once with a constant `u32` colour and `f64` alpha (fast), once with closures that return the same values (per-pixel), over a deterministic sweep of positions, sub-pixel offsets, sizes, flips and clips; the buffers must be equal.
- Control step rounding is already covered by `crates/pixelfx-baker/tests/effect.rs`; it is not repeated in the core.
- Coverage, by module (after the review follow-up): `painter` 73 (layer routing table over every primitive, pixel pictures of each shape and of their closure arguments, Bayer dither, `place` for every single-pixel call, clip, shade/sprite/text/mask, fast paths swept against the closure path); `fx` 66 (`Frame` and `on`, `clear_frame` and `mark`, `FxInstance::draw` passes, placement and layer restore, loop time, `update`/`seek`/`stop`/`done`, 120 Hz sim steps, `resolve_options` incl. the stock actor, `Opts`, compositing, `clamp_u8`); `math` 26 (incl. `Rng`, `hash`, `rand` and noise pinned to values computed by the JavaScript `math.js` in node); `color` 22; `sim` 49, `particles` 21, `shapes` 11; `bake` 15, `render` 28 (incl. `render_act`); `act` 31, `chain` 10, `rig` 10, `actor` 6. 368 tests plus the 6 in `js.rs`, 3 of them ignored (open questions below). `cargo test -p pixelfx` takes 2 s after the build.
- The fast-path sweeps run 3,500 cases per shape, 15 in 16 of them axis-aligned. Effective cases (an axis-aligned call with a fast path that changed the frame): disc 1,523, circle 1,419, ring 1,261, poly 1,921, line 1,761; each sweep asserts at least 1,000. Glows (no per-pixel twin) are checked by properties over 1,200 cases each (nothing changes at or past `r`, light never decreases, nearer is never dimmer, `2k` lights no less than `k`, fade and `light_k` scale `k`, clip).
- Four reviewers mutation-checked stage 1 (reports of commit 3f9f7a8); the follow-ups add a test for every surviving mutant the reviews listed except these, left out: the disc colour memo slot forced to 0 (equivalent: only slower; its collision handling is pinned by `translucent_disc_over_many_colours_blends_each_colour_by_itself`); `index` dropping a non-integer index (incidental JavaScript typed-array parity (`put`, `add` and `blend_px` are public raw writes: `put(1.5, 2.0, …)` lights nothing today); a looping chain cue ending when its effect is done (equivalent: a chain never stops a looping cue's instance, so `done` stays false); the actor drawn at alpha 0 (equivalent: the sprite draws nothing at alpha 0).
- Left out on purpose, because they are content or would only pin today's numbers: exact rig pixels, weapon shapes, `posed_parts`, `Target`/`Dust`/ghost art, per-kind particle constants, exact glow falloff values and easing interiors beyond one midpoint per family. `Pass` in the painter is only stored, never read; it is tested where it is set (`FxInstance::draw`). `update` split into pieces is not promised to equal one call (Euler steps depend on dt). How `on_body` flattens an effect's layers onto the caller's layer is not stated in `EGM.md` and is not tested; the carry of the effect's tint onto the posed body is.

### Stage 2: one source for layers

Decided by the owner (2026-12-10): option A1, a look's layers are the layers it drew on.

- Options weighed. A1: layers only from drawing; the plan allows all four, and the Godot plugin creates a layer's canvas texture when a frame first draws on it. A2: as A1, but the budget is charged per texture as it is created; exact, but a bake can cross the budget mid-way and needs a policy for that. B: `meta.layers` kept as a hint generated by `pixelfx index`, not enforced, plus the lazy path for layers outside the hint; two mechanisms. A1 was chosen: one mechanism, smallest code.
- Cost of A1 for the Godot plugin, accepted by the owner. There is no VRAM reservation: `vram_budget_bytes` counts only resident sheets (packed pages), so it is unchanged, and open bakes are outside it. On the RenderingDevice route `Uploader::create_bytes` charges the upload cap only the one-frame scratch, which `create` makes; the canvas textures are made later by `frame`, one per layer a frame draws on, and are charged nothing (creating a texture without data costs the render thread next to nothing, Stage 5 §4.2). No VRAM is held for a layer nothing draws on, and sheet packing already skipped empty layers. `Stats::in_flight_bytes` (`Plan::frame_bytes × frames`) assumes four layers on both routes: an upper bound that over-reports by 4/n for an effect drawing n layers. A frame is drawable when every layer's `region` answers; a layer the sent frame draws nothing on answers empty, so a blank frame or look is ready once sent. With `--render-thread safe` a frame is drawable in the game frame it was uploaded. With `--render-thread separate` the first frame on each layer (frame 0 and each later first use of a layer) becomes drawable one game frame after upload, because its layer's canvas texture is created in that frame's batch and binds one flush later; it is shown a game frame later, or counted in `skipped_frames` if due for only that one. Only eager creation of all four canvases would avoid it. Measured against c7cb968 (debug demo, 3 runs each, `skipped_short`): `--burst=20 --workers=2` 0/0/0 both; `--render-thread separate --smoke` 144/113/39 before, 33/32/29 after; `--render-thread separate --burst=20` 0/0/0 both. A device that refuses a late layer's texture now fails the look while it plays, where it used to fail before the first frame.
- Removed: `Meta::layers`, `Meta::layers_fn`, `Meta::layers_for`, `Bake::layers`, `Bake::unlisted`, `BakeError::UnlistedLayer`, `Plan::layers`, the layer checks of `pixelfx check` and their 24 extra seeds, `draws_only_on_listed_layers` in `tests/invariants.rs`, `meta_lists_the_layers_drawn` in `tests/bake.rs`, the catalog's `layers` field. `Bake` yields per frame the layers holding pixels. The gallery and the Studio show a look's layers after its bake.
- `pixelfx check` keeps: the static rules (meta, `control_errors`, reserved option names, non-deterministic APIs, act rules), the default-render lint (draws nothing, spills, one-shot ends clean, loop seam, short palette holes, determinism), and "a control changes nothing at its min and max" as an error, from one bake per control look at the default seed. The load-dependent "slow: N ms a frame" note appears only with `pixelfx check --timing`.
- The Studio takes a look's layers from its last finished render: the runner sends the layers that held pixels with `Done`; until the first render ends the plane picker offers only Composite.

### Stage 3: goldens on demand

- Owner decisions: the baseline of the full comparison is a git revision, not stored hashes; it is a CLI subcommand; effect-wide matrices leave the default suite and are not moved into `check` ("we want unit tests"); the canvas will auto-adjust in a stage 4 instead of being fixed.
- `pixelfx review [--base <rev>] [--jobs N] [--aligned | --canvas] [patterns]` (`crates/pixelfx-effects/src/cli/review.rs`): the base defaults to `git merge-base HEAD main`. It checks the base out as ONE detached worktree `target/review/base` (created when missing, moved with `git checkout --detach`), builds it into `target/review/target`, builds the current tree in release, and runs per effect `render <id> --sheet --flat`, `render <id> --sheet`, `render <id> --seed 7 --sheet --flat` (another seed when 7 is the effect's default) and, for effects with an act, `act <id> --sheet`, with both binaries in parallel sandboxes. It compares decoded RGBA, file sets, JSON bytes and exit codes, prints one line per changed case and a summary, and writes old | new | diff contact sheets and `index.html` to `records/review/`. Exit 0 when it ran, 2 when a case failed (a side exited non-zero or wrote no files), 1 when it could not run, a pattern matched no effect, or on a usage error. `--aligned` (for canvas changes) compares sheets by frame with the pivots on each other: the old rect is the old sheet's frameSize (on a cropped base the drawn box plus 1 px), a case is identical when every old-rect pixel is equal; new pixels beyond an edge the old sheet was not cut at are new drawing (a change), beyond cut edges they are counted growth with a contact sheet; where a JSON's grid differs every PNG of it is aligned, even a byte-identical one; unchanged PNGs are skipped only when the JSON grid is equal; the summary reads `K changed (D differ inside old rect); A aligned-identical`. `--canvas` is `--aligned` against a base with a smaller canvas: the old rect is the old canvas (size from the base `list`, place from the base flat render matched against its cropped sheet), so a new pixel inside it that the old sheet lacks is a change, and one outside it is growth only where the old frame (an act sheet is the whole frame, not the canvas) is transparent. One review runs per tree at a time (lock `target/review/lock`). A full run takes about 2 minutes (113 s, 561 cases on 16 jobs).
- Proof before deleting goldens: against c7cb968 review reported only `render ice/snowflake-burst` and `render moves/ice-lance-throw` (layered output: the empty Back sheet and `layers.png` row the owner accepted in stage 2), every flat render and all 73 act sheets unchanged, while the full golden suite passed on the same tree (202 s). With `fire/torch` (one rect one pixel wider) and the `moves/arrow-shot` act (aim crouch 3 to 5) changed in a scratch worktree, review reported exactly those (torch flat and layered; arrow-shot act sheet and the render JSON, which carries the act), and the full golden suite failed on the same two effects plus the CLI cases that render torch (`compare_two`, `montage_png`, `render_gif`, `render_opts`, `sheets_all`, `sheets_some`).
- Goldens: 235 `render__`, 72 `act__` and 72 `actsheet__` cases and the all-effect `check_all` and `sheets_all` cases are removed in their own commit, so it can be reverted alone. Reference set kept: `render__` of impacts/impact-frame (sim, one-shot, screen-size 320x180 canvas, Base only, no geometry), moves/arrow-shot (chain) with its `act__`/`actsheet__`, transitions/iris (`screen_meta!`), projectiles/laser-bolt (draw-only, geometry) and the new projectiles/bullet-tracer (geometry, Front), scifi/force-field (draw-only, `thread_local`), pickups/gem-spin (`LazyLock`), the new transitions/glitch-wipe (draw-only screen effect) and the new `actsheet__scifi__glitch` (loop-act sheet). explosions/big-explosion, small-explosion, fire-tornado and tesla-coil were dropped from the planned set for their debug cost (37, 12, 6 and 6 s). The slow CLI text cases now use cheaper effects with the same flags: `render_layers` impacts/bullet-impact (all four layers), `compare_default` `impacts/b*`, `check_some` `status ui/level-up`, `render_pattern` `impacts/hit-* --max 6`, `sheets_some` `impacts/b*`; their image baselines are new, from unchanged code.
- Matrices: `tests/invariants.rs` and `tests/bake.rs` are removed. Their engine contracts are unit tests on tiny effects in `src/core/bake.rs`: plan size and origin, frame count and fps, `frame_at` against `step` (existing), the layers covering the flat frame's pixels and light, and bakes of one effect independent across threads (new). The canvas-edge check is dropped as effect content; stage 4's auto-adjusting canvas replaces it, which also ends the five in-range `explosions/small-explosion` edge failures.

### Stage 4: auto-adjusting canvas

Note: `check` measured spill against `meta.size`, not the geometry canvas, for the four geometry effects; stage 4 replaced it (spill is a warning against the fitted canvas).

Owner decisions (2026-12-10): one pass into a big fixed scratch around the origin; outputs crop to the union of drawn boxes over all frames and layers plus a 1 px margin; one cell size per sheet; the 8 px edge light fade goes; `meta.size` is deleted. Screen effects (12 weather, 10 transitions, `impacts/impact-frame`, all 320×180 today) keep a fixed screen size through an explicit `screen` flag instead of `is_screen`'s size test.

#### Scratch

- `SCRATCH = 1024` square, split frame, 16 B/px = 16 MiB per live `Bake` (`create_split_frame`: colour, light, two parked layers). Allocated zeroed; `clear_frame` clears only dirty boxes, so per-frame clear cost stays O(drawn).
- The effect origin sits at `512 + (old_origin mod 4)` on each axis during step 1, so the painter's absolute `bayer(sx&3, sy&3)` dither lands on the same pixels as today (see step 3).
- Drawing that reaches the scratch edge is a `pixelfx check` error ("drawing reaches the 1024 scratch edge"), replacing today's spill notes against the canvas.
- Every O(frame) pass per frame becomes O(drawn box): `Bake::holds` (uses `drawn_box`), `layer_rgba`, `composite`, `composite_layers`, `render_frames`' RGBA and clones, `render::shifted`, the acted-body path in `act.rs:979-1090` and `mark_all` in `act.rs:838` (marks the act extent instead).

#### Readers of the canvas size in non-screen effects and helpers

On the scratch, a reader that used the frame size as its extent would extend to 1024 px, not to the drawing. Each one, with its bound:

| Reader | Uses the size for | Bound on the scratch |
|---|---|---|
| `painter.rs` `index`/`write_index`, `get`, `line_ints`, `Fast.w` | bounds test and row stride per pixel write | scratch edge; cost per write unchanged. Stride is `frame.w` |
| `painter.rs` `grid`, `in_frame` (callers `each`, `shade`, `disc`, `ring`, `arc`, `poly`, `tri`, `glow`) | clamp of shape loops | the shape's own bounding box; cost proportional to the shape, not the frame |
| `painter.rs` `bayer` on absolute coordinates | dither phase | origin phase kept mod 4 (step 1); made origin-relative in step 3 |
| `explosions/_lib.rs:650-653` `lobe` fast path, `sx1/sy1 = min(p.ox+p.w-1, …)` | clamp of the circle scan | lobe radius (the other `min` term); the rotated branch goes through `grid` |
| `shadow/_lib.rs:19,25-33` `unlight` | `p.w` as stride into `frame.light` | inside `p.each`, which clamps to the shape; stride stays `frame.w` |
| `shadow/_lib.rs:167-179` `BlackStar::unlight` | guard `sx<w && sy<h` | the n×n star mask |
| `shadow/shadow-flames.rs:166-169` | same guard | the GY×2·GX grid |
| `weather/_lib.rs:38-42,74-85,293-470` (`box_`, `clip`, `pass`, `rows`, `mark_all`) | whole-screen shader and row buffers from `meta.size` | screen effects: they keep a 320×180 frame from the `screen` flag; `box_` takes the screen extent, not `&Meta` |
| `transitions/_lib.rs:58-71` `Clip`, `impact-frame.rs` | screen corner test, local consts | screen effects, unchanged |
| `act.rs:1169-1173` `act_bounds` | `meta.size/origin` as base box | the effect's fitted union (from a bake of the act's look) plus the existing pose and target terms |
| `act.rs:838,979-1090` | `mark_all`, two frame-sized copies and full-frame loops for `on_body` | the act extent (`act_bounds`), not the frame |
| `render.rs` `edge_fade` | light fade over the outer 8 px | step 1: the old canvas rect; step 2: deleted |
| `render.rs` `render_frames`/`shifted`, `scene.rs` `backdrop` | frame-sized RGBA, backdrop | the cropped union rect; the backdrop is built for the crop, ground at the origin row |
| effects with their own extent (`cull`/`fade_edges` consts in `explosions/{barrel,big,dirt,grenade,smoke-bomb,cartoon-pow,firework-rocket,implosion,plasma-explosion,nuke}`, `projectiles/*` `left/right/top`, `scifi/{force-field,warp-in,warp-out}`, `lightning-strike`, `chest-open`, `wave-crash`, `crit-number`) | explicit local consts | unchanged; the `size:`/`origin:` meta values they read move into those local consts |
| `small-explosion`, `bullet-tracer`, `laser-bolt`, `plasma-shot` `geometry` | option-driven size and origin | `geometry` keeps only `frames`; their option-driven edge fades use local helpers already |

Particles, sims, chains and shapes have no size readers; particles die by lifetime.

#### How the plan gets a size (Godot and the baker)

`Plan.size` and `Plan::frame_bytes` are removed; `Plan` keeps `origin` (in scratch coordinates), `frames`, `fps`, `looping`, and a `screen: Option<[u32;2]>`. Nothing in the baker or Godot needs the final size before baking except buffer sizing:

- `baker.rs` `paint` crops on the worker: `LayerPixels` carries only the drawn box (`drawn_box` tightened by `opaque_box`) with its position in scratch coordinates. No frame-sized buffer leaves the worker. `post_paint` runs on the box.
- `in_flight_bytes` charges the cropped bytes actually painted, not `frame_bytes × frames`. `open_slots`' size-based `TooLarge` goes; `SheetLayout::pack` keeps the texture-size limit at completion.
- `start_checked` checks frames only.
- Godot RD: the fixed cell grid (`canvas_grid` at `create`) becomes append-only stream pages per layer; each cropped box is shelf-placed as it arrives, uploaded through a box-sized scratch texture charged its box bytes. `region` returns the stream placement until completion, then the packed page. Frames stay drawable while the bake runs.
- Godot RS: textures are created at box size; the `plan.size > MAX_TEXTURE_SIZE` check goes.
- `server.rs`/`draw.rs`: `origin` and `offset` stay in scratch coordinates, so the pivot math is unchanged. The strip period, `frame_w = plan.size[0]`, gets an explicit source (no shipped effect uses strips).
- Godot keeps the tight per-frame packing for VRAM; the union cell with 1 px margin is the CLI, wasm, gallery and Studio output format.
- Rejected: an offline bounds file (looks are combinatorial; stale after code changes) and baking all frames before upload (breaks streaming and paint-ahead).

#### Steps, each reviewed with `pixelfx review` contact sheets

1. **Fitted canvas, pixel-identical inside the drawn area.** Scratch, crop, plan without size, Godot stream pages, consumers (`sheets.rs`, `fxlib.rs`, `montage.rs`, `list.rs`, `index.rs`, `wasm.rs`, `gallery/app.js`, Studio runner, `check.rs`). The old canvas rect survives only as the `edge_fade` rect and the dither phase. Review must show size and offset changes only, plus the looks the old canvas clipped (e.g. `explosions/small-explosion` Front on row 0), where pixels past the old edge appear at full light next to the faded band.
2. **Drop the 8 px edge fade.** Own commit and contact sheets.
3. **Origin-relative dither, delete `meta.size` and the old origin.** `bayer` uses coordinates relative to the effect origin; this moves dithered pixels on effects whose origin is not ≡ 0 mod 4. Own commit and contact sheets. The JSON `pivot` comes from the fitted origin everywhere (today `sheets.rs` and `fxlib.rs` use `meta.origin`, wrong for `geometry` effects).

#### Scope decision: option B with geometry from the effect's parameters (owner, 2026-12-10)

- Owner chose option B: the fitted canvas reaches the CLI, wasm/gallery and Studio in this stage. The baker and Godot keep a fixed frame per look, known before painting.
- That frame comes from a per-effect function of the look's own parameters ("the dimensions should be a parameter itself"). It works like `small-explosion`'s `geometry` today: `size` and `origin` are computed from radius, length, scale and similar controls. `meta.size`/`meta.origin` are removed. Every effect gets `geometry(&Opts) -> Geometry`. An effect whose extent does not depend on any control returns a constant from its function.
- Cost: no runtime cost. The plan calls a pure function, as it does today for the four geometry effects. No bounds pass and no stored per-look numbers outside the effect's code.
- Keeping it true: see 'Generous box, slack rule and checks' below.
- Godot then stops clipping these effects, because its frame is the geometry, and the game matches the CLI and Studio. The plan path, `Plan.size`, `TooLarge` and the RD fixed grid stay as they are; frames get larger where the geometry grows. Stage 6 measurement gates re-run once (burst workers=2, storm, smoke under both render-thread modes, frame-time medians against c7cb968), because frame sizes change.
- The outputs of CLI, wasm and Studio crop to the union of drawn boxes plus 1 px. Godot keeps its per-frame drawn-box crop.
- Steps: see 'Order of work' below.
- The earlier design text about a 1024 scratch and stream pages applies only to the rejected option A. The scratch is the look's geometry.

#### Generous box, slack rule and checks (owner and t3v, 2026-12-10)

- The geometry box does not have to be tight; it leaves room on every side for variation (owner). `geometry(opts)` = the extent derived from the effect's own drawing parameters (see "Deriving geometry per helper family") grown on each side by **max(25% of the extent along that axis, 16 px)** (owner's choice of slack rule).
- Measured at c7cb968 with a 25 %/16 px slack rule (since replaced): it held 239 of 244 effects, median box area 2.09x `meta.size`. Stage 4 replaced it with the effect's own unslacked reach × a per-axis fit (default `[1.0, 1.0]`) + 8 px a side, so no effect is slack-checked; `pixelfx check` warns about pixels outside the canvas (default look at seeds 1, 2, 3 and 7; `--extremes` also each Num and Count control at min and max) instead of failing. Current numbers (default looks, against c7cb968): median canvas area 3.07x (max 8.45x); sum of frame bytes uploaded 20.7 vs 8.2 GiB; 24 looks above the RS start cap (2 MiB) per frame; no look above the RD ceiling at defaults; the largest at control extremes is `small-explosion` at `size=2.5`, 962x923. Both routes upload and charge the full canvas per drawn layer, not the drawn box; Stage 4 Godot gate results are under "Changes made during implementation".
- `pixelfx check` bakes the default look at seeds 1, 2, 3, 7 with a margin and warns about a pixel outside the geometry box, plus at the effect's own default seed (owner: about +40 s, check about 75 s). Control extremes are not a standing check: `pixelfx check --extremes` bakes each numeric control at min and max (about 3.5 min) and is run once per category batch to validate the slack rule, and on demand.
- Studio (lives on `feature/studio`; described here, not implemented in this branch): the preview bakes with a margin and outlines the look's geometry rect; any pixel outside it at the option values being tuned is flagged at the slider, so a wrong function shows up without bulk renders.

#### Order of work (replaces the three steps above)

Stage 4 runs on branch `feature/fitted-canvas`, on top of `feature/test-rework` at `45119cb`, so stages 1-3 can merge without it.

0. **Origin-relative dither** on unchanged canvases: `bayer` uses coordinates relative to the effect origin. Own commit, contact sheets for the owner. Doing it first removes the need for every geometry function to keep the old origin mod 4.
1. **Crop-only, pixel-identical.** `meta.size`/`meta.origin` become a `geometry` function per effect that returns the old values unchanged; CLI, wasm and Studio outputs crop to the union of drawn boxes plus 1 px; JSON `pivot` from the geometry origin. `pixelfx review --aligned` must report every case identical inside the old rect. The edge fade keeps working on the geometry rect, which equals the old canvas in this step.
2. **Drop the 8 px edge fade.** Own commit and contact sheets.
3. **Derived geometry, category batches.** Per category: geometry from the helper-family extents plus the slack rule; `check --extremes` on the batch; `pixelfx review` contact sheets to the owner; commit after acceptance. Never one drop for all effects.
4. Godot measurement gates (burst workers=2, storm, smoke under both render-thread modes, frame-time medians against c7cb968) once after the last batch.

#### Drawn-rect frames (owner, 2026-12-11)

The Godot gates showed the fitted canvas costs 2.5x the upload bytes (time to resident 230 -> 607 frames in the storm): every consumer converted, charged and uploaded the whole canvas of each drawn layer. Each frame of each layer now carries only its **drawn rect**; the canvas stays the clip limit.

- **Data shape.** `pixelfx::core::bake::DrawnLayer { layer, rect, rgba }`: `rect` (`Rect`, frame pixels, always inside the frame) is the bounding box of the layer's pixels with alpha > 0 (Light: any colour, as `layer_rgba` makes it opaque), exactly the rule of `render::Crop::fit` without its 1 px margin; `rgba` is `rect.w * rect.h * 4` bytes, straight alpha. A layer a frame draws nothing on has no `DrawnLayer`. `pixelfx_baker::LayerPixels` is `{ layer, rect, bytes }` (no `w`, `h` or `Option`); `rect` is in canvas coordinates, so the offset from the canvas origin is `rect.x`, `rect.y`.
- **Who computes it.** `Bake::drawn()`, on the worker right after `step`/`frame_at`, with no other frame involved. The painter already records a per-layer dirty box while painting (`Frame::drawn_box`); `drawn()` tightens it with one scan of that box (not of the canvas) and converts only the rect. `Bake::rgba()` (the whole-canvas buffers the CLI crops with `Crop::fit`) is unchanged. The baker's old `opaque_box` pass and the whole-canvas `rgba()` + `holds` scans on the worker are gone.
- **Post-paint hook.** It runs on the rect's bytes (`w`, `h` are the rect's), colour layers only, and sees only the pixels the layer drew. When it clears pixels at the rect's edge the rect is tightened again (bytes re-cut); a layer it clears entirely is dropped from the frame.
- **Baker.** `Op::Frame` is charged `sum(rect bytes)`, the paint-ahead (`Shared::painted`) and the CPU atlas count rect bytes, and `in_flight_bytes` is the rect bytes of the frames the open bakes have painted so far (released with the bake) instead of the canvas upper bound. `assemble` copies rect rows into pages with the rect's own stride. `SheetLayout::pack` already packed the rect boxes; it is unchanged. `Plan::frame_bytes` is removed.
- **RD route.** The device's `texture_update` takes exactly one whole texture, so a rect cannot be written into a canvas-size scratch. A frame's layer is now one op group: `Op::Stage` makes a rect-sized texture with the pixels as initial data (`texture_create` with `data`; the CPU copy is `rect.w * rect.h * 4` bytes and is what `Op::uploaded` counts), `Op::Copy` copies it to the canvas cell at `cell + rect offset`, `Op::Free` frees it in the same batch. The persistent canvas-size scratch is gone, so `create` makes nothing and `Uploader::create_bytes` is removed. The canvas stays one grid of canvas-size cells per layer (only the bytes shrink); a cell is still written only inside its rect and read only inside its rect (`region`, `page`), so uncleared texels are never sampled.
- **RS route.** One texture per layer per frame of exactly `rect.w * rect.h`, `Region { rect: (0, 0, w, h), at: rect offset }`; `texture()` is called with the rect's size and bytes. The CPU pages the baker assembles are unchanged.
- **TooLarge.** Unchanged: the RD canvas cell is the canvas, so `canvas_grid` (all frames of a layer in one texture, at most the device's `MAX_TEXTURE_SIZE_2D`) and the baker's `plan.size` check still fail a canvas that does not fit (at an 8192 limit `nuke`, `big-explosion`, `rocket-launcher`). Rect-sized cells would lift it; they need shelf placement while frames still arrive, which is the earlier "stream pages" design and not trivially safe, so it is not part of this change. The RS check `plan.size > 2048` is also kept (RS draws rects, so only the rect needs to fit; relaxing it is a separate decision).
- **VRAM caveat.** While a RD bake streams, its canvas textures are still canvas-sized x frames per drawn layer, so true VRAM in flight is not the new `in_flight_bytes`; resident bytes after completion (the packed pages) are unchanged.

#### Reference goldens that change in this stage

Steps 0, 2 and 3 change the pixel reference cases: `render__impacts__impact-frame` (screen, unchanged size; dither only), `render__moves__arrow-shot`, `act__moves__arrow-shot`, `actsheet__moves__arrow-shot`, `render__transitions__iris` and `render__transitions__glitch-wipe` (screen; dither only), `render__projectiles__laser-bolt`, `render__projectiles__bullet-tracer`, `render__scifi__force-field`, `render__pickups__gem-spin`, `actsheet__scifi__glitch`, and the CLI cases with image output (`render_layers`, `render_layers_seed`, `render_sim_seed`, `render_opts`, `render_pattern`, `compare_*`, `montage_*`, `sheets_some`, `render_gif`). They are blessed only after the owner accepted the contact sheets of the step that changes them.

#### Deriving geometry per helper family

Base extents below are computed from the same numbers the drawing uses; the slack rule is added on top. Formulas were derived by reading the code and are checked by `pixelfx check` and `check --extremes` per batch.

##### 0. Conventions shared by all families

**Existing machinery**
- `Meta.geometry: Option<fn(&Opts)->Geometry>` is at `src/core/fx.rs:358`.
- `Geometry{size,origin,frames}` is at `src/core/fx.rs:373`.
- `render.rs:118 canvas()` already calls `geometry` on resolved options, so `o.actor()` works inside it.
- Four effects already use it: `small-explosion.rs:44-48`, `bullet-tracer.rs:60-70`, `laser-bolt`, `plasma-shot` (`plasma-shot.rs:54-62`).
- Those four are fitted by constants (`150*g, 196*g, 44*g`, `g = max(1,size)`), not derived.

**Cell semantics** (from `painter.rs`)
- A local point `x` occupies the cell `[floor x, floor x + 1)`.
- A disc covers the cells whose centres lie within `r`, so it reaches `r+0.5` per side.
- Dither (Bayer, `painter.rs:166`) only chooses which cells of a set get drawn. There is no antialiasing, so there is no ±1 widening.

**One new type**: `src/core/extent.rs`, exported from `mod.rs`. `Extent{l,t,r,b}` holds reach from the origin, in cells. Common methods:
- `union`, `translate(dx,dy)`, `grow(m)`, `intersect(box)`
- `geometry(frames) -> Geometry`, which rounds outward: `origin = (ceil l, ceil t)`, `size = ceil l + ceil r, ceil t + ceil b`.

**Three exactness classes** (used below)

| Tag | Meaning |
|---|---|
| **E** | Exact over all seeds. Every random quantity is a bounded `range`, so the max is attainable up to simultaneity of corners. |
| **C** | Conservative bound. It cannot be exceeded, but it may be loose. |
| **O** | Exact function of `Opts` (number, text or actor). It is bounded only if the option is, and control ranges are checked only by `check`. |

**Rule for culled effects** (the case that decides most of Stage 4):
- `Extent = physical reach ∩ cull box`, then `.grow(overhang)`.
- Overhang is the largest radius of any particle kind that survives the cull while its centre is inside the box.
- This keeps pixels identical to today inside the old canvas.
- The geometry shrinks only when the physical reach is smaller than the box. That is what the 2×-area warning of `check` wants.

**Euler vs. closed form.** `FxInstance::update` (`fx.rs:577-581`) steps sims at `n = ceil(dt*120)`, so every step `h ≤ 1/120`. Sims integrate semi-implicit Euler (`sim.rs:123-253`): `v' = (v + a h)(1 − k h)`, `x += v' h`.
- Drag-only flight is at most the continuous flight, so the closed form is a valid bound.
- Free fall without drag overshoots the continuous flight by about `a h T / 2`. At `g=950, T=2, h=1/120` that is ≈ 7.9 px. `Euler` bounds add `+ a·h·T/2` (and `fly` in `particles.rs:10-17` is exactly continuous).
- STREAK (`k=-3`, positive feedback, `sim.rs:216`) overshoots by about `(1+3h)^(T/h)/e^{3T}`. Use a margin factor `1.03`, or the closed form with `k` slightly shrunk.
- `lightning/_lib.rs:358 flight` uses its own `dt = 1/120` loop, so it is Euler as well.

##### 1. Particles

###### 1.1 Stateless flights (`src/core/particles.rs`)

**Primitives:** `fly` at 10-17, `fly_v` at 20-27, `burst`, `cycle(t,period,count,seed,life,f)`, `stream`. There is no Emitter struct; the emitter numbers sit in effect closures and in `Particle` fields (`k,x,y,vx,vy,life,max,size,seed,delay,flag`, `sim.rs:56-69`).

**Other closed forms** (same math, different signatures):
- `fire/_lib.rs:307 along`, `:319 drift(x,y,vx,vy,t,ax,ay,kx,ky)`, `:327 spark_at` (floor bounce).
- `projectiles/_lib.rs:28 wake`: `x + vx·f − v·age`.
- `water/nature Drops`, `nature/_lib.rs:493` and `scifi Ghosts` (`scifi/_lib.rs:131`).
- `Gas::at` (`nature/_lib.rs`): `x + (vx/2.2)(1−e^{−2.2 age}) + 2.5 sin`, `y + (vy/2.2)(…) − rise·age ± 1.5`, `r ≤ max(r0,r1)`.

**Formula.** Per axis, with constant acceleration `a`, drag `k`, start speed `v0`:

```
d(t)  = (a/k)·t + (v0 − a/k)(1 − e^{−kt})/k          (k = 0:  v0 t + a t²/2)
turn  iff v0·a < 0;   t* = ln(1 − k v0/a)/k
d(t*) = (v0 + (a/k)·ln(1 − k v0/a))/k
apex  H = (|v| − (a/k) ln(1 + k|v|/a))/k              (→ v²/2a as k→0)
reach over [0,T] on that axis = min/max of {0, d(T), d(t*) if t* ≤ T}
terminal reach, a = 0:  v/k
```

- **Angle ranges.** The per-axis speed factor is `s1·max|cos|` or `s1·max|sin|` over the interval. This gives an independent-axis bound (**C**).
- **Coupled axes.** For landing-limited shots (ground at `y=0`) the independent-axis bound is about 2× too loose, so do a scan over launch angle (64 samples, pure function, called once). Brand in small-explosion: independent ≈ 247, scan ≈ 115 (hand-computed).
- **Life.** Take the range max of the life, clipped to `duration − t_spawn`.
- **Spawn spread.** Add the spawn offset to the flight reach.
- **Forced kinds.** FIRE has `vx += 30 sin(17 t+seed) dt`, so add `30/kx·(T − (1−e^{−kT})/k)`, which is **C**.

**Helpers to add** (`src/core/particles.rs`)

```rust
/// One axis. Returns [min, max] displacement over [0,T].
pub fn fly_span(v0: f64, a: f64, drag: f64, t: f64) -> [f64; 2];
/// Box of fly(x,y,vx,vy,t,g,drag) over [0,T], origin-relative.
pub fn fly_box(x: f64, y: f64, vx: [f64;2], vy: [f64;2], g: f64, drag: f64, t: f64) -> Extent;
```
Plus `drift_box` in `fire/_lib.rs` (same signature as `drift`, with `ax, ay, kx, ky`).

###### 1.2 Simulated `Particles` (`src/core/sim.rs`)

**Per-kind physics**, currently inline in `update_with` (`sim.rs:123-253`, arms at 147 FIRE, 153 GRIT, 175 BRAND, 199 SPARK, 216 STREAK, 220 FLAKE, 225 EMBER, 231 SMOKE, 238 MOTE, 242 default):

| Kind | Dynamics (a, k) | Notes |
|---|---|---|
| FIRE | `ay=−95`, `kx=5`, `ky=3.2` | x forcing `30 sin(…)` |
| GRIT | `g=950`, `kx=0.8`, `ky=0` | ground bounce |
| BRAND | `0.8 G`, `kx=0.9`, `ky=0` | `vy` undragged; spawns FIRE trail, `on_land` Blaze |
| SPARK | `0.45 G = 427.5`, `k=2.2` | ground bounce 0.45 |
| STREAK | `k=−3` | growth, **C** with `(1+3h)` margin |
| FLAKE | `k=2.2`, `ay=+35` | sway ≤ 5.6 |
| EMBER | `k=1.6`, `ay∈[−50,−10]`, `ax=±45` | |
| SMOKE | `ay=−16` (−23 big), `ax=±8`, `kx=1.6`, `ky=1.2` | |
| MOTE | `k=0.6` | |
| default | `k=4` (soft) / `1.6`, `ay=−5` | STAR, VAPOUR, DUST |

**Draw radii** (`sim.rs:255-400`): arms at 276 SPARK, 284 MOTE, 291 STREAK, 301 FLAKE, 310 VAPOUR, 319 DUST, 320 SMOKE, 333 FIRE, 358 BRAND, 364 GRIT, 374 EMBER, 385 default.

| Kind | Reach beyond centre |
|---|---|
| SPARK | line `min(9, 1+0.022 sp)` + glow 3 |
| MOTE | `min(16, 0.5+0.026 sp)·size` + glow `2.5+size` |
| STREAK | `clamp(sp/30, 1, 7)` + glow 4 |
| VAPOUR | `1.5 size`, haze `1.8 r` |
| DUST | `1.5 size` |
| SMOKE | about `1.5–1.6 size` (`fade_edges` assumes `1.65`) |
| FIRE | `r ≤ size`, tongue `1.32 r`, glow `2.4 r+2` |
| BRAND | circle 1.6 + glow 7 |
| GRIT | 2×2 |
| EMBER | glow `3+size` |
| STAR | arm ≤ size, glow `4+2n` |

**Chained spawns** add reach: `reach(total) = reach(parent) + reach(child)`.
- FIRE with the `SMOKES` flag becomes SMOKE with `v·0.6`, `vy·0.6−6`, life 0.8–1.4 (big 1.3–2.3).
- BRAND spawns FIRE trail children each step and, on landing, calls `on_land` (a Blaze, `sim.rs:416-474`).

**Ground.** Every `ground` closure in `fx/` is flat: `|_| 0.0`, with `|_| 4.0` in `weather/storm.rs:610` and `INFINITY` in `holy/feather-burst.rs:59` (grep, first 20 of 100 files shown plus one targeted hit). `[INFERENCE]` for the unseen remaining files. A flat `ground_y: f64` option makes the bottom bound readable. GRIT, BRAND and SPARK clamp to `ground − 0.25`.

**Helpers to add** (`src/core/sim.rs`)

```rust
const PHYS: [Phys; N]; impl P { pub const fn phys(kind: u8) -> &'static Phys; }
pub fn draw_reach(kind: u8, size: f64, speed: f64) -> f64;   // shared with draw()
impl Particle { pub fn extent(&self, horizon: f64, ground: f64) -> Extent; }
impl Particles { pub fn extent(&self, spawns: &[Spawn], horizon: f64) -> Extent; }
```

The `phys` table and `draw_reach` must be consumed by `draw`/`update_with` too, so geometry and drawing cannot diverge. Exactness: **E** for DUST/VAPOUR/MOTE/SPARK/GRIT/BRAND (no forcing), **C** for FIRE/EMBER/FLAKE/SMOKE (forcing, sway), **C** for STREAK.

**Other core sims** (same family)
- `Bits`/`Rocks` (`sim.rs:486,518,537,575`):
  - `vy += G·g·dt`, drag on both axes, bounce `vy=−sp·bounce`, `vx·=0.7`.
  - Horizontal reach is at most the no-bounce flight over `life`.
  - Chunk half-box `ceil(s)+1`; shard length `s`.
- `Lights` (`sim.rs:626-665`): `glow(r·(0.55+0.45k)) ≤ r`.
- `sparkle` (`669`): arm `n = round(arm)`, glow `4+2n`.
- `flare` (`699`): rays up to `l`.
- `band` (`721`): radius `r`, `th` inward, `sy` squash.
- `crystal` (`769`): x within `x ± (w/2+|lean|+2)`, y from `floor(base−h)−1` to `base`.

###### 1.3 Worked examples (own constants)

**A. `explosions/small-explosion.rs`.**
- Constants: `s = size`, `rad = 18 s`, `power = 0.9 s^0.8`; particles spawn at `y = −0.3 rad`.
- Sparks (SPARK, `a=427.5`, `k=2.2`, `life ≤ 0.6`, speed ≤ `380 power`):
  - x ≤ `380 power/2.2 · (1−e^{−2.2·0.6}) = 126.6 power`.
  - Apex 86.8 at `power=0.9` (`v0=−412`).
- Brands: speed ≤ 330, angle `−π/2 ± 1.35`, `g=760`, `kx=0.9`.
  - Apex `330²/(2·760) = 71.6` + spawn 0.3 rad.
  - x ≈ 115 by angle scan (hand-computed at u≈0.9, sp=330).
  - The landing Blaze adds up to 1.5 s of FIRE/EMBER above the landing point. Count it as `reach(brand) + reach(FIRE/EMBER child)`.
- Rocks: `vy ≤ 14.4 rad`, `vx ≤ 2.25 rad`, drag 0.4, `g=950`. Apex ≈ 33.7 at `s=1`; x ≈ `0.4 rad + 65.5 s` (hand-computed).
- Embers (`k=1.6`, life ≤ 2.6, speed ≤ 150): x ≤ `0.4 rad + 148` (**C**, forcing bound), top ≈ `−(0.7 rad + 200)`.
- Dust (SMOKE kind, spawn `vx ≤ 9.5 rad`): x ≈ `118 s + 18` (hand-computed). Rings: `r1 = 2.7 rad`. Lights: `3.4 rad`. Band: `80 s`.
- So half-width is `max(const terms, linear terms)`, not `150·max(1,s)`.
- Exactness: **C** (embers), **E** for the rest.

**B. `explosions/implosion.rs`** (culled).
- Streaks start at `d ≤ 82·(1−0.3k)`; `v = 3d/(e^{3tt}−1)` makes each streak travel exactly `d`.
- Void `vsize+3`; rings `70+2` (`implosion.rs:143-151`); pop ring `4+74·pop`; rays `34·pop+3`; lights 90 / 30.
- Pop MOTEs reach `330/0.6·(1−e^{−0.6·0.45}) ≈ 130` plus glow; stars (drag 1.6, life ≤ 0.45) ≈ 105.7.
- The cull box `±101 × ±89` clips motes, so by the rule `Extent = physical ∩ cull + overhang`, geometry is the cull box plus overhang (not 135).

**C. `projectiles/bullet-tracer.rs`** (stateless `beat` + `wake`, culled by `left`).
- `origin_x(o) = ORIGIN_X − 120 + length = 64 + length` (`bullet-tracer.rs:56-70`).
- Back reach: `max(l+1, 0.8 l + 90·0.7 + 1.2+4·0.7 ≈ 0.8 l + 67, 0.5 l + vx_max/3·(1−e^{−3·0.28}) + 0.35 speed·0.28)`. The smoke term dominates: at `l=120` it is ≈ 163, against the fitted 184.
- Ahead: slug glow radius 24 at x=2, so the visible radius is `24(1−√(0.004/(k·fl)))` ≈ 22; ahead ≈ 25. The fitted canvas is `200−184 = 16`, so it clips that glow today. `[INFERENCE]`: geometry here grows ahead and shrinks behind.
- Vertical: hot core `y ± 4·max(th,1)` / `5·max(th,1)`; glow 24 at y≈1 gives half-height ≈ 25; `glow_line` 6 and 3.

##### 2. Painter primitives (`src/core/painter.rs`)

**Helper** (`src/core/extent.rs`): `Extent` constructors. Each mirrors the primitive's own loop bounds so the formula and the draw cannot disagree. Exactness is **E** for every row except `glow`.

| Primitive (line) | Extent in local coords | Constructor |
|---|---|---|
| `px/dot/blend/light` (672, 678) | cell `[floor x, floor x+1)` | `Extent::dot(x,y)` |
| `line` (730) | Bresenham between endpoint cells, so exactly `[floor min, floor max + 1]`. | `segment(a,b,0)` |
| `beam` (807) | bbox ± `width/2` | `segment(a,b,w/2)` |
| `disc` (635) / `circle` (834) | cells with centre within `r`: `ceil(cx−r−0.5) .. floor(cx+r−0.5)`, i.e. `r+0.5` per side. A single cell if `r<0.5` (disc) or `<0.6` (circle). | `disc(cx,cy,r)` |
| `ellipse` (862) | `rx+0.5`, `ry+0.5` | `ellipse(...)` |
| `ring` (881) / `arc` (942) | outer `r` (inner `max(0,r−w)`) | `disc(cx,cy,r)` |
| `rect` (969) | exactly `[round x, round(x+w))` | `rect(x,y,w,h)` |
| `poly` (998), tri | bbox of points ± 0.5 | `poly(pts)` |
| `glow` (1100) | Loop `floor(cx−r)..ceil(cx+r)`, draws only where `f²·k·fl > 0.004`. Visible radius `r_vis = r(1 − √(0.004/(k·fl)))` (`glow_reach`, 1201). `r<1` or `k≤0.004` draws nothing. | `glow(cx,cy,r)` (**C**, `r`) / `glow_visible(cx,cy,r,k_max)` (**E**) |
| `glow_line` (1132) | capsule `r` around the segment | `segment(a,b,r)` |
| `glow_ring` (1173) | `big_r + r` | `disc(cx,cy,big_r+r)` |
| `sprite` (1323) | `[x, x + w·scale)` | `sprite(rows,x,y,scale)` |
| `text` (1352) | `w = text_width(s,font)·k` (`font.rs:100`), `h = font.h·k`; `left=round(align)`, `top=round(y)`; outline +1 on all sides, shadow +1 right/bottom | `text(s,&TextOpts,x,y)` |
| `mask` (1376) / `outline` (1387) | `[x, x+m.w)`; outline `−1..m.w+1` | `mask(m,x,y)` |

**Notes**
- Under `place`, flip and rotate, map the box through `to_x/to_y`. For a free angle (`free_angle`) use the rotated circle `hypot(w,h)/2` instead of the axis box (**C**).
- `unlight` and `BlackStar::unlight` only remove light, so they need no extent (the `mark` bbox covers them).
- `check`'s ≤2× area warning only works if `glow` effects use `glow_visible` rather than the nominal radius. With `r` alone, a `glow(…, 24, …)` at `k=0.3` overstates the extent by only a few cells, but large halos at low `k` overstate by far more.

**Examples**
1. `projectiles/arrow.rs` (`arrow.rs:44-110`), `ORIGIN_X = 92`, `left = −ORIGIN_X+2`, local nose at x=0:
   - Behind: the fletching sprite `−len_ = −36`, and streaks/eddies are culled by `left` (`x0 − len < left`, `cx < left+4`). They extend to about `x0 = −age·240 − 3 − len` (age ≤ 0.26, len ≤ 16·1.26·streak_len), so behind is bounded by `left`: **92**.
   - Vertical: streak `y = 0.5 ± (5 + 2.5)`, eddies `0.5 ± 4 ± 2.7`: half-height ≈ 8.5 + 1 line cell.
   - Ahead: HEAD sprite ends at x=+1; glint `sparkle` arm ≤ 3 at x ≤ −1.
   - Matches the existing meta `[112, 32]` / `[92, 16]`.
2. `explosions/implosion.rs` rings/pop: `ring(0,0,72)`, `ring(0,0,4+74·pop)` with `pop` control max 1.2 → 92.8, `glow(0,0,26+10k)` → 36, light 90. Union radius 93 `+0.5`, capped by the cull.
3. `ui/damage-number.rs`: text extent `= spell(word)` width × scale + outline/shadow cells. `crit-number`, `combo-counter`, `countdown`, `level-up`, `achievement`, `quest-complete` all use `spell(&o.text(..), font)` (`ui/_lib.rs:28`), so the extent follows the user string (**O**).

##### 3. Sims, chains and acts

**Sims** (anything with `create`/`update`): geometry = union of the helper-family extents of its parts, each evaluated over its own horizon (spawn time + life, capped by `duration`).
- `FxInstance` drives sims at `h ≤ 1/120`, so use the Euler margins from section 0.
- A sim's `Particles`, `Bits`, `Lights` and `Gas` each contribute an `Extent`. Add `trait Sim { fn extent(&self) -> Extent }` only if sims must report; otherwise compute from the constants in `geometry(o)` like the four existing effects.

**Chains** (`src/core/chain.rs`)
- `CueNum` (`chain.rs:11-17`) holds an opaque closure `F`, so the cue offset range is invisible.
- `Chain::each` (`chain.rs:93`) sets the child options `x = tx + sign·c.x.at(t)`, `y`, and XORs `flip`.
- Add `CueNum::Span(f, lo, hi)` (or `Cue::x_span(lo,hi)`), and a shared `fn cues(o:&Opts)->Vec<Cue>` used by both `create` and `geometry`:

```rust
pub fn chain_extent(cues: &[Cue], o: &Opts) -> Extent;
// ∪ over cues:  child.meta.geometry(&resolve_options(child.meta, &cue.opts)) -> Extent
//               .mirror_if(flip).translate_range(x_lo..x_hi, y_lo..y_hi)
```
Exactness: **E** when each child has a geometry and every cue declares a span; the closure form is unusable.

**Acts** (`src/core/act.rs`)
- `act_bounds` (`act.rs:1169`) unions `meta.size/origin`, `posed()` boxes (`rig.rs:1009`), and targets (`tx−30`, `tx+36`, `y0 ≤ −56`).
- It must switch to `meta.geometry(&opts)`, since `meta.size/origin` goes away.
- The test at `act.rs:1491` pins today's behaviour.

**Examples**
1. `moves/arrow-shot.rs`: arrow cue `x_fn = 30 + (t−LOOSE)·SPEED`, `SPEED = (TX−30)/FLY`, on `t ∈ [LOOSE, HIT]`, so the span is `x ∈ [30, TX=180]`. Spark cue at `x = TX−10` with `o.num("impact_height")`. Chain extent = arrow geometry translated over `[30,180]` ∪ spark geometry at `170`. The act target at `TX` adds `tx−30 .. tx+36`. Today's meta is `[300,74]`, origin `[38,66]`.
2. `act_bounds` for any `moves/*`: pose boxes plus `Actor` size (stock 12×19, 2× is 24×38, `actor.rs:124,177`).
3. Any chained look whose child has `flip` set: mirror the child's extent before translating.

##### 4. Category `_lib.rs` helpers

Each helper gets a sibling `*_extent(...)` that shares its constants, so a changed constant cannot go stale.

| Helper (file:line) | Extent formula | Helper to add | Class |
|---|---|---|---|
| `explosions/_lib.rs` `Plume` (776-905, `shape_at` 803, `lobes_at` 836) | lobe `|x| ≤ ring + 1.12 tube + spread`; up `≤ 1.12 tube·squash + (ring+1.12 tube)·tilt + spread`; `r ≤ size[1](1+swell)·1.35`; `y = o.y − rise(1−e^{−t/tau}) − drift·t`; draws stop at `t ≥ fade[1]+0.5`; glows `1.25 r+2`, `1.8 span+14` | `Plume::extent(&self) -> Extent` | E (lobe rand ranges are bounded) |
| `Column` (975+) | `−top`, `x ≤ 0.45 w + foot + sway` | `Column::extent` | E |
| `lobe` (556), `crater` (473), `dome` (533), `Rock` (343), `scorch`, `pool`, `trail` | `lobe` `r`; `crater` `rx = r k`, `ry = max(1.5, 0.17 r k)`, scatter `2.45 rx`; `dome` `r+1.5`; `Rock` `r = 0.6+0.75 s`, glow `2r+3`; ellipses `rx, ry`; `trail` `w(0.7+2.6 age)` | one `Extent` ctor per primitive | E |
| `cull` (137) / `fade_edges` (155) | drops by centre, so drawn extent = box + particle draw radius. Soft kinds fade at `r = size·1.65`, `w` 20–34, bottom `y1` w=6 | none; `Extent::intersect(box).grow(overhang)` | E |
| `fire/_lib.rs` `flame_tongue` (82) / `flame_blade` (111) | height `h`; half-width `≤ w·lw + jit` (noise in [−1,1]); centre offset `≤ |sx|·lh + wob` | `flame_extent(x,y,h,w,sx,jit,wob)` | E |
| `burn` (537, opts at 402) | tongue max `h·(1+0.25+0.63) = 1.88 h`, `h2 = 2 + hc·share·1.08`; tip y `by + dy − 0.88 h + 3`; sweep `|nl|(1+0.08 h) + |lean|·0.9 h + 2.5`; plume `drift(…, wind, −20, 1.6, 1.0)`; embers `(0,−30,1.6,1.6)`; shed puffs `(0,−95,5,3.2)` then smoke `(wind,−16,1.6,1.2)`; glow radii `1.5·glow_r` (at `by−0.35 hc`) and `glow_r` | `burn_extent(tongues,&BurnOpts)` | C (forcing) |
| `fire_puff` (208) | `r` from `size` ramp, glow `tx,ty` | `Extent::disc` | E |
| `lightning/_lib.rs` `zigzag` (35) | `off = l·jag`, ×0.52 per level, `n = ceil(log2(1+l/3))` levels. Every vertex is within `D = l·jag·(1−0.52^n)/0.48` of the chord. Forks: length ≤ `0.55 (l − frac·l)`, depth < 2, angle ±(0.35..0.9), `jag·1.1`. Lateral ≤ `0.55 l`. | `zigzag_extent(x0,y0,x1,y1,jag,forks,depth)` | C |
| `bowed` (77), `core/shapes.rs:8 bolt` | midpoint offset `bow ± 2`; `bolt` perpendicular `jag·l` per level, `c = 0.5·√(1+4 jag²)`, `D = jag·l·Σ c^k` (existing test bound `3 jag·l`) | `bolt_extent` | C |
| `stroke` (205) / `crackle` | per-point stamp radius `rh = 2.1·s` (trunk), glow `14·s` / `7·s`; crackle glow `9·(0.5+0.5k)` | `stroke_extent(b,s)` | E given the bolt bbox |
| ink grid (`lightning/_lib.rs:102-110`) | fixed 1024², `HALF = 512`: marks outside are dropped, a hard cap at ±512 | none | E (cap) |
| `shadow/_lib.rs` `black_star` (128) | `r0 = ceil(l)+2`, box `[−r0, r0] × [cy−r0, cy+r0]` | `BlackStar::extent` | E |
| `annulus`/`ring_fast`/`ring_light` (93)/`halo` (109) | outer radius `r1` or `big_r + w` | `Extent::disc` | E |
| `water/_lib.rs` `bead` (20) | tail `min(5, 0.011 sp)+1`, circle 1.75 | ctor | E |
| `water Drops` (67) | `g=820`, drag 0.35 (vh drag ×0.5), `sy=0.22` (screen `y = z·sy − h`), glow `2.5+s`, ground at `h=0` | `Drops::extent(&self, horizon)` | C |
| ripple `ring` | `rr = r − j·gap`, y squashed by `sy`, `wob` | ctor | E |
| `nature/_lib.rs` `stone_shape` (13) | `rr ∈ [0.72, 1.12]`, squash 0.7–1; `draw_rock` radius `1.12 s` | ctor | E |
| `draw_spike` (196) | `x ± (w/2+|lean|+2)`, y `floor(base−h)−1 .. ceil(base)` | ctor | E |
| `floor_crack` (419), `cracks` | loop exits at `|x−x0| ≥ l`, overshoot ≤ 1 step (3.5); `floor_crack ≤ len+5` | ctor | E |
| `draw_leaf` (431) | `len/2+2` | ctor | E |
| `nature Drops` (493) | `drag = 0.6/s`, `vy` drag ×0.5, `len = min(5, 0.5+0.012 sp)`, glow `3+1.5 s` | `Drops::extent` | C |
| `Gas` / `GasPuff` | see 1.1 | `GasPuff::extent(t)` | E |
| `bubble` | `ceil(r)+1` | ctor | E |
| `scifi Ghosts` (131) | discrete `mv` at `STEP = 1/240`, `state(spec,age)`, `at(t)`, `box_` cull | `Ghosts::extent` | E (it has `box_`) |
| scifi `flash` (221) | `r(0.55+0.45 q)` | ctor | E |
| `projectiles/_lib.rs` `flash` (381) | returns `ext = max(lobe.off + lobe.len + 2)` | reuse the return | E |
| `weather/_lib.rs` `box_`/`clip` (38-42, 74-85) | take `meta.size/origin` today, so must take the screen extent (320×180) | migrate to the `screen` flag | E |

**Examples**
1. `fire/brazier.rs`, `fire/torch.rs` (via `burn` at `brazier.rs:218-233`, `torch.rs:166-181`), and `fire/campfire.rs` (own loop, `height` control 8..40, `wind` −12..12, `campfire.rs:21-38`, `:299`, `:338`): `top = by − 1.88·(2 + height·share·1.08) + 3` plus the smoke drift `y = −20t + (vy0+20)(1−e^{−t})` at the plume life max; side = `|wind|/1.6·t + tongue sweep`. Exactness: **C** (forcing).
2. `lightning/lightning-strike.rs`: `W=120`, `TOP=−224` (`:40-41`). Cull `|x| > W−5 || y > −3 || y < TOP+6` (183), bolt starts at `TOP` (235), `reach = TOP + (MEET−TOP)(st/STEPS)^1.2` (503), halo `hypot(x/W, (y+96)/132)` (415). Half-width `W`, top `TOP−4`. Matches today's meta `[240,264]` / origin `[120,228]`.
3. `explosions/big-explosion.rs` (`D=7.2`, `RAD=30`, `POWER=1.45`, three `BLASTS`, `:12-49`): `Plume` lobes plus `cull` box `X0..X1, Y0..Y1`. Geometry = `Plume::extent ∪ Column::extent ∪ sim extents`, capped by the cull, then grown by the overhang of fire discs and glows.

##### 5. Effect-local culls and edge-fades

These already encode an extent in constants, so geometry equals the cull or fade box plus the overhang that survives it. **E** by construction.

| Effect (file:line) | Constants | Geometry |
|---|---|---|
| explosions: barrel, big, dirt, grenade, nuke, smoke-bomb, cartoon-pow, implosion, plasma-explosion | `X0 = −ORIGIN[0]+3`, `X1 = SIZE[0]−ORIGIN[0]−3`, `Y0`, `Y1` (`nuke.rs:6-7, 51-60`). Sizes: barrel 300×240 / 150,204; big 360×300 / 180,262; cartoon-pow 184×144 / 92,72; dirt 260×240 / 130,206; grenade 300×200 / 160,170; implosion 208×184 / 104,92; nuke 400×320 / 200,284; plasma-explosion 224×200 / 112,100; smoke-bomb 260×176 / 130,156; firework-rocket 300×300 / 150,288 (margin 2); firework-burst 240×248 / 120,100 | `[X0,X1]×[Y0,Y1]` + overhang; fold the 3 px margin into the box. The consts move into the effect and `meta.size/origin` goes (cartoon-pow, implosion and plasma-explosion inline them). |
| projectiles `left` | arrow, energy-disc, laser-bolt, rocket: `left = −ORIGIN_X+2` (arrow `ORIGIN_X=92`, energy-disc 92, laser-bolt 108, rocket 252) | behind = `ORIGIN_X`, ahead from the front sprite/glow |
| `cannonball.rs:100-101` | `right = SIZE_W−ORIGIN_X−3`, `top = −ORIGIN_Y+3` (208, 48, 102) | `right = 157`, `top = 99`, plus draw radius |
| `muzzle-shotgun.rs:125` | `right = SIZE_W−ORIGIN_X−2` (160, 44) | ahead = 116 |
| `muzzle-smg.rs:79` | `top = −ORIGIN_Y+1`, `ORIGIN_Y=66` | top = 65 |
| `plasma-shot.rs:54-62,71` | `left = −reach(o)[0]+2`, `reach = [ORIGIN_X+3(r−6), 36+2(r−6), 30+(r−6)]` | already geometry; align `left` to it |
| `lightning-strike.rs:40-41` | `W=120`, `TOP=−224` | see section 4 |
| `water/wave-crash.rs` | `EDGE=110`; fades by `|x|` from `EDGE−24` / `EDGE−30` to `EDGE` | half-width `EDGE+2` (size 224 / origin 112); top `38·hs` (`crest_h`, `hs ≤ 1.5`) plus the lip arch |
| `pickups/chest-open.rs:677-684` | loot x clamped to ±74 (`vx *= −0.3` at the edge); meta `[176,112]` / `[88,96]` (`:13-14`) | half-width = 74 + item radius + glow + star flight (≈ 20 via `330`-ish MOTE analogue). `[INFERENCE]` The 14 px margin on each side suggests the author already budgeted for that. |
| `arcane/time-stop.rs:110` | crack walk reach ≤ `crack_length·2.6·1.5` and ≤ `rc−0.5` | exact from the cap |

**Margins to preserve.** `fade_edges` (soft kinds, `r = size·1.65`) already pulls soft particles inward by their radius, so only hard kinds (FIRE, glows, SPARK, GRIT) overhang the box. Compute overhang as the max of `draw_reach` over the kinds the effect spawns.

##### 6. Which extents are constant-bounded and which are not

**Bounded only by constants (geometry exact over all seeds, class E).**
- Every `Rng.range(a,b)`, `gauss()` (≤ ±3.46, used only in `dark-explosion.rs:439`), `noise`, `pnoise`, plume lobe ranges (`j∈[−0.55,0.12]`, `dx∈[−1,1]`, `dy∈[−1,0.4]`), tongue noise, bolt jag series.
- Walks bounded by a step or length test (overshoot ≤ one step):
  - `impacts/_lib.rs:172 walk` (≤ `l`, `y` clamped, `max_y`)
  - `ice/_lib.rs:629 fractures` (`len·step_max`, forks `len/2`, depth < 2, `inside()` break)
  - `arcane/time-stop.rs:110`
  - `spawn/shatter-death.rs:154`
  - `status/petrified.rs:134`
  - `spawn/egg-hatch.rs:181` (fixed 2–3 steps)
  - `melee/_lib.rs:333`
  - `nature/_lib.rs:423`
  - `nature/quake.rs:107,116` (`rift` pushes while `x ≤ reach`, slabs `x < reach−6`)
  - `ice/ice-spikes.rs:158` (`x += range(20,26)·spacing` to `reach`)
  - `rage.rs:120`
- No seed-unbounded random walk exists in `fx/` (my grep over `x += …r.range` found only the above).

**Not bounded by constants (still exact functions of `Opts`, class O).**
- Actor-dependent effects (`o.actor()`): arcane/blink-in, blink-out; holy/blessing, divine-shield, halo, heal, resurrection; ice/freeze; impacts/hit-flash; lightning/charge-up, electrified, thunderclap; scifi/glitch, scanner, warp-in, warp-out; shadow/curse, life-steal; spawn/disintegrate, dissolve-burn, respawn-beam, shatter-death, soul-rise; status/bleeding, burning, charmed, confused, cursed, frozen, haste, petrified, poisoned, rage, sleep, slowed, stunned; ui/level-up. Extent follows `Actor{x,y,w,h,k,head,chest}` (`actor.rs:124`, `from_mask` at 177).
- Text effects: the `ui/*` family above, via `text_width`.
- Numeric options with no enforced range (control ranges are checked only by `check`).
- Chain cue closures `x_fn/y_fn` (a span must be declared).
- Count × gap options (e.g. rings × gap).
- Option values that panic: `spell-charge` rings 8, `haste` after 6.

**Bounded by an exit test, not a constant:** every loop-until walk (overshoot ≤ one step).

##### 7. Migration and check notes

- `weather/_lib.rs` `box_`/`clip` take the screen extent (320×180) from the `screen` flag, not `meta.size`. This covers 12 weather effects, 10 transitions and `impacts/impact-frame`.
- `act_bounds` (`act.rs:1169`) must read `geometry(&opts)`, and its test at `act.rs:1491` changes with it.
- `render.rs:59 is_screen` (size test) is replaced by the flag; `render.rs:64 edge_fade` (8 px) is deleted. Dither made origin-relative (`painter.rs:166`) is a separate change.
- `pixelfx check` at seeds 1, 2, 3 and 7 and at each control's min and max catches C-class slack (warn at >2× area) and any E-class bug (fail on drawing past geometry).
- **Unverified:** whether corner attainment is simultaneous for fork-tube bounds and Plume lobes (`[INFERENCE]`); all hand-computed numbers above.

## Measurements

| What | Before | After |
|---|---|---|
| `cargo test --workspace` (debug) | over 1,105 s; `pixelfx-effects/tests/bake.rs` alone 646 s; the debug golden suite was stopped unfinished | unchanged by stage 1 except the new core tests (`cargo test -p pixelfx`: 2 s after the build) |
| `pixelfx check` (release, 16 threads) | 110 s (1 min 50 s, brief; same machine; a 212 s run of mine was under load) | 34 s after stage 2 (all 244 pass, 0 warnings; load average 8 during the run) |
| golden suite (release) | 577 s (brief) | 240 s after stage 1 (load-dependent; not a stage 1 change); 203 s after stage 2 |
| `cargo test --workspace` (debug, after the build) | over 1,105 s (stopped during the debug golden suite) | 48.5 s after stage 3, at load average 7 (a game was running): golden 12.9 s, Studio identity 18.7 s, `cli_layers` 8.1 s, baker 2.0 s, core 0.15 s |
| golden suite | 202–240 s (release) | debug 12.5 s, release 1.3 s |
| `pixelfx check` (release, all 244) | 110 s | 33.9 s at load average 13; the 30 s target is for an idle machine, which was not available |
| `pixelfx review` against c7cb968, all effects and acts | | 113 s |

## Open questions

- Stage 4 is designed in its own section; t3v reviews the design before implementation.
- `lerp_pose` jumps instead of easing. A number that the target pose names but neither the start pose nor `STAND` sets takes the target's value at u = 0 (`None => out.set(k, vn)`), so `pose_at` pops for the whole first 12 fps step of the segment; the mirror case (a number only the start names) is held, then pops to its default at the next key. The keys that should ease and their rig defaults: `hx` 0, `hy` 0, `twist` 0, `sa` 0, `wl` 1, `wz` 1, `fzz` 2.4, `bzz` −2.4, `sb` π. `turn` (its unset value is computed by the rig) and `ghost` (a flag) must not ease from 0; two tests pin that (a `turn` only the target names is the target's at every u, and a `turn` only the start names is held at every u: with no rest value to ease to, today's hold is the pinned behaviour). Ignored tests: `lerp_pose_eases_a_number_only_b_names_from_the_rigs_default`, `lerp_pose_eases_a_number_only_a_names_back_to_the_rigs_default`. Measured with `render_act` at 60 fps over the whole act (`no_target`, transparent background; comparing only the pixels that differ from the same act without the actor gives the same counts as all pixels): the table fix for numbers only the target names changes 7 shipped acts (`status/stunned` 224 of 241 frames; `holy/resurrection` 32, `shadow/curse` 29, `spawn/soul-rise` 29, `moves/meteor-call` 19, `spawn/respawn-beam` 15, `spawn/disintegrate` 14); adding the mirror ease-back (numbers only the start names, tested against the target pose itself, not the `STAND`-merged one) changes 10 acts (those plus `shadow/life-steal`, `impacts/hit-flash`, `status/bleeding`; 12–68 frames, `stunned` 228); the blanket `lerp(0, v, u)` fix changes 21 acts (3–34 frames, `stunned` 224). At 30 fps the counts are about half (`stunned` 114 of 121). The owner decided (2026-12-10) to leave it for a separate fix and track it as a ticket.
- `resolve_options` treats an array of plain numbers as a colour ramp (`is_ramp`). `iris` and `star-iris` default `"focus": [160, 100]`; a caller passing another length gets it resampled into hex strings. Harmless at the fixed length of 2. Ignored test: `resolve_options_does_not_resample_numeric_arrays`.
- `Bake::frame_at` seeks the shared instance and leaves the step counter at 0, so a `step` after `frame_at` paints frame 0 at the sought time. The doc ("apart from `step`") does not say whether mixing them is allowed; either document it or make `frame_at` independent.
- `SpriteOpts::tint` also paints characters missing from the palette; its doc says "every pixel in one color". `Painter::each` visits a box one pixel larger than its doc says on integer-aligned boxes. Doc fixes, no pixel change.
- Stage 4 review leftovers (t3v reports, 2026-12-11; the report files were lost with `/tmp`):
  - Gallery tiles: `gallery/app.js:124-125` makes a tile big at `fw > 200 || fh > 170`, now most effects; size tiles by the cropped cell.
  - Strips: `pixelfx-godot` `server.rs:506,531` tiles a strip with `plan.size[0]`, the padded canvas; give strips an explicit period before one ships.
  - `act --sheet` is not cropped, so act sheets grow with the canvas; crop like effect sheets or document it.
  - Dither: `Painter::phase` floors a fractional origin while cells round it (chain children on moving cues re-phase); `weather/_lib.rs` `pass`/`rows` index `BAYER` by screen coordinates.
  - `check --extremes` varies one Num/Count control at a time at seed 1; flags, choices and combined extremes are not checked, nor the 8..1024 size rule at extremes; more than 256 px out reads `256+`.
  - `pixelfx render --sheet` keeps whole-canvas frames before cropping (nuke 3.5 GiB peak); scan the crop first or keep cropped rows.
  - `Bake::origin()` excludes the margin while `Crop` works on margin-included buffers; no caller mixes them yet.
  - Cold-start hitch (owner accepted 2026-12-12, edge case): with drawn rects every RD upload is create + copy + free; when 20-30 unbaked looks start in one frame (demo burst, smoke look changes) the next frame takes 27-40 ms (c7cb968: 7-10.5 ms; storm with pre-baked looks unchanged at 14-16 ms worst). Fix if it matters: one reusable staging texture per batch (pack rects, one update, N copies). Shots at 002d9e6 and 2c93cc8 are byte-identical under Vulkan (RD) and OpenGL (RS).
  - Act sheets: the act frame (`act_bounds`) does not cover the straw the dummy sheds; at fit 1.0 20 of 73 acts lose straw on the right at the default seed (effect, actor, dummy never cut). Owner accepted the cut (2026-12-12); a worst-case straw reach in `act_bounds` would fix it at +37% area on those acts.
  - Final proof owed to the owner and t3v: one `review --canvas --base e91ec7e` after drawn-rect frames (glow fix `f1ff574` may move Light LSBs; electrified's 1 px was the glow origin, not a cut light); f1ff574 also moved Light LSBs in moves/rocket-launcher (default frame 29, 3 px) and projectiles/rocket (seed 11 frame 17); ui/countdown at fuse=0 grew 174x185 -> 174x188 with the coarser extent, contact sheets, then one golden bless; Godot gates (burst, storm, smoke) on an idle machine at fit 1.0 with drawn rects.

## Changes made during implementation

- Stage 1: the testing worker per module ran in its own git worktree and branch, merged by cherry-pick; one commit per stage on `feature/test-rework` plus a review follow-up commit (b5db847).
- Stage 2: `layers.png` of `ice/snowflake-burst` and `moves/ice-lance-throw` lost an empty BACK row (both declared Back and never drew on it at the default seed); accepted by the owner. No pixel of a drawn layer moved: the full golden suite passes, and the Godot demo's `--placements` and `--storm` shots are byte-identical to the build of c7cb968.
- Stage 2: `tests/invariants.rs` fails on 6 plan and 8 geometry-edge looks (`arcane/spell-charge` with rings 8 and `status/haste` with after 6 panic on an index; `explosions/small-explosion` and `projectiles/bullet-tracer` draw on the canvas edge at some option values). Three of the six failing looks are outside their control's range (`spell-charge` rings 8, `haste` after 6, `bullet-tracer` glow 2); the five `explosions/small-explosion` edge failures (brands 2, embers 0.5 and 2, fire 0.5, rocks 2) are inside it and draw Front on canvas row 0. Stage 3 decides what of that test stays and what happens to `small-explosion`.
- Stage 2, Studio places changed (developed concurrently in the main checkout): `runner_main.rs.tmpl` (`Done.layers` replaces `unlisted`, `Ready.layers` gone, `composite_layers` over `Layer::ALL`), `protocol.rs` (`Ready.layers` removed, `Done.layers`), `state.rs` (`Banner::Unlisted` removed, `PreviewState.layers`, plane fallback at `Done`, `runner_event`/`done` return an optional render request), `ui/info.rs`, `view.rs` (doc), `model.rs` (`EffectModel::layers` removed), `knobs.rs` and `ui/meta.rs` (`meta.layers` editing removed), `editor.rs` (test source), tests `runner.rs`, `common/mod.rs`, `identity.rs` (sample now the 10 named effects), `preview.rs`, `session.rs` (an error line moved from 34 to 33), fixtures `fx_draw.rs`, `fx_sim.rs`.
- Stage 2 follow-up (review of 5b96328): `create` charges the upload cap only the scratch; `RdUploader`'s flush is split into `next_batch` and `bind_created` so tests can drive the uploader without Godot; `render --sheet` and `sheets` delete the `<name>.<layer>.png` of layers not written this run; the Studio runner sends a zeroed plane for a requested layer a frame does not draw, and opening another effect resets the plane to Composite.
- Stage 3 review (t3v): review fixed for stale base builds, removed effects, acts from both builds and exit status; review adds seed 7 per effect (`render <id> --seed 7 --sheet --flat`); `check` paints draw-only effects out of order against in order; the JSON baselines of 2452bbf are generated output, not hand-edited.
- Stage 4, step 1 part A (geometry for every effect): `Meta::size`/`origin` are gone; `Meta::geometry` is a required `fn(&Opts) -> Geometry` (`fixed!(size, origin)` for the 240 that do not follow options) and `Geometry` has no `frames` (frames are `frame_count(meta, fps)`, never option-driven). `render::canvas(effect, &opts, fps)` returns `render::Canvas { size, origin, frames }` and is the only reader; `act_bounds` takes `(effect, &RenderOpts)`. `is_screen` (a size test) became `Meta::screen`, set on the 23 effects it matched (weather, `screen_meta!` transitions, `impacts/impact-frame`). `Bake::origin()` gives the sheet JSON `pivot`; `list`, `index` and the wasm catalog show the default look's canvas, so `gallery/app.js` is unchanged. Studio, forced places: test fixtures and sources only (the `size` knob finds no `size:` field on effects now; handling `geometry` in the editor is left to the Studio branch).
- Stage 4, step 2 (edge fade deleted): `render::edge_fade` and its callers (`Bake::paint` with `Bake::fade`, `render_frames` bare and shown) are gone, with the tests that pinned it; the light is no longer eased over the outer 8 px of a canvas. `Meta::screen` is no longer read by the engine.
- Stage 4, canvas = reach × fit (branch `feature/fitted-canvas`): `Meta::geometry` became `Meta::canvas: CanvasSpec`, either `Fixed(fn(&Opts) -> Geometry)` (`fixed!`, screen effects and fixtures) or `Reach(fn(&Opts) -> Extent, [f64; 2])` (`reach!(extent)` at the default fit `[1.0, 1.0]`, or `reach!(extent, fit: [w, h])`). The canvas is the effect's own unslacked reach with each side scaled by its axis' factor plus 8 px (`Extent::fitted`, `PAD`), rounded outward; `Extent::slack` and its 25 % / 16 px rule are gone. A move unions its children's canvases (each child's reach × its own fit + 8 px, a fixed child its box) swept over the cues, and sets its own fit to `[1.0, 1.0]`, so a child keeps its tuned fit inside the move. `pixelfx check` reports pixels outside the canvas as a warning with seed, side and px (also with `--extremes`), not a failure. The per-effect function is named `extent`, because `bounds::reach` (disc reach) is imported by most effect files.
- Stage 4, Godot gates (burst workers=2, storm, smoke; against c7cb968): resident VRAM is unchanged where every bake finishes (burst 133.3 to 134.4 MiB, storm 167.6 to 167.9 MiB at `open_bakes` 0). The lower smoke figures at frame 599 are not comparable: bakes were still running in both builds and the new build had finished fewer looks. The regression is time to resident: the last frame with an open bake moved from 230 to 607 (storm) and from about 735 to about 1100 (burst); `in_flight_bytes` peak (a 4-layer upper bound) rose from 1494 to 4377 MiB (storm), 1458 to 3942 (smoke), 477 to 1383 (burst); smoke `skipped_short` rose from 57-66 to 90-189. Cause: both routes upload and charge the full canvas per drawn layer (`baker.rs` `l.bytes.len()`, RD `Op::Update` of the whole frame, RS `texture(pixels.w, pixels.h, ..)`), not the drawn box. Default looks: sum of frame bytes uploaded 20.7 vs 8.2 GiB; 24 looks above the RS 2 MiB start cap per frame (largest `rocket-launcher` 6.16 MiB, `nuke` 5.96, `big-explosion` 4.84), none above the 8 MiB RD start / RS ceiling. At `small-explosion` `size=2.5` a frame is 13.5 MiB (962x923, 4 layers), above the 8 MiB ceiling, and uploads only through the "nothing admitted yet" exception. With an 8192 device texture limit `nuke`, `big-explosion` and `rocket-launcher` fail with `TooLarge` on the RD route (`canvas_grid` holds all frames in one texture); none fails at 16384. Open (owner): tighter fits on the largest looks, or upload and charge only the drawn rect per layer.
- Stage 4, drawn-rect frames (branch `feature/fitted-canvas`; design "Drawn-rect frames"): `Bake::drawn()` / `DrawnLayer` and `fx::layer_rgba_in` in core; `pixelfx_baker::LayerPixels { layer, rect, bytes }`; `Uploader::create_bytes` and `Plan::frame_bytes` removed (creating a set is a free op; `Baker::admit` keeps the progress exception for frames and pages only); the baker's `opaque_box` pass and `intersect` helper are gone; the post-paint hook sees the rect (`w`, `h` are the rect's). RD replaced the canvas-size scratch with per-layer `Op::Stage` (rect-sized texture made with its pixels) + `Copy` + `Free` (`Op::Update`, `Usage::Scratch` removed); RS makes rect-sized textures. Native bytes for the default looks (`Bake::rgba` whole-canvas layers vs `Bake::drawn` rects, release build, niced): `explosions/nuke` 482 MiB -> 99.8 MiB (4.8x), `moves/rocket-launcher` 364 -> 27.8 MiB (13.1x), `fire/torch` 17.4 -> 4.2 MiB (4.2x), `explosions/big-explosion` 437 -> 78.2 MiB, `explosions/small-explosion` 175 -> 18.9 MiB (total of the five 1476 -> 229 MiB, 6.4x). Worker cost per bake (step excluded): nuke 145 -> 37 ms, rocket-launcher 113 -> 10 ms, torch 3.3 -> 1.0 ms. The painter is untouched and measured the same before and after (clear + two layers at 512x512, HEAD 002d9e6 / now: `px` 41 / 44 ns, `disc r=6` 611 / 677 ns, `line` 404 / 406 ns, `rect 32x32` 25.9 / 25.9 us, `ring` 3.36 / 3.41 us, `glow r=24` 30.17 / 30.18 us); the 271 `step`s of nuke take 535 ms, rocket-launcher's 198 take 57 ms, torch's 60 take 15.5 ms. Not verified without Godot: RD stage create/free per frame, texture usage bits for create-with-data, RS rect textures, and the burst / storm / smoke gates.
- Stage 4, drawn-rect review follow-up (RevDrawnRect): RD `Op::Copy` has a `done` slot and `Set::copies` replaces the stage slots; `frame` and `page` mark the set binding, so a refused stage or a failed `texture_copy` (its `Error` is no longer dropped) fails the set in the same flush (separate: the next) and finished copies are forgotten; `Baker::admit` counts a frame that drew nothing as free (it no longer uses the progress exception); `TickReport::admitted_uploads`, `Stats::{uploads, batch_ms_total, most_uploads_in_a_tick}`, `FxStats::last_uploads` and the demo's CSV columns `last_uploads`, `uploads`, `batch_ms_total`, `ms_per_upload`, `most_uploads_in_a_tick` (plus the exit line `pixelfx-demo: uploads=… ms_per_upload=… most_uploads_in_a_tick=…`) let the idle-machine gate measure the cost per upload; the cap is unchanged. Tests close the review's survivors: asymmetric RD rect (M22, M29, M34), multi-row CPU pages with a gap (M17, M18, M21), multi-row hook re-cut (M16), a lit black Light pixel at a rect's edge (M10). M28, M31 and M33 need a real device.
