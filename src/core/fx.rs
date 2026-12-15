//! Frames, options, effect modules and live effect instances (port of `fx.js`).

use super::act::Act;
use super::actor::{stock_actor, Actor};
use super::color::{fit, hex, to_hex};
use super::emission::bloom;
use super::extent::Extent;
use super::js::{self, Json};
use super::math::{clamp01, Rect};
use super::painter::{Layer, Pass, Painter};

/// An optional hook run on each finished colour layer of a baked frame: the layer, its RGBA8 bytes, width,
/// height. The bytes are the layer's drawn rect (`Bake::drawn`), so width and height are the rect's, not the
/// canvas's. A game uses it to snap colours to its palette; the baker never runs it on Light.
pub type PostPaint = std::sync::Arc<dyn Fn(Layer, &mut [u8], u32, u32) + Send + Sync>;

/// The id of an actor shape the game registered; looks that wrap a body hash the shape by this id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShapeId(pub u32);

/// A frame: w x h pixels whose top-left sits at (ox, oy) in world space. `color` holds opaque pixels,
/// `light` additive glow; `composite()` puts them together.
///
/// A split frame (`create_split_frame`) keeps a colour buffer per `Layer::COLORS`: `color` is the one being
/// painted, the others wait in `split.parked`. `on` swaps them.
///
/// Every buffer keeps the box it was written in since the last `clear_frame` (`drawn_box`): the painter
/// grows it, and code writing `color` or `light` directly calls `mark` or `mark_all`.
#[derive(Clone, Debug)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub ox: i32,
    pub oy: i32,
    pub color: Vec<u32>,
    pub light: Vec<u32>,
    split: Option<Split>,
    color_box: Dirty,
    light_box: Dirty,
    /// How strongly each pixel of `color` emits light (see `emission`): follows `color` across `on`. Allocated by the
    /// first emitting write to the layer, and kept (cleared with the frame) once there.
    emit: Option<Vec<f32>>,
}

/// The colour layers not being painted, indexed as `Layer::COLORS`; the slot of the one on is empty.
#[derive(Clone, Debug)]
struct Split {
    parked: [Vec<u32>; 3],
    parked_emit: [Option<Vec<f32>>; 3],
    boxes: [Dirty; 3],
    on: usize,
}

/// The box a buffer was written in, in frame pixels, both corners inside; empty when a far corner is before its
/// near one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dirty {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Dirty {
    pub(crate) const EMPTY: Dirty = Dirty { x0: i32::MAX, y0: i32::MAX, x1: i32::MIN, y1: i32::MIN };

    #[inline]
    pub(crate) fn grow(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.x0 = self.x0.min(x0);
        self.y0 = self.y0.min(y0);
        self.x1 = self.x1.max(x1);
        self.y1 = self.y1.max(y1);
    }

    pub(crate) fn rect(self) -> Option<Rect> {
        (self.x0 <= self.x1 && self.y0 <= self.y1).then(|| Rect { x: self.x0, y: self.y0, w: self.x1 - self.x0 + 1, h: self.y1 - self.y0 + 1 })
    }

    /// Zero the box in `buf` (rows `w` wide), keeping the box.
    pub(crate) fn zero<T: Copy + Default>(&self, buf: &mut [T], w: usize) {
        if let Some(r) = self.rect() {
            let (x0, x1) = (r.x as usize, (r.x + r.w) as usize);
            for y in r.y as usize..(r.y + r.h) as usize {
                buf[y * w + x0..y * w + x1].fill(T::default());
            }
        }
    }

    /// Zero the box in `buf` (rows `w` wide) and forget it.
    pub(crate) fn clear<T: Copy + Default>(&mut self, buf: &mut [T], w: usize) {
        self.zero(buf, w);
        *self = Dirty::EMPTY;
    }
}

/// `createFrame(w, h, ox, oy)`
pub fn create_frame(w: usize, h: usize, ox: i32, oy: i32) -> Frame {
    Frame { w, h, ox, oy, color: vec![0; w * h], light: vec![0; w * h], split: None, color_box: Dirty::EMPTY, light_box: Dirty::EMPTY, emit: None }
}
/// A frame with a colour buffer per layer, painting Base.
pub fn create_split_frame(w: usize, h: usize, ox: i32, oy: i32) -> Frame {
    let n = w * h;
    let split = Split { parked: [vec![0; n], Vec::new(), vec![0; n]], parked_emit: [None, None, None], boxes: [Dirty::EMPTY; 3], on: 1 };
    Frame { w, h, ox, oy, color: vec![0; n], light: vec![0; n], split: Some(split), color_box: Dirty::EMPTY, light_box: Dirty::EMPTY, emit: None }
}
/// `clearFrame(f)`: zeroes only the box each buffer was written in.
pub fn clear_frame(f: &mut Frame) -> &mut Frame {
    let w = f.w;
    // emission only ever sits where colour was written, so each plane clears with its colour's box
    if let Some(e) = f.emit.as_mut() {
        f.color_box.zero(e, w);
    }
    f.color_box.clear(&mut f.color, w);
    f.light_box.clear(&mut f.light, w);
    if let Some(s) = f.split.as_mut() {
        for ((b, d), e) in s.parked.iter_mut().zip(&mut s.boxes).zip(&mut s.parked_emit) {
            if let Some(e) = e {
                d.zero(e, w);
            }
            d.clear(b, w);
        }
    }
    f
}

impl Frame {
    /// The box of the pixels written on `layer` since the last `clear_frame`, in frame pixels (0..w, 0..h);
    /// None when nothing was. Back and Front of a frame that isn't split are always None.
    pub fn drawn_box(&self, layer: Layer) -> Option<Rect> {
        if layer == Layer::Light {
            return self.light_box.rect();
        }
        match &self.split {
            Some(s) => {
                let i = Layer::COLORS.iter().position(|&l| l == layer).unwrap();
                if i == s.on {
                    self.color_box.rect()
                } else {
                    s.boxes[i].rect()
                }
            }
            None if layer == Layer::Base => self.color_box.rect(),
            None => None,
        }
    }
    /// Note that the colour being painted and the light may hold pixels in `r` (frame pixels, cut to the frame):
    /// for code that writes `color` or `light` directly.
    pub fn mark(&mut self, r: Rect) {
        let x0 = r.x.max(0);
        let y0 = r.y.max(0);
        let x1 = (r.x.saturating_add(r.w) - 1).min(self.w as i32 - 1);
        let y1 = (r.y.saturating_add(r.h) - 1).min(self.h as i32 - 1);
        if x0 <= x1 && y0 <= y1 {
            self.color_box.grow(x0, y0, x1, y1);
            self.light_box.grow(x0, y0, x1, y1);
        }
    }
    /// Note that the colour being painted and the light may hold pixels anywhere: for code that writes `color` or
    /// `light` directly where the box isn't known. (Only those two buffers can be written from outside.)
    pub fn mark_all(&mut self) {
        self.mark(Rect { x: 0, y: 0, w: self.w as i32, h: self.h as i32 });
    }
    /// The colour pixel `i` was just written opaque at emission strength `k` (0: it does not emit). A layer without a
    /// plane has nothing to clear, so only an emitting write makes one. For code that writes `color` directly, with
    /// `Painter::emit_strength`.
    #[inline]
    pub fn emit_put(&mut self, i: usize, k: f32) {
        match self.emit.as_mut() {
            Some(e) => e[i] = k,
            None if k > 0.0 => self.plane()[i] = k,
            None => {}
        }
    }
    /// The colour pixel `i` was just blended at alpha `a` with emission strength `k`: the colour's own "over" rule. For
    /// code that writes `color` directly, like `emit_put`.
    #[inline]
    pub fn emit_blend(&mut self, i: usize, k: f32, a: f32) {
        match self.emit.as_mut() {
            Some(e) => e[i] = e[i] * (1.0 - a) + k * a,
            None if k > 0.0 => self.plane()[i] = k * a,
            None => {}
        }
    }
    /// Whether a write at emission strength `k` has to touch the plane: it emits, or the layer already has one to keep true.
    #[inline]
    pub(crate) fn tracks_emit(&self, k: f32) -> bool {
        k > 0.0 || self.emit.is_some()
    }
    /// The colour pixels `i0..=i1` were just written opaque at emission strength `k`.
    #[inline]
    pub(crate) fn emit_fill(&mut self, i0: usize, i1: usize, k: f32) {
        match self.emit.as_mut() {
            Some(e) => e[i0..=i1].fill(k),
            None if k > 0.0 => self.plane()[i0..=i1].fill(k),
            None => {}
        }
    }
    /// The emission strength of colour pixel `i` (0 without a plane).
    #[inline]
    pub(crate) fn emit_at(&self, i: usize) -> f32 {
        self.emit.as_ref().map_or(0.0, |e| e[i])
    }
    fn plane(&mut self) -> &mut Vec<f32> {
        let n = self.w * self.h;
        self.emit.get_or_insert_with(|| vec![0.0; n])
    }
    /// Take the emission of `other`'s colour being painted, for a frame that starts as a copy of its colour.
    pub(crate) fn copy_emit_from(&mut self, other: &Frame) {
        match (&other.emit, self.emit.as_mut()) {
            (Some(o), Some(e)) => e.copy_from_slice(o),
            (Some(o), None) => self.emit = Some(o.clone()),
            (None, Some(e)) => e.fill(0.0),
            (None, None) => {}
        }
    }
    /// The painter wrote the colour being painted in the box (`x0`, `y0`)..=(`x1`, `y1`), already inside the frame.
    #[inline]
    pub(crate) fn mark_color(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.color_box.grow(x0, y0, x1, y1);
    }
    /// The painter wrote the light in the box (`x0`, `y0`)..=(`x1`, `y1`), already inside the frame.
    #[inline]
    pub(crate) fn mark_light(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.light_box.grow(x0, y0, x1, y1);
    }
    pub fn is_split(&self) -> bool {
        self.split.is_some()
    }
    /// The colour layer being painted: Base when the frame isn't split.
    pub fn layer(&self) -> Layer {
        self.split.as_ref().map_or(Layer::Base, |s| Layer::COLORS[s.on])
    }
    /// Paint `layer` from now on. Does nothing when the frame isn't split or for Light (light has its own buffer).
    pub fn on(&mut self, layer: Layer) {
        let Some(s) = self.split.as_mut() else { return };
        let Some(i) = Layer::COLORS.iter().position(|&l| l == layer) else { return };
        if i == s.on {
            return;
        }
        std::mem::swap(&mut self.color, &mut s.parked[s.on]);
        std::mem::swap(&mut self.color_box, &mut s.boxes[s.on]);
        std::mem::swap(&mut self.emit, &mut s.parked_emit[s.on]);
        std::mem::swap(&mut self.color, &mut s.parked[i]);
        std::mem::swap(&mut self.color_box, &mut s.boxes[i]);
        std::mem::swap(&mut self.emit, &mut s.parked_emit[i]);
        s.on = i;
    }
    /// A layer's pixels; empty for Back and Front when the frame isn't split.
    pub fn pixels(&self, layer: Layer) -> &[u32] {
        if layer == Layer::Light {
            return &self.light;
        }
        match &self.split {
            Some(s) => {
                let i = Layer::COLORS.iter().position(|&l| l == layer).unwrap();
                if i == s.on {
                    &self.color
                } else {
                    &s.parked[i]
                }
            }
            None if layer == Layer::Base => &self.color,
            None => &[],
        }
    }
}

impl Frame {
    /// How strongly each pixel of a colour layer emits light, in strength units (not boosted; see `emission::layer_emit`):
    /// `None` when nothing was drawn with emission on the layer since the frame was created.
    pub fn emission(&self, layer: Layer) -> Option<&[f32]> {
        match &self.split {
            Some(s) => {
                let i = Layer::COLORS.iter().position(|&l| l == layer)?;
                if i == s.on {
                    self.emit.as_deref()
                } else {
                    s.parked_emit[i].as_deref()
                }
            }
            None if layer == Layer::Base => self.emit.as_deref(),
            None => None,
        }
    }
}

/// `painterFor(frame)`: a reset painter over the frame.
pub fn painter_for(frame: &mut Frame) -> Painter<'_> {
    Painter::new(frame)
}

// ---------------------------------------------------------------------------------------------------------
// Options

/// JS truthiness of a JSON value (`undefined` is `None`).
pub fn truthy(v: Option<&Json>) -> bool {
    match v {
        None | Some(Json::Null) => false,
        Some(Json::Bool(b)) => *b,
        Some(Json::Num(n)) => *n != 0.0 && !n.is_nan(),
        Some(Json::Str(s)) => !s.is_empty(),
        Some(_) => true,
    }
}
/// JS `ToNumber` of a JSON value (`undefined` → NaN).
pub fn to_number(v: Option<&Json>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Json::Null) => 0.0,
        Some(Json::Bool(b)) => *b as u8 as f64,
        Some(Json::Num(n)) => *n,
        Some(Json::Str(s)) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        Some(Json::Arr(a)) => match a.len() {
            0 => 0.0,
            1 => to_number(Some(&Json::Str(js_string(&a[0])))),
            _ => f64::NAN,
        },
        Some(Json::Obj(_)) => f64::NAN,
    }
}
/// JS `String(v)` of a JSON value.
pub fn js_string(v: &Json) -> String {
    match v {
        Json::Null => "null".into(),
        Json::Bool(b) => b.to_string(),
        Json::Num(n) => js::num_to_string(*n),
        Json::Str(s) => s.clone(),
        Json::Arr(a) => a.iter().map(|x| if x.is_null() { String::new() } else { js_string(x) }).collect::<Vec<_>>().join(","),
        Json::Obj(_) => "[object Object]".into(),
    }
}
/// A color option: a hex string or a color number.
pub fn json_color(v: &Json) -> u32 {
    match v {
        Json::Str(s) => hex(s),
        Json::Num(n) => js::u32(*n),
        _ => hex(&js_string(v)),
    }
}

/// An effect's options: an insertion-ordered object (its `meta.options` defaults with the caller's on top,
/// see `resolve_options`) plus the reserved actor. Accessors mirror the JS coercions effects rely on.
#[derive(Clone, Debug)]
pub struct Opts {
    pub json: Json,
    pub actor: Option<Actor>,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { json: Json::Obj(Vec::new()), actor: None }
    }
}

impl Opts {
    pub fn new() -> Opts {
        Opts::default()
    }
    /// From a JSON object (panics on anything else).
    pub fn from_json(json: Json) -> Opts {
        assert!(matches!(json, Json::Obj(_)), "options must be an object");
        Opts { json, actor: None }
    }
    /// `o[k]` (None = undefined).
    pub fn get(&self, k: &str) -> Option<&Json> {
        self.json.get(k)
    }
    /// `o[k] !== undefined`
    pub fn has(&self, k: &str) -> bool {
        self.get(k).is_some()
    }
    /// `o[k] = v` (keeps an existing key's position).
    pub fn set(&mut self, k: &str, v: impl Into<Json>) -> &mut Self {
        self.json.set(k, v.into());
        self
    }
    /// `o[k]` as a number, as JS arithmetic sees it (undefined → NaN).
    pub fn num(&self, k: &str) -> f64 {
        to_number(self.get(k))
    }
    /// `o[k] ?? d`
    pub fn num_or(&self, k: &str, d: f64) -> f64 {
        match self.get(k) {
            None | Some(Json::Null) => d,
            v => to_number(v),
        }
    }
    /// `!!o[k]`
    pub fn flag(&self, k: &str) -> bool {
        truthy(self.get(k))
    }
    /// `o[k]` as a string (empty if it isn't one).
    pub fn str(&self, k: &str) -> &str {
        self.get(k).and_then(Json::as_str).unwrap_or("")
    }
    /// `String(o[k])` ("undefined" when missing).
    pub fn text(&self, k: &str) -> String {
        self.get(k).map_or_else(|| "undefined".into(), js_string)
    }
    /// `hex(o[k])`: a color option.
    pub fn color(&self, k: &str) -> u32 {
        self.get(k).map_or(0, json_color)
    }
    /// `o[k].map(hex)`: a ramp option as colors.
    pub fn ramp(&self, k: &str) -> Vec<u32> {
        self.get(k).and_then(Json::as_array).map_or_else(Vec::new, |a| a.iter().map(json_color).collect())
    }
    /// `o[k]` as a list of numbers.
    pub fn nums(&self, k: &str) -> Vec<f64> {
        self.get(k).and_then(Json::as_array).map_or_else(Vec::new, |a| a.iter().map(|x| to_number(Some(x))).collect())
    }
    /// `o.actor` (the stand-in character), if any.
    pub fn actor(&self) -> Option<&Actor> {
        self.actor.as_ref()
    }
}

// ---------------------------------------------------------------------------------------------------------
// Effect modules

/// An effect's `draw` / `drawBack`: `(p, t, o)`.
pub type DrawFn = fn(&mut Painter<'_>, f64, &Opts);
/// Builds a simulation from the options (`create` of an effect module).
pub type CreateFn = fn(&Opts) -> Box<dyn Sim>;

/// `export const meta`. Unset fields take the defaults `loadEffect` gives (`..Meta::DEFAULT`).
#[derive(Clone, Copy, Debug)]
pub struct Meta {
    pub name: &'static str,
    pub desc: &'static str,
    pub tags: &'static [&'static str],
    /// A full-screen effect (weather, transitions, an impact frame): its canvas is the screen, so it is exempt from fitting.
    pub screen: bool,
    pub duration: f64,
    pub loop_: bool,
    pub fps: f64,
    pub bg: &'static str,
    /// `meta.actor`: 0 for none, else 1 or 2 (the stand-in character's scale).
    pub actor: u8,
    /// `meta.options` as a JSON object literal (key order kept).
    pub options: &'static str,
    /// The canvas of a look from its resolved options: a fixed size (`fixed!`) or the effect's reach times its fit
    /// (`reach!`).
    pub canvas: CanvasSpec,
    /// The human-facing controls over `options`, in display order, grouped by the building block they shape.
    pub controls: &'static [Control],
    /// How finely each option is rounded into a look. Unlisted numbers round to whole units, ramps to 8 levels.
    pub steps: &'static [(&'static str, Step)],
    /// The placement modes it supports.
    pub placements: Placements,
    /// Whether it may be drawn at any angle, not only quarter turns.
    pub free_angle: bool,
    /// How many random versions (seeds) one look has.
    pub variants: u8,
}

/// A look's canvas: its size in pixels and the effect's origin in it. A look plays `render::frame_count` frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub size: [f64; 2],
    pub origin: [f64; 2],
}

/// How a look's canvas follows its options.
#[derive(Clone, Copy, Debug)]
pub enum CanvasSpec {
    /// A size and origin the effect names itself: screen effects, fixtures.
    Fixed(fn(&Opts) -> Geometry),
    /// The effect's reach, unfitted, and its fit `[width, height]`: each side of the reach is scaled by its axis'
    /// factor and padded by `PAD` px (`Extent::fitted`), then rounded outward to whole pixels. Whatever an effect
    /// draws outside is cut off.
    Reach(fn(&Opts) -> Extent, [f64; 2]),
}

impl CanvasSpec {
    /// The canvas for the resolved options `o`.
    pub fn geometry(&self, o: &Opts) -> Geometry {
        match *self {
            CanvasSpec::Fixed(f) => f(o),
            CanvasSpec::Reach(reach, fit) => reach(o).fitted(fit).geometry(),
        }
    }
    /// The canvas as an `Extent` around the origin: what the effect itself bakes (fit, pad and rounding included).
    /// A move unions this for each child.
    pub fn extent(&self, o: &Opts) -> Extent {
        let Geometry { size: [w, h], origin: [x, y] } = self.geometry(o);
        Extent::new(x, y, w - x, h - y)
    }
}

/// A `Meta::canvas` that never changes: `fixed!(size: [w, h], origin: [x, y])`.
#[macro_export]
macro_rules! fixed {
    (size: $size:expr, origin: $origin:expr $(,)?) => {
        $crate::core::fx::CanvasSpec::Fixed(|_| $crate::core::fx::Geometry { size: $size, origin: $origin })
    };
}

/// A `Meta::canvas` that follows the effect's reach: `reach!(extent)` takes `fn(&Opts) -> Extent` at the default fit
/// (`extent::FIT`), `reach!(extent, fit: [w, h])` at its own.
#[macro_export]
macro_rules! reach {
    ($reach:expr $(,)?) => {
        $crate::core::fx::CanvasSpec::Reach($reach, $crate::core::extent::FIT)
    };
    ($reach:expr, fit: $fit:expr $(,)?) => {
        $crate::core::fx::CanvasSpec::Reach($reach, $fit)
    };
}

/// How one option is rounded into a look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// A number, rounded to whole multiples of this.
    Num(f64),
    /// A colour ramp, each colour rounded to this many levels per channel.
    Ramp(u8),
}

/// One option shown to a person: what it is called, which part of the effect it shapes, and its valid values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    /// The `meta.options` key it sets.
    pub key: &'static str,
    pub label: &'static str,
    /// The building block it belongs to ("Smoke", "Rings", "Debris"); controls of one group are shown together.
    pub group: &'static str,
    /// One short sentence on what changing it does; may be empty.
    pub help: &'static str,
    pub kind: ControlKind,
}

impl Control {
    /// The Glow control that ends a group: how much light the group's pixels throw; 0 is off.
    pub const fn glow(key: &'static str, group: &'static str) -> Control {
        Control { key, label: "Glow", group, help: "Light this throws; off removes it.", kind: ControlKind::Glow }
    }
}

/// What values a control takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControlKind {
    /// A number in `min..=max`, moved in multiples of `step`.
    Num { min: f64, max: f64, step: f64 },
    /// A whole number (a count) in `min..=max`.
    Count { min: u32, max: u32 },
    Flag,
    /// A light strength in 0..=2 in steps of 0.1; 0 is off.
    Glow,
    /// One `"#rrggbb"` colour.
    Color,
    /// A colour ramp, dark to bright; any of `color::pal::ALL` can replace it whole.
    Palette,
    /// One of these strings.
    Choice(&'static [&'static str]),
}

/// A set of placement modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Placements(u8);

impl Placements {
    /// One frame at a pivot.
    pub const FRAME: Placements = Placements(1);
    /// A horizontally seamless frame tiled along a line.
    pub const STRIP: Placements = Placements(2);
    /// Both sets together.
    pub const fn union(self, other: Placements) -> Placements {
        Placements(self.0 | other.0)
    }
    /// Whether every mode of `other` is in the set.
    pub const fn contains(self, other: Placements) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for Placements {
    type Output = Placements;
    fn bitor(self, other: Placements) -> Placements {
        self.union(other)
    }
}

impl Meta {
    /// `loadEffect`'s defaults: fps 30, bg "dark", loop false, duration 1, no tags, no options.
    pub const DEFAULT: Meta = Meta {
        name: "",
        desc: "",
        tags: &[],
        screen: false,
        duration: 1.0,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        actor: 0,
        options: "{}",
        canvas: fixed!(size: [0.0, 0.0], origin: [0.0, 0.0]),
        controls: &[],
        steps: &[],
        placements: Placements::FRAME,
        free_angle: false,
        variants: 1,
    };
    /// `meta.options`, parsed.
    pub fn options(&self) -> Json {
        js::json_parse(self.options).unwrap_or_else(|e| panic!("{}: bad meta.options JSON: {e}", self.name))
    }
}

/// A simulation: what `export function create(o)` returns. `Send`, so a bake can run on a worker thread.
pub trait Sim: Send {
    /// `update(dt, o)`; createFx calls it in steps of at most 1/120 s.
    fn update(&mut self, _dt: f64, _o: &Opts) {}
    /// `draw(p, t, o)`
    fn draw(&mut self, p: &mut Painter<'_>, t: f64, o: &Opts);
    /// `drawBack(p, t, o)`; only called when `has_draw_back()` (the JS object had a drawBack).
    fn draw_back(&mut self, _p: &mut Painter<'_>, _t: f64, _o: &Opts) {}
    fn has_draw_back(&self) -> bool {
        false
    }
}

/// An effect module: its meta and whichever of draw / drawBack / create / act / actorAlpha it exports.
pub struct Effect {
    pub meta: Meta,
    pub draw: Option<DrawFn>,
    pub draw_back: Option<DrawFn>,
    pub create: Option<CreateFn>,
    /// `export const act`, built on demand.
    pub act: Option<fn() -> Act>,
    /// `export function actorAlpha(t, o)`
    pub actor_alpha: Option<fn(f64, &Opts) -> f64>,
}

impl Effect {
    /// All exports unset, for `..Effect::EMPTY`.
    pub const EMPTY: Effect = Effect { meta: Meta::DEFAULT, draw: None, draw_back: None, create: None, act: None, actor_alpha: None };
}

const FADE: f64 = 0.3;

fn is_ramp(v: Option<&Json>) -> bool {
    let Some(Json::Arr(a)) = v else { return false };
    !a.is_empty()
        && a.iter().all(|c| match c {
            Json::Num(_) => true,
            Json::Str(s) => {
                let b = s.as_bytes();
                b.len() >= 4 && b.len() <= 9 && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
            }
            _ => false,
        })
}

/// An effect's options: its defaults with the caller's on top. A color ramp of a different length than its
/// default is resampled to the default's length (as hex strings).
pub fn resolve_options(meta: &Meta, o: &Opts) -> Opts {
    let defs = meta.options();
    let mut opts = Opts { json: defs.clone(), actor: o.actor.clone() };
    if let Json::Obj(m) = &o.json {
        for (k, v) in m {
            opts.json.set(k.clone(), v.clone());
        }
    }
    if let Json::Obj(m) = &defs {
        for (k, def) in m {
            let ov = o.get(k);
            if is_ramp(Some(def)) && is_ramp(ov) {
                let list = ov.unwrap().as_array().unwrap();
                let n = def.as_array().unwrap().len();
                if list.len() != n {
                    let cols: Vec<u32> = list.iter().map(json_color).collect();
                    opts.json.set(k.clone(), Json::Arr(fit(&cols, n).into_iter().map(|c| Json::Str(to_hex(c))).collect()));
                }
            }
        }
    }
    if meta.actor != 0 && opts.actor.is_none() {
        opts.actor = Some(stock_actor(if meta.actor == 2 { 2 } else { 1 }));
    }
    opts
}

/// A live instance of an effect: `{ update(dt), draw(frame, pass), stop(), done() }`.
pub struct FxInstance {
    pub effect: &'static Effect,
    pub meta: &'static Meta,
    pub options: Opts,
    sim: Option<Box<dyn Sim>>,
    t: f64,
    stop_at: f64,
}

/// `createFx(mod, o)`
pub fn create_fx(effect: &'static Effect, o: &Opts) -> FxInstance {
    let meta = &effect.meta;
    let options = resolve_options(meta, o);
    let sim = effect.create.map(|create| create(&options));
    FxInstance { effect, meta, options, sim, t: 0.0, stop_at: f64::INFINITY }
}

// A bake moves its instance to a worker thread.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<FxInstance>();
};

impl FxInstance {
    pub fn t(&self) -> f64 {
        self.t
    }
    /// Jump to time `t`: only for an instance without a sim, whose frames are a pure function of `t`.
    pub fn seek(&mut self, t: f64) {
        debug_assert!(self.sim.is_none(), "{}: seek on a sim effect", self.meta.name);
        self.t = t;
    }
    pub fn update(&mut self, dt: f64) {
        self.t += dt;
        let Some(sim) = self.sim.as_mut() else { return };
        // simulations step at 120 Hz or finer whatever the caller's frame rate
        let n = js::max(1.0, (dt * 120.0 - 1e-9).ceil());
        let mut i = 0.0;
        while i < n {
            sim.update(dt / n, &self.options);
            i += 1.0;
        }
    }
    /// `draw(frame, pass)`: Some(Back) draws what goes behind a character, Some(Front) what goes in front,
    /// None both.
    pub fn draw(&mut self, frame: &mut Frame, pass: Option<Pass>) {
        let was = frame.layer();
        let o = &self.options;
        let mut p = Painter::new(frame);
        p.place(o.num_or("x", 0.0), o.num_or("y", 0.0), o.flag("flip"), o.num_or("angle", 0.0));
        p.fade = if self.stop_at == f64::INFINITY { 1.0 } else { clamp01(1.0 - (self.t - self.stop_at) / FADE) };
        p.light_k = o.num_or("light", 1.0);
        let d = self.meta.duration;
        let tt = if self.meta.loop_ { self.t % d } else { js::min(self.t, d) };
        let back = pass != Some(Pass::Front);
        let front = pass != Some(Pass::Back);
        match self.sim.as_mut() {
            Some(sim) => {
                if back && sim.has_draw_back() {
                    p.pass = Pass::Back;
                    p.on(Layer::Back);
                    sim.draw_back(&mut p, tt, o);
                }
                if front {
                    p.pass = Pass::Front;
                    p.on(Layer::Base);
                    sim.draw(&mut p, tt, o);
                }
            }
            None => {
                if back {
                    if let Some(db) = self.effect.draw_back {
                        p.pass = Pass::Back;
                        p.on(Layer::Back);
                        db(&mut p, tt, o);
                    }
                }
                if front {
                    p.pass = Pass::Front;
                    p.on(Layer::Base);
                    if let Some(dr) = self.effect.draw {
                        dr(&mut p, tt, o);
                    }
                }
            }
        }
        p.on(was);
    }
    /// Let it end: loops fade out, one-shots cut short.
    pub fn stop(&mut self) {
        if self.stop_at == f64::INFINITY {
            self.stop_at = self.t;
        }
    }
    pub fn done(&self) -> bool {
        self.t - self.stop_at >= FADE || (!self.meta.loop_ && self.t >= self.meta.duration)
    }
}

/// What `composite` puts behind the frame.
#[derive(Clone, Copy)]
pub enum Bg<'a> {
    /// `null`: transparent.
    None,
    /// One color.
    Flat(u32),
    /// A buffer of the frame's size.
    Buf(&'a [u32]),
}

/// A JS number stored into a Uint8ClampedArray: NaN → 0, clamped, rounded half to even.
#[inline]
pub fn clamp_u8(x: f64) -> u8 {
    if !(x > 0.0) {
        0
    } else if x >= 255.0 {
        255
    } else {
        x.round_ties_even() as u8
    }
}

/// Color over a background, plus light, into RGBA bytes (w * h * 4). What the colour emits (`Frame::emission`) adds
/// the bloom a game's glow would (`emission::bloom`).
pub fn composite<'o>(f: &Frame, out: &'o mut [u8], bg: Bg, light_k: f64) -> &'o mut [u8] {
    let bloom = bloom(f, &[f.layer()]);
    for i in 0..f.w * f.h {
        let px = mix_px(f.color[i], f.light[i] & 0xffffff, bloom_at(&bloom, i), bg_at(bg, i), light_k);
        out[i * 4..i * 4 + 4].copy_from_slice(&px);
    }
    out
}

#[inline]
fn bg_at(bg: Bg, i: usize) -> Option<u32> {
    match bg {
        Bg::None => None,
        Bg::Flat(k) => Some(k),
        Bg::Buf(buf) => Some(buf[i]),
    }
}

/// The bloom to add at pixel `i`: none where it is too faint to change a byte.
#[inline]
fn bloom_at(bloom: &Option<Vec<[f32; 3]>>, i: usize) -> Option<[f32; 3]> {
    bloom.as_ref().map(|b| b[i]).filter(|b| b.iter().any(|&v| v >= 0.5))
}

/// One pixel of `composite`: color c over the background (None: transparent), plus light l (rgb only) and bloom
/// (0..=255 per channel, added like light but not scaled by `light_k`).
#[inline]
fn mix_px(c: u32, l: u32, bloom: Option<[f32; 3]>, bg: Option<u32>, light_k: f64) -> [u8; 4] {
    let (mut r, mut g, mut b, mut a);
    let ca = c >> 24;
    let ch = |v: u32, s: u32| ((v >> s) & 255) as f64;
    if ca == 255 {
        r = ch(c, 0);
        g = ch(c, 8);
        b = ch(c, 16);
        a = 255.0;
    } else if let Some(k) = bg {
        let fa = ca as f64 / 255.0;
        r = ch(c, 0) * fa + ch(k, 0) * (1.0 - fa);
        g = ch(c, 8) * fa + ch(k, 8) * (1.0 - fa);
        b = ch(c, 16) * fa + ch(k, 16) * (1.0 - fa);
        a = 255.0;
    } else {
        r = ch(c, 0);
        g = ch(c, 8);
        b = ch(c, 16);
        a = ca as f64;
    }
    if l != 0 || bloom.is_some() {
        let [er, eg, eb] = bloom.map_or([0.0; 3], |b| b.map(f64::from));
        let lr = ch(l, 0) * light_k + er;
        let lg = ch(l, 8) * light_k + eg;
        let lb = ch(l, 16) * light_k + eb;
        if a < 255.0 {
            // over transparency: premultiply what's there, add the light, divide by the new alpha
            let pa = a / 255.0;
            let pr = r * pa + lr;
            let pg = g * pa + lg;
            let pb = b * pa + lb;
            let na = js::min(1.0, js::max(pa, js::max_n(&[lr, lg, lb]) / 255.0));
            if na > 0.0 {
                r = js::min(255.0, pr / na);
                g = js::min(255.0, pg / na);
                b = js::min(255.0, pb / na);
                a = na * 255.0;
            }
        } else {
            r = js::min(255.0, r + lr);
            g = js::min(255.0, g + lg);
            b = js::min(255.0, b + lb);
        }
    }
    [clamp_u8(r), clamp_u8(g), clamp_u8(b), clamp_u8(a)]
}

/// Color s over color d (straight alpha).
#[inline]
fn over(d: u32, s: u32) -> u32 {
    let sa = s >> 24;
    if sa == 0 {
        return d;
    }
    if sa == 255 || d >> 24 == 0 {
        return s;
    }
    let k = sa as f64 / 255.0;
    let ch = |n: u32| js::round(((s >> n) & 255) as f64 * k + ((d >> n) & 255) as f64 * (1.0 - k)) as u32;
    (sa.max(d >> 24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// The `show`n layers of a split frame put together in draw order over the background, into RGBA bytes.
pub fn composite_layers<'o>(f: &Frame, out: &'o mut [u8], bg: Bg, show: &[Layer]) -> &'o mut [u8] {
    let colors: Vec<&[u32]> = Layer::COLORS.iter().filter(|l| show.contains(l)).map(|&l| f.pixels(l)).filter(|b| !b.is_empty()).collect();
    let light = show.contains(&Layer::Light);
    let shown: Vec<Layer> = Layer::COLORS.iter().copied().filter(|l| show.contains(l)).collect();
    let bloom = bloom(f, &shown);
    for i in 0..f.w * f.h {
        let c = colors.iter().fold(0, |d, b| over(d, b[i]));
        let l = if light { f.light[i] & 0xffffff } else { 0 };
        out[i * 4..i * 4 + 4].copy_from_slice(&mix_px(c, l, bloom_at(&bloom, i), bg_at(bg, i), 1.0));
    }
    out
}

/// Whether pixel `c` of `layer` shows in `layer_rgba`: a colour layer's alpha above 0, the light's any colour.
#[inline]
pub(crate) fn shows(layer: Layer, c: u32) -> bool {
    if layer == Layer::Light {
        c & 0xffffff != 0
    } else {
        c >> 24 != 0
    }
}

/// One layer of a frame as straight-alpha RGBA bytes (w * h * 4); light comes out opaque where it's lit.
pub fn layer_rgba(f: &Frame, layer: Layer) -> Vec<u8> {
    layer_rgba_in(f, layer, Rect { x: 0, y: 0, w: f.w as i32, h: f.h as i32 })
}

/// The part `r` (inside the frame) of `layer_rgba`: `r.w * r.h * 4` bytes, rows of `r.w` pixels.
pub fn layer_rgba_in(f: &Frame, layer: Layer, r: Rect) -> Vec<u8> {
    let (w, h) = (r.w as usize, r.h as usize);
    let mut out = vec![0; w * h * 4];
    let px = f.pixels(layer);
    if px.is_empty() || out.is_empty() {
        return out;
    }
    for (row, out) in out.chunks_exact_mut(w * 4).enumerate() {
        let at = (r.y as usize + row) * f.w + r.x as usize;
        for (o, &c) in out.as_chunks_mut::<4>().0.iter_mut().zip(&px[at..at + w]) {
            if shows(layer, c) {
                if layer == Layer::Light {
                    o.copy_from_slice(&[c as u8, (c >> 8) as u8, (c >> 16) as u8, 255]);
                } else {
                    o.copy_from_slice(&c.to_le_bytes());
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::color::rgb;
    use crate::core::testkit::{art, drawn};
    use std::cell::RefCell;

    const RED: u32 = 0xff00_00ff;
    const GREEN: u32 = 0xff00_ff00;
    const BLUE: u32 = 0xffff_0000;

    /// One opaque pixel on `layer`, painted through a painter; the frame stays on that layer.
    fn px_on(f: &mut Frame, layer: Layer, x: f64, y: f64, c: u32) {
        let mut p = painter_for(f);
        p.on(layer);
        p.px(x, y, c);
    }

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Option<Rect> {
        Some(Rect { x, y, w, h })
    }

    // ---- Frame

    #[test]
    fn a_split_frame_starts_on_base() {
        let f = create_split_frame(2, 2, 0, 0);
        assert!(f.is_split());
        assert_eq!(f.layer(), Layer::Base);
        assert!(!create_frame(2, 2, 0, 0).is_split());
    }

    #[test]
    fn on_moves_painting_between_layers_and_earlier_pixels_stay_on_their_layer() {
        let mut f = create_split_frame(4, 1, 0, 0);
        px_on(&mut f, Layer::Base, 0.0, 0.0, RED);
        px_on(&mut f, Layer::Back, 1.0, 0.0, GREEN);
        assert_eq!(f.layer(), Layer::Back);
        px_on(&mut f, Layer::Front, 2.0, 0.0, BLUE);
        assert_eq!(f.layer(), Layer::Front);
        // back to a layer that already holds a pixel: that pixel is still there
        px_on(&mut f, Layer::Back, 3.0, 0.0, RED);
        px_on(&mut f, Layer::Base, 1.0, 0.0, BLUE);
        assert_eq!(f.layer(), Layer::Base);
        assert_eq!(art(&f, Layer::Back), ".#.#");
        assert_eq!(art(&f, Layer::Base), "##..");
        assert_eq!(art(&f, Layer::Front), "..#.");
        assert_eq!(art(&f, Layer::Light), "....");
        assert_eq!(f.pixels(Layer::Back), [0, GREEN, 0, RED]);
        assert_eq!(f.pixels(Layer::Base), [RED, BLUE, 0, 0]);
        assert_eq!(f.pixels(Layer::Front), [0, 0, BLUE, 0]);
    }

    #[test]
    fn on_does_nothing_on_a_frame_that_is_not_split() {
        let mut f = create_frame(2, 1, 0, 0);
        px_on(&mut f, Layer::Front, 0.0, 0.0, RED);
        assert_eq!(f.layer(), Layer::Base);
        assert_eq!(art(&f, Layer::Base), "#.");
        assert!(f.pixels(Layer::Back).is_empty());
        assert!(f.pixels(Layer::Front).is_empty());
        assert_eq!(drawn(&f), vec![Layer::Base]);
        assert_eq!(f.drawn_box(Layer::Back), None);
        assert_eq!(f.drawn_box(Layer::Front), None);
        assert_eq!(f.drawn_box(Layer::Base), rect(0, 0, 1, 1));
    }

    #[test]
    fn on_light_keeps_the_colour_layer() {
        let mut f = create_split_frame(2, 1, 0, 0);
        f.on(Layer::Front);
        f.on(Layer::Light);
        assert_eq!(f.layer(), Layer::Front);
        let mut p = painter_for(&mut f);
        p.on(Layer::Light);
        p.px(1.0, 0.0, RED);
        assert_eq!(art(&f, Layer::Front), ".#");
        assert_eq!(art(&f, Layer::Light), "..");
    }

    #[test]
    fn clear_frame_zeroes_what_was_painted_on_every_layer_and_the_light() {
        let mut f = create_split_frame(4, 4, 0, 0);
        {
            let mut p = painter_for(&mut f);
            p.on(Layer::Back);
            p.px(0.0, 0.0, RED);
            p.on(Layer::Base);
            p.px(1.0, 1.0, GREEN);
            p.on(Layer::Front);
            p.px(2.0, 2.0, BLUE);
            p.light(3.0, 3.0, rgb(10.0, 20.0, 30.0), 1.0);
        }
        assert_eq!(drawn(&f), Layer::ALL.to_vec());
        clear_frame(&mut f);
        assert!(drawn(&f).is_empty());
        for l in Layer::ALL {
            assert_eq!(f.drawn_box(l), None, "{}", l.name());
        }
        // still painting the layer it was on, and ready for the next frame
        assert_eq!(f.layer(), Layer::Front);
        px_on(&mut f, Layer::Front, 0.0, 0.0, RED);
        assert_eq!(drawn(&f), vec![Layer::Front]);
    }

    #[test]
    fn clear_frame_zeroes_a_plain_frame_and_its_light() {
        let mut f = create_frame(3, 1, 0, 0);
        {
            let mut p = painter_for(&mut f);
            p.px(0.0, 0.0, RED);
            p.light(2.0, 0.0, rgb(255.0, 255.0, 255.0), 1.0);
        }
        clear_frame(&mut f);
        assert_eq!(f.color, [0, 0, 0]);
        assert_eq!(f.light, [0, 0, 0]);
        assert_eq!(f.drawn_box(Layer::Base), None);
        assert_eq!(f.drawn_box(Layer::Light), None);
    }

    #[test]
    fn pixels_written_directly_survive_clear_frame_unless_marked() {
        let mut f = create_frame(4, 4, 0, 0);
        f.color[15] = RED;
        f.light[15] = rgb(1.0, 2.0, 3.0);
        px_on(&mut f, Layer::Base, 0.0, 0.0, GREEN);
        clear_frame(&mut f);
        assert_eq!(f.color[0], 0, "painted pixel is cleared");
        assert_eq!((f.color[15], f.light[15]), (RED, rgb(1.0, 2.0, 3.0)), "unmarked direct writes stay");

        f.mark(Rect { x: 3, y: 3, w: 1, h: 1 });
        clear_frame(&mut f);
        assert_eq!((f.color[15], f.light[15]), (0, 0), "marked direct writes go");
    }

    #[test]
    fn mark_covers_only_the_part_of_the_rect_inside_the_frame() {
        let mut f = create_frame(4, 4, 0, 0);
        f.color[0] = RED;
        f.color[5] = RED;
        f.mark(Rect { x: -2, y: -2, w: 3, h: 3 });
        assert_eq!(f.drawn_box(Layer::Base), rect(0, 0, 1, 1));
        clear_frame(&mut f);
        assert_eq!((f.color[0], f.color[5]), (0, RED));

        let mut g = create_frame(4, 4, 0, 0);
        g.mark(Rect { x: 8, y: 8, w: 2, h: 2 });
        g.mark(Rect { x: 1, y: 1, w: 0, h: 0 });
        assert_eq!(g.drawn_box(Layer::Base), None, "a rect outside the frame or empty marks nothing");
    }

    #[test]
    fn mark_all_makes_clear_frame_zero_every_direct_write() {
        let mut f = create_frame(4, 4, 0, 0);
        f.color[3] = RED;
        f.color[12] = GREEN;
        f.light[7] = BLUE;
        f.mark_all();
        assert_eq!(f.drawn_box(Layer::Base), rect(0, 0, 4, 4));
        assert_eq!(f.drawn_box(Layer::Light), rect(0, 0, 4, 4));
        clear_frame(&mut f);
        assert!(f.color.iter().chain(&f.light).all(|&p| p == 0));
    }

    #[test]
    fn mark_applies_to_the_layer_being_painted() {
        let mut f = create_split_frame(2, 2, 0, 0);
        f.on(Layer::Back);
        f.color[3] = RED;
        f.mark_all();
        assert_eq!(f.drawn_box(Layer::Back), rect(0, 0, 2, 2));
        assert_eq!(f.drawn_box(Layer::Base), None);
        f.on(Layer::Base);
        assert_eq!(f.drawn_box(Layer::Back), rect(0, 0, 2, 2), "the box follows its layer when parked");
        clear_frame(&mut f);
        assert_eq!(f.pixels(Layer::Back), [0, 0, 0, 0]);
    }

    #[test]
    fn drawn_box_is_the_bounding_box_of_what_was_painted_on_each_layer() {
        let mut f = create_split_frame(8, 8, 0, 0);
        {
            let mut p = painter_for(&mut f);
            p.on(Layer::Base);
            p.px(1.0, 2.0, RED);
            p.px(3.0, 3.0, RED);
            p.on(Layer::Back);
            p.px(6.0, 5.0, GREEN);
            p.light(0.0, 7.0, rgb(9.0, 9.0, 9.0), 1.0);
        }
        // Back is current, Base is parked: both answer for their own pixels
        assert_eq!(f.drawn_box(Layer::Back), rect(6, 5, 1, 1));
        assert_eq!(f.drawn_box(Layer::Base), rect(1, 2, 3, 2));
        assert_eq!(f.drawn_box(Layer::Front), None);
        assert_eq!(f.drawn_box(Layer::Light), rect(0, 7, 1, 1));
        // pixels that miss the frame leave no box
        px_on(&mut f, Layer::Front, 9.0, 9.0, BLUE);
        px_on(&mut f, Layer::Front, -1.0, 0.0, BLUE);
        assert_eq!(f.drawn_box(Layer::Front), None);
        assert_eq!(drawn(&f), vec![Layer::Back, Layer::Base, Layer::Light]);
    }

    #[test]
    fn drawn_box_is_in_frame_pixels_not_world_pixels() {
        let mut f = create_frame(8, 8, 10, 20);
        px_on(&mut f, Layer::Base, 12.0, 23.0, RED);
        assert_eq!(f.drawn_box(Layer::Base), rect(2, 3, 1, 1));
        assert_eq!(f.color[3 * 8 + 2], RED);
    }

    // ---- FxInstance::draw

    fn back_pass(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(0.0, 0.0, if p.pass == Pass::Back { RED } else { BLUE });
    }
    fn front_pass(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(1.0, 0.0, if p.pass == Pass::Front { GREEN } else { BLUE });
    }
    /// Switches layer itself: everything it paints is for the Front layer.
    fn hop_to_front(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.on(Layer::Front);
        p.px(2.0, 0.0, BLUE);
    }

    static TWO_PASS: Effect = Effect { meta: Meta { name: "two-pass", ..Meta::DEFAULT }, draw: Some(front_pass), draw_back: Some(back_pass), ..Effect::EMPTY };
    static ONLY_DRAW: Effect = Effect { meta: Meta { name: "only-draw", ..Meta::DEFAULT }, draw: Some(front_pass), ..Effect::EMPTY };
    static HOPPING: Effect = Effect { meta: Meta { name: "hopping", ..Meta::DEFAULT }, draw: Some(hop_to_front), draw_back: Some(hop_to_front), ..Effect::EMPTY };

    struct TwoPass {
        back: bool,
    }
    impl Sim for TwoPass {
        fn draw(&mut self, p: &mut Painter<'_>, t: f64, o: &Opts) {
            front_pass(p, t, o);
        }
        fn draw_back(&mut self, p: &mut Painter<'_>, t: f64, o: &Opts) {
            back_pass(p, t, o);
        }
        fn has_draw_back(&self) -> bool {
            self.back
        }
    }
    fn make_two_pass(_: &Opts) -> Box<dyn Sim> {
        Box::new(TwoPass { back: true })
    }
    fn make_front_only(_: &Opts) -> Box<dyn Sim> {
        Box::new(TwoPass { back: false })
    }
    static SIM_TWO_PASS: Effect = Effect { meta: Meta { name: "sim-two-pass", ..Meta::DEFAULT }, create: Some(make_two_pass), ..Effect::EMPTY };
    static SIM_FRONT_ONLY: Effect = Effect { meta: Meta { name: "sim-front-only", ..Meta::DEFAULT }, create: Some(make_front_only), ..Effect::EMPTY };

    #[test]
    fn draw_paints_draw_back_on_back_and_draw_on_base() {
        let mut f = create_split_frame(4, 1, 0, 0);
        create_fx(&TWO_PASS, &Opts::new()).draw(&mut f, None);
        assert_eq!(art(&f, Layer::Back), "#...");
        assert_eq!(art(&f, Layer::Base), ".#..");
        assert_eq!(art(&f, Layer::Front), "....");
        // each function saw its own pass
        assert_eq!(f.pixels(Layer::Back)[0], RED);
        assert_eq!(f.pixels(Layer::Base)[1], GREEN);
    }

    #[test]
    fn draw_with_one_pass_paints_only_that_pass() {
        let fx = || create_fx(&TWO_PASS, &Opts::new());
        let mut f = create_split_frame(4, 1, 0, 0);
        fx().draw(&mut f, Some(Pass::Back));
        assert_eq!(drawn(&f), vec![Layer::Back]);
        assert_eq!(f.pixels(Layer::Back)[0], RED);

        let mut g = create_split_frame(4, 1, 0, 0);
        fx().draw(&mut g, Some(Pass::Front));
        assert_eq!(drawn(&g), vec![Layer::Base]);
        assert_eq!(g.pixels(Layer::Base)[1], GREEN);

        // an effect without draw_back has nothing to paint behind a character
        let mut h = create_split_frame(4, 1, 0, 0);
        create_fx(&ONLY_DRAW, &Opts::new()).draw(&mut h, Some(Pass::Back));
        assert!(drawn(&h).is_empty());
    }

    #[test]
    fn draw_on_a_plain_frame_paints_both_passes_into_its_one_buffer() {
        let mut f = create_frame(4, 1, 0, 0);
        create_fx(&TWO_PASS, &Opts::new()).draw(&mut f, None);
        assert_eq!(f.color, [RED, GREEN, 0, 0]);
    }

    #[test]
    fn draw_restores_the_layer_the_frame_was_on_even_when_the_effect_switched_layers() {
        for was in Layer::COLORS {
            for fx in [&HOPPING, &TWO_PASS] {
                let mut f = create_split_frame(4, 1, 0, 0);
                f.on(was);
                create_fx(fx, &Opts::new()).draw(&mut f, None);
                assert_eq!(f.layer(), was, "{} from {}", fx.meta.name, was.name());
            }
        }
        // what the switching effect painted went to the layer it asked for, whichever layer was current
        let mut f = create_split_frame(4, 1, 0, 0);
        f.on(Layer::Back);
        create_fx(&HOPPING, &Opts::new()).draw(&mut f, None);
        assert_eq!(art(&f, Layer::Front), "..#.");
        assert_eq!(drawn(&f), vec![Layer::Front]);
    }

    #[test]
    fn a_sim_draws_its_passes_on_the_same_layers_and_restores_the_layer() {
        let mut f = create_split_frame(4, 1, 0, 0);
        f.on(Layer::Front);
        create_fx(&SIM_TWO_PASS, &Opts::new()).draw(&mut f, None);
        assert_eq!(f.layer(), Layer::Front);
        assert_eq!(f.pixels(Layer::Back)[0], RED);
        assert_eq!(f.pixels(Layer::Base)[1], GREEN);
        assert_eq!(drawn(&f), vec![Layer::Back, Layer::Base]);
    }

    #[test]
    fn a_sim_without_draw_back_never_paints_the_back_layer() {
        let mut f = create_split_frame(4, 1, 0, 0);
        create_fx(&SIM_FRONT_ONLY, &Opts::new()).draw(&mut f, None);
        assert_eq!(drawn(&f), vec![Layer::Base]);
        let mut g = create_split_frame(4, 1, 0, 0);
        create_fx(&SIM_FRONT_ONLY, &Opts::new()).draw(&mut g, Some(Pass::Back));
        assert!(drawn(&g).is_empty());
    }

    fn dot_at_origin(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(1.0, 0.0, RED);
    }
    fn lamp(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.light(0.0, 0.0, rgb(200.0, 0.0, 0.0), 1.0);
    }
    static DOT: Effect = Effect { meta: Meta { name: "dot", ..Meta::DEFAULT }, draw: Some(dot_at_origin), ..Effect::EMPTY };
    static LAMP: Effect = Effect { meta: Meta { name: "lamp", ..Meta::DEFAULT }, draw: Some(lamp), ..Effect::EMPTY };

    #[test]
    fn draw_places_the_effect_at_the_x_y_and_flip_options() {
        let draw = |o: &Opts| {
            let mut f = create_frame(8, 4, 0, 0);
            create_fx(&DOT, o).draw(&mut f, None);
            art(&f, Layer::Base)
        };
        assert_eq!(draw(&Opts::new()), ".#......\n........\n........\n........");
        let mut o = Opts::new();
        o.set("x", 3.0).set("y", 2.0);
        assert_eq!(draw(&o), "........\n........\n....#...\n........");
        // mirrored about the placement: local x = 1 goes to the left of it
        o.set("flip", true);
        assert_eq!(draw(&o), "........\n........\n.#......\n........");
        // a quarter turn about the placement: local +x points down the frame; the pixel's centre (1.5, 0.5)
        // lands at (3 - 0.5, 1 + 1.5) = (2.5, 2.5)
        let mut q = Opts::new();
        q.set("x", 3.0).set("y", 1.0).set("angle", std::f64::consts::FRAC_PI_2);
        assert_eq!(draw(&q), "........\n........\n..#.....\n........");
    }

    fn dithered(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.circle(0.0, 0.0, 7.0, RED, 0.4);
        p.line(-9.0, 8.0, 9.0, 3.0, GREEN, 0.6);
    }
    static DITHERED: Effect = Effect { meta: Meta { name: "dithered", ..Meta::DEFAULT }, draw: Some(dithered), ..Effect::EMPTY };

    /// The effect drawn at (x, y) onto `f`.
    fn draw_dithered_at(f: &mut Frame, x: f64, y: f64) {
        let mut o = Opts::new();
        o.set("x", x).set("y", y);
        create_fx(&DITHERED, &o).draw(f, None);
    }
    fn lit_cells(f: &Frame) -> Vec<(i64, i64, u32)> {
        (0..f.w * f.h).filter(|&i| f.color[i] != 0).map(|i| ((i % f.w) as i64, (i / f.w) as i64, f.color[i])).collect()
    }

    #[test]
    fn moving_an_effects_origin_translates_its_dithered_pixels_exactly() {
        let at = |x: f64, y: f64| {
            let mut f = create_frame(64, 48, 0, 0);
            draw_dithered_at(&mut f, x, y);
            lit_cells(&f)
        };
        let base = at(24.0, 20.0);
        assert!(base.iter().any(|c| c.2 == RED) && base.iter().any(|c| c.2 == GREEN));
        for (dx, dy) in [(1, 0), (0, 3), (2, 1), (3, 7), (5, 6), (4, 4)] {
            let want: Vec<_> = base.iter().map(|&(x, y, c)| (x + dx, y + dy, c)).collect();
            assert_eq!(at(24.0 + dx as f64, 20.0 + dy as f64), want, "moved by ({dx}, {dy})");
        }
    }

    #[test]
    fn each_instance_in_one_frame_dithers_from_its_own_origin() {
        // b is not a multiple of 4 away from a, so its pattern is a's moved, which the frame's phase would break
        let (a, b) = ((20.0, 20.0), (61.0, 23.0));
        let mut alone = create_frame(96, 48, 0, 0);
        draw_dithered_at(&mut alone, a.0, a.1);
        let mut want = lit_cells(&alone);
        want.extend(lit_cells(&alone).iter().map(|&(x, y, c)| (x + 41, y + 3, c)));
        want.sort_by_key(|&(x, y, _)| (y, x));
        for order in [[a, b], [b, a]] {
            let mut f = create_frame(96, 48, 0, 0);
            for at in order {
                draw_dithered_at(&mut f, at.0, at.1);
            }
            assert_eq!(lit_cells(&f), want, "drawn in the order {order:?}");
        }
    }

    #[test]
    fn the_light_option_scales_the_light_an_effect_adds() {
        let lit = |o: &Opts| {
            let mut f = create_frame(1, 1, 0, 0);
            create_fx(&LAMP, o).draw(&mut f, None);
            f.light[0]
        };
        assert_eq!(lit(&Opts::new()), 0xff00_00c8);
        let mut o = Opts::new();
        o.set("light", 0.5);
        assert_eq!(lit(&o), 0xff00_0064);
    }

    // ---- update, seek, stop, done

    fn clock(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        p.px((t * 4.0).floor(), 0.0, RED);
    }
    static ONCE: Effect = Effect { meta: Meta { name: "once", duration: 1.0, ..Meta::DEFAULT }, draw: Some(clock), ..Effect::EMPTY };
    static LOOPING: Effect = Effect { meta: Meta { name: "looping", duration: 1.0, loop_: true, ..Meta::DEFAULT }, draw: Some(clock), ..Effect::EMPTY };
    static LOOP_HALF: Effect = Effect { meta: Meta { name: "loop-half", duration: 0.5, loop_: true, ..Meta::DEFAULT }, draw: Some(clock), ..Effect::EMPTY };
    static ONCE_HALF: Effect = Effect { meta: Meta { name: "once-half", duration: 0.5, ..Meta::DEFAULT }, draw: Some(clock), ..Effect::EMPTY };
    /// A sim that draws one pixel at `floor(t * 4)`, whatever time `draw` is given.
    struct Clockwork;
    impl Sim for Clockwork {
        fn draw(&mut self, p: &mut Painter<'_>, t: f64, _o: &Opts) {
            p.px((t * 4.0).floor(), 0.0, RED);
        }
    }
    fn make_clockwork(_: &Opts) -> Box<dyn Sim> {
        Box::new(Clockwork)
    }
    static SIM_LOOP_HALF: Effect = Effect { meta: Meta { name: "sim-loop-half", duration: 0.5, loop_: true, ..Meta::DEFAULT }, create: Some(make_clockwork), ..Effect::EMPTY };
    static SIM_ONCE_HALF: Effect = Effect { meta: Meta { name: "sim-once-half", duration: 0.5, ..Meta::DEFAULT }, create: Some(make_clockwork), ..Effect::EMPTY };
    fn clock_x(fx: &mut FxInstance) -> String {
        let mut f = create_frame(8, 1, 0, 0);
        fx.draw(&mut f, None);
        art(&f, Layer::Base)
    }

    #[test]
    fn a_looping_effect_draws_at_t_modulo_its_duration_and_a_one_shot_holds_its_last_moment() {
        let mut looping = create_fx(&LOOPING, &Opts::new());
        let mut once = create_fx(&ONCE, &Opts::new());
        assert_eq!(clock_x(&mut looping), "#.......");
        looping.update(0.5);
        once.update(0.5);
        assert_eq!(clock_x(&mut looping), "..#.....");
        assert_eq!(clock_x(&mut once), "..#.....");
        looping.update(0.75);
        once.update(0.75);
        assert_eq!(looping.t(), 1.25);
        assert_eq!(clock_x(&mut looping), ".#......");
        assert_eq!(clock_x(&mut once), "....#...", "held at t = duration");
    }

    #[test]
    fn loop_time_wraps_at_the_effects_own_duration_for_draw_only_effects_and_sims() {
        // t = 0.75 with a 0.5 s duration: a loop draws at 0.25 (x = 1), a one-shot holds at 0.5 (x = 2)
        for (looping, once) in [(&LOOP_HALF, &ONCE_HALF), (&SIM_LOOP_HALF, &SIM_ONCE_HALF)] {
            let (mut l, mut o) = (create_fx(looping, &Opts::new()), create_fx(once, &Opts::new()));
            l.update(0.75);
            o.update(0.75);
            assert_eq!(clock_x(&mut l), ".#......", "{}", looping.meta.name);
            assert_eq!(clock_x(&mut o), "..#.....", "{}", once.meta.name);
        }
    }

    #[test]
    fn a_one_shot_is_done_at_its_duration_and_a_loop_is_never_done_until_stopped() {
        let mut once = create_fx(&ONCE, &Opts::new());
        for _ in 0..3 {
            once.update(0.25);
            assert!(!once.done());
        }
        once.update(0.25);
        assert!(once.done());

        let mut looping = create_fx(&LOOPING, &Opts::new());
        for _ in 0..40 {
            looping.update(0.25);
            assert!(!looping.done());
        }
        looping.stop();
        looping.update(0.25);
        assert!(!looping.done(), "0.25 s into the 0.3 s fade");
        looping.update(0.25);
        assert!(looping.done());
    }

    #[test]
    fn stop_cuts_a_one_shot_short_after_the_fade() {
        static LONG: Effect = Effect { meta: Meta { name: "long", duration: 10.0, ..Meta::DEFAULT }, draw: Some(clock), ..Effect::EMPTY };
        let mut fx = create_fx(&LONG, &Opts::new());
        fx.update(1.0);
        fx.stop();
        fx.update(0.25);
        assert!(!fx.done());
        fx.update(0.25);
        assert!(fx.done());
    }

    #[test]
    fn a_second_stop_does_not_restart_the_fade() {
        let mut fx = create_fx(&LOOPING, &Opts::new());
        fx.stop();
        fx.update(0.2);
        fx.stop();
        fx.update(0.2);
        assert!(fx.done());
    }

    fn white_lamp(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.light(0.0, 0.0, rgb(255.0, 255.0, 255.0), 1.0);
    }

    #[test]
    fn stop_fades_the_effect_out_over_a_third_of_a_second() {
        static GLOW: Effect = Effect { meta: Meta { name: "glow", duration: 10.0, loop_: true, ..Meta::DEFAULT }, draw: Some(white_lamp), ..Effect::EMPTY };
        let red_light = |fx: &mut FxInstance| {
            let mut f = create_frame(1, 1, 0, 0);
            fx.draw(&mut f, None);
            f.light[0] & 255
        };
        let mut fx = create_fx(&GLOW, &Opts::new());
        assert_eq!(red_light(&mut fx), 255);
        fx.stop();
        assert_eq!(red_light(&mut fx), 255, "nothing fades before time passes");
        fx.update(0.15);
        assert_eq!(red_light(&mut fx), 127, "half way through the fade, half the light (255 * 0.5, truncated)");
        fx.update(0.15);
        assert_eq!(red_light(&mut fx), 0);
        assert!(fx.done());
    }

    fn sweep(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        p.px((t * 30.0).floor(), 0.0, RED);
        p.light(0.0, 1.0, rgb(255.0, 255.0, 255.0), t);
    }
    static SWEEP: Effect = Effect { meta: Meta { name: "sweep", duration: 1.0, ..Meta::DEFAULT }, draw: Some(sweep), ..Effect::EMPTY };
    fn sweep_frame(fx: &mut FxInstance) -> Frame {
        let mut f = create_frame(32, 2, 0, 0);
        fx.draw(&mut f, None);
        f
    }

    #[test]
    fn seek_to_the_t_an_updated_instance_holds_draws_the_same_frame_and_in_any_order() {
        // Both sides hold the same accumulated `t` by construction, so this checks that `seek` sets `t` and that
        // frames are a pure function of it. Drift of `seek(i / fps)` against stepped `update` is covered in bake.rs.
        let mut stepped = create_fx(&SWEEP, &Opts::new());
        let mut t = 0.0;
        let mut frames = Vec::new();
        for i in 0..30 {
            if i > 0 {
                stepped.update(1.0 / 30.0);
                t += 1.0 / 30.0;
            }
            let mut jumped = create_fx(&SWEEP, &Opts::new());
            jumped.seek(t);
            assert_eq!(jumped.t(), stepped.t(), "frame {i}");
            let (a, b) = (sweep_frame(&mut stepped), sweep_frame(&mut jumped));
            assert_eq!((a.color.as_slice(), a.light.as_slice()), (b.color.as_slice(), b.light.as_slice()), "frame {i}");
            frames.push((t, a));
        }
        // frames are a pure function of t: one instance jumping around in any order gives the same ones
        let mut roamer = create_fx(&SWEEP, &Opts::new());
        for (t, want) in frames.iter().rev() {
            roamer.seek(*t);
            let got = sweep_frame(&mut roamer);
            assert_eq!((&got.color, &got.light), (&want.color, &want.light), "seek({t})");
        }
    }

    thread_local! {
        static STEPS: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
    }
    /// Counts and records its update steps; draws one pixel per step taken.
    struct Probe {
        steps: usize,
    }
    impl Sim for Probe {
        fn update(&mut self, dt: f64, _o: &Opts) {
            self.steps += 1;
            STEPS.with(|s| s.borrow_mut().push(dt));
        }
        fn draw(&mut self, p: &mut Painter<'_>, _t: f64, _o: &Opts) {
            for x in 0..self.steps {
                p.px(x as f64, 0.0, RED);
            }
        }
    }
    fn make_probe(_: &Opts) -> Box<dyn Sim> {
        Box::new(Probe { steps: 0 })
    }
    static PROBE: Effect = Effect { meta: Meta { name: "probe", duration: 10.0, ..Meta::DEFAULT }, create: Some(make_probe), ..Effect::EMPTY };
    fn probe_steps(dt: f64) -> Vec<f64> {
        STEPS.with(|s| s.borrow_mut().clear());
        let mut fx = create_fx(&PROBE, &Opts::new());
        fx.update(dt);
        assert_eq!(fx.t(), dt);
        STEPS.with(|s| s.borrow().clone())
    }

    #[test]
    fn a_sim_steps_at_120_hz_or_finer_whatever_the_caller_dt() {
        // (dt, steps) for 30, 60 and 24 fps, a long frame, and frames shorter than a 120 Hz step
        for (dt, n) in [(1.0 / 30.0, 4), (1.0 / 60.0, 2), (1.0 / 24.0, 5), (0.1, 12), (1.0 / 120.0, 1), (1.0 / 240.0, 1)] {
            let steps = probe_steps(dt);
            assert_eq!(steps.len(), n, "dt {dt}");
            assert!(steps.iter().all(|&s| s <= 1.0 / 120.0 + 1e-12), "dt {dt}: {steps:?}");
            assert!((steps.iter().sum::<f64>() - dt).abs() < 1e-12, "the steps add up to dt {dt}: {steps:?}");
        }
    }

    #[test]
    fn a_sim_sees_the_same_steps_however_the_caller_slices_time() {
        let draw = |fx: &mut FxInstance| {
            let mut f = create_frame(16, 1, 0, 0);
            fx.draw(&mut f, None);
            art(&f, Layer::Base)
        };
        let mut one = create_fx(&PROBE, &Opts::new());
        one.update(1.0 / 30.0);
        let mut four = create_fx(&PROBE, &Opts::new());
        for _ in 0..4 {
            four.update(1.0 / 120.0);
        }
        assert_eq!(draw(&mut one), "####............");
        assert_eq!(draw(&mut one), draw(&mut four));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "seek on a sim effect")]
    fn seek_is_for_effects_without_a_sim() {
        create_fx(&PROBE, &Opts::new()).seek(0.5);
    }

    // ---- options

    const OPTS_META: Meta = Meta {
        name: "opts",
        options: r##"{"a":1,"pal":["#000000","#808080","#ffffff"],"n":["a","b","c"],"s":"x"}"##,
        ..Meta::DEFAULT
    };
    fn opts(json: &str) -> Opts {
        Opts::from_json(js::json_parse(json).unwrap())
    }
    fn keys(o: &Opts) -> Vec<&str> {
        let Json::Obj(m) = &o.json else { unreachable!() };
        m.iter().map(|(k, _)| k.as_str()).collect()
    }
    fn strs(o: &Opts, k: &str) -> Vec<String> {
        o.get(k).unwrap().as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn resolve_options_overlays_the_callers_options_on_the_defaults_in_default_order() {
        let r = resolve_options(&OPTS_META, &opts(r#"{"s":"y","extra":true,"a":5}"#));
        assert_eq!(r.num("a"), 5.0);
        assert_eq!(r.str("s"), "y");
        assert!(r.flag("extra"), "caller keys the effect doesn't define are kept");
        assert_eq!(strs(&r, "n"), ["a", "b", "c"], "defaults the caller left out stay");
        assert_eq!(keys(&r), ["a", "pal", "n", "s", "extra"]);
        // no caller options: the defaults
        let d = resolve_options(&OPTS_META, &Opts::new());
        assert_eq!(d.json, OPTS_META.options());
    }

    #[test]
    fn resolve_options_resamples_a_longer_colour_ramp_to_the_default_length_keeping_both_ends() {
        let long = opts(r##"{"pal":["#000000","#111111","#222222","#333333","#444444"]}"##);
        // 5 -> 3: entries round(i * 4 / 2) = 0, 2, 4
        assert_eq!(strs(&resolve_options(&OPTS_META, &long), "pal"), ["#000000", "#222222", "#444444"]);
        let seven = opts(r##"{"pal":["#000001","#000002","#000003","#000004","#000005","#000006","#000007"]}"##);
        // 7 -> 3: round(i * 6 / 2) = 0, 3, 6
        assert_eq!(strs(&resolve_options(&OPTS_META, &seven), "pal"), ["#000001", "#000004", "#000007"]);
    }

    #[test]
    fn resolve_options_stretches_a_shorter_colour_ramp_and_still_ends_on_its_last_colour() {
        // 2 -> 3: round(i / 2) = 0, 1 (0.5 rounds up as in JS), 1
        let two = opts(r##"{"pal":["#102030","#a0b0c0"]}"##);
        assert_eq!(strs(&resolve_options(&OPTS_META, &two), "pal"), ["#102030", "#a0b0c0", "#a0b0c0"]);
        let one = opts(r##"{"pal":["#102030"]}"##);
        assert_eq!(strs(&resolve_options(&OPTS_META, &one), "pal"), ["#102030", "#102030", "#102030"]);
    }

    #[test]
    fn resolve_options_resamples_a_ramp_of_colour_numbers_into_hex_strings() {
        let mut o = Opts::new();
        o.set("pal", vec![Json::Num(RED as f64), Json::Num(GREEN as f64)]);
        assert_eq!(strs(&resolve_options(&OPTS_META, &o), "pal"), ["#ff0000", "#00ff00", "#00ff00"]);
    }

    #[test]
    fn resolve_options_leaves_a_ramp_of_the_default_length_as_given() {
        let same = opts(r##"{"pal":["#ABCDEF","#123456","#FEDCBA"]}"##);
        assert_eq!(resolve_options(&OPTS_META, &same).get("pal"), same.get("pal"));
    }

    #[test]
    fn resolve_options_leaves_string_lists_and_values_that_are_not_ramps_alone() {
        // a list that is not colours keeps its own length
        let r = resolve_options(&OPTS_META, &opts(r#"{"n":["x","y","z","w","v"]}"#));
        assert_eq!(strs(&r, "n"), ["x", "y", "z", "w", "v"]);
        let r = resolve_options(&OPTS_META, &opts(r#"{"n":["x"]}"#));
        assert_eq!(strs(&r, "n"), ["x"]);
        // a value that is not a colour ramp replaces a ramp default untouched
        for odd in [r#"["a","b"]"#, "[]", "\"\"", "7", r##"["#000000", null]"##] {
            let r = resolve_options(&OPTS_META, &opts(&format!(r#"{{"pal":{odd}}}"#)));
            assert_eq!(r.get("pal"), js::json_parse(odd).ok().as_ref(), "{odd}");
        }
    }

    #[test]
    #[ignore = "open question: a numeric array is not a colour ramp (is_ramp accepts numbers), but one of a different length than its default is resampled into hex strings"]
    fn resolve_options_does_not_resample_numeric_arrays() {
        const FOCUS: Meta = Meta { name: "focus", options: r#"{"focus":[160,100]}"#, ..Meta::DEFAULT };
        let r = resolve_options(&FOCUS, &opts(r#"{"focus":[1,2,3]}"#));
        assert_eq!(r.get("focus"), js::json_parse("[1,2,3]").ok().as_ref());
    }

    #[test]
    fn resolve_options_resamples_a_real_palette_to_the_default_length() {
        const EIGHT: Meta = Meta {
            name: "eight",
            options: r##"{"pal":["#000000","#000000","#000000","#000000","#000000","#000000","#000000","#000000"]}"##,
            ..Meta::DEFAULT
        };
        let night: Vec<Json> = crate::core::color::pal::NIGHT.iter().map(|h| Json::Str(h.to_string())).collect();
        let mut o = Opts::new();
        o.set("pal", night);
        // 6 -> 8: k = round(i * 5 / 7) = 0, 1, 1, 2, 3, 4, 4, 5
        let nights = crate::core::color::pal::NIGHT;
        assert_eq!(strs(&resolve_options(&EIGHT, &o), "pal"), [0, 1, 1, 2, 3, 4, 4, 5].map(|k| nights[k]));
    }

    #[test]
    fn resolve_options_gives_a_stock_actor_to_an_actor_effect_and_keeps_a_callers() {
        const A1: Meta = Meta { name: "a1", actor: 1, ..Meta::DEFAULT };
        const A2: Meta = Meta { name: "a2", actor: 2, ..Meta::DEFAULT };
        let scale = |m: &Meta, o: &Opts| resolve_options(m, o).actor.map(|a| a.k);
        assert_eq!(scale(&A1, &Opts::new()), Some(1.0));
        assert_eq!(scale(&A2, &Opts::new()), Some(2.0));
        assert_eq!(scale(&Meta::DEFAULT, &Opts::new()), None, "an effect without an actor gets none");
        let mut theirs = Opts::new();
        theirs.actor = Some(stock_actor(2));
        assert_eq!(scale(&A1, &theirs), Some(2.0), "the caller's actor wins");
        assert_eq!(scale(&Meta::DEFAULT, &theirs), Some(2.0), "and is kept even when the effect has no use for one");
    }

    #[test]
    fn placements_union_and_contains() {
        let both = Placements::FRAME | Placements::STRIP;
        assert_eq!(both, Placements::FRAME.union(Placements::STRIP));
        assert!(both.contains(Placements::FRAME) && both.contains(Placements::STRIP) && both.contains(both));
        assert!(Placements::FRAME.contains(Placements::FRAME));
        assert!(!Placements::FRAME.contains(Placements::STRIP));
        assert!(!Placements::STRIP.contains(both));
    }

    #[test]
    #[should_panic(expected = "bad meta.options JSON")]
    fn meta_options_panics_on_unparseable_json() {
        Meta { name: "broken", options: "{", ..Meta::DEFAULT }.options();
    }

    #[test]
    #[should_panic(expected = "options must be an object")]
    fn opts_from_json_rejects_anything_but_an_object() {
        Opts::from_json(Json::Arr(vec![]));
    }

    #[test]
    fn opts_from_json_keeps_an_objects_key_order_and_set_keeps_a_keys_place() {
        let mut o = opts(r#"{"b":1,"a":2}"#);
        o.set("b", 3.0).set("c", 4.0);
        assert_eq!(keys(&o), ["b", "a", "c"]);
        assert_eq!(o.num("b"), 3.0);
        assert!(o.has("c") && !o.has("d"));
    }

    #[test]
    fn num_reads_a_value_as_javascript_arithmetic_would() {
        let o = opts(r#"{"n":3.5,"s":"2.5","pad":" 7 ","empty":"","bad":"abc","t":true,"f":false,"nil":null,"arr":[],"one":[5],"two":[1,2],"obj":{}}"#);
        assert_eq!(o.num("n"), 3.5);
        assert_eq!(o.num("s"), 2.5);
        assert_eq!(o.num("pad"), 7.0);
        assert_eq!(o.num("empty"), 0.0);
        assert_eq!((o.num("t"), o.num("f"), o.num("nil")), (1.0, 0.0, 0.0));
        assert_eq!((o.num("arr"), o.num("one")), (0.0, 5.0));
        for k in ["missing", "bad", "two", "obj"] {
            assert!(o.num(k).is_nan(), "{k}");
        }
    }

    #[test]
    fn num_or_falls_back_only_for_missing_and_null() {
        let o = opts(r#"{"zero":0,"empty":"","no":false,"nil":null,"bad":"abc","n":4}"#);
        assert_eq!(o.num_or("missing", 9.0), 9.0);
        assert_eq!(o.num_or("nil", 9.0), 9.0);
        assert_eq!(o.num_or("n", 9.0), 4.0);
        assert_eq!(o.num_or("zero", 9.0), 0.0, "0 is a value");
        assert_eq!(o.num_or("empty", 9.0), 0.0, "\"\" converts to 0");
        assert_eq!(o.num_or("no", 9.0), 0.0);
        assert!(o.num_or("bad", 9.0).is_nan(), "a bad string is NaN, not the fallback");
    }

    #[test]
    fn flag_follows_javascript_truthiness() {
        let mut o = opts(
            r#"{"zero":0,"empty":"","nil":null,"no":false,"one":1,"neg":-1,"zstr":"0","fstr":"false","arr":[],"obj":{},"yes":true}"#,
        );
        o.set("nan", f64::NAN);
        for k in ["missing", "zero", "empty", "nil", "no", "nan"] {
            assert!(!o.flag(k), "{k} is falsy");
        }
        for k in ["one", "neg", "zstr", "fstr", "arr", "obj", "yes"] {
            assert!(o.flag(k), "{k} is truthy");
        }
    }

    #[test]
    fn color_reads_a_hex_string_or_a_colour_number() {
        let o = opts(r##"{"hex":"#00ff00","short":"#f80","bare":"0000ff","num":4278190335}"##);
        assert_eq!(o.color("hex"), GREEN);
        assert_eq!(o.color("short"), rgb(255.0, 136.0, 0.0));
        assert_eq!(o.color("bare"), BLUE);
        assert_eq!(o.color("num"), RED, "a number is a colour as it is");
        assert_eq!(o.color("missing"), 0);
    }

    #[test]
    fn ramp_reads_each_entry_as_a_colour_and_is_empty_for_anything_else() {
        let o = opts(r##"{"mix":["#ff0000",4278255360,"00f"],"text":"#ff0000","none":null}"##);
        assert_eq!(o.ramp("mix"), [RED, GREEN, BLUE]);
        assert!(o.ramp("text").is_empty() && o.ramp("none").is_empty() && o.ramp("missing").is_empty());
    }

    #[test]
    fn nums_str_and_text_coerce_as_effects_read_them() {
        let o = opts(r#"{"list":["1",2,null,true],"s":"hi","n":1.5,"arr":[1,null,"x"],"nil":null}"#);
        assert_eq!(o.nums("list"), [1.0, 2.0, 0.0, 1.0]);
        assert!(o.nums("s").is_empty());
        assert_eq!(o.str("s"), "hi");
        assert_eq!(o.str("n"), "", "str is empty for what isn't a string");
        assert_eq!(o.text("n"), "1.5");
        assert_eq!(o.text("arr"), "1,,x");
        assert_eq!(o.text("nil"), "null");
        assert_eq!(o.text("missing"), "undefined");
    }

    // ---- compositing

    /// A 1 x n frame with these colours and light.
    fn strip(color: &[u32], light: &[u32]) -> Frame {
        let mut f = create_frame(color.len(), 1, 0, 0);
        f.color.copy_from_slice(color);
        f.light.copy_from_slice(light);
        f
    }
    fn bytes(f: &Frame, bg: Bg, light_k: f64) -> Vec<u8> {
        let mut out = vec![0; f.w * f.h * 4];
        composite(f, &mut out, bg, light_k);
        out
    }

    #[test]
    fn clamp_u8_maps_nan_to_zero_clamps_and_rounds_half_to_even() {
        assert_eq!(clamp_u8(f64::NAN), 0);
        assert_eq!((clamp_u8(-5.0), clamp_u8(f64::NEG_INFINITY)), (0, 0));
        assert_eq!((clamp_u8(300.0), clamp_u8(255.0), clamp_u8(f64::INFINITY)), (255, 255, 255));
        assert_eq!((clamp_u8(0.4), clamp_u8(0.6), clamp_u8(254.6)), (0, 1, 255));
        // ties go to the even neighbour, like a Uint8ClampedArray store
        assert_eq!((clamp_u8(0.5), clamp_u8(1.5), clamp_u8(2.5), clamp_u8(126.5), clamp_u8(127.5), clamp_u8(254.5)), (0, 2, 2, 126, 128, 254));
    }

    #[test]
    fn composite_an_opaque_colour_hides_the_background() {
        let f = strip(&[RED], &[0]);
        assert_eq!(bytes(&f, Bg::Flat(BLUE), 1.0), [255, 0, 0, 255]);
        assert_eq!(bytes(&f, Bg::None, 1.0), [255, 0, 0, 255]);
    }

    #[test]
    fn composite_a_translucent_colour_mixes_with_the_background_and_is_opaque() {
        // alpha 128 red over blue: red 255 * 128/255 = 128, blue 255 * 127/255 = 127
        let half_red = (128 << 24) | 0xff;
        let f = strip(&[half_red], &[0]);
        assert_eq!(bytes(&f, Bg::Flat(BLUE), 1.0), [128, 0, 127, 255]);
    }

    #[test]
    fn composite_with_no_background_leaves_the_colours_own_alpha() {
        let half_red = (128 << 24) | 0xff;
        let f = strip(&[half_red, 0], &[0, 0]);
        assert_eq!(bytes(&f, Bg::None, 1.0), [255, 0, 0, 128, 0, 0, 0, 0]);
        // nothing painted shows the background
        assert_eq!(bytes(&f, Bg::Flat(GREEN), 1.0)[4..], [0, 255, 0, 255]);
    }

    #[test]
    fn composite_with_a_buffer_background_uses_each_pixels_own_background() {
        let f = strip(&[0, 0], &[0, 0]);
        assert_eq!(bytes(&f, Bg::Buf(&[RED, BLUE]), 1.0), [255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn composite_adds_light_to_the_colour_and_scales_it_by_light_k() {
        let f = strip(&[rgb(100.0, 50.0, 0.0)], &[rgb(10.0, 200.0, 0.0)]);
        assert_eq!(bytes(&f, Bg::None, 1.0), [110, 250, 0, 255]);
        assert_eq!(bytes(&f, Bg::None, 0.5), [105, 150, 0, 255]);
        assert_eq!(bytes(&f, Bg::None, 0.0), [100, 50, 0, 255], "no light at k = 0");
        let hot = strip(&[rgb(100.0, 50.0, 0.0)], &[rgb(200.0, 255.0, 0.0)]);
        assert_eq!(bytes(&hot, Bg::None, 1.0), [255, 255, 0, 255], "the sum stops at 255");
    }

    #[test]
    fn composite_light_alone_over_a_transparent_background_gets_the_alpha_of_its_brightest_channel() {
        // green 102/255 = 0.4 of full light: colour stretched to full strength at alpha 102
        let f = strip(&[0], &[rgb(0.0, 102.0, 0.0)]);
        assert_eq!(bytes(&f, Bg::None, 1.0), [0, 255, 0, 102]);
        let full = strip(&[0], &[rgb(0.0, 255.0, 0.0)]);
        assert_eq!(bytes(&full, Bg::None, 1.0), [0, 255, 0, 255]);
        // over a background the light just adds
        assert_eq!(bytes(&f, Bg::Flat(rgb(0.0, 0.0, 0.0)), 1.0), [0, 102, 0, 255]);
    }

    #[test]
    fn composite_ignores_the_alpha_byte_of_the_light_buffer() {
        let f = strip(&[RED], &[0xff00_0000]);
        assert_eq!(bytes(&f, Bg::None, 1.0), [255, 0, 0, 255]);
        let g = strip(&[rgb(1.0, 1.0, 1.0)], &[0x0001_0203]);
        assert_eq!(bytes(&g, Bg::None, 1.0), [4, 3, 2, 255]);
    }

    /// A 1 x 1 split frame with these colours on Back, Base and Front, and this light.
    fn stack(back: u32, base: u32, front: u32, light: u32) -> Frame {
        let mut f = create_split_frame(1, 1, 0, 0);
        for (l, c) in [(Layer::Back, back), (Layer::Base, base), (Layer::Front, front)] {
            if c != 0 {
                px_on(&mut f, l, 0.0, 0.0, c);
            }
        }
        f.light[0] = light;
        f
    }
    fn layered(f: &Frame, bg: Bg, show: &[Layer]) -> Vec<u8> {
        let mut out = vec![0; f.w * f.h * 4];
        composite_layers(f, &mut out, bg, show);
        out
    }

    #[test]
    fn composite_layers_puts_front_over_base_over_back_whatever_order_show_lists_them() {
        let f = stack(RED, BLUE, GREEN, 0);
        assert_eq!(layered(&f, Bg::None, &Layer::ALL), [0, 255, 0, 255]);
        assert_eq!(layered(&f, Bg::None, &[Layer::Front, Layer::Base, Layer::Back]), [0, 255, 0, 255]);
        assert_eq!(layered(&f, Bg::None, &[Layer::Back, Layer::Base]), [0, 0, 255, 255]);
        assert_eq!(layered(&f, Bg::None, &[Layer::Front, Layer::Back]), [0, 255, 0, 255]);
        assert_eq!(layered(&f, Bg::None, &[Layer::Back]), [255, 0, 0, 255]);
        let g = stack(RED, 0, 0, 0);
        assert_eq!(layered(&g, Bg::None, &[Layer::Base, Layer::Front]), [0, 0, 0, 0], "hidden layers add nothing");
    }

    #[test]
    fn composite_layers_blends_a_translucent_layer_over_the_one_below() {
        // alpha 128 blue over opaque red: red 255 * 127/255 = 127, blue 255 * 128/255 = 128, alpha stays 255
        let half_blue = (128 << 24) | 0x00ff_0000;
        let f = stack(RED, half_blue, 0, 0);
        assert_eq!(layered(&f, Bg::None, &Layer::ALL), [127, 0, 128, 255]);
        // over nothing it keeps its own alpha
        let alone = stack(0, half_blue, 0, 0);
        assert_eq!(layered(&alone, Bg::None, &Layer::ALL), [0, 0, 255, 128]);
        // and over a background it mixes with that
        assert_eq!(layered(&alone, Bg::Flat(RED), &Layer::ALL), [127, 0, 128, 255]);
    }

    #[test]
    fn composite_layers_adds_the_light_on_top_only_when_light_is_shown() {
        let f = stack(RED, 0, 0, rgb(0.0, 100.0, 0.0));
        assert_eq!(layered(&f, Bg::None, &Layer::ALL), [255, 100, 0, 255]);
        assert_eq!(layered(&f, Bg::None, &[Layer::Back, Layer::Base, Layer::Front]), [255, 0, 0, 255]);
        assert_eq!(layered(&f, Bg::Flat(rgb(0.0, 0.0, 0.0)), &[Layer::Light]), [0, 100, 0, 255], "light alone over a background");
    }

    #[test]
    fn composite_layers_on_a_plain_frame_shows_its_one_colour_buffer() {
        let mut f = create_frame(1, 1, 0, 0);
        f.color[0] = BLUE;
        assert_eq!(layered(&f, Bg::None, &Layer::ALL), [0, 0, 255, 255]);
        assert_eq!(layered(&f, Bg::None, &[Layer::Back]), [0, 0, 0, 0], "Back is not there");
    }

    #[test]
    fn layer_rgba_gives_straight_alpha_bytes_and_transparent_where_alpha_is_zero() {
        let mut f = create_frame(3, 1, 0, 0);
        f.color.copy_from_slice(&[0x8030_2010, 0x0030_2010, RED]);
        assert_eq!(layer_rgba(&f, Layer::Base), [0x10, 0x20, 0x30, 0x80, 0, 0, 0, 0, 255, 0, 0, 255]);
    }

    #[test]
    fn layer_rgba_makes_light_opaque_where_it_is_lit() {
        let mut f = create_frame(3, 1, 0, 0);
        f.light.copy_from_slice(&[0x0030_2010, 0xff00_0000, 0xff00_00ff]);
        // the alpha byte of the buffer is neither needed nor enough: only a colour makes a pixel lit
        assert_eq!(layer_rgba(&f, Layer::Light), [0x10, 0x20, 0x30, 255, 0, 0, 0, 0, 255, 0, 0, 255]);
    }

    #[test]
    fn layer_rgba_reads_each_layer_of_a_split_frame_whichever_is_being_painted() {
        let mut f = create_split_frame(2, 1, 0, 0);
        px_on(&mut f, Layer::Back, 0.0, 0.0, RED);
        px_on(&mut f, Layer::Front, 1.0, 0.0, GREEN);
        f.on(Layer::Base);
        assert_eq!(layer_rgba(&f, Layer::Back), [255, 0, 0, 255, 0, 0, 0, 0]);
        assert_eq!(layer_rgba(&f, Layer::Front), [0, 0, 0, 0, 0, 255, 0, 255]);
        assert_eq!(layer_rgba(&f, Layer::Base), [0; 8]);
        assert_eq!(layer_rgba(&f, Layer::Light), [0; 8]);
    }

    #[test]
    fn layer_rgba_of_a_layer_a_plain_frame_lacks_is_transparent_and_full_size() {
        let mut f = create_frame(2, 2, 0, 0);
        f.color[0] = RED;
        assert_eq!(layer_rgba(&f, Layer::Back), [0; 16]);
        assert_eq!(layer_rgba(&f, Layer::Front), [0; 16]);
        assert_eq!(layer_rgba(&f, Layer::Base)[..4], [255, 0, 0, 255]);
    }
}
