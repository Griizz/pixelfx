# Runtime glow: emission sheets + Godot bloom

Status: decided 2026-12-15 (owner). Replaces the baked halo (`src/core/halo.rs`) on `feature/rework-glow`.

## Why

The library's point is many effects. The halo bakes glow into an RGBA light sheet per look: CPU time at every bake (draw cost ~1.5× of the pre-glow code, measured over 245 effects), larger canvases (`halo_reach` up to 48 px per side), and a full RGBA texture per look in VRAM. Bloom at runtime moves glow to one screen pass whose cost does not grow with the number of looks.

## Decisions

| Topic | Decision |
|---|---|
| Emission format | One **R8 emission-strength plane per colour layer** (Back, Base, Front), same rect and page layout as that layer's colour sheet. 0 = does not emit. Colour comes from the colour sheet. ¼ of an RGBA light sheet, and only where something emits. |
| Bloom | Godot's **built-in 2D glow**: project `rendering/viewport/hdr_2d = true`, a `WorldEnvironment` with glow enabled. The layer shader adds `hue · strength · EMIT_SCALE` to the colour; values above the glow threshold bloom. |
| Source-less lights | Kept: the **Light layer stays**, only for raw lights (`Painter::add/light/glow*`, `sim::Lights`, act after-images). Effects without them bake no light sheet. |
| Branch | Continue on `feature/rework-glow`. The `glowing` scopes, per-group Glow controls and the port of all effects stay; only how emission becomes light changes. |

## What changes

- **Engine.** `Painter::glowing` keeps its contract (nested strengths multiply, one strength per pixel write). Instead of `halo::shine`, emitting writes store the strength into the current colour layer's emission plane. `halo.rs` and `halo_reach` go; effect reach no longer grows for glow, so canvases shrink back to what is drawn plus raw lights.
- **Strength encoding.** `u8 = round(clamp(strength / EMIT_MAX, 0, 1) · 255)`; `EMIT_MAX` covers the Glow range (0–2) times nested strengths.
- **The emission plane follows the colour it describes, on every write, glowing or not.** The colour layer's pixel is what blooms, so its strength must describe the colour that ends up there:
  - opaque write (`put`, runs, raster): `e = strength` inside a scope, **`e = 0` outside one**. A non-glowing pixel drawn over a glowing one must not bloom.
  - blended write with alpha `a`: `e = e·(1−a) + strength·a` (strength 0 outside a scope), the same "over" rule as the colour.
  - clearing or erasing a colour pixel clears its emission.
  This removes the `if self.emit > 0.0` gates at the write sites (painter.rs:525, 549, 642, 662, 720, 879): the plane is written whenever the layer has one. Allocate it lazily on the first emitting write per layer and frame, so effects that never glow pay nothing. Tests: glowing pixel then opaque plain pixel → 0; glowing then 50% plain blend → half; plain then glowing → full.
- **Sheets and metadata.** CLI writes `<id>.<layer>.emit.png` (grey) next to each colour layer that emits; `layers_json` gains `"emit": "<file>"` on those layers. `layers.png` gets an emission row.
- **Baker.** `LayerPixels` carries an optional emission plane; `SheetLayout` packs it on a companion page with the colour page's layout; page bytes become `w·h·bpp`; the VRAM budget counts both.
- **Godot plugin.** RD and RS routes create R8 companion textures. The colour-layer material samples the emission texture at the same UV and boosts `COLOR.rgb`. Docs state the project settings a game needs (`hdr_2d`, WorldEnvironment glow, threshold). Without HDR the boost clamps, and the effect looks as it does with glow off, only brighter.
- **Previews.** CLI contact sheets, `composite`, Studio and the wasm gallery apply a CPU model of Godot's 2D glow (the contract below), so previews match the game. This is preview-only and never baked into sheets.
- **Goldens.** Light sheets disappear for effects without raw lights; emission sheets get goldens; composited images change (previews use the CPU bloom).

## Gate result (2026-12-15, accepted)

Prototype: `/tmp/glow-gate/` (Godot 4.7.2, RX 6900 XT, 1080p, headless gamescope).

- Cost: glow pass +0.1–0.35 ms GPU, flat in play count; HDR 2D itself is most of the rest (+0.2 ms at 200 plays, +0.9 ms at 1000 on Forward+). VRAM +36 MB fixed. Compatibility supports `hdr_2d` + 2D glow.
- Look: Godot's bloom sums over area, so 1-px sparks barely glow while large emitters blow out; brightness thresholding made dark hues not glow at all.

Fixes adopted:
- **Shader adds light in the pixel's hue, scaled by strength only:** `m = max(c.r, c.g, c.b)`, `hue = c.rgb / max(m, HUE_FLOOR)`, `COLOR.rgb = c.rgb + hue · s · emit_scale`. `HUE_FLOOR = 0.35` stops grey smoke left over emitting pixels from blooming white. `emit_scale` is an `instance uniform` (per play), default 1.5; it works on both renderers.
- **Isolated-pixel boost at bake time:** `s' = min(EMIT_MAX, s · min(BOOST_MAX, (1 / coverage)^GAMMA))`, where `coverage` is the share of emitting pixels in the 5×5 window around the pixel. Defaults: `GAMMA = 0.5`, `BOOST_MAX = 3`. Sparks bloom; solid areas don't change. Applied when a frame's emission is output, never while drawing.
  - Measured in Godot 4.7.2 (demo `--showcase`, boost on vs off, mean screen-luma 0..255 in a ring 1–6 art px around each sparse emitter, ≤ 8 art px and alone): at 4 screen px per art px the boost doubles the glow around sparks (hit-spark ring 5.0 → 11.2, confetti 15.1 → 28.2) and adds 10–15 % around the sparse bits of torch and small-explosion; around dense flames it adds 15 % (torch) to 78 % (the hit-spark flash). At 2 and 1 screen px per art px a lone pixel blooms nowhere, boost or not (hit-spark +0.03 and +0.00): the glow thresholds after a half-resolution blur, and no boost the byte can carry reaches it there. The boost is therefore kept for the assumed zoom of 4.
  - Strengths below one byte as drawn count as emitting and are quantised after the boost. The byte saturates at `EMIT_MAX`, so at the default strength 1 the effective boost is at most 2×, and at Glow 2 there is none. Only emitting pixels are visited, so the cost follows them, not the layer's rect (weather/storm 0.55 → ~0.02 ms per frame, cherry-blossoms 0.37 → ~0.02 ms).
- Godot settings that looked right: WorldEnvironment glow, additive, threshold 1.0, intensity 1.0, strength 1.0, bloom 0, `hdr_scale` 2.0, levels 0–3 on, 4–6 off.

CPU preview bloom (KernelBench, `/tmp/kernel-bench/`): accumulate the emission light of a whole frame once, then blur it once per frame. On the 12 test effects the halo cost 16.8 ms, and this costs 11.6/13.5/16.5 ms (sum of mean ms/frame) at radius 8/24/48. Blurring once per glow scope instead costs up to 11× more on sparse, wide effects (confetti). Previews blur once per frame. The preview now follows Godot's own glow chain (see Contracts) instead of a box-blur approximation; on the 10 comparison effects it costs about 1.6× the old preview (1.6 ms against 1.0 ms mean per frame, release).

## Compatibility vs Forward+ (2026-12-15)

Question: earlier Compatibility captures looked more washed out than Forward+ with `hdr_2d` and glow. Ours or Godot's?

Answer: the washed-out look was the capture tool (fixed); what is left is Godot's. Method: demo `--showcase` (art px 4, 1080p, headless gamescope) on both renderers for fire/torch, explosions/nuke, ui/confetti, holy/smite, plus critters/bird and weather/fog as non-glowing controls; each with glow on, glow off (environment glow disabled, `hdr_2d` on) and `hdr_2d` off. A plain GDScript ramp and emitter scene (no pixelfx) isolated the engine behaviour.

- **Capture bug (ours, fixed).** The demo's `srgb8` encoded every HDR screenshot as if linear. Forward+'s HDR 2D buffer is linear (grey 0.5 is stored as 0.214), but Compatibility's is already sRGB-encoded (0.5 is stored as 0.5; `rasterizer_gles3.cpp` blits it unchanged, `post.glsl` writes sRGB), so Compatibility captures were encoded twice: mid-greys 0.5 became 0.73, an 0.3 clear colour became 149 instead of 76. After the fix, Compatibility and Forward+ with glow off differ by 0.01-0.11 grey levels on average (before: 30.5), for our effects and for the non-glowing controls, so the colour shader, the `CanvasTexture` binding and the RenderingServer texture path behave the same on GLES3. The emission read works there: halos appear only on emitters, in their hue, and grow with `emit_scale`.
- **Glow (Godot).** Compatibility's glow has four fixed levels, screen blend clamped at 1.0, ignores `glow_levels`/`glow_strength`/`glow_blend_mode`/`glow_mix`; Forward+ has seven levels, linear light, additive. Plain emitter test, same settings: Compatibility adds 8-12× less light and a visible halo of about 20 px against more than 70 px. Added light as a share of Forward+'s at `glow_intensity` 1/2/3: ui/confetti 23%/55%/79%, fire/torch 8%/32%/50% (plain emitter: 9-12% / ~25% at 1/2, 43-56% at 4); large flames whiten with it.
- **Dark crush (Godot).** `post.glsl`'s polynomial sRGB conversion (`tonemap_inc.glsl`) is not invertible near black, so any enabled glow darkens values below ~0.15 and clips those under ~0.05 to 0: grey 0.0625 shows 11/255 instead of 16, the 0.012/0.014/0.025 ground shows 0/0/0 instead of 3/4/6 (also with `hdr_2d` off).
- **Translucency (Godot).** Forward+ `hdr_2d` blends in linear light, Compatibility in gamma space; weather/fog is 57 vs 34 of 255 with glow off, and equal (3 levels of difference) with `hdr_2d` off.

Mean |difference| Compatibility vs Forward+ (0-255 per channel, 1280×720, one frame per effect):

| effect | glow off | glow on | `hdr_2d` off |
|---|---|---|---|
| fire/torch | 0.11 | 5.61 | 4.29 |
| explosions/nuke (frame 8) | 2.72 | 9.49 | 2.00 |
| ui/confetti | 0.08 | 6.24 | 4.29 |
| holy/smite | 0.01 | 4.81 | 4.35 |
| critters/bird (control) | 0.02 | 4.33 | 4.32 |
| weather/fog (control) | 8.08 | 11.28 | 3.34 |

Decision: no plugin or shader change. Documented in the plugin README ("Compatibility looks different from Forward+") with the settings that reduce it. Previews (CLI, Studio, gallery) model Forward+.

## Contracts

- `EMIT_MAX = 2.0`. Sheet byte `u8 = round(clamp(s / EMIT_MAX, 0, 1) · 255)`, so 128 ≈ 1.0. `s` = the product of nested `glowing` strengths × the effect's `light` option (`Painter::light_k`), as the halo used.
- Core bake output: `DrawnLayer { layer, rect, rgba, emit: Option<Vec<u8>> }`. `emit` has the same rect, 1 byte per px, boost applied, and is `None` when nothing in that layer emits this frame. Never set for `Layer::Light`.
- Previews: `composite` and `composite_layers` model Godot 4.7.2's 2D glow with the demo's settings (`hdr_2d`, additive, intensity 1, strength 1, bloom 0, HDR threshold 1, scale 2, luminance cap 12, levels 0–3 at weight 1, bicubic upscale), in linear light and converted to sRGB at the end (`emission::bloom`, `lit_px`). Each emitting pixel adds `hue · s · EMIT_SCALE · alpha` to its own colour (it clips to white like the game); level 0 averages the image 2 × 2 (half the screen resolution, softens fireflies by `x / (1 + luma / 12)`), blurs it with the engine's 9-tap kernel and keeps `x · smoothstep(1, 3, max(x))` of the *blurred* result (so a lone pixel lights nothing around it); levels 1–3 average and blur the previous one; the four levels are summed with a cubic B-spline. Godot works at screen resolution, so the reach in art pixels depends on the zoom the game shows its art at: previews (CLI, Studio, gallery) assume 4 screen pixels per art pixel (`GLOW_ZOOM` = 4). A game showing its art at a lower zoom gets a wider glow in art pixels than the preview, at a higher zoom a narrower one. Studio will read the zoom from the project's settings and apply it; until then it is fixed at 4. Layer sheets never contain bloom. `--flat` sheets are composites for engines without a bloom pass, so they do include it, and their canvas grows to fit it. Left out: GPU float16 rounding and filtering, screen-edge clamping, and the sRGB-space alpha blend of translucent colour pixels, which Godot does in linear light.
- Light layer: only raw lights (`Painter::add/light/glow*`, `sim::Lights`, act after-images). `halo.rs`, `Emit`, `shine`, `halo_reach`, `HALO_MAX` are deleted.

## Gate before the rework (done)

Prototype in the Godot demo, outside the plugin plumbing: emission sheets exported for fire/torch, explosions/nuke and ui/confetti, drawn with the boosting shader under `hdr_2d` + built-in glow, Forward+ and Compatibility.

Measure:
- GPU frame time with glow on vs off at 1920×1080, idle scene and a crowded one (e.g. 200 plays)
- VRAM: the HDR buffer and glow chain vs today's light sheets for the same plays
- the look at the game's scale (pixel art at 2–4× zoom)

Continue only if cost and look are acceptable to the owner.

## Open questions

- Preview zoom: `GLOW_ZOOM` is fixed at 4. Studio should read the game's zoom from the project's settings and apply it; the CLI and gallery stay at 4 until they have a source for it.
- ~~Does Compatibility (GL) support 2D HDR and glow in Godot 4.7 the same way?~~ It supports them, with a weaker glow and darker darks and translucency than Forward+; see "Compatibility vs Forward+".
- `EMIT_SCALE` default and whether games can tune it per effect (shader uniform per play via `modulate` or instance uniform).
- Pixel-art look: bloom at screen resolution is smooth; a low-res viewport keeps it pixelated. Game's choice, documented.
