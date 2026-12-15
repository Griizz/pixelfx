# pixelfx-godot: On-Demand Pixel-Effect Sprite Sheets for Godot

*   **Author:** Grizz
*   **Status:** Approved
*   **Date:** 2026-12-05

--------------------------------------------------------------------------------

## Overview

`pixelfx-godot` is a Rust library for Godot games built with gdext. A game attaches a pixel effect to one of its Rust entities, such as a weapon, an enemy or a pickup, and describes how the effect should look: colour, radius, the body it wraps around. The library turns that look into four-layer sprite sheets (Back, Base, Front, Light) while the game runs, uploads them to the GPU, draws them in the game's scene, and, once nothing uses them, frees them least recently used first when its VRAM budget runs out.

Effects are pixelfx effects: Rust functions that paint frames through the pixelfx painter. The same effect code runs in the pixelfx tool, which previews and tunes effects, and inside a game.

The work is split into four crates in the pixelfx repository:

- **`pixelfx`**: the painter (draws shapes into frames, no threads, no I/O) and the effect runtime (`Effect`, `Meta`, `Sim`, options, the character rig, actor shapes, `Bake`).
- **`pixelfx-effects`**: the 244 example effects, the CLI and the browser gallery. They are references and ideas, not a dependency of the library.
- **`pixelfx-baker`**: decides what to bake, when, and what to free, and runs the worker threads that paint. It does not know Godot.
- **`pixelfx-godot`**: the layer that talks to Godot.

The first game to use it is `vsurrivor+towerdefense` (a separate, author-local repo). Its prototype (branch `feature-fx-bake` there) bakes sheets at runtime for that one game. This design turns that game-specific code into a library any gdext project can use.

## Glossary

**Background:** pixelfx began as a JavaScript library and was ported to Rust; the port kept the JS output bit-exact (deterministic fdlibm maths ports in `js.rs`, exact pixel goldens). This design gives up JS compatibility once, for the painter speed-up, and keeps determinism.

*   **gdext**: the Rust bindings for Godot (`godot` crate on crates.io).
*   **The library**: `pixelfx-baker` plus `pixelfx-godot`, as a game uses them. (Not a Godot engine "module", which is C++.)
*   **Proof of concept (PoC)**: the earlier layered-explosion experiment on the `proof-of-concept` branch, source of the storm baseline. **Prototype**: the game's own runtime baker (`vsurrivor+towerdefense`, branch `feature-fx-bake`), the code this design replaces and the basis of the 2026-12-05 measurements.
*   **Renderers**: Godot's Forward+ and Mobile renderers run on RenderingDevice (RD: Vulkan, D3D12, Metal); Compatibility runs on OpenGL through RenderingServer (RS) only. ("Mobile" here is the renderer, not the mobile platforms excluded in Non-Goals.)
*   **Thread models**: Godot's `--render-thread safe` (rendering on the main thread) and `separate` (a render thread); `unsafe` is a third, untested here.
*   **Effect, `Meta`, `Opts`**: an effect is a `&'static Effect` value: `Meta` (name, canvas size, origin, fps, duration, layers, options and the fields of item 9) plus either a draw function or a sim. `Opts` are its option values (JSON-like), plus an optional actor.
*   **Draw-only effect**: draws each frame as a pure function of time and options (`Effect::draw`). **Sim effect**: keeps state between frames (`Effect::create` returns a `Sim`, for particles and physics), so its frames are painted in order.
*   **`FxInstance`**: a running effect in the pixelfx runtime (draw function or sim plus its clock). **`Bake`**: the runtime type that steps an `FxInstance` and yields each frame per layer; `Baker` is the `pixelfx-baker` type that schedules bakes.
*   **Actor, stock hero, rig**: the actor is the character an effect paints around (mask, size, anchors); the stock hero is pixelfx's built-in 1× or 2× actor used by the CLI and gallery; the rig poses that actor for acted effects.
*   **`Pass`**: whether a painter draws the part behind or in front of the character (used by the water draw API); unrelated to layers.
*   **Art px**: one pixel of effect art. The game decides how many canvas units one art px covers (`FxConfig::art_px`).
*   **Native size**: one sheet pixel per art px on screen. Never scaled.
*   **Look**: everything that changes how an effect's sheet looks: colour ramps, radius, actor shape, options. It is hashable and its values are rounded to steps. A look change triggers a bake.
*   **Attachment**: an effect slot owned by a game object: the effect, its current look and its layer target set. It draws nothing by itself. It pins the sheet set of its current look.
*   **Play** (started by `spawn`): one running instance of an attachment's effect with its own placement and clock. It uses the look its attachment had at spawn time and pins that sheet set until it ends. A bake is **playing** once some play uses it.
*   **Placement**: everything that changes where a sheet is drawn, but not its pixels: position, rotation (a quarter turn, or a free angle for effects that opt in, see Goal 4), mirror, modulate, and the placement mode. It belongs to a play and can change every frame at no bake cost. Playback time is not part of it: each play has its own clock, started by `spawn`.
*   **Placement mode**: `Frame` (one frame at a pivot) or `Strip` (a horizontally seamless sheet tiled along a line).
*   **Variant**: a seed offset that gives the same look several random versions. Each effect sets how many it uses.
*   **Sheet set**: the up-to-four layer sheets of one look and variant. **Sheet frame**: one animation frame in it; **game frame**: one `tick`.
*   **Layer target set**: four parent canvas items, one per layer, placed and z-ordered by the game. Each attachment draws into one set.
*   **Pinned**: held by an attachment's current look or by a live play. Never evicted. Bakes hold no pins.
*   **Released**: not pinned. Stays resident until the budget evicts it, least recently used first.
*   **Tombstone**: the cache entry of a failed (look, variant); it blocks retries (Cache).
*   **Bake**: painting all frames of a sheet set on worker threads and uploading them.
*   **Burst** and **storm**: the two measurement workloads: about 20 looks changing in one game frame, and about 1,900 live blasts (Verification).

## The Problem

Pixel effects in a game often depend on game state. When a weapon changes element, the colours of its muzzle flash, projectile, impact and explosion all change. When an upgrade grows a blast radius, the explosion should be painted at the new size, not stretched, because stretched pixel art loses its sharp grid.

There are two ways to handle this today, and both fall short:

- **Pre-rendered sheets on disk.** Every combination of element, size and variant must be painted ahead of time. In the proof of concept, all 408 combinations of explosion kind, radius and variant took 3,075 MiB with four layers. One measured fight used a handful of them (9 sets, 59 MiB after 25 seconds with real weapons). Loading a sheet from disk on first use also stalls the game: the game's disk-sheet path costs 22.8 ms in the frame that first shows one new set and 66 ms when ten are shown together (`compat` run, control).
- **Hand-written runtime baking per game.** The prototype bakes sheets at runtime: first frames in under 1 ms, whole sets in 1–6 ms of single-thread paint time for the benchmark's blasts (the game's largest explosions take 45–65 ms each). But it is tied to one game. Its cache key holds the game's own catalog entries, its triggers read the game's battle state, and its drawing assumes the game's draw order. It also runs only on renderers that have a RenderingDevice, frees nothing until the game names a new set, lets a panic in any effect abort the game, and shares the game's thread pool.

**The proposal:** a library that owns the whole cycle, from bake through upload, draw and release. The game supplies only what changes: an effect, its look, and where each layer sits in the scene. A look change queues a bake at once for dedicated worker threads. Frames go to the GPU as they finish; the old look keeps showing until the new look's first frame is ready, and from then on playback runs, skipping frames that are not ready yet. Sheets nobody plays stay in VRAM until a budget forces them out, so a look that comes back soon, such as a temporary buff, needs no new bake (it still holds its VRAM meanwhile).

## Goals

1.  **Attach and forget.** A game attaches an effect with a look and a placement, and the library handles baking, upload, drawing and release. Changing the look is one call. The game never handles textures, frame indices or upload timing.
2.  **Any pixelfx effect runs in a game.** The baker takes pixelfx `Effect`s directly; every existing effect runs with no source change, because each new `Meta` field (item 9) has a default: whole-unit steps, `Frame` placement, no free angle, one variant, and a canvas fitted to the effect's reach (`Meta::canvas`). An effect needs edits only to aim at any angle (`free_angle`), or when its options change its layers (`layers_fn`); item 23 lists the ones this change edits. New effects are written the same way, as `Effect`s on the pixelfx runtime. Both draw-only effects and simulated effects (particles, physics) are supported. Effects that paint around a character use the game's own body shape, registered once.
3.  **No main-thread painting.** All painting happens on a dedicated worker pool that is separate from the game's own threads. Main-thread cost per game frame is limited to bookkeeping, uploads and draw submission.
4.  **Sharp at every size.** Sheets are painted at the size they are shown and never scaled. A size change is a look change and gets its own bake. Placements are exact by default: quarter turns (0°, 90°, 180°, 270°) and mirroring map every art px to one screen art px. A free angle resamples the sheet nearest-neighbour; an effect opts into it in its `Meta` (`free_angle`) when it needs one, for example fast projectiles or beams aimed at any target. It is avoided wherever a quarter turn, mirroring or a direction in the look (a look field with a declared step, painted sharp per direction) works.
5.  **Bursts degrade by skipping frames, not by stalling.** When many looks change at once, the game frame time stays bounded. Effects start on time and show their frames as they arrive.
6.  **Bounded VRAM.** Sheets in use are never freed. Released sheets are evicted least recently used first, once a budget is exceeded. The default budget is a fixed 512 MiB (no Godot 4.7 API reports VRAM capacity), and the game can set its own budget in `FxConfig::vram_budget_bytes`. Pinned sheets alone exceeding the budget is allowed and logged. The budget governs finished sheets; bakes in flight are bounded separately by `max_open_bakes` (default 2 × workers), and their canvases never evict finished sheets. The 512 MiB default holds about 24 released and pinned `small-explosion`-sized looks (about 21 MiB each) before eviction starts; least-recently-used eviction under cyclic look reuse rebakes every returning look once the pool exceeds the budget (measured cut-off: 12 looks at 256 MiB, about 24 at 512 MiB), so games that cycle through more looks raise the budget.
7.  **Runs on PC renderers.** A render-thread upload route on Forward+ and Mobile (RenderingDevice), and a slower route on the Compatibility renderer (OpenGL).
8.  **Failures stay contained.** A bake that panics or returns a `BakeError` (`UnlistedLayer`, `InvalidPlan`) does not crash the game. Its (look, variant) is marked failed, logged once at warning level, and draws nothing. Not contained: an effect that never returns (it occupies one worker for good; the other workers continue), stack overflow and allocation failure (both abort the process). Containment needs `panic = "unwind"`; `pixelfx-baker` refuses to compile under `panic = "abort"`.
9.  **Correct composition.** Effects draw in four layers that the game places in its scene through layer target sets. Light is additive.
10. **Observable.** A stats struct reports bytes resident and pinned, queue depth, hits, misses, evictions, rebakes after eviction, and worst upload time per frame. Look changes that waste a bake (replaced before their first frame) are counted and logged.

**Performance baseline:** the proof of concept measured 1.55 ms of effect CPU, 0.52 ms of render CPU and 0.67 ms of GPU per frame at about 1,900 live blasts with four layers. The targets derived from it are stated once, in Non-Functional Requirements.

## Non-Goals

*   **GDScript.** No GDScript API, no GDScript-authored effects, no editor plugin or editor UI. Games use the library from Rust.
*   **A live-render cover.** There is no second render path that paints effects live until their sheet is ready. Streaming plus frame skipping replaces it.
*   **Shipping sheets on disk.** The library does not load or produce pre-rendered sheet files.
*   **Effects that cannot be baked.** Effects whose pixels depend on the live game world, not on a look and a placement, are deferred until a real case appears. Beams and arcs are bakeable through the `Strip` placement; rings paint their circle themselves, with the radius in the look.
*   **Per-frame look changes.** Looks change in discrete steps. A look that changes every frame wastes its bakes; this is counted and logged (`Stats::wasted_bakes`), and is not supported as a way to animate.
*   **Scaling sheets.** Growth over time is painted inside the effect's own frames.
*   **JS compatibility.** Output no longer matches the JS library: the painter swaps in the prototype's algorithms, so pixels change once. The maths keeps the deterministic fdlibm ports, so output stays identical across platforms. The JS library is not supported.
*   **Built-in palettes.** Palette snapping is an optional post-paint hook supplied by the game (`FxConfig::baker.post_paint`), off by default. The library ships no palette. The hook runs on the worker on each finished sheet frame of Back, Base and Front, after `layer_rgba` and before cropping and upload; Light is never passed to it, so glow stays unsnapped. It is set once in `FxServer::new` and cannot change, so it is not part of the cache key. It costs nothing when absent.
*   **Light stored as intensity.** Light stays RGBA in v1. The sheet type hides the format so intensity storage can come later.
*   **GPU device loss.** The library does not recover from a lost device. It frees its resources explicitly at shutdown.
*   **Mobile, web and console targets.** They are not tested or tuned. The Compatibility route may run there, but nothing is promised.

## Open Questions

Each is settled by a measurement in Stage 5; the decisions taken so far are under Technical Plan, Decisions and measured basis.

*   **Question 1**: Does re-recording one canvas item per (target set, layer) every tick stay within the effect-CPU target at the storm load (≈1,900 plays)? Measured by `--storm=1900` before Stage 5 ends.
*   **Question 2**: Do two workers (the default on an 8-thread machine) keep short effects from skipping frames in a burst? Decided by the two-worker gate in Verification.
*   **Question 3** (resolved 2026-12-07): Does the default budget hold? `--storm=1900 --churn=L` (an 8-look window stepping every 2 s over L looks) meets the <1 rebake/s rule at every L, but the rate is set by the step, not the budget: at 256 MiB pools up to 12 looks never rebake and from 13 looks every return rebakes (≈0.49/s, rebake median 56 ms). The default was raised to 512 MiB (cut-off about 24 looks); games set their own with `FxConfig::vram_budget_bytes`. Data: `docs/measurements/2026-12-06/stage5.md`, "Budget churn".
*   **Question 4**: How much GPU time do uploads, clears and uncropped canvases cost? The adaptive cap sees only render-thread CPU time; GPU timestamps are a Future Improvement.

## Critical User Journeys (CUJs)

### CUJ 1: A weapon changes element

*   **Given**: A game has attached a muzzle flash, an impact and an explosion to a weapon entity, each with a look holding the fire colour ramp, and all three sheets are baked and resident.
*   **When**: The weapon switches to the void element, and the game sets the new ramp on the three attachments.
*   **Then**:
    *   Three bakes are queued in the same game frame; they start as workers and open-bake slots free up (Scheduler).
    *   Effects already playing finish with the fire look. New shots show the void look from its first ready frame. A shot spawned before that frame exists keeps the fire look. A play takes its attachment's look when `spawn` is called, so which look an explosion gets depends on who owns the attachment: see **Attachment ownership** under the Game-facing API.
    *   The fire sheets become released and stay resident until the budget forces them out. Switching back to fire within that time bakes nothing.

### CUJ 2: An upgrade grows the blast radius

*   **Given**: An explosion is attached with radius 20 art px.
*   **When**: The game applies an area upgrade and sets radius 30.
*   **Then**:
    *   A new sheet set is baked at radius 30, at native size.
    *   The radius-20 set is released.
    *   Nothing is ever drawn scaled.

### CUJ 3: Many changes at once

*   **Given**: Six weapons, each with up to four attached effects.
*   **When**: A game event changes the element on all six weapons in one frame.
*   **Then**:
    *   Up to 24 bakes are queued in that frame (one variant per attachment; see **Variants** under the Game-facing API), bakes that some play already uses go first (the playing lane), the rest in request order.
    *   The game frame time does not include any painting.
    *   Effects spawned during the burst start on time and skip frames that are not painted yet.
    *   A bake whose look is replaced again before it finishes is cancelled once nothing pins it: no attachment has it as its current look and no play uses it.

### CUJ 4: An effect panics

*   **Given**: A new effect indexes past the end of a buffer for one radius and panics.
*   **When**: The game sets that radius.
*   **Then**:
    *   The bake fails on its worker, and the game keeps running.
    *   The look is marked failed and logged once at warning level, with the effect id and the look.
    *   Spawns on that look draw nothing, and the library never retries it while the game runs: a bake depends only on (effect, look, variant), so a retry fails the same way. A fixed effect takes effect after a rebuild and restart.

### CUJ 5: Moving an effect from the pixelfx tool into a game

*   **Given**: An effect tuned in the pixelfx tool with `pixelfx render <id> --opts '{...}'`.
*   **When**: The game depends on `pixelfx-effects` (or copies the effect file into its own crate) and attaches the effect with the same options.
*   **Then**: The game draws the same frames the tool rendered, provided the options lie on the effect's steps (otherwise the look is rounded to the nearest step first and the frames are those of the rounded options), at the radius the look asks for.

### CUJ 6: An effect wraps an enemy's body

*   **Given**: The game registered its enemy sprites' frames as actor shapes.
*   **When**: A freeze effect is attached to an enemy with the shape id of its current frame in the look.
*   **Then**:
    *   The freeze paints around the enemy's real silhouette, not pixelfx's stock hero.
    *   Each distinct body frame is its own bake.
    *   An effect that needs an actor but is attached without a shape is refused at `attach` with `AttachError::NeedsShape`.

### CUJ 7: A game on the Compatibility renderer

*   **Given**: The game runs on the Compatibility renderer (OpenGL; for example a PC whose GPU or driver lacks Vulkan).
*   **When**: Effects are attached and played.
*   **Then**:
    *   The library uses its RenderingServer route: a small texture per sheet frame while streaming, then paged sheets once the set is complete.
    *   The sheets hold the same pixels as on Forward+, since the baker output is the same (the RS route on Forward+ drew pixel-identical output to RD in the `rsfwd` run). The on-screen result under OpenGL was not compared with Vulkan.

## Technical Plan (Architecture)

### Crates and boundaries

```mermaid
flowchart LR
  game[Game crate] --> gdlib[pixelfx-godot]
  game -. optional .-> effects[pixelfx-effects]
  gdlib --> fx[pixelfx]
  gdlib --> baker[pixelfx-baker]
  gdlib --> gd[godot 0.5.6 + experimental-threads]
  baker --> fx
  effects --> fx
```

| Crate | Owns | Must not |
| --- | --- | --- |
| `pixelfx` | The painter: frames (RGBA8 buffers with a drawn box), primitives (`disc`, `circle`, `glow`, lines, ramps) with the prototype's fast paths merged in (item 4), split frames with a `Layer` switch (`p.on(Layer)`), the optional post-paint hook. The effect runtime: `Effect`, `Meta` (with `geometry`, `layers_fn`, `steps`, `placements`, `variants`), `Sim`, `Opts`, `FxInstance`, `Bake`, rig, actor and act code, rendering, `Actor::from_mask`. Shared types `Rect`, `ShapeId`, `Placements`. | Spawn threads, depend on Godot, or contain example effects. |
| `pixelfx-effects` | The 244 example effects and their shared helpers (`spawn/_lib.rs`, `scifi/_lib.rs`, `weather/_lib.rs`, …), the catalog, the `pixelfx` CLI binary, the wasm gallery, golden and invariant tests. | Be required by `pixelfx-godot`. |
| `pixelfx-baker` | Effect looks and their rounding, the cache (keys, pins, LRU, VRAM budget), the scheduler (worker threads, two-lane queue, `catch_unwind`), the adaptive byte budget, the `Uploader` trait, stats. Bakes `&'static Effect` through `pixelfx::Bake`. Tested headless with a fake uploader. | Depend on Godot. |
| `pixelfx-godot` | The game-facing `FxServer`, the two uploaders (RenderingDevice, RenderingServer), canvas-item drawing per layer target set, actor shapes (`register_shape`), shutdown. | Paint, schedule, or decide eviction. |

### The effect contract

There is one effect contract: the existing `Effect` struct. The baker has no trait of its own.

```rust
// pixelfx-baker
pub struct EffectId(usize);                   // address of the &'static Effect: unique, free to compare
pub struct EffectLook {                       // Hash + Eq + Clone + Send + Sync
    values: Vec<(&'static str, LookValue)>,   // every key of meta.options, in meta.options order
    shape: Option<Shape>,                    // hashes and compares by Shape::id only
}
pub struct Shape { pub id: ShapeId, pub actor: Arc<Actor> } // made by FxServer::register_shape
pub enum LookValue { Steps(i32), Flag(bool), Text(Box<str>), Ramp(RampLevels) }
impl EffectLook {
    /// Rounds each option to `meta.steps` (numbers to whole steps, colour ramps to N levels).
    /// Keys not in `meta.options` are dropped and logged once at warning level per effect.
    pub fn new(effect: &'static Effect, opts: &Opts, shape: Option<Shape>) -> EffectLook;
    pub fn opts(&self, effect: &'static Effect) -> Opts; // the rounded values back as options
}
pub fn plan(effect: &'static Effect, look: &EffectLook, variant: u8) -> Plan; // size, origin, frames, fps, looping, layers
```

- **Identity and type checks:** a handle stores its `&'static Effect`. `set_look` takes plain `Opts` and builds the `EffectLook` against the handle's own effect, so a look can never be applied to the wrong effect and no type erasure is needed.
- **Painting:** a bake is a `pixelfx::Bake` built from `look.opts(effect)` with `RenderOpts::seed` = the variant number, so variant `v` is the effect's seed `v` (variant 0 is the default seed). Draw-only effects (`effect.create.is_none()`; the 112 draw-only and 132 sim effects are disjoint): any worker paints any frame with `Bake::frame_at`. This is correct by construction: `DrawFn` is a plain `fn(&mut Painter, f64, &Opts)` with no state, any `Rng` it uses is built inside the call from its options (`rng!`), and its only thread-local state is the pure keyed caches and the scratch grids that reset on entry (item 10a). Item 31 tests it. **Sim effects:** one `Bake` paints frames in order with `step` on one worker at a time.
- **Plan:** `Plan::layers` is `meta.layers_for(&opts)`: the layers this look draws on. `render::canvas` gives the canvas size, origin and frame count from `Meta::canvas` (`reach!` or `fixed!`) and the options. Margin and frame count come from `Bake` and `render.rs`, the same code the CLI's `render --sheet` uses, so the game gets the frames the tool renders. `o.actor()` returns the look's shape: `look.opts(effect)` puts `shape.actor` into `Opts::actor`. An effect that needs an actor (`meta.actor != 0`) attached without a shape is refused at `attach`/`set_look` with `AttachError::NeedsShape`; no bake starts. The stock-hero fallback in `resolve_options` stays for the CLI and gallery only, which have no game shapes; the baker always sets `Opts::actor` itself, so the fallback never runs there.
- **Layers per look:** every pixel lands on one of the four layers by construction (the painter always has one active). Which of the four a look uses can depend on its options (a `debris` option adds Back, say), so the list is a function of the options, not one list per effect. `meta.layers_for(&opts)` returns `meta.layers_fn(&opts)` when the effect defines it, else the fixed `meta.layers`. A bake that draws on a layer its look did not list is an effect bug: it fails with `BakeError::UnlistedLayer` and is tombstoned like a panic; no texture is created after the fact.
- **Thread safety:** `Rng` becomes `Arc<AtomicU32>` (relaxed). Shared-state semantics stay, so the 110 files that pass `r.clone()` into sims (175 call sites; `Rng` appears in 210 files) keep their behaviour.

### Cache

- **Key:** `(EffectId, rounded EffectLook, variant)`, compared in full (`EffectLook` is `Hash + Eq`); the hash only picks the bucket, so two looks never share a sheet by collision. Two attachments with equal rounded looks share one sheet set, so sharing is by look, never by entity.
- **Entry states:** `Baking { painted, uploaded }` → `Resident`, or `Failed(BakeError)`. Eviction removes the entry from the map; there is no evicted state. **Tombstones:** a `Failed` entry stays for the life of the server, is never retried (baking is deterministic in (effect, look, variant), so a retry repeats the failure), holds no textures and no bytes, is never evicted, and is logged once at warning level. It is keyed per variant, so other variants of the same look still play. An attachment whose look failed draws nothing; it does not fall back to its previous look.
- **Pins:** each attachment whose current look is the entry and each live play on it holds a pin; bakes hold none. Pinned entries are never evicted.
- **Eviction:** released entries sit in an LRU list. When resident bytes exceed the budget (default 512 MiB, game override), the least recently used released entry is freed. Pinned bytes alone may exceed the budget. This is logged and reported in stats.
- **Look change on an attachment:** the new key is requested, the old one stays pinned until the new set's first frame is resident, so the old look keeps showing. Playing effects finish on the look they started with.

### Scheduler

```mermaid
sequenceDiagram
  participant M as Main thread (FxServer::tick)
  participant Q as Two-lane queue
  participant W as Bake pool (max(2, cores/4))
  participant R as Render thread
  M->>Q: request(key) / mark_playing(key)
  W->>Q: take next job (playing lane first)
  W->>W: paint frame (catch_unwind)
  W-->>M: finished frame (channel)
  M->>M: admit frames within byte cap
  M->>R: one call_on_render_thread batch
  R-->>M: batch ms, texture RIDs (atomics)
  M->>M: adapt byte cap, bind textures, mark frames ready
```

- **Workers:** `max(2, logical_cores / 4)` `std::thread` workers started by `FxServer::new` (game override), named `pixelfx-bake-N`. They wait on the queue's `Condvar` and are joined in `Drop`. No thread pool crate; the game's own rayon pool, if any, is untouched.
- **Two-lane queue:** jobs are bakes, not frames (a bake's frames are painted in order by one worker at a time). `request` puts a bake in the later lane; `mark_playing` (the first `spawn` on its key) moves it to the end of the playing lane. Workers take the front of the playing lane, else the front of the later lane. A sim bake keeps its worker for consecutive frames and checks between frames whether the playing lane has a job; if so it goes back to the front of its own lane and the worker takes the playing job. A draw-only bake is split by `Bake::frame_at` into frame ranges, so idle workers can share one playing bake.
- **Open-bake slots:** a bake paints only while it holds one of `max_open_bakes` slots (its canvas exists from then on, so in-flight VRAM stays within `max_open_bakes` × the largest canvas). Bakes no play uses hold at most `max_open_bakes − 1` slots, so one is always left for playing bakes: a playing bake waits for a slot only while other playing bakes hold it, and `mark_playing` opens a waiting bake at once. With `max_open_bakes = 1` the single slot is shared.
- **Cancellation:** a bake whose key has no pins left (no attachment shows it and no play uses it) is cancelled between frames, and its partly uploaded textures are freed. Bakes hold no pins of their own, so a look replaced before its bake finishes is cancelled.
- **Failure:** each frame paint runs in `catch_unwind`. A panic marks the entry `Failed(Panicked)`, frees its textures and pages, and logs the effect id, look and variant once. `catch_unwind` catches only unwinding panics, hence the `panic = "abort"` compile error in item 11.
- **Clock:** each play's clock starts at its spawn. At draw time the frame due is computed. If it is not resident, nothing is drawn for that layer, and the next due frame is tried on the next game frame (frames are skipped, never waited for). A non-looping play ends after its last frame; a looping play ends on `stop(play)`.

### Upload

- **Budget:** adaptive bytes per game frame. The render-thread batch times itself, and the cap moves towards the ms target (default 1 ms), starting at 8 MiB on RD and 2 MiB on Compatibility, with damping so one slow batch does not collapse it. **One admission rule:** every op is charged its bytes (`Update` and `Create` their pixel bytes, `Copy` the bytes copied, `Clear` the bytes cleared, RS page creation the page bytes; `Free` is 0), ops are admitted in queue order (most urgent first, so shown bakes' first frames go first) while they fit the remaining cap, and if nothing was admitted in this game frame, the single most urgent op is admitted whatever its size. There is no other exception. "Frame" in the scheduler means game frame; animation frames are "sheet frames".
- **Uploader trait** (in `pixelfx-baker`): one frame per call, so the scheduler charges bytes per frame. Frames are passed by value.

  ```rust
  pub trait Uploader {
      fn needs_cpu_atlas(&self) -> bool;          // true: the baker keeps each set's frames until complete
      fn max_texture_size(&self) -> u32;          // from the device; read once at FxServer::new
      fn max_page_bytes(&self) -> usize;          // largest finished-sheet texture one call may create (RS 4 MiB, RD 8 MiB)
      fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError>;
      fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>);
      fn complete(&mut self, set: SetId, layout: Arc<SheetLayout>, pages: Option<Vec<Vec<u8>>>); // CPU pages iff needs_cpu_atlas; queues no GPU work
      fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError>; // sheet page `index` (one layer, one texture); one budgeted op
      fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<Region>; // None: not resident; empty rect: nothing drawn on that layer
      fn free(&mut self, set: SetId);
      fn flush(&mut self) -> FlushReport;         // once per game frame
  }
  ```

- **Lookup for drawing:** `draw.rs` asks `region(set, frame, layer)` for every live play each tick and draws what it returns: `Region { texture, rect, at }`, the frame's drawn box on that layer and its offset `at` in the frame. A layer the frame draws nothing on has an empty rect and is neither uploaded nor drawn. `TextureRef(u64)` wraps the Godot RID (the baker stays Godot-free). `region` switches from streaming textures to the finished sheet's page in the tick that binds that page; frames on pages not yet bound keep drawing from their streaming textures.
- **Emission (runtime glow, `docs/designs/runtime-glow.md`):** a colour layer that emits has an `R8` companion texture, a byte a pixel, in the same cell grid (RD: a canvas made and zero-filled by the layer's first emitting frame, and an `R8` page beside each emitting colour page; RS: a texture per emitting frame, the baker's `R8` pages). Both are bound as one `CanvasTexture` (colour diffuse, emission specular, shininess 0), made once both exist; frames and canvases are retired only then. `R8` pages are freed with their colour page and count in `Sheet::bytes`, hence in the VRAM budget. A look without emission has none and draws its plain texture.
- **Format:** RGBA8 as `layer_rgba` produces it: straight (not premultiplied) alpha for Back, Base and Front; Light with alpha 255 wherever it has colour, drawn under the additive material. Mipmaps off, nearest filtering.
- **Sheet pages (size cap):** a finished sheet is split into pages, so no single texture creation is larger than `max_page_bytes()`. Measured basis: on the RS route one 35.2 MiB layer sheet took 3.8–7.3 ms in one `Image::create_from_data` + `texture_2d_create` (`rsfwd`), about 0.1–0.2 ms per MiB, so a 4 MiB page costs about 0.4–0.8 ms [INFERENCE: linear scaling, to be confirmed in the Stage 5 burst run]. **Drawn boxes:** on the worker, after the post-paint hook, each layer's box is the box of the pixels with alpha > 0 inside the painter's `drawn_box`; it travels with the frame as `LayerPixels::drawn`. **Packing:** once a sheet is painted, `SheetLayout::pack` packs the boxes per layer, tallest first, into shelves at most `PAGE_WIDTH` = 1024 px wide that wrap into rows; page height is limited by `max_page_bytes()` and `max_texture_size`. Each page (`SheetPage`, cells `SheetCell`) is one texture of one layer. A page holds at least one box, so a single box larger than the cap gets its own page. Only a single box larger than `max_texture_size` fails, with `UploadError::TooLarge` (tombstone, logged once at warning level). Pages are the unit of upload: `complete` hands the uploader the layout (and the CPU pages on the RS route) without queueing GPU work, and the baker then admits each page as one op charged its own bytes, calling `Uploader::page(set, i)`, so a large set completes over several game frames. Admission charges a frame only the layers it draws on.
- **Free after rebind:** a texture replaced by another (streaming texture or canvas → finished sheet) is freed only in the `flush` of the game frame after the one in which `draw.rs` stopped referencing it, so no canvas item ever points at a freed RID.
- **Oversized ops:** covered by the one admission rule above: an op larger than the remaining cap goes only when nothing else was admitted in that game frame. With pages capped, no such op exceeds `max_page_bytes()` except a single-sheet-frame page.
- **CPU atlas memory:** frame bytes are `Arc<[u8]>`, so handing a frame to the uploader and keeping it for the atlas shares one buffer (a refcount, no copy). When `needs_cpu_atlas()` is true, the baker keeps each set's frame `Arc`s until the last frame, assembles the packed pages on a worker (one copy of each drawn box into its cell) and passes them to `complete`; the per-frame `Arc`s drop then. Live bytes are reported as `Stats::cpu_atlas_bytes`. They are bounded by `max_open_bakes`: only that many bakes keep frames at once.
- **RenderingDevice route** (Forward+, Mobile): every RD call becomes an owned op (`Create`, `Update { bytes: Vec<u8> }`, `Copy`, `Clear`, `Free`) queued during the frame. `flush` moves the ops into one `Callable` and calls `RenderingServer::call_on_render_thread`. Frame bytes move into the op without a further copy in Rust; building the `PackedByteArray` for `texture_update` copies once. RIDs come back through `Arc<AtomicU64>` slots, and binding to `Texture2Drd` plus marking frames ready stays on the main thread. Textures are created when the bake begins, so they are bound before the first frame arrives (otherwise a new texture is usable one frame later). Each frame goes through `texture_update` into a scratch texture and `texture_copy` into its canvas cell. On completion, each frame's per-layer drawn box is copied on the GPU into its cell of the packed pages (one `Create` + its `Copy`s per page, each a budgeted op; `atlas_pages` lays out only the canvas grid); the full canvas is freed under the free-after-rebind rule once every page is bound. `needs_cpu_atlas()` is false.
- **RenderingServer route** (Compatibility): while streaming, each frame of each layer is its own small texture (`texture_2d_create`). On completion, the main thread creates one texture per page from the pages the baker passes to `complete` (one `Image::create_from_data` + `texture_2d_create` per page, each a budgeted op, so pages spread over game frames), and frees each page's small textures under the free-after-rebind rule once that page is bound. No empty sheet is created at request time (measured: it costs up to 24 ms in a 10-set burst). `needs_cpu_atlas()` is true.

### Drawing

- **Layer target sets:** the game creates four parent canvas items (Back, Base, Front, Light), places them in its scene and gives them their z-index; draw order is entirely the game's. `target_set(parents)` registers them. There is no default set: only the game knows where its layers sit, and `FxServer::new` has no scene access. The library adds one child canvas item under each parent with its own canvas shader (`ShaderMaterial`; Godot's default, shaded, plus the triangle-array UV scaling below; additive on Light); Back, Base and Front also get a glow child right after their colour child. The game's parents are not modified.
- **Glow in the layer shader:** where the bound `CanvasTexture` has shininess 0, the glow child of Back/Base/Front reads the emission raw (`SPECULAR_SHININESS_TEXTURE`) and adds `hue × emission × scale × alpha` to the frame (`blend_add`; Godot's add blends source × source alpha), `hue = rgb / max(max(rgb), 0.35)`, so bright pixels pass the 2D glow threshold of an HDR 2D viewport. **Colour is lit, glow is not:** the colour children are shaded, so Godot's `Light2D`s, `LightOccluder2D` shadows and `CanvasModulate` act on effects like on any sprite; Godot never reads the emission texture as a specular map there (a canvas item's specular reaches lighting only through a normal map, and none is bound), so it adds no highlights. The glow children are `unshaded` and additive: a shaded item's colour is multiplied by the canvas modulate, which would dim the boost in the same pass, so the boost is its own pass and the lights and the modulate leave it alone. The glow child follows the colour child of its layer under the same parent, so a layer's glow draws above all of that layer's colour (smoke and other non-glowing content have layers of their own). Shininess, not the texel, tells emission from none: a plain texture's specular is Godot's white, and an `R8` bound through `texture_rd_create` reads as grey. The scale is `FxConfig::emit_scale` (default 1.5), or a play's own (`Placement::emit_scaled`, 0..=8): an 8-bit code in the 1/256 fraction of the triangle array's texel `u`, decoded to a flat varying in the vertex shader (code 0 = the material's); only glow commands carry a code (the colour and Light shaders read none), so a glow run with a coded play is a triangle array and colour runs batch as without glow. The Light layer (raw lights only) is unchanged and additive. Game side: `rendering/viewport/hdr_2d` and a glow `WorldEnvironment`; without HDR the boost clamps.
- **Per layer, not per play:** each target set has one colour child canvas item per layer and one glow child for each of Back, Base and Front. A region is recorded on the glow child only when its own cell holds emission (and the play's effective emit scale, its own else the server default, is not 0), so a look without emission adds no commands. Every tick, `tick` clears each changed one (`canvas_item_clear`) and records the regions (one per live play with a non-empty resident region on that layer, a strip's several). Position is rounded to whole art px. Consecutive regions with one texture form a run, whatever their transforms. Recorded as rects, a free angle's region follows a `canvas_item_add_set_transform`, recorded only when it differs from the item's last one; in a triangle array its corners are transformed on the CPU. No canvas item is created or freed per play.
    - **Under a separate render thread,** where every RenderingServer call is copied into the render thread's command queue, a run that would take 16 or more rect calls (one per region, one per free-angle transform change) is one `canvas_item_add_triangle_array`: six vertices per region (two triangles in the corner order Godot uses for its own rects, 0-1-2 and 0-2-3), quarter turns and mirrors folded into the corners exactly as Godot folds them into a rect's, a free angle's corners transformed in the order Godot's RD canvas shader applies an item transform (`a·x + (b·y + origin)`, fused), modulate as the vertex colour (none when every region is white, one when they share one). Its UVs are texels `u` passed as `-1 - u`: the children's shader turns a negative UV into `u × TEXTURE_PIXEL_SIZE`, as Godot scales a rect's source rect (rect UVs are never negative), so no texture size is needed on the CPU. Godot builds a vertex buffer per array, so shorter runs stay rects.
    - **When the main thread renders (`safe`, Godot's default model),** calls run at once and a rect per region costs the main thread less than building the arrays (measured: storm library median +0.15 ms on Forward+ and +0.24 ms on Compatibility with arrays; render CPU −0.09 ms on Forward+), so a run is one `canvas_item_add_texture_rect_region` per region: quarter turns and mirrors folded into the destination rect (negative sizes flip, `transpose` gives 90° and 270°), modulate as the rect's. The exception is a run in which 16 or more regions change the free-angle transform: as rects each such region costs two calls, and one triangle array is cheaper (the demo's `--volley=20000`, Forward+: library median 8.2–8.3 → 6.4–6.5 ms, `end()` 5.0 → 3.7 ms, render CPU 1.38 → 0.02 ms). The same rule holds under a separate render thread, where such a run already takes 16 calls.
    - Quarter turns and mirrors draw the same pixels either way (screenshots of the storm and of every placement, Forward+ and Compatibility, `safe` and `separate`, are bit-identical to the rect-only build). A free angle in an array can differ from its rect in rare pixels: Godot computes a rect's corners and UVs on the GPU, the array gets corners from the CPU and texel UVs, and the last-bit rounding differences move an edge or a texel boundary across a pixel's sample point only when it lies that close. Measured: `--placements` (20 free-angle frames in one array) 0 px on all three; `--volley=2000` 8–17 px per 1776×978 frame on Forward+ (about 80 without the fused order), 25–27 on Compatibility. Storm cost: `docs/measurements/2026-12-06/stage5.md`, Storm render fixes; batched draws: `~/.local/share/pixelfx-godot/batch-draws/report.md`; free angles: `~/.local/share/pixelfx-godot/rotated-batching/report.md`.
- **Draw order:** `TargetSet::draw` queues regions and `end()` records them grouped by sheet set (one look and variant), sets in the order of their first region in the tick. Within a set, regions keep spawn order (stable sort, and triangles draw in array order), so within a layer later spawns draw on top among plays of the same look and variant; plays of different looks may restack where they overlap. Grouping cuts canvas draw calls in the storm from 4,131 to 55 (one batch per texture switch, one triangle array per run).
- **Sampling (`clip_uv` off, no clamp in arrays):** `canvas_item_add_texture_rect_region` defaults to `clip_uv = true`. In Godot 4.7 the fragment shader then clamps the UV to the source rect, which it receives packed as half floats (`packHalf2x16`), cutting up to about W·2⁻¹¹ texels off a region's far edge on a W-wide texture (measured: 0 px wrong up to 2048 px wide, up to 7 texels at 16384; same on RADV ACO/LLVM and the iGPU, absent on Compatibility). Nearest filtering of whole-texel rects never samples outside the rect, so `draw.rs` passes `clip_uv(false)`: 0 errors at every width. Triangle arrays have no clamp and carry their UVs in full floats, so they sample the same texels. The 1024-px page cap does not depend on it.
- **Placement modes:** `Frame` draws one region at a pivot. `Strip` tiles a horizontally seamless frame along a line. Attaching with a mode the effect does not declare is a named error. **Rotation:** `Rotation::Quarter(0..=3)` or `Rotation::Free(f32 radians)`; a free angle on an effect without `meta.free_angle` is a named error (`PlacementError::FreeAngle`), not a silent snap. There is no `Ring` mode: bending a strip around a circle resamples it, so ring effects paint the ring directly at the radius from their look.

### Game-facing API (`pixelfx-godot`)

```rust
let fx = FxServer::new(FxConfig::default());          // pool, budgets, VRAM budget
let ground = fx.target_set([back, base, front, light]); // the game's parent canvas-item RIDs, already placed and z-ordered
let shape = fx.register_shape(&mask, size, pivot, None); // actor silhouettes, grouped by the game; None = derived anchors
let h = fx.attach(&EXPLOSION, &opts, Some(shape.clone()), ground)?; // pins the look; draws nothing; a miss starts a bake
fx.set_look(h, &opts2)?;                               // the only call after attach that can bake; rounded against EXPLOSION
let p = fx.spawn(h, Placement::frame(pos))?;           // a play with its own clock and placement, on h's current look
fx.place(p, Placement::frame(pos2).mirrored())?;       // moves one play; never bakes
fx.stop(p);                                            // ends a looping play (non-looping plays end by themselves)
fx.detach(h);                                          // drops h's pin; its live plays still finish
fx.tick(dt);                                           // once per game frame, main thread
let s: FxStats = fx.stats();
```

- `FxServer` lives on the main thread. `tick` collects finished frames, admits and flushes uploads, adapts the cap, updates canvas items, and runs eviction.
- **Types:**

```rust
pub struct FxConfig {
    pub art_px: f32,                    // canvas units per art px (default 1.0); positions round to whole art px
    pub vram_budget_bytes: u64,         // default 512 MiB
    pub baker: BakerConfig,             // workers, max_open_bakes, upload cap start/floor/ceiling/target_ms, post_paint
    pub route: Option<Route>,           // None = by renderer; Some(Route::Rd | Route::Rs) forces one (tests)
}
pub struct TargetSetId(u32);
pub struct Handle { index: u32, generation: u32 }   // attachment; stale after detach
pub struct PlayId { index: u32, generation: u32 }   // play; stale once it ends
pub struct Placement { pub pos: Vector2, pub rotation: Rotation, pub mirror: bool, pub modulate: Color, pub mode: Mode }
pub enum Rotation { Quarter(u8), Free(f32) }        // Quarter(0..=3); Free in radians, needs meta.free_angle
pub enum Mode { Frame, Strip { to: Vector2 } }      // Strip runs from pos to `to`
impl Placement {
    pub fn frame(pos: Vector2) -> Self;             // Quarter(0), no mirror, white, Frame
    pub fn strip(from: Vector2, to: Vector2) -> Self;
    pub fn rotated(self, r: Rotation) -> Self; pub fn mirrored(self) -> Self; pub fn modulated(self, c: Color) -> Self;
}
impl FxServer {
    pub fn new(config: FxConfig) -> FxServer;
    pub fn target_set(&mut self, parents: [Rid; 4]) -> TargetSetId;
    pub fn register_shape(&mut self, mask: &[u8], size: [u32; 2], pivot: [f32; 2], anchors: Option<Anchors>) -> Shape;
    pub fn attach(&mut self, effect: &'static Effect, opts: &Opts, shape: Option<Shape>, set: TargetSetId) -> Result<Handle, AttachError>;
    pub fn set_look(&mut self, h: Handle, opts: &Opts) -> Result<(), AttachError>;
    pub fn spawn(&mut self, h: Handle, p: Placement) -> Result<PlayId, PlacementError>;
    pub fn place(&mut self, id: PlayId, p: Placement) -> Result<(), PlacementError>;
    pub fn stop(&mut self, id: PlayId);
    pub fn detach(&mut self, h: Handle);
    pub fn tick(&mut self, dt: f64);
    pub fn stats(&self) -> FxStats;
}
```

- **Stale ids:** a `PlayId` whose play has ended, or a `Handle` after `detach`, is ignored by `place`, `stop`, `set_look` and `detach` (generations make reuse safe); `spawn` on a stale handle returns `PlacementError::StaleHandle`. Games need not track when a play ends.
- **Strip geometry:** the sheet frame is horizontally seamless with width W. A strip from `pos` to `to` of length L draws ⌈L / W⌉ regions end to end along the line, the last cropped to the remainder, never stretched. The line's direction is its rotation: horizontal and vertical lines are quarter turns; any other direction is a free angle and needs `meta.free_angle`.
- **Shutdown:** `FxServer::drop` cancels bakes, sets the queue's shutdown flag, wakes and joins every worker, and frees every texture and canvas item explicitly.
- **Effect caches:** effect code keeps thread-local state, one copy per worker: two scratch grids (rig `GRID_STATE`, lightning `GRID`), a row buffer (weather `ROW`) and three keyed caches (rig `CACHE`, force-field `SHELLS`, weather `FIELDS`). There is no global clear and no hook registry. The keyed caches insert only finished values, so a panic cannot leave them inconsistent, and each one has a size cap, so memory stays bounded without the game doing anything. The scratch grids reset leftovers on entry, so a panic in the middle of a draw cannot leak marked cells or clip flags into the next effect on that worker (item 10a).
- **Attachment ownership:** whoever decides an effect's look owns its attachment. A tower whose explosions follow its current element owns one attachment and spawns a play at each impact; a shot that hits after the tower switched to void explodes as void. If an explosion must keep the look its bullet was fired with, the game attaches one attachment per bullet at firing time (a handle and a pin, no canvas items), spawns on it at impact, and detaches it; the bullet's pin keeps that look resident while it flies. `spawn` takes no look override, because nothing would pin that look between firing and impact.
- **Variants:** the server keeps one variant counter per (effect, rounded look), shared by every attachment with that look. `attach` and `set_look` take the next variant from that counter, pin it and request its bake; the attachment's first `spawn` uses that variant, and each later `spawn` takes the next one from the counter. So one-spawn attachments (one per bullet) still spread across variants, and a variant is baked only once something takes it: a look change bakes one variant per attachment up front.

### Decisions and measured basis

The design rests on the measurements summarised in `docs/measurements/2026-12-05/` (see Additional Resources): the painter benchmark (prototype fills 22–33× faster), the render-thread guard (direct RD calls rejected under `separate`), batching (no gain, cost is bytes at ≈0.13 ms/MiB), the burst sweep (pool 4, 2.0 ms burst frame), and the canvas run (create plus clear ≤0.13 ms, byte budget fixes the 18–19 ms batch).

*   **Upload budget tuning:** each render-thread batch times itself and moves the byte cap towards a ms target (default 1 ms), starting from 8 MiB on RD and 2 MiB on Compatibility, between a floor and a ceiling. Stats report the current cap and batch ms. Measured rate under `separate`: 0.13 ms/MiB median, 0.24 p99, so a 1 ms target settles at about 4–8 MiB on the reference machine (see Non-Functional Requirements). Floor, ceiling and step rule are fixed in item 16. The timer sees the render thread's CPU work (copies into staging), which varies with the player's CPU; GPU copy time is not seen (see Future Improvements). Measured catch-up with the 1 ms default (2026-12-07, `--burst=20`, 160 Hz): all 20 looks resident 98 game frames after the burst, batch median 0.71 ms and max 1.69 ms, frame max 6.1 ms, no skipped frame after the burst; the default stays 1 ms, and games that want faster catch-up raise `BakerConfig::budget`.
*   **Whole-canvas creation cost:** the 18–19 ms render-thread batch was 348 `texture_update` ops (76.9 MiB) of one baked-ahead set admitted in one frame, because a main-thread ms budget doesn't see work queued for the render thread. Create plus clear cost ≤0.13 ms per batch. A per-frame byte budget of 8 MiB brought the worst batch to 3.1–3.5 ms. Full-canvas streaming stays. Not measured: GPU time of clears, and the GPU memory of uncropped canvases (733 MiB vs 349 MiB cropped in this workload). Packing per-frame drawn boxes (Changes made during implementation) cut finished-sheet residency further: storm 989 → 168 MiB, burst final 740 → 133 MiB.
*   **Bake queue order:** a playing lane holds bakes someone is playing, in the order they started playing; a later lane holds the rest, in request order. Workers take from the playing lane first, and a sim bake yields its worker between frames when the playing lane has work. No due times and no clock, so pause and time scale need no rule. Measured basis: the 1 frame short effects lost in the burst run came from long bakes holding every worker. The yield helps only against bakes nobody plays yet; long bakes that are playing share the playing lane with short ones and do not yield to them, so the two-worker gate in Verification checks whether that is enough. Deadline ordering within the playing lane is a Future Improvement.
*   **`experimental-threads`:** `pixelfx-godot` enables it and documents it as a requirement. Cargo unifies features, so every game using the library gets gdext's relaxed thread checks, and its own misuse of bindings from other threads is no longer caught at runtime. Main-thread cost measured as noise.
*   **Look step sizes:** each effect declares the rounding step of each of its look fields (for example radius to 1 art px, ramp colours to 8 levels per channel), and the library rounds on attach. Look fields are integers or fixed point after rounding, so float noise cannot split keys. The step values of each effect are listed in item 23.
*   **Silhouette granularity:** the game registers shapes and decides what one shape covers (a sprite frame, a pose group or a whole kind). The library sees only a shape id. Outline drift from coarse grouping is the game's responsibility.
*   **Compatibility sheet creation:** create at completion. The worker assembles the atlas, and the main thread makes the sheet with one `texture_2d_create` (3.8 ms for a 4-layer 1344×1176 set, ≤4.7 ms under storm). Pre-creating empty sheets at request cost 2.8–3.3 ms per set, up to 24 ms when 10 sets were requested together, and held 62.6 MiB of VRAM through the stream. Reusing the empty `Image` did not help: the cost is the GL texture. The 31–75 ms request frame from the upload run was the game's own disk-sheet path and is present with the library's route switched off.
*   **VRAM capacity:** no Godot 4.7 API reports adapter VRAM capacity (`RenderingDevice`, `RenderingServer` and `OS` calls checked). The default budget is a fixed 512 MiB, and the game can pass its own budget (`FxConfig::vram_budget_bytes`). There is no capacity option: a game has no better way to learn capacity than the library.

### Changes made during implementation (2026-12-06)

Where the code departs from the text above, the code and this list are authoritative.

*   **No golden re-approval:** the painter fast paths turned out bit-identical to the old per-pixel code for every frame of every effect's default bake, so Stage 1 blessed nothing; the golden harness keeps `GOLDEN_BLESS=1` for future use. The 753 act and sheet fixtures that `.gitignore` had excluded were regenerated from the unchanged code and committed (`.gitignore` anchored to the root).
*   **Clippy gate:** the workspace was made clippy-clean without changing output; `neg_cmp_op_on_partial_ord` and `approx_constant` are allowed workspace-wide (NaN-preserving comparisons and literal JS constants), `eq_op` on the four fdlibm `x - x` sites.
*   **Canvas from the look:** `render::canvas` gives the look's geometry (or the fixed meta); `Bake::new`, `render::instance` (placed at the geometry origin) and `render_frames` use it, so the CLI and the baker get the same canvas. A geometry's frame count is for `meta.fps` and is converted through its length at other rates.
*   **Option looks for `pixelfx check` (item 23a):** `meta.options` has no ranges or choice lists, so the per-look check varies each number except `seed` to ×0.5 and ×2 (only 1 when the default is 0) and flips each flag, one at a time; colours, palettes, text and lists are not varied. `layers_fn` must equal `meta.layers` at the defaults. It found three effects needing `layers_fn` (flying-skull, charge-up, fire-tornado).
*   **`Actor::from_mask` pivot** is the feet point in mask pixels. The derived chest (`y + 11·k`) gives −16 for a 38 px mask, while the stock 2× actor uses −26; games that want the stock numbers pass `Anchors`.
*   **Baker API:** `plan` returns `Result<Plan, BakeError>` (`InvalidPlan`, `Panicked`); `BakeError` gains `Upload(UploadError)`. `LookValue` gains `Nums` for number-array options; options whose default is null or an object are not look fields. Variant `v` bakes the look's own `seed` option plus `v` (options override `RenderOpts::seed`). `Baker::new` takes the `Route`; `Baker::sheet(key)` exposes the set's `SheetLayout` for drawing.
*   **Uploader trait:** `page(set, i)` creates one sheet page (one layer) as one admitted op (`complete` queues no GPU work); `create_bytes(plan)` lets canvas creation be an admitted op charged its bytes; `take_failed()` reports sets the device refused so the baker tombstones them. `region` returns `Region { texture, rect, at }`: the frame's drawn box on that layer, in the canvas cell before its page is bound and in its packed page cell after; `at` is the box's offset in the frame. `FlushReport::bytes` counts only bytes copied from CPU memory, the work the batch timer actually sees; counting canvas creation and GPU copies pinned the adaptive cap at its ceiling.
*   **Upload route details (Stage 5 measurements, `docs/measurements/2026-12-06/stage5.md`):** the RD canvas is not cleared (every cell is written before it is read); RD textures are wrapped with `texture_rd_create` on the render thread instead of `Texture2Drd` (whose `get_rid()` blocked the main thread for up to 5.5 ms under `separate`); canvases and frames are admitted before `complete` and pages; the finished-frame channel is bounded; worker-painted buffers are freed on bake workers (`reclaim::free_later`), since freeing them on the main or render thread cost up to 4.9 ms; RS pages are 1 MiB per layer, and the RS route assumes a 2048 px texture limit (no device query without a RenderingDevice).
*   **Godot API:** `PlacementError::Unsupported` covers a mode the effect does not declare and `Quarter(n > 3)`. A strip's rotation comes from its line; `mirror` flips a strip across its line. `FxConfig::route = Some(Route::Rd)` falls back to RS with a warning when there is no RenderingDevice. `FxServer::set_shape(h, Option<Shape>)` changes an attachment's shape with `set_look`'s switch rule (CUJ 6: a body frame change). `FxStats` holds the baker `Stats` plus attachments, plays, `last_tick_ms` (library time), `last_batch_ms`, `skipped_frames` and `skipped_short_frames`.
*   **Packed sheet pages (storm render fixes, `docs/measurements/2026-12-06/stage5.md`):** pages hold each frame's per-layer drawn box (alpha > 0 within `drawn_box`, found after the post-paint hook; item 3 promised `drawn_box` only for cropping), packed per layer into shelves on pages ≤1024 px wide, instead of a grid of crop-sized cells in frame order. `complete(set, Arc<SheetLayout>, Option<Vec<Vec<u8>>>)`; `page(set, i)` makes one texture of sheet page `i` (one layer); `region` returns `Option<Region>`, empty for a layer the frame draws nothing on; `LayerPixels` gains `drawn`. The `Page` struct and `sheet::Finished` are gone; `atlas_pages` lays out only the RD canvas. New public items: `SheetLayout`, `SheetPage`, `SheetCell`, `Region`, `PAGE_WIDTH`. Admission charges a frame only the layers it draws on, and a page its own bytes (no longer × layers). Storm resident 989 → 168 MiB; burst final resident 740 → 133 MiB.
*   **One call per region, `clip_uv` off:** quarter turns and mirrors go into the destination rect (flips, `transpose`); a transform only for a free angle. `clip_uv` is off because of the Godot 4.7 half-float UV clamp (Drawing); this replaces the earlier explanation that wide pages sample a few texels off from UV precision.
*   **Triangle arrays under a separate render thread** (data in `~/.local/share/pixelfx-godot/batch-draws/report.md`): there a run of ≥16 regions with one texture and one transform is one `canvas_item_add_triangle_array` instead of one rect call per region, because each call is copied into the render thread's queue (storm `end()` 1.18–1.28 → 0.16 ms, library median 1.54–1.63 → 0.51 ms). Under `safe` every region stays a rect (arrays cost the main thread more there). The children get a `ShaderMaterial` each (additive on Light) instead of a `CanvasItemMaterial` on Light only; its shader scales the arrays' texel UVs. Pixels are unchanged (bit-identical screenshots). The demo's `--placements` and `--art-px` exist to check this.
*   **Draw order grouped by sheet set:** within a layer, later spawns draw on top only among plays of the same sheet set; sets are grouped in the order of their first region each tick (`Core::order` doc). `TargetSet::new` takes `art_px`.
*   **Default VRAM budget 512 MiB** (was 256 MiB; Question 3): the churn runs showed least-recently-used eviction rebakes every returning look once the cycled pool exceeds the budget, which at 256 MiB happens from 13 `small-explosion` looks. `BakerConfig::default` and `FxConfig::default` use 512 MiB.
*   **A slot kept for playing bakes:** the design let bakes no play uses take every open-bake slot, so a bake that started playing waited in pending until one of them finished. They now hold at most `max_open_bakes − 1` slots (the only slot when `max_open_bakes = 1`), and `mark_playing` opens a waiting bake at once; nothing is paused or rebaked, and the in-flight bound is unchanged.
*   **Paint-ahead bound and no worker frees on the main thread** (2026-12-07, data in `~/.local/share/pixelfx-godot/lib-spike/report.md`): workers stop taking jobs while painted frames the uploader hasn't taken hold 2× the upload cap's ceiling (64 MiB RD, 16 MiB RS); frames of cancelled bakes give their room back. Frame lists, page lists and frames of closed bakes are freed through `reclaim::free_later`, never on the main thread. Cause: unbounded paint-ahead (up to ~900 MiB in the storm ramp) was freed in bursts, and glibc trimming inside a worker's `free` (3–15 ms) held an arena lock the main thread needed, giving single-frame library spikes of 9–14 ms. With the bound the slowest library frame over ~240k frames was 3.86 ms (ramp max 9.24 → 2.00 ms, 0 frames over 4 ms). A bounded buffer pool alone was worse; a pool on top of the bound showed no gain (prototype kept out of tree).
*   **Free angles join triangle arrays** (data in `~/.local/share/pixelfx-godot/rotated-batching/report.md`): a run is now one texture whatever the transforms; a free angle's region no longer splits it. In an array its corners are transformed on the CPU (`draw.rs:xform`, fused in the RD shader's order); as rects it still follows a `canvas_item_add_set_transform`. A run with 16 or more free-angle transform changes is an array under both thread models, also `safe`, where each rotated rect cost two calls. Cause: 22,000 free-angle projectiles in vsurrivor+towerdefense flushed one run per play (about 40,000 runs, no arrays), `end()` ~4.8 ms. Demo `--volley=20000` on Forward+: `end()` 5.0 → 3.7 ms under `safe` and 24 → 1.6 ms under `separate`, library median 8.2–8.3 → 6.4–6.5 and 26–27 → 4.3 ms. Pixels: quarter turns and mirrors unchanged; free angles differ from the rect path in a few pixels per frame where rounding meets an edge or texel boundary (Drawing). An indexed variant (four vertices per region) was measured and dropped: −3% `end()` under `safe`, +17% under `separate`. The demo gains `--volley` and a 20-frame free-angle fan in `--placements`.

## Risks & Mitigations

| Risk | Trigger | Effect | Mitigation |
|---|---|---|---|
| Relaxed binding checks | `experimental-threads` is a Cargo feature, so it is unified into the whole game build | The game's own misuse of Godot bindings from other threads is no longer caught at runtime | Documented in `pixelfx-godot`'s README; the library itself calls Godot only from the main thread and through `call_on_render_thread` |
| GPU cost unseen | Slow GPU, or many clears and copies | Upload batches stay within their CPU-timed cap but the GPU frame grows | The ceiling bounds the cap; `Stats` reports batch ms; GPU timestamps are a Future Improvement (Question 4) |
| Pinned bytes over budget | More distinct looks in use than the budget holds | VRAM above the budget | Allowed by design; logged once at warning level per occurrence and reported as `Stats::pinned_bytes`; the game raises the budget or uses fewer looks |
| Large in-flight canvases | Several very large effects bake at once (the 3200×2880 `core destroyed` set is ≈141 MiB uncropped for four layers) | In-flight VRAM up to `max_open_bakes` × the largest canvas, outside the budget | `max_open_bakes` (default 2 × workers) bounds it; `Stats::in_flight_bytes` shows it; the game lowers `max_open_bakes` |
| Worker starvation | Few workers (2 on an 8-thread machine) and long playing bakes | Short effects skip frames | The two-worker gate in Verification (Question 2); the minimum rises to 3 if it fails |
| Hung effect | An effect that never returns | One worker and one open-bake slot are lost until the game exits; the other workers continue | Not contained (Goal 8); `pixelfx check` runs every effect in development |
| Storm draw cost | Re-recording canvas items at ≈1,900 plays | Library time above the storm target | Measured before Stage 5 ends (Question 1) |
| Device loss | The GPU device is lost | Textures become invalid; effects stop drawing | Not handled (Non-Goal); resources are freed explicitly at shutdown |
| Golden re-approval | Stage 1 re-approves pixel goldens after the painter change | A broken effect could be accepted | Visual side-by-side check per category before blessing (item 4a); only Stage 1 may bless |

## Alternatives Considered

### Alternative A: Live cover, swapped to the sheet once baked

*   **Pros**: Every frame is shown even while the sheet bakes.
*   **Cons**: A second render path per effect, pixel parity needed at the switch frame, and live paint cost on the main thread during bursts.
*   **Reason for Rejection**: Rejected by author: streaming plays from the first ready frame, and skipped frames are cheaper than a second path.

### Alternative B: Pre-baking every combination ahead of the game

*   **Pros**: No runtime paint, no upload spikes during play.
*   **Cons**: In the PoC, 408 kind × radius × variant combinations took 3,075 MiB with four layers, and the worst first-use frame took 375 ms. Real fights used 9 sets (59 MiB).
*   **Reason for Rejection**: Rejected by author: memory grows with the product of look fields, and most combinations are never shown.

### Alternative C: Recolouring instead of rebaking (modulate tint or palette-index sheets)

*   **Pros**: An element change costs no bake.
*   **Cons**: A multiplicative tint cannot turn a fire ramp into a void ramp. Palette-index sheets need a fixed palette and snapping, and break under translucency and the unsnapped Light layer.
*   **Reason for Rejection**: Rejected by author: colour stays in the look. Light stored as intensity is deferred, not rejected (Non-Goals).

### Alternative D: Direct RenderingDevice calls from the main thread

*   **Pros**: No callable, no feature flag, and a new texture is usable in the same frame.
*   **Cons**: Godot 4.7.2 rejects `texture_update`, `texture_copy`, `texture_clear` and `free_rid` from the main thread under `--render-thread separate` (≈22,600 errors per run, nothing drawn). `texture_create` is unguarded, so calling it there races.
*   **Reason for Rejection**: Rejected by measurement (guard run, 2026-12-05): a library cannot choose the game's thread model.

### Alternative E: Batching several frames into one `texture_update`

*   **Pros**: 4× fewer upload calls.
*   **Cons**: Same cost (≈10 GB/s either way), plus strip textures and packing code. The budget can only be checked between batches.
*   **Reason for Rejection**: Rejected by measurement (upload run): the cost is bytes, not calls, so batching would add strip textures and packing code for no gain. (All of a game frame's ops still travel in one render-thread callable; that saves thread hops and does not merge uploads.)

### Alternative F: A fixed upload budget, in ms or bytes

*   **Pros**: Deterministic, and one constant to configure.
*   **Cons**: A main-thread ms budget is blind on the render-thread route, and it let a 77 MiB set through in one frame (18–19 ms batch). A fixed byte cap is tuned to one machine, and the game cannot tune it for its players' machines. The PoC's 1 ms cap made sheets 1.8 s late at 1,500 blasts/s.
*   **Reason for Rejection**: Rejected by author in favour of an adaptive byte cap: upload cost depends on the player's CPU, which the game cannot know, so the cap follows the measured cost; the price is a small controller (EMA, clamp, warm-up, item 16) instead of one constant.

### Alternative G: The shared global rayon pool, or a pool larger than `max(2, cores/4)`

*   **Pros**: No extra threads, and whole sets finish sooner (≈60 ms floor at 8+ threads).
*   **Cons**: More frames finish per game frame, so the frames after a burst got worse (15–20 ms intervals at 8–16 threads). A game `par_iter` would queue behind 50–260 ms bakes. Smaller pools have the opposite risk: at 2 threads (the default on an 8-thread machine) FIFO lost 18 of 146 short-effect frames; in that burst the long explosions were playing too, so in the two-lane queue they share the playing lane with the short effects and can still hold both workers. Whether two workers keep up is open; the two-worker gate in Verification decides.
*   **Reason for Rejection**: Rejected by measurement (burst run): at 4 threads the spike after a burst stayed under one 6.25 ms frame, while 8 or more threads caused 15–20 ms intervals and finished whole sets only ≈23 ms sooner (62 vs 85 ms).

### Alternative H: A deadline heap or a short-first bake queue

*   **Pros**: A deadline heap orders playing bakes by when each frame is due, which helps when more bakes are playing than there are workers. A short-first lane is a small change.
*   **Cons**: The heap needs a time base (game time from an injected clock, with pause and time-scale rules) and per-frame locking, for a benefit that was never measured; the measured loss (1 frame of each short effect behind long bakes) is fixed by the yield check, which the two lanes keep. Short-first uses size as a stand-in for urgency, so playing long effects can starve.
*   **Reason for Rejection**: Rejected in review (C16) in favour of the two-lane queue; the deadline heap stays a Future Improvement.

### Alternative I: Scaling existing sheets for growth and size changes

*   **Pros**: Fewer bakes on size changes.
*   **Cons**: Scaled pixel art loses its grid.
*   **Reason for Rejection**: Rejected by author: sheets are never scaled. Growth is painted in the frames, and a size change is a look change.

### Alternative J: Excluding silhouette effects, or a static or union shape per actor

*   **Pros**: Fewer bakes and no shape registry (exclusion), or bounded bakes per actor kind (static or union shape).
*   **Cons**: Exclusion drops heal, freeze, warp and disintegrate style effects. Static or union shapes drift from the live sprite, which shows on hit-flash and freeze.
*   **Reason for Rejection**: Rejected by author: the game registers shapes and chooses its own grouping.

### Alternative K: Invariant tests instead of pixel goldens, or per-channel tolerance goldens

*   **Pros**: Invariants survive painter changes without re-approval. Tolerance goldens accept small pixel changes without re-approval.
*   **Cons**: Invariants do not catch a logic change that keeps counts and layers but draws different pixels. Tolerance goldens need whole images again (489 MB before) and hide small regressions under the cap.
*   **Reason for Rejection**: Rejected by author: the fdlibm maths keeps output deterministic, so exact `.pixels` goldens stay the regression base. The painter change re-approves them once after a visual check; small look changes are accepted then, and not afterwards.

### Alternative L: Two repos (pixelfx and a separate Godot repo)

*   **Pros**: pixelfx stays engine-free in its own repo.
*   **Cons**: Every painter change needs a release and a version bump in both repos before the game sees it.
*   **Reason for Rejection**: Rejected by author: one workspace keeps painter, runtime and Godot code in one commit, and `pixelfx-godot` still compiles no engine-free crate it does not need (it does not depend on `pixelfx-effects`).

### Alternative O: Three crates, a separate painter crate, or moving the examples out

*   **Pros**: Three crates (examples inside `pixelfx`) means less restructuring. A painter crate would let a game take the painter alone. A separate gallery repo would make this repo smaller.
*   **Cons**: With the examples inside `pixelfx`, every game compiles all 244 effects and the CLI. Once the baker depends on `pixelfx`, nothing uses the painter without the runtime (C9). Moving or deleting the examples takes them away from authors and the repo's `pixelfx` Claude Code skill (`skills/pixelfx`, which teaches Claude Code to find, use and make effects; see README, "the skill").
*   **Reason for Rejection**: Rejected by author in favour of four crates: `pixelfx` (painter and runtime), `pixelfx-effects` (the 244 examples, CLI and wasm entry), `pixelfx-baker` and `pixelfx-godot`; the cost is the Stage 1 move.

### Alternative P: Keeping per-frame textures instead of sheets

*   **Pros**: No atlas, no repack, no uncropped canvas, and no sheet creation at completion; streaming already makes one texture per sheet frame and layer.
*   **Cons**: Up to frames × layers textures per sheet set (240 for a 60-frame four-layer set), so RID counts reach the thousands at storm load; consecutive draws use different textures, so Godot cannot batch them; every frame is its own `texture_2d_create`.
*   **Reason for Rejection**: Rejected in review: per-frame textures stay a streaming stage only (RS route), and finished sets become paged sheets, trading one creation per page for far fewer RIDs and batchable draws.

### Alternative Q: Time-based eviction (TTL)

*   **Pros**: Simple, and memory falls back when the game is idle.
*   **Cons**: It frees warm sheets while VRAM is plentiful (a buff that returns after the TTL rebakes) and keeps cold ones under pressure until they time out.
*   **Reason for Rejection**: Rejected by author: eviction only under budget pressure, least recently used first (Cache), frees exactly when memory is needed.

### Alternative R: A rayon pool for the workers

*   **Pros**: An existing crate with work stealing; the prototype used it.
*   **Cons**: A new dependency for a loop of a few threads; the global pool would share threads with the game's `par_iter`; a private pool still needs its own shutdown and per-thread clear handling.
*   **Reason for Rejection**: Rejected in review (C9) in favour of `std::thread` workers joined in `Drop`: no dependency, explicit lifetime.

### Alternative M: GDScript API, GDScript-authored effects, or watching node properties

*   **Pros**: Reach for GDScript-based games.
*   **Cons**: A second API surface, and Godot has no change signal for arbitrary properties, so watching them means polling every frame.
*   **Reason for Rejection**: Rejected by author: the library is Rust-only, and entities are Rust structs that call `set_look`.

### Alternative N: GPU-live effect layers

*   **Pros**: No bakes.
*   **Cons**: Instanced per-kind draws, per-tile lists and a summed GPU fire field mixed weapon colours wrongly, dropped list entries under load, and left shader work unbounded.
*   **Reason for Rejection**: Rejected by author: baking bounds GPU work at upload time, while GPU-live layers grow shader work with every live effect; the colour mixing and dropped entries above were found in proof-of-concept experiments (not recorded in this repo).

--------------------------------------------------------------------------------

## Non-Functional Requirements

**Reference machine:** AMD Ryzen 7 7800X3D (8 cores / 16 threads), RX 6900 XT, CachyOS, Wayland, Vulkan 1.4.363 (RADV NAVI21), 160 Hz with vsync forced on (frame intervals quantized to 6.25 ms). Every measurement in this design was taken on it, and every target below applies to it with the default worker count (`max(2, logical_cores / 4)` = 4 there) unless a target names another configuration.

*   **Performance (main thread):** painting costs 0 ms on the main thread. "Library time" is the main-thread time of `FxServer::tick` (bookkeeping, admission, uploads issued from the main thread, canvas updates); worker paint time is not part of it. 6.25 ms is one frame at the reference machine's 160 Hz.
    *   **Forward+ and Mobile (RD route):** in `--burst=20`, library time in the burst frame ≤2.5 ms (measured basis: 2.0 ms with the prototype and the first frame on a worker; 0.5 ms margin for the library's bookkeeping), and every later frame stays under 6.25 ms in total (measured ≤4.7 ms).
    *   **Compatibility (RS route):** uploads run on the main thread there, so library time in any frame of `--burst=20` ≤3.5 ms: the 2.5 ms above plus the 1 ms upload target. Pages cap a single sheet creation at 4 MiB (≈0.4–0.8 ms at the measured 0.1–0.2 ms/MiB), down from 3.8–4.7 ms for a whole 4-layer set.
    *   **Storm (`--storm=1900`, both routes):** not slower than the baseline: library time ≤1.55 ms per frame (the PoC's effect CPU), render CPU ≤0.52 ms and GPU ≤0.67 ms per frame, read from Godot's frame profiler. **Status (RD, 2026-12-07): met.** Render CPU 0.125 ms, GPU 0.377 ms, library median 0.61 ms, max ≤1.03 ms over the storm phase (`docs/measurements/2026-12-06/stage5.md`, Storm render fixes); after the paint-ahead bound, storm-phase max 0.85–1.34 ms over 3 runs, whole-run max (ramp included) 1.43–2.39 ms, down from 9.1–10.5 ms (stage5.md, "Paint-ahead bound A/B").
*   **Performance (render thread):** one upload batch per game frame, bounded by the adaptive byte cap (target 1 ms). No batch over 4 ms in the burst and storm workloads on the reference machine (8 MiB measured at 3.1–3.5 ms).
*   **Memory:** resident sheet bytes stay under the VRAM budget except when pinned bytes alone exceed it, which is logged once at warning level per occurrence and shown in stats. Peak during a bake includes the uncropped canvas (733 MiB uncropped vs 349 MiB cropped in the guard storm; finished sheets of packed drawn boxes hold 168 MiB in `--storm=1900`, down from 989 MiB, and 133 MiB at the end of `--burst=20`, down from 740 MiB), so only `max_open_bakes` bakes hold a canvas at once: in-flight VRAM is at most `max_open_bakes` × the largest canvas, reported as `Stats::in_flight_bytes` and kept out of the eviction budget.
*   **Thread safety:** all effect state is `Send`. Effects run inside `catch_unwind`, which requires `panic = "unwind"` (item 11); hangs, stack overflow and allocation failure are not contained (Goal 8). The library requires gdext `experimental-threads`, which relaxes binding thread checks for the whole game build. This is documented in `pixelfx-godot`'s README.
*   **Renderers and thread models:** Forward+ and Mobile through RenderingDevice, Compatibility through RenderingServer. Tested: Forward+ under `--render-thread safe` and `separate`, and Compatibility. Mobile uses the same RD code as Forward+ and `unsafe` the same ops as `separate`; both are expected to work and are untested.
*   **Rollout:** the painter change alters effect pixels once. Stage 1 re-approves the exact `.pixels` goldens after a visual side-by-side check; strict identity with the old output is not required, only that the effects still look right. From then on the goldens are the exact regression base. This replaces the earlier plan in `concepts_brief.md` to replace pixel goldens with tolerance goldens or invariant tests and to drop the fdlibm maths. The game `vsurrivor+towerdefense` replaces its prototype (`fxbake.rs`, `fxneeds.rs`, `rust/src/pixelfx/`) with the crates in its own follow-up branch. Rollback is the prototype branch, which stays unchanged. CI changes once: the gallery workflow follows the Stage 1 move (item 1b), approved by the repo owner in review on 2026-12-05.
*   **Security & privacy:** none. No file or network I/O and no user data; the only output is log messages through Godot's logger.

--------------------------------------------------------------------------------

## Additional Resources

*   **Measurements (committed with this design):** [`docs/measurements/2026-12-05/`](../measurements/2026-12-05/) holds the six reports `guard.md`, `upload.md`, `burst.md`, `canvas.md`, `compat.md` and `rsfwd.md` (question, method, machine, results), their prototype patches (`*.patch`), and `painter.md`, the painter benchmark taken from `concepts_brief.md`. Every report names the reference machine. Raw run data (about 155 MB of CSVs and screenshots) stays author-local in `~/.local/share/pixelfx-godot/measurements-2026-12-05/*-data/`; the reports quote the numbers this design uses.
*   **Decisions:** every decision this design relies on is stated where it is used. `concepts_brief.md` was the drafting input and is not committed; nothing here depends on its numbering.
*   **Author-local, not in this repo:** the prototype (`vsurrivor+towerdefense`, branch `feature-fx-bake`, files `rust/src/{fxbake.rs,fxneeds.rs,vfx.rs,pixelfx/}`), its art rules (`art/PIXEL.md` there) and the proof-of-concept layers report (`layers_report.md`, branch `proof-of-concept`). The design quotes what it uses from them.
*   **Repository contracts:** the `EGM.md` files ([root](../../EGM.md), one per source folder). They are committed together with this design, before Stage 1, because item 32 edits them.

## Future Improvements

*   **Light as intensity:** R8/RG8 Light with draw-time hues, so element changes rebake only colour layers.
*   **Pooled textures:** reuse freed textures of equal size to cut creation work in bursts.
*   **GPU time in the budget:** feed GPU timestamps into the adaptive cap where RenderingDevice exposes them.
*   **Deadline ordering in the playing lane:** order playing bakes by when their next frame is due, in game seconds from the summed `tick` dt. Add it if a run with more playing bakes than workers shows missed frames.
*   **Demote instead of cancel:** an unpinned bake moves to the back of the later lane instead of being cancelled, so a look that returns soon resumes. Add it if `Stats::wasted_bakes` shows looks returning within seconds.
*   **Stronger readiness before switching spawns:** switch new spawns to the new look only once its first few frames are resident, not just the first. Add it if the two-worker gate or the burst run shows new looks stuttering right after the switch.
*   **Sim step apart from paint:** step a sim's state on one worker and paint its frames on several. Add it only if profiling shows paint, not stepping, dominates long sim bakes.
*   **Per-layer cache keys:** key each layer separately, so a look change that touches only colour layers keeps the Light sheet. Add it together with Light as intensity.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

The work runs in six stages. Each stage ends green (`cargo build --workspace`, `cargo test --workspace`, `cargo clippy --workspace -- -D warnings`, and `pixelfx check`) before the next starts. Stage 1 is the only stage that may re-approve pixel goldens (item 4a); any later golden change is a regression.

### Target Files to Create/Modify

#### Stage 1: Workspace and painter

##### 1. `Cargo.toml` (Modify)

*   **Type / Scope**: Build configuration.
*   **Proposed Changes**: Keep the root package `pixelfx` (edition 2021) as the painter and effect runtime library: drop its `[[bin]]` and `cdylib`/wasm setup, which move to `pixelfx-effects`, and move its `miniz_oxide` dependency (used only by `cli/png.rs`) and the wasm32 `wasm-bindgen = "=0.2.128"` dependency there too. Add `[workspace] members = ["crates/pixelfx-baker", "crates/pixelfx-effects", "crates/pixelfx-godot", "crates/pixelfx-godot/demo/rust"]` (the demo is a member so `cargo build --workspace` and clippy keep it compiling; Cargo rejects a member path that does not exist, so each member is added in the stage that creates its crate and Stage 1 lists only `crates/pixelfx-effects`), `resolver = "2"`, and `[workspace.dependencies]` for `godot = { version = "0.5.6", features = ["api-4-7", "experimental-threads"] }`. `pixelfx` ends with no dependency. In the same Stage 1 commit `src/lib.rs` drops `#[path = "fx/index.rs"] pub mod fx;` and `pub mod wasm;`, leaving `pub mod core;` (item 21 adds the root re-exports in Stage 4).

##### 1a. `crates/pixelfx-effects/` (Create, moved from `src/fx/`, `src/cli/`, `src/main.rs`, `src/wasm.rs`, `tests/`; `gallery/` stays at the repo root)

*   **Type / Scope**: Rust package, edition 2021, depends on `pixelfx` and `miniz_oxide`. Library `pixelfx_effects` plus binary `pixelfx` (name unchanged) and the `cdylib` for the wasm gallery.
*   **Proposed Changes**: `git mv` of the effect folders, CLI, wasm entry and tests. `gallery/` (static web assets) stays at the repo root, so `gallery/app.js:5` and the `/gallery/` URL of `pixelfx serve` keep working. The effect catalog (`fxlib`) moves with them. `crates/pixelfx-effects/src/lib.rs` holds `#[path = "fx/index.rs"] pub mod fx;`, `#[cfg(target_arch = "wasm32")] pub mod wasm;`.
    *   **Path rewrite:** one literal replacement `crate::core::` → `pixelfx::core::` over every moved file (509 uses in 268 files, excluding the two `$crate::core::` uses below: effects, category `_lib.rs` helpers, `wasm.rs:15–23`). It also covers the generator templates, so new output uses the new path: `new.rs:71` (`use crate::core::*;` in an emitted effect) and `index.rs:39` (`use crate::core::fx::Effect;` in the emitted registry). The two `$crate::core::Meta` uses in the `transitions/_lib.rs:21,33` macro get their own rule, applied before the literal replacement (which would otherwise produce `$pixelfx::core::Meta`): they become `::pixelfx::core::Meta`, because `$crate` now names `pixelfx_effects`. `$crate::fx::…` (`transitions/_lib.rs:25`) stays. The CLI's `pixelfx::fx::` (`fxlib.rs:317`, `index.rs:11`, `montage.rs:19`) becomes `pixelfx_effects::fx::`; its `pixelfx::core::` imports stay valid. Unchanged: the `hash!`/`rand!`/`rng!` macros (`math.rs:247–257`) and the `rig.rs:165–172` macros, which expand to `$crate::core::…` inside `pixelfx`, and every `super::` import in `src/core`, since the painter stays in `pixelfx`.
    *   **Tests that need the effects:** `src/core/bake.rs:128–134` (`each_seed`, iterating `crate::fx::all()`) and its two callers `layers_hold_what_the_sheet_holds` and `meta_lists_the_layers_drawn` move to `crates/pixelfx-effects/tests/bake.rs`, since `pixelfx` can no longer see the effects. Their helper `each_frame` (`bake.rs:106`) moves with them and reaches two private items, which `pixelfx` exposes: `Bake::fade(&self) -> bool`, a getter for the private `fade` field (`bake.rs:14`, read at `bake.rs:118`), and `render::instance` (`render.rs:99`), which goes from `pub(super)` to `pub`. `bakes_a_layer_an_option_paints_on_unlisted` and `on_sorts_pixels` use synthetic effects and stay.
    *   **One root, paths from the repo root:** `fxlib::root()` (`fxlib.rs:88`) becomes `$PIXELFX_ROOT`, else the workspace root (`CARGO_MANIFEST_DIR/../..`), and `fx_dir()` becomes `<root>/crates/pixelfx-effects/src/fx`. `README.md`, `docs/CATALOG.md`, `gallery/`, `dist/`, `records/` and `sheets/` stay under the root. Every path the CLI prints or generates is written from the repo root: `index.rs:32` (registry header), `index.rs:182` (CATALOG intro), `index.rs:206` (`-> crates/pixelfx-effects/src/fx/index.rs`), `new.rs` messages. **Golden harness (`tests/golden.rs`):** two constants replace `REPO` (`golden.rs:22`): `CRATE = env!("CARGO_MANIFEST_DIR")` (the effects crate, where the tests now live) finds the cases (`golden.rs:31`, `CRATE/tests/golden`); `ROOT = concat!(env!("CARGO_MANIFEST_DIR"), "/../..")` (the workspace root) is the source of the `src/fx` copy (`golden.rs:89`, now `ROOT/crates/pixelfx-effects/src/fx`, copied to `$PIXELFX_ROOT/crates/pixelfx-effects/src/fx`), the `PIXELFX_ROOT` of non-sandbox cases (`golden.rs:104`) and the report path (`golden.rs:60`, `ROOT/target/golden-report.txt`, the shared workspace target). The text goldens that contain the old path (`tests/golden/{index,new_exists,new_loop,new_oneshot}`: `stdout`, `stderr`, `files/root/README.md`, `files/root/docs/CATALOG.md`, `input/README.md`, and the `files/root/src/fx/` tree, which moves to `files/root/crates/pixelfx-effects/src/fx/`) are edited by hand in the Stage 1 commit, changing only that path, and reviewed in the diff; text goldens are still never blessed.
    *   **Wasm name:** `build_gallery.rs` builds with `-p pixelfx-effects`, reads `target/wasm32-unknown-unknown/release/pixelfx_effects.wasm` (`build_gallery.rs:113`), and runs `wasm-bindgen --out-name pixelfx`, so the output stays `pixelfx.js` / `pixelfx_bg.wasm` and `build_gallery.rs:26,142` and `gallery/app.js:5` are unchanged.

##### 1b. `.github/workflows/gallery.yml` (Modify; approved CI change)

*   **Type / Scope**: CI workflow. The only CI edit in this design; it lands in the same commit as the move in item 1a.
*   **Proposed Changes**: `cargo build --release` becomes `cargo build --release -p pixelfx-effects`. The binary still lands in the workspace `target/release/pixelfx`, and with the repo-root rule of item 1a `pixelfx check`, `pixelfx build-gallery` and the `dist/gallery` upload path stay as they are. No other step changes.

##### 2. `src/core/math.rs` (Modify)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `Rng` changes from `Rc<Cell<u32>>` to `Arc<AtomicU32>` with `Ordering::Relaxed`, keeping mulberry32, the `>>> 0 || 1` seed rule and shared state on `clone()`. Add `Rect { x, y, w, h }` (i32), used by `Frame::drawn_box` and by the baker. Test: two clones of one `Rng` draw one interleaved sequence (`a.next(), b.next()` equals the first two values of a fresh `Rng` with the same seed), and an `Rng` moved to another thread continues the sequence.

##### 3. `src/core/fx.rs` (Modify)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: Add `Frame::drawn_box(layer) -> Option<Rect>` (union of written pixels) for cropping (the baker narrows it per layer to the alpha > 0 box after the post-paint hook), and `PostPaint = Arc<dyn Fn(Layer, &mut [u8], u32, u32) + Send + Sync>` (layer, its RGBA8 bytes, width, height) as the optional post-paint hook type. Add `ShapeId(u32)`, the id of a game-registered actor shape, used by the baker's look key (item 13) and `Shape`.

##### 4. `src/core/painter.rs` (Modify)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: Port the prototype's fast paths from `~/.herdr/worktrees/vsurrivor+towerdefense/feature-fx-bake/rust/src/pixelfx/painter.rs` (author-local, see Additional Resources) into the crate painter, keeping every public signature, since all 244 effects call them. The prototype's primitives are `pub(crate)`, take constant colours and alphas, and only translate (no rotation, mirror or clip); the crate's take `ColorArg2`/`NumArg2` closures of the shape's own coordinates and work under `place(x, y, flip, angle)` and the clip box. So the merge is a fast path inside each primitive, not a body swap:
    *   **When the fast path applies:** the transform is axis-aligned (`sn == 0`, `cs == ±1`; mirroring is fine) and the arguments are constants. `ColorArg2`, `NumArg2`, `ColorArg1` and `NumArg1` gain `fn constant(&self) -> Option<_>` (`Some` for `u32`/`f64`, `None` for closures), so the check costs nothing at run time. The fast paths respect the clip box through the existing `index`/`bounds` clamp.
    *   **Otherwise** the primitive keeps its current per-pixel algorithm unchanged (rotated effects, closures of `d`/angle). Those pixels do not change.
    *   **Per primitive:** `disc` with constants: row spans (`disc_rows`) with no `atan2` per pixel, plus the prototype's 64-slot blend memo (`seen`, colour under → blended result). `glow`, `glow_ring`, `glow_line`: screen-space already, so the prototype's row culling (`reach`, `span`) applies under any transform. `circle`, `ring`, `line`, `poly`: the prototype's span and scanline fills for constants under an axis-aligned transform.
    *   **Dirty-rect clear:** `clear_frame` clears only the union of `Frame::drawn_box` (item 3) per layer instead of the whole buffer.
    *   Painter keeps f64 maths and calls the existing `js::` fdlibm functions; `src/core/js.rs` is not changed. The painter benchmark of `docs/measurements/2026-12-05/painter.md` is rerun on the crate painter after the merge and its result added there; the merged painter must reach at least the prototype's per-call speed on constant `disc`, `glow` and `ring`.

##### 4a. `tests/golden.rs` (Modify), `tests/golden/**/*.pixels` and whole-image goldens (Re-approve)

*   **Type / Scope**: Integration test harness and golden data. Moves with the tests in item 1a.
*   **Proposed Changes**: Add `GOLDEN_BLESS=1`: instead of comparing, the harness rewrites each image golden from the current output (`.pixels` files get the new size and SHA-256; whole images are replaced). Text, stdout, stderr and exit codes are still compared, never blessed. Exact comparison and the ±1 rule for whole images stay as they are.
*   **Visual check before blessing**: render one contact sheet per category with `pixelfx sheets <category>` on the parent commit and on the Stage 1 tree, and review them side by side. Accept when effects keep their shape, colours, timing and layers; small changes in edges and falloff from the new algorithms are fine. Any effect that looks broken blocks the bless and is fixed first. Then run `GOLDEN_BLESS=1 cargo test --test golden` and commit the new goldens in the same commit as the painter change.

Items 5–8 of earlier drafts (moving the painter and maths into a separate crate) were removed with that crate (C9); the numbering is kept so references stay valid. `bake.rs`, `render.rs` and `js.rs` stay where they are in `src/core/`. Paths under `src/fx/`, `src/cli/`, `src/wasm.rs` and `tests/` in items after 1a mean their location after the move, under `crates/pixelfx-effects/`.

#### Stage 2: `Send` effect state

##### 9. `src/core/fx.rs` (Modify)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `trait Sim: Send`. `Effect::create` (`fx.rs:299`) keeps returning `Box<dyn Sim>`, which is `Send` once `Sim: Send`; the same holds for `FxInstance.sim` and `chain()`. The 132 effect `create` functions need no edit. `FxInstance` becomes `Send`. `Meta` gains, all defaulted in `Meta::DEFAULT`: `geometry: Option<fn(&Opts) -> Geometry>` with `Geometry { size, origin, frames }`, used to size the canvas from the look; `layers_fn: Option<fn(&Opts) -> &'static [Layer]>` with `Meta::layers_for(&self, &Opts) -> &'static [Layer]` (falls back to `layers`; result in `Layer::ALL` order); `steps: &'static [(&'static str, Step)]` with `enum Step { Num(f64), Ramp(u8) }` (default empty: numbers rounded to whole units, ramps to 8 levels); `placements: Placements` (bit set of `Frame`/`Strip`, default `Frame`); `free_angle: bool` (default false; see Goal 4); `variants: u8` (default 1). `FxInstance` gains `seek(t)` for instances without a sim (debug-asserts there is none): it sets `t` directly, which is valid because a draw-only effect is a pure function of `t`.

##### 9a. `src/core/bake.rs` (Modify)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `Bake::layers()` returns `meta.layers_for(&options)` of the resolved options. The iterator yields exactly those layers; the "plus any other this frame drew on" rule is removed. `step` records the first layer it finds drawn but unlisted (`Bake::unlisted() -> Option<Layer>`); the CLI reports it as an error with exit code 1, the adapter as `BakeError::UnlistedLayer`. Add `Bake::frame_at(i)` for draw-only effects: computes `t` by adding `1/fps` `i` times (the same float sum `step` reaches, so frames stay bit-identical to sequential baking and the goldens), calls `seek(t)`, then paints and fades like `step`. The test `bakes_a_layer_an_option_paints_on_unlisted` becomes: `STRAY` defines `layers_fn` returning `[Base, Front]` when `stray > 0`, and a variant without it fails with `unlisted() == Some(Front)`. `fxlib.rs:543` and `wasm.rs:246` doc comments follow.

##### 10. `src/core/sim.rs`, `src/core/chain.rs`, `src/core/rig.rs`, `src/fx/{explosions,ice,nature,shadow}/_lib.rs`, `src/fx/scifi/_lib.rs`, `src/fx/scifi/{energy-core,force-field,laser-grid,scanner,tractor-beam}.rs`, `src/fx/weather/_lib.rs` (Modify)

*   **Type / Scope**: Runtime and effect library code.
*   **Proposed Changes**: Every stored closure becomes `Send`: `Box<dyn Fn(f64) -> f64>` → `Box<dyn Fn(f64) -> f64 + Send>` in `ParticlesOpts::ground`, `Particles::ground`, `BitsOpts::ground`, `Bits::ground` (`sim.rs:78,91,514,520`), `CueNum::F` (`chain.rs:13`), `Rocks::ground` (`explosions/_lib.rs:292,295`), `Panes::ground` (`ice/_lib.rs:171,176`), `Drops::ground` (`nature/_lib.rs:495,500`) and the shadow `floor` fields (`shadow/_lib.rs:309,330,523,528`). Closures passed to them capture only `Send` data; a capture of an `Rc` becomes an `Arc`. `Rc<dyn Fn(f64) -> f64>` → `Arc<dyn Fn(f64) -> f64 + Send + Sync>` in `GhostsOpts::ground` and `Ghosts::ground`. Cached `Rc<…>` values handed out by thread-local caches (`force-field.rs:cached_shell`, `weather/_lib.rs:field`, `rig.rs:posed`) become `Arc<…>`. The thread-local caches stay one per worker (item 10a). Effect paths mean their location after the Stage 1 move (see the note after item 4a).

##### 10a. `src/core/rig.rs`, `src/fx/lightning/_lib.rs`, `src/fx/scifi/force-field.rs`, `src/fx/weather/_lib.rs` (Modify)

*   **Type / Scope**: Effect runtime and effect library code. Panic safety and memory bounds for thread-local state.
*   **Proposed Changes**:
    *   **Scratch reset on entry.** Lightning `Grid` gets `reset()`: zero every cell listed in `hit`, then clear `hit`. Both `GRID.with_borrow_mut` sites (`_lib.rs:203,250`) call it before marking. Rig `Grid` gets `reset()`: zero the cells listed in `touched` the way `finish` (`rig.rs:1021`) does, clear `touched`, and set `clip_body = clip_weapon = false` and `only_part = 0`. `posed` (`rig.rs:1295`) and `posed_parts` (`rig.rs:1372`) call it before `render`. After a clean draw the lists are already empty, so the cost is one length check.
    *   **Cache caps.** `SHELLS` (`force-field.rs:318`) empties itself past 64 entries and `FIELDS` (`weather/_lib.rs:482`) past 32 (about 4 MiB per thread at the default 256×128 field), in the same way as rig `CACHE` empties past 6,000 (`rig.rs:1298`). `ROW` is a single row and stays as it is.
    *   **Tests.** Unit tests next to each grid: mark cells and set the flags without finishing (an interrupted draw), then draw an effect (lightning) or a pose (rig) and assert the result equals the same draw on a fresh thread.
    *   **Removed from earlier drafts:** `pixelfx::clear_caches`, `register_cache_clear`, `pixelfx_effects::register()`, the baker's clear generation and `FxServer::clear_caches`.

#### Stage 3: `pixelfx-baker`

##### 11. `crates/pixelfx-baker/Cargo.toml`, `crates/pixelfx-baker/src/lib.rs` (Create)

*   **Type / Scope**: Rust library, edition 2024, depends on `pixelfx` only.
*   **Proposed Changes**: Declares `effect`, `look`, `cache`, `queue`, `budget`, `upload`, `baker`, `stats`, and re-exports the public types. `#[cfg(panic = "abort")] compile_error!("pixelfx-baker contains effect panics with catch_unwind and needs panic = \"unwind\"");` so a game profile with `panic = "abort"` fails at build time instead of crashing on the first effect panic.

##### 12. `crates/pixelfx-baker/src/effect.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `EffectId`, `Plan { size, origin, frames, fps, looping, layers }`, `BakeError { UnlistedLayer(Layer), Panicked(String), InvalidPlan(String) }`, `plan(effect, look, variant)` and `start(effect, look, variant) -> Bake` as in the Technical Plan. `start` builds the `Bake` (item 9a) from `look.opts(effect)` with seed offset `variant`; the scheduler then calls `step` in order for sim effects and `frame_at(i)` for draw-only ones. After each frame, `Bake::unlisted()` turns into `BakeError::UnlistedLayer`. Effects that call `o.actor()` get the look's `Shape::actor`.

##### 13. `crates/pixelfx-baker/src/look.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `EffectLook`, `LookValue` and `EffectLook::new`/`opts` as in the Technical Plan. Rounding helpers: `step(value: f64, step: f64) -> i32`, `RampLevels` (ramp colours quantised to N levels per channel, N from `Step::Ramp`). `ShapeId` comes from `pixelfx` (item 3). `CacheKey { effect: EffectId, look: EffectLook, variant: u8 }` with derived `Hash + Eq`, used directly as the cache map key.

##### 14. `crates/pixelfx-baker/src/cache.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `Cache` with `HashMap<CacheKey, Entry>`, `Entry { state: Baking{painted, uploaded} | Resident | Failed(BakeError), bytes, pins: u32, set: SetId }`, `pin`, `unpin`, a `last_used: u64` tick per entry (eviction picks the released entry with the smallest), `evict_to(budget_bytes) -> Vec<SetId>`. `pins` counts attachments whose current look is this key plus live plays on it; bakes add none. When `unpin` brings a `Baking` entry to 0, the baker cancels it. Pinned entries are never evicted. Failed entries stay as tombstones for the life of the cache: never retried, never evicted, no bytes.

##### 15. `crates/pixelfx-baker/src/queue.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `TwoLaneQueue`: `Mutex<(VecDeque<Job>, VecDeque<Job>)>` (playing, later) plus `Condvar`, `Job { key, next_frame }`. `push_later(job)`, `mark_playing(key)` (moves the job to the back of the playing lane, or records it so the bake joins that lane when requeued), `pop() -> Job` (playing first), `playing_waiting() -> bool` (the yield check, one atomic load), `requeue_front(job, lane)`, `cancel(key)`. A manual step mode (`BakerConfig::workers = 0`, `Baker::step()` paints one frame on the calling thread) makes order tests deterministic.

##### 16. `crates/pixelfx-baker/src/budget.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `AdaptiveBudget { cap, floor, ceiling, target_ms, ema_ms_per_mib, samples }`. `admit(bytes, admitted_this_frame: bool) -> bool`: true when `bytes` fits the remaining cap, or when nothing was admitted yet in this game frame (the one progress exception); there are no op kinds. `observe(batch_ms, batch_bytes)`: batches under 64 KiB are ignored (timer noise); the sample `batch_ms / MiB` is clamped to at most 2× the current EMA, then `ema = 0.8·ema + 0.2·sample`; the first 8 counted batches only seed the EMA and leave the cap at its start value; after that `cap = clamp(target_ms / ema, floor, ceiling)`. `cap()` and the last `batch_ms` go to `Stats`. Defaults: RD 8 MiB start, 1 MiB floor, 32 MiB ceiling; RS route 2 MiB start, 256 KiB floor, 8 MiB ceiling; target 1 ms. All overridable in `BakerConfig`.

##### 17. `crates/pixelfx-baker/src/upload.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `Uploader` trait (`needs_cpu_atlas`, `max_texture_size`, `max_page_bytes`, `create`, `frame`, `complete`, `page`, `region`, `free`, `flush`) as in the Upload section, `SetId`, `TextureRef(u64)`, `LayerPixels { layer, bytes: Arc<[u8]>, w, h, drawn }`, `Region { texture, rect, at }`, `SheetLayout`/`SheetPage`/`SheetCell` with `SheetLayout::pack` and `PAGE_WIDTH` = 1024, `UploadError { TooLarge, Device(String) }`, `FlushReport { batch_ms: Option<f64>, bytes }`, and `atlas_pages(frames, cell, max_texture_size, max_page_bytes) -> Result<Vec<PageLayout>, UploadError>`, which lays out only the RD canvas grid.

##### 18. `crates/pixelfx-baker/src/baker.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `Baker<U: Uploader>` owning the cache, queue, budget, the worker threads (`std::thread::Builder`, `max(2, logical_cores / 4)`, `BakerConfig::workers` to override) and a `std::sync::mpsc` channel of finished frames. `request(effect: &'static Effect, look, variant) -> CacheKey`, `pin`, `unpin`, `mark_playing(key)`, `tick() -> TickReport` (drain channel, admit within budget, call uploader, flush, observe, evict), `frame_ready(key, index) -> bool`, `shutdown()` (sets the flag, `notify_all`, joins every `JoinHandle`). **Open-bake slots:** `BakerConfig::max_open_bakes` (default 2 × workers) bakes may hold a canvas (RD) or frame `Arc`s (RS) at once. A queued bake gets its canvas only when it takes a slot; the most urgent waiting bake takes the next free one, and a slot frees when its bake completes, fails or is cancelled. This also bounds the finished-frame channel to the frames of open bakes. In-flight canvas bytes are reported as `Stats::in_flight_bytes`, are not counted against the VRAM budget and never trigger eviction. Workers loop: wait on the queue `Condvar`; take the most urgent job that holds or can take a slot; paint each frame in `catch_unwind(AssertUnwindSafe(..))`, then run `BakerConfig::post_paint` (if set) on each colour layer's bytes inside the same `catch_unwind`, never on Light. Sim bakes keep one `Bake` per bake and check `playing_waiting()` between frames.

##### 19. `crates/pixelfx-baker/src/stats.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `Stats { resident_bytes, pinned_bytes, in_flight_bytes, open_bakes, cpu_atlas_bytes, budget_bytes, queue_depth, hits, misses, evictions, rebakes_after_eviction, failed, upload_cap_bytes, worst_batch_ms, wasted_bakes, look_changes, route }`.

##### 20. `crates/pixelfx-baker/tests/{cache.rs,queue.rs,budget.rs,baker.rs}` (Create)

*   **Type / Scope**: Unit and integration tests with a `FakeUploader` that records ops and reports a configurable ms per MiB.
*   **Proposed Changes**: Cache: pinned entries survive eviction; LRU order; tombstones block retries and survive `evict_to(0)`; two equal rounded looks give one key. Queue (manual step mode): playing lane before later lane; each lane in its order; a sim bake yields at the next frame boundary when a playing job arrives and resumes afterwards; cancel removes jobs. Budget: at a constant 0.2 ms/MiB the cap is within 10% of 5 MiB after 30 counted batches; one 20× outlier batch moves the cap by less than 25%; batches under 64 KiB and the first 8 batches leave the cap unchanged; the cap stays within `[floor, ceiling]`; an op larger than the cap is admitted only when nothing else was admitted in that game frame. Baker: a panicking effect yields `Failed` and no crash; a cancelled bake frees its set and its slot; with `max_open_bakes = 2`, 10 requests never have more than 2 canvases created at once, and in-flight bytes never evict a released entry; 20 requests in one tick: per game frame the admitted bytes stay within the cap, except a game frame whose only admitted op is the progress exception; in manual step mode, frames of a playing bake are painted before those of a non-playing one. Effect (`effect.rs`, against two synthetic effects): `EffectLook::new` rounds numbers to their step and ramps to `RampLevels` levels, drops unknown keys, and `opts()` round-trips; `plan` follows `meta.geometry` and `layers_for`; an unlisted layer gives `UnlistedLayer`. Stats: each counter moves on the event it names (hit, miss, eviction, rebake after eviction, failure, in-flight and pinned bytes). Over budget: pinned bytes above the budget log exactly once per occurrence. Shutdown: `shutdown()` with a sim bake mid-frame returns after joining every worker. Step mode: `Baker::step()` paints exactly one frame.

#### Stage 4: Effect metadata and actor shapes

##### 21. `src/lib.rs` (Modify)

*   **Type / Scope**: Crate root of `pixelfx`.
*   **Proposed Changes**: Re-exports `core::{Bake, Actor, Anchors}` at the crate root, so the baker, `pixelfx-effects` and games use `pixelfx::Bake`. Also re-exports `Rect`, `ShapeId` and `Placements`. No cargo features.

##### 22. `src/core/actor.rs` (Modify)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `Actor.mask: &'static Mask` → `Arc<Mask>` and `Actor.pixels: Option<&'static [u32]>` → `Option<Arc<[u32]>>`, so game masks need no leak; the stock actors build theirs once in a `LazyLock`, and `Opts::actor` clones are refcount bumps. Add `Actor::from_mask(mask: Mask, pivot: [f64; 2], anchors: Option<Anchors>) -> Actor` with `Anchors { k, head, chest, eyes }`. Without anchors they are derived with the stock 1× proportions: `k = h / H1` (H1 the stock 1× height), `head = [0, y]`, `chest = [0, y + 11·k]` (the stock 1× chest offset scaled), `eyes = None`. Effects read `.k` 140 times as the actor's scale, so a mask twice the stock height paints like the 2× actor. There is no global registry in `pixelfx`. Test: `from_mask` of the stock 1× mask without anchors gives the stock 1× actor's `k`, `head` and `chest`.

##### 23. `crates/pixelfx-effects/src/fx/{explosions/small-explosion,projectiles/bullet-tracer,projectiles/laser-bolt,projectiles/plasma-shot}.rs` and the effects item 23a flags (Modify)

*   **Type / Scope**: Example effect metadata.
*   **Proposed Changes**: Scope: what the demo and its E2E runs need, nothing more. `small-explosion` gets `meta.geometry` from its `size` option (canvas grows with it) and `steps: [("size", Num(0.1))]`; it is the storm and burst blast. `bullet-tracer` (`length`), `laser-bolt` (`length`) and `plasma-shot` (`size`) get `meta.geometry` from that option, a step of 1 art px for it, and `free_angle: true`, since projectiles aim at any target; they are the burst's aimed effects. Every effect `pixelfx check` (item 23a) flags gets `meta.layers_fn`. All other effects, including the other 19 with a size option, keep fixed canvases and default metadata until a game needs them. Ring-like effects paint the ring themselves with the radius as a look field. Games that want an example effect depend on `pixelfx-effects` themselves.

##### 23a. `crates/pixelfx-effects/src/cli/check.rs` (Modify)

*   **Type / Scope**: CLI check.
*   **Proposed Changes**: The layer check runs per look, not only with default options: defaults over the existing seeds, plus for each option in `meta.options` its minimum and maximum (numbers), both values (flags) or every listed value (choices), one option changed at a time. For each look it compares the drawn layers with `meta.layers_for(&opts)`: drawing on an unlisted layer is an error; a listed layer unused on all seeds stays a note, as today. `pixelfx check` must pass for all 244 effects before Stage 4 ends, so every effect that fails gets its `layers_fn` in item 23.

#### Stage 5: `pixelfx-godot`

**Route decision (measured 2026-12-05, `rsfwd`).** The RS route was run on Forward+ with the prototype and failed: even with the first frame painted on a worker and sheet bytes charged one layer at a time, the burst exceeded the 4 ms batch limit (5.2–6.3 ms), because one 35.2 MiB layer sheet (3200×2880 `core destroyed`) must be created in a single `Image::create_from_data` + `texture_2d_create`. `separate` does not help: on RD-based renderers Godot 4.7.2 runs `texture_2d_create` on the calling thread. So Forward+ and Mobile use the RD route (item 26) and Compatibility uses the RS route (item 27); the route is chosen automatically, with `FxConfig::route: Option<Route>` to force one for testing. The report and patch are in `docs/measurements/2026-12-05/` (Additional Resources).

##### 24. `crates/pixelfx-godot/Cargo.toml`, `crates/pixelfx-godot/src/lib.rs` (Create)

*   **Type / Scope**: Rust library, edition 2024, depends on `godot` (workspace, with `experimental-threads`), `pixelfx-baker`, and `pixelfx` (runtime, `Actor`). It does not depend on `pixelfx-effects`, so a game with its own effects compiles none of the 244 examples.
*   **Proposed Changes**: Declares `server`, `rd`, `rs`, `draw`, `shapes`. Re-exports `FxServer`, `FxConfig`, `Handle`, `PlayId`, `TargetSetId`, `Placement`, `Rotation`, `Mode`, `Shape`, `AttachError`, `PlacementError`.

##### 25. `crates/pixelfx-godot/src/server.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `FxServer` (main thread only, `!Send`) with the signatures of Game-facing API, Types, and `Drop` that cancels bakes, joins the pool and frees all RIDs. An attachment stores its effect, current key, target set and the variant it pinned; the server keeps the per-look variant counters; a play stores its key, placement and spawn time, pins its key on spawn and unpins it when it ends. `set_look` pins the new key and unpins the old one once the new set's first frame is resident. A `spawn` on an evicted or failed key re-requests (evicted) or draws nothing (failed). Chooses the RD uploader when `RenderingServer::get_rendering_device()` is `Some`, else the RS uploader. VRAM budget: `FxConfig::vram_budget_bytes` (default 512 MiB). Look churn: when a bake is cancelled before its first frame because its attachment changed look again, `Stats::wasted_bakes` counts it and the first such cancel per handle logs a warning. **Engine-free logic and its tests:** frame selection (a play shows the newest ready frame at or before its time, and skips frames that are not ready), the look switch (an attachment keeps drawing its old look until the new look's first frame is ready; plays keep their starting look), the variant counter, and placement validation (`PlacementError::Unsupported`, `FreeAngle`) are plain functions in `server.rs` with `#[cfg(test)]` unit tests that need no Godot.

##### 26. `crates/pixelfx-godot/src/rd.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `RdUploader: Uploader` with `max_page_bytes() = 8 MiB`. Ops enum `Create { slot, w, h }`, `Update { slot, bytes }`, `Copy { src, dst, rect }`, `Clear { slot }`, `Free { slot }`; `Slot = Arc<AtomicU64>`. `flush` moves the op list into a `Batch` (`RustCallable`, `Mutex<Vec<Op>>`) and calls `RenderingServer::call_on_render_thread(Callable::from_custom(batch))`. The batch times itself and writes `batch_ms` to an atomic read by the next `flush`. Binding to `Texture2Drd` happens on the main thread once the slot holds a RID; `region` returns the bound texture. `complete` queues one page texture and its drawn-box copies per sheet page (layout from `SheetLayout`); the canvas is queued for free-after-rebind once all pages are bound.

##### 27. `crates/pixelfx-godot/src/rs.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `RsUploader: Uploader` with `needs_cpu_atlas() = true`, `max_page_bytes() = 4 MiB`. `frame` makes one `texture_2d_create` per layer from `Image::create_from_data` (RGBA8). `complete` takes the pages from the baker and makes one `Image::create_from_data` + `texture_2d_create` per page as budgeted ops, queueing each page's per-frame textures for free-after-rebind once it is bound. `region` returns the drawn box in a per-frame texture until its page is bound and the box's packed page cell afterwards. `flush` frees textures whose rebind is one game frame old, then times its own work as `batch_ms`.

##### 28. `crates/pixelfx-godot/src/draw.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `TargetSet { parents: [Rid; 4], items: [Rid; 4] }`: the game's parents and the library's child under each. No default set and no z of its own. The library's children get a canvas shader (additive on Light). Positions are converted with `FxConfig::art_px` and rounded to whole art px. One child canvas item per layer per set, re-recorded each tick as in Drawing. `Frame` adds one region at the position rounded to whole art px, quarter turns and mirrors folded into the rect, a transform only for a free angle; regions are queued and recorded grouped by sheet set in `end()`, a run of one texture as one triangle array under a separate render thread (≥16 regions), else one `canvas_item_add_texture_rect_region` (`clip_uv` off) each; `Strip` tiles along a line. Unsupported mode → `PlacementError::Unsupported`; `Rotation::Free` on an effect without `meta.free_angle` → `PlacementError::FreeAngle`.

##### 29. `crates/pixelfx-godot/src/shapes.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**: `register_shape(mask: &Image or &[u8], size, pivot, anchors: Option<Anchors>) -> Shape`: builds `Actor::from_mask` (item 22), assigns the next `ShapeId`, and returns `Shape { id, actor: Arc<Actor> }`. The server keeps no table: a shape lives as long as the game or some look holds its `Shape`, so there is no lock and no unregister. `AttachError { NeedsShape }` lives here; placement errors (`PlacementError { Unsupported, FreeAngle, StaleHandle }`) come from `spawn` and `place`, since mode and rotation belong to a play (item 28).

##### 30. `crates/pixelfx-godot/demo/{project.godot,pixelfx_demo.gdextension,main.tscn}`, `crates/pixelfx-godot/demo/rust/{Cargo.toml,src/lib.rs}` (Create)

*   **Type / Scope**: Minimal Godot 4.7 project plus `demo/rust` cdylib using the library, for smoke and performance runs. `demo/rust` depends on `pixelfx-godot` and `pixelfx-effects`; the library crates stay free of the examples. It uses the four effects of item 23.
*   **Proposed Changes**: A throwaway smoke and measurement project, not maintained API; the game keeps its own harness. `main.tscn` holds one node of the Rust class `Demo` (gdext), which owns the `FxServer`, a default target set and a ground-sized area to draw on. User arguments after `--`:
    *   `--smoke`: attach 30 attachments over the four effects with varied looks, change every look twice, spawn and stop plays, quit after 600 frames.
    *   `--burst=N`: steady load for 3 s (40 live plays), then N attachments change look in one game frame (N distinct looks across the four effects, colours and sizes), then 9 s more.
    *   `--storm=N`: `small-explosion` plays spawned to keep about N live over 8 looks for 10 s.
    *   `--vram-budget=MiB` (sets `FxConfig` budget), `--workers=N` (sets `BakerConfig::workers`), `--out=PATH` (CSV path, default `user://demo.csv`).
    *   **CSV:** one row per game frame: frame ms, library time (item: Non-Functional Requirements), last batch ms, upload cap, and every `Stats` field.
    *   **Error detection:** a Rust `Logger` subclass registered with `OS::add_logger` counts error and warning messages; the demo exits with code 1 if any error was logged, or a short effect skipped a frame under `--workers=2`, and prints the count.

#### Stage 6: Tests and docs

##### 31. `crates/pixelfx-effects/tests/invariants.rs` (Create)

*   **Type / Scope**: Integration tests. The exact pixel goldens from item 4a stay and are not edited here.
*   **Proposed Changes**: `invariants.rs`, for every effect over 3 seeds and the option looks of item 23a: nothing is drawn outside `meta.layers_for(&opts)`; frame counts and sizes follow `plan()`; `frame_at(i)` equals the `i`th `step` frame for draw-only effects, also when the frames are painted in reverse order on one thread and interleaved across two threads (catches hidden state between frames); for effects with `meta.geometry`, nothing is drawn in the outermost pixel row or column of the canvas (catches a too-small extent). Layer recombination stays covered by the existing coverage and Light checks in `bake.rs`.

##### 32. Documentation and skill files (Modify/Create; files listed below)

*   **Type / Scope**: Documentation.
*   **Proposed Changes**: After the move, `cargo build --release` at the root builds only the `pixelfx` library, so every build or install command becomes `cargo build --release -p pixelfx-effects` / `cargo install --path crates/pixelfx-effects`, and every effect path becomes `crates/pixelfx-effects/src/fx/…`.
    *   `README.md:56,60–61,211–212` (paths, build and install commands), only outside the sections `pixelfx index` rewrites; the generated sections follow item 1a.
    *   `skills/pixelfx/SKILL.md:10,21,23–24,34,120,132,137,181` (effect, CLI and core paths; build and install commands).
    *   `docs/AUTHORING.md:3,8,15–16,100,180,284` (paths and build command); it also points authors and the skill at `crates/pixelfx-effects/src/fx/`.
    *   `gallery/app.js:253`: the source link becomes `${REPO}/blob/main/crates/pixelfx-effects/src/fx/${fx.id}.rs`.
    *   `docs/CATALOG.md`: regenerated by `pixelfx index` (item 1a).
    *   `EGM.md` (root): the architecture diagram, contracts and commands for four crates; output no longer matches the JS library while the maths stays the deterministic fdlibm ports; exact pixel goldens are the regression base (re-approved only in Stage 1); `Rng` is `Arc<AtomicU32>`; the one root of `fxlib.rs`; the CI build command of item 1b.
    *   `src/EGM.md` (WASM build command, line 48), `src/core/EGM.md` (`Rng`, painter fast paths, scratch reset).
    *   `src/cli/EGM.md:25,35,43–46,48` (one root, printed paths, `build-gallery` with `-p pixelfx-effects` and `--out-name pixelfx`), then moved with the CLI to `crates/pixelfx-effects/src/cli/EGM.md`.
    *   `src/fx/EGM.md` and the 21 `src/fx/<category>/EGM.md` files move with their folders to `crates/pixelfx-effects/src/fx/`; their `[file:symbol]` references are relative and stay valid. `gallery/EGM.md` stays.
    *   New: `crates/pixelfx-baker/EGM.md`, `crates/pixelfx-godot/EGM.md` and `crates/pixelfx-godot/README.md` (setup, `experimental-threads` requirement, `panic = "unwind"`, the API of Game-facing API).

### Verification Plan

*   **Compilation/Build**: `cargo build --workspace --release`; `cargo build -p pixelfx-effects --lib --target wasm32-unknown-unknown`; `cargo tree -p pixelfx-godot` shows no `pixelfx-effects` (only the demo crate depends on it).
*   **Unit Tests**: `cargo test --workspace` (baker tests in item 20, exact goldens from item 4a, invariant tests in item 31).
*   **Static Analysis & Linting**: `cargo clippy --workspace -- -D warnings`; `cargo run --release -p pixelfx-effects -- check` (all 244 effects).
*   **Test Coverage Requirement**: the tests listed in items 10a, 20, 22, 25, 31 and the `Rng` test of item 2; no percentage target. Godot-side code (uploaders, canvas drawing) is covered only by the demo runs below.
*   **E2E/Integration**: `godot --path crates/pixelfx-godot/demo -- --smoke` under `--render-thread safe` and `separate` on Forward+, and with `--rendering-driver opengl3`, with zero engine errors. `--burst=20` and `--storm=1900` on the reference machine must meet the Non-Functional Requirements, with the default `max_open_bakes` and default workers (the burst run is what shows the slot cap keeps first-frame latency within the NFR), run with an explicit `--vram-budget=1024` (MiB). **Two-worker gate:** `--burst=20 --workers=2` (the default on an 8-thread machine) must show no skipped frame of any short effect (≤20 sheet frames) from the burst on (start-up skips before the burst are outside the gate, decided 2026-12-07); if it fails, the default minimum rises from 2 to 3 workers and the run is repeated before Stage 5 ends. The 1024 MiB budget is used because the guard storm measured 349 MiB cropped and 733 MiB uncropped, so the then 256 MiB default would measure eviction churn instead of the code. A second `--storm=1900` run at the default budget reports evictions and rebakes after eviction from stats. It passes when rebakes after eviction stay under 1 per second, and the result is recorded as evidence for or against the default budget (now 512 MiB, see Question 3). On `opengl3`, `--burst=20` meets the Compatibility main-thread target (library time ≤3.5 ms in every frame).

--------------------------------------------------------------------------------

<!-- Provenance: Indicates initial structural drafting via EGM. -->

*Drafted with EGM*
