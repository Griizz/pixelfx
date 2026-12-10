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
- Four reviewers mutation-checked stage 1 (reports of commit 3f9f7a8); the follow-up adds a test for every surviving mutant except these, left out: the disc colour memo slot forced to 0 (equivalent: only slower); `index` dropping a non-integer index (incidental JavaScript typed-array parity, not observable by a consumer); a looping chain cue ending when its effect is done (equivalent: a chain never stops a looping cue's instance, so `done` stays false); the actor drawn at alpha 0 (equivalent: the sprite draws nothing at alpha 0).
- Left out on purpose, because they are content or would only pin today's numbers: exact rig pixels, weapon shapes, `posed_parts`, `Target`/`Dust`/ghost art, per-kind particle constants, exact glow falloff values and easing interiors beyond one midpoint per family. `Pass` in the painter is only stored, never read; it is tested where it is set (`FxInstance::draw`). `update` split into pieces is not promised to equal one call (Euler steps depend on dt). How `on_body` flattens an effect's layers onto the caller's layer is not stated in `EGM.md` and is not tested; the carry of the effect's tint onto the posed body is.

### Stage 2: one source for layers

Decided by the owner (2026-12-10): option A1, a look's layers are the layers it drew on.

- Options weighed. A1: layers only from drawing; the plan allows all four, the Godot plugin reserves four canvas layers in its VRAM budget while a bake is open and creates a layer's canvas texture when a frame first draws on it. A2: as A1, but the budget is charged per texture as it is created; exact, but a bake can cross the budget mid-way and needs a policy for that. B: `meta.layers` kept as a hint generated by `pixelfx index`, not enforced, plus the lazy path for layers outside the hint; two mechanisms. A1 was chosen: one mechanism, smallest code.
- Cost of A1 for the Godot plugin: the budget over-reserves only while a bake is open, by 4/n for an effect drawing n layers (declared before the change: 107 effects 4 layers, 104 3 layers, 3 2 layers, 1 one layer, the rest the default 2). Real VRAM does not grow: unused layers get no canvas texture, and sheet packing already skipped empty layers. Readiness no longer probes the first listed layer; it asks whether the frame was sent.
- Removed: `Meta::layers`, `Meta::layers_fn`, `Meta::layers_for`, `Bake::layers`, `Bake::unlisted`, `BakeError::UnlistedLayer`, `Plan::layers`, the layer checks of `pixelfx check` and their 24 extra seeds, `draws_only_on_listed_layers` in `tests/invariants.rs`, `meta_lists_the_layers_drawn` in `tests/bake.rs`, the catalog's `layers` field. `Bake` yields per frame the layers holding pixels. The gallery and the Studio show a look's layers after its bake.
- `pixelfx check` keeps: the static rules (meta, `control_errors`, reserved option names, non-deterministic APIs, act rules), the default-render lint (draws nothing, spills, one-shot ends clean, loop seam, short palette holes, determinism), and "a control changes nothing at its min and max" as an error, from one bake per control look at the default seed. The load-dependent "slow: N ms a frame" note appears only with `pixelfx check --timing`.
- The Godot plugin's VRAM budget (`vram_budget_bytes`) counts only resident sheets (packed pages), so it is unchanged. While a bake is open, `Uploader::create_bytes` (charged to the adaptive upload cap when the canvas is made) and `Plan::frame_bytes × frames` (`Stats::in_flight_bytes`) now assume four layers and over-reserve by 4/n. On the RenderingDevice route a layer's canvas texture is created when a frame first draws on it; the RenderingServer route already created textures only for drawn layers. A frame's readiness asks every layer for its region: a layer the sent frame draws nothing on answers empty, so a blank frame is ready once sent.
- The Studio takes a look's layers from its last finished render: the runner sends the layers that held pixels with `Done`; until the first render ends the plane picker offers only Composite.

## Measurements

| What | Before | After |
|---|---|---|
| `cargo test --workspace` (debug) | over 1,105 s; `pixelfx-effects/tests/bake.rs` alone 646 s; the debug golden suite was stopped unfinished | unchanged by stage 1 except the new core tests (`cargo test -p pixelfx`: 2 s after the build) |
| `pixelfx check` (release, 16 threads) | 110 s (1 min 50 s, brief; same machine; a 212 s run of mine was under load) | 34 s after stage 2 (all 244 pass, 0 warnings; load average 8 during the run) |
| golden suite (release) | 577 s (brief) | 240 s after stage 1 (load-dependent; not a stage 1 change); 203 s after stage 2 |

## Open questions

- `lerp_pose` jumps instead of easing. A number that the target pose names but neither the start pose nor `STAND` sets takes the target's value at u = 0 (`None => out.set(k, vn)`), so `pose_at` pops for the whole first 12 fps step of the segment; the mirror case (a number only the start names) is held, then pops to its default at the next key. The keys that should ease and their rig defaults: `hx` 0, `hy` 0, `twist` 0, `sa` 0, `wl` 1, `wz` 1, `fzz` 2.4, `bzz` −2.4, `sb` π. `turn` (its unset value is computed by the rig) and `ghost` (a flag) must not ease from 0; a test pins that. Ignored tests: `lerp_pose_eases_a_number_only_b_names_from_the_rigs_default`, `lerp_pose_eases_a_number_only_a_names_back_to_the_rigs_default`. The correct fix changes 7 shipped acts (frames changed of total at 60 fps): holy/resurrection 32/308, moves/meteor-call 19/444, shadow/curse 29/242, spawn/disintegrate 14/236, spawn/respawn-beam 15/170, spawn/soul-rise 29/224, status/stunned 224/241; adding the mirror ease-back changes the same frames. A blanket `lerp(0, v, u)` fix would be wrong (it eases `turn` and `ghost`) and changes 21 acts. The owner decides.
- `resolve_options` treats an array of plain numbers as a colour ramp (`is_ramp`). `iris` and `star-iris` default `"focus": [160, 100]`; a caller passing another length gets it resampled into hex strings. Harmless at the fixed length of 2. Ignored test: `resolve_options_does_not_resample_numeric_arrays`.
- `Bake::frame_at` seeks the shared instance and leaves the step counter at 0, so a `step` after `frame_at` paints frame 0 at the sought time. The doc ("apart from `step`") does not say whether mixing them is allowed; either document it or make `frame_at` independent.
- `SpriteOpts::tint` also paints characters missing from the palette; its doc says "every pixel in one color". `Painter::each` visits a box one pixel larger than its doc says on integer-aligned boxes. Doc fixes, no pixel change.

## Changes made during implementation

- Stage 1: the testing worker per module ran in its own git worktree and branch, merged by cherry-pick; one commit per stage on `feature/test-rework` plus a review follow-up commit (b5db847).
- Stage 2: `layers.png` of `ice/snowflake-burst` and `moves/ice-lance-throw` lost an empty BACK row (both declared Back and never drew on it at the default seed); accepted by the owner. No pixel of a drawn layer moved: the full golden suite passes, and the Godot demo's `--placements` and `--storm` shots are byte-identical to the build of c7cb968.
- Stage 2: `tests/invariants.rs` fails on 6 plan and 8 geometry-edge looks (`arcane/spell-charge` with rings 8 and `status/haste` with after 6 panic on an index; `explosions/small-explosion` and `projectiles/bullet-tracer` draw on the canvas edge at some option values). The same 14 failures occur on c7cb968: they predate this work, and come from looks at option values no control allows (half and twice each default). Stage 3 decides what of that test stays.
- Stage 2, Studio places changed (developed concurrently in the main checkout): `runner_main.rs.tmpl` (`Done.layers` replaces `unlisted`, `Ready.layers` gone, `composite_layers` over `Layer::ALL`), `protocol.rs` (`Ready.layers` removed, `Done.layers`), `state.rs` (`Banner::Unlisted` removed, `PreviewState.layers`, plane fallback at `Done`, `runner_event`/`done` return an optional render request), `ui/info.rs`, `view.rs` (doc), `model.rs` (`EffectModel::layers` removed), `knobs.rs` and `ui/meta.rs` (`meta.layers` editing removed), `editor.rs` (test source), tests `runner.rs`, `common/mod.rs`, `identity.rs` (sample now the 10 named effects), `preview.rs`, `session.rs` (an error line moved from 34 to 33), fixtures `fx_draw.rs`, `fx_sim.rs`.
