# pixelfx-godot

Plays pixelfx effects in a Godot 4.7 game. Each effect look is baked into sprite sheets on worker threads, uploaded within a per-frame byte budget, and drawn into four layer canvas items your game owns. Painting costs nothing on the main thread.

## Setup

In your gdext crate's `Cargo.toml`:

```toml
[dependencies]
godot = { version = "0.5.6", features = ["api-4-7", "experimental-threads"] }
pixelfx-godot = { git = "https://github.com/Griizz/pixelfx" }
# Optional: the 244 example effects. Leave it out if you bring your own `&'static Effect`s.
pixelfx-effects = { git = "https://github.com/Griizz/pixelfx" }
```

`pixelfx-godot` re-exports the engine crate as `pixelfx_godot::pixelfx`, so `Effect` and `Opts` (`pixelfx_godot::pixelfx::core::{Effect, Opts}`) and `pixelfx_godot::Anchors` for actor shapes need no dependency line of their own. Your own effects are plain `Effect` statics; `pixelfx-godot` does not depend on `pixelfx-effects`. To keep them in a crate Studio can open, see [Effects in your game](#effects-in-your-game).

**`experimental-threads` is required.** Bakes run on worker threads, so the godot crate must be built with this feature. It relaxes gdext's binding thread checks for your whole game build, not only for this library. Cargo unifies features, so `pixelfx-godot` turns it on for you; list it yourself anyway so the requirement is visible.

**`panic = "unwind"` is required.** A panicking effect is contained with `catch_unwind`: that look (and variant) draws nothing and is logged once, and the game keeps running. With `panic = "abort"` in your profile the build fails with `pixelfx-baker contains effect panics with catch_unwind and needs panic = "unwind"`. Hangs, stack overflow and allocation failure are not contained.

## Usage

`FxServer` lives on the main thread (it is not `Send`). Create the four layer parents yourself, place them in your scene and give them their z-index: draw order is yours.

```rust
use godot::prelude::*;
use godot::classes::RenderingServer;
use pixelfx_godot::pixelfx::core::Opts;
use pixelfx_godot::{FxConfig, FxServer, Placement};

let mut fx = FxServer::new(FxConfig::default());

// Back, Base, Front, Light parents under some canvas item `own`, already z-ordered.
let mut rs = RenderingServer::singleton();
let mut parents = [Rid::Invalid; 4];
for (z, parent) in parents.iter_mut().enumerate() {
    *parent = rs.canvas_item_create();
    rs.canvas_item_set_parent(*parent, own);
    rs.canvas_item_set_z_index(*parent, z as i32 + 1);
}
let ground = fx.target_set(parents);

// Only for effects that paint around a body (`meta.actor != 0`): one byte per pixel, non-zero = body.
let shape = fx.register_shape(&mask, [w, h], [(w / 2) as f32, h as f32], None);
// let aura = fx.attach(aura_effect, &opts, Some(shape.clone()), ground)?;
// fx.set_shape(aura, Some(next_frame_shape))?;      // the body changed: same options, new look

let explosion = pixelfx_effects::fx::get("explosions/small-explosion").unwrap();
let mut opts = Opts::new();
opts.set("size", 1.2);
let h = fx.attach(explosion, &opts, None, ground)?;     // pins the look; a miss starts a bake; draws nothing
opts.set("size", 1.5);
fx.set_look(h, &opts)?;                                 // set_look and set_shape are the only calls after attach that can bake

let p = fx.spawn(h, Placement::frame(Vector2::new(100.0, 80.0)))?;
fx.place(p, Placement::frame(Vector2::new(104.0, 80.0)).mirrored())?; // never bakes
fx.stop(p);                                             // ends a looping play; one-shots end by themselves
fx.detach(h);                                           // drops the pin; live plays still finish

// Every game frame, in _process:
fx.tick(delta);
let s = fx.stats();
```

`attach(effect, &opts, shape, set)` returns `AttachError::NeedsShape` for an actor effect without a shape, and so does `set_shape(h, None)` on one. `spawn` and `place` return `PlacementError::Unsupported` (a mode the effect does not declare, or `Rotation::Quarter(n)` with `n > 3`), `PlacementError::FreeAngle` (`Rotation::Free`, or a strip whose ends, rounded to whole art px, are neither level nor plumb, on an effect without `meta.free_angle`), and `spawn` on a detached handle returns `PlacementError::StaleHandle`. Otherwise stale handles and play ids are ignored, so you need not track when plays end. `Placement::strip(from, to)` tiles a seamless effect along a horizontal or vertical line (its rotation is the line's; `mirrored()` flips it across the line); `rotated(Rotation)`, `mirrored()` and `modulated(Color)` adjust any placement. Positions round to whole art px (`FxConfig::art_px` canvas units each).

Options are rounded to the effect's steps, so nearby values share one sheet. A look change whose new look is already on screen elsewhere switches at once; otherwise the old look keeps drawing for new spawns while the new one bakes. Plays finish on the look they started with. Frames that are not baked yet are skipped, never waited for.

`set_shape(h, shape)` swaps the body an actor effect paints around and keeps its options, for an enemy whose body frame changes. Each distinct shape is its own look and bake.

### Attachment ownership

Whoever decides an effect's look owns its attachment. A tower whose explosions follow its current element keeps one attachment and spawns a play at each impact; a shot that lands after the tower switched element explodes in the new element. If an explosion must keep the look its bullet was fired with, attach one attachment per bullet when it fires (a handle and a pin, no canvas items), spawn on it at impact, then detach it: the bullet's pin keeps that look resident while it flies.

### Variants

The server keeps one variant counter per effect and rounded look, shared by every attachment with that look. `attach`, `set_look` and `set_shape` take the next variant and bake it; the attachment's first `spawn` uses it and each later `spawn` takes the next one. Variant `v` is the effect painted with seed offset `v`, so repeated plays do not all look identical, and one-spawn attachments still spread across variants.

## Effects in your game

A game keeps its own effects in a plain library crate next to its gdext crate. pixelfx Studio opens the game, finds that crate by itself and edits its effects there; nothing is configured.

```
my-game/
├── godot/                       project.godot, scenes, my_game.gdextension
└── rust/                        the gdext crate; also the Cargo workspace root
    ├── Cargo.toml               [package] my-game (cdylib) + [workspace] members = ["fx"]
    ├── src/lib.rs               game code: my_game_fx::fx::get("fire/torch") -> FxServer::attach
    ├── target/                  Studio's scratch goes to target/studio/
    └── fx/                      the game's effects: a plain library crate
        ├── Cargo.toml           depends only on `pixelfx`
        └── src/
            ├── lib.rs           #[path = "fx/index.rs"] pub mod fx;
            └── fx/
                ├── index.rs     generated registry (all(), get())
                └── <category>/<name>.rs, <category>/_lib.rs
```

```toml
# rust/Cargo.toml
[package]
name = "my-game"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[workspace]
members = ["fx"]

[dependencies]
godot = { version = "0.5.6", features = ["api-4-7", "experimental-threads"] }
pixelfx-godot = { git = "https://github.com/Griizz/pixelfx" }
my-game-fx = { path = "fx" }

# effects are painted on worker threads: keep them fast in debug builds of the game
[profile.dev.package.my-game-fx]
opt-level = 3
[profile.dev.package.pixelfx]
opt-level = 3
```

```toml
# rust/fx/Cargo.toml
[package]
name = "my-game-fx"
version = "0.1.0"
edition = "2021"            # the edition the library's effect files are written for

[dependencies]
pixelfx = { git = "https://github.com/Griizz/pixelfx" }   # the same source as pixelfx-godot's
```

```rust
// rust/fx/src/lib.rs
#[path = "fx/index.rs"]
pub mod fx;
```

Studio finds the effects as the one workspace member whose `src/fx/` is a directory, mounted as `crate::fx`; the folder names are yours. The rules:

- Effects sit in folders of any depth: `rust/fx/src/fx/weapons/guns/smg.rs` is the effect `weapons/guns/smg` (`my_game_fx::fx::weapons::guns::smg`). A file directly in `fx/` is not an effect.
- Helpers shared by several effects go in their folder's `_lib.rs`, defined there and nowhere else. A child folder inherits its parent's helpers by starting its own `_lib.rs` with `pub use super::super::lib_::*;` (its own items take precedence). Code used by one effect stays in that effect; never copy a helper.
- `index.rs` is generated: Studio runs `pixelfx index` when an agent turn ends and when a history entry is reverted, if that changed the set of effect or `_lib.rs` files. Files added or removed with an external editor are not listed until you run `PIXELFX_FX_DIR=<my-game>/rust/fx/src/fx pixelfx index` by hand.
- New effects are written by Studio's agent: use New effect at the top of the effects list (an empty game has no folder to right-click; the category you type is created), or right-click an existing folder, New effect here…, describe it and pick reference effects (the game's or the pixelfx library's).
- Create `rust/fx/src/fx/` empty and add the first effect in Studio before the first `cargo build`.
- Run `cargo fetch --manifest-path rust/Cargo.toml` once before opening a fresh game in Studio: Studio runs cargo offline.
- Open the game with `pixelfx-studio <my-game>` (from the pixelfx checkout: `cargo run --release -p pixelfx-studio --features gui -- <my-game>`), or with Open project… in Studio.
- Effects are source the game owns. Save in Studio writes the tuned defaults into the effect file; the game picks them up at its next `cargo build`.
- A shipped game contains the effects compiled into its one extension library: no Studio and no effect sources.

In game code, `my_game_fx::fx::get("fire/torch")` returns `Option<&'static Effect>`; unwrap it before `FxServer::attach`:

```rust
let torch = my_game_fx::fx::get("fire/torch").expect("fire/torch is registered");
let h = fx.attach(torch, &opts, None, ground)?;
```

The effects crate is an `rlib` linked statically into the game's extension library, so a shipped game holds the same code as with effects in the gdext crate. In development `opt-level = 3` keeps bakes fast in a debug game, and Studio can preview an effect that chains another (`crate::fx::<category>::<name>`) because the crate builds without Godot.

An effect edit still relinks the game's extension. Measured on an effects crate of 980 effects, `cargo check` after an edit took about 20 s without incremental compilation and 6.4 s with it (`CARGO_INCREMENTAL=1`). On some setups cargo does not enable incremental compilation by default; `CARGO_INCREMENTAL=1` turns it on. Studio sets it for its own builds.

## Renderer routes

- **Forward+ and Mobile**: the RenderingDevice route. All texture work for a game frame goes to the render thread as one batch, and the main thread never waits for the render thread; uploads stream into a canvas and the finished sheet is copied into pages on the GPU.
- **Compatibility**: the RenderingServer route, on the main thread. Each frame is its own small texture while baking; the finished sheet's pages (at most 1 MiB each) replace them. Textures are limited to 2048 px per side (the OpenGL ES 3.0 / WebGL 2 minimum), so an effect frame larger than that fails there (logged once, draws nothing).

The route is picked by renderer. `FxConfig::route = Some(Route::Rs)` forces the Compatibility route (for testing); `Some(Route::Rd)` asks for RenderingDevice and falls back with a warning when there is none.

## Glow

Pixels an effect paints inside `glowing` scopes carry an emission strength. The sheets keep it in an `R8` companion texture per colour layer (a byte a pixel, `EMIT_MAX` = 2.0 at 255), and the layer shader adds `hue × strength × emit scale` to the pixel's colour, where `hue` is the colour divided by its largest channel (at least 0.35). Boosted values go above 1.0; Godot's 2D glow blooms them. The library draws no glow itself, so a game needs two project settings:

- `rendering/viewport/hdr_2d = true`. Without it the 2D buffer is 8-bit and the boost clamps: effects look as they do with glow off, only brighter. Costs about +0.2 ms GPU at 200 plays on Forward+.
- A `WorldEnvironment` with an `Environment` that has `background_mode = Canvas` and glow on, additive, threshold 1.0, intensity 1.0, strength 1.0, bloom 0, `glow_hdr_scale` 2.0, levels 1-4 on and 5-7 off. `demo/main.tscn` is a working one. Both Forward+ and Compatibility support 2D HDR and glow.

### Compatibility looks different from Forward+

The same effects, shaders and sheets give the same colour on both renderers (with glow off, Compatibility and Forward+ screenshots of eight effects differ by 0.0-0.1 grey levels on average, except translucent layers, below). What differs is Godot, not the plugin (measured with Godot 4.7.2, plain GDScript scenes without pixelfx, and the engine sources):

- **Glow is a different, simpler effect.** Compatibility runs a fixed four-level dual-filter blur (levels 1-4 = ½ to 1/16 resolution) on the sRGB-encoded buffer and always blends it with *screen* (`color + glow - color * glow`), the glow clamped to 1.0 (`drivers/gles3/shaders/effects/post.glsl`, `effects/glow.cpp`). `glow_levels/*`, `glow_strength`, `glow_blend_mode`, `glow_mix` and `glow_normalized` have no effect there (`doc/classes/Environment.xml`); only `glow_intensity`, `glow_bloom`, `glow_hdr_threshold`, `glow_hdr_scale` and `glow_hdr_luminance_cap` do. Forward+ blurs in linear light with seven levels and adds. Result at the same settings: the halo is tighter (about 20 px against more than 70 px) and carries 8-12× less light (a 16×16 px emitter adds 54 against 626 on Forward+ in a summed-pixel measure), and the core whitens sooner because screen blending cannot exceed white.
- **Shadows get darker whenever glow is on.** The post pass converts sRGB to linear and back with polynomial approximations that do not round-trip near black: a 0.0625 grey comes out as 0.045 (11 instead of 16 of 255), 0.125 as 0.117, and anything under about 0.05 as 0. A dark ground (the showcase's 0.012 / 0.014 / 0.025) goes to pure black; the whole picture, not just the effects, is affected. This happens with `hdr_2d` off too, as soon as the environment's glow is enabled.
- **Translucent layers are darker.** With `hdr_2d` on, Forward+ renders and blends 2D in *linear* light (`Viewport.use_hdr_2d`: "2D rendering will be performed on linear values"); Compatibility keeps its buffer sRGB-encoded and blends in gamma space. A 1/16 white over mid grey is 0.55 on Forward+ and 0.53 on Compatibility; fog, smoke and soft particles over a dark ground come out about 40% darker (weather/fog: 57 against 34 of 255). With `hdr_2d` off both blend in gamma space and match.

Settings that reduce it on Compatibility:

- `glow_intensity` 2-3 (the only gain Compatibility honours). Added light, as a share of Forward+'s: confetti 23% at intensity 1, 55% at 2, 79% at 3; fire/torch 8%, 32%, 50%. Flames whiten (screen blending), so 2 is a good start, 3 only for small sparks and lights.
- Raise `emit_scale` (`FxConfig::emit_scale` / `Placement::emit_scaled`) only for sparse emitters. At 6-12 the energy matches but large emitters blow out to white blobs.
- Do not expect to match by tuning `glow_levels`, `glow_strength` or `glow_blend_mode`; they are ignored.
- Keep scene darks above about 0.1 (sRGB) when glow is on, or accept that they crush.

Screenshots of the demo (`--shot`) are converted to sRGB per renderer: Forward+'s HDR buffer is linear, Compatibility's already sRGB-encoded. A capture that encodes both the same way shows Compatibility washed out (every mid-grey 0.5 stored as 0.73); that was the tool, not the renderer.

The emit scale is how hard the boost is, default 1.5:

```rust
let fx = FxServer::new(FxConfig { emit_scale: 1.0, ..FxConfig::default() });   // every play
fx.spawn(h, Placement::frame(pos).emit_scaled(3.0))?;                            // this play; place() can change it
```

`0` turns a play's glow off; the range is 0 to 8 in steps of about 0.03 (`EMIT_SCALE_MAX`). `Placement::emit_scale` is `None` for the server's. Plays with their own scale are recorded as triangle arrays whatever the thread model (the scale rides in the vertices), and batch with other plays of their texture as usual.

Effect colour is lit by Godot's 2D lighting: `Light2D`s, `LightOccluder2D` shadows and `CanvasModulate` act on it as on any sprite. The glow boost is a separate pass above each of Back, Base and Front, drawn unlit and added, so lights and `CanvasModulate` neither dim it nor read the emission texture as a specular map. A look without emission has no `R8` texture, no glow pass commands and costs nothing extra. The `R8` pages count in the VRAM budget.

## VRAM budget

Finished sheets (colour pages and the `R8` emission pages beside them) are kept under `FxConfig::vram_budget_bytes`, default 512 MiB. Released looks (no attachment shows them, no play uses them) are evicted least-recently-used first; pinned looks are never evicted, so pinned bytes alone may exceed the budget (logged, and visible in stats). Sheets still baking are outside the budget; their in-flight canvas is estimated for all four layers, since which layers a look draws on is known only from its frames (on the RenderingDevice route only the layers a frame has drawn on get a canvas texture, so real use is at most that). Change it with:

```rust
let fx = FxServer::new(FxConfig { vram_budget_bytes: 512 * 1024 * 1024, ..FxConfig::default() });
```

`FxConfig::baker` (`BakerConfig`) sets the worker count (`workers`, default `max(2, cores / 4)`), `max_open_bakes`, the upload byte cap (`budget`) and an optional `post_paint` hook (it gets a layer's drawn rect, not the canvas: the bytes, and the rect's width and height). Its own `vram_budget_bytes` is replaced by `FxConfig::vram_budget_bytes`.

## Stats

`FxServer::stats()` returns `FxStats`:

- `attachments`, `plays`: live counts.
- `last_tick_ms`: main-thread time of the last `tick`.
- `last_batch_ms`: the last upload batch (render thread on RD, main thread on Compatibility); `None` when nothing was uploaded or reported yet.
- `last_uploads`: the (frame, layer) uploads the last `tick` admitted; the upload cap counts bytes, so with `baker.batch_ms_total / baker.uploads` (ms per upload) it shows what the cap does not bound.
- `skipped_frames`, `skipped_short_frames`: sheet frames that were due but never baked in time (all plays, and plays of at most 20 frames).
- `baker` (`pixelfx_baker::Stats`): `resident_bytes`, `pinned_bytes`, `in_flight_bytes`, `budget_bytes`, `cpu_atlas_bytes`, `batch_ms_total`, `uploads`, `most_uploads_in_a_tick`, `open_bakes`, `queue_depth`, `hits`, `misses`, `evictions`, `rebakes_after_eviction`, `failed`, `upload_cap_bytes`, `worst_batch_ms`, `wasted_bakes`, `look_changes`, `route`.

## Shutdown

Dropping `FxServer` frees its canvas items, cancels every bake, waits up to 2 s for the workers to finish the frame they are painting, and frees every texture. A worker stuck in a hung effect is left behind with a warning instead of blocking the game's exit.

## Demo

`demo/` is a Godot project that runs smoke and performance workloads against this crate; see [demo/README.md](./demo/README.md).
