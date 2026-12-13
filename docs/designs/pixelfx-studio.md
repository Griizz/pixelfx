# pixelfx Studio: A Native Desktop App for Building, Tuning and Testing Pixel Effects

*   **Author:** Grizz
*   **Status:** Draft, for review
*   **Date:** 2026-12-09

--------------------------------------------------------------------------------

## Overview

pixelfx Studio is a native desktop app in the pixelfx repository. It opens one pixel effect at a time, plays it, and lets the author change it in three ways: move the effect's authored controls (smoke density, ring count, blast radius, palette, grouped by building block), edit the Rust source directly, or ask a coding agent to change it. Every change shows up in the preview within about a second, and every change lands in the effect's `.rs` file in the working tree, where git sees it.

An effect stays what it is today: one Rust file under `crates/pixelfx-effects/src/fx/<category>/<name>.rs` that calls the painter and its building blocks, and reads its tunable parameters through `Opts`. Studio does not introduce a second effect format, a node graph or a scripting layer. It reads the file (with `syn`), shows the controls its `meta.controls` declares, and writes a changed value back into `meta.options` at the value's position.

The work adds one crate to the workspace:

- **`pixelfx-studio`** (`crates/pixelfx-studio`): the `pixelfx-studio` binary. A headless core (effect scan, source model, preview-crate generation, runner supervision, file history, an `omp` RPC client) and a GPUI front end on top of it.

Studio changes nothing in the engine (`pixelfx`), the effects, the CLI, the gallery, the baker or the Godot crates. It uses them as they are: the engine's `Bake` to render, the CLI's `new` to scaffold, `omp` (the coding agent the author already runs) for the chat.

## Glossary

*   **Studio**: the app described here. **Core**: its headless library part. **Front end**: the GPUI part (cargo feature `gui`, see Dependencies).
*   **Effect, `Meta`, `Opts`, `Bake`, layers, draw-only, sim**: as in `docs/designs/pixelfx-godot.md` and `src/core/EGM.md`. An effect is a `&'static Effect`; `Meta::options` is a JSON string of defaults; `Bake` steps or seeks an effect and yields each frame per layer (Back, Base, Front, Light); draw-only effects (`draw`, 112 files) are a pure function of time, sims (`create`, 132 files) paint frames in order.
*   **Registry build**: an effect compiled as part of `pixelfx-effects` (`fx/index.rs`), the way the CLI, the gallery and games see it.
*   **Preview crate**: a small generated Cargo crate under `target/studio/<category>/<name>/` that holds a copy of one effect file and builds into the runner.
*   **Runner**: the executable built from a preview crate. It renders the effect on request and answers over stdio. One runner process per open effect.
*   **Control**: one option shown to a person (`pixelfx::core::Control`, listed in `meta.controls`): its `meta.options` key, a label, the building block (group) it shapes, one line of help and its kind (`Num`, `Count`, `Flag`, `Color`, `Palette`, `Choice`). Studio reads the list from the source with `syn` and shows only these, grouped in declared order. An effect with no `meta.controls` shows its raw options and the hint "No controls yet: ask the agent to add them".
*   **Expert mode** (removed 2026-12-09): the per-literal tuning of every number and colour inside function bodies, through an instrumented build and a slot table. See Decision 9.
*   **Identity invariant**: the preview crate's copy of the effect at default options produces bit-identical frames to the registry build.
*   **Write-back**: writing a changed value into the `.rs` file at the byte span of the literal it came from, leaving all other bytes alone.
*   **Options, Meta, Controls**: the editor views. Options are the `meta.options` JSON values; Meta is `duration`, `fps`, `loop_`; Controls are the authored, grouped view over options (the Options view shows the raw values only for an effect without controls).
*   **`omp`**: the Oh My Pi coding agent CLI. **RPC mode**: `omp --mode rpc`, a newline-delimited JSON protocol over stdio (`omp://rpc.md`). **Host tool**: a tool Studio registers with `set_host_tools` and serves over the same stdio when the agent calls it. **Turn**: one prompt and everything the agent does until it yields.
*   **Snapshot**: a copy of the files an agent turn or a write-back may change, taken before it, kept under `target/studio/history/<session>/` for undo during the session only.

## The Problem

Making a good effect means tuning dozens of numbers and looking at the result each time. Today the loop is: edit the file, `cargo build --release -p pixelfx-effects` (the effects are compiled into the one binary, so any change rebuilds that crate), `pixelfx render <id>`, open `records/<id>/contact.png`. `--opts '{...}'` skips the rebuild for option values, but most of what shapes an effect is not an option: a glow radius of `24.0`, a ramp index, a timing constant. The browser gallery plays every effect live, but it is read-only: it shows the effect compiled into the page and cannot change code.

Agents make this worse and better. The `pixelfx` skill (`skills/pixelfx/SKILL.md`) already has the agent draft, render, look and refine, but it does so blind to what the author sees: the author watches contact sheets in a terminal and re-describes changes in words ("a bit lower, more orange"). Words are a poor way to say 0.35 instead of 0.5.

**The proposal:** one native window where the effect plays continuously, where the author's mouse and the agent's edits both go through the same file, and where a rebuild after a code edit costs well under a second. The file stays the single source of truth, so nothing the Studio does is lost when it closes, and everything it does is reviewable with `git diff`.

## Goals

1.  **Live tuning without a rebuild.** Dragging an option, a number inside the effect's code or a colour changes the preview within a frame or two of render time, with no compile step.
2.  **Fast rebuild for code edits.** Saving the source, or an agent edit, rebuilds the preview in about a second on the reference machine (measured basis: 0.67 s for a 498-line effect, Decisions and measured basis).
3.  **The file is the truth.** Every change ends as a minimal, formatting-preserving edit of the effect's `.rs` file in place. No sidecar state, no export step.
4.  **Same pixels as the registry.** Preview frames are produced by the engine's own `Bake` and are bit-identical to the registry build at default values. This is the core test (Verification).
5.  **An agent in the loop.** The author chats with `omp` inside the window. The agent can see the open effect's state and frames, change options and controls, open or create effects, and edit the file with its own tools. The Studio handles no credentials.
6.  **Failures stay contained.** An effect that panics, loops forever, overflows the stack or shows an error in the window, does not take the Studio down, and does not need a restart.
7.  **Safe to experiment.** Each agent turn and each write-back can be reverted.
8.  **Existing behaviour untouched.** Goldens, CLI output, the gallery, the baker and the Godot crates behave exactly as before (Non-Functional Requirements).

## Non-Goals

*   **A second effect format.** No graph editor, no DSL, no recording of edits as data. The Rust file is the format.
*   **Live editing of chained effects and category helpers in other effects' previews.** The 12 `moves/*` effects chain other effects through `crate::fx::<category>::<effect>`; the preview links those against the registry copy (Decision 3), so an edit to a chained effect shows only after it is rebuilt into `pixelfx-effects`.
*   **Tuning integers, strings, array indices and anything in `const`/`static`/`Meta`/patterns/macro arguments live.** Those edit through the source view and rebuild.
*   **Acted previews in v1.** 73 effects have an `act` (a character who winds up and strikes). `Bake` renders no actor, so v1 shows the bare effect (Open Question 3).
*   **Sprite-sheet export, GIF/MP4, contact sheets.** The CLI does these (`render`, `sheets`, `montage`); the agent and the author keep using it.
*   **Replacing `pixelfx check`.** A look's layers are the layers its render drew on, so there is no layer check to show; the CLI's option-sweep check stays in the CLI (Decision 5).
*   **A new CLI tool or MCP server for the agent.** The agent uses the existing CLI and its own tools, plus the host tools in Decision 5.
*   **Handling model credentials, logins or billing.** `omp` owns them.
*   **Creating categories.** Create works inside the existing categories (`CATEGORIES`); a new category needs `categories.rs` and a contract.
*   **Platforms other than Linux** are not tested or tuned. GPUI targets macOS and Windows too; nothing here promises them.
*   **Collaboration, cloud sync, plugin API.**

## Open Questions

Each is settled by the stage named, or by the author in review. Recommendations are given where there is one.

*   **Question 1 (author, review): where does the crate sit in the workspace?** Root `Cargo.toml` has `[workspace] members = [...]` and **no `default-members`**, and it is also a package (`pixelfx`). So a plain `cargo build` or `cargo test` at the root builds only `pixelfx` (`EGM.md`, System Verification says the same), while `cargo build --workspace`, `cargo test --workspace` and `cargo clippy --workspace -- -D warnings` build every member. A GPUI member therefore compiles under `--workspace` and needs Linux system libraries there (Dependencies). CI is not affected (`gallery.yml` builds `-p pixelfx-effects` only; EGM.md, Global Side Effects). Three options:
    *   **A. Plain member.** Simple. `--workspace` runs compile GPUI (hundreds of crates, minutes) and fail on a machine without the system libs.
    *   **B. Member with a `gui` feature, off by default** (GPUI crates are optional dependencies; the binary has `required-features = ["gui"]`). `--workspace` builds, tests and lints the headless core only; the app is `cargo run -p pixelfx-studio --features gui`, linted with `cargo clippy -p pixelfx-studio --features gui -- -D warnings`. Cost: `Cargo.lock` still lists GPUI's crates (Cargo resolves optional dependencies), so the shared lockfile grows by that set once.
    *   **C. Excluded from the workspace** (`exclude = ["crates/pixelfx-studio"]`, own `Cargo.lock`). The workspace lockfile and `--workspace` commands do not change at all. Cost: its headless tests do not run under `cargo test --workspace`, and it cannot inherit `[workspace.lints]` (it would repeat the two allowed lints).
    *   **Decided (2026-12-09): B.** The headless core is where the invariants live (identity, write-back round trip, runner containment) and runs with the rest of the workspace; the GUI does not impose its build on every `--workspace` run.
*   **Question 2: decided (2026-12-09).** Depend on `gpui-kit = "0.13"` with `features = ["tree-sitter-rust"]` (it pins `gpui-pre =0.3.16` and re-exports GPUI, `gpui-base`, `gpui-component` and the assets). Approved, with `syn`, `proc-macro2`, `serde`/`serde_json`, `notify` and `base64`. PNG encoding copies the `miniz_oxide` encoder approach; `png` is not added.
*   **Question 3: decided (2026-12-09).** Acted effects are not previewed in v1; the bare effect goes through `Bake` (Future Improvements).
*   **Question 4: obsolete (2026-12-09).** It asked whether the instrumented build keeps render speed; there is no instrumented build any more (Decision 9).
*   **Question 5: obsolete (2026-12-09).** It asked how many files instrument cleanly; per-literal tuning was removed (Decision 9).
*   **Question 6 (Stage 4): do host-tool results carry images?** `omp://rpc.md` shows only text content in `host_tool_result`; `prompt` accepts `images` (`{type:"image", mimeType, data}`). Whether a `host_tool_result` content array may hold an image block is not stated. Stage 4 tests it against the installed `omp`; if not, `studio_frames` returns PNG file paths the agent reads (omp's `read` decodes images).
    *   **Answer (2026-12-13, Stage 4b, observed on `omp` 19.6.0): yes.** A `host_tool_result` whose `content` is `[{"type":"text",…},{"type":"image","mimeType":"image/png","data":<base64>}]` is accepted: `tool_execution_end` and the `toolResult` message carry the image block and the model (`claude-opus-5-5`) described a 48x48 red/green/blue stripe picture correctly. `studio_frames` returns image blocks, one text caption plus one image per shot; no file paths are written.
*   **Question 7 (Stage 4): how does a missing login show in RPC?** The spec says a `login` command exists and that startup resume fails closed when models cannot be restored, but not what a first `prompt` returns without credentials. Stage 4 finds out against the installed `omp` (`get_available_models`, `get_login_providers`, a `prompt_result` with `status: "error"`); v1 only detects it and shows a hint.
    *   **Answer (2026-12-13, Stage 4b, observed on `omp` 19.6.0):** with no default model and no credentials `omp --mode rpc` exits with code 1 **before any `ready` frame** and writes nothing to stdout; stderr says `No default model selected. Use /login, set an API key environment variable, or select a local model with /model or --model.` (no `notice` frame). With a model chosen (`--model anthropic/claude-sonnet-4-5`) but no credentials, `ready` and `negotiate_protocol` work, `get_available_models` is `{models: []}`, `get_login_providers` rows have `authenticated: false`, and a `prompt` is acknowledged (`response success: true`), then answered by a second `response success: false` with the same `id` and `error: "No API key found for anthropic. …"`, then `prompt_result {agentInvoked: false, status: "error", error: {message, retryable: false}}`. Studio therefore reads the stderr tail when `omp` exits before `ready` (`RpcError::ExitedBeforeReady`), treats an empty `get_available_models` as no login, and shows one login hint plus the `prompt_result` error.
*   **Question 8 (Stage 2): GPUI image drawing and platform backends.** Whether GPUI at `gpui-pre 0.3.16` draws a CPU RGBA buffer pixel-exactly (nearest, no smoothing) is not confirmed from source. The plan uses CPU integer upscaling so GPU filtering cannot blur pixels; Stage 2's first spike confirms the element API. Also unconfirmed: which of Wayland and X11 the default `gpui-kit` features enable (`x11` is a named kit feature; the kit workspace enables `wayland` on `gpui-pre-platform`). The reference machine is Wayland.
    *   **Answer (2026-12-09, Stage 2, from `gpui-pre` 0.3.16 source in `~/.cargo/registry`):** the filter is **linear and fixed**: `gpui-pre-wgpu-0.3.16/src/wgpu_renderer.rs:1201-1204` creates the one `atlas_sampler` with `mag_filter` and `min_filter` `FilterMode::Linear`, bound at `:1672`, and the image fragment shader `fs_poly_sprite` samples it with `textureSample(t_sprite, s_sprite, ...)` (`shaders.wgsl:1449-1450`; `s_sprite` is declared at `:101`). There is no per-image or per-element nearest option (`img()` only has `ObjectFit`). Linear sampling reproduces the texels exactly when the quad covers the image 1:1 in device pixels, so the preview must make it so: `Window::paint_image` (`gpui-pre-0.3.16/src/window.rs:5857`) draws the sprite at `snap_bounds(visible_bounds)` (`:5897`, `fn snap_bounds` at `:3954-3964`), which rounds the element's logical bounds to whole device pixels with `window.scale_factor()`. Studio therefore upscales on the CPU by `device_zoom = round(zoom * scale_factor)` and sizes the element `buffer_px / scale_factor` logical px (`view::device_zoom`, `view::logical_size`), which snaps back to exactly the buffer's size. An element sized in logical pixels as `art_px * zoom` would resample at any non-integer scale. Not measured on screen: the claim is from the source; the author checks the running app by eye. Backends: the default `gpui-kit` features enable both Wayland (`gpui_platform` gets `wayland` from the kit) and X11 (`x11` is a default kit feature). Frames go in as a binary PNM (`ImageFormat::Pnm`): `RenderImage::new` needs `image::Frame`, which GPUI does not re-export, and adding `image` as a direct dependency was not approved.
*   **Question 9: decided (2026-12-09).** Undo is session-scoped: git holds the durable history. Snapshots are taken before each agent turn and Studio write-back, then pruned to the files that changed. They live only while the Studio runs, under `target/studio/history/<session>/`, and are deleted on exit. A leftover directory from a crashed session is removed at the next start. No count or age retention.

## Critical User Journeys (CUJs)

### CUJ 1: Open an existing effect and change it with its controls

*   **Given**: Studio is running in the repository root; the effect list shows all 244 effects from scanning `crates/pixelfx-effects/src/fx`.
*   **When**: The author opens `explosions/big-explosion` and moves the smoke density in the Controls panel (group Smoke).
*   **Then**:
    *   The first open builds the preview crate (seconds when `pixelfx` is already cached in `target/studio/target`; the first ever build compiles `pixelfx`), spawns the runner and shows the frames.
    *   Moving a control sends the new options to the runner and renders again; the preview updates without a build.
    *   Moving a control, swapping a palette or editing `Meta` changes a pending state, not the file. Nothing is written until the author saves (Ctrl+S or the Save button): the save writes every pending change (the moved options into `meta.options` at their spans, `Meta` edits at theirs, leaving all other bytes alone) in one compare-and-swap write after one snapshot, so `git diff` shows exactly those values. "Reset" and "Discard" drop pending edits and the preview shows the file's values again. An effect with unsaved changes shows a marker (window title, effect list, panels); opening another effect or closing the window asks Save / Discard / Cancel.
    *   Studio ignores the file-watcher event for its own write (content hash).
    *   A palette control lists the effect's own ramp and every `color::pal::ALL` ramp as swatches; choosing one swaps the whole ramp. An effect without controls shows its raw options and the hint "No controls yet: ask the agent to add them".

### CUJ 2: Step through the frames

*   **Given**: An effect is open and rendered.
*   **When**: The author pauses, steps ±1 frame, scrubs the timeline, sets 0.25× speed, switches to the Front layer and zooms 6×.
*   **Then**:
    *   The preview shows the frame at the playhead; zoom is an integer and uses nearest-neighbour scaling (Question 8).
    *   The layer view shows exactly the layers the render drew on (`Done.layers`, the union over the frames), and a layer empty in a frame is a transparent plane; composite is the engine's `composite_layers` over the chosen backdrop (`scene::BACKDROPS` plus none).
    *   Frame count is `max(1, round(duration * fps) + (loop ? 0 : 1))`, as in the gallery and `render::frame_count`.
    *   A seed re-roll renders again with the new `seed` option.
    *   Opening another effect resets the view to composite; the picker is filled when the first render finishes, and a view the new render did not draw on falls back to composite.

### CUJ 3: Ask the agent to redesign the effect

*   **Given**: `omp` is installed and logged in; the chat panel is connected; `fire/torch` is open.
*   **When**: The author types "make it a cold blue flame with sparks that rise slower" and sends.
*   **Then**:
    *   Studio takes a snapshot of the `fx` tree, sends the prompt with a one-line context header (open effect, frame, view), and streams the answer as Markdown. Tool calls show collapsed.
    *   The agent may call `studio_state`, change options with `studio_set`, look at its work with `studio_frames`, and edit `torch.rs` with its own edit tool.
    *   While the turn runs, the source and control editors are read-only (one writer at a time); the preview rebuilds after each file change, debounced, and the latest build wins.
    *   At turn end the snapshot is pruned to the files that changed. The chat offers "Revert this turn".

### CUJ 4: Create a new effect with the agent

*   **Given**: The author picks category `arcane` and name `frost-ring` and checks "loop".
*   **When**: The author confirms, then asks the agent to design it.
*   **Then**:
    *   Studio runs `pixelfx new arcane/frost-ring --loop`, which writes the scaffold and rewrites `fx/index.rs` (tracked; this is the CLI's existing behaviour; see the Stage 5 entry below). The preview crate builds from the file; the registry does not need a rebuild for that.
    *   The agent works as in CUJ 3. It can run `cargo build --release -p pixelfx-effects` and `pixelfx check arcane/frost-ring` itself with its shell tool, for the option-sweep check the Studio does not run.
    *   An existing id is refused with the CLI's message (`new` exits 1 on an existing file).

### CUJ 5: An effect panics or never returns

*   **Given**: An effect is open.
*   **When**: A source edit makes `draw` index out of bounds; another edit loops forever.
*   **Then**:
    *   A panic is caught in the runner (`catch_unwind`) and reported with its message and location mapped to the source file; the last good frames stay visible, greyed, with an error banner; the runner stays alive.
    *   A loop passes the render deadline; Studio kills the runner, shows "did not finish in N s", and spawns a fresh runner from the same binary on the next change. A crash (stack overflow, abort) shows as an exit status.
    *   Fixing the source and saving rebuilds and recovers. Studio itself never ran the effect code.

### CUJ 6: Revert an agent turn

*   **Given**: The agent changed `torch.rs` and `fire/_lib.rs` in the last turn and the author dislikes it.
*   **When**: The author clicks "Revert last agent turn".
*   **Then**:
    *   Studio shows the turn's diff (changed files only) for confirmation.
    *   It restores each changed file from the snapshot, but refuses (and says which file) when a file changed again after the turn ended, unless forced. Files the turn created are removed; if one was an effect file, Studio runs `pixelfx index` to regenerate the registry.
    *   The preview rebuilds. The revert is itself snapshotted.

### CUJ 7: The file changes under the Studio

*   **Given**: An effect is open with unsaved edits in the source view.
*   **When**: The author's editor, a `git checkout`, or an agent turn started elsewhere changes the file on disk.
*   **Then**: With a clean state (no pending edits, no source edits) Studio reloads and rebuilds. With pending edits it keeps them and shows "changed on disk" with Reload (drops the edits), Keep mine (the new file is the baseline; a save writes the edits over it) and Diff. A write-back never overwrites a changed file: it compares the file's hash with the last one Studio read, and on mismatch writes nothing, reads the file again and raises that banner.

### CUJ 8: `omp` is missing or not logged in

*   **Given**: `omp` is not on `PATH`, or has no credentials.
*   **Then**: The chat panel shows a hint (install `omp`; run `omp` in a terminal and `/login`) and stays disabled; everything else works.

### CUJ 9: Chats follow their effects

*   **Given**: `omp` is installed and logged in; `fire/torch` and `ice/frost` exist.
*   **When**: The author asks the agent to change `fire/torch`, then opens `ice/frost` while the agent works, then closes Studio and starts it again the next day.
*   **Then**:
    *   Each effect has its own chat. `ice/frost` shows an empty chat that can be used at once (no `omp` starts before its first message); `fire/torch`'s turn goes on, its editors are read-only, and `ice/frost`'s are not.
    *   In the effects list `fire/torch` shows a spinner while the agent works and an accent dot when it has finished (an error colour if the turn failed); a folded category shows the same on its header. Opening `fire/torch` shows the whole reply and clears the dot.
    *   The agent in `fire/torch` cannot change what the author sees: `studio_state` tells it where the author is, the other Studio tools are refused, its file edits still work. Its `omp` is closed once its turn has ended and starts again (resuming the session) with the next message.
    *   After the restart the author opens `fire/torch` and finds the conversation; the next message resumes it with its full context. A turn that was cut off by the quit shows as interrupted. A stored session that cannot be read says so and offers a new session. Sessions not used for 30 days are deleted.

## Technical Plan (Architecture)

### Crates and boundaries

```mermaid
flowchart LR
  ui["gui feature: GPUI front end"] --> core["core: scan, model, preview, supervisor, history, rpc, host tools"]
  core -->|"generates, cargo build"| prev[("target/studio/cat/name: preview crate")]
  prev --> runner["runner executable"]
  core <-->|"stdio: JSONL in, framed RGBA out"| runner
  runner --> engine["pixelfx: Bake, composite_layers, scene"]
  prev -.->|"only for chains"| fxcrate["pixelfx-effects (registry copy)"]
  core -->|"spawns: pixelfx new / index"| cli["pixelfx CLI"]
  core <-->|"stdio JSONL: omp --mode rpc"| omp["omp agent"]
  omp -->|"edits .rs with its own tools"| files[("crates/pixelfx-effects/src/fx/**")]
  core -->|"write-back, snapshots"| files
  watch["file watcher"] --> core
  files --> watch
```

Studio depends on `pixelfx` (path dependency, for `scene::BACKDROPS`, `Layer` names and shared types) and, as a dev-dependency only, on `pixelfx-effects` (the identity test needs the registry build). It does **not** link the effects at run time: the effect list comes from scanning source files, and effect metadata comes from parsing them, so effects that are not yet compiled into the registry open too.

### The effect model (`model.rs`)

`syn` parses an effect file (`syn::parse_file`, features `full`, `visit-mut`; `proc-macro2` with `span-locations` for line and column). From the parse, Studio builds:

*   **Meta fields:** `name`, `desc`, `tags`, `size`, `origin`, `duration`, `loop_`, `fps`, `bg`, with the span of each value, read from the `Meta { ... }` struct expression of `pub static EFFECT: Effect`. Ten effects build `Meta` through the `screen_meta!` macro of `transitions/_lib.rs`; the model reads the same named fields from the macro's token stream. Fields written as constants (`size: [W, H]` in `impact-frame.rs`, `[OX, OY]`) are shown, not live-editable: their literals live in `const` items.
*   **Options:** the `options:` raw string literal (all 244 files write `options: r##"…"##`, including through the macro). A small JSON scanner (Stage 1 item 4) records each value's byte span, because `serde_json` gives no spans and a re-serialised document would lose the file's formatting and key order (the engine's `Json` is insertion-ordered, `js.rs`).
*   **Controls:** the `controls:` field of `Meta` (a list of `Control { key, label, group, help, kind }` literals, struct form and `screen_meta!` form), read into Studio's own owned types (`controls.rs`: the engine's `Control` holds `&'static` data, the model holds parsed text). Entries it cannot read are dropped. A control is shown only if its `key` is a `meta.options` key of a matching JSON type (`Num`/`Count` a number, `Flag` a bool, `Color` a string, `Palette` an array, `Choice` a string); `seed` is never a control (the preview owns the seed).


Counts in the catalogue (regex counts over `crates/pixelfx-effects/src/fx`, 2026-12-09): 244 files with a `Meta` options literal. Controls are authored by a later pass over the catalogue; until then most effects show their raw options.

The UI groups controls by their `group`, in declared order, never as one flat list.

### The preview copy and the identity invariant (`rewrite.rs`)

The preview crate holds the effect file as written. Only references are rewritten (`super::lib_` → `crate::lib_`, `crate::fx::…` → `pixelfx_effects::fx::…`), each a same-line replacement, so a compiler diagnostic's line number is the line in the original file; Studio maps columns back through the edit list (`rewrite::Rewritten::to_original`). `rewrite.rs` also holds `apply_edits`, the end-to-start byte-span text edit that write-back uses.

**Identity invariant.** The copy at default options produces the same bits as the registry build. It is a plain compilation of the same source, so it should hold trivially; the core test (`tests/identity.rs`) renders a fixed sample of about 10 effects through the runner and through `Bake` from the registry and compares every layer plane byte for byte, at default options and at a non-default seed.

### Write-back (`edit.rs`)

`proc-macro2` spans give line and column (columns counted in characters); Studio converts them to byte offsets against the exact file text it parsed. Edits apply from the end of the file to the start so earlier spans stay valid. A number is written as the shortest round-trip decimal of the `f64` (a count as an integer), a colour keeps the file's form (with or without alpha). An option value replaces its JSON value span; a ramp is edited per element when its length is unchanged and replaced whole otherwise (a palette swap). Nothing else in the file changes: no `rustfmt`, no re-printing of the AST.

A write is compare-and-swap: it applies only if the file's current hash equals the hash of the text the model was parsed from. On success Studio stores the new hash in an "own writes" set; the file watcher ignores events whose content hash is in it. On mismatch Studio writes nothing and keeps the pending edits; the conflict banner asks Reload or Keep mine (CUJ 7). Writes happen only on an explicit Save, and a Save is one write with one snapshot for everything pending.

### Preview crate and runner (`preview.rs`, `runner_main.rs.tmpl`)

For each open effect, Studio generates `target/studio/<category>/<name>/`:

*   `Cargo.toml`: its own empty `[workspace]` table (otherwise Cargo finds the repository's workspace root above `target/` and rejects the crate; to be confirmed in Stage 1), a path dependency on `pixelfx`, `serde_json`, and a path dependency on `pixelfx-effects` **only when the effect or its `_lib.rs` references `crate::fx::…`** (12 `moves/*` effects and `transitions/_lib.rs`). Profile: `opt-level = 2`, dependencies at `opt-level = 3` (`[profile.dev.package."*"]`), `incremental = true`, `debug = false`. The repository `Cargo.lock` is copied in so versions stay pinned and the build can run `--offline`.
*   `src/effect.rs`: the effect source. `src/lib_.rs`: a copy of the category's `_lib.rs`. Rewrites on the copies: `super::lib_` → `crate::lib_`; `crate::fx::<cat>::<effect>` → `pixelfx_effects::fx::<cat>::<effect>`; in `transitions/_lib.rs`, `$crate::fx::transitions::lib_::` → `$crate::lib_::`. (`$crate::core::Meta` is already `::pixelfx::core::Meta`.) Each rewrite is a same-line string replacement.
*   `src/main.rs`: the runner, from `runner_main.rs.tmpl`. The framing code is shared with the Studio by `#[path]` to `crates/pixelfx-studio/src/protocol.rs`, which uses only `std` and `serde_json`.

All preview crates share `CARGO_TARGET_DIR=target/studio/target`, so `pixelfx` compiles once per profile. Each crate has its own package name (`studio-<category>-<name>`), so incremental state does not collide. The build is `cargo build --message-format=json` run as a child process; Studio parses compiler diagnostics for the banner and the source view (line numbers match the file, see above). A newer change kills an in-flight build and starts the next; Cargo releases its lock when the process dies.

**Runner protocol.** stdin: one JSON object per line. stdout: length-prefixed frames, `u32` little-endian length, `u8` kind, payload. stderr: free text, captured for the log.

*   Commands: `{"cmd":"opts","json":{…}}` (the user options, as `RenderOpts::options`), `{"cmd":"render","id":N,"fps":…,"seed":…,"bg":"dark|ground|sky|light|black|none","order":[…],"planes":["composite","back","base","front","light"],"margin":N}` (`margin` optional, 0: pixels added round the canvas, `RenderOpts.margin`), `{"cmd":"quit"}`.
*   Frames: kind 0 is a JSON event (`ready` with the effect's `Meta` summary and default frame count; `done` with the render id, elapsed ms, the layers that held pixels in any frame sent (`layers`) and the frame count, and for the fit box the effect's origin, the box round everything the frames sent drew (`drawn`, margin included) and, for an effect with a `reach!` canvas, its reach for this render's options before the fit (`reach`) and its fit (`fit`); `error` with the panic message and location). Kind 1 is a pixel plane: a header (render id, frame index, plane id, width, height) and `w*h*4` RGBA bytes.
*   Rendering: the runner builds a `Bake` (`Bake::new(&EFFECT, &RenderOpts{fps, seed, margin: None, options, ..})`), renders **all frames** on every `render`, and sends the requested planes. Draw-only effects use `Bake::frame_at(i)` in the order the Studio asks (the playhead frame first, then outward) so a drag updates what the author is looking at; sims use `Bake::step` sequentially, since frame `i` needs frames `0..i`. Frame count is `Bake::frames()`. Composite is `composite_layers(frame, out, Bg, show)` over `scene::backdrop(kind, w, h, ground_y)`; layer planes are `Bake::rgba()` (`layer_rgba`); a requested layer absent from `rgba()` in a frame is sent as a zeroed plane.
*   A reader thread parses stdin; a newer `opts` or `render` sets an atomic flag, and the render loop checks it between frames and restarts. So dragging a slider costs one frame's work per superseded render.
*   Containment: `catch_unwind` around each render (needs `panic = "unwind"`, the default for these profiles). The Studio-side supervisor owns the deadline: a render that does not finish within `render_timeout` (an assumed default of 10 s, a setting; not measured) gets the runner killed and respawned from the same executable. Not contained inside the process: stack overflow and allocation failure abort the runner; the supervisor sees the exit.
*   Which frames stay: the Studio keeps the previous render's planes visible until the new render delivers the frame at the playhead, so a drag does not flash.

**Why a process, not `dlopen`.** A cdylib rebuilds faster (0.38 s against 0.67 s, measured), but loading Rust code into the Studio shares its memory, has no Rust ABI guarantee across builds, hits `thread_local!` destructor problems on `dlclose` (`rig.rs` keeps `GRID_STATE` and the `posed` cache thread-local), and cannot contain an infinite loop or a stack overflow. 0.3 s is not worth that.

### Preview UI (front end)

*   **Controls** mirror the gallery's detail dialog (`gallery/app.js`, `openDetail`): play/pause, "again" (restart), speed (0.25×, 0.5×, 1×, plus 2× and 4×), backdrop buttons (`BACKDROPS` and `none`), view buttons (layered, each layer in `Done.layers`, one flat sheet), seed re-roll (an integer 1..9999 as in the gallery), and loop. Added: step ±1 frame, scrub timeline, integer zoom, per-layer toggle.
*   **Playback** is a pure state machine (`playback.rs`): given elapsed time, speed, loop and frame count it returns the frame index; one-shot effects hold the last frame and restart after the gallery's 0.45 s rest. Unit-tested as plain functions, no window.
*   **Drawing:** the plane is upscaled on the CPU by the integer zoom (nearest) into a buffer the size it is shown, and drawn 1:1, so GPU filtering cannot blur it. Whether GPUI draws a CPU RGBA buffer pixel-exactly is Question 8.
*   **Fit box:** the `Box` toggle (enabled for an effect whose canvas follows its reach, `reach!`; a `fixed!` canvas has none) draws the effect's canvas over the picture: a one pixel outline of the box of the fit being edited, a muted outline of the built box while they differ, and the picture outside the box dimmed. The preview then renders with a margin round the canvas, so what the effect draws outside its canvas shows (a canvas only clips; no pixel inside the box changes with the fit). The readout gives the fit, the box size and, in the warning colour, how far the drawing passes each side of the box, **for this look only** (the current seed and options, over the frames rendered): another seed or option can draw further. Dragging an edge sets the fit live (both sides of an axis move, factors to 0.01, 0 to 16); a side the reach does not extend to has no handle. The fit is a pending edit like every other: nothing is written until Save, which rewrites only the `canvas` field (`reach!(extent)` at the default fit, else `reach!(extent, fit: [w, h])`, the reach expression untouched) and rebuilds; `Reset fit` and Discard drop it. A fit that needs more margin than the picture has renders again when the pointer is released; the margin only grows while the effect stays open.
*   **Errors:** an error banner for build errors (diagnostics with a jump to the line), panics, timeouts, and crashes.

### Editor panel (front end)

*   **Controls:** the effect's `meta.controls` in groups. `Num` is a slider with a value field, `Count` an integer slider, `Flag` a switch, `Color` a colour picker, `Choice` a dropdown, `Palette` a swatch picker (the effect's own ramp, then every `color::pal::ALL` ramp). Each label shows its help text. A change goes to the runner as `opts` at once, with no rebuild, and is a pending edit: a changed control is marked and offers "Reset" (back to the file's value; the panel has "Reset all"). An effect without controls shows its raw options (number, switch, colour, ramp, text; `seed` has a re-roll, and is the preview's, never written) and the hint "No controls yet: ask the agent to add them".
*   **Meta:** `duration`, `fps`, `loop_` (these literals are in `Meta`; a field written as a constant is shown, not editable). An edit is pending and shown in the panel at once; it needs a rebuild, so the preview shows it after the save.
*   **Save bar:** Save (Ctrl+S, also in the Source toolbar), Discard and the unsaved marker at the top of the Controls and Meta panels. Save writes every pending change in one write and one history entry (the source view's text instead, when it has edits; a `Meta` edit pending beside source edits is refused until one is discarded). Discard drops every pending edit. Pending edits are never auto-written: not on slider release, Enter, focus loss or colour idle, and quitting leaves the file untouched.
*   **Source view:** a code editor with Rust highlighting; Save writes the file and rebuilds; build errors show inline.
*   **Concurrency:** one writer at a time: while an agent turn runs in the open effect, the control and source editors are read-only with a banner (another effect, whose chat has no turn, stays editable).

GPUI component names used, each read from source or docs.rs (0.13.0 unless noted):

| Need | Component | Source |
|---|---|---|
| App init | `gpui_component::init(cx)` | docs.rs `gpui_component` functions |
| Dock/panels | `gpui_component::dock::DockSkin`, `DockArea::new("id", Some(1), window, cx).with_renderer(DockSkin::new(cx))`; layout algebra and persistence in `gpui_base::dock` (`DockLayout`, `DockPlacement`, `PaneTree`, `Panel`, `register_panel`, `DockArea::dump`/`load`, `DockAreaState`) | docs.rs `gpui_component::dock`, `gpui_base::dock` |
| Resizable splits | `h_resizable`, `v_resizable`, `resizable_panel()` | docs.rs; used in `examples/editor` |
| Slider | `gpui_component::slider::Slider` (styled), `gpui_base::slider::{SliderState, SliderEvent, SliderValue}` | docs.rs |
| Colour picker | `gpui_component::color_picker::{ColorPicker, ColorSelect}`, `gpui_base::{ColorPickerState, ColorPickerEvent}` | docs.rs |
| Switch, select, button | `Switch`, `Select`, `Button` (`Button::new("ok").primary().label("…").on_click(…)`) | `gpui_base` struct list; README |
| Number box | `gpui_component::input::NumberInput`, `gpui_base::NumberInput` | docs.rs |
| Code editor | `gpui_base::input::{Editor, EditorState}`; `EditorState::new(window, cx).language("rust").line_number(true)`; `Editor::new(&state)`; `gpui_component::highlighter::Language::Rust` | `examples/editor/src/main.rs` at tag `v0.13.0` |
| Highlighting | cargo feature `tree-sitter-rust` (`tree-sitter` plus `tree-sitter-rust`; C code) | crates.io features |
| Range marks in the editor | `gpui_base::input::{RangeDecoration, RangeDecorationStyle, RangeDecorationCollection, Diagnostic, DiagnosticSeverity}` (**confirmed in 0.13.0**: byte ranges, `EditorState::create_range_decorations_collection`, `diagnostics_mut`; see the Stage 3 bullet) | `gpui-base-0.13.0/src/input/editor/{decorations,diagnostics}.rs`, used in `ui/source.rs` |
| Markdown | `gpui_component::text::markdown(source) -> TextView`; `gpui_base::TextViewState` | docs.rs `gpui_component::text` |
| Tabs | `gpui_base::{Tabs, Tab}`; module `gpui_component::tab` | docs.rs (module page lists no items) |
| Tree/list | `gpui_component::tree::{tree, Tree}`, `gpui_base::{TreeState, TreeItem, TreeEvent}`; `v_virtual_list`; module `list` | docs.rs |
| Command palette | `gpui_component::command::{Command, CommandItem, CommandState}` (**confirmed**, used since Stage 2) | `ui/app.rs` |
| Diff view | `gpui_component::diff::{Diff, DiffState, DiffFile}` (**confirmed in 0.13.0**: parses a unified patch; see the Stage 3 bullet) | `gpui-component-0.13.0/src/diff/`, used in `ui/history.rs` and `ui/source.rs` |
| Chat transcript | `gpui_component::message_scroller::{MessageScroller, MessageScrollerState}` (`MessageScroller::new(id, state, \|i, window, cx\| row)`; `state.new(count, cx)`, `.reset`, `.append`, `.remeasure_items(range, cx)`), rows drawn with plain `div`s (`Bubble` is not used), `gpui_component::text::TextView::markdown(id, text)` for assistant text, `input::{Textarea, TextareaState, InputEvent}` (`submit_on_enter`, `auto_grow`, `InputEvent::PressEnter { shift, secondary }`), `Switch`, `Select`/`SelectState<SearchableVec<String>>` (**confirmed in 0.13.0**) | `gpui-component-0.13.0/src/message_scroller`, used in `ui/chat.rs` |
| Other chat modules | `bubble`, `message`, `attachment`, `shimmer` | module names only; not used |
| Notifications, dialogs | modules `notification`, `dialog`, `popover`, `tooltip`, `status_bar`, `toolbar`, `progress`, `spinner` | module names only |

Anything marked "unconfirmed" is checked in the stage that first uses it and corrected in the "Changes made during implementation" section.

### Agent chat (`rpc/`, `host_tools.rs`, front end)

Studio spawns `omp --mode rpc --cwd <repo root> --append-system-prompt <text>` (flags from `omp --help`: `--mode` accepts `rpc`; `--cwd`; `--append-system-prompt` "append text or file contents"; `@file` arguments are rejected in RPC mode, so the prompt is passed as text; confirmed in Stage 4a and again in Stage 4b, where the model quoted it back). The system-prompt addition (`agent_prompt.md`, embedded) says what Studio is, points at `skills/pixelfx/SKILL.md`, names the host tools, and says edits go straight into the file. `omp` uses the user's own login and subscription; Studio stores and sends no secret.

**Client (a small hand-written module, `serde_json` only).** The crates.io `omp-rpc` 0.1.0 is an unrelated gRPC crate and the omp repo's `sdk/rust/omp-rpc` is not published, so Studio writes its own.

*   Startup: read the `ready` frame (`protocolVersion`, `supportedProtocolVersions`, `maxFrameBytes` 1 MiB, `maxReassembledFrameBytes` 64 MiB); if `2` is supported send `{"id":"protocol-1","type":"negotiate_protocol","protocolVersion":2}`. After it succeeds, oversized objects arrive as `rpc_chunk` frames (`chunkId`, `index`, `count`, `byteLength`, base64 `data`): validate the sequence, reject interleaving and overruns, enforce the 64 MiB limit, concatenate, decode strict UTF-8, parse as one object. Without v2 (older `omp`), work in v1 and show truncated results as such.
*   Correlation: every command carries an `id`; responses (`type:"response"`, `command`, `success`) match on `id`, never on order.
*   Events used: `agent_start`/`agent_end` (`yielded`), `message_start`/`message_update`/`message_end` (with `messageId`; text arrives in `assistantMessageEvent` deltas), `tool_execution_start`/`tool_execution_end`, `queue_update`, `notice`, `prompt_result` (`status`, `error`), `session_settled`. `set_event_filter` with `messageUpdates:"delta"` is an optional traffic cut; support is detected from the echoed `data.messageUpdates`.
*   Commands used: `prompt` (`message`, `images`), `abort`, `new_session`, `get_state`, `get_model_picker`/`get_available_models`, `set_model` (`provider`, `modelId`, `thinkingLevel`), `set_thinking_level`, `set_host_tools`.
*   Frames must be read continuously, including after stdin closes; Studio's reader runs on its own thread. On quit Studio closes stdin and waits for `omp` to drain and exit, then kills it after a timeout.
*   A missing binary (spawn error) or a version without protocol v2 disables or degrades the panel with a hint (CUJ 8).

**Host tools** are registered with `set_host_tools` (`name`, `label`, `description`, JSON-schema `parameters`; optional `hidden`, `loadMode`, `readsSkillUris`). Host tools default to `loadMode: "discoverable"`, so Studio sets `"essential"` to keep them in the agent's prompt. The agent calls arrive as `host_tool_call` (`id`, `toolCallId`, `toolName`, `arguments`); Studio answers `host_tool_result` (`id`, `result.content[]`, `isError`) and may stream `host_tool_update`; `host_tool_cancel` (`targetId`) aborts.

| Tool | Does |
|---|---|
| `studio_state` | The open effect id and path, frame, frame count, view, options (current and default), meta, controls (key, group, kind, value, default), build status |
| `studio_frames` | PNG images of chosen frames and layers (upscaled, nearest) as image blocks (Question 6: yes), each with a text caption. At most 12 pictures per call, 1024 px per side and 8 megapixels in all; a zoom over the limits is lowered and the text says so |
| `studio_set` | `{options, seed, reset, persist}`: set options live in the preview (pending, as the Controls do); `persist: true` writes them back as in CUJ 1 |
| `studio_open` | Switch Studio to the chat's own effect (when the author looks at another one; with one chat per effect a chat does not leave its effect, and asking for another id is refused). It does not create effects: the agent runs `pixelfx new <category>/<name> [--loop]` itself (CUJ 4) and the author opens the new effect and its chat from the list. It refuses while the open effect has unsaved edits |
| `studio_seek`, `studio_play` | Move the playhead (pauses), play/pause/speed/repeat |
| `studio_check` | Waits for the build and a render, reports build diagnostics, a panic, a timeout and the layers drawn. The CLI's option-sweep check is not repeated here, so the rule has one home |

The agent edits the `.rs` with its own tools; Studio watches the file, rebuilds and reloads. The user can also attach the current frame to a prompt (`prompt.images`, `{type:"image", mimeType:"image/png", data}` as in the spec's `abort_and_restore_queue` example). Chat UI: streaming Markdown, collapsed tool calls (one sentence of what is being done, written by a small model in a second `omp` process; the tool name, arguments and result when expanded), abort, a model picker over `get_model_picker`, new session. A message is refused while a turn runs (the text stays in the box) and while the open effect has unsaved source edits or a disk conflict (the agent would edit over them).

Studio prefixes each prompt with a compact context header (open effect, frame, view) so the agent does not have to call `studio_state` first.

**One chat per effect (`sessions.rs`, `store.rs`).** Each effect id has at most one current chat session. The Chat panel always shows the open effect's: transcript, turn state, model and the text typed in the box (kept per effect). An effect with no session has an empty, usable chat, and no `omp` is started for it until the first message is sent there. The turn lock and its banner, the turn snapshot and "Revert this turn", the refusal to send while a turn runs, and the refusals of create and open while "the agent is working" all concern the effect whose session is running; opening another effect during a turn is allowed (unless the open effect has unsaved edits, as before).

*   **Processes.** A turn goes on when the author opens another effect, so several `omp` processes can be live. The open effect's process stays; a background effect's is closed gracefully (stdin closed, up to a grace period, then killed) once its turn has ended, and its session stays stored and resumes with the next message. On quit every process is closed gracefully (a running turn is aborted). The describer of the tool rows stays one process for all sessions; its sentences are stored with the session (last 400) and shown again on reopening, so opening an effect fires no describe request.
*   **Background host calls.** A call from a session whose effect is not the shown one is decided on the UI thread (`host_bridge::refuse`) before anything else: `studio_state` answers with a note naming the session's effect and file and where the author is; `studio_frames`, `studio_set`, `studio_open`, `studio_seek`, `studio_play` and `studio_check` are refused ("not shown in Studio right now; your file edits still work"); `effect ids` (the list the agent may ask for) is answered. The shown effect's own session is served as before, except that it cannot open another effect. A background session therefore never changes what the author sees. The context header and the system prompt name the session's effect, not the one open when a message is sent.
*   **New session** starts a fresh session for the open effect only (refused while its turn runs): its `omp` is let go, the transcript clears with a note, the index entry goes, and the next message mints a new session id. The old session's file stays until retention removes it.
*   **Unseen results.** When a turn ends while its effect is not open, the effect gets an "unseen" flag (in the index, so it survives a restart); opening the effect clears it.

**Storing and resuming (spike on `omp` 19.6.0, 2026-12-13, one live prompt).** `omp --mode rpc --session-dir <dir> --session-id <uuid>` creates `<dir>/<ISO time>_<uuid>.jsonl` (and a sibling directory with the session's advisor file) on the first message, and the same flags on the next launch resume that file: `get_state` returned the same `sessionId` and `messageCount` 3 (a `custom` message with the eager-task prelude, the user message, the assistant message), and the model answered from the earlier context. The file starts with `{"type":"title",…}` and `{"type":"session","version":3,"id","cwd"}`, then one `{"type":"message","id","parentId","message":{…}}` entry per message (`role` `user` with `content` blocks and `attribution`, `assistant` with `text`/`toolCall` blocks, `stopReason` `stop`/`toolUse`/`error`/`aborted` and `errorMessage`, `toolResult` with `toolCallId` and `isError`) interleaved with `model_change`, `custom` and `custom_message` entries. RPC also has `get_messages`, `open_session {sessionDir, sessionId}`, `switch_session` and `new_session`, and the `--continue`/`--resume` flags (which fail closed, exit code 1, when the saved model cannot be restored). Studio uses the flags with an id it mints (`--session-id`), because that creates and resumes with one launch line and needs no extra command, and it reads the transcript to show on opening **from the session file itself** instead of `get_messages`: opening an effect must not start a process. The price is that Studio depends on the file's shape; entries it does not know are skipped, and a file whose header is missing or has another id is reported as unreadable (the panel says so and offers a new session). Killed Studio (observed on 19.6.0, `kill -9` of Studio while the agent's `bash` tool ran `sleep 120`): the chat `omp`, the describer `omp` and the preview runner were all gone within a second without being signalled, because `omp` exits when its stdin closes. It first wrote a `session_exit` entry (`reason` `dispose`) listing the pending tool call, so the file ends in a tool call with no result. Studio's next start showed the stored transcript with the tool row as an error and an "interrupted" note, and the next message resumed that file and was answered normally; no pid tracking or parent-death signal is needed. Not tried: a session whose model cannot be restored (Studio would show `omp`'s refusal as its "not connected" banner with a reconnect button; "New session" is the way out).

Storage. The index is `<data>/<repo key>/index.json`, the sessions are in `<data>/<repo key>/sessions/`; `<data>` is `$PIXELFX_STUDIO_DATA`, else `$XDG_DATA_HOME/pixelfx-studio`, else `~/.local/share/pixelfx-studio`, and the repo key is `<directory name>-<hash of the canonical path>`. It is not under `target/`, so `cargo clean` keeps the chats. The index holds, per effect id: the session id, last-used time, model, outcome of the last turn, the unseen flag, a `running` flag (set when a turn starts and cleared when it ends, so a session found `running` at the next start was cut off and shows an "interrupted" note), and the describer's sentences. It is written atomically (temp file, rename) and a broken one is renamed `index.json.broken` with a notice. Retention: at start, records not used for 30 days (`store::RETENTION_DAYS`) are deleted with their files, and so are files in `sessions/` older than that that no record names (a replaced session). An effect that no longer exists keeps its session until retention removes it and is simply not shown.

### Edit ownership, history and concurrency (`history.rs`, `watch.rs`)

Four writers can touch an effect file: the Studio's write-back, the Studio's source view, the agent, and the author's own editor or git. The rules:

*   **Disk is the truth.** The file on disk, not a buffer or a pending edit, is what the preview builds. Pending edits and the source view's buffer reach the file only on an explicit Save.
*   **One Studio writer at a time.** Write-back, source save and agent turns are mutually exclusive in the Studio (CUJ 3, 7).
*   **Watcher.** One watcher on `crates/pixelfx-effects/src/fx` (the `notify` crate, inotify on Linux) feeds a debounce (about 150 ms after the last event). Events whose content hash matches an own write are dropped.
*   **Snapshots.** Before an agent turn Studio copies the `fx` tree (3.7 MB, 266 files), plus `docs/CATALOG.md` and `README.md` (which `pixelfx index`/`new` rewrite), to `target/studio/history/<session>/<n>/`. At turn end it hashes both sides and deletes the unchanged files, keeping only what the turn changed or created (created files recorded by name). Before each write-back or source save, the one file is snapshotted the same way (cheap). The session directory is deleted on exit; at startup any other session directory is removed (left by a crash). Git is the durable history.
*   **Revert** restores the kept files, removes created files, and runs `pixelfx index` if an effect file was created or removed. It refuses a file whose hash differs from the turn's end hash (someone edited it after) unless forced. The revert is snapshotted, so it can be reverted.
*   Per-effect undo is this list; the Studio never calls `git`.

### Open and create (`scan.rs`, `create.rs`)

The effect list comes from scanning `crates/pixelfx-effects/src/fx` with the CLI's rules (`fxlib::all_ids_in`: category directories and `.rs` files; names starting with `_` are helpers, not effects; byte order of UTF-16 code units). `cli` is not public (`pixelfx_effects::cli` does not exist; the CLI lives under the binary), so Studio re-implements the 20-line walk and a test asserts its ids equal `pixelfx_effects::fx::all()`'s (244). Name, description, tags and layers come from parsing each file.

The Effects panel is a scrolling list (with a scrollbar) under a search box. Each category is a header band (chevron, upper-case semibold name, count at the right) that folds on a click; effect rows are indented under it. Folds are kept in `target/studio/effects-list.json` like the layout; a search shows every match whatever the folds; opening an effect from elsewhere (palette, agent, create) unfolds its category and scrolls it into view. A row shows its chat at the right: a spinner while a turn runs, an accent dot for an unseen result (the error colour when the turn ended in an error), a muted bot icon for a stored session, nothing without one, each with a tooltip; a folded header shows a spinner when any chat below it runs, else a dot when any result is unseen. The rows, folds and marks are `effects_list.rs` and `sessions::Symbol` (window-free, tested); `ui/effects.rs` only draws them. The kit's `Command` list is no longer used here (it has no folding or scroll target); the command palette still uses it, so the list has no arrow-key navigation, and Enter in the search box opens the first match.

Create runs the CLI: `pixelfx new <category>/<name> [--loop]`. It writes the scaffold and rewrites `fx/index.rs` (tracked; `EGM.md` Global Side Effects). The CLI binary is `target/release/pixelfx`; when it is missing or older than the `pixelfx-effects` sources, Studio offers `cargo build --release -p pixelfx-effects`. Category choices are the existing categories; the name follows the CLI's rule (`new::valid`, mirrored in `create::valid_part`).

### Workspace placement (see Question 1)

Root `Cargo.toml` has no `default-members`. The recommended option B adds `crates/pixelfx-studio` to `members`, keeps default behaviour of plain `cargo build` (root package only), and puts GPUI behind the `gui` feature. `cargo build --workspace`, `cargo test --workspace` and `cargo clippy --workspace -- -D warnings` then cover the headless core; the lint rules apply through `[lints] workspace = true`. CI (`.github/workflows/gallery.yml`) is unchanged and does not build the Studio.

## Decisions and measured basis

The decisions below were settled with the author before this design.

1.  **Front end: GPUI with `gpui-component`.** One native binary, `pixelfx-studio`, in `crates/pixelfx-studio`. GPUI is Zed's UI framework (herdr-app uses it too). `gpui-component` 0.13.0 (crates.io; default feature `gpui-pre`) is a layer of GPUI Kit; the kit's crate list is `gpui-kit` → `gpui-base` (unstyled behaviour) and `gpui-component` (styled). **Which GPUI:** `gpui-component` 0.13.0 depends on `gpui-pre =0.3.16` (renamed `gpui` in its manifest), **not** on upstream `gpui` 0.2.2 from crates.io. The `gpui-pre-*` crates are snapshots of Zed's GPUI published by the kit's authors with Zed's licence intact (README); the kit pins every snapshot crate to an exact version and bumps them together in its releases (`CONTRIBUTING.md`: "pins the `gpui-pre` crates to an exact version"). We must therefore use the kit's pinned set and cannot mix in upstream `gpui` 0.2.2 types. Rejected: egui (plainer, weaker Markdown and code view), a local web app (a second language and a wasm rebuild per change), Tauri (system WebKitGTK, JS UI), Slint and iced.
2.  **Editor model: authored controls over the effect's options.** `syn` with span locations. `meta.controls` (read from the source) shows the effect's options as grouped, labelled controls through `Opts`; Meta edits rebuild; write-back by byte span; own writes ignored by content hash; an editable Rust source view. Invariant: the preview copy at default options is bit-identical to the registry build; it is the core test. (Replaced the source-literal tuning of the first draft: Decision 9.)
3.  **Preview pipeline: a generated crate per effect, built into an executable runner, talked to over stdio.** Shared `CARGO_TARGET_DIR` (`target/studio/target`); copy of the effect and its category `_lib.rs` (`super::lib_` → `crate::lib_`); `crate::fx::…` rewritten to `pixelfx_effects::fx::…` through a path dependency (edits to a chained effect are not live, recorded in Non-Goals); profile opt-level 2, dependencies opt-level 3, incremental, no debug info. Rebuilds the whole effect on every change: draw-only through `Bake::frame_at`, sims sequentially.
    *   **Measured basis (2026-12-09, reference machine, probe by the author):** one effect (`explosions/big-explosion.rs`, 498 lines, plus `explosions/_lib.rs`) rebuilt after a literal edit in **0.38 s as a cdylib** and **0.67 s as an executable**. The cold build of the probe took seconds because `pixelfx` was already compiled in the shared target dir. The probe crate is not in the repository; Stage 1 item 8 repeats the measurement, commits the script and report under `docs/measurements/`, and the numbers here are only as good as that repeat. Not measured: a cold first-ever build including `pixelfx`, a build that adds the `pixelfx-effects` dependency (chains), render time of the instrumented effect, and rebuilds of the other 243 effects.
    *   A process gives crash and loop isolation (a timeout kills it), avoids the Rust-ABI and `thread_local!`/`dlclose` problems, and needs no unload.
4.  **Preview UI:** play/pause, step ±1, scrub, speed, loop, integer zoom with nearest filtering, backdrop via `scene::backdrop`, seed re-roll, composite / per-layer / flat views, mirroring the gallery's detail dialog.
5.  **Agent chat: `omp` over RPC.** `omp --mode rpc` as a child with cwd at the repo root; own small RPC client; protocol v2 with `rpc_chunk` reassembly; host tools `studio_state`, `studio_frames`, `studio_set`, `studio_open`, `studio_seek`/`studio_play`, `studio_check`; the agent edits with its own tools; **no new CLI tool** (the existing `pixelfx render/check/new/index` stay available to it); context via `--append-system-prompt` pointing at `skills/pixelfx/SKILL.md`. A missing `omp` disables the panel with a hint.
6.  **Edits land in place;** the author reviews with git. Session-scoped undo: a snapshot before each agent turn and before each write-back, under `target/studio/history/<session>/`, deleted on exit, with "revert last agent turn".
7.  **Open/create:** scan `crates/pixelfx-effects/src/fx` by the CLI's rules, so uncompiled effects open; create shells out to `pixelfx new <cat>/<name> [--loop]`, built with `cargo build --release -p pixelfx-effects`.
8.  **Crate placement:** `crates/pixelfx-studio` is a workspace member. Root `Cargo.toml` has no `default-members`; the consequence and a recommendation are in Open Question 1.
9.  **Authored controls replace per-literal tuning; expert mode is removed (2026-12-09).** An effect's `meta.options` become its tunable parameters, described by `Meta.controls` (`pixelfx::core::Control`: key, label, group, help, kind). Studio shows only these controls, grouped by building block. The per-literal knobs (every float and colour literal in a function body, the Outline, the instrumented build and its slot table) were too abstract to understand, so they are deleted, not hidden. A later pass refactors the catalogue so effects read their parameters as options; until then an effect without controls shows its raw options and the hint "No controls yet: ask the agent to add them".

Further decisions made while drafting (for the author to confirm in review):

*   **Whole-tree snapshot, pruned.** Snapshots copy the 3.7 MB `fx` tree before an agent turn and keep only changed files, so an agent that edits `_lib.rs` or creates an effect is covered without knowing in advance which files it will touch.
*   **`studio_check` is the layer check only.** The option sweep stays in `pixelfx check` so the rule has one home.
*   **Host tools are `essential`.** Otherwise `omp` treats them as discoverable and may not list them.
*   **Frames cross a pipe as RGBA.** A 320×180 frame is 230 KB; a 30-frame effect is about 7 MB per render, well within a pipe's throughput. Very large canvases (a geometry effect at a large radius) are asked for a plane and frame range at a time.

## Changes made during implementation

Where the code departs from the text above, the code and this list are authoritative.

*   **2026-12-09, controls replace expert mode (Decision 9)**: removed `src/tune.rs` (instrumentation, slot table, tunables), `src/ui/outline.rs`, `tests/census.rs`, `tests/measure.rs`; the model no longer collects tunables, outline calls or `parse_with_lib`; the runner has no `tune` command and its `ready` event no `slots`; the supervisor has no `tune`; `Update::Built` has no `tuning_unavailable`; `preview::Mode`, the instrumented fallback and `GenError` are gone (a file that does not compile is a build result with diagnostics); the editor has no live-slot state or `COLOR_QUIET` colour commit; the script has no `tune`, `drag` or `release`. The Stage 1 entries below on instrumentation, census, fallback and the tune protocol, and the Stage 3 entries on live values and the outline, are superseded; `docs/measurements/2026-12-09/studio-census.md` and `studio-rebuild.md` describe the deleted instrumented build and are historical.
*   **2026-12-09, controls (code)**: `rewrite.rs` is what remained of `tune.rs` (`TextEdit`, `apply_edits`, same-line reference rewrites with offset mapping `rewrite()`/`to_original`). `controls.rs` holds Studio's owned `ControlDef`/`ControlKind` (the engine's `Control` is `&'static`), `groups` (declared order, `General` for an empty group), `fit` (clamp and snap to the control's kind), `usable` (drops controls whose option is missing or of another JSON type, and `seed`), and the palette helpers (`palette_choices`: the file's own ramp then every `pal::ALL` ramp). `model.rs` reads `controls:` with `syn` (struct and `screen_meta!` forms; unknown entries dropped). The editor offers `controls()`, `set_control`, `set_palette` (a ramp of another length is fine: `resolve_options` resamples it), `changed_options`, `reset_option`, `reset_options` and `set_options_default` (one write and one history entry for any number of keys; a palette swap writes the whole array). `knobs.rs` keeps the options and `Meta` rows. The script gained `control`, `palette`, `defaults`, `reset` and `reset-all`.
*   **2026-12-09, controls (UI)**: `ui/fx_controls.rs` is the Controls panel and replaces `ui/options.rs` and `ui/outline.rs`; the Source panel no longer marks an outline selection. `LAYOUT_VERSION` is 3. Right dock: Effect, Controls (active), Meta, 380 px.

*   **2026-12-09, Stage 4a (`rpc/`)**: the client lives in `rpc/{mod,frame,client,types}.rs` and is blocking (std threads and channels). `Client::spawn` returns `(Client, Receiver<Event>)`; it waits for `ready`, negotiates v2 when `supportedProtocolVersions` contains 2 (a refused negotiation or a v1-only server stays in v1), and a missing binary is `RpcError::Spawn` (`is_missing_binary()`). `Client` is `Clone`; the last clone dropped kills the process, `close(grace)` is the graceful path (close stdin, keep reading, kill after `grace`).
*   **2026-12-09, Stage 4a**: `rpc_chunk` framing deviates in one place: a violation (interleaved, interrupted, out-of-order, wrong `byteLength`, over 64 MiB, bad base64 or UTF-8) drops the open sequence and the offending frame, and is reported as `Event::FrameError`; reading continues. A regular frame that interrupts a sequence is dropped with it (a conforming server never does this).
*   **2026-12-09, Stage 4a**: host tool calls carry a `CancelToken` (`HostToolCall::cancel_token()`): the reader sets it when `host_tool_cancel` names the call, before delivering the event, so a handler thread can poll it. A late `host_tool_result` for a cancelled call is not suppressed.
*   **2026-12-09, Stage 4a**: the integration test target `tests/rpc_client.rs` has `harness = false` (a `[[test]]` section in `Cargo.toml`): libtest prints `running N tests` to stdout, which is the fake `omp`'s protocol channel when the test binary re-executes itself. A small runner in the file provides the filters (`<substring>`, `--exact`, `--ignored` for the live smoke test); the fake's JSON script format is documented in its header.
*   **2026-12-09, Stage 4a, observed on `omp` 19.4.9**: `omp --mode rpc --append-system-prompt "<text>"` takes the text itself (the marker showed up in `get_state.systemPrompt`); `ready` arrives within 0.2 s; `negotiate_protocol`, `set_host_tools` (`loadMode: "essential"`), `get_model_picker`, `get_available_models` and `get_state` need no login or model call; a failed command (`Unknown command`, `Model not found`) is `success: false` with `error`; closing stdin exits with code 0 after draining. `get_model_picker` rows carry `provider`, `id`, `name`, `roles[{role,label,auto?}]`, `thinking[]`, `thinkingLevel`, `current`; `get_available_models` is `{models:[…]}`.
*   **2026-12-13, Stage 4b (core, tested without a window)**: `host_tools.rs` (the seven tool definitions, `handle` over the `StudioState` trait, `Snapshot` with `context_header()`, `Limits`), `host_bridge.rs` (`snapshot`, `apply_set`, `CaptureQueue`, `Bridge`), `chat.rs` (`ChatState`, the window-free transcript and turn state machine, and `Chat`, the driver: connect, send, abort, new session, set model, close), `turn.rs` (`TurnTracker`) and `agent_prompt.md`; the UI is `ui/chat.rs` only. `Bridge` implements `StudioState` for the handler threads: a call is an `Envelope` on a channel that `Studio::tick` drains on the UI thread (the editor and the preview state never leave it) and answers within 10 s; a `studio_frames` capture is answered later, when the runner has sent the frames. No dependency was added.
*   **2026-12-13, Stage 4b (frames for the agent)**: `studio_frames` renders through the preview's runner with render ids from 2^31 up (`host_bridge::is_capture_id`), so the preview state ignores their planes and their end and both share one runner; one capture runs at a time, and one the author's own render supersedes is asked again up to three times. The tool waits for a pending build first (up to 180 s) and a capture has 60 s; both stop when `omp` cancels the call. A zoom over the limits is lowered, and the text says so (`MAX_IMAGES` 12, `MAX_SIDE` 1024, `MAX_PIXELS` 8 million, the default zoom aims at about 384 px on the longer side, at most 8x).
*   **2026-12-13, Stage 4b (the agent and the turn lock)**: a chat turn locks the editor with `turn::LOCK_REASON`; the author's editors are read-only with the lock's banner. `Editor::as_agent` lets the agent's own operations (`studio_set`, including `persist`, and `studio_open`) through that lock and puts it back, so there is no second flag. `Editor::discard` is refused while locked, as `revert` already was. `Editor::disk_ahead` says a file was written by someone else and not yet read (`reload_pending` in `studio_state` and `studio_check`). A message is refused when the source buffer has unsaved edits or the file is in conflict (the agent would edit over them); `studio_open` of another effect is refused while the open one has unsaved edits; the hint says what to do.
*   **2026-12-13, Stage 4b (turn history and revert)**: `TurnTracker::begin` locks the editor and takes the tree snapshot (`history.begin("Agent: <first line, 60 chars>", Scope::tree())`) when the message is sent; `end` finishes the entry (changed files only) and unlocks. A turn `omp` starts by itself is tracked from the moment Studio sees it (`Studio::sync_turn`), so its snapshot is taken then. Over the transcript the chat shows "Revert this turn" for the last turn's entry, and "Revert anyway" when `history.status` is `EditedSince`. **Deviation from CUJ 6:** the confirmation diff is not repeated in the chat; the entry and its diff are in the History panel.
*   **2026-12-13, Stage 4b (connection and transcript)**: `omp` starts the first time the Chat panel is drawn, not with the window, so a missing `omp` shows in the panel and costs nothing otherwise. The driver runs every RPC call on its own threads; `ChatState` is behind one lock with a revision counter that `Studio::tick` compares, and the panel tells the scroller which rows are new, changed (`take_dirty`) or gone (a new session bumps the epoch). Setup order after `ready`: `set_event_filter {events: null, messageUpdates: "delta"}`, `set_host_tools`, `get_available_models` (empty means no login), `get_model_picker`. The version comes from `omp --version` (18 ms; `get_state` has none) and is never probed in tests. The transcript is built from `message_start`/`message_update` and corrected by `message_end`, whose content is authoritative; tool rows come from `tool_execution_start`/`_end` and are collapsed (name, one line of arguments, status), a click opens the arguments and result (capped at 6000 characters). A message sent while a turn runs is refused, not queued (`omp`'s `queue_update` is not used): the text stays in the box and a hint appears under it.
*   **2026-12-13, Stage 4b (failures)**: the client keeps the last 8 KiB of `omp`'s stderr (`Client::stderr_tail`, `RpcError::ExitedBeforeReady { code, notices, stderr }`; `SpawnConfig::inherit_stderr` passes it through instead). The chat shows `Unavailable::MissingBinary` (install hint), `NoLogin` (from the stderr text `No default model selected`, `No API key` or `/login` at startup, or an empty `get_available_models`; "run `omp`, then `/login`") and `Failed`, each with Retry. When the event stream ends, `Connection::Exited { code, detail }` is always set (detail: the last non-empty stderr line); `omp` dying mid-turn ends the turn with one error row and Reconnect starts a new session. A failed `prompt` shows one error row (the failing second `response` is dropped, the `prompt_result` error is shown once) and the turn returns to idle.
*   **2026-12-13, Stage 4b (layout)**: the right dock is two stacked tab groups, Effect/Controls/Meta (Controls active) over Chat, so the editors and the chat are both visible; `LAYOUT_VERSION` is 4 (a saved version 3 layout is ignored once). In a script run the saved right dock split was 583 px over 309 px at a 940 px window. The model picker is a `Select` of `provider/id` labels; the "Attach the shown frame" switch is off by default and not saved.
*   **2026-12-13, Stage 4b (script and environment)**: script commands `chat <text>` (starts `omp` if needed and sends), `chat-wait <seconds>` (holds the script until the turn ends; the UI keeps running) and `chat-abort`; `status` also prints the chat state, the lock and the last turn's entry. `PIXELFX_STUDIO_OMP` names another `omp` binary and `PIXELFX_STUDIO_OMP_ARGS` adds arguments (split at whitespace, e.g. `--no-session`), for trials and tests.
*   **2026-12-13, Stage 4b (tests and verification)**: `tests/fake_omp/mod.rs` is the scripted fake `omp` shared by `tests/rpc_client.rs` and the new `tests/chat.rs` (both `harness = false`; the fake gained a `stderr` op); `tests/chat.rs` drives `Chat` end to end (streaming, host tool calls with an image result, cancel, abort, new session, model switch, missing binary, no login, `omp` dying, close while a turn runs). Live, three prompts on `omp` 19.6.0 in script mode against a copy of the repo under `/tmp`: `studio_state` and the embedded prompt (the agent named `studio_check` as what to call after an edit), `studio_set` without `persist` then `studio_check` then `studio_frames` (the file's hash unchanged, the option pending, 296x342 px picture received), and an edit of the file with the agent's own `edit` tool then `studio_check` (one history entry, `Revertable`; `revert last` restored the file byte for byte). **Not exercised: the Chat panel's widgets** (Enter to send, Shift+Enter, the scroller's measuring and follow-the-end behaviour, the model `Select`, the `Switch`, the tool-row clicks, the banners and Retry/Reconnect/Revert buttons, the layout as seen) as there is no safe way to drive the window or look at it.
*   **2026-12-13, Stage 4b follow-up (tool rows say what is being done)**: a collapsed tool row shows one short sentence ("Reading the torch effect's opening lines.", "Setting puffs to 12.") instead of the tool name and argument summary; expanding it shows the tool name, arguments and result as before. `describe.rs` (window-free) writes the sentences with a **second `omp --mode rpc` process** (the `Describer`): `--no-session --no-tools --no-skills --no-rules --no-context-files --no-extensions --no-lsp --no-title --thinking off` and a one-line `--system-prompt` (it only writes captions), cwd the temp directory, no host tools, so a description is one cheap model call that cannot act. After `ready` it lists `get_available_models` and picks the newest Haiku by version in the id (a date is not a version; ties go to the Anthropic provider, then the shorter id), then `set_model` with thinking `off` (without it if refused). On 2026-12-13 it chose `anthropic/claude-haiku-5-5`. It starts when the first tool call needs a sentence (not with the chat) and closes with it (`Chat::close`, a new connection, the end of the event stream). The request is `<n>. <tool name> <arguments as compact JSON cut to 1536 bytes>` per call, never the result, with the rule: one sentence, at most 10 words, present tense, plain English, no tool names, quotes or markdown, reply numbered like the calls. Calls that queued while a request ran go out together (up to 8, numbered lines in and out); the answer is read back by number, each line cut to its first line, without list marks, quotes and markdown, at most 90 characters (cut at a word, with `…`). A request that is answered by neither a result nor a failure in 10 s is given up and its process replaced; a new `omp` session starts every 10 requests so the cost stays flat; three failures in a row, a missing `omp`, a missing login or no Haiku model stop it for the session. Any of those leaves the placeholder and writes one line to stderr (`pixelfx-studio: describer: ...`), never a transcript row; a turn never waits for a sentence (the events thread only queues the call). The placeholder is the call's own `i` argument (`omp`'s tools usually carry a short intent there; the live run's `read` and `studio_state` did not), else the tool name and summary. State: `ToolItem` has `intent` and `description`; `ChatState::describe(id, text)` is a state update of its own and drops a sentence for an id the transcript no longer holds (after `New session`, or unknown); the row's text is one ellipsised line, so a sentence replaces the placeholder without moving the rows. `PIXELFX_STUDIO_DESCRIBE=off` disables it; `PIXELFX_STUDIO_DESCRIBE_OMP` and `PIXELFX_STUDIO_DESCRIBE_OMP_ARGS` name another binary and add arguments for tests. Script `status` also prints the describer's model and, per tool row of the last turn, its name, intent and sentence, and `chat-wait` holds up to 30 s after the turn for the sentences. Tests (`tests/chat.rs`, fake `omp` for both processes, and unit tests in `describe.rs`): placeholder then sentence in place, the `i` placeholder, a missing describer, no Haiku model, a slow describer, a sentence after `New session`, a long multi-line answer, calls described in one request; model choice by version, request cap, numbered answers, sanitising, batching. **Not exercised: how the row looks.**
*   **2026-12-13, Stage 4b follow-up (working line, attach wording)**: while a turn runs (`turn != Idle`) a row under the transcript shows the kit's `Spinner`, a `ShimmerText` of what the agent does (`ChatState::activity`: the latest running tool call's line, else "Writing..." while a message with text streams, else "Thinking...", and "Stopping..." after Stop) and the turn's elapsed time (`format_elapsed`: `12 s`, `1 min 05 s`; the clock starts at the send or at an `omp`-started `agent_start`). The panel redraws once a second through a timer task that exists only while the turn runs (dropped on the first redraw after it ends). The switch reads "Attach current frame" with a tooltip saying it sends only the single frame shown (frame N, from 1, as the preview caption shows it) and not the animation; `Item::User` stores that number (`frame: Option<usize>`, from `Attachment`/`png_attachment(png, frame)`), and the sent message's caption says "(frame N attached)". **Not exercised: how the row looks or animates.**
*   **2026-12-09, Stage 1 (instrumentation)** (superseded by the controls change above): the slot table and readers are one line appended after the file's last line (the file's own lines do not move). Readers are called by full path, `crate::effect::__tune(7, 8.0)`, `__tune_rgb`, `__tune_hex`, so nested modules resolve them. A slot holds `f64` bits; a colour slot holds `digits << 32 | value` (`model::hex_code`), `__tune_hex` returns the literal itself while the slot is at its default and an interned `Box::leak`ed string otherwise (as the design says: short-lived runner). The default argument is unused by the readers (it keeps the instrumented source readable). Tunable colour strings are `#` plus 3, 4, 6 or 8 hex digits.
*   **2026-12-09, Stage 1 (census, Question 5)** (superseded by the controls change above): 244/244 files instrument, build and render identically to the registry (52,710 tunable slots, `target/studio/census.txt`). One exclusion rule was needed beyond the design's: in a file whose text, or whose category `_lib.rs`, mentions `f32` (68 files), a float literal assigned to or compared with an index or field expression (`a[i] = 0.1`, `x.ny[i] < -0.25`, `0.5 * b[i]`, compound assignments) or passed to `.fill(..)` is not tunable, because such a literal infers to `f32` from a `Vec<f32>` buffer (8 files failed to compile without it: critters/bat, critters/bird, holy/holy-pillar, transitions/burn-away, weather/blizzard, fog, shooting-stars, storm). It removes about 413 of 53,123 literals (0.8 %). The design's `as f32` and annotation rules were not needed; `f32`-suffixed literals stay excluded. `model::parse_with_lib` takes the category lib for this. Rules that stand: tunables only in function bodies (not `const`/`static`/assoc consts/`const fn`/`const` blocks/`#[cfg(test)]`/`#[test]`); not in patterns, types, attributes, macro arguments or `Meta { .. }`; a negated literal is one signed tunable unless it is a method receiver (`-2.0.powi(2)` keeps its precedence by leaving the literal alone).
*   **2026-12-09, Stage 1 (preview crate)**: the nested `[workspace]` table is confirmed (the crate builds under `<repo>/target/studio/<category>/<name>/` outside the repository workspace). The manifest uses the `dev` profile with `opt-level = 2`, dependencies at 3, `incremental`, `debug = false`, and also `debug-assertions = false` and `overflow-checks = false` so the copy computes like the release registry (a dev profile would panic where release wraps). `Cargo.lock` is copied only when the preview crate has none yet; builds run `--offline`. The three reference rewrites are same-line text replacements merged into the instrumentation's replacement list, so diagnostics map back through one offset table (`Instrumented::to_original`). A diagnostic's primary span maps to the original file, line and column (a span on `__tune(3, 8.0)` points at `8.0`). A file that does not parse is built as the plain copy, so rustc's own message is the one shown.
*   **2026-12-09, Stage 1 (fallback)** (superseded by the controls change above): `preview::build_preview` implements the design's net: instrumented build fails and the plain copy builds, then `tuning_unavailable` is `line:col: <first rustc error>`; both fail, then the plain copy's diagnostics are returned.
*   **2026-12-09, Stage 1 (protocol and supervisor)**: a frame's length counts its payload, not the kind byte. A sim paints every frame in order and sends only the listed ones, ascending (`order` is a send list for sims, a paint order for draw-only effects). A `tune` or `opts` alone does not start a render: the Studio sends `render` after them; renders coalesce in the runner (older ones end with `done {superseded: true}`). The runner's `ready` carries `sim`; the layers come with `done`. The supervisor respawns lazily on the next command after a kill or exit and replays the last `opts` and every `tune` into the fresh runner; the render deadline is checked in `Supervisor::poll`. Panic locations are reported as the preview crate's `src/effect.rs:line:col`, mapped back by `Preview::map_location`.
*   **2026-12-09, Stage 1 (catalogue facts)**: `moves/*` previews depend on `pixelfx-effects` (first build 11 s on top of a built `pixelfx`, then 0.4 s per edit).
*   **2026-12-09, Stage 1 (measurements, Questions 4 and 5)** (superseded by the controls change above): `docs/measurements/2026-12-09/studio-rebuild.md` and `studio-census.md`. Rebuild of the instrumented `big-explosion` after a literal edit: 0.56 s median (0.51 s plain), within the 1.0 s budget. Instrumented render of `big-explosion`: 1.00× the registry (Question 4's 1.5× holds); the worst of the six slowest registry bakes is 1.31× (`weather/aurora`). The script is the ignored test `crates/pixelfx-studio/tests/measure.rs`, not a shell script, since generation lives in the crate.

*   **2026-12-09, Stage 2 (dependencies)**: only `gpui-kit` 0.13 with `tree-sitter-rust` was added, optional behind `gui` (`cargo tree -p pixelfx-studio` lists 0 GPUI crates without it, 33 with it); `Cargo.lock` grew by GPUI's set. The binary is `pixelfx-studio` with `required-features = ["gui"]`; `cargo build/test/clippy --workspace` does not build GPUI.
*   **2026-12-09, Stage 2 (fractional scale, a GPUI limit)**: on this machine (COSMIC, output at scale 1.5) the compositor sends `wp_fractional_scale_v1.preferred_scale(180)`, but on `wl_surface.enter` GPUI (`gpui-pre-linux` 0.3.16) calls `set_buffer_scale(2)` and `rescale(2)` because the surface is older than `preferred_buffer_scale`, overriding it. `window.scale_factor()` then says 2 and the compositor resamples the whole window by 0.75. Studio's pictures are exact in GPUI's own buffer (integer device zoom, element sized `buffer / scale_factor`); they are only exact on screen at an integer output scale. Not worked around.
*   **2026-12-09, Stage 2 (buffer dump)**: `PIXELFX_STUDIO_DUMP=<file.png>` makes the app hold the middle frame, write the exact buffer handed to GPUI as a PNG (a `miniz_oxide` encoder, `view::encode_png`), and exit. `docs/measurements/2026-12-09/studio-preview.png` is `explosions/big-explosion` frame 108 at device zoom 2 (720x600); every 2x2 block of it is a single colour. That proves the CPU upscale only, not what GPUI shows on screen (see Question 8). No screenshot was taken; the app ran on Wayland and answered real mouse input in an earlier run, which is not kept as evidence.
*   **2026-12-09, Stage 2 (UI scope)**: `ui/{app,effects,preview,controls,banner,info}.rs`. The dock is left Effects, centre Preview, right Effect (facts), bottom Build output; the right and bottom panels are read-only until Stage 3 puts the editor tabs and source there. The effect list and the Ctrl+P palette are the kit's `Command` over `catalog::{group,rank}` (filtering done by Studio, not by the widget, so row indices are unambiguous). Core, tested without a window: `playback`, `state` (banner, plane store, render requests), `view` (upscale, fit, PNG), `catalog`, `layout_file`, `session` (worker thread; `tests/session.rs` drives it with the fixture effects).
*   **2026-12-09, Stage 2 (controls)**: zoom is an integer count of *logical* pixels per art pixel; the device zoom is `round(zoom * scale)`, the same whole number for the whole picture. "Loop" in the control row is a `repeat` switch (off: stop on the last frame; on: the clip's own loop or one-shot restart after 0.45 s), since the gallery has no loop control and a clip's kind comes from `Meta`. The flat (single-sheet) view is not offered: the runner protocol and `Bake` yield layer planes and the composite only. Views are composite plus each listed layer, as the plane is requested per view (a view or backdrop change renders again).
*   **2026-12-09, Stage 2 (layout)**: the dock layout is saved to `target/studio/layout.json` (version 1, `DockArea::dump`), written within 0.5 s of a change and loaded with `DockArea::load` on start; a missing, unparsable or other-version file gives the default layout. Panels are registered by name for `load`.
*   **2026-12-09, Stage 3 (dependency)**: `notify` 9 (pure Rust, already in `Cargo.lock`) was added to the core (`watch.rs`), not behind `gui`. No other crate was added.
*   **2026-12-09, Stage 3 (kit APIs confirmed, 0.13.0 sources in the registry)**: (a) `diff`: `DiffFile::parse(&str) -> Result<Vec<DiffFile>, DiffParseError>` takes a git-style unified patch (one `DiffFile` per file; a test in `ui/history.rs` feeds it `textdiff::unified` output for modified, created and deleted files); the owner keeps `Entity<DiffState>` (`DiffState::new(files, cx)`, `set_files`) and renders `Diff::new(&state)`; it is read-only and virtualized. (b) `RangeDecoration::new(Range<usize>)` takes **UTF-8 byte offsets** and follows edits; `.with_style(RangeDecorationStyle::Fill | Frame)`, `.with_color(Hsla)`; a collection comes from `EditorState::create_range_decorations_collection(vec, cx)` and is updated with `.set/.append/.clear/.dispose(cx)` (so the outline's selection is one collection that is `set` on each click). Build errors are `Diagnostic::new(Position::new(line0, col0)..Position::new(line0, col0 + 1), message)` pushed on `EditorState::diagnostics_mut()`; `Position` is `lsp_types::Position` (0-based, UTF-16 columns; `knobs::position` converts a byte offset). `Diagnostic` is exported from `gpui_base::input`, not from `gpui_component::input`. (c) `command`: as in Stage 2. (d) Also confirmed: `SliderState::{set_value, set_min, set_max}` emit no event, `SliderEvent::{Change, Release}`; `ColorPickerEvent::Change(Option<Hsla>)` only (there is no release event, hence the idle write below); `InputState::new(window, cx)`, `InputEvent::{Change, PressEnter, Focus, Blur}`; `Button::disabled` and `Input::focus_handle` need the `Disableable` and `Focusable` traits in scope; `uniform_list` needs a `'static` closure, so panels use `cx.processor(..)`.
*   **2026-12-09, Stage 3 (core, tested without a window)**: `edit.rs` (`Document` read/CAS-write, `OwnWrites`), `history.rs`, `watch.rs`, `textdiff.rs` (git-style unified diff for the history view, no crate), `knobs.rs` (slider ranges, colour and option rows, option and `Meta` edits, outline filter and flattening, source positions), `editor.rs` (the editor panels' state machine: live values, held slider, write path, buffer, conflicts, locking, revert), `script.rs` (see verification), and `state.rs` (a rebuild of the open effect keeps its picture and playhead; another effect clears them). `Request` derives `PartialEq` for the tests. The UI is `ui/{options,meta,outline,source,history}.rs` plus `ui/knob.rs` (the slider-with-box and colour widgets Options and Outline share), which the design did not list.
*   **2026-12-09, Stage 3 (own writes)**: instead of a set of own writes, `OwnWrites` holds the **last hash written per path**, consumed on the first event that carries it. A set would hide an external edit that happens to restore the old bytes, and would keep entries forever. Writes are atomic (`<name>.studio-tmp` plus rename, the file's mode kept), and the hash is recorded **before** the rename so the watcher cannot see the event first. The watcher reports `.rs` files only and merges a burst into one batch (150 ms debounce).
*   **2026-12-09, Stage 3 (history scope and session)**: a snapshot covers the effect tree, `README.md` and `docs/CATALOG.md` (what `pixelfx new` and `pixelfx index` rewrite), or just one file for a write-back. A revert snapshots the tree and the entry's files first, so a revert can itself be reverted; it runs `target/release/pixelfx index` (cwd the repo, `PIXELFX_ROOT` set) only when an effect file was created or removed, and a missing CLI is reported in the notice, not an error. The list has no count or age limit; the session directory `<pid>-<millis>-<n>` is deleted on quit (`on_app_quit`) and on drop. Each session directory holds an owner lock (`.lock`, an `flock` taken with `File::try_lock` and held for the session's lifetime, which the OS drops if the process dies); **startup removes only the session directories whose lock is free** (their owner is dead, or they have no lock file), so a second Studio on the same repo leaves the first one's history alone. A starter takes its own lock before it scans, which leaves no window except a directory another Studio has created and not yet locked (microseconds). This guards the history only: it is not the one-instance-per-repo lock of the risk table. An entry reads "Tune `fn#ordinal`", "Set `duration`", "Save source", "Revert: ...".
*   **2026-12-09, Stage 3 (live values)** (superseded by the controls change above, and its write timing by the explicit-save change below): `opts` always carries the **whole** options object, so a saved default cannot regress the preview (the runner was built with the old defaults); `seed` is never in it, because `RenderOpts.seed` overrides `options["seed"]`, so the seed row drives the preview's seed and Re-roll. Sliders wrote on `SliderEvent::Release`; typed values on Enter or blur; a colour was written after 500 ms without a change. Slider values are `f32`: they are rounded to the literal's decimals before they are sent or written.
*   **2026-12-10, explicit save only**: no edit reaches an effect file until the author saves. Controls, palettes, raw options and `Meta` fields edit an in-memory pending state of the open effect (`Editor`: the moved options are `current`, the `Meta` edits `meta_pending`, shown through `meta_rows()`, a model of the file with the pending edits applied). `Editor::save` (Ctrl+S in the workspace, the Save button of the Controls, Meta and Source panels, script `save`) writes the moved options as `meta.options` defaults and the `Meta` edits in one compare-and-swap write with one snapshot (label `Save <keys>`); a `Meta` edit asks for a rebuild, options do not. With source edits in the buffer a save writes the buffer (options stay pending; a pending `Meta` edit makes it `Blocked::MetaAndSource`). `Editor::discard` drops every pending edit and returns the options request that shows the file's values in the preview. Removed: "Set as default" (per control and for all; the pending value is what a save writes), `Editor::set_option_default(s)`, `Meta` writes on Enter/blur, the slider `Phase`. A file that changed on disk while edits are pending raises the conflict banner (now also in the Controls and Meta panels); a save over it writes nothing, keeps the pending edits and reads the file again (before, a knob write dropped the edit). Reload drops the pending edits, Keep mine rebases them onto the new file. A revert is refused while edits are pending. Opening another effect (`Studio::open`) or closing the window (`on_window_should_close`) with pending edits raises a Save / Discard / Cancel prompt (`Studio::leave`). The window title and the effect list mark an unsaved effect with `*`. Option values compare numerically (a control's `30.0` is the file's `30`). Script: `default`/`defaults` are replaced by `save` and `discard`; `source` leaves its buffer pending until `save`; `quit` leaves unsaved edits unwritten. Live run on a copy of the repo (`PIXELFX_ROOT`, `control height 30`, `option glow 1.5`, `meta duration 1.5`, six seconds of sampling): `torch.rs` was byte-identical until `save`, then changed by exactly those three literals with one history entry and `dirty false`; a run that quit instead of saving left it identical.
*   **2026-12-09, Stage 3 (layout)** (superseded by the controls change above): `LAYOUT_VERSION` is 2. Right dock: Effect, Options (active), Meta, Outline, 380 px. Bottom dock: Source, Build output, History, 320 px. The outline is a virtualized list (`uniform_list` over `knobs::flatten`), and its slider and colour widgets are created for visible rows only; the Options and Meta panels drop their widgets when a build finishes or the source is replaced.
*   **2026-12-09, Stage 3 (verification)**: `PIXELFX_STUDIO_SCRIPT=<file>` (`script.rs`, run by `Studio::run_script`) feeds the live app commands a person would do in the panels (`open`, `option`, and since the controls change `control`, `palette`, `defaults`, `reset`, `reset-all`; `tune`, `drag` and `release` are gone, `default`, `meta`, `revert`, `source`, `sleep`, `status`, `quit`), through the same `Studio` methods the widgets call. It exists because no safe way to inject mouse or key input was available (`wtype` types into whichever window has focus; no screenshots, grim or portals by instruction), so **the widgets' own mouse and keyboard handling (slider drag, Ctrl+S, the conflict banner buttons, the history list clicks) was not exercised**. Run against a copy of the repo (`PIXELFX_ROOT=/tmp/pfx-live`, `target/studio/target` symlinked to reuse the build cache): `open fire/torch`, `tune 13 0.6`, `tune 24 2.1`, `meta duration 1.5` wrote `0.35 -> 0.6`, `1.3 -> 2.1`, `2.0 -> 1.5` (three file snapshots, each differing by exactly those literals); `revert 3`, `revert 2`, `revert 1` brought the file back byte for byte (`diff` empty) with no force needed; the session directory was gone after `quit`. A second run edited `torch.rs` from outside while it was open: builds went 1 -> 2 and the buffer reloaded; Studio's own `tune` then wrote the file and the build count stayed 2 (own write ignored). The real repo's effect tree hash (`sha256sum` of every file under `crates/pixelfx-effects/src/fx`) was the same before and after, and `git status` did not change. The scripted runs showed no panic or error in the log; that the window rendered the dock with the new panels is shown by `PIXELFX_STUDIO_DUMP` reaching its dump line in the same build (the preview panel's render ran), not by looking at it.
*   **2026-12-13, fit box**: the preview can show an effect's canvas and let the author drag its edges to change the `fit` of `canvas: reach!(..)`. The box is computed from the reach the runner reports (`Done.reach`, `fit`, `origin`) with `Extent::fitted(fit).geometry()` of `pixelfx::core::extent`, not re-derived, so for the built fit it is exactly the canvas. The runner takes `margin` per render (`RenderOpts.margin`), because a canvas only clips and the author needs to see what lies outside it; the margin is the largest growth of any box side over the built box plus 32 px and never shrinks until the effect is reopened or the box is turned off, so the picture does not jump. The fit is a pending `Meta` edit (`MetaInput::Fit`, field `canvas`), so it is dirty, saved in the same write and history entry, refused beside source edits, and dropped by Discard like the other `Meta` edits. The overflow readout is a fact about the seed and options being previewed, not a guarantee, and says so; the `check` command stays the place that measures the extremes. Script mode drives it with `box on|off` and `fit <w> <h>`, and `status` reports the fit, the margin and the overflow.
*   **2026-12-13, Stage 5 (New effect, done)**: `create.rs` (window-free) and `ui/create.rs` (the dialog), `tests/create.rs`, `crates/pixelfx-studio/EGM.md`, and the Studio entries of the root `EGM.md`. A `New effect` button in the Effects panel header and a first row of the Ctrl+P palette ("New effect", shown for an empty query and for "new") open the dialog: category (existing categories, the open effect's preselected), name with a live message, a `Loops` checkbox, Create and Cancel; while the CLI runs they are disabled with progress text. Script mode has `new <category>/<name> [loop]`, which holds the script until the CLI ended, and `status` prints `creating …, last creation …`.
*   **2026-12-13, Stage 5 (what `pixelfx new` writes)**: the design said `new` regenerates `fx/index.rs`, `docs/CATALOG.md` and the README sections. It rewrites only `fx/index.rs` (`new.rs` calls `write_registry`, not `index::run`; checked by running both). The history snapshot still covers `README.md` and `docs/CATALOG.md` (the Stage 3 scope), because a **revert** of the creation runs `pixelfx index`, which rewrites both from the effects compiled into the binary: after a revert they equal what they were only when the binary was built from the current effect files. The root `EGM.md` now says what each command writes.
*   **2026-12-13, Stage 5 (the CLI and its freshness)**: `new::valid` is private to the binary (`pixelfx_effects::cli` is not public), so `create::valid_part` mirrors it (`[a-z0-9-]`, not empty; a leading digit or hyphen is accepted by both) and `tests/create.rs` runs the real CLI and Studio on the same names. The CLI is stale when it is older than the newest file under `crates/pixelfx-effects/src` outside `src/fx/`: effect files, category helpers and the `fx/index.rs` that `new` itself rewrites do not count; the engine crate is not compared. A missing or stale CLI disables Create and offers `cargo build --release -p pixelfx-effects` (a cancellable background step with `CARGO_TARGET_DIR=<repo>/target`, its own process group and the last 40 output lines kept); the script mode refuses with the same message and has no build command.
*   **2026-12-13, Stage 5 (checks and locking)**: creation is refused (nothing written, the reason shown) while an agent turn runs or the open effect has unsaved edits (`Editor::tree_blocked`, a new `Blocked::Unsaved`), for an unknown category, a bad name (the message suggests a kebab-case form), an existing id (checked against a fresh scan, so an effect the agent just made counts) and a missing or stale CLI. Then the tree is snapshotted as one history entry labelled `New effect <id>` (a failed snapshot refuses the creation), the editors are locked until the CLI ended, the CLI runs on its own thread, and on success the list is read again and the new effect opens. A CLI failure keeps the dialog open with its exit code and message verbatim. A chat message is refused while a creation runs.
*   **2026-12-13, Stage 5 (not verified)**: the dialog's widgets (select, input, checkbox, button states, the build output box) were compiled but not seen or clicked; the logic behind them is covered by unit tests, `tests/create.rs` and a script run on a copy of the repository (`new impacts/test-ping`, `status`, `reset-all`, `revert last`: the effect and registry tree, `README.md` and `docs/CATALOG.md` hashed the same before and after).

*   **2026-12-13, chat sessions per effect (done, not seen in a window)**: `sessions.rs` (`Sessions`: one chat per effect, turn trackers per session, symbols, release of background processes, quit), `store.rs` (index, retention, transcript from `omp`'s session file), `effects_list.rs` (folds, rows, scroll target), `chat.rs` reworked (`Start`, a message with no live `omp` starts one and waits for it, `release`, `start_over`, `ChatState.broken`), `host_bridge::refuse` and `Elsewhere` for calls of a session whose effect is not shown, `turn::sync_lock`, script `fold`/`unfold`, `status` printing the open session and the sessions' marks, `PIXELFX_STUDIO_DATA`. This supersedes the Stage 4b entries above on three points: the turn lock follows the open effect's own session (`TurnTracker` no longer locks; `sync_lock` does), `omp` starts with the first message of an effect and not when the Chat panel is first drawn, and the RPC `new_session` command is no longer used (a new session is a new session id and process). The prompt text now ends its context line with " A picture of frame N is attached." when a frame goes with it, so the transcript read back from the file can show the frame number. `studio_open` of another effect is refused even for the shown effect's own session (a chat stays with its effect). Revert is offered for the open effect's session only (its turn's entry is by number over the whole tree, so author saves in another effect during the turn appear in it, and a revert refuses edited-since files as before). The effects list lost the kit's keyboard navigation (see the panel text above). Unverified without a window: how the list looks (header band, indents, symbols), folding by click, the scrollbar and scroll-to-open, and the Chat panel's swap of transcript and draft on opening another effect.

## Risks & Mitigations

| Risk | Trigger | Effect | Mitigation |
|---|---|---|---|
| GPUI API churn | GPUI is pre-1.0 and changes between snapshots; the kit moves it only with its own releases, and `gpui-component` 0.13 reworked its crate layout (most components moved to `gpui-base`) | Breakage on every dependency bump; docs and examples lag | Pin exactly (`gpui-kit = "=0.13.x"`); one `ui/` module boundary, no GPUI types in the core; bump only deliberately in a dedicated change; the headless core and its tests do not compile GPUI (option B) |
| Rebuild latency above target | Larger effects, `pixelfx-effects` as a dependency for chains, a cold shared target dir | Preview lags code edits | Measured 0.67 s plain (Decisions); Stage 1 item 8 repeats it, with a budget of 1.0 s on `big-explosion`; debounce and kill-superseded builds; the first-ever build is shown as progress, not a hang |
| Runner crash or hang | Panic, infinite loop, stack overflow, abort, memory exhaustion in effect code | Preview stops | Process isolation; `catch_unwind` for panics; supervisor deadline kills and respawns; crash shown by exit status; Studio never runs effect code itself |
| Concurrent edits | The author, the agent, the Studio's own write-back and an external editor change the same file | Lost edits, rebuild storms | Disk is the truth; compare-and-swap write-back; own-write hash set; read-only editors during an agent turn; debounce; a dirty buffer is never silently overwritten (CUJ 7) |
| Revert overwrites later work | An edit lands after the turn ended | Lost work | Revert compares hashes and refuses changed files unless forced; the revert is itself snapshotted |
| `omp` missing or not logged in | No binary, no credentials, old version without protocol v2 | Chat unavailable | Spawn error → hint and disabled panel; no-credentials is detected and explained (Question 7); v1 fallback when v2 is absent |
| `omp` protocol drift | RPC is versioned but evolving (`omp://rpc.md` changes per release) | Client breaks silently | Negotiate the protocol version; the client ignores unknown frames and fields; the fake-`omp` test pins the frame shapes used; command and event names come from the spec read for this design |
| Unreliable agent edits | The agent writes a file that does not parse | Broken preview | The build diagnostics show at once; `studio_check` lets the agent see them; revert |
| Control list drifts from the effect | `meta.controls` names an option the effect does not have, or one of another type | A dead or broken control | Studio shows only controls whose option exists with a matching type; `pixelfx check` is the home of option sweeps |
| System libraries | GPUI needs Vulkan or GL drivers and X11/Wayland/xkbcommon (and fontconfig/freetype via font-kit, to be confirmed) | The app does not start on a bare machine | Listed under Dependencies; the `gui` feature keeps `--workspace` independent of them (option B) |
| C compiler needed | `tree-sitter-rust` builds C | Build fails without `cc` | Documented; code highlighting is the only reason; a plain-text fallback is possible |
| Frame plane size | A geometry effect at a large radius yields tens of MB per frame | Memory and pipe stalls | Ask for frame ranges and planes on demand; cap the retained planes; composite only by default |
| Preview crate lock/target contention | Two Studio instances or a concurrent `cargo build` share `target/studio/target` | Cargo blocks on the build lock | Studio uses a separate target dir from the repo's `target/`, and one instance per repo (a lock file) |

## Alternatives Considered

### Alternative A: egui

*   **Pros**: Pure Rust, simple immediate-mode API, quick to a first window.
*   **Cons**: Plainer widgets; weaker Markdown and code editing; the chat and source view are the parts that need rich text.
*   **Reason for Rejection**: Rejected by author (Decision 1).

### Alternative B: A local web app (served by `pixelfx serve`, wasm engine in the page)

*   **Pros**: Reuses the gallery; no native toolkit.
*   **Cons**: A second language for the UI; a wasm rebuild of the effect crate per code change (the whole `pixelfx-effects` crate) rather than a one-file runner; no clean way to run user code with a timeout.
*   **Reason for Rejection**: Rejected by author.

### Alternative C: Tauri

*   **Pros**: Native window, web UI skills.
*   **Cons**: System WebKitGTK on Linux; a JavaScript UI again.
*   **Reason for Rejection**: Rejected by author.

### Alternative D: Slint or iced

*   **Pros**: Pure Rust toolkits.
*   **Cons**: Less suited to a code editor, Markdown and dockable panels than GPUI Kit.
*   **Reason for Rejection**: Rejected by author.

### Alternative E: Load the effect as a cdylib with `dlopen`

*   **Pros**: Faster rebuild (0.38 s against 0.67 s), no frame copy over a pipe.
*   **Cons**: No Rust ABI guarantee; `thread_local!` and `dlclose` problems (the rig's caches); an infinite loop or stack overflow takes the Studio down; unloading is unsafe.
*   **Reason for Rejection**: Isolation is worth 0.3 s (Decision 3).

### Alternative F: Rebuild `pixelfx-effects` and reuse the registry

*   **Pros**: No generated crates, no source copy; the same binary as the CLI.
*   **Cons**: Any edit rebuilds the crate with 244 effects, and a live option change has no hook at all; new effects need a registry regeneration first.
*   **Reason for Rejection**: Too slow for iterating and wrong for uncompiled effects. Not measured here: that crate's rebuild time.

### Alternative G: Parse the effect into a data model and regenerate source

*   **Pros**: A clean editable model; no span arithmetic.
*   **Cons**: Re-printing source loses formatting and comments in 244 hand-written files, makes diffs noisy, and cannot represent arbitrary Rust.
*   **Reason for Rejection**: The edit model is byte-span replacement of single literals; everything else is source.

### Alternative H: A new CLI tool or MCP server for the agent

*   **Pros**: The agent works the same outside the Studio.
*   **Cons**: A second place for the Studio's rules; a new tool surface to maintain.
*   **Reason for Rejection**: Rejected by author (Decision 5): the existing CLI plus host tools are enough.

### Alternative I: The crates.io `omp-rpc` crate or a Studio-embedded model client

*   **Pros**: Less code to write.
*   **Cons**: `omp-rpc` 0.1.0 is an unrelated gRPC crate; the omp repo's `sdk/rust/omp-rpc` is not published; an own model client would need credentials and tool plumbing `omp` already has.
*   **Reason for Rejection**: Handwritten RPC client over `serde_json` (Decision 5).

### Alternative J: `omp --mode acp`

*   **Pros**: A standard agent protocol.
*   **Cons**: `omp --help` lists `acp` among the modes, but this design did not read its spec; host tools, model picking and `rpc_chunk` are documented for RPC.
*   **Reason for Rejection**: Not evaluated in depth; RPC was settled by the author. Revisit if ACP offers host tools and images.

--------------------------------------------------------------------------------

## Non-Functional Requirements

**Reference machine:** AMD Ryzen 7 7800X3D (8 cores / 16 threads), RX 6900 XT, CachyOS, Wayland, Vulkan (RADV), as in `pixelfx-godot.md`. The 2026-12-09 rebuild measurement was taken on this machine (Rust 1.100.0, `cargo` 1.100.0). Targets below are targets, not measurements, unless marked.

*   **Rebuild latency:** after a code edit, a one-effect rebuild of `explosions/big-explosion` (498 lines) completes within 1.0 s of the save (measured: 0.67 s).
*   **Control latency:** after a control change, the playhead frame of a draw-only effect reaches the window within 50 ms on small effects (target; to be measured). No build is involved.
*   **Render equality:** preview planes equal the registry `Bake` planes byte for byte at default values (identity test; hard gate).
*   **Memory:** the Studio holds the received planes of one render at a time plus the previous one; planes of very large canvases are requested on demand.
*   **Responsiveness:** the front end never blocks on the runner, cargo, the watcher or `omp`; all of them run on their own threads and report over channels.
*   **Containment:** a hung or crashing effect costs the runner process only (Goal 6). Not contained: a bug in the Studio core.
*   **Security and privacy:** the Studio runs the repository's own effect code (as `cargo build` already does) and `omp`, which can edit any file under the repo with the user's permissions. The Studio handles no credentials, makes no network calls itself, and stores nothing outside `target/studio/` and its layout file. Snapshots hold source files only.
*   **Platforms:** Linux with Vulkan and Wayland or X11. Others not tested.
*   **Existing behaviour untouched:** golden tests (`crates/pixelfx-effects/tests/golden.rs` and its fixtures), CLI text and pixel output, the gallery (`gallery/`, `build-gallery`, the wasm API), `pixelfx-baker`, `pixelfx-godot` and its demo, `src/core/js.rs`, every effect file (the Studio only writes them when the author tunes or the agent edits), and `.github/workflows/gallery.yml`. Stage 5 edits `EGM.md` (the repository blueprint) and adds `crates/pixelfx-studio/EGM.md`; `pixelfx index` regenerates tracked files only when the author uses create, as it does today.
*   **Lints:** `cargo clippy --workspace -- -D warnings` stays clean (`[lints] workspace = true`; with option B the GUI is linted by `cargo clippy -p pixelfx-studio --features gui -- -D warnings`).

--------------------------------------------------------------------------------

## Dependencies (need approval)

**None of these are added by this design document.** Every crate below needs the author's explicit approval before the stage that uses it starts. The preference is pure-Rust dependencies; each entry says whether it pulls non-Rust code or system libraries. Versions are the latest on crates.io on 2026-12-09 unless noted.

| Crate | Version | Stage | Purpose | Non-Rust or system parts |
|---|---|---|---|---|
| `syn` | 3.0.10 (features `full`, `visit-mut`; add `extra-traits` only for tests) | 1 | Parse effect files; rewrite literals. **Already in `Cargo.lock` at 3.0.10** (via the Godot and wasm-bindgen crates) | None |
| `proc-macro2` | 1.0.107, feature `span-locations` | 1 | Line and column of each literal. Already in `Cargo.lock` at 1.0.107; the feature is new (`span-locations` exists in 1.0.107's feature list) | None |
| `serde` (derive) and `serde_json` | 1.0.230 / 1.0.157 | 1, 4 | Runner protocol, `omp` RPC frames, layout file. Also in the preview crate (runner) | None |
| `notify` | 9.0.0 | 3 | File watching (inotify on Linux). `gpui-component` already depends on `notify ^9` | None (uses the OS interface through `inotify`, `libc`) |
| PNG encoding | `miniz_oxide` 0.8 (already used by `pixelfx-effects` and in `Cargo.lock`; a 40-line encoder copy, since `cli::png` is not public) **or** `png` 0.18.1 (depends on `miniz_oxide`/`fdeflate`, `flate2`, `crc32fast`) | 4 | PNGs for `studio_frames` and the attached frame. GPUI also depends on `image` 0.25 (PNG support unconfirmed) | None |
| `base64` (or a hand-rolled encoder) | 0.23.1 | 4 | `rpc_chunk` decoding and `prompt.images` payloads | None |
| `gpui-kit` | 0.13.0, feature `tree-sitter-rust` (umbrella; Question 2). The brief's `gpui-component` 0.13.0 is a dependency of it | 2 | The front end: GPUI, `gpui-base`, `gpui-component`, icon assets. GPUI is `gpui-pre =0.3.16`, `gpui-pre-platform =0.3.16`, the platform crates `gpui-pre-linux`, `gpui-pre-wgpu`, with `wgpu` 30, `cosmic-text`, `taffy`, `resvg`/`usvg`, and a long transitive list | **Yes.** Linux: Vulkan (or GL) driver and loader for `wgpu`; `libxkbcommon` (the `xkbcommon` crate, X11 and Wayland variants); X11 (`x11rb`, XCB) and Wayland (`wayland-client`) libraries; `font-kit` (default `font-kit` feature of `gpui-pre`) most likely needs `fontconfig` and `freetype` (unconfirmed); D-Bus through `ashpd`/`oo7`/`notify-rust` is pure Rust. `tree-sitter` and `tree-sitter-rust` compile C with a C compiler (`cc`); `gpui-component` also depends on `core-text`, `objc2*` and `windows` for the other platforms. Present on the reference machine (pacman): `vulkan-icd-loader`, `vulkan-radeon`, `libxkbcommon`, `libxkbcommon-x11`, `wayland`, `libxcb`, `fontconfig`, `freetype2`, `mesa`, `clang`, `gcc` |
| Dev only: `pixelfx-effects` (workspace path) | — | 1 | Registry builds for the identity test and the id-set test | None |

Unconfirmed, to be settled in Stage 2's first spike: which Linux backends the default `gpui-kit` features build (X11 is a named kit feature; Wayland is enabled on `gpui-pre-platform` in the kit's own workspace), whether `wayland-client` links the system library or a Rust implementation, and the exact system packages. Sources: crates.io dependency and feature metadata for `gpui-component` 0.13.0, `gpui-kit` 0.13.0, `gpui-pre` 0.3.16, `gpui-pre-linux` 0.3.16, `gpui-pre-wgpu` 0.3.16.

Not added: `tokio` or another async runtime (threads and channels); `tree-sitter` grammars other than Rust; `rustfmt`/`prettyplease` (write-back never re-prints source); a database; any HTTP client.

--------------------------------------------------------------------------------

## Additional Resources

*   **Repository contracts read for this design:** root [`EGM.md`](../../EGM.md), [`src/core/EGM.md`](../../src/core/EGM.md), [`crates/pixelfx-effects/src/cli/EGM.md`](../../crates/pixelfx-effects/src/cli/EGM.md), [`crates/pixelfx-effects/src/fx/EGM.md`](../../crates/pixelfx-effects/src/fx/EGM.md), [`gallery/EGM.md`](../../gallery/EGM.md), [`skills/pixelfx/SKILL.md`](../../skills/pixelfx/SKILL.md); code: `src/core/bake.rs`, `src/core/render.rs`, `src/core/fx.rs`, `src/core/scene.rs`, `crates/pixelfx-effects/src/cli/{fxlib.rs,new.rs}`, `crates/pixelfx-effects/src/fx/impacts/impact-frame.rs`, `crates/pixelfx-effects/src/fx/transitions/_lib.rs`, `gallery/app.js`.
*   **`omp` RPC:** `omp://rpc.md` (startup, framing and `rpc_chunk`, command schema, `prompt` and `prompt_result`, `get_model_picker`, `set_host_tools`, Host Tool Sub-Protocol, event stream, `agent_end`); `omp --help` (`--mode`, `--cwd`, `--append-system-prompt`, `--no-session`, `--session-dir`).
*   **GPUI Kit:** [github.com/longbridge/gpui-kit](https://github.com/longbridge/gpui-kit) (README, `CONTRIBUTING.md`, `examples/editor/src/main.rs` and `examples/dock` at tag `v0.13.0`); docs.rs: [`gpui-component` 0.13.0](https://docs.rs/gpui-component/0.13.0/gpui_component/), [`gpui-base` 0.13.0](https://docs.rs/gpui-base/0.13.0/gpui_base/), including `dock`, `slider`, `color_picker`, `input`, `text`; crates.io metadata for `gpui-component`, `gpui-kit`, `gpui-pre`, `gpui-pre-linux`, `gpui-pre-wgpu`, `syn`, `proc-macro2`, `notify`.
*   **Design basis:** [`docs/designs/pixelfx-godot.md`](./pixelfx-godot.md) (structure, glossary, `Bake`, layers).
*   **Not committed:** the 2026-12-09 rebuild probe crate. Stage 1 recreates and commits it as a measurement.

## Future Improvements

*   **Acted previews:** the stock hero and the effect's `act` (73 effects), through `render::render_act`, with a per-layer output.
*   **Live chained effects:** mount the effects a `moves/*` file chains, so editing a chained effect updates the preview.
*   **In-app login:** `omp`'s `get_login_providers`/`login` commands (the spec says secret prompts are rejected in RPC and need the terminal).
*   **Sprite-sheet export and CLI snippets** in the window, as the gallery's detail dialog has.
*   **Reference images:** drop a reference image next to the preview and send it to the agent with the frame.
*   **Hot reload through `cdylib`** if process isolation proves unnecessary and 0.3 s matters (Alternative E).
*   **macOS and Windows.**

--------------------------------------------------------------------------------

## Detailed Implementation Plan

The work runs in five stages, one branch per stage, test-first. Each stage ends green: `cargo build --workspace`, `cargo test --workspace`, `cargo clippy --workspace -- -D warnings` (and, from Stage 2, `cargo clippy -p pixelfx-studio --features gui -- -D warnings` under option B), and `cargo run --release -p pixelfx-effects -- check`. No stage changes a golden: any golden change is a regression.

**Parallelism:** Stage 1 (headless core) and **Stage 4a** (the headless `omp` RPC client, fake-process tests) share no code and can run in parallel. Stage 2 needs Stage 1. Stage 3 needs Stages 1 and 2. Stage 4b (host tools, chat panel) needs 1, 2 and 4a. Stage 5 needs all.

### Target Files to Create/Modify

#### Stage 1: Headless core

##### 1. `Cargo.toml` (Modify)

*   **Type / Scope**: Workspace manifest.
*   **Proposed Changes**: Add `crates/pixelfx-studio` to `members`. No `default-members` (plain `cargo build` at the root still builds only `pixelfx`). If Question 1 goes to option C instead, add it to `exclude` and nothing else.

##### 1a. `crates/pixelfx-studio/Cargo.toml` (Create)

*   **Type / Scope**: Package, edition 2021, `[lints] workspace = true`.
*   **Proposed Changes**: Library `pixelfx_studio` and binary `pixelfx-studio` (`required-features = ["gui"]`, option B); dependencies `pixelfx` (path), `syn`, `proc-macro2` (`span-locations`), `serde`, `serde_json`, `notify` (as approved; `notify` is needed from Stage 3 and added then); dev-dependency `pixelfx-effects` (path); feature `gui` empty until Stage 2.

##### 2. `crates/pixelfx-studio/src/scan.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `scan(root) -> Vec<EffectEntry { id, path, lib_path }>` with the CLI's rules (category directories, `.rs` files, `_` helpers excluded, UTF-16 order). Test: the set of ids equals `pixelfx_effects::fx::all()`'s (244), and a temp tree with a `_helper.rs` and a non-directory yields only the effect files.

##### 3. `crates/pixelfx-studio/src/model.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `parse(src) -> EffectModel` as in the effect model section: meta fields with spans (struct expression and `screen_meta!` macro form), the options literal span, and the `controls` list. Tests: `impacts/impact-frame.rs` (constants in `Meta`: shown, not tunable; `create` effect), a `screen_meta!` transition, a file with a negated literal, an `f32`-suffixed literal (skipped), a literal in a `const` (skipped), a literal in a pattern and in a macro argument (skipped); property: tunable spans are disjoint and each span's text parses as its kind.

##### 4. `crates/pixelfx-studio/src/jsonspan.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: A JSON scanner over the raw-string body of `options`, returning each value's byte span and kind (number, string, bool, array element, nested object). Tests: spans of all values in all 244 `options` literals reproduce the text when the value is replaced by itself; a changed number keeps the surrounding bytes identical.

##### 5. `crates/pixelfx-studio/src/rewrite.rs` (Create; was `tune.rs`)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `apply_edits(src, edits)` for write-back (end-to-start, byte spans) and the same-line reference rewrites of the preview copy with offset mapping (`rewrite`, `to_original`). Tests: no edits returns the input byte for byte; edits apply end to start; rewrites keep line numbers and map columns back.

##### 6. `crates/pixelfx-studio/src/preview.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: Generate the preview crate (manifest with its own `[workspace]`, profile, path dependencies, conditional `pixelfx-effects`, the copied lock file, `effect.rs`, `lib_.rs`, `main.rs`), run `cargo build --message-format=json`, parse diagnostics, map them to original lines and columns, kill a superseded build. Tests: the generated manifest builds on its own (the nested-workspace case, to confirm); a deliberate type error yields a diagnostic at the original line; a second build with a changed literal reuses the shared target dir.

##### 7. `crates/pixelfx-studio/src/protocol.rs`, `crates/pixelfx-studio/src/runner_main.rs.tmpl`, `crates/pixelfx-studio/src/supervisor.rs` (Create)

*   **Type / Scope**: Shared framing, the runner template, the Studio-side supervisor.
*   **Proposed Changes**: Command and frame types and the length-prefixed framing (std and `serde_json` only); the runner (reader thread, supersede flag, `Bake`-based render, `catch_unwind`, plane output); `Supervisor` (spawn, send, `render_timeout` deadline, kill and respawn, exit-status reporting). Tests on the runner of a tiny fixture effect: a draw-only effect renders all frames; a sim renders in order; a panicking effect returns an `error` event and the runner survives; a looping effect is killed at the deadline and the next render on a fresh runner works; a newer `render` supersedes a running one.

##### 8. `crates/pixelfx-studio/tests/identity.rs` (Create)

*   **Type / Scope**: Integration test.
*   **Proposed Changes**: The identity test (the core test; the generated crate at default options against the registry `Bake`): about 10 effects chosen to cover draw-only and sim, one chain (`moves/arrow-shot`), one `screen_meta!` transition, one `geometry` effect, one using `thread_local`/`LazyLock`, `explosions/big-explosion`, `impacts/impact-frame`; compare every plane of every frame with the registry `Bake`'s `rgba()` (an empty layer as a transparent plane) and `Done.layers` with the layers the registry drew on at default options and at a non-default seed. Budget: the whole file runs in well under a minute (it is skipped by a clear message, not silently, if `cargo` is missing). The measurement: rebuild latency of the instrumented `big-explosion` after a literal edit, cold first build, a chain build, and instrumented against registry render time (Question 4), recorded as `docs/measurements/2026-12-09/studio-rebuild.md` with the script.

#### Stage 2: GPUI shell and preview panel

##### 10. `Cargo.toml` of the crate (Modify) and `crates/pixelfx-studio/src/main.rs` (Create)

*   **Type / Scope**: Application entry, feature `gui`.
*   **Proposed Changes**: Add `gpui-kit` with `tree-sitter-rust` as an optional dependency behind `gui`. `main.rs` runs the GPUI application, calls `gpui_component::init(cx)` and opens one window with a dock area (left: effects; centre: preview; right: editor tabs; bottom: source and build output). First spike (before anything else): a window with a dock that draws one RGBA buffer pixel-exactly on this machine, and settles Question 8; record the result.

##### 11. `crates/pixelfx-studio/src/playback.rs` (Create)

*   **Type / Scope**: Rust module, no GPUI.
*   **Proposed Changes**: The playback state machine (time, speed, loop, one-shot rest, step, scrub, frame count) as plain functions. Tests: loop wraps, one-shot holds and restarts after 0.45 s, step wraps correctly, speed scales time, scrub clamps.

##### 12. `crates/pixelfx-studio/src/ui/{app.rs,effects.rs,preview.rs,controls.rs,banner.rs}` (Create)

*   **Type / Scope**: Front end, behind `gui`.
*   **Proposed Changes**: The effect list (tree by category with search, and a command palette), the preview (CPU integer upscale, per-layer view, backdrop, zoom, banner), the controls, the supervisor wired to the window. Save and restore the dock layout (`DockArea::dump`/`load`) in a layout file. A `cargo check -p pixelfx-studio --features gui` smoke test; UI logic that can be a function is in `playback.rs` or the core.

#### Stage 3: Editor panel

##### 13. `crates/pixelfx-studio/src/edit.rs`, `crates/pixelfx-studio/src/history.rs`, `crates/pixelfx-studio/src/watch.rs` (Create)

*   **Type / Scope**: Core modules.
*   **Proposed Changes**: Compare-and-swap write-back with the own-writes hash set; session-scoped snapshots under `target/studio/history/<session>/` (whole-tree copy, prune to changed files, record created files; delete the session directory on exit, remove stale session directories at startup), revert with hash check and `pixelfx index` after effect files were created or removed; the debounced watcher. Tests: a write-back round trip keeps formatting for 20 sample files (sampled across categories); a CAS mismatch drops the write; own writes are ignored and external ones are not; snapshot, change, revert restores bytes; revert refuses a file edited later; a created file is removed on revert; closing the session deletes its directory and startup removes a stale one.

##### 14. `crates/pixelfx-studio/src/ui/{fx_controls.rs,meta.rs,source.rs,history.rs}` (Create)

*   **Type / Scope**: Front end.
*   **Proposed Changes**: The Controls, Meta and Source views as in the editor panel section, the "Reset" and Save/Discard actions, the dirty-buffer banner, the history list with the diff view for reverting. A control drives `opts`; Save triggers write-back. Confirm the unconfirmed component APIs (`diff`, `command`) before relying on them.

#### Stage 4a: `omp` RPC client (headless; parallel with Stage 1)

##### 15. `crates/pixelfx-studio/src/rpc/{frame.rs,client.rs,types.rs}` (Create)

*   **Type / Scope**: Core module.
*   **Proposed Changes**: Line framing, `rpc_chunk` validation and reassembly (reject interleaved or interrupted sequences, wrong `byteLength`, over 64 MiB), `negotiate_protocol`, id correlation, the event and command subsets listed above, `set_host_tools`, host tool call/cancel/result, process lifecycle (reader thread, close stdin, drain, kill). Tests (write first) against a scripted fake process: the test binary re-executes itself with an environment variable and plays a JSONL script, so no extra binary target is needed. Cases: ready then v2 negotiation; a chunked response of several chunks; an interleaved chunk sequence rejected; out-of-order responses matched by `id`; a `host_tool_call` answered with `host_tool_result` and with `isError`; `host_tool_cancel` mid-call; stdin closed then stdout still drained; a missing binary reports a spawn error; v1-only ready frame falls back.

#### Stage 4b: Host tools and chat panel

##### 16. `crates/pixelfx-studio/src/host_tools.rs`, `crates/pixelfx-studio/src/agent_prompt.md` (Create)

*   **Type / Scope**: Core module and an embedded prompt.
*   **Proposed Changes**: The seven host tool definitions and handlers over a `StudioState` trait (so tests use a fake state); the PNG encoder (Dependencies); the prompt text. Tests: each tool against a fake state; `studio_frames` returns image blocks (Question 6: yes); `studio_set` with `persist` calls write-back once. Spike first: against the installed `omp`, whether image blocks are accepted (Question 6) and how a missing login shows (Question 7); record the answers and fix the design text. Done in Stage 4b; the answers are under the two questions.

##### 17. `crates/pixelfx-studio/src/ui/chat.rs` (Create)

*   **Type / Scope**: Front end.
*   **Proposed Changes**: Streaming Markdown messages (`gpui_component::text::markdown`), collapsed tool calls, abort, the model picker over `get_model_picker`, new session, the attach-frame button, the missing-`omp` and login hints, the read-only banner while a turn runs, snapshot at turn start and "Revert this turn" at its end. Built in Stage 4b with the differences listed under "Changes made during implementation" (the attach-frame control is a switch, the revert diff is in the History panel).

#### Stage 5: New-effect flow and contracts

##### 18. `crates/pixelfx-studio/src/create.rs`, `crates/pixelfx-studio/src/ui/create.rs` (Create) (done 2026-12-13, deviations in "Changes made during implementation")

*   **Type / Scope**: Core module and dialog.
*   **Proposed Changes**: Locate or build the CLI binary, run `pixelfx new <category>/<name> [--loop]`, surface its exit status and message, open the new effect. Test: with a temp `PIXELFX_ROOT`, create writes the scaffold and an existing id is refused with exit 1 (the CLI's behaviour, not reimplemented).

##### 19. `crates/pixelfx-studio/EGM.md` (Create) and `EGM.md` (Modify) (done 2026-12-13)

*   **Type / Scope**: Repository contracts.
*   **Proposed Changes**: The new crate's contract (interface, invariants: identity, own-write hash, CAS write-back, snapshot rules, runner protocol, the controls schema; side effects: spawns `cargo`, the runner, `omp`, the CLI; writes the effect files, `target/studio/`). Root `EGM.md`: add the crate to System Overview and the boundary list, spawned processes and filesystem outputs to Global Side Effects (`target/studio/`, the rewritten tracked files on create), and the build and lint commands to System Verification. `skills/pixelfx/SKILL.md` and the CI workflow are not changed.

*Drafted with EGM*
