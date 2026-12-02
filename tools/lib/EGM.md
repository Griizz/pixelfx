# tools/lib

## Overview

Shared helpers for the CLI tools: locate effects, render frames, lay out sheets, encode PNG, drive ffmpeg. Not part of the package `exports`.

## Interface

- `ROOT`, `FX_DIR`: repo root and `src/fx` absolute paths [fxlib.mjs:ROOT] [fxlib.mjs:FX_DIR]
- `allIds(dir?) → string[]`: sorted `"<category>/<name>"` ids [fxlib.mjs:allIds]
- `resolveIds(patterns, dir?) → string[]`: matches exact id, category, `*` glob, or `.js` path [fxlib.mjs:resolveIds]
- `loadEffect(id, dir?) → Promise<{ id, file, mod, meta }>`: imports fresh, fills meta defaults `{ fps:30, bg:"dark", loop:false, duration:1, tags:[], options:{} }` [fxlib.mjs:loadEffect]
- `renderFrames(fx, { fps, seed, bg, margin, actor, options }) → { w, h, fps, n, frames:[{ t, color, clear, raw, light }], margin }` [fxlib.mjs:renderFrames]
- `renderAct(fx, { fps=60, pad=6, bg, seed, options, actor, target, seconds, hold=0.3 }) → { w, h, fps, n, frames:[{ t, frozen, color, clear }], pivot }` [fxlib.mjs:renderAct]
- `isScreen(meta)`: ≥320 wide and 16:9 [fxlib.mjs:isScreen]
- `edgeFade(frame, E=8)`: eases light over the last E edge pixels, in place [fxlib.mjs:edgeFade]
- `upscale(rgba, w, h, k)`: nearest-neighbour [fxlib.mjs:upscale]
- `canvas(w, h, fill?) → { w, h, data, paste, text, rect, png }` [fxlib.mjs:canvas]
- `textWidth` (re-export of `src/core/font.js`) [fxlib.mjs:textWidth]
- `pickFrames(n, max=16)`, `contactSheet(fx, r, { max, width, title, zoom }) → PNG Buffer` [fxlib.mjs:pickFrames] [fxlib.mjs:contactSheet]
- `spriteSheet(fx, r, name) → { png, json }`: Aseprite-style JSON with `meta.pixelfx` block [fxlib.mjs:spriteSheet]
- `writeVideo(file, r, k, { loops=1 }) → boolean`: GIF or MP4 (by extension) via ffmpeg [fxlib.mjs:writeVideo]
- `save(file, buf) → file` [fxlib.mjs:save]
- `encodePNG(w, h, rgba) → Buffer`: RGBA8 PNG, Sub filter, zlib level 9 [png.mjs:encodePNG]

## Invariants

- Category dirs and files starting with `_` are not effects [fxlib.mjs:allIds]
- `loadEffect` throws when the module has no `meta` or neither `draw` nor `create` [fxlib.mjs:loadEffect]
- Frame count is `max(1, round(duration*fps) + (loop ? 0 : 1))` [fxlib.mjs:renderFrames]
- `edgeFade` runs only when `margin === 0` and the effect is not full-screen [fxlib.mjs:renderFrames]
- `bg: "none"` composites without a backdrop [fxlib.mjs:renderFrames] [fxlib.mjs:renderAct]
- MP4 output is padded to even dimensions, yuv420p, libx264 crf 14; GIF uses a ≤255-colour palette, no dither, infinite loop [fxlib.mjs:writeVideo]
- `writeVideo` returns `false` if ffmpeg cannot be spawned; throws on non-zero exit [fxlib.mjs:writeVideo]
- No npm dependencies: PNG built on `node:zlib` [png.mjs:encodePNG]

## Side Effects

- `loadEffect` dynamically imports effect files with a `?v=<mtime>` cache-buster [fxlib.mjs:loadEffect]
- `resolveIds` logs `no effect matches <p>` to stderr [fxlib.mjs:resolveIds]
- `writeVideo` spawns `ffmpeg` and creates the output dir [fxlib.mjs:writeVideo]
- `save` creates parent dirs and writes the file [fxlib.mjs:save]

## Verification

- Run: `npm run check` (exercises `allIds`/`resolveIds`/`loadEffect` via `tools/check.mjs`).
