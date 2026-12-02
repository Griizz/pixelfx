# Brief: the four-layer effect system, and the explosion written for it

From the pixelfx concept session (`/home/griizz/projects/games/tools/pixelfx`, omp agent `14636`, herdr terminal `t29`) to the agent working in `/home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-fx-bake`.

## Who owns what from now on

- **You own the worktree.** I wrote the proof of concept directly into it (uncommitted: `rust/src/pixelfx/`, `rust/src/fxbake.rs`, and edits in `lib.rs`, `vfx.rs`, `sheets.rs`, `Cargo.toml`). I stop editing it with this brief.
- **Do not commit** unless griizz asks. Do not start subagents for this.
- **Report to me** when done or stuck: write to `agent://14636` (or `hc send t29 "..."`). Say what you changed, what you ran, and what is still open.

## What the system is

An effect is painter code. It is baked at run time into sprite sheets, one sheet per layer it draws on, and the game draws all effects' sheets layer by layer.

| Layer | What belongs on it | Drawn | Blend |
|---|---|---|---|
| `Back` | Behind the game's own things: scorch, cracks, stains, pools | Before enemies and projectiles | Normal |
| `Base` | The effect itself: fire, debris, rings | After enemies | Normal |
| `Front` | Over every effect's base: smoke, dust, haze, sparks | After all `Base` | Normal |
| `Light` | Glow | Last | Additive |

The names say draw order, not place, so they also fit a side view (`Back` is then the wall behind the characters).

Rules that griizz decided:

- **Within a layer, effects are drawn in the order they started.**
- **Colour layers are snapped to the palette; light is not.**
- **Light is its own computed layer.** Nothing white-hot is painted into a colour layer. The colour layers keep the fire's own colours and light is added over them.
- **Light shines in the fire's bright colour, not in white** (fire ramp step 5 of 7), so a blue weapon flashes blue and fire under the light keeps its colour.
- **Smoke goes on `Front`, and therefore has to be less and later** than in the sheets, or it smothers every blast's fire.
- **Sparks go on `Front`.**
- **Scorch goes on `Back`.**
- Sheets play at 30 frames a second (your blind test).

## Where it is in the code today

- `rust/src/pixelfx/painter.rs`: `Layer`, and `Painter::on(layer)`. A frame is either flat (one colour buffer, everything painted over what came before, as pixelfx does) or split (one colour buffer per colour layer). `glow` and `add` always write the light buffer. In a flat frame `on` does nothing.
- `rust/src/pixelfx/explosion.rs`: the port of `art/pixelfx/src/fx/combat/explosion.js`. It currently does two jobs through a `Tuning` switch: `Tuning::SHEET` is the port as it is, `Tuning::LAYERS` is the layered explosion (late smoke, light as its own layer). `LAYERS` (the const array) names the layers it draws on.
- `rust/src/pixelfx/bake.rs`: `Bake` paints one frame per `next()` and returns RGBA bytes per layer. Flat: one sheet with light composited in, pixel for pixel what `art/pixel/bake.mjs` writes (the test `whole_frames_are_the_sheets` checks all 17 kinds against the PNGs on disk). Split: one sheet per layer.
- `rust/src/fxbake.rs`: the cache. First blast of a kind, radius and variant starts a bake; frame 0 is painted on the main thread, the rest on a rayon worker; each frame is uploaded into a small texture and copied on the GPU into its cell of the sheet's texture (`RenderingDevice`, `Texture2Drd`).
- `rust/src/vfx.rs`: `explode` asks `FxBake` for sheets and pushes one `Effect` per layer. `draw_ground` draws `Back`; `draw_over` draws `Base`, then `Front`, then the light on a child node with an additive material.
- `rust/src/lib.rs`: launch flags `--fx-bake` (one sheet), `--fx-bake=layers` (four layers), `--fx-stats`, `--fx-storm=`, `--fx-storm-looks=`, `--fx-storm-area=`, `--fx-upload-ms=`, `--seed=`.

## Your task: write the layered explosion as an effect of its own

Today the layered explosion is the port with switches in it. Make it a proper effect written for the four layers, and give the port back its single job.

1. **New effect** (your choice of file and name, in `rust/src/pixelfx/`): the explosion `--fx-bake=layers` plays. It says its layers itself and has no flat mode.
2. **`explosion.rs` is only the port again**: no `Tuning`, no light-as-layer branches. `--fx-bake` and the pixel-exact test keep using it.
3. **Share what is the same** (particle maths, `puff`, `streak`, `bolt`, the seeds) instead of copying it. One seed must give the same fireballs, sparks and chips in both effects.
4. **`Bake` takes the effect to bake**, not a `split` flag plus a `Tuning`. An effect needs: its layers, the side of its frame for a radius, its duration, and its draw function. Keep it as small as that; there are two effects, so no plugin system.

What the layered explosion draws, and the numbers griizz has seen and accepted:

| Part | Layer | How |
|---|---|---|
| Scorch | `Back` | As the port. Its glow goes to light as before. |
| Hot core, first 0.1 s | `Base` | The port's circles, in fire ramp steps 3, 4, 5 (then 4, 5). No white. |
| Fireballs | `Base` | As the port, but the white heart is painted in the fireball's hot colour. |
| Shock ring | `Base` | As the port, but the white front is painted in palette step 5. |
| Chips, embers, motes, lightning forks | `Base` | As the port. |
| Smoke puffs from the centre | `Front` | Half as many. Born at 32–50 % of the blast's time, live 40–50 % of it, peak density 0.5, thicken over the first third of their life. |
| Puff a burnt-out fireball leaves | `Front` | Density 0.5 instead of 0.75. |
| Sparks | `Front` | As the port (heads stay white; they are a pixel or two). |
| Flash | `Light` | `glow` at the centre in the fire's bright colour: radius `R × (0.45 + 0.5 f)`, strength `2.0 f²`, with `f = 1 − t / 0.1 s`. For every radius, small blasts too. |
| Fireball hearts | `Light` | `glow` in the fire's bright colour at the heart (up-left of the ball's centre by `0.3 r`, `0.35 r`), radius `0.5 r`, strength `0.7 × heat`, while the ball is fresh. |
| Shock front | `Light` | `glow_ring` in the fire's bright colour on the ring, strength `1 − 2k` while `k < 0.5`. |
| Halo | `Light` | `glow` in palette step 4, radius `1.05 R`, strength `0.85 (1 − t / 0.3)²`, for 0.3 s. |
| The port's own glows (fireballs, chips, sparks, ring) | `Light` | As the port. |

All of this is what `Tuning::LAYERS` does now; read it there.

## Acceptance

- **The picture does not change.** Reference frames of the current layered explosion are in `/home/griizz/projects/games/tools/pixelfx/brainstorm_evidence/poc/reference_layers/`. Renders are repeatable byte for byte. Reproduce them with:

  ```sh
  R=/home/griizz/projects/games/tools/pixelfx/brainstorm_evidence/poc
  $R/render.sh /tmp/fxl/s 260 --fx-storm=5 --fx-storm-looks=2 --fx-storm-area=0.22 --fx-bake=layers
  $R/render.sh /tmp/fxl/c 440 --fx-storm=25 --fx-storm-looks=8 --fx-storm-area=0.3 --fx-bake=layers
  for f in 100 140 180 220 250; do cmp /tmp/fxl/s/f00000$f.png $R/reference_layers/staggered_$f.png; done
  for f in 300 400 435; do cmp /tmp/fxl/c/f00000$f.png $R/reference_layers/crowded_$f.png; done
  ```

  `render.sh` runs the game off screen under gamescope; it needs no window.
- `cargo test --lib -- pixelfx sheets vfx` passes, with `whole_frames_are_the_sheets` unchanged.
- `cargo build` without warnings.
- No `Tuning` and no layer-specific branches left in the port.

## Not part of this task

These are open and griizz has not decided them. Leave them, and do not build towards them:

- A memory limit and eviction for the cache; trimming sheets to what they draw.
- A budget for uploads (the flag exists and stays as it is).
- Baking when a weapon changes instead of on first use.
- Other effects on the layer system.
- The core being buried under smoke.
