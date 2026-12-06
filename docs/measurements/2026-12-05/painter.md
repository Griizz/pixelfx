# painter: the pixelfx crate painter against the prototype painter

## Question and answer

**Q.** Is merging the prototype painter's internals into the pixelfx crate painter worth it, and where does the gain come from?

**Answer: yes.** The prototype's fills are 22–33× faster per call and its glow 1.9× faster. Both painters use f64, so the gain comes from the algorithms (span fills, row culling, a blend memo), not from number types. Design item 4 merges them as fast paths.

## Method

- Measured 2026-12-04 on the reference machine (Ryzen 7 7800X3D, 8 cores / 16 threads, CachyOS).
- Release builds; each figure is the median of 7–30 runs.
- A throwaway scratch bench outside both repos (`/tmp/pfxbench.Mecq`, not kept) calling each painter's primitives directly.
- Primitive rows: 200 calls into a 320×320 split frame, time per call.
- Whole-bake rows: one four-layer bake per effect, time to the first frame and to the whole set, single thread.

## Results

| Primitive (320×320 split frame, ×200) | pixelfx crate painter | Prototype painter | Ratio |
| --- | --- | --- | --- |
| `disc` r20, alpha 1 | 38.7 µs | 1.74 µs | 22× |
| `disc` r20, alpha 0.5 | 38.4 µs | 1.73 µs | 22× |
| `circle` r20 | 33.8 µs | 1.01 µs | 33× |
| `glow` r60, k 0.5 | 123 µs | 65 µs | 1.9× |

| Whole four-layer bake | Canvas, frames | First frame | Whole set |
| --- | --- | --- | --- |
| Prototype layered explosion, r 20 | 52×52, 31 | 0.04 ms | 1.0 ms |
| Prototype layered explosion, r 45 | 108×108, 40 | 0.14 ms | 6.3 ms |
| Crate `explosions/small-explosion` | 300×240, 163 | 0.94 ms | 85 ms |
| Crate `explosions/grenade` | 300×200, 127 | 0.30 ms | 44 ms |
| Crate `explosions/big-explosion` | 360×300, 217 | 1.28 ms | 463 ms |
| Crate `fire/campfire` | 128×128, 90 | 0.70 ms | 62 ms |

## What it says

- The prototype's fills are 22–33× faster per call; the gain comes from algorithms, since both painters use f64.
- Glow is 1.9× faster, and glow dominates explosion cost.
- The whole-bake rows are not like for like: the crate effects are side-view effects on fixed canvases (about 300×240) at 5.4 s length, while the prototype paints at the blast's own radius. They show what sizing the canvas from the look saves on its own: about 10–80× fewer pixels and frames.
- The proof of concept's 78 ms "whole set ready" figure was not paint time. Paint alone is 1–6 ms; the rest was upload and scheduling inside the game.

Design item 4 reruns this benchmark on the crate painter after the merge and appends the result here.

## Rerun after the merge (2026-12-05)

Design item 4, measured on the reference machine (Ryzen 7 7800X3D, CachyOS) with a new throwaway scratch bench outside the repo (not kept). It is built twice in release: against the parent commit `aa2f8bc` ("before") and against the merged painter ("after"). The prototype painter's file is compiled into the same bench binary, so its rows come from the same run.

- Primitive rows: 200 calls into a 320×320 split frame at centres spread over the frame, placed at (0, 0) with no rotation, median of 31 runs, time per call. Constant colour and alpha, so the fast paths apply.
- Whole-bake rows: `Bake::new` with default options, frames pulled with `next()` (so per-layer RGBA export is included), single thread, median of 7 runs. Each run is a fresh process that runs only the bakes. When the bakes ran in the same process after the primitive runs, `explosions/grenade` varied between 19 and 31 ms depending on heap layout.
- The prototype has no constant-colour `ring`, so two versions are shown: `ring_a` (constant colour, per-pixel test over the bounding box) and `ring` (per-pixel colour closure).

| Primitive (320×320 split frame, ×200) | Before | After | Prototype painter |
| --- | --- | --- | --- |
| `disc` r20, alpha 1 | 38.9 µs | 0.98 µs | 1.82 µs |
| `disc` r20, alpha 0.5 | 38.8 µs | 1.63 µs | 1.87 µs |
| `circle` r20 | 33.4 µs | 0.96 µs | 1.00 µs |
| `glow` r60, k 0.5 | 132 µs | 64.4 µs | 66.3 µs |
| `ring` r20, w 3 | 10.6 µs | 1.67 µs | 1.76 µs (`ring_a`), 5.30 µs (`ring`) |

| Whole four-layer bake | Canvas, frames | First frame, before | First frame, after | Whole set, before | Whole set, after |
| --- | --- | --- | --- | --- | --- |
| `explosions/small-explosion` | 300×240, 163 | 1.07 ms | 0.80 ms | 85.7 ms | 55.7 ms |
| `explosions/grenade` | 300×200, 127 | 0.21 ms | 0.21 ms | 44.7 ms | 34.5 ms |
| `explosions/big-explosion` | 360×300, 217 | 1.23 ms | 1.11 ms | 469 ms | 368 ms |
| `fire/campfire` | 128×128, 90 | 0.72 ms | 0.50 ms | 63.1 ms | 43.3 ms |

What it says:

- The merged painter reaches the prototype's per-call speed on constant `disc`, `glow` and `ring`. The prototype's `ring` was measured in the same bench, so no scaling from `circle` was needed.
- Whole bakes are 1.2–1.5× faster, far less than the 20–40× per call. The likely reason, not profiled: the crate effects also draw with colour closures, rotated placements and `shade`/`each` shaders, which keep the per-pixel path.
- The before and after output is bit-identical: the scratch bench compared hashes of every layer for 800 random primitive frames (mirrored, rotated, clipped and faded placements, constants and closures, split and unsplit frames) and for every frame of all 244 effects' default bakes. The fast paths visit the same pixels with the same tests, and the dirty-rect clear leaves the same zeros.
