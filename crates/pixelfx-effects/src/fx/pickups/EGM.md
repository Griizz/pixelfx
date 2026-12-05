# pickups

## Overview
Collectible item effects (coins, gems, potions, chests) plus shared offscreen sprite, gem and coin renderers in `_lib.rs`. Each effect is a `pub static EFFECT: Effect` registered in `src/fx/index.rs`.

## Interface
- Shared helpers, mounted by `src/fx/index.rs` as `lib_` via `#[path = "_lib.rs"]`: `fit`, `Offscreen`, `shadow`, `twinkle`, `bob`, `PillowOpts`, `pillow`, `heart_sdf`, `blob_shadow`, `glint`, `pool`, `coin`, `gemlet`, `Plane`, `Gem`, `BrilliantOpts`, `brilliant`, `PrismOpts`, `prism`, `GemOpts`, `Hi`, `draw_gem`, `Coin3dOpts`, `coin3d` [_lib.rs]
- `chest-open.rs` "Chest open": `EFFECT` + `create`; layers Back, Base, Front, Light [chest-open.rs:EFFECT]
- `coin-spin.rs` "Coin spin": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Light [coin-spin.rs:EFFECT]
- `collect-burst.rs` "Collect burst": `EFFECT` + `create`; layers Base, Front, Light [collect-burst.rs:EFFECT]
- `crystal-shard.rs` "Crystal shard": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Light [crystal-shard.rs:EFFECT]
- `gem-spin.rs` "Gem spin": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Light [gem-spin.rs:EFFECT]
- `heart-pickup.rs` "Heart pickup": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Light [heart-pickup.rs:EFFECT]
- `key-glint.rs` "Key glint": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Front, Light [key-glint.rs:EFFECT]
- `loot-beam.rs` "Loot beam": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Light [loot-beam.rs:EFFECT]
- `potion.rs` "Potion": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Light [potion.rs:EFFECT]
- `power-star.rs` "Power star": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Front, Light [power-star.rs:EFFECT]
- `xp-orb.rs` "XP orb": `EFFECT` + `draw_back`, `draw`; layers Back, Base, Light [xp-orb.rs:EFFECT]

## Invariants
- Each effect file exposes `pub static EFFECT: Effect` with `..Effect::EMPTY`; only the hooks it sets (`draw`, `draw_back`, `create`, `act`, `actor_alpha`) are used [src/core/fx.rs:Effect]
- `meta.layers` must list exactly the layers the effect draws on with default options; `pixelfx check` rejects drawing on unlisted layers [src/core/fx.rs:Meta.layers]
- Adding/renaming an effect requires regenerating `src/fx/index.rs` (`pixelfx index`) [src/fx/index.rs:REGISTRY]
- Rendering is deterministic for a given `seed` option (`RenderOpts.seed` is written into the options); golden tests pin pixel output [src/core/render.rs:RenderOpts]

## Side Effects
- Lazily initialised `LazyLock` palette/shape statics are computed once per process [_lib.rs:LazyLock] [chest-open.rs:LazyLock] [crystal-shard.rs:LazyLock] [gem-spin.rs:LazyLock]

## Verification
- Run: `cargo test`
