# upload: batched vs per-frame upload

## 1. Question and answer
Does uploading several finished frames per call beat one `texture_update` per frame? What upload API shape and per-game-frame budget should `pixelfx-godot` use?

**Answer:** No. Batching cuts `texture_update` calls by about 4× (4.1 → 0.7–1.4 per frame), but main-thread cost stays the same within noise: about 10 GB/s on both routes, so roughly 0.1 ms per MiB. The cost is copying bytes, not per-call overhead. Keep route A, one frame per call, and set the budget in **bytes**: **8 MiB per game frame (≈0.8 ms)**. A set's first frame is always admitted. The uploader API should take **one frame**. Batching gains nothing that would justify a batch API. On Compatibility, per-frame `texture_2d_create` costs about 4× as much per byte as RD. A burst without a budget caused a 101–114 ms hitch, so the same byte budget is mandatory there.

## 2. Method
Machine: Ryzen 7 7800X3D (16 threads), RX 6900 XT, CachyOS, Wayland, Godot 4.7.2. Vulkan Forward+ runs on RADV; Compatibility runs on OpenGL 4.6 radeonsi. The frame rate is capped by the display at 6.25 ms (160 Hz). Painting uses rayon workers; uploads run on the main thread, which also renders because Godot uses single-threaded rendering by default. Build: `cargo build --release`. `target/debug/libgame.so` is a symlink to the release `.so`, so the editor binary loaded optimized code. Every run held `/tmp/pfxm/gpu.lock`. Builds from other agents could still overlap; b-ten rep 0, with a single 8.45 ms max, is the one outlier seen.

Changes, in worktree `/tmp/pfxm/upload`. Patch: `/tmp/pfxm/reports/upload.patch` (the prototype diff plus mine; `fxbake.rs` and `um.rs` are appended whole):
- `rust/src/um.rs` (new): recorder controlled by environment variables.
  - Turned on with `UM_OUT`; route and workload chosen with `UM_ROUTE=a|b` and `UM_WORK=big|ten|storm`.
  - Writes one row per game frame to `frames.csv`: take-in ms, frames taken in, upload calls, bytes, frame dt, and viewport render CPU/GPU ms.
  - Writes one row per set to `sets.csv`, with time from request to last frame resident.
  - Exits after `UM_QUIT_MS`.
- `fxbake.rs`:
  - **Route A** is the unchanged prototype path. Per layer per frame, `texture_update` writes a w×h scratch texture, then `texture_copy` moves it into the frame's atlas cell. The sheet is a single-layer 2D atlas, not a texture array.
  - **Route B** (`upload_batch`, `take_in`): each entry takes up to 16 waiting frames at a time. Per layer, it packs them into vertical strip scratch textures of 2^i frames (w × h·k). Strips are made lazily; packing is a plain concatenation. Each strip gets one `texture_update`, then one GPU `texture_copy` per frame into its cell. Strip sizes are powers of two because `texture_update` must replace a whole layer.
  - **Compatibility route** (`Compat`):
    - On request, it makes one sheet per layer with `Image::create_empty` + `texture_2d_create`. The first frame is painted on the main thread.
    - While the set streams, every frame of every layer goes through `Image::create_from_data` + `texture_2d_create` into its own small texture.
    - When the set is whole, the main thread assembles the atlas per layer, calls `texture_2d_update` on the sheet, and frees the small textures.
    - Not drawn: the game plays the disk sheets meanwhile. Hooked in `Vfx::baked`.
  - No budget during streaming (the prototype default) unless `--fx-upload-ms=1` is set (runs marked `b1`).
- `vfx.rs`: workloads start 3 s in (`UMTRIGGER`), after the loadout's bakes ahead have finished. `big` is one Cannon blast at radius 144: 50 frames, 4 layers, 1344×1176 sheet per layer, not the ~160 frames the brief estimated. `ten` is 10 different (kind, radius) blasts in the same frame. `storm` waits until 3 s as well.

Command, 3 reps of each configuration (`/tmp/pfxm/reports/upload-data/run.sh`):
```
UM_OUT=… UM_ROUTE=a|b UM_WORK=big|ten|storm UM_QUIT_MS=6000|11000 flock /tmp/pfxm/gpu.lock \
  godot --path godot [--rendering-driver opengl3] -- --test --loadout=empty --seed=7 --fx-stats \
  [--fx-storm=300 --fx-storm-looks=6] [--fx-upload-ms=1]
```
Analysis: `analyze.py` → `summary.md`. For `big` and `ten`, the window is the first 1000 ms after the trigger; for `storm`, from the trigger to the end of the run (8 s).

## 3. Results
Each cell is the median over 3 runs / the worst of the 3. "Upload ms" counts only game frames that took frames in.

| config | upload ms median | upload p99 | upload max | frames/game frame (median, max) | ms per frame (4 layers) | calls per frame | request→resident median | request→resident max | game dt p99 | game dt max | GPU ms median |
|---|---|---|---|---|---|---|---|---|---|---|---|
| A big | 0.20 / 0.34 | 0.86 / 1.00 | 0.86 / 1.00 | 4.5, 19 | 0.046 | 4.1 | 37.9 / 62.5 | 37.9 / 62.5 | 6.7 / 10.1 | 9.5 / 10.5 | 0.11 |
| B big | 0.27 / 0.29 | 0.90 / 0.99 | 0.90 / 0.99 | 5.5, 23 | 0.048 | 1.4 | 37.8 / 37.9 | 37.8 / 37.9 | 6.8 / 8.9 | 9.4 / 9.6 | 0.16 |
| Compat big | 2.73 / 4.29 | 3.5 / 9.6 | 3.5 / 9.6 | 10, 31 | 0.14 | 4.2 | 40.2 / 103 | 40.2 / 103 | 9.0 / 12.7 | **31.6 / 75** | 0.16 |
| A ten | 2.20 / 2.59 | 3.55 / 3.57 | 3.55 / 3.57 | 90, 216 | 0.022 | 4.1 | 8.4 / 8.8 | 29 / 33 | 8.9 / 9.4 | 10.8 / 11.6 | 0.21 |
| B ten | 1.64 / 1.74 | 2.61 / 8.45 | 2.61 / 8.45 | 60, 207 | 0.020 | 0.9 | 8.4 / 8.4 | 34 / 39 | 9.0 / 9.4 | 9.5 / 17.1 | 0.25 |
| Compat ten | 28.9 / 34.4 | 28.9 / 34.4 | 28.9 / 34.4 | 350, 350 | 0.083 | 4.2 | 71 / 72 | 96 / 114 | 9.4 / 9.5 | **101 / 114** | 0.17 |
| A ten, 1 ms budget | 1.01 / 1.01 | 1.04 / 1.05 | 1.04 / 1.05 | 55, 96 | 0.020 | 4.1 | 31.9 / 35.0 | 46 / 49 | 6.4 / 9.4 | 9.4 / 9.4 | 0.25 |
| B ten, 1 ms budget | 1.10 / 1.19 | 1.48 / 1.57 | 1.48 / 1.57 | 45, 96 | 0.020 | 0.7 | 22.6 / 25.6 | 44 / 48 | 7.4 / 9.3 | 9.4 / 9.6 | 0.20 |
| A storm | 0.23 / 0.24 | 1.41 / 1.43 | 1.41 / 1.43 | 8, 42 | 0.022 | 4.1 | 12.8 / 12.9 | 63 / 63 | 9.4 / 9.5 | 9.9 / 12.8 | 1.10 |
| B storm | 0.24 / 0.28 | 1.47 / 1.54 | 1.54 / 1.79 | 8, 42 | 0.025 | 1.1 | 12.9 / 19.5 | 64 / 101 | 9.4 / 9.5 | 9.5 / 12.0 | 1.10 |
| Compat storm | 0.97 / 1.00 | 3.8 / 3.8 | 3.8 / 3.8 | 14, 49 | 0.071 | 4.2 | 9.4 / 10.1 | 66 / 69 | 8.9 / 9.4 | 25 / 32 | 0.52 |
| A storm, 1 ms budget | 0.24 / 0.25 | 1.04 / 1.06 | 1.04 / 1.06 | 10.5, 48 | 0.023 | 4.1 | 12.9 / 12.9 | 64 / 64 | 6.6 / 6.8 | 9.4 / 9.5 | 1.10 |
| B storm, 1 ms budget | 0.26 / 0.32 | 1.19 / 1.22 | 1.19 / 1.22 | 9, 12 | 0.025 | 1.0 | 13.0 / 13.0 | 64 / 64 | 9.4 / 9.4 | 9.5 / 9.6 | 1.10 |

Upload throughput is total bytes ÷ take-in ms, per run:

| route | GB/s (3 runs per workload) |
|---|---|
| A | big 10.1 / 7.6 / 10.5; ten 7.4 / 7.9 / 9.2; storm 11.0 / 10.8 / 10.8 |
| B | big 10.3 / 8.7 / 9.6; ten 4.7 / 8.7 / 9.5; storm 6.8 / 9.8 / 9.6 |
| Compat | big 5.9 / 2.6 / 6.3; ten 4.4 / 3.6 / 4.3; storm 6.7 / 6.6 / 6.5 |

Compatibility costs per set:
- Request: 1.4–10.5 ms, which covers creating empty sheets of 720²–1344×1176 ×4 layers plus painting the first frame.
- Assembly + `texture_2d_update`: 2.2–7.1 ms (worst: 50 frames, 4 layers, 1344×1176).

## 4. Design implications
- **Route:** use A, one `texture_update` into a scratch texture plus a GPU `texture_copy` into the cell. B gives the same ms (−25% median on `ten`, but no better p99) and adds strip textures and packing. A staging buffer (C) would add another memcpy of the same bytes.
- **API:** the uploader takes **one frame** (`fn upload(&mut self, set, frame_index, layers: &[&[u8]])`). The scheduler calls it in a loop and charges bytes against the budget. A batch API is not worth having.
- **Budget:** measure it in bytes, not ms. Cost is linear in bytes (~0.1 ms/MiB on RD), and counting bytes avoids reading a clock for every frame.
  - Default **8 MiB per game frame** (~0.8 ms on this machine), with each new set's first frame always admitted.
  - Under the 1 ms budget, request-to-resident stays at tens of ms, not seconds: `ten` median 32 ms (A) against 8 ms unbudgeted, and no change in `storm`.
  - Unbudgeted `ten` peaked at 23 MiB / 3.6 ms in one frame. That is tolerable on Vulkan but is the bound the budget exists for.
  - The PoC's 1.8 s lateness (1500 blasts/s, 408 sets) was not reproduced at this load.
- **Compatibility:**
  - Per-frame small textures cost about 3–4× per byte compared with RD (0.07–0.14 ms per 4-layer frame).
  - Without a budget, a 10-look burst means a **29–34 ms** main-thread stall and a 101–114 ms game frame, so the byte budget must apply there too, ≈2–3 MiB per frame for the same ms.
  - Do **not** create empty sheets at request time. On Compatibility, the request frame alone measured 31–75 ms of dt against ~10 ms on Vulkan, most of it outside my timers. Create the sheet at completion instead, with `texture_2d_create` from the assembled image.
  - Run atlas assembly (2–7 ms, a plain memcpy) on the worker thread that holds the frames, so the main thread only makes the texture.

## 5. Caveats / not measured
- **C (staging buffer + GPU copy):** not built. RenderingDevice 4.7 exposes no buffer→texture copy (`buffer_copy`, `buffer_update`, `texture_copy` and `texture_update` only; checked in the generated `rendering_device.rs`). C would need a compute shader that writes the image from a storage buffer. `buffer_update` performs the same memcpy into staging memory, so [INFERENCE] C cannot beat ~10 GB/s either.
- B's budget check happens only between batches of up to 16 frames, so one batch can overshoot the budget by up to 16 frames of bytes.
- Compatibility textures are made but not drawn, so draw cost and GL driver work deferred to rendering are only partly captured. The 31–75 ms request-frame dt is unattributed: my timers cover only 4–10 ms of it ([INFERENCE]: GL texture allocation of the empty sheets).
- At 6.25 ms vsync, game frame time hides most differences. GPU render time (viewport measurement) is the same across A and B. Upload GPU cost (the `texture_copy` work) is not separately measurable through `RenderingServer`.
- The `big` set is 50 frames, not ~160. No 160-frame effect was found at the largest game radius.
- Request-to-resident includes painting time on worker threads, which dominates `big` (~38 ms).
- Data: `/tmp/pfxm/reports/upload-data/<config>-<rep>/{frames.csv,sets.csv,log.txt}`, `summary.md`.
