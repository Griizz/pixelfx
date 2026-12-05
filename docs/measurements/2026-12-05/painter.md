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
