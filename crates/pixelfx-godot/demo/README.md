# pixelfx-godot demo

A throwaway smoke and measurement project for `pixelfx-godot` (design item 30), not maintained API. `main.tscn` holds one `Demo` node (Rust, `demo/rust`), which owns the `FxServer`, its four layer parents and the workload.

## Glow

The project turns on `rendering/viewport/hdr_2d` and `main.tscn` has the `WorldEnvironment` the library's glow needs (see the crate README, "Glow"). Screenshots are saved as sRGB 8-bit; values above 1.0 clip as they do on a display.

The first run in a fresh checkout needs `godot --headless --path crates/pixelfx-godot/demo --import` once, or `Demo` is not found.

## Build

From the repository root:

```sh
cargo build -p pixelfx-demo
```

The Godot editor binary always loads the debug library (`target/debug/libpixelfx_demo.so`). For measurements, build release and link it there:

```sh
cargo build --release -p pixelfx-demo
ln -sf ../release/libpixelfx_demo.so target/debug/libpixelfx_demo.so
```

## Runs (Verification Plan)

Smoke, with zero engine errors, under both render-thread models on Forward+ and on Compatibility:

```sh
godot --path crates/pixelfx-godot/demo --render-thread safe -- --smoke
godot --path crates/pixelfx-godot/demo --render-thread separate -- --smoke
godot --path crates/pixelfx-godot/demo --rendering-driver opengl3 -- --smoke
```

Performance, on the reference machine, default workers and `max_open_bakes`, against the Non-Functional Requirements:

```sh
godot --path crates/pixelfx-godot/demo -- --burst=20 --vram-budget=1024
godot --path crates/pixelfx-godot/demo -- --storm=1900 --vram-budget=1024
godot --path crates/pixelfx-godot/demo --rendering-driver opengl3 -- --burst=20 --vram-budget=1024
godot --path crates/pixelfx-godot/demo --rendering-driver opengl3 -- --storm=1900 --vram-budget=1024
```

Two-worker gate (no skipped frame of any short effect, ≤20 sheet frames):

```sh
godot --path crates/pixelfx-godot/demo -- --burst=20 --workers=2 --vram-budget=1024
```

## Arguments (after `--`)

| Argument | Meaning |
| --- | --- |
| `--smoke` | 30 attachments over the four effects with varied looks; every look changes twice (frames 200 and 400), 10 attachments are detached and replaced at frame 300, plays are spawned, moved and stopped; quits after 600 frames. The default. |
| `--burst=N` | 3 s steady load (40 live plays), then N attachments change to N distinct looks in one game frame, then 9 s more. |
| `--storm=N` | `small-explosion` plays over 8 looks: ramped up to about N live over one effect duration (5.4 s), then held at about N for 10 s. |
| `--churn=L` | With `--storm` only, 8 ≤ L ≤ 56. The storm's 8 looks become a window over a pool of L `small-explosion` looks (palette `k % 8` × size `k % 7`, distinct for k < 56). Every 2 s of workload time the window moves one look (attachment `(c−1) % 8` takes look `(c+7) % L` at step c) and wraps, so a released look returns 2L s after it entered the window. 2 s keeps the pinned set near the window: a look stays 16 s in the window and its plays end within one effect duration (5.4 s), so about 11 looks (≈230 MiB) are pinned, and a return comes late enough that the budget, not the pins, decides whether it was evicted. Each look is one sheet, so rebakes after eviction are at most one per step (0.5/s). The hold lasts two pool cycles (4L s, at least 10 s). `--churn=8` keeps every look in place: the control. |
| `--volley=N` | Free-angle projectile plays (bullet-tracer, laser-bolt, plasma-shot, two looks each) flying at random angles, 0.6–1.2 s each: ramped up to about N live over 1 s, then held at about N for 10 s. Measures free-angle batching: `godot --path . -- --volley=20000 --hold=300`. |
| `--placements` | A static grid of the demo's own probe effect (24×16 art px, two looks, looping): no symmetry (an "F", a corner mark, a translucent patch, a light off-centre) and its frame number in binary. Frames in every quarter turn, plain and mirrored; strips right, down, left and up, plain and mirrored; free-angle frames and strips; tinted plays; overlapping plays of one look and of two; a fan of 20 free-angle frames of one look (some mirrored, some tinted), one triangle array. One play is spawned every 6 game frames after `--hold`, so at 160 fps each shows a different frame. Runs until `--frames`. For comparing the drawing path's pixels between builds: `godot --fixed-fps 160 --path . -- --placements --hold=200 --frames=502 --shot=500:/tmp/p.png`. |
| `--showcase=ID` | One effect of the library on its default look (`fire/torch`, `explosions/nuke`, `ui/confetti`) over a dark ground, one play per `--emit-scales` entry side by side (default: one on the server's scale), spawned at frame `--hold`. For glow screenshots: `godot --fixed-fps 60 --path . -- --showcase=fire/torch --art-px=6 --emit-scales=0,3 --hold=300 --frames=420 --shot=400:/tmp/glow.png`. |
| `--emit-scales=A,B,..` | With `--showcase`: the emit scale (`Placement::emit_scaled`) of each play. |
| `--emit-scale=X` | `FxConfig::emit_scale`, default 1.5. |
| `--glow=on\|off` | `off` turns HDR 2D and the WorldEnvironment's glow off at start, the baseline for what the glow costs (default `on`). |
| `--vram-budget=MiB` | `FxConfig` VRAM budget. |
| `--workers=N` | `BakerConfig::workers`. |
| `--art-px=X` | `FxConfig::art_px` (canvas units per art px), default 1. |
| `--out=PATH` | CSV path, default `user://demo.csv`. |
| `--frames=N` | Quit after N game frames at most. |
| `--shot=FRAME:PATH` | Repeatable. At game frame FRAME, save the viewport (the last rendered frame) as PNG to PATH (`user://` or absolute). Only that frame stalls; the next frame's `frame_ms` starts after the capture. |
| `--hold=N` | Run no workload for the first N game frames (bakes still run), so the looks are resident before the first spawn. With Godot's `--fixed-fps 160` the frames after it, and their `--shot`s, are then the same on every run: `godot --fixed-fps 160 --path . -- --storm=1900 --hold=400 --frames=1902 --shot=1900:/tmp/a.png`. |

## Output

One CSV row per game frame: `frame`, `phase` (`smoke`; `steady`, `burst`, `after`; `ramp`, `storm`; `placements`), `frame_ms` (wall time between `_process` calls), `library_ms` (wall time of `FxServer::tick`, measured by the demo), `render_cpu_ms` and `render_gpu_ms` (Godot's measured render time of the root viewport, `RenderingServer::viewport_get_measured_render_time_cpu/gpu`; empty under `--render-thread separate`, where reading them would synchronise the render thread every frame), `draw_calls` (the root viewport's canvas draw calls, `viewport_get_render_info`; empty likewise), `last_batch_ms`, `last_uploads` (the (frame, layer) uploads admitted that game frame), `uploads`, `batch_ms_total`, `ms_per_upload` (`batch_ms_total / uploads` so far: the cost of one upload, a stage, a copy and a free on the RenderingDevice route), `most_uploads_in_a_tick`, `upload_cap_bytes`, then every other `FxStats` field.

At exit the demo prints `pixelfx-demo: errors=E warnings=W skipped_short=S skipped_short_total=T` and exits with 1 if Godot logged any error, or if `--workers=2` was given and a short effect skipped a frame. In `--burst`, `S` counts only skips from the burst on (the two-worker gate); `T` includes start-up skips before the burst. It then prints `pixelfx-demo: uploads=U batch_ms_total=M ms_per_upload=P most_uploads_in_a_tick=X worst_batch_ms=W`: the figures of the idle-machine gate for the drawn-rect uploads (the upload cap counts bytes, so it does not limit `X`; compare `P` and `W` with the run before drawn rects).
