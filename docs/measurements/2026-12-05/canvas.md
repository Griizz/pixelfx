# canvas: what the 18–19 ms render-thread batch is

## 1. Question and answer
In the guard runs, one render-thread batch per run took 18–19.5 ms. The hypothesis was that creating and clearing whole uncropped canvases at bake begin caused it. What is that batch?

**Answer:** The hypothesis is wrong. The batch is **348 `texture_update` calls carrying 76.9 MiB**, which take 14.9–16.6 ms of the 17–19 ms. Those 348 updates are all frames of one baked-ahead, cropped 4-layer set (79.5 MiB cropped), uploaded in a single game frame. Create (8 ops) costs 0.06–0.13 ms and Clear (4 ops) about 0.002 ms in that same batch. Removing the clear or warming up at startup leaves the batch unchanged.

The real cause is the `AHEAD_MS` budget. It measures main-thread time, and on the render route queuing an op costs almost nothing, so the budget never stops intake. Every frame of a set waiting for upload goes into the next batch.

A per-frame **byte** budget fixes it. At 8 MiB per frame the worst batch drops to 3.1–3.5 ms, with identical screenshots.

Full-canvas streaming is not the cause, so the "stream into full canvas, repack later" decision is not reopened on these grounds. Its GPU memory cost is a separate question; see caveats.

Upload cost under `separate` (Update + Copy, measured on the render thread): **0.13 ms/MiB median, 0.24 ms/MiB p99** (n = 354 batches with at least 1 MiB).

## 2. Method
- **Machine and stack:** cachyos-desktop, RX 6900 XT (RADV), Vulkan Forward+, Godot 4.7.2. The build uses the dev profile, which this crate sets to `opt-level = 3`, so the editor loads optimized `target/debug/libgame.so`. `experimental-threads` is on, from the guard patch.
- **Locking:** every run held `flock /tmp/pfxm/gpu.lock`. I was the only agent running, and all repeats agree to within about 1 ms.
- **Command** (`canvas-data/run.sh`), which is the guard workload plus my flags:
  ```
  godot --path ../godot --render-thread <safe|separate> --fixed-fps 60 --quit-after 1000 -- --test --loadout=empty --seed=7 --fx-storm=120 --fx-storm-looks=8 --fx-bake=layers --fx-stats --fx-route=render --fx-shot-dir=<dir> [--fx-canvas=noclear|warm] [--fx-upload-mib=8]
  ```
- **Changes** (`canvas.patch`, on top of the guard patch):
  - `fxbake.rs` `run()`: each op kind (Create, Clear, Update, Copy, Free) is timed separately into `OpStats`, recording count, bytes or texels, total ms and the slowest single op.
  - `Batch::invoke`: prints one CSV line per batch: `FXB,no,frame,total_ms,` followed by 5×(n, units, ms, max). Batches over 2 ms also get a `FXSLOW` line naming their causes.
  - Causes are recorded in `stream()` (key, size, frames, layers, MiB) and in `cut()` (layers, MiB), and travel with the batch.
  - `--fx-canvas=noclear` skips `texture_clear`.
  - `--fx-canvas=warm`: the startup probe batch creates a 4096² canvas, clears it, copies a frame into it and frees it.
  - `--fx-upload-mib=N`: `take_in` stops once N MiB of `Update` bytes are queued in this game frame. This is a byte budget on top of the existing ms budget.
  - `spread` is parsed but not implemented. It was not needed, because creation is not the cost.
- **Summary script:** `canvas-data/summ.py`. The table is in `canvas-data/table.txt`.
- **Screenshot comparison:** frames 300, 600 and 900 of each run, exact pixel diff against `separate-base-1`.

## 3. Results
The worst batch of each run, broken down by op kind:

| config | runs | worst batch ms (per run) | Update in worst | Create in worst | Clear in worst | Copy in worst | batches > 2 ms | screenshots |
|---|---|---|---|---|---|---|---|---|
| separate, base | 3 | 18.24 / 18.43 / 18.89 | 348 ops, 76.9 MiB, 16.0–16.6 ms | 8 ops, 21.1 Mtexel, 0.07–0.13 ms | 4 ops, 20.8 Mtexel, ≈0.002 ms | 348 ops, 0.07 ms | 4–5 | identical |
| safe, base | 3 | 16.94 / 17.06 / 17.72 | same 348 ops, 14.9–16.2 ms | 0.06–0.07 ms | ≈0.002 ms | 0.06 ms | 4–5 | identical |
| separate, noclear | 1 | 18.28 | 16.27 ms | 0.07 ms | – | 0.07 ms | 4 | identical |
| separate, warm-up at startup | 1 | 17.70 | 15.34 ms | 0.10 ms | ≈0.002 ms | 0.07 ms | 4 | identical |
| **separate, 8 MiB/frame byte budget** | 3 | **3.11 / 3.18 / 3.49** | 36 ops, 8.0 MiB, 1.7–1.8 ms | 0 | 0 | 0.01 ms | 2–3 | identical |

- **Cause of the slow batch:** in all runs it is `batch 44, frame 46–47, causes [cut:4L=79.5MiB]`. One bake ahead finished painting, and all its frames were taken in that frame.
- **Streamed canvases:** the whole-canvas sheets (for example `swarm_pod_r10@72`, 168×168 px × 50 frames × 4 layers = 24.1 MiB uncropped) appear in batches 0–2, at 2.5–5 ms. Those batches are also dominated by Update (2.3–4.7 ms). Their Create + Clear costs ≤0.1 ms.
- **The 8 MiB run's worst batch** is 3.1–3.5 ms, but its ops account for only about 1.85 ms. It contains 4 Frees and no recorded cause. I did not isolate the remaining ≈1.3 ms (see caveats).
- **Batch count:** the byte budget spreads the work over 56 batches instead of 51. The median batch rises from 0.6 to 1.0 ms. Total work stays the same.

Update + Copy cost on the render thread, in ms per MiB uploaded, over batches with at least 1 MiB:

| set | n | median | p99 | max |
|---|---|---|---|---|
| separate, all runs | 354 | **0.130** | **0.241** | 0.258 |
| separate, base | 125 | 0.126 | 0.222 | 0.252 |
| separate, 8 MiB budget | 147 | 0.140 | 0.254 | 0.258 |
| safe, base | 124 | 0.120 | 0.244 | 0.266 |

Copy is negligible: about 0.0002 ms per op. Nearly all of this cost is `texture_update`, which is the CPU staging copy.

## 4. What it means for the design
- **Keep full-canvas streaming** as far as this question goes. Creating and clearing whole canvases costs ≤0.13 ms of render-thread CPU per batch, even for 84 MiB of new textures. None of the alternatives (no clear, crop-sized creation, spreading creation) is needed to fix the hitch. `noclear` and `warm` were measured and change nothing. I did not build crop-sized or spread creation, because the term they target is already about 0.1 ms.
- **The upload budget must count bytes queued per game frame, not main-thread ms.** On the render route the ms budget is blind: queuing is free, so it lets a whole set through. In `safe` it is just as blind, because the batch runs after `pump`'s clock has stopped.
  - API shape: `upload_budget_bytes` per game frame, applied in `take_in`, covering both shown and ahead entries.
  - Default: **8 MiB**, which gives about 1.8 ms of Update ops in practice.
  - Starting value for an adaptive budget: **0.13 ms/MiB**, or 0.25 ms/MiB conservatively (p99). For example, a 2 ms render-thread target means about 15 MiB at the median rate or 8 MiB at the p99 rate. Adapt it from the measured batch time, which the batch already knows on the render thread.
- **Keep the first-frame exception**, letting a streamed (shown) bake's first frame through regardless of budget. A shown effect should not wait on bytes from bakes ahead `[INFERENCE]`.

## 5. Caveats
- **GPU time is not measured.** All timings are CPU time on the thread that runs the batch. `texture_clear` costs about 2 µs of CPU, but that is only recording the command. Its GPU cost and the GPU memory of full canvases (733 MiB uncropped vs 349 MiB cropped for this workload, from the bake report) are not covered here. Earlier evidence of full-sheet clear hitches (memory notes: 18–19 ms) is explained by this run as Update bytes, not clears. Clears on the Compatibility renderer were not tested (no RenderingDevice).
- **About 1.3 ms of the 8 MiB worst batch is unaccounted for.** It is in the batch total but not in any op timer. Candidates are `get_rendering_device`, the `MEASURE` lock, and dropping the ops' `Vec`/`Arc` slots. I did not isolate it.
- **The workload** is the guard storm at fixed fps 60 for 1000 frames, 1 run each for noclear and warm. Their worst batches fall inside the base spread, so I did not repeat them.
- **Errors per run (1–3) are not caused by fx:**
  - `finalize … render thread` and `2 resources still in use` occur at shutdown, as guard found.
  - Some `separate` runs log `p_image.is_null()` in `texture_storage.cpp:1617`. This is printed at startup, before any fx batch.
