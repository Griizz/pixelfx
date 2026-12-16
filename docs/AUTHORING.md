# Writing an effect

An effect is one Rust file, `crates/pixelfx-effects/src/fx/<category>/<name>.rs` (kebab-case), drawing pixel art over
time into two buffers. It has no images and no dependencies beyond the `pixelfx` engine in `src/core`
(`use pixelfx::core::*;`). It can be played live,
recolored, mirrored and rendered to a sprite sheet for any engine.

`pixelfx new <category>/<name>` (add `--loop` for a loop) writes a working file and registers it in
`crates/pixelfx-effects/src/fx/index.rs`. Effects are compiled into the `pixelfx` binary:
`cargo build --release -p pixelfx-effects` after every change, then
render. If you add, rename or delete effect files by hand, `pixelfx index` rewrites the registry from the files on
disk (run it again after the rebuild to refresh `docs/CATALOG.md` and the README's table).

The quality bar is Sprite Fusion's open-source pixel art VFX by Hugo Duprez
([spritefusion.com/pixel-art-vfx](https://www.spritefusion.com/pixel-art-vfx), MIT). Every effect here should hold up
next to his at the same size on screen: as much detail, as much light, as much life. `src/core/sim.rs` is adapted
from his code; read the three references written to that bar first: `crates/pixelfx-effects/src/fx/melee/sword-slash.rs`,
`crates/pixelfx-effects/src/fx/ice/frost-nova.rs`, `crates/pixelfx-effects/src/fx/explosions/small-explosion.rs`.
Effect paths below are relative to `crates/pixelfx-effects/src/fx/`.

## The module

Every effect exports one `pub static EFFECT` with its meta and whichever functions it has:

```rust
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spark pop",
        desc: "...",
        tags: &["impact"],
        canvas: reach!(extent),                     // the canvas follows the drawing's reach
        duration: 1.2,
        bg: "ground",
        // actor: 2,                          // the stand-in character, for actor effects
        options: r##"{ "palette": ["#4a1712", ...], "size": 1, "seed": 1 }"##,
        ..Meta::DEFAULT                       // fps 30, bg "dark", not a loop, duration 1
    },
    create: Some(create),                     // or draw: Some(draw), draw_back: Some(draw_back)
    // act: Some(act), actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

// how far the drawing reaches from the origin, for the resolved options
fn extent(o: &Opts) -> Extent {
    bounds::reach(0.0, -10.0, 40.0 * o.num("size"))
}
```

`meta.options` is a JSON object as a string: the defaults callers override. Keep everything `pub` that another effect
might reuse (moves import other effects' `EFFECT` and `act`).

A few more `Meta` fields describe the looks a game can bake. All default through `..Meta::DEFAULT`:

- `canvas`: the canvas of a look; every effect sets it (the default is an empty canvas, which `pixelfx check`
  rejects). `reach!(extent)` takes a `fn(&Opts) -> Extent`, how far the drawing reaches from its origin for the
  resolved options (`pixelfx::core::bounds` has the helpers), and cuts the canvas at that reach times a fit
  `[width, height]` (default `[1.0, 1.0]`) plus 8 px a side; `reach!(extent, fit: [1.2, 1.4])` sets its own fit.
  Pixels outside the canvas are cut off, and `pixelfx check` warns about them. `fixed!(size: [w, h], origin: [x, y])`
  is a canvas that does not follow the options (screen effects). The frame count is `duration * fps`.
- `screen: true`: a full-screen effect (weather, transitions).
- `steps: &[("radius", Step::Num(4.0)), ("palette", Step::Ramp(16))]`: how finely an option is rounded into a look.
  Unlisted numbers round to whole units, ramps to 8 levels per channel.
- `placements`: `Placements::FRAME` (one frame at a pivot, the default), `Placements::STRIP` (a horizontally seamless
  frame tiled along a line), or both with `|`.
- `free_angle`: true if it may be drawn at any angle, not only quarter turns.
- `variants`: how many random versions (seeds) one look has (default 1).

## Layers

A game can draw an effect in four layers: `Back` (marks on the ground or wall: scorch, cracks, stains, pools,
shadows, circles on the floor, the far side of a ring round the character), `Base` (the effect itself), `Front`
(smoke, steam, mist, dust clouds, spray, sparks) and `Light` (raw additive light only, added last). `p.on(Layer::Back)` sends what is
painted next to that layer; raw lights (`p.light`, `p.glow*`) go to `Light` by themselves. Glow (see "Glow") is not light: it is emission on the colour layer the glowing pixels are drawn on (`<layer>.emit.png`). The back pass starts on `Back`, the front pass
on `Base`, and `ps.draw` puts vapour, dust, smoke and sparks on `Front`. A helper that switches restores the caller's
layer (`let was = p.layer(); ... p.on(was);`). Outside a layered bake `p.on` does nothing, so it never changes the one
sheet. The layers an effect draws on are its layers: a layer with no pixels in a look is not written.
`pixelfx render <id>` shows the layers in `layers.png`.

## Glow

Glow is what the game blooms: a pixel marked as emitting is brightened in its own hue at runtime and Godot's 2D glow
spreads it. It is not baked light. Effects do it like `fire/torch`, `explosions/small-explosion`, `holy/heal` and
`ui/confetti`:

- **Mark the emitter.** Wrap what emits in `p.glowing(k, |p| ...)`; `k` is the strength (1 is the Glow control's
  default, 2 its top). Scopes nest and strengths multiply; `k <= 0` marks nothing. Pass a closure that draws the
  flames, sparks, runes, not the whole frame.
- **One control per emitting group.** Add `Control::glow("<group_slug>_glow", "<Group>")` (`ControlKind::Glow`: 0 to 2
  in steps of 0.1, default 1 in the effect's defaults, 0 is off) to the segment that emits, read it with
  `o.num("..._glow")` and pass it as `k`. Segments that do not emit get no glow control, and a light with no group
  joins the effect's first group.
- **Emission follows colour.** It is recorded per pixel on the colour layer the pixel lands on. A plain pixel drawn
  over a glowing one clears its glow; a translucent one dims it in proportion to its alpha. Draw order therefore
  decides what glows: paint the emitter after what covers it, or keep the cover off its layer.
- **Smoke and other cover on its own layer.** The Godot glow pass of a layer draws above all the colour of that
  layer, so smoke on the same layer as flames would not hide their glow. Put non-emitting cover on `Front` (or the
  layer above the emitter) with `p.on(Layer::Front)`.
- **Raw lights are for light with no drawn source:** a pool on the floor, a wash over the scene, light on the actor.
  `lights.add`, `p.light` and `p.glow*` go to the `Light` layer, which stays a baked additive sheet; scale their
  strength by the group's glow value so the control turns them off too. Anything that has pixels of its own uses
  `glowing` instead.
- **Check.** `pixelfx check` validates the control (`Glow` defaults outside 0 to 2 in tenths are errors) and bakes
  each glow control at 0 and at 2 in its `--extremes` pass, so fit and layer problems at either end show up. It has
  no glow-specific warning otherwise.
- **See it.** Contact sheets, Studio and the gallery show the bloom preview; `--sheet` writes `<id>.<layer>.emit.png`
  beside each emitting colour layer. The previews model Godot's glow at 4 screen pixels per art pixel (`GLOW_ZOOM`),
  so a game showing art at another zoom gets a wider (lower zoom) or narrower (higher zoom) glow than the preview.
  Studio will read the zoom from the project's settings; until then it is fixed at 4.

## Two kinds of effect

**Simulated** (most one-shots: impacts, explosions, spells, anything with debris, sparks, smoke or fire).
`pub fn create(o: &Opts) -> Box<dyn Sim>` returns a struct implementing `Sim` (`update`, `draw`, and `draw_back`
with `has_draw_back() -> true`). Spawn particles, debris and lights in `create` and `update`, keep your own `t`,
draw from state. The runtime steps it at 120 Hz or finer, so physics looks the same at any frame rate. Use the
seeded `Rng` from `o.num("seed")` for every random number.

```rust
struct SparkPop { c: Vec<u32>, ps: Particles, lights: Lights, t: f64 }

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    let mut lights = Lights::new();
    lights.add(0.0, -12.0, 40.0, c[4], 0.7, 0.4);
    for _ in 0..40 {
        let a = r.range(0.0, TAU);
        let sp = r.range(80.0, 260.0);
        let life = r.range(0.2, 0.6);
        ps.spawn(P::SPARK, 0.0, -12.0, js::cos(a) * sp, js::sin(a) * sp - 60.0, life, WHITE, 1.0, 0.0, 0);
    }
    Box::new(SparkPop { c, ps, lights, t: 0.0 })
}

impl Sim for SparkPop {
    fn update(&mut self, dt: f64, _o: &Opts) { self.t += dt; self.ps.update(dt); self.lights.update(dt); }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        if t < 0.12 { sparkle(p, 0.0, -12.0, 9.0 * (1.0 - t / 0.12), c[5], c[3], 0.6); }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
```

**Pure** (loops, and shapes that are a function of time: auras, portals, waterfalls, beams, critters).
`pub fn draw(p: &mut Painter, t: f64, o: &Opts)` (and `draw_back` with the same signature): the frame at `t` from `t`
alone, so it loops with no seam. Particles that loop come from `cycle`, motion from `fly`, noise from
`loop_noise`/`tile_fbm`. `fire/torch.rs` and `holy/blessing.rs` are good pure examples.

## The contract

- **Scale.** The stock character is 24 x 38 px (`actor: 2`): every effect is drawn at that scale, detail at the
  1 px level. Canvases are as big as the effect needs, often 150 to 600 px wide with the fit; transitions are 320 x 180.
- **Local coordinates.** (0, 0) is the anchor: the feet of the character, the point of impact, the base of a
  torch, the muzzle. x right, y down, 1 unit = 1 px, all `f64`. The painter places, mirrors (`flip`) and rotates
  (`angle`). Directional effects face right. Ground effects stand on y = 0, the floor; floor rings, cracks, scorch and
  puddles may draw a little below it as perspective.
- **Time.** One-shots run 0..duration and draw **nothing at t = duration** (set duration long enough for the last
  smoke to clear). Loops are seamless.
- **Options** `o: &Opts`: `meta.options` merged with the caller's. Honour the palette (main ramp, dark to bright;
  use `fit(&o.ramp("palette"), n)` so any length works) and `o.num("seed")`. Other color ramps as options are
  resampled too. Read the rest with `o.num`, `o.num_or`, `o.flag`, `o.str`, `o.color`, `o.ramp`, `o.nums`.
  `x`, `y`, `flip`, `angle`, `light` are reserved.
- **Deterministic.** Every random number from the seeded `Rng` (or `rand!`, `rng!`); never `thread_rng`,
  `rand::random`, `getrandom`, `RandomState`, `SystemTime` or `Instant::now` (`pixelfx check` scans for them). Trig,
  `exp`, `log`, `pow` and `hypot` through `js::` (`js::sin(a)`, not `a.sin()`) and `min`/`max` through `js::min`/`js::max`:
  they are bit-exact on every platform, so the frames match natively, in the browser and in the existing sheets.
- **No default arguments.** Rust has none: pass every argument (`p.dot(x, y, c, 1.0)`, `p.glow(x, y, r, c, 0.5)`).
  Each function's doc comment gives the usual value.
- **Layers.** `draw_back` for what's behind a character or the far half of a ring; `draw` for the rest.
- **Actor effects** (`actor: 2`) get `o.actor()`, an `Option<&Actor>` with `mask`, `pixels` (`Option<&[u32]>`, 0 where
  empty), `x`, `y`, `w`, `h`, `head`, `chest`: the character's silhouette and its own colors in local space, feet at
  (0, 0). Recolor `pixels` for frozen, poisoned, stone; outline `mask` for auras. Add
  `pub fn actor_alpha(t: f64, o: &Opts) -> f64` (0..1, `actor_alpha: Some(actor_alpha)`) when the character should
  vanish or appear; previews follow it.
- **Acts** (`pub fn act() -> Act`, `act: Some(act)`): what the body does around the effect. Any effect with a
  character should have one; see below.
- **Credit.** If you adapt a specific recipe from one of Hugo's files, put a two-line credit at the top of yours:
  `// ... adapted from Sprite Fusion's open-source <name> (https://www.spritefusion.com/pixel-art-vfx/<name>),`
  `// MIT License, Copyright (c) 2026 Hugo Duprez.`

## Acts

An effect shows what the magic does. Its act shows what the character does. Without one, the best effect looks like a
sticker on a mannequin. Replies to the first release said it best: "lack of anticipation and cooldown phases".

```rust
pub fn act() -> Act {
    let guard = pose! { ..READY, weapon: "sword", fx: 12, fy: -19, sa: -0.75 };
    let cock = pose! { ..guard, crouch: 4, lean: -4, fx: -9, fy: -33, sa: -2.7, bx: 9, by: -22, armsFront: true };
    let cut = pose! { ..guard, crouch: 4, lean: 5, fx: 24, fy: -19, sa: 0.6, ffx: 13, fbx: -10, ghost: 1 };
    Act {
        targets: vec![TargetDef { x: Some(58.0) }],      // several: one TargetDef each
        poses: Some(vec![key(-0.5, guard.clone()), key(-0.2, cock), key_how(0.06, cut, "snap"), key(0.7, guard)]),
        hits: vec![Hit { t: 0.06, stop: Some(0.14), shake: Some(0.18), amp: Some(2.0), push: Some(2.8), straw: Some(18.0),
                         skin: Skin::Is("char"), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.06, x: 12.0, n: Some(6.0), dir: Some(1.0), c: None }],
        ..Act::DEFAULT
    }
}
```

- **Time** is the effect's own: t = 0 is its first frame, so a negative key is a wind-up. A one-shot's act runs to its last
  key, which may be after the effect has ended. A loop's keys run 0 to `duration` and match at both ends.
- **Poses** only say what differs from standing easy. `pose! { k: v, ... }` builds one, `pose! { ..base, k: v }` starts
  from another. `src/core/poses.rs` and `src/core/rig.rs` list every field and how the body works: where the feet and
  hands are, crouch, lean, turn, what's held and at what angle. The character is a real skeleton in 3D, drawn down to pixels: hands and
  feet are placed where they should end up, in px from the feet, and elbows, knees, spine and shoulders work themselves out. Between keys, limbs step at 12 fps and the feet's position stays smooth.
  `key(t, pose)` takes the default ease; `key_how(t, pose, how)` with `"snap"` holds the last pose and jumps on the key, `"out"` arrives
  fast and settles, `"in"` starts slow, `"line"` keeps a steady speed.
- **Hits** freeze everything for `stop` seconds and shake it by `amp` px for `shake` seconds; the target takes `push` (negative
  rocks it towards the caster), `straw`, `flash`, a `skin` (`Skin::Is` char, ice, shock, holy, shadow, red, poison; `Skin::Null` clears it) and `shiver`.
  `at` picks one of several targets; `target: false` leaves them out of it. Line these up with the effect's own constants.
- **Weapons** are `sword greatsword dagger spear hammer scythe claw bow pistol launcher handle`. `two: true` puts both hands on it.
- **Hold it like you mean it.** An arm reaches about 15 px from its shoulder and bones don't stretch, so step the body (`x`) rather than ask too much,
  and keep a little bend in the elbow. On a swing the blade lags the hand: at mid-swing the arm has gone forward while the blade still points up, so the
  wrist breaks and it whips. Weapons stop at the floor by themselves. A long weapon rests in one hand, butt on the floor, and takes the second hand to swing.
- **Use the third dimension.** He faces right, three-quarters towards us, so for arms raised or open the near hand goes left of the chest (`fx < 0`) and the
  far hand right (`bx > 0`), usually with `turn: 1` so the chest faces us. `yaw` turns the whole body about its feet, weapon included: a spin is really a spin.
- **Line the hand up** with where the effect fires from: if a beam leaves `(15, -24)`, the pose's `fx, fy` are `15, -24` at t = 0.
- **`on_body: true`** when the effect reads `o.actor()` (recolors `pixels`, outlines `mask`, has `actor_alpha`). Draw it against the
  standing body as usual: each pixel of a pose knows which standing pixel it came from, so frost, poison and scan lines follow. What's
  off the body moves with the chest above the belt and stays put on the floor; `follow: Some(0.0)` keeps it fixed, for a core at the hand.
- **What sells it:** a wind-up in the opposite direction to the blow. A big silhouette change on the release frame. A freeze
  on contact, longer for heavier blows (0.03 to 0.2 s). A follow-through that overshoots. Sword tips and hammer heads that meet the effect's arc.
  Raised hands go behind the head by themselves, so the face stays visible; put wind-ups beside or above the head, not across it.

**Moves** (`crates/pixelfx-effects/src/fx/moves/`) are effects made of effects. `chain` plays other effects as cues; a projectile is an effect whose `x`
is a function of time; `shift_keys` reuses other effects' acts.

```rust
use crate::fx::explosions::small_explosion as blast;

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(vec![
        Cue::new(&charge::EFFECT).t(0.08).until(THROW).opt("palette", palette),
        Cue::new(&fireball::EFFECT).t(THROW).until(HIT).x_fn(|t| 28.0 + (t - THROW) * SPEED).y(-22.0),
        Cue::new(&blast::EFFECT).t(HIT).x(TX),
    ], o)
}
```

Judge acts by their motion: `pixelfx act <id>` shows consecutive 12 fps steps, `--mp4` plays it, and `pixelfx check` catches keys out of
order, unknown pose fields, loop seams and hands that teleport.

## The toolkit (`src/core/sim.rs`, from Sprite Fusion's code)

- `Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|x| floor_y)), sparks: Some(vec![head..tail colors]), haze: Some(color), ..Default::default() })`,
  `ps.spawn(kind, x, y, vx, vy, life, color, size, delay, flags)` (usually `WHITE, 1.0, 0.0, 0`), `ps.update(dt)`,
  `ps.draw(p, None)` or `Some(Pass::Back)`/`Some(Pass::Front)`. Things that land: `ps.update_with(dt, |x, y| ...)`.
  Kinds `P::*`: `SPARK` (speed-stretched two-tone streak, gravity, bounces on the floor; emits inside `p.glowing`), `MOTE` (streak
  with a dark tail, dithers out), `STREAK` (accelerating dotted line: gathering energy), `FLAKE` (drifting
  speck, a cross when big), `VAPOUR` (soft translucent puff that swells and thins, optional haze, raw light scaled by the group's glow value), `DUST`
  (denser puff), `SMOKE` (three soft discs, lit cap, rises and sways; color 0 uses `SMOKE_RAMP`), `FIRE`
  (a ball of flame cooling down `FIRE_RAMP` as it rises; flag `PF::SMOKES` turns it to smoke when it dies,
  `PF::BIG` for bigger slower smoke), `BRAND` (burning chunk that trails flame and lands through `update_with`), `GRIT`
  (falling bits that bounce once and settle), `EMBER` (rising, wandering, cooling), `STAR` (twinkling cross).
  `PF::BACK` draws a particle behind. `delay` holds it back.
- `Bits::new(BitsOpts { ground: Some(Box::new(|x| floor_y)) })`, `bits.add(Bit { kind: B::SHARD|B::CHUNK|B::DRIP, x, y, vx, vy, a, va, s, c, ramp, g, drag,
  bounce, life, ..Bit::default() })`: rigid debris that tumbles, bounces and settles (`rest`).
- `Lights::new()`, `lights.add(x, y, r, color, k, life)`: lights that flare and die (k falls with life²).
- `Blazes::new(&ps)`, `blazes.add(x, y, life, power)`, `blazes.update(dt, &mut ps)`: small fires that keep feeding flame
  where something landed.
- `sparkle(p, x, y, arm, c, tip, k)` star glint; `flare(p, x, y, l, k, &ramp)` 8-ray flare;
  `band(p, cx, cy, r, sy, thick, alpha, &ramp, keep, hot)` a ring on a tilted plane (sy 0.16 lies on the floor;
  keep `|g| js::sin(g) < 0.0` is the far half, `|_| true` all of it); `crystal(p, x, base, h, w, lean, &ramp, &CrystalOpts { a, white, glint })`
  a faceted ice/crystal spike with a lit ridge.
- `GRAVITY` = 950 px/s². Hugo's code uses world units (2 per px): halve his speeds, distances and gravity.

## Painter API

`p: &mut Painter`. Coordinates local `f64`, floats fine. `c` a `u32` color (0 is nothing); `a` alpha 0..1 (dithered
unless said). Where a color or alpha may vary, pass a closure instead of a value; it takes every parameter, typed
(`|d: f64, a: f64| ...`, `|u: f64| ...`).

| call | draws |
|---|---|
| `p.px(x, y, c)` / `p.dot(x, y, c, a)` | one pixel, solid / dithered |
| `p.blend(x, y, c, a)` | one pixel, truly translucent |
| `p.disc(x, y, r, c, a)` | translucent disc (smoke, vapour, mist); c, a may be `\|d: f64, angle: f64\|` |
| `p.line(x0, y0, x1, y1, c, a)` | 1 px line; c, a may be `\|u: f64\|` |
| `p.polyline(&pts, c, a)`, `p.beam(x0, y0, x1, y1, w, c, a)` | lines through `[f64; 2]` points; thick capsule |
| `p.circle`, `p.ellipse`, `p.ring`, `p.rect`, `p.poly`, `p.tri` | filled shapes; c, a may be closures of the shape's two coordinates |
| `p.arc(x, y, r, w, a0, a1, c, a)` | band of a ring, `w` may taper `\|u: f64\|` |
| `p.shade(x0, y0, x1, y1, \|x, y, out\| ...)` | per-pixel shader: return a color, or 0 and set `out.c out.a out.l out.k`; x, y are pixel centers |
| `p.each(x0, y0, x1, y1, \|p, lx, ly, sx, sy\| ...)` | per-pixel callback that gets the painter |
| `p.glowing(k, \|p\| ...)` | marks the pixels drawn inside as emitting at strength `k` (see "Glow") |
| `p.glow(x, y, r, c, k)`, `p.glow_line`, `p.glow_ring`, `p.light(x, y, c, k)` | raw additive light on the `Light` layer, not emission: only for light with no drawn source (see "Glow") |
| `p.sprite(ROWS, &[('w', WHITE), ...], x, y, &SpriteOpts { scale, a, flip, flip_y, tint, .. })` | sprite from strings |
| `p.text(&s, x, y, c, &TextOpts { font, scale, align, outline, shadow, a, .. })`, `p.measure` | pixel text (`"mini"` 3x5, `"big"` 5x7; use `scale: 2.0` at this size) |
| `p.mask(m, x, y, c, a)`, `p.outline(m, x, y, c, a)`, `p.get(x, y)` | silhouettes; read back a pixel |

Everything else comes with `use crate::core::*;`: `create_act act_timing READY chain Cue shift_keys shift_hits skeleton posed_parts`,
`clamp lerp seg smooth bump ease::* TAU`, `Rng rng! rand!`, `noise noise2 fbm loop_noise tile_noise tile_fbm`,
`fly fly_v burst cycle stream`, `bolt forks star ngon trail`, `pal::* ramp_named ramp fit at blend mix scale hex rgb luma
WHITE`, `stock_actor(2) draw_actor HERO2 HERO_PAL`, and the `js::` math.

## The bar

What makes Sprite Fusion's effects good, and what every effect here must do:

1. **Lines and light, not fills.** Build with 1 px rims, rings, trails and sparks, and let light carry the
   brightness. A big flat area of saturated color is almost always wrong. White-hot cores and edges, tinted
   middles, deep color only in shadow.
2. **Light everywhere.** A big soft pool at low k, a tight hot one at the core, a light on every spark and
   glint, `Lights` that flare at the moment of impact and fall away, light along arcs and beams, a warm or cold
   pool on the floor while something burns or freezes.
3. **Translucent volumes.** Smoke, vapour, dust and mist are soft (`SMOKE`, `VAPOUR`, `DUST`, `p.disc`), lit on
   top, swelling and thinning. Never a dithered checkerboard for smoke.
4. **Real motion.** Sparks stretch with speed, fall and bounce. Debris tumbles, bounces, settles and fades.
   Fire rises and cools into smoke. Things that land kick up dust. Use drag: fast burst, slow drift.
5. **Choreography in phases.** Anticipation or charge (things gathering in), release (a 1 to 2 frame white
   hero frame, a flare, light, a burst), spread, hold (twinkles, glints, embers), break or melt, a long decay.
   Many small events, each varied in size, speed, timing and life.
6. **Depth.** Rings on the floor are flat ellipses with a far half behind the character and a near half in
   front. Back rows of crystals or flames are dimmer.
7. **Timing.** Fast attack, slow release. Big effects linger 2 to 4 s while smoke clears and sparkles fade;
   hits are snappy (0.3 to 0.8 s) but still have follow-through.
8. **Reads at 1x** with a clear focal point, no speckle noise inside shapes.
9. **Original.** Generic motifs fine; never a specific game's sprite, character or logo. Don't copy one of
   Hugo's effects wholesale: use his techniques, make the design your own.
10. **Clean.** Fits its canvas, ends empty or loops clean, deterministic, under 4 ms a frame (`pixelfx check --timing`).

## The method

The method is Hugo Duprez's ([How to make (good) pixel art effects with
Claude](https://www.spritefusion.com/blog/how-to-make-good-pixel-art-effects-with-claude)): code is clay, trust
your eyes, feed your references.

1. **Reference first.** Find the closest of [his effects](https://www.spritefusion.com/pixel-art-vfx), look at it, and
   read its source for the choreography and numbers. His code uses world units, 2 per pixel.
2. **Say it in one line** with the art direction, then draft.
3. **Render and look**: `cargo build --release -p pixelfx-effects`, then `pixelfx render <id> --zoom 3` (contact sheet in
   `records/<id>/contact.png`; `--all` every frame, `--mp4` motion).
4. **Benchmark**: put his and yours next to each other at the same height on screen. If his has more detail, light
   or life, yours isn't done.
5. **Fix the worst thing, rebuild, render again.** Three rounds minimum; showpieces take more.
6. **Act it out** if there's a character: `pixelfx act <id>`. Consecutive frames, not samples.
7. **Check**: `pixelfx check <id>` until it passes clean.
8. **Review a shared change**: if you touched the engine or a helper that other effects use, `pixelfx review` renders every
   effect (default look, seed 7, flat; plus layered default and act sheets; not option extremes) with a build of `main` (or `--base <rev>`) and with your tree, and shows each changed image as old | new | diff in
   `records/review/index.html`. `pixelfx review fire` limits it to one category.
