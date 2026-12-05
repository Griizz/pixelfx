# guard: RenderingDevice uploads vs. the render thread (Godot 4.7.2)

## 1. Question and answer
Can the module create RenderingDevice textures and call `texture_update` (plus `texture_copy`, `texture_clear`, `free_rid`) from the main thread when rendering runs on its own thread?

**Answer:** No. Under `--render-thread separate`, Godot 4.7.2 rejects every guarded call (`ERR_RENDER_THREAD_GUARD`) and nothing draws. Routing the same ops through `RenderingServer::call_on_render_thread` works in all three thread models and gives pixel-identical frames. With a separate render thread, the main thread pays about 0.001 ms per submit. The cost is a one-frame delay for new textures. The module should use the render-thread route by default. In gdext 0.5.6 that route requires the `experimental-threads` crate feature.

## 2. Method
**Machine:** cachyos-desktop, 16 cores, AMD Radeon RX 6900 XT (RADV NAVI21), Vulkan 1.4.363, Forward+ (from the engine banner). Wayland, no FIFO protocol.

**Build:** `cargo build` dev profile, which this crate sets to `opt-level = 3`, so the editor binary loads optimized code from `target/debug/libgame.so`. Final build uses `godot = { 0.5.6, features = ["api-4-7", "experimental-threads"] }`; see "gdext" below.

**Thread model:** set with the CLI flag `--render-thread safe|separate|unsafe`. In 4.7.2 `unsafe` is listed as deprecated. The project setting `rendering/driver/threads/thread_model` is unset (`ProjectSettings` returns `<null>`), so the CLI flag decides. I confirmed the active model from the running engine. At startup a probe callable goes through `call_on_render_thread` and records the thread it runs on:
- `safe` and `unsafe`: ThreadId(1), the main thread.
- `separate`: ThreadId(2), its own render thread.

**Locking:** every run was serialized with `flock /tmp/pfxm/gpu.lock`. Builds by other agents could still overlap the runs. All three repeats of each configuration agree closely, so no outlier was rerun.

**Command** (`/tmp/pfxm/reports/guard-data/run.sh`):
```
flock /tmp/pfxm/gpu.lock godot --path ../godot --render-thread <MODEL> --fixed-fps 60 --quit-after 1000 -- \
  --test --loadout=empty --seed=7 --fx-storm=120 --fx-storm-looks=8 --fx-bake=layers --fx-stats [--fx-route=render] --fx-shot-dir=<dir>
```
Each configuration ran 3 times, 1000 frames each. Output, screenshots and logs are in `/tmp/pfxm/reports/guard-data/<model>-<route>-<rep>/`. The summary table was produced by `guard-data/summ.py`.

**Changes** (`/tmp/pfxm/reports/guard.patch`, diffed against the `feature-fx-bake` prototype):
- `fxbake.rs`
  - Every RenderingDevice call is now an `Op`: `Create{slot,w,h,usage,clear}`, `Update{slot,bytes:Vec<u8>}`, `Copy`, `Free`. Texture RIDs live in `Slot = Arc<AtomicU64>`.
  - `exec(op)` has two routes:
    - **Direct (default):** runs the op immediately on the main thread, as the prototype did.
    - **Render (`--fx-route=render`):** queues the op in a thread-local list. `flush()` runs at the end of `pump`. It moves the whole list into one `Batch` (a `RustCallable`; `Vec` behind a `Mutex`, so it is `Send + Sync`) and calls `RenderingServer::call_on_render_thread(Callable::from_custom(batch))`. Data ownership: frame bytes are moved, not copied, into the batch. The render thread fetches its own `RenderingDevice` and builds the `PackedByteArray` itself. RIDs return through atomics.
  - `Texture`/`Scratch` drops queue `Op::Free`.
  - `settle(entry)` binds `Texture2Drd::set_texture_rd_rid` once the slot holds a RID. It then calls `set_ready` for every queued frame. Godot's render-thread command queue is FIFO and the frame's draw comes after `pump`, so frames copied in this frame's batch can already be drawn this frame.
  - Measurement: per-pump main-thread ms, per-submit ms, per-batch render-thread ms, latency in process frames from "frame taken in on the main thread" to `set_ready`, and per-bake whole-set ms. These print as `guard-summary` when `FxBake` drops.
- `lib.rs`
  - `--fx-route=render` selects the render route.
  - `--fx-shot-dir=` saves `get_viewport().get_texture().get_image().save_png` at process frames 300, 600 and 900.
  - Prints the thread-model setting and calls `fxbake::probe()`.
- `Cargo.toml`: `experimental-threads` added.

**Metric definitions:**
- **pump ms:** main-thread time of `FxBake::pump` on frames that uploaded at least one frame (n ≈ 50 per run).
- **latency:** process frames from receiving a painted frame on the main thread until it may be drawn.
- **whole-set:** wall time from a bake's begin until its last frame is in the texture.

## 3. Results
3 runs per row. "med" is the median over runs of each run's median. "max" is the worst value across all runs.

| model | route | Godot RD errors / run | pump ms med | pump ms max | submit ms med | render-thread batch ms med / max | latency frames med / max | whole-set ms med / max | frames 300/600/900 vs. safe-direct |
|---|---|---|---|---|---|---|---|---|---|
| safe | direct | 0 | 1.07 | 4.16 | – | – | 0 / 0 | 7.3 / 188 | identical |
| safe | render | 0 | 0.97 | 18.9 | 0.53 (runs synchronously) | 0.52 / 18.6 | 1 / 2 | 12.7 / 187 | identical |
| unsafe | direct | 0 | 1.09 | 4.25 | – | – | 0 / 0 | 7.4 / 192 | identical (1 of 9 frames differs, see caveats) |
| unsafe | render | 0 | 1.00 | 19.1 | 0.56 | 0.56 / 18.8 | 1 / 2 | 12.7 / 181 | identical |
| **separate** | **direct** | **≈22 585** | 2.10 | 6.16 | – | – | (meaningless) | 308 / 558 | **all differ: no effect drawn** |
| separate | render | 0 | **0.24** | **0.85** | **0.001** (max 0.007) | 0.58 / 19.5 | 1 / 2 | 12.8 / 192 | identical |
| safe, without `experimental-threads` | direct | 0 | 1.03 | 4.16 | – | – | 0 / 0 | 7.3 / 194 | – |

The pixel comparison is exact: `ImageChops.difference(...).getbbox()` on 3840×2160 frames. At frame 600, separate-direct differs from safe-direct in 3 068 816 px.

Separate-direct errors per run, the same in all 3 runs. Each message comes from `rendering_device.cpp`:

| call | errors / run | source line |
|---|---|---|
| `texture_update` | 10 703 | 2255 |
| `texture_copy` | 10 703 | 2960 |
| `free_rid` | 606 | 7604 |
| `texture_clear` | 303 | 3120 |

Every message reads "This function (…) can only be called from the render thread." `texture_create` raises no error: it has no guard in 4.7.2. Its textures are leaked at exit (608 RD textures).

The screenshot shows only the floor and enemies, no explosions: `separate-direct-1/f600.png` vs. `safe-direct-1/f600.png`.

Errors that occur regardless of route:
- `separate` always ends with `ERROR: This function (finalize) can only be called from the render thread`.
- Every model prints `2 resources still in use at exit`.

A baseline run with `--fx-sheets` (no baking, no module RD calls) under `separate` shows both errors, so they come from engine shutdown, not from the uploads.

No crashes in any run (all exit code 0).

## 4. What it means for the design
- **The direct route is unsafe in the separate model.** It is not a race: Godot refuses the calls (since #99750, 4.4+ thread guards). It is safe in `safe` and in the deprecated `unsafe` model, where RD calls run on the main thread. A module can't control which model a game uses, so the direct route can't be the default.
- **Default route: `RenderingServer::call_on_render_thread`, one batched callable per game frame.** The API shape that worked:
  - Each RD op becomes an owned enum (`Create`/`Update{bytes: Vec<u8>}`/`Copy`/`Free`). Frame bytes move into the batch with no copy on the main thread.
  - RIDs travel back in `Arc<AtomicU64>` slots.
  - All binding and `set_ready` stays on the main thread.
  - Submit with `Callable::from_custom(Batch)` at the end of the per-frame pump.

  In `safe` this costs the same as direct, because Godot runs the callable synchronously and totals match: ≈54 ms of batches vs ≈61 ms of pumps over 1000 frames. In `separate` it moves all upload work off the main thread: pump median 1.07 → 0.24 ms, worst 4.2 → 0.85 ms, submit ≈1 µs. Visual output is identical in every model.
- **`experimental-threads` is required** for this route with gdext 0.5.6. Without it, the callable panics on the render thread: "attempted to access binding from different thread than main thread; this is UB – use the "experimental-threads" feature". On the main-thread pump it measured as noise (pump median 1.03 vs 1.07 ms, safe/direct). The module must enable it. Or, `[INFERENCE]`, it could reach the RD through raw `sys` calls, which is not worth it.
- **Latency cost: 1 frame (worst 2) for a new texture.** The texture is created inside the batch and only bound to its `Texture2Drd` the next frame, so whole-set time rises from 7.3 to 12.7 ms median. Frames uploaded into an already-bound texture can show in the same frame, because the render-thread queue is FIFO before the draw.
  - Recommendation: create a bake's textures at bake begin (`paint`), so they are bound before the first painted frame arrives. `[INFERENCE]` This should remove the frame for baked-ahead effects. On-demand `get()` still loses one frame.
  - Do not create textures on the main thread to avoid that frame: `texture_create` has no guard and no lock in 4.7.2 (source read, not measured), so calling it concurrently with the render thread is an unchecked race.
- **Large batches are a render-thread hitch.** One batch per run took 18–19.5 ms on the render thread in every render-route run. It was likely the first on-demand canvases (create + clear of whole-canvas sheets); I did not isolate it. The design should apply its upload budget (`--fx-upload-ms`) to batch contents, not just main-thread time, because in `separate` the main-thread clock no longer sees this work.

## 5. Caveats
- **Direct pump times undercount.** In the direct route, on-demand `get()`/`stream()` (texture creation plus the first frame) runs outside `pump` and is not in pump ms. In the render route it lands in the next batch. That is why the render-route maxima (≈19 ms) exceed the direct ones (≈4 ms) in safe/unsafe. Total work over a run is similar (≈54 vs ≈61 ms plus the uncounted part).
- **Latency is counted in process frames, not presented frames.** Under `separate` the render thread may present one frame behind the main thread. That pipelining lag applies to all drawing, not just effects, and I did not measure it.
- **Workload:** `--fixed-fps 60` with `--quit-after 1000` runs faster than real time. The workload is the seeded storm (≈3000 frames uploaded, ≈84 bakes per run), not gameplay.
- **One `unsafe-direct` frame differs.** Run 2, frame 600 differs from the reference while frames 300 and 900 match. `[INFERENCE]` Bake-completion timing (worker threads vs fixed-fps frames) shifted one frame. No errors were logged in that run.
- **Not tested:** Compatibility renderer (no RD, out of scope), Mobile renderer, and other GPUs/drivers. The worktree build cache made toggling `experimental-threads` instant. I checked which build was loaded by grepping the panic string in `libgame.so`.
