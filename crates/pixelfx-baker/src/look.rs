//! Effect looks: an effect's options rounded to its steps, so equal looks are one cache key.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use pixelfx::core::actor::Actor;
use pixelfx::core::color::{fit, to_hex};
use pixelfx::core::fx::{ControlKind, Effect, Opts, ShapeId, Step, js_string, json_color, to_number, truthy};
use pixelfx::core::js::Json;

use crate::effect::EffectId;

/// Ramp levels per channel when an effect declares no `Step::Ramp` for a ramp.
const RAMP_LEVELS: u8 = 8;

/// An actor shape the game registered: the body a silhouette effect paints around. Hashes and compares by `id`
/// only, so a look holding it stays cheap to hash.
#[derive(Clone)]
pub struct Shape {
    pub id: ShapeId,
    pub actor: Arc<Actor>,
}

impl PartialEq for Shape {
    fn eq(&self, other: &Shape) -> bool {
        self.id == other.id
    }
}

impl Eq for Shape {}

impl Hash for Shape {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl fmt::Debug for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shape").field("id", &self.id).finish_non_exhaustive()
    }
}

/// A colour ramp with every channel (alpha included) quantised to `levels` evenly spaced values from 0 to 255.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RampLevels {
    levels: u8,
    colors: Box<[u32]>,
}

impl RampLevels {
    /// Quantises `colors` (pixelfx colours, `0xAABBGGRR`) to `levels` per channel; fewer than 2 levels count as 2.
    pub fn new(colors: &[u32], levels: u8) -> RampLevels {
        let n = u32::from(levels.max(2)) - 1;
        let q = |c: u32| -> u32 {
            (0..4).fold(0, |out, i| {
                let v = (c >> (i * 8)) & 255;
                let level = (v * n + 127) / 255;
                out | (((level * 255 + n / 2) / n) << (i * 8))
            })
        };
        RampLevels { levels: levels.max(2), colors: colors.iter().map(|&c| q(c)).collect() }
    }

    pub fn levels(&self) -> u8 {
        self.levels
    }

    /// The quantised colours.
    pub fn colors(&self) -> &[u32] {
        &self.colors
    }
}

/// One rounded option of a look. The kind follows the option's default in `meta.options`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LookValue {
    /// A number, as a whole count of its step.
    Steps(i32),
    Flag(bool),
    /// A string (single colours included), kept exactly.
    Text(Box<str>),
    /// A colour ramp (an array of `#rrggbb` strings by default), resampled to the default's length.
    Ramp(RampLevels),
    /// An array of numbers, each as a whole count of the option's step.
    Nums(Box<[i32]>),
}

/// Everything that changes how an effect's sheet looks: its options rounded to `meta.steps`, and the actor
/// shape. `Hash + Eq`, so looks that round alike share one sheet set.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EffectLook {
    /// Every key of `meta.options` that is a look field, in `meta.options` order.
    values: Vec<(Box<str>, LookValue)>,
    shape: Option<Shape>,
}

/// The cache key of one sheet set: the effect, its rounded look and the variant (seed offset).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CacheKey {
    pub effect: EffectId,
    pub look: EffectLook,
    pub variant: u8,
}

impl EffectLook {
    /// Rounds each option of `meta.options` to its step: numbers to whole multiples of `Step::Num` (default 1),
    /// ramps to `Step::Ramp` levels per channel (default 8). Options `opts` leaves out take their defaults.
    /// Keys not in `meta.options` are dropped; the first time an effect drops one, a warning is queued for
    /// [`take_warnings`]. Options whose default is null, an object or a mixed array are not look fields: they
    /// keep their defaults, and a value given for one is dropped the same way.
    pub fn new(effect: &'static Effect, opts: &Opts, shape: Option<Shape>) -> EffectLook {
        let meta = &effect.meta;
        let defaults = meta.options();
        let defaults = defaults.as_object().unwrap_or_default();
        let mut values: Vec<(Box<str>, LookValue)> = Vec::with_capacity(defaults.len());
        for (k, def) in defaults {
            let given = opts.get(k).filter(|v| !matches!(v, Json::Null));
            let value = match def {
                Json::Num(d) => LookValue::Steps(step(given.map_or(*d, |v| to_number(Some(v))), num_step(effect, k))),
                Json::Bool(d) => LookValue::Flag(given.map_or(*d, |v| truthy(Some(v)))),
                Json::Str(d) => LookValue::Text(given.map_or_else(|| d.as_str().into(), |v| js_string(v).into())),
                Json::Arr(d) if is_colour_ramp(d) || (is_nums(d) && matches!(step_of(effect, k), Some(Step::Ramp(_)))) => {
                    let given = given.and_then(Json::as_array).filter(|a| is_colour_ramp(a) || is_nums(a));
                    let colors: Vec<u32> = given.unwrap_or(d).iter().map(json_color).collect();
                    LookValue::Ramp(RampLevels::new(&fit(&colors, d.len()), ramp_levels(effect, k)))
                }
                Json::Arr(d) if is_nums(d) => {
                    let s = num_step(effect, k);
                    let given = given.and_then(Json::as_array).unwrap_or(d);
                    LookValue::Nums(given.iter().map(|v| step(to_number(Some(v)), s)).collect())
                }
                _ => continue,
            };
            values.push((k.as_str().into(), value));
        }
        if let Some(given) = opts.json.as_object() {
            let dropped: Vec<&str> =
                given.iter().map(|(k, _)| k.as_str()).filter(|k| !values.iter().any(|(v, _)| &**v == *k)).collect();
            if !dropped.is_empty() {
                warn_once(effect, &dropped);
            }
        }
        EffectLook { values, shape }
    }

    /// The rounded values back as options, in `meta.options` order, with the shape's actor as `Opts::actor`.
    pub fn opts(&self, effect: &'static Effect) -> Opts {
        let mut o = Opts::new();
        for (k, v) in &self.values {
            let json = match v {
                LookValue::Steps(n) => Json::Num(unstep(*n, num_step(effect, k))),
                LookValue::Flag(b) => Json::Bool(*b),
                LookValue::Text(s) => Json::Str(s.to_string()),
                LookValue::Ramp(r) => Json::Arr(
                    r.colors()
                        .iter()
                        .map(|&c| if c >> 24 == 0xff { Json::Str(to_hex(c)) } else { Json::Num(f64::from(c)) })
                        .collect(),
                ),
                LookValue::Nums(ns) => {
                    let s = num_step(effect, k);
                    Json::Arr(ns.iter().map(|&n| Json::Num(unstep(n, s))).collect())
                }
            };
            o.json.set(&**k, json);
        }
        o.actor = self.shape.as_ref().map(|s| Actor::clone(&s.actor));
        o
    }

    /// The rounded value of option `key`, if it is a look field.
    pub fn get(&self, key: &str) -> Option<&LookValue> {
        self.values.iter().find(|(k, _)| &**k == key).map(|(_, v)| v)
    }

    pub fn shape(&self) -> Option<&Shape> {
        self.shape.as_ref()
    }
}

/// `value` as a whole count of `step` (round half away from zero, saturating; NaN is 0). A step that is not a
/// positive finite number counts as 1. Steps whose inverse is a whole number (0.1, 0.25) multiply by it, so
/// decimal values on the step round exactly.
pub fn step(value: f64, step: f64) -> i32 {
    let n = match inverse(step) {
        Some(k) => value * k,
        None => value / valid(step),
    };
    n.round() as i32
}

/// The value of `n` steps of `step`: `n / k` for an inverse `k`, so 15 steps of 0.1 give exactly 1.5.
fn unstep(n: i32, step: f64) -> f64 {
    match inverse(step) {
        Some(k) => f64::from(n) / k,
        None => f64::from(n) * valid(step),
    }
}

fn valid(step: f64) -> f64 {
    if step.is_finite() && step > 0.0 { step } else { 1.0 }
}

/// The whole-number inverse of a step at most 1, if it has one.
fn inverse(step: f64) -> Option<f64> {
    let k = 1.0 / valid(step);
    let r = k.round();
    (k >= 1.0 && (k - r).abs() <= 1e-9 * k).then_some(r)
}

fn step_of(effect: &Effect, key: &str) -> Option<Step> {
    effect.meta.steps.iter().find(|(k, _)| *k == key).map(|&(_, s)| s)
}

/// The rounding step of a number option: its `meta.steps` entry, else its control's step (a count rounds to 1),
/// else 1.
fn num_step(effect: &Effect, key: &str) -> f64 {
    match step_of(effect, key) {
        Some(Step::Num(s)) => s,
        _ => match effect.meta.controls.iter().find(|c| c.key == key).map(|c| c.kind) {
            Some(ControlKind::Num { step, .. }) => step,
            Some(ControlKind::Glow) => 0.1,
            _ => 1.0,
        },
    }
}

fn ramp_levels(effect: &Effect, key: &str) -> u8 {
    match step_of(effect, key) {
        Some(Step::Ramp(n)) => n,
        _ => RAMP_LEVELS,
    }
}

/// A non-empty array of `#rgb`/`#rrggbb`/`#rrggbbaa` strings.
fn is_colour_ramp(a: &[Json]) -> bool {
    !a.is_empty()
        && a.iter().all(|c| {
            c.as_str().is_some_and(|s| {
                let b = s.as_bytes();
                (4..=9).contains(&b.len()) && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
            })
        })
}

fn is_nums(a: &[Json]) -> bool {
    !a.is_empty() && a.iter().all(|v| matches!(v, Json::Num(_)))
}

/// Effects already warned about dropped keys, and the warnings not yet taken.
static WARNINGS: Mutex<(Vec<EffectId>, Vec<String>)> = Mutex::new((Vec::new(), Vec::new()));

fn warn_once(effect: &'static Effect, dropped: &[&str]) {
    let id = EffectId::of(effect);
    let mut w = WARNINGS.lock().unwrap_or_else(|e| e.into_inner());
    if w.0.contains(&id) {
        return;
    }
    w.0.push(id);
    w.1.push(format!(
        "pixelfx: effect `{}`: options not in its look dropped: {}",
        effect.meta.name,
        dropped.join(", ")
    ));
}

/// Takes the warnings [`EffectLook::new`] queued (one per effect that had options dropped, for the life of the
/// process), for the engine to log at warning level. The queue is process-wide.
pub fn take_warnings() -> Vec<String> {
    std::mem::take(&mut WARNINGS.lock().unwrap_or_else(|e| e.into_inner()).1)
}
