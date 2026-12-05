# rsfwd: the RenderingServer upload route on Forward+ (Vulkan)

## 1. Question and answer
**Q.** Does the RS route (plain `RenderingServer` calls on the main thread, compat.md mode **A**) meet the design's Non-Functional Requirement limits on Forward+ under `--render-thread safe` and `separate`? If it does, the RD route, its repack and probably `experimental-threads` can be deleted.

**Answer: No.** Mode A, unchanged, fails 3 of the 5 limits in both thread models:
- **Burst frame:** 6.3 ms against a 2.5 ms limit. 5.0 ms of it is first-frame painting on the main thread, which the prototype also does on the RD route.
- **Later frames:** 18.5–20.5 ms against 6.25 ms, because several sheets are created in one pump.
- **Upload batch:** ≤4.3 ms against 4 ms in storm and 20.5 ms in burst.

I also ran a variant that adds the two rules the design already specifies: the first frame painted on a worker, and sheet bytes charged to the 2 MiB/frame budget one layer at a time. That variant passes the burst-frame, storm, effect-CPU and error limits. It still fails the **4 ms batch limit in the burst: 5.2–6.3 ms**, and once in 6 runs the later-frame limit (6.33 ms in `separate`). The cause is a single layer sheet of 35.2 MiB, the 3200×2880 core-destroyed set, which one RS call must create whole: `Image::create_from_data` takes 2.4–4.5 ms and `texture_2d_create` 1.4–2.8 ms.

**`separate` gives the RS route nothing.** Godot 4.7.2 runs `texture_2d_create` on the *calling* thread whenever the renderer is RD-based. Source: `rendering_server_default.h` `FUNCRIDTEX1`; `RendererCompositorRD::can_create_resources_async()` returns `true`. So every byte of upload stays on the main thread in both models, and the measured costs match within noise. Only `free_rid` is deferred to the render thread (0.16 → 0.02 ms per completion). On the same workloads the RD route in `separate` uses ≤0.18 ms of main-thread time per frame.

- **Threads:** no RS code path needs `experimental-threads`. A build without the feature ran RS burst, big and storm in both models with no panic, no module error and pixel-identical output.
- **Errors:** RS calls from the main thread under `separate` raise no `ERR_RENDER_THREAD_GUARD`. Output is pixel-identical to RD (0 of 82,896 drawn px differ).
- **VRAM:** RS holds the same sheet bytes per set as RD. At completion it briefly holds the small textures and the sheet together, about 2× the set (48.2 MiB for the 24.1 MiB `big` set) until `free_rid` runs.

## 2. Method
**Machine:** Ryzen 7 7800X3D (16 threads), RX 6900 XT, CachyOS, Wayland, 3840×2160 window at 160 Hz. Vsync could not be turned off, so frame dt is quantized to 6.25 ms.

**Engine:** Godot 4.7.2.
- Forward+ on Vulkan 1.4.363 (RADV NAVI21), the default driver.
- Compatibility (`--rendering-driver opengl3`) for the GL check.
- Thread model set with `--render-thread safe|separate`.

**Build:** `cargo build` (dev profile, opt-level 3), loaded from `target/debug/libgame.so`. Optimized code.

**Locking:** every Godot run held `/tmp/pfxm/gpu.lock`. Builds by other agents may have overlapped the runs. All repetitions agree closely (see the median/worst pairs), so no run was repeated.

**Rayon:** global pool (16 threads), as in compat and guard.

**Worktree:** `/tmp/pfxm/rsfwd`, detached at `2e2147f`. Contents:
- the prototype's untracked `pixelfx/` copied in;
- `compat.patch` applied (it already contains `upload.patch`: same `Cargo.lock`…`vfx.rs` hunks plus the whole untracked files);
- `guard.patch` merged by hand for the RD render route (3 hunks rejected and redone: imports, `sheets`/`upload`/`settle`, pump completion);
- `godot/.godot` import cache copied from the prototype worktree (gitignored; without it the extension did not load).

Patch: `/tmp/pfxm/reports/rsfwd.patch` (`git diff`, then the untracked `fxbake.rs`, `fxneeds.rs` and `um.rs` whole; `pixelfx/` is the prototype's, unchanged).

**Changes** (all measurement scaffolding):
- `fxbake.rs` `FxBake::new`: returns `None` when `UM_FORCE_RS=1`, so `Vfx::bake` creates `Compat` (mode A) while `get_rendering_device()` is `Some`. Mode A is otherwise unchanged: 2 MiB/frame byte budget on streamed frames, first frame always admitted, worker-side atlas assembly, `texture_2d_create` per layer at completion, then `free_rid` of the small textures.
- `fxbake.rs`, guard merge:
  - Every RD call is an `Op`, executed through `call_on_render_thread` batches with `--fx-route=render`.
  - Route B (`upload_batch`, strips) was removed.
  - `Batch::invoke` adds its render-thread ms to the per-frame record.
  - `probe()` skips when there is no device (Compatibility) or when `UM_NO_PROBE=1`.
- Variants (env), used only for the "design rules" runs:
  - `UM_FIRST_ON_WORKER=1`: neither `Compat::get` nor `FxBake::stream` paints frame 0 on the main thread.
  - `UM_SHEET_BUDGET=1` (`Compat` mode A): finished atlases are made into sheets one layer at a time. Their bytes count against the same 2 MiB budget, and at most one layer per frame is admitted beyond it.
- `um.rs`:
  - New `frames.csv` columns: `get_ms` (a whole `Compat::get` or `FxBake::stream`), `pump_ms` (the whole pump), `submit_ms` (RD `flush`), `fx_cpu` (all `Vfx` time via `spent`), `rt_ms`, `vram_rs_mib` (`get_rendering_info(TEXTURE_MEM_USED)`), `vram_rd_mib` (`RD.get_memory_usage(TEXTURES)`), `shot`, and `mod_mib` (texture bytes the module holds at the end of the pump).
  - `rt_ms` is RD batch time on the render thread. For RS it is the wall time between two `call_on_render_thread` marks; see §5.
  - `draw_row` and the shot code moved here and are shared by both routes. Only sets finishing after the trigger are drawn.
  - A clean `SceneTree::quit()` replaces `process::exit`, so exit-time errors come from the engine, not from an abort.
  - `UM_NO_RTIME=1` skips `viewport_get_measured_render_time_*`. Under `separate` these calls synchronize with the render thread every frame (Godot warns so); the `Vfx` stats line does the same, and `vfx.rs` `tally` is gated too.
- `vfx.rs`: `UM_WORK=burst` calls `Vfx::burst`, a port of burst.patch's 22 effects: 11 blasts, 2 detonates, freeze, execute, overload, launch, core destroyed, fork, pierce, ricochet, turn and splinter, spread in a ring. They start at 3 s on a storm (`--fx-storm=60 --fx-storm-looks=8`) that runs from the start.
- `Cargo.toml`: `experimental-threads`, required by the RD render route (guard). It was off for the `rsnothr` runs.

**Commands** (`rsfwd-data/run.sh <route> <model> <work> <rep>`, plus `matrix.sh` and `matrix2.sh`):
```
UM_ROUTE=a UM_CMODE=a UM_BUDGET_MB=2 UM_RT_MARK=1 UM_RD_MEM=1 [UM_NO_RTIME=1 under separate] \
  [rs: UM_FORCE_RS=1] [rsd: UM_FORCE_RS=1 UM_SHEET_BUDGET=1 UM_FIRST_ON_WORKER=1] [none: UM_FORCE_RS=1 UM_CMODE=none]
  [rsnothr: UM_FORCE_RS=1 UM_RT_MARK=0 UM_NO_PROBE=1, built without experimental-threads] [rdw: UM_FIRST_ON_WORKER=1]
  UM_OUT=… UM_WORK=big|ten|storm|burst UM_QUIT_MS=6000|11000 timeout 90 flock /tmp/pfxm/gpu.lock \
  godot --path godot [--rendering-driver opengl3] --render-thread safe|separate -- --test --loadout=empty --seed=7 --fx-stats \
  [big/ten: nothing] [storm: --fx-storm=300 --fx-storm-looks=6] [burst: --fx-storm=60 --fx-storm-looks=8] [rd/rdw: --fx-route=render]
```

**Runs:**
- `rs` and `rd`: 4 workloads × 2 models × 3 reps each.
- `rsd` and `rdw`: burst, storm and big × 2 models × 3 reps.
- `gl` (RS mode A on opengl3): 1 rep per workload.
- `none` (module off, disk sheets only): burst safe/separate × 3, storm separate × 3.
- `rsnothr`: 1 rep of burst, big and storm in each model.
- `*-big-v`: visual runs.

**Metrics** (`analyze.py` writes `summary.md`):
- **Module main-thread ms of game frame k:** `pump_ms[k]` plus the requests made after that pump (`get_ms[k+1]`; the workload trigger runs in `update`, after `play`).
- **Burst frame:** the trigger frame.
- **Later:** the maximum over the rest of the window. The window is trigger +1 s for `big`/`ten`, +2 s for `burst`, and to the end for `storm`. Screenshot frames and the frame after each are dropped.
- **Batch:** for RD, the render-thread batch (`rt_ms`). For RS, the whole main-thread pump, because the RS route has no other batch.
- **Effect CPU:** mean `fx_cpu` per frame in the storm window.
- Each cell is the median / worst over the 3 reps.

## 3. Results

### 3.1 Pass limits
| limit | RS mode A, safe | RS mode A, separate | RS + design rules, safe | RS + design rules, separate | RD (guard), safe | RD (guard), separate | RD + first on worker, safe | RD + first on worker, separate |
|---|---|---|---|---|---|---|---|---|
| burst frame ≤ 2.5 ms | **FAIL** 6.28 / 6.38 | **FAIL** 6.35 / 6.38 | PASS 0.26 / 0.27 | PASS 0.26 / 0.26 | FAIL 4.46 / 5.12 | FAIL 4.46 / 5.79 | PASS 0.32 / 0.35 | PASS 0.34 / 0.36 |
| later frames < 6.25 ms (burst) | **FAIL** 19.94 / 20.51 | **FAIL** 18.54 / 18.76 | PASS 5.15 / 6.08 | **FAIL** 5.35 / **6.33** (1 of 3) | FAIL 7.13 / 7.33 | PASS 0.15 / 0.18 | PASS 5.62 / 5.65 | PASS 0.17 / 0.17 |
| batch ≤ 4 ms, burst | **FAIL** 19.94 / 20.51 | **FAIL** 18.54 / 18.76 | **FAIL** 5.15 / 6.08 | **FAIL** 5.35 / 6.33 | FAIL 6.56 / 6.74 | FAIL 5.15 / 5.81 | FAIL 5.08 / 5.28 | FAIL 5.44 / 5.58 |
| batch ≤ 4 ms, storm | **FAIL** 4.08 / 4.14 | **FAIL** 4.02 / 4.06 | PASS 1.31 / 1.36 | PASS 1.17 / 1.24 | PASS 1.18 / 1.29 | PASS 1.26 / 1.31 | PASS 1.16 / 1.18 | PASS 1.20 / 1.21 |
| storm effect CPU ≤ 1.55 ms (mean) | PASS 0.16 / 0.16 | PASS 0.35 / 0.37 | PASS 0.17 / 0.17 | PASS 0.37 / 0.37 | PASS 0.33 / 0.33 | PASS 1.06 / 1.06 | PASS 0.33 / 0.33 | PASS 1.04 / 1.06 |
| zero engine errors (module) | PASS 0 | PASS 0 | PASS 0 | PASS 0 | PASS 0 | PASS 0 | PASS 0 | PASS 0 |

"RD (guard)" is the guard.patch semantics: first frame painted on the main thread and streamed frames not budgeted. The design's RD route caps batches by bytes; that cap was not built here, which is why RD fails the burst batch limit.

### 3.2 Worst frames, attributed (main-thread ms per op)
- **RS mode A, burst, later frame 18.4–20.5 ms**, one pump at t≈4.17 s. Several sets complete in the same pump: `Image::create_from_data` 8.6–9.9 ms, `texture_2d_create` (sheets) 9.8–10.2 ms, `free_rid` 0.47 ms (safe) / 0.03 ms (separate). Mode A has no per-frame cap on completions.
- **RS mode A, burst frame 6.2–6.4 ms:** first-frame paint on the main thread 4.9–5.0 ms, plus small `texture_2d_create` for 20 looks × 4 layers and the `Image` wrapping (≈1.3 ms).
- **RS mode A, storm batch 4.0–4.3 ms:** one 4-layer sheet completion (`texture_2d_create` 2.2–2.4 ms, `Image` 0.9 ms) in the same pump as streamed small textures (≤1.3 ms).
- **RS + design rules, burst, 4.9–6.33 ms** (t≈4.6–4.8 s, 4 consecutive frames of 4.4–6.3 ms): one layer of core-destroyed (87 frames, 3200×2880 = 35.2 MiB per layer) per frame. `Image` takes 2.0–4.5 ms and `texture_2d_create` 1.4–2.8 ms. The byte budget cannot split a layer, and RS has no partial `texture_2d_update`. The 3.2–3.4 ms frame at t≈4.63 s is 8 small textures (2 large frames) admitted by the "first frame always" rule.
- **RD, burst:** the batch is the render-thread `call_on_render_thread` callable, 5.1–6.7 ms (no byte cap). Under `separate` the main thread pays ≤0.18 ms in every frame after the trigger.

### 3.3 Unit costs on Forward+ (main thread, from frames with only that op)
| op | safe | separate | opengl3 (this run) |
|---|---|---|---|
| small `texture_2d_create` incl. `Image` | 0.14 ms/MiB median, 0.42 p90 | 0.14 / 0.43 | 0.30 / 0.45 |
| sheet `Image::create_from_data` (from `Vec`) | 0.035 ms/MiB median (0.06–0.13 for 35 MiB) | 0.035 | 0.036 |
| sheet `texture_2d_create` | 0.099 ms/MiB median, 0.114 p90 | 0.096 / 0.101 | 0.057 / 0.079 |
| `free_rid` of a set's small textures | 0.16 ms median, 0.60 max | 0.02 / 0.05 (deferred to render thread) | 0.03 / 0.12 |

`texture_2d_create` costs the same in `safe` and `separate`. This confirms the source reading: on RD renderers the texture is created and uploaded on the calling thread.

### 3.4 All workloads (module main-thread ms; median / worst over 3 reps)
| work | route | model | trigger frame | later max | storm/window effect CPU mean | dt max | render GPU max (safe only) | module VRAM peak MiB | RD texture memory peak MiB |
|---|---|---|---|---|---|---|---|---|---|
| big | RS A | safe | 0.74 / 0.76 | 3.34 / 3.39 | 0.22 | 22.3 | 0.53 | 143.2 | 333.6 |
| big | RS A | separate | 0.72 / 0.76 | 3.20 / 3.21 | 0.22 | 22.3 | – | 143.2 | 333.6 |
| big | RD | safe | 0.59 / 0.65 | 0.77 / 0.85 | 0.04 | 9.6 | 0.42 | 229.7 | 403.4 |
| big | RD | separate | 0.54 / 0.60 | 0.03 / 0.04 | 0.03 | 9.5 | – | 229.7 | 403.4 |
| ten | RS A | safe | 2.25 / 2.26 | 2.52 / 2.61 | 0.77 | 67.6 | 0.53 | 181.7 | 416.0 |
| ten | RS A | separate | 2.27 / 2.31 | 2.38 / 2.53 | 0.78 | 67.4 | – | 181.7 | 416.0 |
| ten | RD | safe | 2.65 / 2.68 | 2.28 / 2.32 | 0.10 | 8.9 | 0.55 | 269.1 | 451.5 |
| ten | RD | separate | 1.85 / 1.88 | 0.08 / 0.09 | 0.07 | 12.5 | – | 269.1 | 451.5 |
| storm | RS A | safe | 0.71 / 0.73 | 4.08 / 4.14 | 0.16 | 23.1 | 1.38 | 249.1 | 464.0 |
| storm | RS A | separate | 0.61 / 0.68 | 4.02 / 4.27 | 0.35 | 22.9 | – | 249.1 | 467.3 |
| storm | RD | safe | 0.53 / 0.63 | 1.21 / 1.33 | 0.33 | 9.7 | 2.10 | 332.2 | 522.9 |
| storm | RD | separate | 0.56 / 0.62 | 0.61 / 0.62 | 1.06 | 9.5 | – | 332.2 | 522.9 |
| burst | RS A | safe | 6.28 / 6.38 | 19.94 / 20.51 | 1.52 | 173.0 | 0.71 | 544.9 | 1136.4 |
| burst | RS A | separate | 6.35 / 6.38 | 18.54 / 18.76 | 1.54 | 173.7 | – | 544.9 | 1136.4 |
| burst | RD | safe | 4.46 / 5.12 | 7.13 / 7.33 | 0.18 | 21.4 | 1.15 | 494.4 | 713.3 |
| burst | RD | separate | 4.46 / 5.79 | 0.15 / 0.18 | 0.31 | 18.8 | – | 497.4 | 717.3 |
| burst | module off | safe / separate | 0 | 0.01 | 0.57 / 0.62 | 162.5 / 162.0 | 0.50 | 0 | 343.6 |
| storm | module off | separate | 0 | 0.01 | 0.31 | 22.2 | – | 0 | 181.4 |

**dt.** The RS-on-Forward+ dt maxima (22–174 ms) are the game's own disk-sheet first-play path. In the RS runs the game still plays disk sheets, as in compat. The module-off runs show the same 162 ms burst hitch with zero module time. RD runs draw the baked sheets and never load those disk sheets.

**GL check** (opengl3, 1 rep) agrees with compat.md mode A:
- big completion 3.62 ms (create 2.77 + `Image` 0.80) vs 3.8 ms in compat.md;
- storm ≤4.57 ms vs ≤4.7;
- ten request 2.60 ms and completion ≤2.0 ms create vs ≤1.9;
- request dt 23.6 ms vs 23.7.

### 3.5 Errors per run
Every engine `ERROR` line in every run (logs in `rsfwd-data/*/log.txt`). All three kinds also appear with the module off (`none-*`), so they come from the engine or game, not from either route:

| error | where | count |
|---|---|---|
| `This function (finalize) can only be called from the render thread` | every `separate` run, at exit (guard.md saw it with the module off too) | 1 per run |
| `2 resources still in use at exit` | 29 of 30 storm runs, all routes and models, including `none-separate-storm` | 0–1 per run |
| `Condition "p_image.is_null() …" at _texture_2d_update` | 11 of 48 module-on `separate` runs, RS and RD alike, and 1 of 6 module-off `separate` runs. Mode A and the RD route never call `texture_2d_update` | 0–1 per run |

No run raised `ERR_RENDER_THREAD_GUARD`, a gdext panic, or any other error. The RS route's `texture_2d_create` / `free_rid` / canvas calls from the main thread under `separate` are accepted.

### 3.6 Visual
Final `shot.png` (3840×2160), row 0, which holds the trigger's Cannon r144 set with its 4 layers (box 0,0–3720,465 px, 82,896 non-black px):

| comparison | differing px |
|---|---|
| RS-on-Forward+ vs RD-on-Forward+, safe | 0 |
| RS-on-Forward+ vs RD-on-Forward+, separate | 0 |
| RS safe vs RS separate | 0 |
| RS + design rules (separate) vs RD (separate) | 0 |
| RS without `experimental-threads` (separate) vs RD (separate) | 0 |
| opengl3 RS vs Vulkan RS | 10,324 (a different renderer; filtering/blend rounding) |

`shotdiff.py` produced these; the shots are in `*-big-v/` and `rsnothr-separate-big-1/`.

### 3.7 VRAM peak
- **Module texture bytes at the end of each pump** (`mod_mib`; peak per workload above): RS 143 / 182 / 249 / 545 MiB against RD 230 / 269 / 332 / 494 MiB for big / ten / storm / burst. The totals are not like for like:
  - RD bakes the field's needs ahead (66–81 sets before the trigger, cropped).
  - The RS sidecar bakes only what is shown (8–23 sets), but streams more sets after the trigger, because it does not normalize keys: 25 vs 22 sets in burst, 17 vs 13 in storm.
- **Per set**, for the same `big` set (Cannon r144, 50 frames, 4 × 1344×1176):
  - RD holds the uncropped canvas, 24.1 MiB, from the request (+24.6 MiB measured, scratch included).
  - RS holds the small textures, growing to 24.1 MiB, while streaming. At completion it holds smalls and sheet together, **48.2 MiB [computed]**, until the deferred `free_rid` runs: within one pump in `safe`, on the render thread in `separate`. Then it holds 24.1 MiB (+27.1 MiB measured after the pump, which includes 3 more small sets).
  - RS also holds a CPU atlas copy (24.1 MiB `Vec` plus the `PackedByteArray` copy) for one frame.
  - With the sheet budget, the overlap lasts several frames (rsd burst peak 646 MiB against 545).
- **`RD.get_memory_usage(TEXTURES)` peak:** RS 334 / 416 / 464 / 1136 MiB, RD 403 / 452 / 523 / 713 MiB. The RS runs also hold the game's disk sheets (module-off: 344 MiB in burst, 181 MiB in storm).

## 4. What it means for the design
- **Keep the RD route on Forward+/Mobile.** The route gate as written fails: RS mode A misses 3 limits in both models. The RS route cannot use `separate` at all, because `texture_2d_create` runs on the caller thread on RD renderers, so its main-thread cost is the full upload cost whatever the thread model. The RD route under `separate` costs ≤0.18 ms per frame on the main thread.
- **Fixes the RS route needs on any renderer.** These also apply to Compatibility, where compat.md measured the same mechanics:
  - Paint the first frame on a worker. It is 5 ms of the 6.3 ms burst frame.
  - Charge sheet creation to the byte budget per layer (the design already says so; mode A did not), which takes the burst from 20 ms to ≤6.3 ms.
  - **Bound the size of one RS texture create.** One 35.2 MiB layer costs 3.4–6.3 ms on one frame. At ≈0.13–0.19 ms/MiB (`Image` + create), the 4 ms batch limit allows ≈20 MiB per call. Options:
    - (a) crop the atlas before creating the sheet. The brief's mode A says "cropped", but the prototype's mode A atlas is uncropped full canvas. [INFERENCE] Crop core-destroyed's full-screen canvas well below 20 MiB per layer.
    - (b) split a sheet over several textures of ≤16 MiB.
    - (c) build the `Image` off the main thread, saving 2–4.5 ms of the 35 MiB case. [INFERENCE: needs Godot objects off the main thread, so `experimental-threads`, which defeats the point.]
- **`experimental-threads`:** the RS route needs none. Its only Godot calls are main-thread `Image::create_from_data`, `texture_2d_create`, `free_rid` and canvas calls; worker assembly is plain Rust `Vec`. If RD stays on Forward+/Mobile, the workspace keeps the feature for the RD route.
- **RD route batch cap:** guard-semantics RD also fails "batch ≤4 ms" in burst (5.1–6.7 ms on the render thread), because streamed frames are not byte-capped. The design's adaptive byte cap on batch contents is required; this run did not build or measure it.
- **Storm effect CPU** passes on both routes (≤1.06 ms mean), as does the error limit once engine/exit errors present with the module off are excluded. `--smoke`'s "exit code 1 on any engine error line" will trip on `finalize` under `separate` in Godot 4.7.2 with no module at all. The smoke check needs an allow-list for that line.

## 5. Caveats
- **Workload differences:**
  - Burst runs with `--loadout=empty` on a 60/s storm, not burst.md's 6-weapon loadout and 615 enemies.
  - Storm is compat's 300/s × 6 looks, not the PoC's ≈1,900 live blasts, so the effect-CPU result is for this load.
  - The RS sidecar draws its sheets in rows; the game plays disk sheets (as in compat). RS `fx_cpu` therefore contains disk-sheet loading and drawing, not 4-layer baked drawing.
  - RS bakes more sets than RD after the trigger (§3.7), so RS numbers are, if anything, pessimistic.
- **Render-thread cost of RS:** not separable. Creation runs on the main thread (source and §3.3). The `rt_mark` brackets (`call_on_render_thread` before and after the pump's RS calls) measure render-thread wall time between the marks, not busy time, so they are not reported as cost.
- **Render CPU/GPU under `separate`:** not recorded. `viewport_get_measured_render_time_*` forces a render-thread sync every frame (Godot warns), which would have serialized the measurement. In `safe`, render CPU ≤0.5 ms and GPU ≤2.1 ms in every run.
- **VRAM at completion:** `mod_mib` is sampled after the pump, so the smalls+sheet overlap inside the pump is computed (48.2 MiB for `big`), not sampled.
- **`rsnothr`** (no `experimental-threads`) ran 1 rep per workload and model, as a correctness check, not a timing comparison.
- **Variants:** `rsd` (design rules) and `rdw` are my variants, not the brief's mode A. The brief's mode A is reported unchanged in the "RS mode A" columns.
- **One GPU/driver** (RADV). Other Vulkan drivers may create or upload textures at different cost.
- **Data:** `/tmp/pfxm/reports/rsfwd-data/<route>-<model>-<work>-<rep>/{frames.csv,sets.csv,log.txt,shot.png}`, `summary.md`, `analyze.py`, `shotdiff.py`, `run.sh`, `matrix.sh`, `matrix2.sh`.
