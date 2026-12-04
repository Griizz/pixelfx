//! Frames, options, effect modules and live effect instances (port of `fx.js`).

use super::act::Act;
use super::actor::{stock_actor, Actor};
use super::color::{fit, hex, to_hex};
use super::js::{self, Json};
use super::math::clamp01;
use super::painter::{Layer, Painter};

/// A frame: w x h pixels whose top-left sits at (ox, oy) in world space. `color` holds opaque pixels,
/// `light` additive glow; `composite()` puts them together.
#[derive(Clone, Debug)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub ox: i32,
    pub oy: i32,
    pub color: Vec<u32>,
    pub light: Vec<u32>,
}

/// `createFrame(w, h, ox, oy)`
pub fn create_frame(w: usize, h: usize, ox: i32, oy: i32) -> Frame {
    Frame { w, h, ox, oy, color: vec![0; w * h], light: vec![0; w * h] }
}
/// `clearFrame(f)`
pub fn clear_frame(f: &mut Frame) -> &mut Frame {
    f.color.fill(0);
    f.light.fill(0);
    f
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
    };
    /// `meta.options`, parsed.
    pub fn options(&self) -> Json {
        js::json_parse(self.options).unwrap_or_else(|e| panic!("{}: bad meta.options JSON: {e}", self.name))
    }
}

/// A simulation: what `export function create(o)` returns.
pub trait Sim {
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
    pub create: Option<fn(&Opts) -> Box<dyn Sim>>,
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

/// A live instance of an effect: `{ update(dt), draw(frame, layer), stop(), done() }`.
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

impl FxInstance {
    pub fn t(&self) -> f64 {
        self.t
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
    /// `draw(frame, layer)`: Some(Back) draws what goes behind a character, Some(Front) what goes in front,
    /// None both.
    pub fn draw(&mut self, frame: &mut Frame, layer: Option<Layer>) {
        let o = &self.options;
        let mut p = Painter::new(frame);
        p.place(o.num_or("x", 0.0), o.num_or("y", 0.0), o.flag("flip"), o.num_or("angle", 0.0));
        p.fade = if self.stop_at == f64::INFINITY { 1.0 } else { clamp01(1.0 - (self.t - self.stop_at) / FADE) };
        p.light_k = o.num_or("light", 1.0);
        let d = self.meta.duration;
        let tt = if self.meta.loop_ { self.t % d } else { js::min(self.t, d) };
        let back = layer != Some(Layer::Front);
        let front = layer != Some(Layer::Back);
        match self.sim.as_mut() {
            Some(sim) => {
                if back && sim.has_draw_back() {
                    p.layer = Layer::Back;
                    sim.draw_back(&mut p, tt, o);
                }
                if front {
                    p.layer = Layer::Front;
                    sim.draw(&mut p, tt, o);
                }
            }
            None => {
                if back {
                    if let Some(db) = self.effect.draw_back {
                        p.layer = Layer::Back;
                        db(&mut p, tt, o);
                    }
                }
                if front {
                    p.layer = Layer::Front;
                    if let Some(dr) = self.effect.draw {
                        dr(&mut p, tt, o);
                    }
                }
            }
        }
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
    let n = f.w * f.h;
    for i in 0..n {
        let c = f.color[i];
        let l = f.light[i] & 0xffffff;
        let (mut r, mut g, mut b, mut a);
        let ca = c >> 24;
        let ch = |v: u32, s: u32| ((v >> s) & 255) as f64;
        if ca == 255 {
            r = ch(c, 0);
            g = ch(c, 8);
            b = ch(c, 16);
            a = 255.0;
        } else if let Bg::None = bg {
            r = ch(c, 0);
            g = ch(c, 8);
            b = ch(c, 16);
            a = ca as f64;
        } else {
            let k = match bg {
                Bg::Flat(k) => k,
                Bg::Buf(buf) => buf[i],
                Bg::None => unreachable!(),
            };
            let fa = ca as f64 / 255.0;
            r = ch(c, 0) * fa + ch(k, 0) * (1.0 - fa);
            g = ch(c, 8) * fa + ch(k, 8) * (1.0 - fa);
            b = ch(c, 16) * fa + ch(k, 16) * (1.0 - fa);
            a = 255.0;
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
        let j = i * 4;
        out[j] = clamp_u8(r);
        out[j + 1] = clamp_u8(g);
        out[j + 2] = clamp_u8(b);
        out[j + 3] = clamp_u8(a);
    }
    out
}
