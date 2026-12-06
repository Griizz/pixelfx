# burst: 20 new looks in one frame next to the game's own work

## 1. Question and answer
When about 20 looks change in one game frame, how does a dedicated bake pool behave next to the game's projectile and simulation work? What should the default pool size be, and do bursts degrade by skipping frames or by stalling the game frame?

**Answer:** Use a dedicated pool of **4 threads**: half the physical cores on this 8-core/16-thread CPU, or `max(2, logical_cores / 4)` as a rule [INFERENCE: measured on one machine only]. At 4 threads the burst is fully resident in ≤100 ms, and the game's simulation step does not slow down.

- **Short effects:** with the prototype's first frame painted on the main thread, none of their frames are skipped. With the first frame painted on a worker, each skips 1 frame.
- **Worst main-thread cost:** 8.2 ms in the burst frame (first frame on main), 2.0 ms (first frame on worker), and at most 4.8 ms in the frames after it.
- **What causes the stall:** the main thread, not the pool. It comes from (a) painting 20 first frames and creating ~80 textures synchronously, and (b) streamed frames, which `pump` uploads with no budget, so a bigger pool means a bigger upload spike.
- **Shared vs dedicated pool:** the game runs nothing on rayon today, so a shared global pool works and behaves like a dedicated 16-thread pool. A dedicated pool is still needed to cap concurrency: at 8 or more threads (and with the global pool) the burst frame and the frames after it cost more than at 4 threads.

## 2. Method

### What the game runs on rayon
- **Game:** nothing. `battle.step` (targeting, projectiles, strikes) is single-threaded on the main thread. The only `rayon` users in `rust/src` are `fxbake.rs` `stream` and `paint`, through `rayon::spawn` on the global pool.
- **Prototype:** each bake is one `spawn` task that paints frames in order (sims are sequential), so there is no parallelism within a look. Parallelism comes only across looks.

### Changes (patch: `/tmp/pfxm/reports/burst.patch`)
The patch is the whole worktree diff, prototype included. My additions:

- **`fxbake.rs`:**
  - `static POOL: OnceLock<Option<ThreadPool>>`, `set_pool(n)` and a private `spawn()` replace both `rayon::spawn` calls (`--fx-pool=N`; `--fx-pool=global` or no flag uses the global pool).
  - `FIRST_ON_WORKER` (`--fx-first-on-worker`): `stream` skips painting frame 0 on the main thread.
  - `Look` log per streamed bake: main-thread ms to begin it, ms to its first frame resident (set in `stream` or in `take_in` when `ready == 1`), and ms to the whole set resident (set in `pump`).
- **`vfx.rs`:**
  - `Vfx::burst(field)` starts 22 effects in one frame, 20 of them new looks the loadout never `require`d: 11 explosions of weapons not equipped at 45–144 world-px radius, two detonator sizes, freeze, execute, overload, launch, fork, boomerang turn and hive, plus core destroyed, pierce and ricochet, which were already resident. All go through `get()` → `stream()`, so playback starts at spawn and frames not ready are held, not shown.
  - `Effect::track` and `Track` record, for each animation frame of a burst effect, whether it came due and whether it was resident at any game frame while due. A frame due but never resident counts as **skipped**.
  - `Sheet::wanted` in `sheets.rs` returns the unclamped frame due.
- **`lib.rs` and new `bench.rs`:**
  - `--bench=<prefix>` records a CSV row per frame: interval between `process` calls, `process` ms, `draw` ms, `battle.step` ms, `vfx.play` ms (pump and uploads), burst ms, enemies, projectiles, effects.
  - The core is kept at full HP. `--bench-start=<s>` starts the test-mode clock late, for a high spawn rate and HP. `--fx-burst=<s>` sets the burst time. `--bench-quit=<s>` writes `-frames/-looks/-tracks.csv` and quits.
- **Analysis:** `/tmp/pfxm/reports/burst-data/analyze.py` writes `summary.csv`. The steady window is the 2 s before the burst; the burst window is the 2 s from the burst frame. Main-thread time per frame is `process` + `draw`.

### Setup
- **Machine:** AMD Ryzen 7 7800X3D (8 cores / 16 threads), RX 6900 XT, CachyOS, Wayland.
- **Engine:** Godot 4.7.2, Vulkan Forward+.
- **Thread model:** Godot default, rendering on the main thread.
- **Build:** `cargo build` (dev profile) with the repo's `[profile.dev] opt-level = 3`, so `target/debug/libgame.so` is optimized code. Debug assertions and overflow checks are on.
- **V-Sync:** asking for V-Sync off fell back to on ("Disabled is not available" on Wayland), so intervals are quantized to 6.25 ms (160 Hz). Main-thread ms is the main metric; intervals only show overruns.

Command, with each run serialized by `flock /tmp/pfxm/gpu.lock`:
```
cd /tmp/pfxm/burst/rust && flock /tmp/pfxm/gpu.lock timeout 110 godot --path ../godot -- --test --seed=7 \
  --loadout=machine-gun,shotgun,swarm-pod,ricochet,splitter,orbiter --fx-storm=60 --fx-storm-looks=8 \
  --bench=$D/<name> --bench-start=3000 --fx-burst=6 --bench-quit=9 --fx-pool=<global|1|2|4|8|12|16> \
  [--fx-first-on-worker] [--fx-upload-ms=2]
```
Load at the burst: about 615 enemies, 16–25 projectiles, ~250 effects playing (a storm of 60 blasts/s over 8 looks), 6 weapons. Scripts are `sweep.sh` and `sweep2.sh`. Each configuration ran 3 times (12 threads ran 4 times, see below).

## 3. Results

Each cell is the median of the runs, then the worst run in brackets. "Burst frame" is the main-thread ms of the frame that started the 20 looks. "After" is the max main-thread ms over the next 2 s, excluding the burst frame. Steady state across all runs: main-thread median 0.42–0.46 ms, p99 ≈1.1–1.2 ms, max ≤3.2 ms. Steady interval max is ≤9.5 ms in all but two runs (10.1 and 11.5 ms).

### Prototype behaviour (first frame painted on the main thread, uploads not budgeted)
| pool | burst frame ms | after, max ms | interval max ms | step ms med (max) | first frame resident, max ms | whole set resident, max ms | frames shown/due (all) | short effects (≤20 frames) shown/due |
|---|---|---|---|---|---|---|---|---|
| 1 | 5.5 (5.6) | 1.9 (2.0) | 9.5 (9.5) | 0.09 (0.17) | 0.8 | 260 (265) | 617/694 | 101/146 |
| 2 | 5.7 (5.8) | 2.1 (2.2) | 9.0 (9.4) | 0.09 (0.26) | 0.7 | 141 (147) | 666/694 | 128/146 |
| **4** | **6.4 (8.2)** | **4.3 (4.8)** | **10.6 (11.2)** | 0.09 (0.16) | 0.9 | **85 (91)** | **694/694** | **146/146** |
| 8 | 5.8 (7.3) | 9.0 (10.4) | 17.2 (19.1) | 0.09 (1.24) | 0.8 | 62 (64) | all | all |
| 12 (4 runs) | 6.4 (6.9) | 7.6 (30.4) | 15.0 (43.6) | 0.09 (0.26) | 0.7 | 62 (71) | all | all |
| 16 | 9.3 (11.7) | 6.3 (8.9) | 18.4 (19.7) | 0.09 (1.57) | 0.8 | 62 (63) | all | all |
| global (16) | 9.9 (10.5) | 6.9 (8.2) | 16.3 (18.4) | 0.09 (0.20) | 0.9 | 57 (63) | all | all |

### First frame painted on a worker (`--fx-first-on-worker`)
| pool | burst frame ms | after, max ms | interval max ms | first frame resident, median/max ms | whole set resident, max ms | all shown/due | short effects shown/due |
|---|---|---|---|---|---|---|---|
| 1 | 1.4 (1.5) | 1.8 (1.8) | 9.4 (9.4) | 218 / 268 | 269 | 599/694 | 92/146 |
| **4** | **1.9 (2.0)** | **3.9 (4.7)** | **9.4 (10.2)** | 51 / 65 | 100 | 680/694 | **137/146**: 1 frame of each short effect skipped |
| global | 2.5 (2.6) | 6.8 (7.5) | 14.9 (14.9) | 1.0 / 8.8 | 63 | all | all |

### Upload budget on streamed frames (`--fx-upload-ms=2`, first frame on main)
| pool | burst frame ms | after, max ms | `vfx.play` max after, ms | interval max ms | whole set resident, max ms | skipped |
|---|---|---|---|---|---|---|
| 4 | 5.7 (5.8) | 2.8 (5.2) | 2.05 | 10.3 (10.8) | 85 | 0 |
| 16 | 10.3 (11.6) | 2.9 (3.2) | 2.08 | 18.1 (19.9) | 76 | 0 |

### Observations
- **The game's own work is unaffected.** `battle.step` median is 0.07–0.08 ms steady and 0.09 ms during the burst at every pool size. Its maxima (1.2–1.6 ms in single runs at 8 and 16 threads) are outliers. Rendering, not simulation, dominates the frame.
- **Where skips come from.** A frame of a burst effect is skipped only when its look waits in the pool queue behind the big explosions, which cost 45–65 ms each to paint whole. With 1 thread, the short 11–13-frame effects at the end of the FIFO lost about 5 frames each. With 4 threads and the first frame on a worker, they lost 1. With ≥4 threads and the first frame on main, none were lost.
- **Whole-set floor.** At 8 threads or more, the time to the whole set resident is about 60 ms, the cost of the longest single look painted in order. More threads cannot shorten it.
- **Larger pools cost the main thread more.**
  - Uploads: streamed frames bypass the upload budget (`take_in(streamed, self.budget)` with `budget = None`), so more threads put more frames into one game frame. `vfx.play` max after the burst: 1.3 ms (1 thread), 4.3 ms (4), 6–10 ms (8–16).
  - With a 2 ms budget the after-burst max falls to about 2.8 ms at both 4 and 16 threads, and nothing is skipped.
  - The burst frame itself also costs more at ≥16 threads or the global pool (8.5–11.7 ms vs 5.5–6.4 ms at ≤4 threads): the 20 first-frame paints on the main thread compete with 16 fresh workers on 8 physical cores.
- **Spike vs frame budget.** At 4 threads the post-burst spike stays under one 6.25 ms frame. At ≥8 threads it causes 1–2 late vsyncs (intervals of 15–20 ms).
- **12-thread outlier.** The 30 ms frame in run r2 did not recur in run r4 (7.6 ms). It is likely interference from another agent's build or run [INFERENCE].

## 4. What it means for the design
1. **Pool:** a dedicated `rayon::ThreadPool`, created by the module, with a configurable size. Default `max(2, logical_cores / 4)`, which is 4 here. Do not use the global pool: the game uses none today, but the pool size is what caps the main-thread upload and contention spike, and a game `par_iter` added later would queue behind 50–260 ms bakes [INFERENCE].
2. **Budget streamed uploads:** give streamed bakes the same per-frame upload budget (about 2 ms) as bakes made ahead. Today streamed uploads are unlimited, which is what turns a bigger pool into a stall. With the budget, the burst degrades by skipping frames, as Goal 5 requires, not by slowing the frame.
3. **Nothing synchronous at spawn:** do not paint the first frame on the main thread. At 20 looks it costs about 5 ms on its own and grows with contention (up to 11.7 ms). Paint it on a worker, which brings the burst frame to about 2 ms. Texture creation (about 80 textures for 20 looks) then makes up most of the remaining 1.4–2.6 ms. Batching texture creation or reusing pooled textures would reduce it further [not measured].
4. **Order the queue by "needed soonest":** the prototype queues in FIFO spawn order and paints each look's frames in time order, which sims require. Moving that 1 skipped frame of each short effect would need a priority queue that starts short looks before long ones, or one that alternates the first few frames across looks. Not measured, because the prototype has no queue to reorder: `ThreadPool::spawn` order is the order. [INFERENCE] With 4 threads, running the 10 short looks first would make all of them resident before their second frame is due (about 1–3 ms each to paint), at the cost of about 15 ms more latency for the explosions.

## 5. Caveats
- Runs were serialized by `/tmp/pfxm/gpu.lock`. Builds by other agents may have overlapped and are a plausible cause of the 12-thread r2 outlier; that configuration was rerun.
- One machine with 8 physical cores. The `cores / 4` rule is an extrapolation.
- V-Sync could not be turned off on Wayland, so intervals only resolve whole missed vsyncs at 160 Hz.
- Render-thread and GPU time were not split out; they are inside the interval, not inside main-thread ms. Thread model is Godot's default single-threaded rendering, so `RenderingDevice` calls ran on the main thread.
- 20 looks were requested, but 3 of the 22 burst effects (core destroyed, pierce, ricochet) were already resident. The logs show 19 new looks per run, sometimes 20, when another one also began during the burst window.
- `worker-4-r3` hit the 110 s timeout at quit, after its CSVs were written. The data is complete.
- The `--fx-first-on-worker` sweep covered only pool sizes 1, 4 and global. The `--fx-upload-ms=2` sweep covered only 4 and 16.
- Raw data is in `/tmp/pfxm/reports/burst-data/`: per-run CSVs and logs, plus `summary.csv`.
