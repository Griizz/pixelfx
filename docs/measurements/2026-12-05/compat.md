# compat: making a finished sheet set on the Compatibility renderer

## 1. Question and answer
**Q1.** On Compatibility (OpenGL 3, RenderingServer only), should a finished sheet set be made at completion (A: worker assembles, one `texture_2d_create` from data) or pre-sized at request (B: empty sheet `texture_2d_create` at request, `texture_2d_update` at completion)?
**Answer: A.** B's request-time empty sheets cost 2.8–3.3 ms on the main thread per 4-layer 1344×1176 set and up to **24 ms in one frame** when 10 sets are requested together (`ten`), on top of a frame that already carries the game's own new-effect hitch; A's request frame has no sheet work. A's completion costs **3.8 ms** (big) / ≤4.7 ms (storm) on the main thread (`texture_2d_create` 2.9 + `Image` copy 0.9) against B's 3.0 ms (update 1.0 + main-thread assembly 1.7). B also holds each sheet in VRAM for the whole stream (+62.6 MiB for `ten`) for nothing. Reusing the empty `Image` (B-reuse) does not help: the cost is the GL texture, not the `Image`.
The 31–75 ms request-frame dt seen by `upload` is **not Compat sheet creation**: with Compat disabled (`none`), the same request frame takes 22.8 ms (big) and 66 ms (ten). It is the game's own disk-sheet path for a newly shown effect, outside any Compat timer [INFERENCE: first load/GL upload of the disk sheet PNGs on first play; not instrumented further].

**Q2.** **None.** No Godot 4.7 API reports adapter VRAM capacity. Results of every call tried are in §3.3. The closest route is `RenderingDevice.get_driver_resource(PHYSICAL_DEVICE)`, which returns a `VkPhysicalDevice` handle. A Vulkan binding could pass that handle to `vkGetPhysicalDeviceMemoryProperties`, but that needs a new dependency (`ash`). On Linux/amdgpu, `/sys/class/drm/card*/device/mem_info_vram_total` gives capacity (card1 = 17163091968 = 16 GiB here; card0 = 512 MiB iGPU carve-out, so the active card must be matched).

## 2. Method
Machine: Ryzen 7 7800X3D, RX 6900 XT, CachyOS, Wayland, 3840×2160 window, 160 Hz vsync (6.25 ms floor). Godot 4.7.2 `--rendering-driver opengl3` → OpenGL 4.6 Core, Mesa 26.3.1 radeonsi. Default (single-threaded) render model: uploads and rendering on the main thread. Build: `cargo build` (dev profile, opt-level 3), loaded from `target/debug/libgame.so`. Every Godot run held `/tmp/pfxm/gpu.lock` (I was the only agent; builds by others could not overlap). 3 reps per config. No outliers needed a rerun (b/breuse storm worst 41 ms in 1 of 3 runs each; that is the request-time `tex_empty` 17 ms frame, which repeats, so it is not noise).

Changes in `/tmp/pfxm/compat` on top of the `upload` patch. Patch: `/tmp/pfxm/reports/compat.patch` (git diff; then the untracked `fxbake.rs`, `fxneeds.rs` and `um.rs` appended whole):
- `fxbake.rs` `Compat` rewritten. `UM_CMODE` selects the mode:
  - `a`: no sheet at request. At completion, `got` moves to a `rayon::spawn` that assembles the atlas per layer (`assemble`). A later pump does `Image::create_from_data` + `texture_2d_create` per layer, then frees the small textures.
  - `b`: the prototype route, `Image::create_empty` + `texture_2d_create` per layer at request; main-thread assembly + `texture_2d_update` at completion.
  - `breuse`: as `b`, with one cached empty `Image` per sheet size.
  - `none`: control. Compat does nothing, and the game plays its disk sheets exactly as in the other modes.
  - Streamed frames (`Image::create_from_data` + `texture_2d_create` per frame per layer) are capped at `UM_BUDGET_MB`=2 MiB per game frame, in oldest-set-first order. The request's first frame is always taken in.
  - Each finished set is drawn with `canvas_item_add_texture_rect`, one row per set with 4 layers side by side, on its own canvas over an opaque black row. The canvas sits on the game viewport. The viewport is read back to `shot.png` 10 frames after each completion.
- `um.rs`:
  - `timed`/`op` time each op per game frame into `frames.csv` columns: `img_empty, tex_empty, img_small, tex_small, img_sheet, tex_create_sheet, tex_update_sheet, free_small, assemble_main, first_paint`.
  - `gap_ms` is the time from the end of `Vfx::play` to the next pump: the rest of the game step, including the workload trigger's requests, plus render and swap.
  - `vram_report` prints the Q2 probes.
- `vfx.rs`: `um::played()` at the end of `play`; `vram_report()` in `measure`.

Row alignment: row k's `dt_ms` runs from the end of pump k−1 to the end of pump k. That interval holds the request ops of frame k−1 (the trigger runs after `play`), the render+swap of frame k−1, and pump k's take-in and completion ops. Render CPU/GPU columns come from `viewport_get_measured_render_time_*` (+ frame setup CPU).

Commands (`/tmp/pfxm/reports/compat-data/run.sh <mode> <work> <rep>`):
```
UM_OUT=… UM_ROUTE=a UM_CMODE=none|a|b|breuse UM_BUDGET_MB=2 UM_WORK=big|ten|storm UM_QUIT_MS=6000|11000 \
  flock /tmp/pfxm/gpu.lock godot --path godot --rendering-driver opengl3 -- --test --loadout=empty --seed=7 --fx-stats \
  [--fx-storm=300 --fx-storm-looks=6]
```
Analysis: `analyze.py` writes `summary.md`. The window is trigger to +1000 ms (big, ten) or trigger to end (storm). Screenshot frames (viewport readback + `save_png`, ~140 ms each, instrumentation only) and the frame after each are dropped.

## 3. Results
Each cell is the median / worst of 3 runs, in ms. "Request" is the trigger frame, "completion" is a frame that made or updated a sheet, and "+1..2" is the worse of the next 2 frames.

### 3.1 Frame cost, attributed
| work | mode | request dt | request sheet ops (main) | excess over `none` request dt | +1..2 dt | completion dt | completion main ops | +1..2 dt | window dt max |
|---|---|---|---|---|---|---|---|---|---|
| big | none | 22.8 / 25.0 | – | – | 6.3 / 6.3 | – | – | – | 22.8 / 25.0 |
| big | **A** | 23.7 / 24.1 | 0 | +0.9 | 6.1 / 6.1 | 9.7 / 9.9 | 3.8 / 3.9 (create 2.9, Image 0.9) | 6.3 / 6.3 | 23.7 / 24.1 |
| big | B | 25.4 / 27.9 | 3.3 / 3.3 (tex_empty 2.8) | +2.5 | 6.4 / 6.8 | 8.8 / 9.0 | 3.0 / 3.1 (update 1.0, assemble 1.7) | 6.3 / 9.4 | 25.4 / 27.9 |
| big | B-reuse | 28.6 / 28.7 | 3.1 / 3.1 (tex_empty 2.9) | +5.8 | 6.3 / 6.6 | 9.0 / 9.2 | 3.1 / 3.5 | 6.3 / 6.3 | 28.6 / 28.7 |
| ten | none | 65.7 / 68.2 | – | – | 6.2 / 6.3 | – | – | – | 65.7 / 68.2 |
| ten | **A** | 74.2 / 75.6 | 0 | +8.6 | 6.3 / 8.8 | 8.7 / 8.8 | 2.8 / 3.0 (create 1.9) | 8.0 / 8.8 | 74.2 / 75.6 |
| ten | B | 80.9 / 94.0 | 11.0 / 24.4 (tex_empty 10.3 / 23.7) | +15.2 | 5.4 / 8.8 | (= request) | 2.9 / 3.0 (update 1.2) | 9.5 / 10.1 | 80.9 / 94.0 |
| ten | B-reuse | 82.8 / 95.1 | 10.2 / 24.0 | +17.2 | 5.3 / 6.0 | (= request) | 2.9 / 3.0 | 7.2 / 7.5 | 82.8 / 95.1 |
| storm | none | 22.8 / 23.4 | – | – | 6.3 / 9.4 | – | – | – | 22.8 / 23.4 |
| storm | **A** | 24.1 / 24.2 | 0 | +1.2 | 4.2 / 4.5 | 10.3 / 10.5 | 4.6 / 4.7 (create 2.9) | 7.2 / 7.2 | 24.1 / 24.2 |
| storm | B | 28.6 / 41.1 | 3.2 / 17.3 (tex_empty 6.4 / 16.9) | +5.8 | 6.3 / 12.4 | 13.1 / 13.1 | 4.3 / 4.3 | 6.4 / 8.7 | 28.6 / 41.1 |
| storm | B-reuse | 28.7 / 41.0 | 3.0 / 17.8 | +5.9 | 6.4 / 12.5 | 11.5 / 29.3 | 4.4 / 4.6 | 7.5 / 9.3 | 29.3 / 41.0 |

Attribution:
- Every request frame's dt sits in `gap_ms`: after `Vfx::play`, which includes the trigger's requests, render and swap. The viewport render CPU is ≤3.1 ms and the GPU ≤1.6 ms in every frame (`summary.md`), so neither GL render nor GPU hides a large deferred cost.
- The excess over `none` matches the timed sheet ops within ~1–4 ms. In `ten`, A's +8.6 ms is 10 sets' main-thread first-frame paint + first small textures.
- The next 2 frames after a request or completion stay at vsync (≤10 ms; one 12.4 ms in B storm). There is no visible deferred driver cost.
- Per-op unit costs (main thread):

| op | cost |
|---|---|
| `texture_2d_create` of an empty 1344×1176 RGBA8 | ≈0.7 ms per layer (2.8 ms / 4) |
| `Image::create_empty` | 0.1 ms per layer |
| `texture_2d_create` from data | ≈0.7 ms per layer, the same as empty: the cost is the GL allocation + upload of the full size, zeros or not |
| `texture_2d_update` | ≈0.25 ms per layer |
| `Image::create_from_data` | ~0 from a `PackedByteArray` (copy-on-write); 0.9 ms per 4 layers when A converts the worker's `Vec<u8>` into a `PackedByteArray` |
| main-thread assembly (B) | 1.7 ms per 4 layers |
| `free_rid` of 200 small textures | 0.03–0.05 ms |

- B-reuse vs B: `img_empty` drops 0.4 → 0.2 ms, `tex_empty` is unchanged at 2.8–2.9 ms. The cost is the GL texture, not `Image` allocation.

### 3.2 Memory, visual
- VRAM: B holds every requested set's full sheet (4 layers) from request to completion, alongside the small textures. A holds only the small textures until completion, then sheet + small textures for one pump.
  - Extra VRAM held by B during streaming: big = 1344×1176×4 B×4 layers = **24.1 MiB** per set for ~85 ms; `ten` = **62.6 MiB** (the trigger's sets); storm/ten totals per run: 249 / 182 MiB of sheets in all.
  - CPU transient at completion: A = Vec atlas on the worker + `PackedByteArray` copy (2× sheet bytes, for one frame). B = the same pair on the main thread.
- Visual: the final `shot.png` (3840×2160) of A, B and B-reuse is **pixel-identical** in the drawn region (all rows, x < 1240) for all 9 run triples (big/ten/storm × 3); 0 differing pixels, ~100k non-black pixels.

### 3.3 Q2: VRAM capacity APIs (this machine)
| API | Vulkan (RADV NAVI21) | OpenGL 3 (radeonsi) |
|---|---|---|
| `RenderingServer.get_video_adapter_name/vendor/type/api_version` | RX 6900 XT, AMD, DISCRETE_GPU, 1.4.363 | RX 6900 XT, AMD, OTHER, 4.6 Mesa 26.3.1 |
| `RenderingServer.get_rendering_info(VIDEO_MEM_USED / TEXTURE_MEM_USED / BUFFER_MEM_USED)` | 0 / 0 / 0 (at startup) | 52674279 / 46263647 / 6410632 (usage) |
| `RenderingDevice.get_memory_usage(TEXTURES/BUFFERS/TOTAL)` | 40468496 / 1934460 / 45552880 (usage) | no RenderingDevice |
| `RD.get_device_total_memory / get_driver_total_memory / get_device_allocation_count` | 0 / 0 / 0 (need `--extra-gpu-memory-tracking` + DEBUG build; usage, not capacity) | – |
| `RD.get_driver_and_device_memory_report` | "Launch with --extra-gpu-memory-tracking and build with DEBUG_ENABLED…" | – |
| `RD.limit_get` | no memory limit in the `Limit` enum (MAX_TEXTURE_SIZE_2D = 16384) | – |
| `RD.get_driver_resource(PHYSICAL_DEVICE)` | VkPhysicalDevice handle (capacity would need `vkGetPhysicalDeviceMemoryProperties`) | – |
| `OS.get_video_adapter_driver_info` | `["", ""]` | `["", ""]` |
| `OS.get_memory_info` | system RAM (physical 66464874496) | same |

## 4. Design implications
- **Compatibility route: A, create at completion.**
  - Streaming: one `Image::create_from_data` + `texture_2d_create` per frame per layer, charged to the same byte budget as Vulkan. At ~0.1–0.15 ms per MiB here, 2 MiB/frame kept streaming at 0.4–0.7 ms per frame (≤4.2 ms in storm, where several sets stream).
  - Completion: the worker that holds the frames assembles the atlas. The main thread does `Image::create_from_data` + `texture_2d_create` per layer, then `free_rid` on the small textures.
  - Charge the sheet bytes to the same budget as well: in `ten`, completions fell on different frames by luck (≤1.9 ms per frame). Admit at most one sheet per frame beyond the budget, so a burst of completions cannot reach B's 24 ms.
  - Hand the main thread a `PackedByteArray`-ready buffer if gdext allows building it off-thread [INFERENCE: `PackedByteArray` is not `Send` in gdext 0.5; otherwise accept the 0.9 ms copy per 25 MiB].
- **Never pre-create empty sheets on GL.** It doubles the full-size upload (zeros, then data), puts it on the request frame that already holds the game's new-effect hitch, scales with the number of sets requested together, and holds the VRAM through the stream. Reusing `Image`s does not fix it.
- **The request-frame hitch (23 ms big, 66 ms ten) is outside the module.** It is the game's disk-sheet first-play path; investigate it separately [INFERENCE: lazy load/upload of disk PNGs].
- **VRAM budget default:** no Godot API gives capacity. Use "256 MiB" unless the host passes a capacity in. Optional platform probes: Linux sysfs `mem_info_vram_total` for the active card, or Vulkan via `get_driver_resource(PHYSICAL_DEVICE)` + `ash` (needs a new dependency, so not added).

## 5. Caveats
- vsync at 160 Hz (Wayland cannot turn it off) quantizes dt to 6.25 ms; per-op timers are exact, frame dt is not.
- A's completion includes a single-frame delay (worker assembly → next pump); request→resident therefore gains ≥1 frame vs B. Not separately tabulated; `sets.csv` has it.
- The first frame of each set is painted on the main thread in all modes (as in the prototype); in `ten` that is the +8.6 ms A excess, not sheet creation.
- GL driver work deferred past the swap (e.g. into the compositor) is not visible to these timers; the next-two-frames dt shows none above vsync jitter.
- The screenshot readback frames (~140 ms) are instrumentation and are excluded; the draw itself costs nothing measurable.
- Only one GPU/driver (radeonsi). NVIDIA/Intel GL drivers may allocate lazily and differ.
- Data: `/tmp/pfxm/reports/compat-data/<mode>-<work>-<rep>/{frames.csv,sets.csv,log.txt,shot.png}`, `summary.md`, `vram-vulkan/log.txt`.
