# tools

## Overview

Node CLI scripts for authoring, checking, rendering and publishing effects. Shared code: [lib](./lib/EGM.md).

npm scripts: `render` → `render.mjs`, `check` → `check.mjs`, `gallery` → `serve.mjs` (package.json).

## Interface

| CLI | Args | Writes |
|---|---|---|
| `render.mjs <id\|category\|pattern>...` | `--gif --mp4 --sheet --all --no-actor --max N --zoom N --scale N --bg K --seed N --fps N --opts JSON --out DIR --loops N` | `<out=records>/<id>/contact.png`, `anim.gif`, `anim.mp4`, `<name>.png` + `<name>.json` [render.mjs] |
| `check.mjs [patterns...]` | none = every effect | nothing; prints `ok/warn/FAIL` per effect and a summary [check.mjs] |
| `act.mjs <patterns...>` | `--mp4 --sheet --no-target --from S --to S --step S --cols N --zoom N --bg K --out FILE --seconds S` | `records/act/<cat>-<name>.png`, `.mp4`, or `.sheet.png` + `.sheet.json` [act.mjs] |
| `compare.mjs <patterns...>` | `--frames N --out FILE` | `records/compare.png` by default [compare.mjs] |
| `sheets.mjs [patterns...]` | none = all | `sheets/<id>.png` + `.json`; `sheets/index.json` only when run with no args [sheets.mjs] |
| `montage.mjs <out.mp4\|.gif\|.png>` | `--ids a,b --category c --pick N --cols --rows --cell WxH --scale --seconds --fps --bg --stagger --rest --gap` | the given file (PNG = single frame at 45%) [montage.mjs] |
| `new.mjs <category>/<name>` | `--loop` | `src/fx/<category>/<name>.js` from a template [new.mjs] |
| `index.mjs` | none | `src/fx/index.js`, `docs/CATALOG.md`, and `README.md` `<!-- count -->` / `<!-- catalog -->` blocks [index.mjs] |
| `list.mjs [words...]` | none | nothing; prints matching effects [list.mjs] |
| `serve.mjs [port=8080]` | none | nothing; HTTP server over repo root [serve.mjs] |
| `build-gallery.mjs` | none | `dist/gallery/` (app.js, fonts/, style.css, index.html) and `dist/page/` (index.html, app.js) [build-gallery.mjs] |

## Invariants

- `check.mjs` exits 1 if any effect fails, else 0 [check.mjs]
- `check.mjs` errors: missing `meta.name/desc(≥12)/tags`, `size` outside 8..480, bad `origin`, `duration` outside 0..12, `bg` not in `BACKDROPS`, reserved option names `x y flip angle light`, `Math.random` in source, draws nothing, undefined colour with a 4-step palette, non-determinism, invalid `act` data [check.mjs]
- `check.mjs` warnings: spill outside canvas (24 px margin), glow spill >60 px, one-shot not empty at end, loop seam, median frame >4 ms, desc >180 chars, act pose issues [check.mjs]
- `render.mjs` exits 1 with usage when no ids; exits 1 if any effect fails to render [render.mjs]
- `new.mjs` requires kebab-case `<cat>/<name>` and refuses to overwrite [new.mjs]
- `index.mjs` orders by `src/fx/categories.js`, then id; skips effects that fail to load [index.mjs]
- `serve.mjs` redirects `/` → `/gallery/`, returns 403 outside `ROOT`, `cache-control: no-store` [serve.mjs]
- `montage.mjs` exits 1 without an output file [montage.mjs]

## Side Effects

- File writes as listed in Interface; GIF/MP4 need `ffmpeg` on PATH [render.mjs] [act.mjs] [montage.mjs]
- `index.mjs` rewrites tracked sources: `src/fx/index.js`, `docs/CATALOG.md`, `README.md` [index.mjs]
- `check.mjs` temporarily patches `Painter.prototype.put` and restores it [check.mjs]
- `build-gallery.mjs` bundles with esbuild [build-gallery.mjs]
- `serve.mjs` listens on a TCP port [serve.mjs]

## Verification

- Run: `npm run check` (or `node tools/check.mjs <pattern>` for a subset).
