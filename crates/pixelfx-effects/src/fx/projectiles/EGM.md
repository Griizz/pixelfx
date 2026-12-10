# projectiles

## Overview
Projectile and muzzle-flash effects plus shared smoke/cloud/flash/casing/sprite helpers in `_lib.rs`. Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- Shared helpers, mounted by `src/fx/index.rs` as `lib_` via `#[path = "_lib.rs"]`: `beat`, `wake`, `puff`, `CloudPuff`, `CloudOpts`, `cloud`, `SmokeAdd`, `SmokeQ`, `Smoke`, `spark`, `Lobe`, `FlashShapeOpts`, `flash_shape`, `flash`, `Casing`, `casing`, `draw_casing`, `turn_sprite`, `PixelShape`, `pixel_shape` [_lib.rs]
- `arrow.rs` "Arrow": `EFFECT` + `draw` [arrow.rs:EFFECT]
- `bullet-tracer.rs` "Bullet tracer": `EFFECT` + `draw` [bullet-tracer.rs:EFFECT]
- `cannonball.rs` "Cannon shot": `EFFECT` + `create` [cannonball.rs:EFFECT]
- `energy-disc.rs` "Energy disc": `EFFECT` + `draw` [energy-disc.rs:EFFECT]
- `flare.rs` "Signal flare": `EFFECT` + `create` [flare.rs:EFFECT]
- `homing-missile.rs` "Homing missile": `EFFECT` + `create` [homing-missile.rs:EFFECT]
- `laser-bolt.rs` "Laser bolt": `EFFECT` + `draw` [laser-bolt.rs:EFFECT]
- `magic-missile.rs` "Magic missile": `EFFECT` + `create` [magic-missile.rs:EFFECT]
- `muzzle-pistol.rs` "Pistol shot": `EFFECT` + `create` [muzzle-pistol.rs:EFFECT]
- `muzzle-shotgun.rs` "Shotgun blast": `EFFECT` + `create` [muzzle-shotgun.rs:EFFECT]
- `muzzle-smg.rs` "SMG burst": `EFFECT` + `draw` [muzzle-smg.rs:EFFECT]
- `plasma-shot.rs` "Plasma shot": `EFFECT` + `draw` [plasma-shot.rs:EFFECT]
- `rocket.rs` "Rocket": `EFFECT` + `draw` [rocket.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); pixel output is checked by core unit tests, a golden reference set and `pixelfx review` against a git revision [src/core/render.rs:RenderOpts]

## Side Effects
- Lazily initialised `LazyLock` palette/shape statics are computed once per process [rocket.rs:LazyLock]

## Verification
- Run: `cargo test`
