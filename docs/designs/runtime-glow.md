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
- Godot settings that looked right: WorldEnvironment glow, additive, threshold 1.0, intensity 1.0, strength 1.0, bloom 0, `hdr_scale` 2.0, levels 0–3 on, 4–6 off.

CPU preview bloom (KernelBench, `/tmp/kernel-bench/`): accumulate the emission light of a whole frame once, then blur it once per frame. On the 12 test effects the halo cost 16.8 ms, and this costs 11.6/13.5/16.5 ms (sum of mean ms/frame) at radius 8/24/48. Blurring once per glow scope instead costs up to 11× more on sparse, wide effects (confetti). Previews blur once per frame. The preview now follows Godot's own glow chain (see Contracts) instead of a box-blur approximation; on the 10 comparison effects it costs about 1.6× the old preview (1.6 ms against 1.0 ms mean per frame, release).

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
- Does Compatibility (GL) support 2D HDR and glow in Godot 4.7 the same way? The gate answers it.
- `EMIT_SCALE` default and whether games can tune it per effect (shader uniform per play via `modulate` or instance uniform).
- Pixel-art look: bloom at screen resolution is smooth; a low-res viewport keeps it pixelated. Game's choice, documented.
