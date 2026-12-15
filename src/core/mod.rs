//! pixelfx core: everything an effect uses comes from here (`use crate::core::*;`), like `core/index.js`.

pub mod act;
pub mod actor;
pub mod bounds;
pub mod bake;
pub mod chain;
pub mod extent;
pub mod color;
pub mod emission;
pub mod font;
pub mod fx;
pub mod js;
pub mod math;
pub mod painter;
pub mod particles;
pub mod poses;
pub mod render;
pub mod rig;
pub mod scene;
pub mod shapes;
pub mod sim;
#[cfg(test)]
pub(crate) mod testkit;

pub use act::{act_bounds, act_span, act_timing, create_act, key, key_how, lerp_pose, pose_at, Act, ActDraw, ActInstance, Dust, Hit, Key, Skin, Target, TargetDef, SKINS};
pub use actor::{actor_alpha_of, draw_actor, stock_actor, Actor, Anchors, DUMMY_PAL, HERO, HERO2, HERO_PAL};
pub use chain::{chain, shift_hits, shift_keys, Cue};
pub use extent::{fly_box, fly_span, sim_span, Extent, FIT, PAD, SIM_STEP};
pub use color::*;
pub use font::{font, text_width, Font, Glyph};
pub use bake::Bake;
pub use fx::{clamp_u8, clear_frame, composite, composite_layers, create_frame, create_fx, create_split_frame, layer_rgba, painter_for, resolve_options, Bg, Control, ControlKind, Effect, Frame, FxInstance, Meta, Opts, Sim};
pub use math::*;
pub use painter::{pal as sprite_pal, Align, ColorArg1, ColorArg2, Layer, Mask, NumArg1, NumArg2, Out, Painter, Pass, SpriteOpts, SpritePal, TextOpts};
pub use particles::*;
pub use poses::READY;
pub use rig::{posed, posed_parts, skeleton, Pose, PV, STAND};
pub use scene::{backdrop, BACKDROPS};
pub use shapes::*;
pub use sim::{band, crystal, flare, sparkle, Bit, Bits, BitsOpts, Blazes, CrystalOpts, Light, Lights, Particle, Particles, ParticlesOpts, B, FIRE_RAMP, GRAVITY, P, PF, SMOKE_RAMP};

pub use crate::{fixed, hash, pose, rand, reach, rng};
