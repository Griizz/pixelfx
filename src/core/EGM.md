# pixelfx core

## Overview
The engine every effect builds on (`use crate::core::*;`, re-exported by [mod.rs](./mod.rs)). It holds frames and layered colour/light buffers, the `Painter` drawing API, effect definitions and their runtime (`Effect`, `Meta`, `Sim`, `FxInstance`), particle simulations, the character rig and acts, rendering to RGBA frames, per-layer sprite-sheet baking, and a JavaScript-compatible number/JSON layer (`js`) that keeps output bit-identical to the original JS implementation.

## Interface
- Frames: `[fx.rs:Frame]` (`is_split`, `layer`, `on`, `pixels`), `[fx.rs:create_frame]`, `[fx.rs:create_split_frame]`, `[fx.rs:clear_frame]`, `[fx.rs:painter_for]`.
- Compositing: `[fx.rs:Bg]`, `[fx.rs:composite]`, `[fx.rs:composite_layers]`, `[fx.rs:layer_rgba]`, `[fx.rs:clamp_u8]`.
- Effects: `[fx.rs:Effect]` (`EMPTY`), `[fx.rs:Meta]` (`DEFAULT`, `options`), `[fx.rs:DrawFn]`, `[fx.rs:Sim]` (`update`, `draw`, `draw_back`, `has_draw_back`), `[fx.rs:Opts]` (`new`, `from_json`, `get`, `set`, `num`, `num_or`, `flag`, `str`, `text`, `color`, `ramp`, `nums`, `actor`), `[fx.rs:resolve_options]`, `[fx.rs:create_fx]`, `[fx.rs:FxInstance]` (`t`, `update`, `draw`, `stop`, `done`); helpers `[fx.rs:truthy]`, `[fx.rs:to_number]`, `[fx.rs:js_string]`, `[fx.rs:json_color]`.
- Painting: `[painter.rs:Painter]` (`new`, `reset`, `place`, `on`, `layer`, `put`, `add`, `blend`, `px`, `dot`, `light`, `disc`, `line`, `polyline`, `beam`, `circle`, `ellipse`, `ring`, `arc`, `rect`, `poly`, `tri`, `glow`, `glow_line`, `glow_ring`, `shade`, `each`, `sprite`, `text`, `measure`, `mask`, `outline`), `[painter.rs:Layer]` (`ALL`, `COLORS`, `name`), `[painter.rs:Pass]`, `[painter.rs:Out]`, `[painter.rs:Mask]`, `[painter.rs:SpriteOpts]`, `[painter.rs:TextOpts]`, `[painter.rs:Align]`, `[painter.rs:ColorArg1]`/`ColorArg2`/`NumArg1`/`NumArg2`, `[painter.rs:pal]` (re-exported as `sprite_pal`).
- Rendering: `[render.rs:RenderOpts]`, `[render.rs:Rendered]`, `[render.rs:RenderedFrame]`, `[render.rs:render_frames]`, `[render.rs:render_act]`, `[render.rs:frame_count]`, `[render.rs:is_screen]`, `[render.rs:edge_fade]`.
- Baking: `[bake.rs:Bake]` (`new`, `layers`, `size`, `fps`, `frames`, `step`, `frame`; `Iterator` + `ExactSizeIterator`), `[bake.rs:holds]`.
- Simulation: `[sim.rs:Particles]`, `[sim.rs:ParticlesOpts]`, `[sim.rs:Particle]`, `[sim.rs:Blazes]`, `[sim.rs:Bits]`, `[sim.rs:Bit]`, `[sim.rs:BitsOpts]`, `[sim.rs:Lights]`, `[sim.rs:Light]`, `[sim.rs:sparkle]`, `[sim.rs:flare]`, `[sim.rs:band]`, `[sim.rs:crystal]`, `[sim.rs:CrystalOpts]`, constants `[sim.rs:GRAVITY]`, `[sim.rs:FIRE_RAMP]`, `[sim.rs:SMOKE_RAMP]`, `P`/`PF`/`B`; stateless particles `[particles.rs:fly]`, `[particles.rs:fly_v]`, `[particles.rs:burst]`, `[particles.rs:cycle]`, `[particles.rs:stream]`.
- Shapes: `[shapes.rs:bolt]`, `[shapes.rs:forks]`, `[shapes.rs:ForkOpts]`, `[shapes.rs:star]`, `[shapes.rs:ngon]`, `[shapes.rs:trail]`.
- Colour: `[color.rs:rgb]`, `red`/`green`/`blue`, `[color.rs:hex]`, `[color.rs:to_hex]`, `[color.rs:mix]`, `[color.rs:scale]`, `[color.rs:luma]`, `[color.rs:ramp]`, `[color.rs:fit]`, `[color.rs:fit_hex]`, `[color.rs:at]`, `[color.rs:blend]`, `[color.rs:ramp_named]`, constants `WHITE`, `BLACK`, `INK`, `PATCH`.
- Math: `[math.rs:clamp]`, `clamp01`, `lerp`, `inv_lerp`, `remap`, `fract`, `wrap`, `seg`, `smooth`, `bump`, `pingpong`, `dist`, `angle_to`, easings (`linear` … `out_bounce`, `by_name`), `[math.rs:hash]`, `[math.rs:rand]`, `[math.rs:Rng]`, `[math.rs:rng]`, `noise`, `noise2`, `fbm`, `tile_noise`, `tile_fbm`, `loop_noise`, `TAU`, `PI`; macros `hash!`, `rand!`, `rng!` (`#[macro_export]`).
- JS compatibility: `[js.rs:sin]`…`[js.rs:pow]`, `hypot`, `hypot_n`, `round`, `sign`, `max`, `min`, `max_n`, `min_n`, `i32`, `u32`, `num_to_string`, `to_fixed`, `[js.rs:Json]`, `[js.rs:json_parse]`, `[js.rs:json_stringify]`.
- Text/backdrops: `[font.rs:font]`, `[font.rs:Font]`, `[font.rs:Glyph]`, `[font.rs:text_width]`, `[font.rs:raster_text]`, `[scene.rs:backdrop]`, `[scene.rs:BACKDROPS]`.
- Character & acts: `[rig.rs:Pose]`, `[rig.rs:PV]`, `[rig.rs:STAND]`, `[rig.rs:POSE_KEYS]`, `[rig.rs:posed]`, `[rig.rs:posed_parts]`, `[rig.rs:skeleton]`, `[rig.rs:clear_cache]`, `[rig.rs:WEAPONS]`, `[poses.rs:READY]`; `[actor.rs:Actor]`, `[actor.rs:stock_actor]`, `[actor.rs:draw_actor]`, `[actor.rs:actor_alpha_of]`, `HERO`, `HERO2`, `HERO_PAL`, `DUMMY_PAL`; `[act.rs:Act]`, `[act.rs:create_act]`, `[act.rs:ActInstance]`, `[act.rs:ActDraw]`, `[act.rs:Key]`, `[act.rs:key]`, `[act.rs:key_how]`, `[act.rs:Hit]`, `[act.rs:Dust]`, `[act.rs:Target]`, `[act.rs:TargetDef]`, `[act.rs:Skin]`, `[act.rs:SKINS]`, `[act.rs:lerp_pose]`, `[act.rs:pose_at]`, `[act.rs:act_span]`, `[act.rs:act_timing]`, `[act.rs:act_bounds]`; chaining `[chain.rs:chain]`, `[chain.rs:Cue]`, `[chain.rs:shift_keys]`, `[chain.rs:shift_hits]`.
- Subdirectories: None.

## Invariants
- `Layer::ALL` order is Back, Base, Front, Light; `Layer::COLORS` (Back, Base, Front) are colour buffers and Light is the separate additive `light` buffer `[painter.rs:Layer]`.
- A split frame starts painting Base; `Frame::on` is a no-op on non-split frames and for `Layer::Light`; `pixels` returns an empty slice for Back/Front on non-split frames `[fx.rs:create_split_frame]` `[fx.rs:Frame::on]` `[fx.rs:Frame::pixels]`.
- `FxInstance::draw` paints `draw_back` on Back (`Pass::Back`) and `draw` on Base (`Pass::Front`), and restores the frame's previous layer afterwards `[fx.rs:FxInstance::draw]`.
- Simulations step at 120 Hz or finer regardless of caller `dt` `[fx.rs:FxInstance::update]`; stop fades over 0.3 s (`FADE`), one-shots are done at `meta.duration` `[fx.rs:FxInstance::done]`.
- `Meta::DEFAULT`: fps 30, bg "dark", duration 1, loop false, options `{}`, layers `[Base, Light]`; `meta.layers` lists layers in `Layer::ALL` order `[fx.rs:Meta]`.
- `resolve_options` overlays caller options on `meta.options` defaults and resamples colour ramps to the default length `[fx.rs:resolve_options]`; `Opts::from_json` requires a JSON object `[fx.rs:Opts::from_json]`.
- Math and JSON must stay bit-identical to the reference Node/V8 build (fdlibm ports with explicit `fma`, insertion-ordered `Json`) `[js.rs:fma]` `[js.rs:Json]`.
- Randomness is deterministic: `hash`/`rand` are pure, `Rng` is mulberry32 with seed `>>> 0 || 1`, and `clone()` shares state like a JS reference `[math.rs:hash]` `[math.rs:Rng]`.
- `posed` caches by rounded pose key and clears the cache past 6000 entries `[rig.rs:posed]`.
- Panics on unknown names or bad data: `[color.rs:ramp_named]`, `[font.rs:font]`, `[fx.rs:Meta::options]`, `[js.rs:Json::set]` on non-objects.
- `Bake` uses only `fps`, `seed`, `margin`, `options` from `RenderOpts` (no backdrop, no actor) `[bake.rs:Bake::new]`.

## Side Effects
- Thread-local mutable state: `GRID_STATE` and the `posed` cache `CACHE` `[rig.rs:thread_local]`; emptied by `[rig.rs:clear_cache]`.
- Lazily initialised statics: `[act.rs:SKINS]`, `[poses.rs:READY]`, `[rig.rs:STAND]`, `[sim.rs:FIRE_RAMP]`, `[sim.rs:SMOKE_RAMP]`.
- No disk, network, or process I/O in this module.

## Verification
- Run: `cargo test`
