//! Effects as the baker sees them: identity, the plan of a bake, its errors, and the `pixelfx::Bake` that
//! paints it.

use std::any::Any;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};

use pixelfx::core::Layer;
use pixelfx::core::bake::Bake;
use pixelfx::core::fx::{Effect, Geometry, Meta, Opts, resolve_options};
use pixelfx::core::render::{RenderOpts, frame_count};

use crate::look::EffectLook;
use crate::upload::UploadError;

/// An effect's identity: the address of its `&'static Effect`, unique and free to compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EffectId(usize);

impl EffectId {
    pub fn of(effect: &'static Effect) -> EffectId {
        EffectId(effect as *const Effect as usize)
    }
}

/// What one bake produces: canvas size and origin (the effect's pivot inside the canvas, in canvas pixels), frame
/// count and rate, whether it loops, and the layers this look draws on (in `Layer::ALL` order).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub size: [u32; 2],
    pub origin: [i32; 2],
    pub frames: usize,
    pub fps: f64,
    pub looping: bool,
    pub layers: &'static [Layer],
}

impl Plan {
    /// RGBA8 bytes of one sheet frame, every layer of the plan.
    pub fn frame_bytes(&self) -> u64 {
        u64::from(self.size[0]) * u64::from(self.size[1]) * 4 * self.layers.len() as u64
    }
}

/// Why a (look, variant) failed. A failed entry is a tombstone: never retried, since a bake depends only on
/// (effect, look, variant).
#[derive(Clone, Debug, PartialEq)]
pub enum BakeError {
    /// A frame drew on a layer `meta.layers_for` the look does not list: an effect bug.
    UnlistedLayer(Layer),
    /// Effect code (geometry, layers, sim creation, a frame paint or the post-paint hook) panicked; the message.
    Panicked(String),
    /// The plan is unusable: a canvas under 1 px or not finite, no frames, a bad frame rate, layers out of
    /// `Layer::ALL` order, or a `Bake` that does not match its plan.
    InvalidPlan(String),
    /// The uploader refused the set: `UploadError::TooLarge` for a sheet frame larger than the device's
    /// `max_texture_size`, or a device error.
    Upload(UploadError),
}

impl fmt::Display for BakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BakeError::UnlistedLayer(l) => write!(f, "drew on layer {} that its look does not list", l.name()),
            BakeError::Panicked(m) => write!(f, "panicked: {m}"),
            BakeError::InvalidPlan(m) => write!(f, "invalid plan: {m}"),
            BakeError::Upload(UploadError::TooLarge) => write!(f, "a sheet frame is larger than the device allows"),
            BakeError::Upload(UploadError::Device(m)) => write!(f, "upload failed: {m}"),
        }
    }
}

impl std::error::Error for BakeError {}

impl From<UploadError> for BakeError {
    fn from(e: UploadError) -> BakeError {
        BakeError::Upload(e)
    }
}

/// The plan of a bake of `look` and `variant`: the canvas, origin and frame count of `meta.geometry` when the
/// effect has one, else its fixed `meta.size`, `meta.origin` and the frame count of `meta.duration` at
/// `meta.fps`; the layers of `meta.layers_for`. Effect code runs inside `catch_unwind`, so a panic comes back as
/// `BakeError::Panicked`.
pub fn plan(effect: &'static Effect, look: &EffectLook, variant: u8) -> Result<Plan, BakeError> {
    let meta = &effect.meta;
    let (g, layers) = contain(|| {
        let o = resolved(effect, &options(effect, look, variant));
        (geometry(meta, &o), meta.layers_for(&o))
    })?;
    let [w, h] = g.size;
    let px = |v: f64| v.is_finite() && v >= 1.0 && v <= f64::from(u32::MAX);
    if !(px(w) && px(h)) {
        return Err(BakeError::InvalidPlan(format!("canvas {w} x {h}")));
    }
    if !(g.origin[0].is_finite() && g.origin[1].is_finite()) {
        return Err(BakeError::InvalidPlan(format!("origin {:?}", g.origin)));
    }
    if g.frames == 0 {
        return Err(BakeError::InvalidPlan("no frames".into()));
    }
    if !(meta.fps.is_finite() && meta.fps > 0.0) {
        return Err(BakeError::InvalidPlan(format!("fps {}", meta.fps)));
    }
    let rank = |l: &Layer| Layer::ALL.iter().position(|a| a == l);
    if !layers.windows(2).all(|p| rank(&p[0]) < rank(&p[1])) {
        return Err(BakeError::InvalidPlan(format!("layers {layers:?} not in Layer::ALL order")));
    }
    Ok(Plan {
        size: [w as u32, h as u32],
        origin: [g.origin[0].floor() as i32, g.origin[1].floor() as i32],
        frames: g.frames,
        fps: meta.fps,
        looping: meta.loop_,
        layers,
    })
}

/// The `pixelfx::Bake` of `look` and `variant`, built from `look.opts(effect)` (so `o.actor()` is the look's
/// shape) with the seed offset by `variant`; its canvas, origin and frame count follow `meta.geometry` as
/// [`plan`]'s do. The scheduler calls `step` in order for a sim effect and `frame_at(i)` for a draw-only one. Runs
/// effect code (geometry, sim creation) unguarded: the baker calls it inside `catch_unwind`.
pub fn start(effect: &'static Effect, look: &EffectLook, variant: u8) -> Bake {
    Bake::new(effect, &RenderOpts { options: Some(options(effect, look, variant)), ..RenderOpts::default() })
}

/// [`start`] inside `catch_unwind`, checked against `plan`: a `Bake` whose size, frame count or layers differ
/// from the plan is `InvalidPlan`.
pub(crate) fn start_checked(effect: &'static Effect, look: &EffectLook, variant: u8, plan: &Plan) -> Result<Bake, BakeError> {
    let bake = contain(|| start(effect, look, variant))?;
    let (w, h) = bake.size();
    if [w, h] != [plan.size[0] as usize, plan.size[1] as usize] || bake.frames() != plan.frames || bake.layers() != plan.layers {
        return Err(BakeError::InvalidPlan(format!(
            "bake of {w} x {h}, {} frames, layers {:?}; plan of {:?}, {} frames, layers {:?}",
            bake.frames(),
            bake.layers(),
            plan.size,
            plan.frames,
            plan.layers
        )));
    }
    Ok(bake)
}

/// Runs effect code, turning a panic into `BakeError::Panicked`.
pub(crate) fn contain<T>(f: impl FnOnce() -> T) -> Result<T, BakeError> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|p| BakeError::Panicked(panic_message(p.as_ref())))
}

fn panic_message(p: &(dyn Any + Send)) -> String {
    match (p.downcast_ref::<&str>(), p.downcast_ref::<String>()) {
        (Some(s), _) => (*s).to_string(),
        (_, Some(s)) => s.clone(),
        _ => "a non-string panic payload".into(),
    }
}

/// The look's options with the seed offset by `variant`: variant 0 keeps the look's own seed (the effect's
/// default when the look has none), variant `v` paints with that seed plus `v` (0 plus `v` without one). The
/// seed goes in the options, because options override `RenderOpts::seed`.
fn options(effect: &'static Effect, look: &EffectLook, variant: u8) -> Opts {
    let mut o = look.opts(effect);
    if variant > 0 {
        let base = o.num("seed");
        let base = if base.is_finite() { base } else { 0.0 };
        o.set("seed", base + f64::from(variant));
    }
    o
}

/// The options the effect's instance sees, as `render::instance` builds them: `x`/`y` at the origin, then `o`,
/// resolved against `meta.options`.
fn resolved(effect: &'static Effect, o: &Opts) -> Opts {
    let [x, y] = effect.meta.origin;
    let mut i = Opts::new();
    i.set("x", x).set("y", y);
    for (k, v) in o.json.as_object().unwrap_or_default() {
        i.json.set(k.as_str(), v.clone());
    }
    i.actor = o.actor.clone();
    resolve_options(&effect.meta, &i)
}

fn geometry(meta: &Meta, o: &Opts) -> Geometry {
    match meta.geometry {
        Some(g) => g(o),
        None => Geometry { size: meta.size, origin: meta.origin, frames: frame_count(meta, meta.fps) },
    }
}
