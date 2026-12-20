# pixelfx Blueprint

## System Overview

pixelfx is a Cargo workspace (root `Cargo.toml`, edition 2021, version 0.3.1) of code-driven pixel-art effects. It began as a Rust port of a JavaScript library; its output no longer matches that library, while the maths stays the deterministic fdlibm ports. Four library crates, the Studio app, and the Godot demo crate (`pixelfx-demo`, `crates/pixelfx-godot/demo/rust`) as workspace members:

- **`pixelfx`** (root, `src/lib.rs`): the engine (`core`): frames and layers, the `Painter`, the effect runtime (`Effect`/`Meta`/`FxInstance`), sims, the rig and acts, rendering and per-layer baking (`Bake`). No effects, no I/O.
- **`pixelfx-effects`** (`crates/pixelfx-effects`, crate types `rlib` and `cdylib`): the 244 example effects and their registry (`fx`), the `pixelfx` CLI binary (`src/main.rs` → `src/cli`), the wasm32 gallery API (`src/wasm.rs`), and the tests. Games that bring their own effects can leave it out.
- **`pixelfx-baker`** (`crates/pixelfx-baker`): engine-free baking of effect looks into sprite sheets on worker threads: looks and cache keys, the sheet cache (pins, LRU under a VRAM budget, tombstones), the two-lane bake queue, the adaptive upload byte cap and the `Uploader` trait an engine implements. Depends only on `pixelfx`.
- **`pixelfx-godot`** (`crates/pixelfx-godot`): the Godot 4.7 integration: the game-facing `FxServer`, the RenderingDevice (Forward+, Mobile) and RenderingServer (Compatibility) uploaders, per-layer drawing into the game's canvas items, and actor shapes. It does not depend on `pixelfx-effects`; its `demo/` crate (`pixelfx-demo`) does.
- **`pixelfx-studio`** (`crates/pixelfx-studio`): the desktop app to build and test effects, of this repository or of a game's effects crate: it opens any effect file, builds it into a generated preview crate and runs it in a separate runner process, edits its controls, `Meta` and source with explicit saves and a session history, chats with an `omp` agent, and creates effects as an empty draft file that an agent turn fills (library effects are references only). Headless core plus a GPUI front end behind the `gui` feature; depends on `pixelfx` (and `pixelfx-effects` only in its tests).

```mermaid
flowchart LR
  main["crates/pixelfx-effects/src/main.rs"] --> cli["crates/pixelfx-effects/src/cli"]
  cli --> fx["crates/pixelfx-effects/src/fx (registry + 244 effects)"]
  cli --> core["pixelfx: src/core (engine)"]
  fx --> core
  wasm["crates/pixelfx-effects/src/wasm.rs (wasm32 only)"] --> fx
  wasm --> core
  app["gallery/app.js"] -->|wasm-bindgen| wasm
  baker["pixelfx-baker (sheets, cache, scheduler)"] --> core
  godot["pixelfx-godot (FxServer, uploaders)"] --> baker
  studio["pixelfx-studio (preview, editors, chat, new effect)"] --> core
  studio -->|"spawns: new / index, cargo build"| cli
  studio -->|"edits, history, target/studio"| fx
  cli -->|"build-gallery"| dist[("dist/gallery, dist/page")]
  cli -->|"render / act / sheets / compare / review"| out[("records/, sheets/")]
  cli -->|"index / new"| gen[("crates/pixelfx-effects/src/fx/index.rs, docs/CATALOG.md, README.md")]
```

## Subdirectories & System Boundaries

- src: [`./src/EGM.md`](./src/EGM.md). Crate wiring of both `lib.rs` files, `main.rs`, and the wasm32 `wasm-bindgen` API (`catalog`, `Live`, `sheet_frames`, `layer_frames`).
  - src/core: [`./src/core/EGM.md`](./src/core/EGM.md). The engine: frames with per-layer colour and light buffers, the `Painter` API and its fast paths, the effect runtime and `Meta` look fields, particle sims, the character rig and acts, RGBA rendering, sprite-sheet baking, and the fdlibm math and JSON.
- crates/pixelfx-effects/src/cli: [`./crates/pixelfx-effects/src/cli/EGM.md`](./crates/pixelfx-effects/src/cli/EGM.md). Subcommands of the `pixelfx` binary, with shared effect lookup, flag parsing, PNG encoding, and GIF/MP4 output.
- crates/pixelfx-effects/src/fx: [`./crates/pixelfx-effects/src/fx/EGM.md`](./crates/pixelfx-effects/src/fx/EGM.md). The generated registry (`all`, `get`, `CATEGORIES`) and 21 effect categories, each with its own contract.
- crates/pixelfx-baker: [`./crates/pixelfx-baker/EGM.md`](./crates/pixelfx-baker/EGM.md). Engine-free looks, cache (pins, LRU, VRAM budget, tombstones), worker threads and two-lane queue, adaptive upload byte cap, the `Uploader` trait, stats.
- crates/pixelfx-godot: [`./crates/pixelfx-godot/EGM.md`](./crates/pixelfx-godot/EGM.md). The game-facing `FxServer`, the RenderingDevice and RenderingServer uploaders, per-layer drawing into the game's target sets, actor shapes; game setup in its `README.md`, the measurement harness in `demo/`.
- crates/pixelfx-studio: [`./crates/pixelfx-studio/EGM.md`](./crates/pixelfx-studio/EGM.md). The Studio app: effect list and preview over a runner process, controls/Meta/source editors with compare-and-swap saves and a session history, the `omp` chat with host tools, the New effect flow, script mode.
- gallery: [`./gallery/EGM.md`](./gallery/EGM.md). Static browser front end that plays every effect through the WASM `Live` player.
- skills/pixelfx: [`./skills/pixelfx/SKILL.md`](./skills/pixelfx/SKILL.md). Claude Code skill for authoring new effects.
- docs: no contract. `AUTHORING.md`, `CATALOG.md` (generated by `pixelfx index`), `designs/`, `measurements/`, and README images.
- crates/pixelfx-effects/tests: no contract. `golden.rs` and `golden/<tool>__<category>__<effect>/` fixtures pin CLI text exactly and the pixels of a reference set of effects and one act.

## Global Invariants

- Output is deterministic. Core unit tests pin engine behaviour; the golden suite pins CLI text and exit codes exactly and the pixels of a reference set of effects exactly. `[src/core/math.rs:Rng]` is a seeded mulberry32 generator on an `Arc<AtomicU32>`: clones share state, as effects rely on. `[src/core/js.rs]` holds the fdlibm ports. `crates/pixelfx-effects/tests/golden.rs` compares CLI text, stdout, stderr and exit codes exactly, and decoded pixels exactly (`.pixels` files hold size and SHA-256). A change that moves a reference pixel fails them. `pixelfx review [--base <rev>]` compares every effect (union of the current tree and the base) with a git revision, at the default look and seed 7 (flat) plus layered default and act sheets, not option extremes; it exits 0 when it ran, 2 when cases failed, 1 when it could not run; it writes old/new/diff contact sheets: a deliberate change of look is reviewed there and accepted by committing it. `GOLDEN_BLESS=1` rewrites image goldens only, never text, stdout, stderr or exit codes; bless only the reference goldens the change touches.
- `[crates/pixelfx-effects/src/fx/index.rs:header]`: `index.rs`, `docs/CATALOG.md`, and the count and catalog sections of `README.md` are generated by `pixelfx index` (`[crates/pixelfx-effects/src/cli/index.rs:run]`). After adding or renaming an effect file, regenerate them. Do not edit them by hand.
- `[src/core/painter.rs:Layer]`: there are four layers, ordered Back, Base, Front, Light. Light is the separate additive buffer. An effect lists no layers: a look's layers are the layers it drew on, the ones a `Bake` yields per frame in that order (`[src/core/bake.rs:holds]`). A layer nothing drew on has no sheet.
- `[crates/pixelfx-effects/src/lib.rs:wasm]`: the browser API compiles only for `target_arch = "wasm32"`. `wasm-bindgen` is pinned to `=0.2.128` and is a dependency of `pixelfx-effects` only on wasm32. Its only other dependency is `miniz_oxide`; the `pixelfx` crate has none.
- `[crates/pixelfx-effects/src/cli/fxlib.rs:root]`: the CLI has one root, `$PIXELFX_ROOT` if non-empty, else the workspace root. Effects are found only if they are compiled into the binary (`[crates/pixelfx-effects/src/cli/fxlib.rs:load_effect]`).
- Lints: `cargo clippy --workspace -- -D warnings` is clean. Nothing in the authoring flow enforces it: the Studio preview builds a separate crate with plain `cargo build` (no clippy, no workspace lints), `pixelfx check` does not lint and CI runs no clippy. Effect authors (the skill, `[crates/pixelfx-studio/src/agent_prompt.md]` for the Studio chat) are told to run `cargo clippy -p pixelfx-effects --all-targets -- -D warnings` themselves. The workspace allows two clippy lints (`[workspace.lints.clippy]` in `Cargo.toml`, inherited by every crate with `[lints] workspace = true`): `neg_cmp_op_on_partial_ord`, because `!(a < b)` keeps the NaN behaviour the effects were written for, and `approx_constant`, because literal constants such as `3.14159` are part of effects' look and must stay as written.

## Global Side Effects

- Filesystem outputs are git-ignored (`.gitignore`: `records/`, `sheets/`, `dist/`, `target/`):
  - `records/<id>/…`: render, act, and compare outputs.
  - `sheets/…`: sprite sheets and `index.json`.
  - `dist/gallery` and `dist/page`: the built gallery.
  - `records/review/`: `pixelfx review` contact sheets (old | new | diff) and `index.html`; its builds and sandboxes live in `target/review/`.
- `pixelfx index` rewrites tracked files: `crates/pixelfx-effects/src/fx/index.rs`, `docs/CATALOG.md`, and `README.md`. `pixelfx new` writes `crates/pixelfx-effects/src/fx/<category>/<name>.rs` and rewrites only `fx/index.rs`.
- Studio (`pixelfx-studio`) writes the effect files it edits (on an explicit Save, a revert, or through the agent it hosts), and everything under `target/studio/` (preview crates, the shared build directory, session history, dock layout). It spawns `cargo`, the preview runner, `omp`, and `target/release/pixelfx` (`index`, run when a turn or a revert adds or removes an effect or `_lib.rs`, or fills or empties a draft), so such a change rewrites `fx/index.rs` and can rewrite `docs/CATALOG.md` and `README.md`. A failed or aborted creation turn can leave an empty draft file.
- External processes:
  - `ffmpeg` for GIF and MP4 output (`[crates/pixelfx-effects/src/cli/fxlib.rs:write_video]`, which returns `Ok(false)` when ffmpeg is missing).
  - `cargo` and the `wasm-bindgen` CLI for `pixelfx build-gallery` (`[crates/pixelfx-effects/src/cli/build_gallery.rs]`).
  - `git` and `cargo` for `pixelfx review`, which checks out a base revision as a detached worktree under `target/review/` and builds both CLIs (`[crates/pixelfx-effects/src/cli/review.rs:review]`).
- Network: `pixelfx serve` binds TCP (default port 8080) and serves the repo root (`[crates/pixelfx-effects/src/cli/serve.rs:run]`). The gallery page loads Google Fonts.
- CI (`.github/workflows/gallery.yml`): on push to `main`, it runs `cargo build --release -p pixelfx-effects`, `pixelfx check` and `pixelfx build-gallery`, and deploys `dist/gallery` to GitHub Pages. It does not run `cargo test` or clippy.

## System Verification

- Build: `cargo build --workspace --release` (the CLI alone: `cargo build --release -p pixelfx-effects`; a plain `cargo build --release` at the root builds only the `pixelfx` library)
- Run: `cargo test --workspace`
- Lint: `cargo clippy --workspace -- -D warnings`
- Studio: `cargo run --release -p pixelfx-studio --features gui` (window), `cargo test -p pixelfx-studio`, `cargo clippy -p pixelfx-studio --features gui --all-targets -- -D warnings`; plain `cargo build/test/clippy --workspace` does not build GPUI.
- Effect check: `cargo run --release -p pixelfx-effects -- check` (`--timing` adds a per-frame timing note; a category such as `check fire` is quick)
