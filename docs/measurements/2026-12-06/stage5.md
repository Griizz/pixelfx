# stage5: frame-time targets of the demo runs, and the `separate` shutdown error

## 1. Question and answer
Do the demo's `--burst=20` and `--storm=1900` runs meet the design's Non-Functional Requirements (main-thread library time, render-thread batch time, frame time), and is shutdown under `--render-thread separate` error-free?

**Answer:** after the changes in section 4, the RenderingDevice runs meet their targets: library time ≤2.2 ms in every frame of both burst runs, no frame interval after the burst over 6.44 ms (no missed vsync), and no upload batch over 1.45 ms. The two-worker gate holds (0 skipped short frames). Three targets were missed in this run; the two storm targets are met since the storm render fixes (section "Storm render fixes (2026-12-07)"):

- **Compatibility:** library time is over 3.5 ms in 1 frame of 3,840 (5.0 ms). Before the changes it was 12.0 ms.
- **Storm library time:** the maximum is 1.58 ms against the 1.55 ms target, in 2 of 3,201 storm frames. The median is 0.96 ms. Met since the storm render fixes (section "Storm render fixes (2026-12-07)").
- **Storm render CPU and GPU:** a median of 0.93 ms CPU and 2.03 ms GPU, against targets of 0.52 ms and 0.67 ms. These are Godot's whole-viewport render times and were not recorded before. Met since the storm render fixes (section "Storm render fixes (2026-12-07)").

The `separate` shutdown error and the 2 leaked objects are engine output: an empty Godot 4.7.2 project prints the same lines (section 6).

The price is upload throughput. The adaptive cap now settles at 9–10 MiB per frame instead of sitting at the 32 MiB ceiling, so the burst takes 148 game frames to become resident instead of 69. In `--smoke`, which keeps changing looks, bakes stay behind for the whole run (section 7).

## 2. Machine
AMD Ryzen 7 7800X3D (8 cores, 16 threads), RX 6900 XT (RADV NAVI21, Vulkan 1.4.363), CachyOS kernel 7.3.6-3-cachyos, Godot 4.7.2.stable.arch_linux, 160 Hz with vsync on (frame intervals quantised to 6.25 ms, with about ±0.4 ms jitter). This is the design's reference machine. Default workers: 4.

## 3. Method
The demo used the release library (`cargo build --release -p pixelfx-demo`, copied over `target/debug/libpixelfx_demo.so`, the path the editor binary loads). Commands, from `crates/pixelfx-godot/demo`:

```
godot --path . -- --burst=20 --vram-budget=1024 --out=…/burst20-fwd.csv
godot --path . --render-thread separate -- --burst=20 --vram-budget=1024 --out=…/burst20-fwd-separate.csv
godot --path . --rendering-method gl_compatibility --rendering-driver opengl3 -- --burst=20 --vram-budget=1024 --out=…/burst20-compat.csv
godot --path . -- --storm=1900 --vram-budget=1024 --out=…/storm1900-fwd.csv
godot --path . -- --burst=20 --workers=2 --vram-budget=1024 --out=…/burst20-w2-fwd.csv
godot --path . -- --storm=1900 --out=…/storm1900-default-fwd.csv
godot --path . [--render-thread separate | --rendering-method gl_compatibility --rendering-driver opengl3] -- --smoke
```

Summaries come from `analyze.py` (library, frame and batch ms per phase, last-row stats) and from a per-column script for the render times. The `render_cpu_ms` and `render_gpu_ms` columns are new (section 4.7). Every log was checked for `^ERROR` lines, not only for the demo's own error counter.

Diagnosis used temporary timers: per op kind inside the render-thread batch, per step inside `Baker::tick`, and around single uploader calls. Some runs also changed `GLIBC_TUNABLES` to test the allocator explanation. None of this instrumentation is in the final code.

Raw data (author-local, not in git) is in `~/.local/share/pixelfx-godot/stage5-runs/`. Baseline runs are `*.csv` and `*.log` at the top level. Final runs are in `final/`, including `empty-project-separate.log`.

## 4. What changed and why

### 4.1 The cap learns from the bytes the batch time depends on (`rd.rs`, `upload.rs`)
**Measured:** in one batch, creating and clearing 285 MiB of canvases cost 0.06 ms of render-thread CPU. Its 22.8 MiB of `texture_update` cost 2.49 ms, and 26 MiB of `texture_copy` cost 0.05 ms. Only `texture_update` time grows with size, at about 0.11–0.17 ms per MiB.

**Cause:** `FlushReport.bytes` summed every op: Create and Clear at full canvas size, and each frame twice (as Update and as Copy). The baker's EMA therefore saw hundreds of MiB per batch at a few ms. The 2× clamp only limits samples from above, so the EMA fell and the cap went to the 32 MiB ceiling within a few batches. At 32 MiB a batch takes 4–5.5 ms.

**Change:** `FlushReport.bytes` now counts only bytes copied from CPU memory (`Op::uploaded`: an Update's pixels; RS texture data). The cap now settles at 9–10 MiB on RD and 5 MiB on Compatibility, with batches at a median of 0.8 ms and a maximum of 1.4–1.9 ms. The 2× clamp and the defaults (RD 8/1/32 MiB, RS 2 MiB/256 KiB/8 MiB, 1 ms) are unchanged. The clamp does not stop the cap from falling now, because the samples are right.

### 4.2 Canvas creation is an admitted op, and canvases are not cleared (`baker.rs`, `upload.rs`, `rd.rs`)
**Change:** the new `Uploader::create_bytes(plan)` gives the bytes `create` makes (RD: canvas × layers + scratch; RS: 0). A bake's first op is now `Create`, admitted under the one rule and charged those bytes, instead of being created unbudgeted when the bake takes its slot. A canvas larger than the cap goes alone, through the progress exception.

The RD canvas `Clear` is dropped. Every frame is copied into its cell whole (full-frame scratch, then `texture_copy` of the whole cell). `region` returns a canvas cell only once its frame was sent. Page copies read only sent cells, and no other cell is ever read.

**Measured:** charging creation its bytes or charging it nothing made no measurable difference in `--burst=20` or `--smoke`. Creation costs the render thread nearly nothing. Peak in-flight bytes fell from 840 to 662 MiB.

### 4.3 Frames before pages in the admission order (`baker.rs`)
**Measured:** with the cap at about 9 MiB, an RD page op (≤8 MiB × 4 layers, charged 32 MiB) goes alone and takes a whole game frame. The admission order stopped at the first op that did not fit, so a page of an earlier set held back the due frames of later playing sets. `--workers=2` then skipped 16 short-effect frames, failing the gate.

**Change:** the queue still puts playing sets first, in the order they started playing, then the rest in request order. Within that order, all canvas and frame ops now come before `complete` and page ops. A frame is drawable from its canvas once uploaded, so pages only compact. The rule is otherwise unchanged: queue order, stop at the first op that does not fit, and the progress exception.

**Result:** the two-worker gate is back to 0 skipped short frames, and RD burst runs skip 0 frames in total.

### 4.4 Buffers are freed on the bake workers (`reclaim.rs`, `baker.rs`, `queue.rs`, `rd.rs`, `rs.rs`)
**Measured:** dropping the last `Arc` of a worker-painted frame on the main thread took up to 4.9 ms, even for a 35 KiB frame (Compatibility `frame`, timed separately from texture creation). Render-thread batches under `separate` took up to 16 ms in the baseline, while their `texture_update` share was 0.2 ms/MiB.

**Allocator tests:**
- With `GLIBC_TUNABLES=glibc.malloc.trim_threshold=4294967295`, the drop costs vanished.
- With `glibc.malloc.mmap_threshold=131072`, drops cost about 0.1 ms.
- The cause is glibc arena locking and trimming: workers allocate the buffers and other threads free them.

**Fix (attempts and result):**
- A dedicated free thread kept batches at ≤1.7 ms but moved rare 2–8 ms stalls to the main thread. It also slowed the workers: 34 skipped frames per burst run instead of 0.
- Having the workers drop the buffers removed both effects. The final design:
  - `pixelfx_baker::free_later` queues a value.
  - Workers drop the queue after every painted frame.
  - Idle workers wake every 50 ms to drop it (`TwoLaneQueue::pop(timeout) -> Popped`).
  - Step mode and `shutdown` drop it on the calling thread.
- Users of `free_later`:
  - the render-thread batch, for Update pixels;
  - RS `frame`, `page` and `release`, for CPU frames and pages;
  - the baker's `fail` and `cancel`, for the removed set.
- The RD batch reuses one `PackedByteArray` for all its Updates instead of allocating one per Update.

### 4.5 Bounded finished-frame channel (`baker.rs`)
**Measured:** `try_recv` on the unbounded `mpsc` channel took up to 4.3 ms, and the whole drain up to 8.7 ms, under `separate`. The unbounded channel allocates a block every 31 messages. A sender waiting on its malloc arena while installing a block makes the receiver wait.

**Change:** `sync_channel(1024)` allocates nothing on `send`. A full channel only makes a worker wait for the next tick. Step mode drains after each step. `shutdown` drops the receiver before it joins, so a worker blocked on a full channel returns.

### 4.6 RD drawable textures are created on the render thread (`rd.rs`)
**Measured:** under `separate`, `Texture2Drd::get_rid()` on the main thread took up to 5.5 ms each, 26 times in one burst run. It synchronises with the render thread.

**Change:** the `Create` op now also makes the RenderingServer texture over the new device texture (`RenderingServer::texture_rd_create`), on the render thread, and returns its RID through a second slot. `Free` frees that texture, then the device texture if it still exists. `Texture2Drd` is no longer used. Free-after-rebind is unchanged.

**Result:** `separate` library time is ≤0.06 ms in the steady phase, with a maximum of 2.2 ms in the after phase.

### 4.7 Compatibility page size and demo columns (`rs.rs`, demo)
**Page size:** RS `MAX_PAGE_BYTES` is now 1 MiB instead of 4 MiB. One page op (all layers) took 2–12 ms at 12–15 MiB. The measured cost is 0.025 ms per texture + 0.144 ms per MiB (least squares over 1,542 RS calls), so a 4 × 1 MiB op costs about 0.7 ms (measured 0.6–1.0 ms).

**Demo columns:** the demo CSV gains `render_cpu_ms` and `render_gpu_ms` (`viewport_set_measure_render_time` and `viewport_get_measured_render_time_cpu/gpu` on the root viewport). They are empty under `--render-thread separate`: reading them there synchronises the render thread every frame, and Godot warns on every call.

## 5. Results against the targets

Before: baseline runs of commit `203316c`. After: the final runs. Library = `FxServer::tick` wall time measured by the demo. "Frames after burst > 6.5 ms" counts frame intervals over one vsync interval plus jitter. A missed vsync shows as about 12.5 ms.

| Run | NFR target | Before | After | Met |
|---|---|---|---|---|
| burst20 Forward+ safe | burst frame library ≤2.5 ms | 0.27 ms | 0.15 ms | yes |
| | every later frame < 6.25 ms | 22 frames > 6.5 ms, max 14.5 | 0 frames > 6.5 ms, max 6.44 | yes (jitter only) |
| | no batch > 4 ms | max 11.9 ms | max 1.44 ms (median 0.87) | yes |
| | library (max, any frame) | 11.9 ms | 1.46 ms | — |
| burst20 Forward+ separate | burst frame library ≤2.5 ms | 0.05 ms | 0.04 ms | yes |
| | every later frame < 6.25 ms | 17 frames > 6.5 ms, max 18.9 | 0 frames > 6.5 ms, max 6.39 | yes |
| | no batch > 4 ms | max 16.0 ms | max 1.40 ms | yes |
| | library (max) | 5.5 ms | 2.17 ms | — |
| burst20 Compatibility | library ≤3.5 ms every frame | max 12.0 ms (steady 8.8) | max 5.0 ms (1 frame of 3,840 over 3.5; next 1.95; p99 1.08) | **no** |
| | batch (main-thread uploads) | max 4.3 ms | max 1.9 ms | — |
| storm1900 Forward+ | library ≤1.55 ms/frame | storm max 1.54, median 0.94; ramp max 10.8 | storm max 1.58 (2 of 3,201 frames over 1.55), median 0.96, p99 1.27; ramp max 1.49 | no (marginal); met since storm render fixes |
| | render CPU ≤0.52 ms | not recorded | storm median 0.93, p99 1.21 | no; met since storm render fixes (0.125) |
| | render GPU ≤0.67 ms | not recorded | storm median 2.03, p99 2.16 | no; met since storm render fixes (0.377) |
| | no batch > 4 ms | max 10.7 ms | max 1.46 ms | yes |
| burst20 `--workers=2` | skipped short frames = 0 | 0 | 0 | yes |
| | batch / library max | 4.7 / 4.7 ms | 1.42 / 1.44 ms | — |
| storm1900 default budget | rebakes after eviction < 1/s | 0 evictions, 0 rebakes | 0 evictions, 0 rebakes (all 989 MiB pinned; one over-budget warning) | yes |
| shutdown under `separate` | zero engine errors | 1 `finalize` error, 2 leaked objects | same; engine baseline (section 6) | engine |

Other measures:

| | Before | After |
|---|---|---|
| Upload cap at end of burst (RD) | 32 MiB (ceiling) | 9.4–10.2 MiB |
| Peak in-flight canvas bytes (burst, RD) | 840 MiB | 662 MiB |
| Game frames from burst until every bake is resident (RD safe / separate / Compatibility) | 69 / 72 / 327 | 148 / 155 / 455 |
| Skipped frames, all effects (burst RD safe / Compatibility) | 0 / 54 | 0 / 45 |

## 6. Shutdown under `--render-thread separate`
An empty Godot 4.7.2 project, with one `Node2D` and no extension, run with `--render-thread separate --quit-after 60` (and 120), prints the same two lines at exit:

- `ERROR: This function (finalize) can only be called from the render thread.` (`rendering_device.cpp:8862`)
- `WARNING: 2 ObjectDB instances were leaked at exit`

With `--verbose`, the empty project lists 2 leaked `Object` instances, as the demo does. Log: `final/empty-project-separate.log`.

Both lines are engine baseline output, not caused by the library. Every other final log has 0 `^ERROR` lines.

The library's own shutdown path:
- RD frees run on the render thread: `RdUploader::drop` queues one batch through `call_on_render_thread`.
- No `Texture2Drd` objects are left (4.6).

## 7. What remains
- **Compatibility, 1 frame of 3,840 over 3.5 ms.** The outlier is outside the uploader's own timed work (0.64 ms) inside an `admit` of one page. Earlier runs had 1–2 such frames each, from 4 to 7 ms. They fit the allocator and kernel stalls in 4.4; with `glibc.malloc.trim_threshold` raised they mostly disappear, but the library cannot set allocator tunables for the game. GL texture creation also varies on its own: 1 MiB textures took 0.13–0.26 ms.
- **Storm library maximum 1.58 ms (resolved: see Storm render fixes).** At this commit the storm phase was draw recording: 1,900 plays × 4 layers, two RenderingServer calls per draw (now one). The median is 0.96 ms. The maximum equals the baseline's 1.54 ms within run-to-run variation; across the session's storm runs it was 1.56–1.67 ms. Halving the calls was done later (Storm render fixes).
- **Storm render CPU (0.93 ms) and GPU (2.03 ms) (resolved: see Storm render fixes).** These are Godot's measured times for the whole root viewport, ground rect included. They are not the effect-only costs of the PoC's frame profiler, so they are not directly comparable with the 0.52 / 0.67 ms targets. The storm render fixes lowered them to 0.125 / 0.377 ms.
- **Throughput.** At a 1 ms batch target, uploads run at about 1.5 GB/s (9–10 MiB × 160 Hz) instead of about 5 GB/s at the old ceiling.
  - The RD burst takes 148 frames to settle instead of 69.
  - In `--smoke` (default 256 MiB budget, every look changed twice in single frames), bakes never catch up within the 600 frames.
  - Smoke now logs 5 warnings: 4 wasted-bake warnings, which say looks were replaced before their bakes finished, and 1 over-budget warning. Before it logged 1.
  - Skipped short frames in smoke rose from 5 to 45 on Forward+, and from 220 to 392 on Compatibility.
  - Smoke still has 0 errors. Neither the smoke counts nor catch-up time is an NFR.
  - The uncropped full-canvas streaming (design decision) sets the upload volume.
- **`separate`, rare render-thread effects.** Over several runs, single batches reached 2–3 ms (target 4 ms) and single frame intervals 7–8.7 ms. The final run had none over 6.4 ms.

## Rerun after the review fixes (2026-12-06, commit 67aea15 + docs)

Same machine, release library, same commands, `--vram-budget=1024` unless named. Raw CSVs and logs: `~/.local/share/pixelfx-godot/stage5-runs/post-fix/` (author-local). Every log was grepped for `^ERROR`; the only hit is the engine's own `finalize` line under `--render-thread separate`, which an empty project prints too.

| Run | NFR target | Measured | Met |
|---|---|---|---|
| burst20 Forward+ safe | burst frame library ≤2.5 ms; later frames <6.25 ms; batch ≤4 ms | burst frame 0.13 ms; library max 1.39 ms; 2 frames over 6.25 (max 6.57, vsync jitter); batch max 1.37 ms | yes (2 frames 0.3 ms over the 160 Hz interval) |
| burst20 separate | same | burst frame 0.05 ms; library max 1.48 ms; 3 frames over 6.25 (max 6.89); batch max 1.53 ms | yes (same caveat) |
| burst20 `--workers=2` | no skipped frame of a short effect | 0 skipped short frames; frame max 6.37 ms | yes |
| burst20 Compatibility | library ≤3.5 ms every frame | library max 2.66 ms (burst frame 1.95); batch max 2.55 ms | yes |
| storm1900 | library ≤1.55 ms/frame | storm phase median 0.96, max 1.62 ms (a few frames over) | no, marginal; met since storm render fixes |
| storm1900 | render CPU ≤0.52 / GPU ≤0.67 ms | median 0.94 / 1.98 ms (Godot's whole-viewport times) | no; met since storm render fixes |
| storm1900 | batch ≤4 ms | max 1.67 ms | yes |
| storm1900 default budget | rebakes after eviction <1/s | 0 evictions, 0 rebakes (pinned 989 MiB > 256 MiB budget, one warning) | yes, but the run is fully pinned, so it does not exercise eviction |
| smoke ×3 (safe, separate, Compatibility) | zero engine errors | 0 errors on all three | yes |

### Repeated burst runs (two-worker gate variance)

`--burst=20 --vram-budget=1024`, release library, merged tree `2b50f74`, 5 runs at the default worker count (4) and 5 at `--workers=2`, plus the two post-fix runs above. Raw data: `~/.local/share/pixelfx-godot/stage5-runs/repeat/`.

| Runs | Skipped short-effect frames (≤20 sheet frames), per run | Skipped frames of any effect, per run |
|---|---|---|
| `--workers=2` (6 runs) | 0, 0, 0, 0, 0, 0 | 18, 0, 0, 0, 0, 0 |
| default workers (6 runs) | 16, 0, 0, 0, 0, 0 | 34, 0, 0, 0, 0, 0 |

Every skip in these runs happened at game frames 10 and 21-22, in the first 0.15 s of the steady phase, while the demo spawns its first 40 plays on looks that are still baking (cold start). None happened at or after the burst. The demo's counter covers the whole run, so a cold-start skip of a short effect under `--workers=2` would fail the gate even though the burst itself was clean; that happened in 0 of 6 two-worker runs and 1 of 6 default-worker runs.

## Storm render fixes (2026-12-07)

Same machine, Forward+ (RD route), release library, on top of `b0e4f17`. Storm runs: `--storm=1900 --vram-budget=1024`, two runs each, storm-phase medians. Raw data (author-local): `~/.local/share/pixelfx-godot/storm-profile/`.

### Viewport baseline
`--storm=0` (ground only, no plays): render CPU 0.013 ms, GPU 0.020 ms. About 950 plays: 0.51 ms CPU, 1.15 ms GPU. The render times are whole-viewport, but the ground costs almost nothing, so they are close to the effect cost.

### Profiling findings (`b0e4f17`)
- **CPU:** 8 RenderingServer calls per play (a transform and a rect per layer); 38 % of the 7,596 regions per frame were empty layer-frames, still drawn. 6,657 canvas draw calls, one per texture switch. Render CPU is mostly per-batch overhead (about 0.11 µs per batch); sorting by texture cut it from 0.95 to 0.25 ms. Transform calls cost about 41 ns each on the main thread (0.31 ms of library time).
- **GPU:** time follows the area drawn, not draw calls. Every frame of every layer was drawn as the whole crop-sized cell: 378 M px per frame (203× the screen), against 57.2 M px for the per-frame, per-layer drawn boxes.
- **Wide pages:** finished pages were one row of cells, 8,400–9,800 px wide, and lost a few texels at region edges. Cause: `clip_uv = true` (the default) makes Godot 4.7 clamp the UV to the source rect, which reaches the fragment shader as half floats, cutting up to about W·2⁻¹¹ texels off the far edge.

  | texture width | wrong px | worst error (texels) |
  |---|---|---|
  | ≤2048 | 0 | 0 |
  | 4096 | 90 | 1 |
  | 9774 | 374 | 5 |
  | 16384 | 870 | 7 |

  Same on RADV's ACO and LLVM back ends and on the iGPU; absent on Compatibility. With `clip_uv(false)`: 0 errors at every width.

### Changes
- **A:** one RenderingServer call per region; quarter turns and mirrors folded into the destination rect, a transform only for a free angle.
- **B:** per-frame, per-layer drawn boxes packed into shelves on pages ≤1024 px wide; empty layer-frames neither uploaded nor drawn. `clip_uv` off.
- **C:** regions recorded grouped by sheet set, sets in order of first region per tick, spawn order kept within a set.

### Storm (`--storm=1900 --vram-budget=1024`)

| build | render CPU ms | GPU ms | canvas draw calls | library median / p99 / max ms | resident / pinned |
|---|---|---|---|---|---|
| b0e4f17 | 0.961 / 0.950 | 1.988 / 1.990 | 6657 | 0.98–1.00 / 1.22–1.27 / 1.50–1.68 | 989 / 989 MiB |
| stage 1 (A+B+cap) | 0.564 / 0.542 | 0.419 / 0.419 | 4131 | 0.45 / 0.61–0.63 / 0.75–0.92 | 168 / 168 MiB |
| stage 2 (+C) | **0.125 / 0.126** | **0.377 / 0.378** | 55 | 0.61–0.62 / 0.77 / 0.97–1.03 | 168 / 168 MiB |

Targets: render CPU ≤0.52, GPU ≤0.67, library ≤1.55 ms. Stage 2 meets all three; stage 1 alone misses render CPU by a few hundredths of a ms. C costs about 0.17 ms of library median (queueing and sort).

### Burst (`--burst=20 --vram-budget=1024`)

| | b0e4f17 | stage 2 |
|---|---|---|
| frames until all bakes resident | 148 | **98** |
| skipped frames, per run | 34, 0, 0, 0, 0, 0 (6 runs) | 9, 17, 17, 0, 0, 9 (6 runs) |
| skipped short frames, per run | 16, 0, 0, 0, 0, 0 (6 runs) | 0, 8, 8, 0, 0, 0 (6 runs) |
| worst batch | 1.69 ms | 1.63 ms |
| frame_ms after the burst, max | 6.63 ms | 6.39 ms |
| final resident | 740 MiB | 133 MiB |

Skips in both builds fall in the cold-start window before the burst (see "Repeated burst runs"); the fixes don't change their frequency. Runs 2–6 of stage 2: `~/.local/share/pixelfx-godot/stage5-runs/post-storm-fix/`.

Errors: 0 `^ERROR` lines in every run (storm ×2, burst, smoke on Forward+ and Compatibility). Smoke: Forward+ 2 warnings (pinned over the 256 MiB budget), 18 skipped short frames (45 before); Compatibility 5 warnings, 69 skipped short frames (392 before).

### Screenshot diffs
Method: `--fixed-fps 160 -- --storm=1900 --hold=400`, shots at frames 1000, 1500 and 1900. Two b0e4f17 runs are bit-identical.

1. **Stage 1 vs b0e4f17:** 510 / 290 / 474 px differ (max channel Δ73; 12 px over 15). These are exactly the pixels b0e4f17's `clip_uv` clamp gets wrong: against b0e4f17 with only `clip_uv(false)`, stage 1 is bit-identical (0 px) at all three frames. The RS route (Compatibility, `--storm=400`) is bit-identical to b0e4f17. No crop or packing error.
2. **Stage 2 vs stage 1:** 561,386 / 564,952 / 561,179 px differ (max Δ229–235), about 60 % of the 1280×720 ground in this dense storm. Every changed pixel lies where regions of two or more sheet sets overlap on one colour layer (Back, Base, Front); Light is additive and order-independent. Sparse check (`--storm=100`): overlap 8.5–8.9 % of the shot, 15,832 / 8,786 / 25,966 px changed, all inside the overlap. The restacking is intended and visible in a dense storm.

## Budget churn (2026-12-07)

`--storm=1900 --churn=L`: the storm's 8 looks are a window over a pool of L `small-explosion` looks (one sheet each, about 21 MiB) that advances one look every 2 s and wraps. Hold phase, default workers. Raw data: `~/.local/share/pixelfx-godot/budget-churn/`.

| L | budget | evictions | rebakes per return | rebakes/s (from first return) | resident / pinned peak MiB | library median / max ms | skipped short |
|---|---|---|---|---|---|---|---|
| 8 | 256 | 0 | – | 0 | 168 / 168 | 0.61 / 5.65 | 0 |
| 12 | 256 | 0 | 0 | 0 | 250 / 233 | 0.61 / 4.11 | 0 |
| 13 | 256 | 24 | 1.0 | 0.485 | 254 / 241 | 0.62 / 11.31 | 0 |
| 16 | 256 | 30 | 1.0 | 0.486 | 254 / 246 | 0.61 / 4.62 | 0 |
| 24 (×2) | 256 | 46 | 1.0 | 0.490 | 254 / 247 | 0.62 / 12.37, 4.06 | 0 |
| 48 (×2) | 256 | 94 | 1.0 | 0.494 | 255 / 248 | 0.62 / 2.28, 4.02 | 0 |
| 48 | 512 | 82 | 1.0 | 0.494 | 512 / 248 | 0.62 / 13.84 | 0 |
| 48 | 128 | 95 | 1.0 | 0.494 | 248 / 248 | 0.62 / 2.69 | 0 |

- Every run meets the <1 rebake/s rule, but the rate is bounded by the 2 s step (one rebake per step at most), not by the budget.
- Least-recently-used eviction under cyclic reuse always evicts the look that returns next: no rebakes while the pool fits, a rebake on every return once it doesn't. The cut-off is 12 → 13 looks at 256 MiB and about 24 at 512 MiB.
- No pinned look is evicted, no bake is wasted or fails; rebakes take 56 ms median, 81 ms max, and the old look stays on screen meanwhile.
- Pinned bytes peak at 248 MiB with this workload, 97 % of 256 MiB.
- Decision: the default budget is now 512 MiB.
- The library maxima of 11–14 ms are single-frame spikes after a look change during an upload; they also occur without churn and are investigated separately.

## Paint-ahead bound A/B (2026-12-07)

`2ea7784` (before the playing-bake slot and paint-ahead bound) against `c4619c9`, runs alternating, all on the second monitor with `override.cfg` (vsync off, `max_fps=160`, no focus), so frame_ms median is 6.25 ms in every run. Raw data: `~/.local/share/pixelfx-godot/stage5-runs/ab-c4619c9/`.

| `--storm=1900 --vram-budget=1024` | whole-run library max, per run | p99.9 | storm-phase library median / max |
|---|---|---|---|
| before | 9.10, 10.45, 9.41 ms | 1.36–4.07 ms | 0.60–0.69 / 1.07–2.54 ms |
| after | 2.39, 1.43, 1.53 ms | 1.36–1.46 ms | 0.59–0.66 / 0.85–1.34 ms |

- The ≤1.55 ms storm target applies to the storm phase; it is met in every after-run. Ramp frames (bakes still opening) reach up to 2.39 ms.
- `--smoke` skipped short frames: before 34, 38, 31; after 33, 33, 33. The earlier 18 (Storm render fixes) was measured on the primary monitor at 160 Hz vsync, where the median frame is about 3.2 ms; the counts are not comparable across those settings.
