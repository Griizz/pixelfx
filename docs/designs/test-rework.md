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
- Coverage, by module: `painter` 62 tests (layer routing table over every primitive, pixel pictures of each shape, Bayer dither, `place`, clip, shade/sprite/text/mask, and fast paths swept against the closure path, 1,500 cases per shape); `fx` 59 (`Frame` and `on`, `clear_frame` and `mark`, `FxInstance::draw` passes and layer restore, `update`/`seek`/`stop`/`done`, 120 Hz sim steps, `resolve_options` and `Opts`, compositing, `clamp_u8`); `sim`/`particles`/`shapes` 63; `bake`/`render` 33; `color`/`math` 33 (11 of them were already in `math.rs`); `act`/`chain`/`rig`/`actor` 43. All run in under 0.1 s; `cargo test -p pixelfx` takes 2 s after the build.
- Workers mutation-checked the tests: breaking the fast paths, `Painter::on`, the restore in `Particles::draw`, spark and blaze layers, the hit order, cue offsets and the rig cache each fails a test.
- Left out on purpose, because they are content or would only pin today's numbers: exact rig pixels, weapon shapes, `posed_parts`, `Target`/`Dust`/ghost art, per-kind particle constants and colours, exact glow falloff values, easing interiors, noise values (pinned by `math_matches_node`). `Pass` in the painter is only stored, never read; it is tested where it is set (`FxInstance::draw`). `render_act` needs a real act and is covered through the act tests. `update` split into pieces is not promised to equal one call (Euler steps depend on dt). How `on_body` flattens an effect's layers onto the caller's layer is not stated in `EGM.md` and is not tested.

## Measurements

| What | Before | After |
|---|---|---|
| `cargo test --workspace` (debug) | over 1,105 s; `pixelfx-effects/tests/bake.rs` alone 646 s; the debug golden suite was stopped unfinished | unchanged by stage 1 except the new core tests (`cargo test -p pixelfx`: 2 s after the build) |
| `pixelfx check` (release, 16 threads, idle machine) | 212 s | unchanged by stage 1 |
| golden suite (release) | 577 s (brief) | |

## Open questions

- `lerp_pose` jumps, does not ease: a number that the target pose names but neither the start pose nor `STAND` sets (`hx`, `hy`, `sa`, …) takes the target's value at u = 0 (`None => out.set(k, vn)` in `lerp_pose`). `pose_at` shows it as a pop right after a key. Test `lerp_pose_grows_a_number_only_b_names_from_nothing` is `#[ignore]`d. Fixing it moves pixels of acts; the owner decides.
- `resolve_options` treats an array of plain numbers as a colour ramp (`is_ramp`). `iris` and `star-iris` default `"focus": [160, 100]`; a caller passing another length gets it resampled into hex strings. Harmless at the fixed length of 2.
- `SpriteOpts::tint` also paints characters missing from the palette; its doc says "every pixel in one color". `Painter::each` visits a box one pixel larger than its doc says on integer-aligned boxes. Doc fixes, no pixel change.

## Changes made during implementation
