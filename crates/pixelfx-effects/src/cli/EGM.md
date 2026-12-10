# cli

## Overview
Subcommands of the `pixelfx` binary, one module per tool (Rust ports of the former `tools/*.mjs`). `mod.rs` dispatches `pixelfx <tool> <args...>`; `fxlib.rs` holds the shared effect lookup, flag parsing, image layout, PNG/GIF/MP4 writers; `png.rs` is a minimal PNG encoder.

## Interface
- `main(args) -> i32`: dispatches `render|check|act|list|compare|sheets|index|new|montage|review|serve|build-gallery`; unknown/missing tool prints `USAGE` to stderr and returns 1 [mod.rs:main, mod.rs:USAGE]
- `pixelfx render <id|category|pattern>... [--gif] [--mp4] [--sheet] [--all] [--no-actor] [--flat] [--max N] [--zoom N] [--scale N] [--bg KIND] [--seed N] [--fps N] [--opts JSON] [--out DIR] [--loops N]`; no ids → usage, exit 1; exit 1 if any effect failed [render.rs:run]
- `render::parse_opts(&str) -> Result<Option<Opts>, String>`: JSON.parse semantics for `--opts` [render.rs:parse_opts]
- `pixelfx check [--timing] [ids...]`: no args checks every effect; exit 1 if any FAIL [check.rs:run]. Static rules: `meta`, `meta.controls` [check.rs:control_errors], reserved option names, non-deterministic APIs, act rules. Default-render lint: draws nothing, spills, one-shot ends clean, loop seam, short palette holes, determinism. A control that changes nothing at its min and max is an error [check.rs:check_controls]. A draw-only effect's default look baked in order and in reverse via `Bake::frame_at` on another thread must give the same pixels, else `frame N differs when painted out of order` [check.rs:check_paint_order]. `--timing` adds the `slow: N ms a frame` note [check.rs:median_note]
- `pixelfx act <ids...> [--mp4] [--sheet] [--no-target] [--from S] [--to S] [--step S] [--cols N] [--zoom N] [--bg KIND] [--out FILE] [--seconds S]` [act.rs:run]
- `pixelfx list [words...]`: case-insensitive AND match over id, name, desc, tags [list.rs:run]
- `pixelfx compare <patterns...> [--frames N] [--out FILE]`; exit 1 when no ids resolve [compare.rs:run]
- `pixelfx sheets [ids|categories...] [--flat]` [sheets.rs:run]
- `pixelfx index`; `index::write_registry()` regenerates the effect registry [index.rs:run, index.rs:write_registry]
- `pixelfx new <category>/<name> [--loop]` (kebab-case, validated by `valid`) [new.rs:run, new.rs:valid]
- `pixelfx montage <out.mp4|out.gif|out.png> [--ids a,b|--category c|--pick N] [--cols N] [--rows N] [--cell WxH] [--scale N] [--seconds S] [--fps N] [--bg KIND] [--stagger S] [--rest S] [--gap N]` [montage.rs:run]
- `pixelfx serve [port]` (default 8080) [serve.rs:run]
- `pixelfx review [--base <rev>] [--jobs N] [patterns...]`: compares what the current tree renders against a git revision (default `git merge-base HEAD main`), for each effect's default look and options at the default seed and at seed 7, and its act sheet; not every option, control extreme or seed. Prints `changed <case>: <file> <n> px; ...` and `failed <case>: ...` per case and `N effects, M acts compared; K changed[; F failed]` (K and F count cases: `render --flat`, `render`, `render --seed 7 --flat` and `act --sheet` of one effect are four). Exit 0 when it ran and every case did (whatever changed), 2 when it ran but a case failed (a side exited non-zero or wrote no files), 1 when it could not run (git, cargo, no effect matches) or on a usage error. Warns on stderr when the base is HEAD and the tree is clean [review.rs:run, review.rs:review, review.rs:summarize]
- `pixelfx build-gallery` (takes no args; extra args → usage, exit 1) [build_gallery.rs:run]
- fxlib helpers: `root`, `fx_dir`, `normalize`, `pjoin`, `resolve`, `relative`, `js_number`, `Flag`, `Flags` (`set`/`take`/`on`/`str`/`num_or`/`num_if`), `size`, `pad_end`, `all_ids_in`, `all_ids`, `resolve_ids`, `load_effect`, `panic_text`, `upscale`, `Canvas`, `LABEL`, `pick_frames`, `contact_sheet`, `sheet_grid`, `sprite_sheet`, `layers_json`, `layer_sheets`, `layers_preview`, `write_video`, `save` [fxlib.rs]
- `png::encode_png(w, h, rgba) -> Vec<u8>`: RGBA8, Sub filter per row, one zlib IDAT at level 10 via `miniz_oxide` [png.rs:encode_png]
- `png::decode_png(&[u8]) -> Result<(w, h, rgba), String>`: 8-bit RGBA, non-interlaced, any row filter [png.rs:decode_png]

## Invariants
- A panic inside a subcommand is caught, its message printed to stderr, exit code 1; the panic hook is silenced unless `RUST_BACKTRACE` is set [mod.rs:main]
- One root: `$PIXELFX_ROOT` if non-empty, else the workspace root (`CARGO_MANIFEST_DIR/../..`). Everything is read and written under it: effects in `<root>/crates/pixelfx-effects/src/fx`, `records/`, `sheets/`, `dist/`, `gallery/`, `docs/`, `README.md` [fxlib.rs:root, fxlib.rs:fx_dir]
- Printed paths name the workspace layout (`crates/pixelfx-effects/src/fx/index.rs` from `index`, the effect file from `new`) [index.rs:run, new.rs:run]
- Layers are the layers a bake drew on, in `Layer::ALL` order; there is no layer list to disagree with. `layer_sheets` writes a sheet per layer holding pixels in any frame (`<name>.<layer>.png`, `meta.pixelfx.layers` lists the same) and `layers_preview` shows a row per such layer, taken from the whole bake before the picked frames are laid out [fxlib.rs:layer_sheets, fxlib.rs:layers_preview]
- `review` runs the CLI of two builds on the same cases, never itself: the base revision in ONE detached worktree `target/review/base` (created when missing, moved with `git checkout --detach <sha>` so changed files get new mtimes, recreated when the directory is not a worktree of this repository; legacy `base-<sha>` worktrees are removed) built into `target/review/target`, and the current tree built by an explicit `cargo build --release` into `$CARGO_TARGET_DIR` or `<root>/target`. Effect ids are the union of the ids on disk in both trees, so an effect only in the base is reported `only in old (removed or renamed)` and one only in the current tree `only in new`; both count as changes. Cases of an effect present in both: `render <id> --sheet --flat`, `render <id> --sheet`, `render <id> --seed 7 --sheet --flat`, and `act <id> --sheet` when a built binary says there is an act (its flat render JSON holds `meta.pixelfx.act`; never the running binary): an act on one side only is reported `act only in old|new` and not run. Each side of each case gets a fresh sandbox `target/review/run/{old,new}/<slug>/` with `root/` (`$PIXELFX_ROOT`: a link to that tree's `crates`, plus the act's `records/`) and `out/` (render's `--out`); only the files the case wrote are compared. A case differs when the exit codes differ, a file is missing or extra, a PNG's size differs or any decoded RGBA pixel differs (outside the smaller image counts as transparent), or another file's bytes differ; a PNG re-encoded to the same pixels is not a change. A side that exits non-zero or writes no files is a failure of the case (exit 2), changed or not. `target/review/run` is emptied at the start and the end. Patterns resolve against both trees (exact id, category, `*` glob, `.rs` path), with a trailing `/` ignored (`fire/` is `fire`) [review.rs:diff_files, review.rs:judge, review.rs:select_ids, review.rs:act_plan, review.rs:base_worktree, review.rs:review_case]
- A contact sheet `records/review/<slug>--<file>.png` holds old | new | diff of one changed PNG: both padded to the larger size, on a checker, upscaled towards 480 px (at most 8x); the diff is a dimmed copy with changed pixels magenta (and a dimmer ring around them where the scale is under 3x). `records/review/index.html` lists them; the directory is emptied at the start of every review [review.rs:contact_sheet, review.rs:layout]
- Effect ids are `<category>/<name>` from `.rs` files on disk; files/dirs starting with `_` are helpers, not effects; sorted by UTF-16 order [fxlib.rs:all_ids_in]
- Patterns resolve as exact id, category prefix, `*` glob, or `.rs` path; unmatched patterns print `no effect matches` to stderr; results deduplicated [fxlib.rs:resolve_ids]
- `load_effect` only finds effects compiled into this binary (`pixelfx_effects::fx::get`) and rejects effects with neither `draw` nor `create` [fxlib.rs:load_effect]
- Value flags consume the next arg (`Flags::take`); a trailing value flag is `Flag::Undef` [fxlib.rs:Flags::take]
- `size` panics (JS RangeError text) on non-finite, negative or fractional values [fxlib.rs:size]
- `write_video` returns `Ok(false)` when `ffmpeg` cannot be spawned; non-zero ffmpeg exit is `Err` [fxlib.rs:write_video]
- `new` refuses an existing file (exit 1) [new.rs:run]
- `serve` rejects ports outside 0..65536 by panic; requests resolving outside root → 403; `/` → 302 `/gallery/`; trailing `/` → `index.html`; malformed percent-encoding → 400 [serve.rs:run, serve.rs:handle]
- `build-gallery` requires `<!--BODY-->`…`<!--/BODY-->` markers in `gallery/index.html` and exactly-findable `DEV_IMPORT`/`WASM_URL` strings [build_gallery.rs:build, build_gallery.rs:replace_once]
- `index` preserves the existing tail of `crates/pixelfx-effects/src/fx/index.rs` after `REGISTRY`, else uses `TAIL` [index.rs:write_registry]

## Side Effects
- Disk writes via `save` (creates parent dirs) [fxlib.rs:save, fxlib.rs:mkdir_for]
- `render`: `<out|root/records>/<id>/contact.png`, `layers.png` (unless `--flat`), `anim.gif`, `anim.mp4`, `<name>.<layer>.png` or `<name>.png` with `--flat`, `<name>.json` [render.rs:run]
- `act`: `records/act/<cat>-<name>.png`, `.mp4`, or `.sheet.png` + `.sheet.json`; `--out` overrides strip/mp4 file [act.rs:run]
- `compare`: `records/compare.png` or `--out` [compare.rs:run]
- `sheets`: `sheets/<id>.<layer>.png` (or `sheets/<id>.png` with `--flat`) + `sheets/<id>.json`; `sheets/index.json` only when run with no ids [sheets.rs:run]
- `index`: rewrites `crates/pixelfx-effects/src/fx/index.rs`, `docs/CATALOG.md`, and the `<!-- count -->`/`<!-- catalog -->` sections of `README.md` [index.rs:run]
- `new`: writes `crates/pixelfx-effects/src/fx/<category>/<name>.rs` and regenerates the registry [new.rs:run]
- `montage`: writes the output file (PNG via `encode_png`, else video) [montage.rs:run]
- `review`: spawns `git` (`rev-parse`, `status`, `merge-base`, `checkout`, `worktree add/remove/prune`) and `$CARGO` (or `cargo`) `build --release -p pixelfx-effects --bin pixelfx` twice, then the case processes; writes `target/review/` (base worktree, `target/`, `run/` emptied at start and end) and `records/review/` [review.rs:review]
- `check`: reads effect source files under `crates/pixelfx-effects/src/fx`; one bake per control look at the default seed, hashed over every frame's pixels on all layers, for the control rule [check.rs:check]
- Spawns `ffmpeg` (stdin raw RGBA frames) for GIF/MP4 [fxlib.rs:write_video]
- `build-gallery` spawns `$CARGO` (or `cargo`) `build --release -p pixelfx-effects --lib --target wasm32-unknown-unknown` in the root and `wasm-bindgen --target web --no-typescript --out-name pixelfx` (so the module stays `pkg/pixelfx.js`); writes `dist/gallery/` (app.js, style.css, index.html, fonts/, pkg/) and `dist/page/` (index.html, app.js, pixelfx.js with inlined base64 wasm); reads `CARGO_TARGET_DIR`, else `<root>/target` [build_gallery.rs:build]
- `serve` binds TCP on `::` (fallback `0.0.0.0`), one thread per connection, serves files read from root with `cache-control: no-store` [serve.rs:run, serve.rs:handle]
- Stdout/stderr progress and result lines from every subcommand [mod.rs:main]

## Verification
- Run: `cargo test -p pixelfx-effects`
