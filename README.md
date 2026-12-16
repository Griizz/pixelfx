<p align="center">
  <img src="docs/readme/montage.gif" width="800" alt="A grid of pixel art effects playing at once: a campfire, a burning skull, a waterfall, a plasma ball, a portal, a tornado and more.">
</p>

# pixelfx.

**<!-- count -->245<!-- /count --> pixel art effects and animations, every one a small piece of code.** Fire,
explosions, magic, weather, UI, pickups, critters and more. Play them live, recolor and mirror them, drop them into
a browser game, a Rust game, or export sprite sheets for any engine. Plus a Claude Code skill that makes new ones the way a
picky pixel artist would: draft, render, look, refine.

Every effect that involves a character is **acted out**: he winds up, lets go, freezes on contact and recovers, and a
target takes the hit. Twelve whole moves chain the effects into attacks from wind-up to recovery.

It's also a block on Patch: [play pixelfx on Patch](https://patch.gg/patch/pixel-effects), pick an effect and a
palette, and start a browser game from it.

**[open the gallery](https://patch-gg.github.io/pixelfx/)** · [catalog](docs/CATALOG.md) · [acting](#acting) ·
[the skill](#the-skill) · [make your own](#make-your-own) · [publish it on patch](#publish-it-on-patch) ·
[how it works](#how-it-works)

The method is [Hugo Duprez](https://x.com/HugoDuprez)'s, from [How to make (good) pixel art effects with
Claude](https://www.spritefusion.com/blog/how-to-make-good-pixel-art-effects-with-claude): code is clay, trust your
eyes, feed your references. His [open-source effects](https://www.spritefusion.com/pixel-art-vfx) at Sprite Fusion
set the bar, and `src/core/sim.rs` and the effects that say so at the top adapt his code. This repo is our take on
the idea at library scale, with a skill to keep going.

## what's in it.

<!-- catalog -->
| category | effects | some of them |
|---|---|---|
| **moves** | 12 | arrow shot, dash strike, earth stomp, fireball throw, ground pound, holy smite… |
| **fire** | 12 | brazier, campfire, candle, fire breath, fire ring, fire tornado… |
| **explosions** | 12 | barrel explosion, big explosion, cartoon pow, dirt explosion, firework burst, firework rocket… |
| **water** | 12 | bubbles, drip, fountain, geyser, rain splash, ripples… |
| **ice** | 10 | blizzard vortex, freeze, frost breath, frost nova, ice crystal, ice lance… |
| **lightning** | 11 | ball lightning, chain lightning, charge up, electrified, lightning strike, plasma ball… |
| **sci-fi** | 12 | emp blast, energy core, force field, glitch, hologram, jetpack… |
| **melee** | 12 | claw swipe, dagger flurry, double slash, hammer smash, heavy cleave, scythe reap… |
| **impacts** | 11 | blunt hit, bullet impact, critical hit, ground slam, heavy landing, hit flash… |
| **projectiles** | 13 | arrow, bullet tracer, cannon shot, energy disc, signal flare, homing missile… |
| **spawn & death** | 10 | coin drop, disintegrate, dissolve burn, egg hatch, poof, respawn beam… |
| **arcane** | 12 | arcane beam, arcane missiles, arcane orb, blink in, blink out, magic circle cast… |
| **holy** | 10 | blessing, divine shield, feather burst, halo, heal, healing ring… |
| **shadow** | 12 | black hole, curse, dark explosion, eclipse, grasping hands, hex sigil… |
| **status** | 13 | bleeding, burning, charmed, confused, cursed, frozen… |
| **nature** | 13 | acid splash, boulder, earth spike, healing bloom, leaf storm, poison cloud… |
| **weather** | 12 | aurora, blizzard, cherry blossoms, clouds, falling leaves, fireflies… |
| **ui** | 12 | achievement, coin collect, combo counter, confetti, countdown, crit number… |
| **pickups** | 12 | alien iron ore, chest open, coin spin, collect burst, crystal shard, gem spin… |
| **transitions** | 10 | blinds, burn away, crt off, diamond wipe, glitch wipe, iris… |
| **critters** | 12 | bat, bird, butterfly, eyeball, fish school, flying skull… |
<!-- /catalog -->

Every effect is a file in `crates/pixelfx-effects/src/fx/<category>/<name>.rs`. The [catalog](docs/CATALOG.md) lists them all.

## the tools.

One Rust binary, `pixelfx`. Build it with `cargo build --release -p pixelfx-effects` (Rust 1.80 or newer); it lands in
`target/release/pixelfx`. `cargo install --path crates/pixelfx-effects` puts it on your PATH instead. The effects are compiled into it, so
rebuild (or reinstall) after changing one. ffmpeg is optional, for GIF and MP4 previews.

## use one.

**In any engine** (Godot, Unity, GameMaker, Defold, LÖVE, Bevy, Phaser), use sprite sheets:

```bash
pixelfx render ice/frost-nova --sheet
```

That writes a transparent sprite sheet per layer, all on one frame grid: `frost-nova.back.png` (scorch, stains,
shadows), `.base.png` (the effect), `.front.png` (smoke, dust, sparks) and, only when the effect draws raw lights,
`.light.png`, only the ones the effect uses, plus an Aseprite-style `frost-nova.json` (frame rects, durations, and
`meta.pixelfx` with fps, loop, columns, the pivot and `layers`: name, image, `blend`, and `emit`). Draw every effect's
`back` before your characters, every `base` after them, then every `front`, then every `light` with additive
blending (`blend: "add"`). Phaser's atlas loader and the Aseprite importers for Godot and Unity read the JSON; point
them at each layer's image.

**Glow is a second image, not baked light.** A colour layer with something that glows also gets a grey
`frost-nova.<layer>.emit.png` (listed as `emit` in the layer's JSON entry), on the same frame grid and crop as its
colour sheet: a byte per pixel for how strongly that pixel emits light (255 is `EMIT_MAX`, 2.0, the Glow control's
top; 0 is none). Layers that never emit have none. The sheets themselves hold no bloom: your game adds it. In Godot,
that is `rendering/viewport/hdr_2d` on, a `WorldEnvironment` with glow enabled, and the plugin's shader, which brightens
each pixel in its own hue by its emission so the built-in glow blooms it. Engines without such a pass can ignore the
emission sheets and draw the colour sheets as they are.
The previews (CLI, Studio, gallery) model Godot's glow assuming the game shows one art pixel as 4 screen pixels
(`GLOW_ZOOM`). A game at a lower zoom gets a wider glow in art pixels than the preview, one at a higher zoom a
narrower one. Studio will read the zoom from the project's settings; until then it is fixed at 4.
`layers.png` shows the layers apart, each emitting layer's emission, and everything put together (its LAYERED and
ONE SHEET rows, like the contact sheets, include the bloom the previews add).

For simpler games one sheet is enough: `--flat` bakes everything into `frost-nova.png` (no emission sheet; the preview bloom is baked in, and the canvas grows to hold it).
`pixelfx sheets` exports the whole library to `sheets/` (`--flat` there too).

Any effect takes a `palette` (a dark-to-bright ramp of hex colors), so a fire can burn blue and a heal can glow
pink without touching its code:

```bash
pixelfx render fire/torch --gif --opts '{"palette": ["#102","#215","#43a","#8cf","#cff","#fff"]}'
```

**In a Rust game**, use the engine and the effects crates and play effects live:

```toml
[dependencies]
pixelfx = { git = "https://github.com/patch-gg/pixelfx" }
pixelfx-effects = { git = "https://github.com/patch-gg/pixelfx" }
```

```rust
use pixelfx::core::*;

let mut frame = create_frame(320, 180, 0, 0);            // your game's pixel resolution; ox, oy scroll it
let mut rgba = vec![0u8; 320 * 180 * 4];
let mut o = Opts::new();
o.set("x", 160.0).set("y", 140.0);                       // also: flip, angle, seed, palette, light...
let mut fx = create_fx(pixelfx_effects::fx::get("ice/frost-nova").unwrap(), &o);

// every tick
fx.update(dt);
clear_frame(&mut frame);
fx.draw(&mut frame, Some(Pass::Back));                  // behind characters
draw_characters(&mut frame);
fx.draw(&mut frame, Some(Pass::Front));
composite(&frame, &mut rgba, Bg::Flat(background), 1.0); // color, then light added on top
// upload rgba as a texture, scaled up with nearest-neighbour filtering
```

**In a browser game** (canvas, Phaser, PixiJS, Kaplay, three.js), use the same engine compiled to WebAssembly.
`pixelfx build-gallery` builds it into `dist/gallery/pkg/` (needs `rustup target add wasm32-unknown-unknown` and
`cargo install wasm-bindgen-cli --version 0.2.128`). A `Live` is one effect on a stage of art pixels, transparent
behind:

```js
import init, { Live } from "./pkg/pixelfx.js";
const { memory } = await init();

const live = new Live("ice/frost-nova", 320, 180);
live.start(false, JSON.stringify({ x: 160, y: 140 }));   // true plays its act: character, target, freeze
const img = new ImageData(320, 180);

function tick(dt) {
  live.update(dt);
  live.render(false);                                     // true adds the stand-in character, if it has one
  img.data.set(new Uint8ClampedArray(memory.buffer, live.pixels_ptr(), 320 * 180 * 4));
  ctx.putImageData(img, 0, 0);                            // scale up with image-rendering: pixelated
}
```

## acting.

<p align="center">
  <img src="docs/readme/acts.gif" width="800" alt="A grey dummy fighting a straw target: a three-stroke sword combo, a hammer smash, a ground pound, a holy smite, a frost nova and a run with after-images, each with a wind-up, a freeze on contact and a recovery.">
</p>

An effect on its own looks like a sticker. What sells a hit is the body around it: the wind-up that says something is
coming, the freeze on contact, the target rocking back, the recovery. So the 61 effects with a character, and the 12
moves, say what the body does and when:

```rust
pub fn act() -> Act {
    Act {
        targets: vec![TargetDef { x: Some(58.0) }],
        poses: Some(vec![
            key(-0.55, guard.clone()),             // he starts before the effect does (t = 0 is the effect's first frame)
            key(-0.3, wind_up),
            key_how(0.0, cut, "snap"),             // "snap" holds the last pose and jumps on the key
            key_how(0.06, follow_through, "snap"),
            key(0.86, guard),
        ]),
        hits: vec![Hit { t: 0.06, stop: Some(0.14), shake: Some(0.18), amp: Some(2.0), push: Some(2.8),
                         straw: Some(18.0), ..Hit::DEFAULT }],   // freeze for 0.14 s on contact
        ..Act::DEFAULT
    }
}
```

**Play the whole thing**, character and target included, by swapping `create_fx` for `create_act`:

```rust
let mut act = create_act(pixelfx::fx::get("melee/sword-slash").unwrap(), &o);

// every tick
act.update(dt);                                          // holds still by itself during a freeze
clear_frame(&mut frame);
act.draw(&mut frame, ActDraw::default());                // ActDraw { body: false, .. } or { target: false, .. } leave them out
composite(&frame, &mut rgba, Bg::Flat(background), 1.0);
let [sx, sy] = act.shake();                              // throw the picture this far
```

In the browser, `live.start(true, ...)` does the same and `live.shake_x()`, `live.shake_y()` give the throw.

**Got your own character?** Effect ids haven't changed and a sprite sheet is still the effect alone, so existing games
keep working. (Effects drawn on the body paint the stock dummy, so regenerate those if you ship them.) The timing is plain data: `act_timing(effect)`, or `meta.pixelfx.act` in a sprite sheet's
JSON (`windup`, `recovery`, `hits` with `t` and `freeze`, `poses`). Start your own wind-up animation that long before the effect, and
stop updating everything for `freeze` seconds at each hit.

Effects drawn on the body (frost, poison, a scan line) are written against the standing character and follow him
wherever he goes: each pixel of a pose knows which pixel of the standing body it came from. `pixelfx act <id>
--sheet` bakes a whole act, character included, into a sprite sheet.

The body is yours to use too: `skeleton(&pose)` gives you every joint of a pose in 3D, to hang your own things on, and
`posed_parts(&pose)` gives you each part drawn on its own.

## the skill.

The `pixelfx` skill teaches Claude Code to find, use, export and make effects. Install it as a plugin:

```
/plugin marketplace add patch-gg/pixelfx
/plugin install pixelfx@pixelfx
```

or copy `skills/pixelfx` into `~/.claude/skills/`. Then ask for what you want:

- "Add a frost nova to my mage's ultimate."
- "Make five takes on a coin pickup sparkle and show me the best two."
- "Export the fire and explosions categories as sprite sheets for Godot."
- "This hit effect feels floaty. Make it punchier."
- "Give this spell a wind-up and make the enemy react to it."

## make your own.

```bash
pixelfx new arcane/my-spell       # crates/pixelfx-effects/src/fx/arcane/my-spell.rs, registered (add --loop for a loop)
cargo build --release -p pixelfx-effects  # effects are compiled in: rebuild after every change
pixelfx render arcane/my-spell    # records/arcane/my-spell/contact.png: look at it
pixelfx check arcane/my-spell     # errors: seams, unseeded randomness; warnings: drawing outside the canvas (--extremes: also each control at min and max; --timing: slow frames)
pixelfx review                    # what your change moved (default look and seed 7), against main: records/review/index.html
```

Then go round: edit, rebuild, look at the contact sheet, fix the worst thing, render again. `--gif` and `--mp4` show
the motion, `--all` shows every frame. `pixelfx act arcane/my-spell` shows an act as consecutive 12 fps steps,
because motion bugs don't show in samples. The canvas follows the options: `reach!(extent)` cuts it at what your
drawing reaches times a fit plus 8 px; `fixed!` is for screen effects. [docs/AUTHORING.md](docs/AUTHORING.md) has the contract, the drawing API
and the quality bar. `pixelfx build-gallery` then `pixelfx serve` runs the gallery locally, at
`http://localhost:8080/gallery/`, with your effects in it.

## publish it on patch.

Made a browser game with these? Put it on [Patch](https://patch.gg), where people play and remix browser games and
mods. Install `pch`, Patch's command line, then restart your coding agent and ask it to publish the game: the install
gives every agent on your PC Patch's tools. Or run it yourself:

```bash
npm i -g @patchgg/cli      # or: curl -fsSL https://patch.gg/install.sh | sh
pch login
pch init                   # in your game's folder; it says what's next
pch publish
```

Publishing needs [Patch Desktop](https://docs.patch.gg/get-started) open on a Windows PC: it plays your game once to
test it before it goes live. The [quickstart](https://docs.patch.gg/quickstart) has the rest.

## how it works.

- **Two kinds of effect, no images.** Pure effects are a `draw(p, t, o)`, the frame at `t` seconds from `t` alone, so
  loops tile with no seam. Simulated effects are a `create(o)` that returns a `Sim` stepping real particles, debris
  and lights at 120 Hz, so sparks bounce and smoke rolls the same at any frame rate.
- **Two buffers.** `color` takes pixels: opaque, dithered or truly translucent. `light` takes raw additive lights, added
  on top. What glows is marked per pixel (its emission) and blooms in the game or in the previews.
- **Seeded everything.** Every random number comes from the effect's seed and the math is bit-exact on every
  platform, so frame 40 is the same every time, natively and in the browser.
- **Local space.** Effects draw around their own origin; the painter places, mirrors and rotates them. Directional
  effects face right. A 24×38 stock character stands in for status effects, auras and hits.
- **A real skeleton, drawn down to pixels.** The grey dummy is neutral on purpose, so the eye goes to the move and any effect's
  colors read on it. He's a 3D skeleton with fixed-length bones, pelvis to spine to shoulders, rendered in a few flat tones with one clean
  ink line, the way Dead Cells makes its sprites. So he can twist, bend and really turn round, and depth decides what's in front. Poses hold on 12 fps
  steps, the way hand-drawn sprites do, while particles run at full rate.
- **Same frame layout as Sprite Fusion's VFX** (`w, h, ox, oy`, a `color` and a `light` buffer), so his recipes port
  over directly.

## license.

MIT, code and effects. Use them in anything, commercial included. Parts are adapted from Hugo Duprez's MIT effects
and from Hollow Crown's MIT source, and the Patch Pixel font in `gallery/fonts` is Patch's own and not covered: see
[NOTICE.md](NOTICE.md).

Made by [Patch](https://patch.gg).
