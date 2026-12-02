# The Four-Layer Method for Pixel Effects

* **Author:** griizz, with the pixelfx concept session
* **Date:** 2026-12-02
* **Status:** proof of concept in the game's worktree `feature-fx-bake`, not committed. Newer than `concepts_brief.md` and wins where they disagree.

## Summary

Explosions in vsurrivor+towerdefense are painted in code and baked into sprite sheets while the game runs, at the blast's own radius. Each effect is cut into up to four layers, and the game draws all effects layer by layer:

| Layer | What belongs on it | Drawn | Blend |
|---|---|---|---|
| **Back** | Behind the game's own things: scorch, cracks, stains | Before enemies and projectiles | Normal |
| **Base** | The effect itself: fire, debris, rings | After enemies | Normal |
| **Front** | Over every effect's base: smoke, dust, sparks | After all Base | Normal |
| **Light** | Glow | Last | Additive |

What this buys, compared with one sheet per blast:

* A later blast's scorch no longer punches a dark hole into an earlier blast's fire.
* Light adds up where blasts overlap, and brightens what is under it.
* A fresh flash is not dimmed by an older blast's smoke.
* Sparks stay visible over the whole pile.

What it costs: about four times the CPU time and texture memory of one sheet per blast, and about two and a half times the GPU time. At 1,900 blasts alive that is still under 3 ms a frame in total.

## How it works

### Painting

An effect is Rust code that draws shapes through a painter, a port of the pixelfx JavaScript core. Before a group of drawing calls it says which layer they belong on (`p.on(Layer::Back)`). Glows need no such line: whatever is drawn with `glow` goes to the light.

There are two explosion effects, and they share their parts (the particle maths, the seeds, the fireballs, sparks and chips), so one seed gives the same blast in both:

* **The port** of `art/pixelfx/src/fx/combat/explosion.js` (`explosion.rs`). It paints everything into one buffer and gives, pixel for pixel, the frames of the sheets on disk: a test compares all 17 kinds at radii 10, 24, 48 and 96, every variant, 78 million pixels, and none differ.
* **The layered explosion** (`layered.rs`), written for the four layers.

An effect is four things to the baker: its layers, the side of its frame for a radius, its duration, and its draw function.

### Baking

* **On first use.** The first blast of a kind, radius and variant starts a bake. Radius is rounded to whole art pixels; there are 3 variants, as on disk.
* **Streamed.** The first frame is painted at once on the main thread. The rest are painted on a worker thread and uploaded as they arrive, far faster than they play. The blast plays from its sheets from the first frame; there is no switch from live to baked.
* **One texture per layer.** A sheet's texture is created on the GPU without data. Each frame is uploaded into a small texture and copied on the GPU into its cell.
* **30 frames a second**, as the sheets on disk. A blind test in the game showed no visible gain at 60, and 60 costs twice the memory (see Findings).
* **Colour layers are snapped to the game's palette. Light is not.**

### Drawing

The game keeps one list of playing effects. It draws the Back sheets where it drew ground effects before, then the enemies, then all Base sheets, then all Front sheets, then all Light sheets on a child node with additive blending. Within a layer, effects are drawn in the order they started. Baked sheets are drawn at native size on whole pixels, never scaled.

### The explosion on four layers

| Part | Layer | Notes |
|---|---|---|
| Scorch | Back | As in the sheets |
| Hot core, fireballs, shock ring, chips, embers, motes, lightning forks | Base | No white paint: the hearts and fronts that were white are in the fire's own colours |
| Smoke | Front | Half as much, thinner, and only after the fire has burnt down |
| Sparks | Front | As in the sheets |
| Flash, fireball hearts, shock front, halo, small glows | Light | In the fire's bright colour, not white |

## Decisions

Made by griizz unless noted.

1. **The method is judged in the game**, against the sheets it plays today, by eye.
2. **Streamed bake replaces a live cover.** The first frame is painted directly; the rest stream in.
3. **Baking while the game runs stays.** Baking when a weapon changes is the same code called earlier and has lower priority for this game.
4. **30 frames a second.** No visible gain at 60 in a blind test, at twice the memory.
5. **Light is additive and a layer of its own.**
6. **Layers are general, not explosion-specific**, so that every effect can be cut the same way.
7. **Layer names say draw order, not place:** Back, Base, Front, Light. griizz proposed Background, Base, Foreground, Light, so that the names also fit a side view; the concept session shortened two of them. The long forms are a rename away.
8. **Smoke is in front**, over the fire and over the enemies, as in a real explosion.
9. **Smoke is less and later** than in the sheets, because smoke in front of everything otherwise smothers the fire.
10. **Sparks are in front.**
11. **The flash is light only.**
12. **The light is computed for its own sake**, not made by moving painted shapes onto the light layer; and nothing white-hot stays in the colour layers. The body keeps its core in the centre.
13. **The light shines in the fire's bright colour** ("warm"), chosen from five versions.

## Findings

### What one sheet per blast gets wrong

* **Dark holes.** A one-sheet blast is one picture, and pictures are drawn in start order. Everything of a later blast, its scorch and smoke included, lies over an earlier blast's fire (`poc/light_adds_up_2.png`).
* **Light does not add up.** Baked-in glow is ordinary translucent paint, snapped to the palette. It covers what is under it and shows as olive bands on fire (`poc/one_vs_layers_200.png`).
* **Order within one sheet is fixed** by start time for the blast's whole life.

### What was tried on the way, and why it changed

| Tried | Result | Consequence |
|---|---|---|
| Ground (scorch and smoke), front, light | Enemies stay readable in smoke, but smoke under enemies is not realistic | Smoke moved up |
| Scorch below, everything else in one sheet | Removes the dark holes, keeps the palette glow; no additive light | Not what was wanted: light has to add |
| General layers, the sheets' smoke in front | Every blast's smoke covers every blast's fire, its own included (`poc/general_layers_400.png`) | Smoke made less and later |
| Flash circles moved onto the light layer | A flat white disc that looked detached from the body (`poc/flash_as_light_180.png`) | Light computed as glow instead |
| Light in white | Fire under it burns out to white | Light tinted with the fire's colour |
| Weaker light | Little visible difference | Dropped |
| Light cut into four brightness steps | Hard bands, but a dull grey rim on the floor | Dropped for now |

The five light versions side by side: `poc/report_fresh_under_smoke.png`, `poc/report_single.png`, `poc/report_crowded_a.png`.

### Things that neither method fixes

* **The core is buried under smoke** when many blasts go off near it. It is drawn before the effects' Back layer, and smoke is in front of everything.
* **Fire hides enemies.** Only the scorch is under them.

### Performance

Test mode, no weapons, a 1280×720 window rendered off screen, a storm of blasts that is the same every run. "Effects CPU" is the time in the game's effect code per frame; render CPU and GPU are Godot's own measurements. GPU figures vary between runs by up to a factor of two.

Steady state with a few different blasts (12 sheet sets):

| Blasts alive | Path | Effects CPU | Render CPU | GPU |
|---|---|---|---|---|
| about 380 | Today's sheets | 0.08 ms | 0.08 ms | 0.14 ms |
| about 380 | Baked, one sheet | 0.09 ms | 0.08 ms | 0.16 ms |
| about 380 | Baked, four layers | 0.33 ms | 0.15 ms | 0.33 ms |
| about 1,900 | Today's sheets | 0.39 ms | 0.16 ms | 0.38 to 0.43 ms |
| about 1,900 | Baked, one sheet | 0.49 to 0.57 ms | 0.22 to 0.26 ms | 0.27 ms |
| about 1,900 | Baked, four layers | 1.55 ms | 0.52 ms | 0.67 ms |

Worst frame of the effect code in the first 5 seconds, while sheets are loaded or baked:

| Load | Today's sheets | One sheet | Four layers |
|---|---|---|---|
| 300 blasts a second, 12 sheet sets | 24 ms | 3.6 ms | 4.0 ms |
| 1,500 a second, 12 sheet sets | 25 ms | 3.8 ms | 5.0 ms |
| 300 a second, all 408 combinations | 255 ms | 8.5 ms | 106 ms |
| 1,500 a second, all 408 combinations | 609 ms | 26 ms | 375 ms |

With four layers and 12 sheet sets: the first frame of a new sheet set took at most 0.8 ms, a whole set was ready within 78 ms, and at most 4.0 ms of upload fell into one frame.

Texture memory:

| | One sheet | Four layers |
|---|---|---|
| One sheet set, on average | 2.1 MiB | 8.6 MiB |
| 12 sheet sets | 26 MiB | 103 MiB |
| All 408 combinations of kind, radius and variant | 769 MiB | 3,075 MiB |

What the numbers say:

* **Baking on first use is cheaper than loading a sheet from disk.** Today's path stalls for 24 ms and more when a sheet is first needed.
* **Once baked, one sheet costs about what a sheet from disk costs.**
* **Four layers cost about four times one sheet** on the CPU and in memory, and about two and a half times on the GPU.
* **The all-combinations case is bad with four layers**, and almost all of it is upload. A fight does not produce it. With real weapons in test mode (mortar, cluster bomb, missile launcher, Volatile, Wide Blast) and four layers there were about 2 blasts a second; after 25 seconds 9 sheet sets in 59 MiB; the first frame of a new set took at most 0.5 ms, a whole set at most 52 ms, and at most 1.2 ms of upload fell into one frame.
* **60 frames a second doubles the cost of baking** (measured on one sheet, all 408 combinations): 1,458 MiB instead of 769 MiB, and a worst first-use frame of 13.6 ms instead of 6.8 ms at 300 blasts a second. Once baked, a frame costs the same.
* **A budget for uploads per frame was tried** on one sheet. It caps the upload but makes sheets late: at 1,500 blasts a second and 1 ms a frame, a sheet took 1.8 s, longer than a blast plays.

### Not measured

* Fullscreen at 1440p or 4K. The game scales the canvas, so every quad is rasterised at screen resolution.
* A real endless run, and the real number of blasts in one.
* Baking together with the game's own multi-threaded work; both use the same thread pool.
* Drawing into a 1280×720 `SubViewport`.
* Other upload routes (an array texture with a layer per frame, one upload per sheet). Only one was built.

## What exists

In `/home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-fx-bake/` (branch `feature/fx-bake` off `main` at `2e2147f`):

* `rust/src/pixelfx/`: the painter (`painter.rs`), the two explosions (`explosion.rs`, `layered.rs`), the baker (`bake.rs`).
* `rust/src/fxbake.rs`: the cache and the upload.
* `rust/src/vfx.rs`, `sheets.rs`, `lib.rs`: drawing by layer, sheets that fill while they play, launch flags.

Launch flags:

| Flag | What it does |
|---|---|
| (none) | Today's path: sheets from disk, scaled to the blast |
| `--fx-bake` | Baked, one sheet per blast, the look of today's sheets at any radius |
| `--fx-bake=layers` | Baked, four layers |
| `--fx-stats` | A line of costs every 5 seconds |
| `--fx-storm=N` | N blasts a second, the same every run |
| `--fx-storm-looks=N` | The storm draws from N different blasts, which join one every 0.1 s |
| `--fx-storm-area=F` | The storm falls on that share of the field, so blasts overlap |
| `--fx-upload-ms=N` | At most N ms of upload per frame |
| `--seed=N` | The same enemies every run (at a fixed frame rate) |

To see it:

```sh
godot --path godot -- --test --loadout=mortar,cluster-bomb,missile-launcher --artifacts=volatile,wide-blast --fx-bake=layers --fx-stats
```

Pictures are in `brainstorm_evidence/poc/`; `render.sh` there renders the game off screen into numbered frames. The play field is repeatable byte for byte; the panel beside it is not (it shows the worst frame time), so comparisons should look at the field only.

**Who built what.** The concept session wrote the proof of concept. The agent working in that worktree then wrote the layered explosion as an effect of its own (`fx_layers_agent_brief.md`), so that the port has one job again. The picture did not change: eight reference frames in `brainstorm_evidence/poc/reference_layers/` are identical before and after, checked by that agent and again by the concept session. That agent owns the worktree now.

## Open points

Ordered by how much they can hurt.

1. **Memory has no limit.** A four-layer sheet set is about 8.6 MiB and nothing is ever freed. Needed: a ceiling, eviction of what was used longest ago, and a decision on what a blast does when its sheets were evicted (bake again).
2. **Sheets are not trimmed.** Back (scorch) and Front (smoke and sparks) are mostly empty pixels, and light is stored as four bytes a pixel. Trimming frames to what they draw, and a smaller format for light, were not built.
3. **Many new sheets at once still stall.** There is no order of importance among uploads and no limit on first frames painted in one game frame. Fine for a few new blasts a second; not for a weapon change that brings twenty at once. Baking when a weapon changes would move that cost out of the fight.
4. **Bakes share the thread pool with the game's projectiles.** Not measured together. A pool of its own, at low priority, is the obvious fix if it shows.
5. **Not measured at the resolutions the game runs at,** nor in a real endless run.
6. **The cache key is kind, radius and variant.** Mods and artifacts that change a blast's look in other ways (colour, style, parts) are not in it yet.
7. **Only the explosion is on the layer system.** Muzzle flashes, impacts, death bursts, the overlays on blasts (frost, concussion, shrapnel) and the burning ground are still sheets from disk, drawn on Base or Back as before. Which of them move, and in what order, is undecided.
8. **Agents need a preview.** To tune the light, the concept session used a throwaway test that wrote the layers as PNGs. An effect author needs that as a proper command: the layers of an effect, apart and put together, without starting the game.
9. **The light is off the palette.** `art/PIXEL.md` asks for hard ramp steps; the light is a smooth gradient. Choosing "warm" accepts that for now. The stepped version would need another pass (no lowest step, fewer steps on small blasts) to be an alternative.
10. **The light's strengths and the smoke's timing are first values**, accepted from pictures: flash 2.0 over 0.1 s, hearts 0.7, shock front 1.0, halo 0.85; smoke half as much, born at 32 to 50 % of the blast's time.
11. **Light is clipped at the sheet's edge** (1.1 times the radius plus 4 pixels). Enough for this explosion; an effect with wide light needs a larger light sheet than its colour sheets.
12. **Light is added over everything the game node draws,** by the code also over damage numbers and the experience bar. In the one frame looked at with real weapons, the numbers stood beside the blast, so this is not settled by a picture.
13. **The core disappears under smoke** in heavy fights. Either the core is drawn later, or smoke thins near it.
14. **Which path is the default.** Today's sheets, one baked sheet and four layers all exist behind flags. Once four layers are accepted: remove the one-sheet mode, or keep it as the cheap setting? And do the explosion sheets on disk (58 MB) go?
15. **Layer names:** Back, Base, Front, Light, or the long forms.
16. **The code is not committed and not reviewed.** `fxbake.rs` has no tests; it needs a GPU.
17. **`concepts_brief.md` describes an earlier state** (live painter, three explosion-specific layers). It should be rewritten from this report or retired.
18. **Godot prints "resources still in use at exit"** when the game is closed by `--quit-after`. It does so on today's path too; the cause was not looked for.
