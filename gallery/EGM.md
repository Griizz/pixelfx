# gallery

## Overview

The static browser front end for pixelfx. `app.js` loads the Rust engine compiled to WebAssembly and shows every effect as a canvas tile that animates once it scrolls into view. Opening a tile shows a detail dialog with playback options, sprite-sheet export, and a CLI snippet. `pixelfx build-gallery` ([`src/cli/build_gallery.rs`](../src/cli/EGM.md)) copies this directory into `dist/gallery` and `dist/page`.

## Interface

- `[gallery/app.js:import]`: `import init, { catalog, Live, layer_frames, sheet_frames } from "../dist/gallery/pkg/pixelfx.js"`. These are the WASM exports of `crates/pixelfx-effects/src/wasm.rs`. `[src/cli/build_gallery.rs:DEV_IMPORT]` rewrites this path to `./pkg/pixelfx.js` in `dist/`.
- `[gallery/app.js:init]`: the top-level `const { memory } = await init();` keeps the WASM linear memory. Pixel data is read from it.
- `[gallery/app.js:catalog]`: `JSON.parse(catalog())` gives `{effects, categories, pal, backdrops}`. `FX` is the effects list with `name` copied up from `meta.name`.
- `[gallery/app.js:Player]`: the only class. `constructor(canvas, fx, aspect, pad)`, `layout`, `setBg`, `setView`, the getter `acted`, `restart`, `tick`, `seek`, `render`, `free`. Each Player wraps one WASM `Live`.
- Module-private functions: `isScreen`, `el`, `$`, `build`, `chips`, `setCat`, `filter`, `openDetail`, `actFacts`, `btn`, `bakeOpts`, `showLayers`, `code`, `sheet`, `wireDetail`, `frameLoop` (`[gallery/app.js:<name>]`). The file has no `export` statements.
- `[gallery/index.html]`: loads `app.js` as `<script type="module">`. It provides the element ids that `app.js` looks up: `#count`, `#grid`, `#chips`, `#q`, `#none`, `#detail`, `#big`, and `#d-*` (close, name, id, desc, facts, play, again, speed, bg, pal, seed, flip, actor, make, view, src, copy, code, sheet).
- `[gallery/index.html:<!--BODY-->]`: the `<!--BODY-->` … `<!--/BODY-->` markers. `[src/cli/build_gallery.rs]` cuts the page body out between them and fails if either marker is missing.

## Invariants

- `[gallery/app.js:init]`: top-level await, so no UI code runs until WASM initialisation resolves.
- `[gallery/app.js:Player.layout]`: calls `this.live?.free()` before every `new Live`, so a Player owns at most one `Live`. `[gallery/app.js:wireDetail]` frees the detail player when the dialog closes and sets `detail` to null.
- `[gallery/app.js:Player.tick]`: the accumulator is capped at 0.25 s. A non-loop effect restarts once it has been done for more than 0.45 s.
- `[gallery/app.js:frameLoop]`: `dt` is capped at 0.1 s. While the detail dialog is open, only the detail player ticks. A tile ticks only when it is visible and not hidden. With reduced motion, it also has to be hovered.
- `[gallery/app.js:Player.acted]`: an effect is acted only when `fx.act` exists, the actor toggle is on, and the view is `"sheet"` or `"layered"`.
- `[gallery/app.js:build]`: a tile's Player is created lazily on its first intersection (IntersectionObserver `rootMargin: "200px"`).
- `[gallery/app.js:setCat]`: an unknown category id falls back to `"all"`.
- `[gallery/app.js:sheet]`: frame count is `max(1, round(duration*fps) + (loop ? 0 : 1))`, the same formula as `[crates/pixelfx-effects/src/wasm.rs:sheet_frames]`. The `"sheet"` view exports one flat sheet. Every other view exports one sheet per layer, then a grey emission sheet (labelled as emission) per layer that emits light, from `layer_frames`'s `emit_layers` and `take_emission()` (R8, `w*h` bytes a cell, 255 = `EMIT_MAX`). The live view keeps showing the composites, bloom included. Cells are sliced by the `w`/`h` the bake returns (cropped to the drawn pixels), not `meta.size`; the caption shows the returned pivot.
- `[gallery/app.js:showLayers]`: the detail dialog's layers row and view buttons (`layered`, each layer, `one sheet`) come from `layer_frames`, the layers the effect drew on with the options as set, not from the catalog (which carries none). They are rebuilt when the dialog opens and when a re-rolled seed or another palette changes the look; a layer view that is no longer drawn falls back to `"layered"`.
- `[gallery/app.js:wireDetail]`: a re-rolled seed is an integer from 1 to 9999.

## Side Effects

- `[gallery/app.js:init]`: the wasm-bindgen glue fetches `pixelfx_bg.wasm`. `app.js` makes no fetch or XHR calls of its own.
- `[gallery/app.js:Player.render]`: copies `w*h*4` bytes from `memory.buffer` at `live.pixels_ptr()` into canvas `ImageData` (`putImageData`).
- `[gallery/app.js:setCat]`: `history.replaceState` writes the category to the URL hash. The module reads `location.hash` on load and listens for `hashchange`. It calls `window.scrollTo` when the change does not come from the hash.
- `[gallery/app.js:wireDetail]`: the copy button calls `navigator.clipboard.writeText`. If that fails, it selects the text instead.
- `[gallery/app.js:sheet]`: `canvas.toDataURL("image/png")` and inserts the resulting `<img>` elements into `#d-sheet`.
- `[gallery/app.js:code]`: sets the `#d-src` link to `https://github.com/patch-gg/pixelfx/blob/main/src/fx/<id>.rs` (`REPO`). This only sets the link and makes no request.
- `[gallery/index.html:link]`: loads Google Fonts CSS (Funnel Sans, Red Hat Mono) from `fonts.googleapis.com` / `fonts.gstatic.com`.
- No `localStorage` use.

## Verification

- Run: `cargo test`. It does not exercise this directory. Build and serve the gallery with `pixelfx build-gallery` then `pixelfx serve`.
