# pixelfx in vsurrivor+towerdefense: what was measured (feature/pixel-fx)

Machine: CachyOS, AMD Radeon RX 6900 XT (Vulkan, Forward+). CPU model not checked. Build: Rust `dev` profile with `opt-level = 3` (that is what the game loads).
Everything runs single-threaded on Godot's main thread, in `BlastLayer::update` (rust/src/pixelfx/layer.rs).
Pipeline: one 640x360 frame (1 effect px = 2 view px, the view is 1280x720 logical) → paint every live effect, back layer then front → composite to RGBA8 → `Image.set_data` + `ImageTexture.update` → nearest-filtered Sprite2D over the view.

## 1. What was observed

**No fps or frame-time comparison with vs. without `--pixelfx` was measured.** All numbers below are the effect layer's own cost.

### Ported `small-explosion`, first version (commit 4f57949, now replaced)
Single-effect parity run: 300x240 frame, 30 fps (4 substeps of 120 Hz). Rust took 0.32 ms/frame; JS (node, `createFx`) took 0.50 ms/frame.

Offline benchmark: 640x360 frame, 60 Hz, size 1.1 (flash radius about 20 effect px, Mortar-like):

| Live | Avg ms | Worst ms | update | paint | composite |
|---|---|---|---|---|---|
| 1 | 0.51 | 1.53 | 0.00 | 0.34 | 0.18 |
| 8 | 3.12 | 7.48 | 0.03 | 2.76 | 0.33 |
| 24 | 9.04 | 21.77 | 0.08 | 8.30 | 0.66 |

In-game probe (test mode, cap 12, timed with `Instant` around `BlastLayer::update`, averages over 300 frames):
- **Mortar + Cluster Bomb loadout:** avg 1.3–3.3 ms, worst 4.5 ms, at most 8 live.
- **Machine guns + Shotgun with the Volatile artifact** (small blasts, about 7.5 effect px): the cap of 12 was hit, avg 0.4–2.5 ms, worst 3.1 ms.
- **Upload** (`set_data` + `texture.update`): 0.03–0.04 ms, every time.

### New top-down explosion (commit 3a7b3d2, current)
1.6 s long. Offline benchmark, radius 20 effect px (Mortar), 640x360, 60 Hz, update + paint + composite together, not split:

| Live | Avg ms | Worst ms |
|---|---|---|
| 8 | 1.09 | 2.84 |
| 32 | 3.88 | 7.96 |

It has not been timed in-game.

## 2. Where the time goes
- **Measured:** painting is about 90% of it. Simulation is negligible (0.08 ms at 24 live). Composite was about 1.3 ms fixed until an empty-pixel fast path brought it to 0.2–0.7 ms. Upload is about 0.04 ms.
- **Split inside painting: not measured.** Guess: the glows dominate. The flash light alone has radius 3 × blast radius (about 60 effect px for Mortar, so roughly 11k light adds per blast per frame for 0.35 s), plus a glow on every fireball (radius 2r+2) and every spark. After that come the smoke discs (`blend_px` per covered pixel), then the fire circles. The scorch is small (0.75 × radius, about 15 px).

## 3. Crowded endless moment
**Not measured.** I never instrumented an endless run.
- **Blast radii (world units):** Cannon 40, Mortar 80, Volatile 30, Detonator 40. Wide Blast multiplies by 1.5 (Mortar becomes 120) and Focused Blast by 0.6. Shockwave pulses are not routed to this layer.
- **In view px** (world × 0.5): about 15–60, so about 7.5–30 effect px.
- **Is the cap reached?** The earlier cap of 12 was reached in test mode with Volatile. Guess: 32 is reached in late endless, where blasts went off "by the hundred" (that is why the game caps fires and aftershocks at 64), unknown blasts/s.

## 4. Other effects that could move to this system
All are currently Godot textures drawn in `Game::draw`. Only the code caps are known; no peak counts on screen were measured.
- Death bursts, muzzle flashes, lightning arcs, blast and pulse flashes: `fx.flashes`, cap `MAX_FLASHES = 400`.
- Burning-ground patches: `MAX_FIRES = 64`.
- Shockwave rings (`fx.waves`, uncapped).
- Beams: one per laser weapon, up to 6 weapon slots, plus prism rays.
- XP orbs in endless (many; uncapped as far as I know).

Guess: death bursts and muzzle flashes are the highest-count ones, hundreds per second late in endless.

## 5. What was tried, and what griizz wants
Tried:
- An empty-pixel fast path in composite.
- Capping live effects (12 for the old explosion, 32 for the new one; a new blast replaces the oldest).
- Replacing the 5.4 s side-view port with a 1.6 s, cheaper top-down effect, roughly 2.3x cheaper per blast (my offline benchmarks).

Proposed, not built: paint with rayon in horizontal strips, one strip per thread, each thread drawing all effects in order clipped to its strip. Output stays identical. Rayon is already a dependency; the speedup is unmeasured. griizz asked whether effects were computed in parallel; they are not, and he has not decided yet.

griizz's choices:
- Effects must fit the top-down arena: no side-view floor, smoke columns or falling debris.
- Blasts tinted by the weapon's colour (an 8-step ramp built from the weapon colour).
- Kept behind the `--pixelfx` launch flag; the ported side-view explosion was deleted.
- He asked for "a new fitting explosion" written directly in Rust rather than ported.

My earlier recommendation, unanswered so far: no JS→Rust converter. Port the pixelfx core once, write game effects in Rust on it, hand-port single effects with a parity check against the JS frames, and use sprite sheets for one-off effects.
