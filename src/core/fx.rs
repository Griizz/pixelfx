//! Frames, options, effect modules and live effect instances (port of `fx.js`).

use super::act::Act;
use super::actor::{stock_actor, Actor};
use super::color::{fit, hex, to_hex};
use super::js::{self, Json};
use super::math::{clamp01, Rect};
use super::painter::{Layer, Pass, Painter};

/// An optional hook run on each finished colour layer of a baked frame: the layer, its RGBA8 bytes, width,
/// height. A game uses it to snap colours to its palette; the baker never runs it on Light.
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
}

/// The colour layers not being painted, indexed as `Layer::COLORS`; the slot of the one on is empty.
#[derive(Clone, Debug)]
struct Split {
    parked: [Vec<u32>; 3],
    boxes: [Dirty; 3],
    on: usize,
}

/// The box a buffer was written in, in frame pixels, both corners inside; empty when a far corner is before its
/// near one.
#[derive(Clone, Copy, Debug)]
struct Dirty {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Dirty {
    const EMPTY: Dirty = Dirty { x0: i32::MAX, y0: i32::MAX, x1: i32::MIN, y1: i32::MIN };

    #[inline]
    fn grow(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.x0 = self.x0.min(x0);
        self.y0 = self.y0.min(y0);
        self.x1 = self.x1.max(x1);
        self.y1 = self.y1.max(y1);
    }

    fn rect(self) -> Option<Rect> {
        (self.x0 <= self.x1 && self.y0 <= self.y1).then(|| Rect { x: self.x0, y: self.y0, w: self.x1 - self.x0 + 1, h: self.y1 - self.y0 + 1 })
    }

    /// Zero the box in `buf` (rows `w` wide) and forget it.
    fn clear(&mut self, buf: &mut [u32], w: usize) {
        if let Some(r) = self.rect() {
            let (x0, x1) = (r.x as usize, (r.x + r.w) as usize);
            for y in r.y as usize..(r.y + r.h) as usize {
                buf[y * w + x0..y * w + x1].fill(0);
            }
        }
        *self = Dirty::EMPTY;
    }
}

/// `createFrame(w, h, ox, oy)`
pub fn create_frame(w: usize, h: usize, ox: i32, oy: i32) -> Frame {
    Frame { w, h, ox, oy, color: vec![0; w * h], light: vec![0; w * h], split: None, color_box: Dirty::EMPTY, light_box: Dirty::EMPTY }
}
/// A frame with a colour buffer per layer, painting Base.
pub fn create_split_frame(w: usize, h: usize, ox: i32, oy: i32) -> Frame {
    let n = w * h;
    let split = Split { parked: [vec![0; n], Vec::new(), vec![0; n]], boxes: [Dirty::EMPTY; 3], on: 1 };
    Frame { w, h, ox, oy, color: vec![0; n], light: vec![0; n], split: Some(split), color_box: Dirty::EMPTY, light_box: Dirty::EMPTY }
}
/// `clearFrame(f)`: zeroes only the box each buffer was written in.
pub fn clear_frame(f: &mut Frame) -> &mut Frame {
    let w = f.w;
    f.color_box.clear(&mut f.color, w);
    f.light_box.clear(&mut f.light, w);
    if let Some(s) = f.split.as_mut() {
        for (b, d) in s.parked.iter_mut().zip(&mut s.boxes) {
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
        std::mem::swap(&mut self.color, &mut s.parked[i]);
        std::mem::swap(&mut self.color_box, &mut s.boxes[i]);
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
    pub size: [f64; 2],
    pub origin: [f64; 2],
    pub duration: f64,
    pub loop_: bool,
    pub fps: f64,
    pub bg: &'static str,
    /// `meta.actor`: 0 for none, else 1 or 2 (the stand-in character's scale).
    pub actor: u8,
    /// `meta.options` as a JSON object literal (key order kept).
    pub options: &'static str,
    /// The layers it draws on with its default options and any seed (`pixelfx check` tries several), in
    /// `Layer::ALL` order. `layers_fn` overrides it for looks whose options change the layers.
    pub layers: &'static [Layer],
    /// The canvas size, origin and frame count of a look, for effects whose canvas follows their options;
    /// None keeps the fixed `size`, `origin` and the frame count of `duration` and `fps`.
    pub geometry: Option<fn(&Opts) -> Geometry>,
    /// The layers a look draws on, in `Layer::ALL` order, when its options change them; None uses `layers`.
    pub layers_fn: Option<fn(&Opts) -> &'static [Layer]>,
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

/// A look's canvas: size and origin as in `Meta`, and how many frames it bakes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub size: [f64; 2],
    pub origin: [f64; 2],
    pub frames: usize,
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

/// What values a control takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControlKind {
    /// A number in `min..=max`, moved in multiples of `step`.
    Num { min: f64, max: f64, step: f64 },
    /// A whole number (a count) in `min..=max`.
    Count { min: u32, max: u32 },
    Flag,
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
        size: [0.0, 0.0],
        origin: [0.0, 0.0],
        duration: 1.0,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        actor: 0,
        options: "{}",
        layers: &[Layer::Base, Layer::Light],
        geometry: None,
        layers_fn: None,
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
    /// The layers a look with these options draws on: `layers_fn`'s, else `layers` (both in `Layer::ALL` order,
    /// which `pixelfx check` verifies for the default options).
    pub fn layers_for(&self, o: &Opts) -> &'static [Layer] {
        self.layers_fn.map_or(self.layers, |f| f(o))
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

/// Color over a background, plus light, into RGBA bytes (w * h * 4).
pub fn composite<'o>(f: &Frame, out: &'o mut [u8], bg: Bg, light_k: f64) -> &'o mut [u8] {
    for i in 0..f.w * f.h {
        let px = mix_px(f.color[i], f.light[i] & 0xffffff, bg_at(bg, i), light_k);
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

/// One pixel of `composite`: color c over the background (None: transparent), plus light l (rgb only).
#[inline]
fn mix_px(c: u32, l: u32, bg: Option<u32>, light_k: f64) -> [u8; 4] {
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
    if l != 0 {
        let lr = ch(l, 0) * light_k;
        let lg = ch(l, 8) * light_k;
        let lb = ch(l, 16) * light_k;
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
    for i in 0..f.w * f.h {
        let c = colors.iter().fold(0, |d, b| over(d, b[i]));
        let l = if light { f.light[i] & 0xffffff } else { 0 };
        out[i * 4..i * 4 + 4].copy_from_slice(&mix_px(c, l, bg_at(bg, i), 1.0));
    }
    out
}

/// One layer of a frame as straight-alpha RGBA bytes (w * h * 4); light comes out opaque where it's lit.
pub fn layer_rgba(f: &Frame, layer: Layer) -> Vec<u8> {
    let px = f.pixels(layer);
    let mut out = vec![0; f.w * f.h * 4];
    if px.is_empty() {
        return out;
    }
    for (o, &c) in out.as_chunks_mut::<4>().0.iter_mut().zip(px) {
        if layer == Layer::Light {
            if c & 0xffffff != 0 {
                o.copy_from_slice(&[c as u8, (c >> 8) as u8, (c >> 16) as u8, 255]);
            }
        } else if c >> 24 != 0 {
            o.copy_from_slice(&c.to_le_bytes());
        }
    }
    out
}
