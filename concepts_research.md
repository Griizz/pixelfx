# pixelfx: performance and Godot research

* **Date:** 2026-12-01
* **Status:** Working notes for the brainstorm. Input to `concepts_brief.md`, not the brief itself.
* **Test machine:** Ryzen 7 7800X3D, Radeon RX 6900 XT, Node 26.13, one thread.
* **Method:** three throwaway scripts in `/tmp/pfxbench/` (`bench.mjs`, `bake.mjs`, `prims.mjs`) that run all 244 effects with default options through `createFx`. Section 3 comes from the game project. Numbers marked *estimate* are derived, not measured.

## 1. What the JS library costs (measured)

| Measure | Value |
|---|---|
| One effect alone, update + draw, per 60 fps frame | mean 0.62 ms, median 0.42 ms, p90 1.35 ms, max 4.10 ms (`weather/clouds`) |
| Share of that time spent in simulation (`update`) | 1.6 % (0.006 ms of 0.49 ms for the 132 simulated effects) |
| Pixel writes per effect per frame (`put` + `add` + `blendPx`) | mean 19,960, median 14,228, max 152,560 (`explosions/nuke`) |
| Draw time divided by pixel writes | about 26 ns |
| Worst single frame of one effect (after warm-up) | 16.1 ms |
| Fixed cost per frame: clear + composite at 320×180 | 0.38 ms |

Mixed scene: N effects of different kinds alive at once in one shared 320×180 frame, the way the README's `tick()` does it. One-shots are replaced when they end.

| Effects alive | ms per frame | fps |
|---|---|---|
| 1 | 3.16 | 317 |
| 4 | 8.98 | 111 |
| 8 | 13.42 | 74 |
| 16 | 21.63 | 46 |
| 32 | 37.54 | 27 |
| 64 | 78.17 | 13 |
| 128 | 148.16 | 7 |
| 256 | 294.06 | 3 |

What the numbers say:

- **Cost grows in a straight line, about 1.15 ms per effect in a mixed scene.** That is twice the isolated figure. The likely cause is that V8 sees many different closures at the same call sites and that each new instance starts unoptimised (inference, not profiled). The 60 fps ceiling is 10 to 12 effects.
- **98 % of the time is drawing.** Simulation is not the problem.
- **A single effect produced a 16 ms frame after warm-up.** JIT and garbage collection pauses do not exist in compiled code.
- **By category** (mean ms per frame): weather 2.57, explosions 1.06, transitions 0.98, fire 0.72, down to status 0.15. Weather and transitions are full-screen 320×180 loops.

## 2. What the JS effect code looks like

- 244 effects, 41,224 lines of effect code and 2,646 lines of core. 132 are simulated (`create`, stepped at 120 Hz), 112 are pure (`draw(p, t, o)`, a function of time).
- **Few runtime parameters.** Besides placement (`x`, `y`, `flip`, `angle`, `light`), nearly every effect exposes only `palette` and `seed`.
- **Draw calls per effect per frame:** mean 2,267, median 757, worst frame 77,609. About 2,150 of the mean are single-pixel calls (`px`, `dot`, `blend`, `light`); about 117 are shapes (lines, glows, discs, circles).
- **How a pixel's colour is decided, by share of all pixel writes:**

| Kind of draw | Share of pixel writes |
|---|---|
| Fixed shape, constant colour and alpha (pure data) | 75.8 % |
| Single-pixel calls | 10.3 % |
| Fixed shape, colour or alpha from a JS function | 1.1 % |
| `p.shade` / `p.each`: arbitrary JS per pixel | 12.7 % |

- 170 of 244 effects use per-pixel JS somewhere. In 187 effects it decides under 10 % of the pixels; in 13 it decides more than half.
- No effect reads pixels back (`p.get` is unused), so drawing never depends on what is already on screen.
- **The light buffer is add-and-clamp, so the order of writes does not matter.** It can be split across threads or drawn with additive blending in any order. **The colour buffer is last-write-wins plus alpha-over, so order matters** inside an effect and between effects.

## 3. What the game measured

Source: the agent working on `feature/pixel-fx` in `vsurrivor+towerdefense`, written to `/tmp/pfx-game-perf.md`. These are its benchmarks; they were not re-run for these notes. The game is Godot 4.7 (Forward+), godot-rust 0.5.6, with a Rust port of the painter and one explosion effect in `rust/src/pixelfx/`. It paints every live blast on one thread into one 640×360 frame (1 effect pixel = 2 view pixels), composites it, and uploads it as a texture each frame.

| Measurement | Result |
|---|---|
| Same effect, Rust port against JS (300×240, 30 fps) | 0.32 ms against 0.50 ms per frame: 1.6× |
| Current top-down explosion, radius 20 effect px, 8 live | 1.09 ms average, 2.84 ms worst |
| Same, 32 live | 3.88 ms average, 7.96 ms worst: 0.12 ms per blast |
| Earlier side-view explosion, 24 live | 9.04 ms average, 21.77 ms worst |
| Share of time spent painting | about 90 % |
| Simulation, 24 live | 0.08 ms |
| Composite of the 640×360 frame | 0.2 to 0.7 ms |
| Texture upload (`Image.set_data` + `ImageTexture.update`) | 0.03 to 0.04 ms |

Not measured: frame rate with and without `--pixelfx`, any endless-mode run, and which draw call inside painting costs most. The agent's guess is the glows: the flash light has three times the blast's radius, and every fireball and spark has its own.

The game's limits show the scale it wants: 350 enemies, 1,500 projectiles, 400 flashes (death bursts, muzzle flashes, arcs), 64 burning-ground patches, blasts "by the hundred" late in endless mode. Blast radii run from 7.5 to 30 effect pixels. Each blast takes its weapon's colour, its own radius and its own seed. Everything except blasts is drawn today as Godot textures.

What this changes:

- **The language was not the bottleneck.** A straight port to Rust gave 1.6×. An earlier version of these notes estimated 10× to 25× from "26 ns per pixel write". That estimate was wrong: the 26 ns divides draw time by successful writes only. The loops also visit and reject many pixels (the corners of the box around every circle, glow pixels under the threshold), and a straight port keeps those loops and their 64-bit float math.
- **Cost follows pixel area, not the number of effects.** At about 3 ns per visited pixel, 0.12 ms is roughly 40,000 visited pixels per blast per frame (inference). A blast of radius 30 covers 2.25 times the area of one of radius 20. A cap on the count of live blasts does not bound the cost.
- **The workload is many instances of few kinds**, the opposite of the 244-kind library in section 1.

## 4. Options and estimated difference

The workload is the game's: blasts of radius 20 effect px at 640×360 and 60 fps. Only the first row is measured. Every other row is an estimate.

| Option | CPU cost per live blast per frame | CPU cost of 400 live blasts | Compared with today's port |
|---|---|---|---|
| Today: Rust port, one thread (measured by the game's agent) | 0.12 ms | 48 ms | 1× |
| B1. Same painter, horizontal strips on 8 cores | 0.02 to 0.025 ms | 8 to 10 ms | 5× to 6× |
| B2. B1 plus reworked inner loops | 0.006 to 0.012 ms | 2.5 to 5 ms | 10× to 20× |
| C. GPU draw list: CPU simulates and lists shapes each frame, GPU fills | about 0.003 ms | 1 to 1.5 ms, plus GPU fill | about 40× |
| D. GPU, motion as a formula of time: shapes uploaded once when the blast starts | near 0 per frame, about 0.002 ms once | under 0.1 ms, plus GPU fill | over 100× |
| A. Baked sprite sheets | 0.001 to 0.005 ms | under 0.5 ms with one MultiMesh | over 100× |

How the estimates are derived:

- **B1.** Each thread paints every effect in order, clipped to its own strip of rows, so the output stays identical. 8 cores give 5× to 6× after overhead. The game already uses rayon for projectiles, so the two compete for the same cores.
- **B2.** Fill each row of a circle from its left edge to its right edge instead of testing every pixel of the bounding box; read glow falloff from a table instead of computing a square root per pixel; use 32-bit floats or integers. Typical gain 2× to 4×. Unmeasured.
- **C.** One blast is about 55 particles and about 150 shapes per frame (counted from `explosion.rs` at radius 20). Listing 60,000 shapes for 400 blasts at 15 ns each is 0.9 ms, and the buffer is 3.8 MB per frame at 16 floats per shape. The GPU fills 400 × 40,000 = 16 million pixels per frame, about 1,000 million per second. That is within reach of a discrete GPU and near the limit of integrated graphics (inference, unmeasured).
- **D.** The explosion's particles only slow down under drag, so their position at time t has a closed formula. The vertex shader can place each particle from its starting values and the current time. The CPU then uploads a blast once, when it starts. Events that depend on the game world while the effect plays (bounces, collisions) do not fit this.
- **A.** The game already draws up to 400 flashes as textures. A sheet fixes radius and seed; colour can still vary through a tint or a palette lookup in a shader. Scaling a sheet to another radius changes the size of its pixels.

A one-day prototype (one `MultiMeshInstance2D`, one shape shader, 400 blasts) would replace the estimates for C and D with measurements.

What baking (A) costs in memory, measured on the JS library's 244 effects at each effect's own `meta.fps`:

| Measure | Value |
|---|---|
| Frames, all 244 effects | 22,045 (median 75 per effect, max 360) |
| One RGBA8 sheet per effect, all effects | 2.9 GiB (2.5 GiB trimmed to bounding boxes) |
| Per effect | mean 12.0 MiB, median 5.2 MiB, max 132 MiB (`explosions/nuke`, 400×320 × 271 frames) |
| Colour and light as separate sheets | twice the above |
| Effects with 255 or fewer distinct opaque colours | 182 of 244 |
| Share of colour pixels that are translucent | 78 % |

PNG shrinks files on disk, not in video memory. GPU block compression is lossy and damages 1 px detail and dither (inference). Storing an 8-bit colour index plus 8-bit alpha would halve memory and allow palette swaps at run time.

What baking loses: a different `seed` per instance, a radius chosen at run time, rotation that keeps 1 px lines clean (the painter rotates geometry before it rasterises), palette changes (unless indexed), per-effect options, and trails that lag behind a moving emitter.

## 5. How each option maps to Godot

Checked against the stable docs (Godot 4.7). Per-instance uniforms in 2D need Godot 4.4 or later.

- **A. Sprite sheets.** Two layers per effect: colour with normal blending, light with `render_mode blend_add`. Many instances go through one `MultiMeshInstance2D` (frame index in `INSTANCE_CUSTOM`) or `RenderingServer` canvas items. A palette swap is a lookup texture plus a per-instance uniform. Per-instance uniforms cannot be textures or arrays.
- **B. CPU rasteriser.** What the game has now: a GDExtension node draws every live effect into one colour buffer and one light buffer, then uploads them (`ImageTexture.update` or `RenderingServer.texture_2d_update`). The upload is measured at 0.04 ms. Works with all three renderers. godot-rust web export is marked experimental and needs nightly Rust, Emscripten, and separate threaded and non-threaded builds.
- **C. GPU draw list.** A `MultiMeshInstance2D` with a `canvas_item` shader that draws one shape per instance. The material must sit on the `MultiMeshInstance2D` node, not on the mesh. Each instance carries a 2D transform, `COLOR` (4 floats) and `INSTANCE_CUSTOM` (4 floats); more parameters need a data texture indexed by `INSTANCE_ID`. Two low-resolution `SubViewport`s act as the colour and light buffers; Godot draws the colour one over the scene and adds the light one on top. Needs no compute shaders, so it also runs on the Compatibility renderer and on web.
- **D. GPU with motion as a formula.** Same nodes as C. The vertex shader computes each particle's position, size and colour step from its starting values and a time uniform. The instance buffer changes only when an effect starts or ends.
- **E. Compute shaders.** Only in the Forward+ and Mobile renderers. Not available in Compatibility, so not on web. They would allow a tile-based rasteriser on the GPU, which is more machinery than instanced quads need at 640×360.

## 6. First reading, to be challenged

1. **In the game, cost follows pixel area.** Glows with three times the blast radius are the likely main cost. Any design needs a budget in pixels, not in effects.
2. **Rewriting in a faster language is not enough.** The straight port gave 1.6×. The per-pixel work has to move to the GPU or be done differently (row spans, tables, threads).
3. **Many instances of few kinds is the case where one GPU draw call for all of them pays off.** The game has it: three values per instance (colour, radius, seed) and hundreds of instances.
4. **Simulation is nearly free (0.08 ms for 24 blasts), but its result must reach the GPU each frame.** Motion written as a formula of time removes that upload.
5. **Baked sheets stay the cheapest path, and the game already uses them for 400 flashes.** Colour is not a reason to draw live. Radius, seed and variety are.
6. **A GPU-only renderer breaks the render-look-refine loop** unless frames can still be written to PNG without a person watching. A second, CPU version of the same shapes solves that and adds a second implementation to keep in step.
7. **The JS library's own numbers (sections 1 and 2) matter less now.** None of the 244 effects carry over, so their custom per-pixel code is not a constraint on the new design.

## 7. Reducing shader runs per frame (after the first review)

The first review's main blocker: 2,000 blasts drawn as instanced quads are about 80 million fragment-shader runs per frame on a grid of 230,400 cells, about 350 layers on top of each other. Nothing in this section is measured.

**Corrected by the round 2 review** (`concepts_brief.md`, R2-B1, R2-B2, R2-M5). Three figures below are too low and are kept only so the review's citations still resolve:

- *Tiles per blast.* The 17 used below ignores that the flash light reaches three times the blast radius and that a circle spills into neighbouring tiles. The reviewers get 27 to 35 tiles with a bound that shrinks with age and 52 to 80 with a fixed bound.
- *List entries per tile at 2,000 blasts.* 22 to 285 depending on the bound, against a list of 32 and a cap of 16. The cap then drops 75 % to 90 % of the entries, so the pass reaches its fixed cost by not drawing.
- *Steps per evaluation and list build time.* The 50 to 150 steps assume one particle per sector reaches a cell. Today's fireballs are wider than three sectors for the first 0.2 s, and one reviewer puts an evaluation at 500 to 1,400 steps. The list build is nearer 0.4 to 0.85 ms at 2,000 blasts than 0.2 ms.

One more point from the same review: 2,000 blasts of radius 20 cover every cell of the 360×360 play area about 19 times with their bodies alone. No renderer can show that load as separate blasts.

Where the runs come from, counted from `explosion.rs` at radius 20: about 40,000 cell visits per blast per frame. About 24,000 are light (the flash glow of radius 60 covers 11,300 cells for the first 0.35 s; 15 fireball glows cover about 12,000; spark glows about 700). About 16,000 are colour (fire circles 7,000, smoke 5,000, then ring, scorch and sparks).

**Sharing one shader between effect kinds does not reduce shader runs.** The number of shader programs sets the number of draw calls, about five here. The number of runs is the cells covered times the layers on each cell. A shared shader runs exactly as often.

**What reduces runs is a limit on the layers per cell.** Three ways:

| Approach | Shader runs per frame at 2,000 blasts | Limit | Price |
|---|---|---|---|
| Instanced quads, no limit (first hypothesis) | about 80 million | none: grows with effects times area | least code |
| Quads with limited layers: depth-tested opaque colour, light at quarter resolution, a per-tile budget kept by the CPU | 1 to 4 million | approximate | needs a depth buffer, which Godot's 2D renderer does not have, so the effect layer becomes an orthographic 3D viewport; translucent smoke becomes dither |
| Screen-wide pass: one shader run per cell, which loops over the effects listed for that cell's tile | 230,400, fixed | hard: cells times the cap per tile | effects are written as functions of position; a tile list is built every frame; all kinds live in one shader |

How the screen-wide pass works:

- One rectangle covers the grid and one shader draws it. For each cell the shader reads the list of effects for the cell's tile (a tile is 16×16 cells). It walks the list newest first. For each effect it skips the cell if it lies outside the effect's radius; otherwise it calls that kind's function with the cell's position relative to the effect, the effect's age and its record, and gets back colour, alpha and light. It lays colour under what it already has and adds light. It stops when the cell is opaque and the light is at full, or after N effects.
- Work per frame is at most 230,400 × N effect evaluations, whatever the number of live effects. With N = 16 that is 3.7 million. Most cells see 0 to 3 effects.
- The loop order is the draw order. The review's draw-order blocker (overlapping effects swapping when a record slot is reused) cannot occur, and translucent smoke can stay.
- The question "is one instance an effect or a shape" disappears: there are no instances.
- CPU work per frame: write new records, update the anchor table, build the tile lists. 2,000 effects touching about 17 tiles each are 34,000 list entries, about 0.2 ms. The list texture is 40×23 tiles × 32 entries, about 59 KB.
- In Godot: a `ColorRect` in a 640×360 `SubViewport` with a `canvas_item` shader. Records, anchors and tile lists are float data textures read with `texelFetch`. The shader writes colour times alpha plus light into the colour channels and the colour's alpha into the alpha channel; drawing that target over the scene with `blend_premul_alpha` gives "colour over the scene, plus light" from one target. No MultiMesh, no compute shader, no depth buffer.
- Particles become repeated domains. The angle around the centre is cut into sectors; each sector holds one fireball or spark whose distance, size and timing come from a hash of seed and sector number. A cell evaluates its own sector and the two next to it, so the cost per cell does not depend on the particle count. Lightning and trails are the distance from the cell to a line through anchor points.

Risks of the screen-wide pass:

1. **The look.** One particle per sector is more regular than free particles. Several sector layers with different counts and offsets hide this, at more cost per cell. Whether the pixelfx level of detail survives is what the proof of concept has to show.
2. **Wasted evaluations.** Every cell of a tile runs the bounds test of every effect listed for the tile. Thin, long shapes such as lightning list many tiles.
3. **One shader for all kinds.** A compile error in one kind stops every effect. The shader grows with each kind.
4. **Cost per evaluation.** A function that draws a whole explosion is about 50 to 150 arithmetic steps, against 10 to 20 for one quad's disc. The bet is 10 to 20 times fewer evaluations.

A stage 1 that settles this: the same explosion drawn three ways (today's CPU port, plain instanced quads, the screen-wide pass) in one scripted scene at 400, 2,000 and 5,000 live blasts, with GPU time read from `RenderingServer.viewport_get_measured_render_time_gpu`.

## 8. Screen-wide layers per component type (the author's proposal after round 2)

The proposal: a small, fixed set of layers that each cover the whole screen, one per kind of component (ground marks, smoke, fire, sparks, light). A new effect adds its components to the layers. Each layer computes its whole frame with one function and is drawn once. More effects do not add draw calls.

Nothing in this section is measured.

### Where the proposal is weak as stated

1. **Draw calls were never the cost.** Round 1 had about five and round 2 had one. The cost is the work per cell.
2. **"One function computes the whole layer" can mean two different things, and one of them already failed.** If the layer's function looks at every component for every cell, it is the round 2 screen-wide pass split by component type: the work is still cells × components that reach the cell, and the same cap and drop problems return.
3. **The version that works needs every layer to be a sum.** Each component adds a value into the layer's field at its own position; then one function per layer turns the summed field into pixels. A sum does not care about order, so nothing is sorted, capped or dropped. That only holds for blends where order does not matter. Godot's 2D blend modes are mix, add, subtract, multiply, premultiplied alpha and disabled; there is no "take the larger value", so fields have to add up.

### How the working version runs

- **Accumulate.** Per layer, one instanced draw call adds each live component's falloff (a soft disc from a lookup texture) into that layer's field. The fragment work is one texture read and one add. Fields that are smooth can be smaller than the grid: light at a quarter of the grid in each direction (160×90), smoke at half, fire at full size.
- **Resolve.** Per layer, one full-grid shader reads the field once per cell and produces the pixel: heat through the colour ramp, density through a dither threshold or translucency, bands for rims, scrolling noise for flame tongues. This cost is 230,400 cells per layer, whatever the number of effects. The hard pixel grid, the dither and the ramp steps are made here, so a coarse field still gives crisp cells, the way a low-resolution distance field gives sharp text.
- **Layer order is fixed:** ground marks, smoke, fire, sparks, light. Each layer is its own target, so ground marks can be drawn under enemies and the rest over them. That answers round 2's finding R2-B11.
- **Slow tails are stamped once.** Scorch and old smoke go into a target that is not cleared (`SubViewport` clear mode `NEVER`) and fades a little each frame. A scorch then costs one stamp when the blast starts, not a draw per frame for 1.6 s.
- **Free particles stay.** A component is a record written when the effect starts (start time, life, position, velocity, drag, size, strength, hue). The vertex shader places it from those values and the time. Smoke left by a dying fireball is decided when the blast starts and given a later start time.
- **Thin things are their own layer.** Sparks, shrapnel and lightning are 1 to 2 cells wide and cannot go through a coarse field. They are drawn at full grid size as small instances with additive blending. Their fill is small.

### What it buys, as estimates

| Per blast of radius 20, per frame | Round 1 quads | Layer fields |
|---|---|---|
| Light, cells filled | about 24,000 at full size | about 1,500 at a quarter size |
| Smoke, cells filled | about 5,000 | about 1,250 at half size |
| Fire, cells filled | about 7,000, three ordered circles per fireball | about 2,500, one soft disc per fireball |
| Work per filled cell | shape test, ramp, dither, blend | one texture read, one add |
| Fixed cost per frame | none | 230,400 cells × the number of layers in use |

At 2,000 blasts that is roughly 10 million cheap fragment runs plus about 1 million resolve runs, against 80 million heavier ones. A factor of 5 to 10 in GPU work is plausible. The fill still grows with the number of effects; only the resolve does not.

Where 300 blasts overlap, the fields are full and the picture is one large fire. Anything skipped there cannot be seen, so a density count on the CPU can thin out new components in full areas without holes. In round 2 the cap cut visible squares; here the saturation hides it.

### What it gives up

1. **Order inside a layer.** No smoke puff is in front of another; they merge into one cloud. An old blast's smoke can never cover a new blast's fire.
2. **A look per effect.** All fire in the game is drawn by one fire function, all smoke by one smoke function. Effects differ in what they spawn, where, when, how strongly and in which hue, not in how their pixels are drawn. A new material (ice, poison, arcane) is a new layer.
3. **Separate fireballs.** Fifteen fireballs become one lobed mass with bands, not fifteen balls each with a rim, a core and a highlight. Today's explosion draws the second; this draws the first. It is a different art style.
4. **Free palettes.** A summed field cannot keep an 8-step ramp per effect. It can carry a hue next to the strength (three more channels), and the ramp is then derived from the hue, as `ramp(c)` in `explosion.rs` already does.
5. **Step-by-step simulation,** as in the earlier GPU concepts, unless the CPU uploads every component every frame.

### Risks

1. **Small effects at a coarse field.** A blast of radius 7.5 is under two field cells wide at a quarter size. Small fire has to accumulate at full size or it flickers and loses shape.
2. **Precision.** Hundreds of faint contributions in 8 bits per channel band and clip. The fields need 16-bit targets (`use_hdr_2d`, Forward+ and Mobile only).
3. **Fading targets.** A fade by multiplication stalls at low values in 8 bits; the lasting target needs 16 bits or a subtract. It also has to move with the camera once a game scrolls. This game does not scroll.
4. **The fixed cost is paid even for one effect:** every layer in use resolves 230,400 cells. Layers with no live component must be skipped.
5. **The number of layers grows with the art.** Each material is another field and another full-grid resolve.
6. **The look is unproven.** Whether banded, merged fire reads as "pixelfx detail" to the author can only be judged from a picture.

### Checked against Godot 4.7 docs

- `canvas_item` blend modes: `blend_mix`, `blend_add`, `blend_sub`, `blend_mul`, `blend_premul_alpha`, `blend_disabled`. No maximum blend.
- `SubViewport.render_target_clear_mode` has `CLEAR_MODE_NEVER`.
- `Viewport.use_hdr_2d` gives a 16-bit-per-channel 2D target.

## Sources

- Game measurements: `/tmp/pfx-game-perf.md`; code in `~/.herdr/worktrees/vsurrivor+towerdefense/feature-pixel-fx/rust/src/pixelfx/`
- 2D per-instance uniforms merged for Godot 4.4: https://github.com/godotengine/godot/pull/99230
- Per-instance uniform limits, `canvas_item` support: https://docs.godotengine.org/en/stable/tutorials/shaders/shader_reference/shading_language.html
- `canvas_item` built-ins (`INSTANCE_ID`, `INSTANCE_CUSTOM`, `blend_add`, `blend_premul_alpha`, `blend_disabled`): https://docs.godotengine.org/en/stable/tutorials/shaders/shader_reference/canvas_item_shader.html
- MultiMesh (`use_colors`, `use_custom_data`, `buffer`): https://docs.godotengine.org/en/stable/classes/class_multimesh.html
- Material belongs on `MultiMeshInstance2D`, not the mesh: https://github.com/godotengine/godot/issues/104875
- Renderer feature table (compute shaders, web, RenderingDevice access): https://docs.godotengine.org/en/stable/tutorials/rendering/renderers.html
- Compute shaders need Forward+ or Mobile: https://docs.godotengine.org/en/stable/tutorials/shaders/compute_shaders.html
- `RenderingServer.texture_2d_update`, `canvas_item_add_multimesh`, `canvas_item_set_instance_shader_parameter`: https://docs.godotengine.org/en/stable/classes/class_renderingserver.html
- godot-rust web export (experimental, nightly, thread builds): https://godot-rust.github.io/book/toolchain/export-web.html
- godot-rust releases: https://github.com/godot-rust/gdext/releases
- 2D batching in the RenderingDevice renderers and its follow-up: https://github.com/godotengine/godot/pull/112481
