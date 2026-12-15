//! The engine for the browser gallery (`gallery/app.js`), through wasm-bindgen.
//!
//! - `catalog()`: everything the page shows before it plays anything, as one JSON string: `effects` (sorted like
//!   `allIds()`: id, cat, meta, act summary, act bounds), `categories` (gallery order), `pal` (`PAL`, in order) and
//!   `backdrops` (`BACKDROPS`).
//! - `Live`: one stage of `w` × `h` art pixels playing one effect, plain (`createFx`) or acted out (`createAct`),
//!   over a backdrop. `render` paints the current moment into an RGBA buffer that stays in wasm memory
//!   (`pixels_ptr()`, `w * h * 4` bytes), which the page copies into its ImageData. `view` shows one sheet, the
//!   layers put together or one layer.
//! - `sheet_frames(id, opts)`: an effect's frames on transparency as one sheet (the gallery's "one sheet" export);
//!   `layer_frames(id, opts)` the same per layer (its default export), with the names of the layers baked and the
//!   emission (R8) of those that emit light.
//!
//! Options cross as JSON objects (`{ x, y, flip, seed, palette, … }`) and are read like `createFx` reads them.

use pixelfx::core::act::{act_bounds, create_act, ActDraw, ActInstance};
use pixelfx::core::actor::{actor_alpha_of, draw_actor, stock_actor};
use pixelfx::core::bake::Bake;
use pixelfx::core::color::pal;
use pixelfx::core::emission::layer_emit;
use pixelfx::core::fx::{clear_frame, composite, composite_layers, create_frame, create_fx, create_split_frame, painter_for, Bg, Effect, Frame, FxInstance, Opts};
use pixelfx::core::js::{self, Json};
use pixelfx::core::painter::{Layer, Pass};
use pixelfx::core::render::{canvas, instance, Crop, RenderOpts};
use pixelfx::core::scene::{backdrop, BACKDROPS};
use crate::fx::categories::CATEGORIES;
use wasm_bindgen::prelude::*;

fn obj(m: Vec<(&str, Json)>) -> Json {
    Json::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
fn strs(v: &[&str]) -> Json {
    Json::Arr(v.iter().map(|s| Json::Str(s.to_string())).collect())
}
fn nums(v: &[f64]) -> Json {
    Json::Arr(v.iter().map(|&n| Json::Num(n)).collect())
}

fn effect(id: &str) -> Result<&'static Effect, JsError> {
    crate::fx::get(id).ok_or_else(|| JsError::new(&format!("no effect {id}")))
}
fn opts(json: &str) -> Result<Opts, JsError> {
    match js::json_parse(json).map_err(|e| JsError::new(&e))? {
        j @ Json::Obj(_) => Ok(Opts::from_json(j)),
        _ => Err(JsError::new("options must be an object")),
    }
}

/// What a page needs to know about an effect without playing it.
fn describe(id: &str, e: &'static Effect) -> Json {
    let m = &e.meta;
    // the page lists the canvas of the default look
    let look = canvas(e, &RenderOpts::default(), m.fps);
    let meta = obj(vec![
        ("name", Json::Str(m.name.into())),
        ("desc", Json::Str(m.desc.into())),
        ("tags", strs(m.tags)),
        ("size", nums(&look.size)),
        ("origin", nums(&look.origin)),
        ("duration", Json::Num(m.duration)),
        ("loop", Json::Bool(m.loop_)),
        ("fps", Json::Num(m.fps)),
        ("bg", Json::Str(m.bg.into())),
        ("actor", Json::Num(m.actor as f64)),
        ("screen", Json::Bool(m.screen)),
    ]);
    // an act, in the few numbers the page reads: pose span, freezes, whether it hits a target, its box
    let act = match e.act.map(|f| f()) {
        None => Json::Null,
        Some(a) => {
            let span = a.poses.as_ref().filter(|k| !k.is_empty()).map_or(Json::Null, |k| nums(&[k[0].t, k[k.len() - 1].t]));
            let hits = a.hits.iter().filter_map(|h| h.stop.filter(|&s| s != 0.0 && !s.is_nan()).map(|s| obj(vec![("t", Json::Num(h.t)), ("stop", Json::Num(s))]))).collect();
            let [x0, y0, x1, y1] = act_bounds(e, &RenderOpts::default());
            obj(vec![
                ("poses", span),
                ("freezes", Json::Arr(hits)),
                ("target", Json::Bool(!a.targets.is_empty())),
                ("bounds", obj(vec![("x0", Json::Num(x0)), ("y0", Json::Num(y0)), ("x1", Json::Num(x1)), ("y1", Json::Num(y1))])),
            ])
        }
    };
    obj(vec![("id", Json::Str(id.into())), ("cat", Json::Str(id.split('/').next().unwrap_or("").into())), ("meta", meta), ("act", act)])
}

/// Every effect, the categories, the palettes and the backdrops, as JSON.
#[wasm_bindgen]
pub fn catalog() -> String {
    let effects = crate::fx::all().iter().map(|(id, e)| describe(id, e)).collect();
    let categories = CATEGORIES.iter().map(|c| obj(vec![("id", Json::Str(c.id.into())), ("name", Json::Str(c.name.into())), ("blurb", Json::Str(c.blurb.into()))])).collect();
    let pal = Json::Obj(pal::ALL.iter().map(|(k, v)| (k.to_string(), strs(v))).collect());
    js::json_stringify(&obj(vec![("effects", Json::Arr(effects)), ("categories", Json::Arr(categories)), ("pal", pal), ("backdrops", strs(BACKDROPS))]), 0)
}

enum Inst {
    Fx(FxInstance),
    Act(ActInstance),
}

/// A stage playing one effect.
#[wasm_bindgen]
pub struct Live {
    effect: &'static Effect,
    inst: Inst,
    frame: Frame,
    bg: Option<Vec<u32>>,
    rgba: Vec<u8>,
    /// The layers shown put together; None: the one sheet.
    show: Option<&'static [Layer]>,
}

#[wasm_bindgen]
impl Live {
    /// A `w` × `h` stage for effect `id`, transparent behind; `start` puts the effect on it.
    #[wasm_bindgen(constructor)]
    pub fn new(id: &str, w: usize, h: usize) -> Result<Live, JsError> {
        let effect = effect(id)?;
        Ok(Live { effect, inst: Inst::Fx(create_fx(effect, &Opts::new())), frame: create_frame(w, h, 0, 0), bg: None, rgba: vec![0; w * h * 4], show: None })
    }
    /// Start over with these options (`createAct` when `acted`, else `createFx`).
    pub fn start(&mut self, acted: bool, options: &str) -> Result<(), JsError> {
        let o = opts(options)?;
        self.inst = if acted { Inst::Act(create_act(self.effect, &o)) } else { Inst::Fx(create_fx(self.effect, &o)) };
        Ok(())
    }
    /// The backdrop behind it: a `BACKDROPS` kind with its floor at `ground`, or "none".
    pub fn backdrop(&mut self, kind: &str, ground: f64) {
        self.bg = (kind != "none").then(|| backdrop(kind, self.frame.w, self.frame.h, ground));
    }
    /// What to show: "sheet" (the one sheet), "layered" (every layer put together) or a layer's name.
    pub fn view(&mut self, view: &str) -> Result<(), JsError> {
        let all: &'static [Layer] = &Layer::ALL;
        self.show = match view {
            "sheet" => None,
            "layered" => Some(all),
            _ => match all.iter().position(|l| l.name() == view) {
                Some(i) => Some(&all[i..=i]),
                None => return Err(JsError::new(&format!("no view {view}"))),
            },
        };
        let (w, h) = (self.frame.w, self.frame.h);
        if self.show.is_some() != self.frame.is_split() {
            self.frame = if self.show.is_some() { create_split_frame(w, h, 0, 0) } else { create_frame(w, h, 0, 0) };
        }
        Ok(())
    }
    pub fn update(&mut self, dt: f64) {
        match &mut self.inst {
            Inst::Fx(i) => i.update(dt),
            Inst::Act(a) => a.update(dt),
        }
    }
    /// The effect's clock (an act's starts before 0, at its wind-up).
    pub fn t(&self) -> f64 {
        match &self.inst {
            Inst::Fx(i) => i.t(),
            Inst::Act(a) => a.t(),
        }
    }
    pub fn done(&self) -> bool {
        match &self.inst {
            Inst::Fx(i) => i.done(),
            Inst::Act(a) => a.done(),
        }
    }
    /// How far an act throws the picture right now (0 otherwise).
    pub fn shake_x(&self) -> f64 {
        match &self.inst {
            Inst::Act(a) => a.shake()[0],
            Inst::Fx(_) => 0.0,
        }
    }
    pub fn shake_y(&self) -> f64 {
        match &self.inst {
            Inst::Act(a) => a.shake()[1],
            Inst::Fx(_) => 0.0,
        }
    }
    /// Paint the moment into the RGBA buffer. A plain effect gets the stand-in character between its back and
    /// front layers when it has one and `actor` is on; an act draws its own.
    pub fn render(&mut self, actor: bool) {
        let f = clear_frame(&mut self.frame);
        match &mut self.inst {
            Inst::Act(a) => a.draw(f, ActDraw::default()),
            Inst::Fx(i) => {
                i.draw(f, Some(Pass::Back));
                let m = &self.effect.meta;
                if m.actor != 0 && actor {
                    let t = if m.loop_ { i.t() % m.duration } else { js::min(i.t(), m.duration) };
                    let who = i.options.actor.clone().unwrap_or_else(|| stock_actor(1));
                    let a = actor_alpha_of(self.effect, t, &i.options);
                    let mut p = painter_for(f);
                    p.place(i.options.num_or("x", 0.0), i.options.num_or("y", 0.0), i.options.flag("flip"), 0.0);
                    draw_actor(&mut p, &who, a);
                }
                i.draw(f, Some(Pass::Front));
            }
        }
        let bg = self.bg.as_deref().map_or(Bg::None, Bg::Buf);
        match self.show {
            Some(show) => composite_layers(&self.frame, &mut self.rgba, bg, show),
            None => composite(&self.frame, &mut self.rgba, bg, 1.0),
        };
    }
    /// Where the RGBA buffer is in wasm memory.
    pub fn pixels_ptr(&self) -> *const u8 {
        self.rgba.as_ptr()
    }
}

/// The cell of a sheet: its size and the effect's origin in it, as the gallery slices the sheet's pixels.
/// `layer_frames` and `sheet_frames` crop to the union of the drawn pixels of all frames (and layers) plus 1 px.
#[wasm_bindgen]
pub struct SheetFrames {
    w: usize,
    h: usize,
    pivot: [f64; 2],
    pixels: Vec<u8>,
}

#[wasm_bindgen]
impl SheetFrames {
    #[wasm_bindgen(getter)]
    pub fn w(&self) -> usize {
        self.w
    }
    #[wasm_bindgen(getter)]
    pub fn h(&self) -> usize {
        self.h
    }
    #[wasm_bindgen(getter)]
    pub fn pivot_x(&self) -> f64 {
        self.pivot[0]
    }
    #[wasm_bindgen(getter)]
    pub fn pivot_y(&self) -> f64 {
        self.pivot[1]
    }
    pub fn take_pixels(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.pixels)
    }
}

/// The frames of a sprite sheet: the effect alone on transparency, `round(duration * fps)` frames (+1 for a
/// one-shot), back to back as RGBA, each cropped to the cell `w` × `h` with the origin at `pivot`.
#[wasm_bindgen]
pub fn sheet_frames(id: &str, options: &str) -> Result<SheetFrames, JsError> {
    let e = effect(id)?;
    let m = &e.meta;
    let ro = RenderOpts { options: Some(opts(options)?), ..RenderOpts::default() };
    let c = canvas(e, &ro, m.fps);
    let (w, h) = (c.size[0] as usize, c.size[1] as usize);
    let n = js::max(1.0, js::round(m.duration * m.fps) + if m.loop_ { 0.0 } else { 1.0 }) as usize;
    let mut inst = instance(e, &ro);
    let mut frame = create_frame(w, h, 0, 0);
    let mut full = vec![0u8; n * w * h * 4];
    for (i, px) in full.chunks_exact_mut(w * h * 4).enumerate() {
        if i > 0 {
            inst.update(1.0 / m.fps);
        }
        inst.draw(clear_frame(&mut frame), None);
        composite(&frame, px, Bg::None, 1.0);
    }
    let crop = Crop::fit(w, h, c.origin, full.chunks_exact(w * h * 4));
    let pixels = full.chunks_exact(w * h * 4).flat_map(|f| crop.rgba(f, w)).collect();
    Ok(SheetFrames { w: crop.w, h: crop.h, pivot: crop.pivot(c.origin), pixels })
}

/// The sheets of `layer_frames`: `layers`, their names, the cell (`w`, `h`, `pivot_x`, `pivot_y`) and the pixels
/// (`take_pixels()`, which moves them out), for each layer in turn its `n` frames back to back as straight-alpha RGBA
/// (light opaque where lit). The layers that emit light in any frame are `emit_layers`, in the same order, and
/// `take_emission()` moves out their emission: for each in turn its `n` frames back to back, a cell being `w * h`
/// bytes (R8, the same crop as the colour cells; 255 stands for `EMIT_MAX`, see `core::emission`). Neither includes
/// bloom: the cells of `Live` do.
#[wasm_bindgen]
pub struct LayerFrames {
    layers: Vec<String>,
    emit_layers: Vec<String>,
    emission: Vec<u8>,
    sheet: SheetFrames,
}

#[wasm_bindgen]
impl LayerFrames {
    #[wasm_bindgen(getter)]
    pub fn layers(&self) -> Vec<String> {
        self.layers.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn w(&self) -> usize {
        self.sheet.w
    }
    #[wasm_bindgen(getter)]
    pub fn h(&self) -> usize {
        self.sheet.h
    }
    #[wasm_bindgen(getter)]
    pub fn pivot_x(&self) -> f64 {
        self.sheet.pivot[0]
    }
    #[wasm_bindgen(getter)]
    pub fn pivot_y(&self) -> f64 {
        self.sheet.pivot[1]
    }
    pub fn take_pixels(&mut self) -> Vec<u8> {
        self.sheet.take_pixels()
    }
    #[wasm_bindgen(getter)]
    pub fn emit_layers(&self) -> Vec<String> {
        self.emit_layers.clone()
    }
    pub fn take_emission(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.emission)
    }
}

/// The frames of a sprite sheet per layer, the way `pixelfx render --sheet` bakes them: the layers the effect drew
/// on, in `Layer::ALL` order, empty layers left out. A layer first drawn at frame `i` starts with `i` empty frames.
/// Every cell is the union of the drawn pixels of all frames and layers plus 1 px. The emission of the layers that
/// emit comes with them (`LayerFrames`).
#[wasm_bindgen]
pub fn layer_frames(id: &str, options: &str) -> Result<LayerFrames, JsError> {
    let mut bake = Bake::new(effect(id)?, &RenderOpts { options: Some(opts(options)?), ..RenderOpts::default() });
    let ((bw, bh), n, origin) = (bake.size(), bake.frames(), bake.origin());
    let mut frames = Vec::with_capacity(n);
    while bake.step() {
        frames.push((bake.rgba(), Layer::ALL.map(|l| layer_emit(bake.frame(), l))));
    }
    let crop = Crop::fit(bw, bh, origin, frames.iter().flat_map(|(f, _)| f).map(|(_, rgba)| rgba.as_slice()));
    let (sz, ez) = (crop.w * crop.h * 4, crop.w * crop.h);
    // a layer's n frames back to back, allocated when it is first drawn on
    let mut sheets: [Vec<u8>; 4] = Default::default();
    let mut emits: [Vec<u8>; 4] = Default::default();
    for (i, (frame, emit)) in frames.iter().enumerate() {
        for (l, rgba) in frame {
            let k = Layer::ALL.iter().position(|a| a == l).unwrap();
            if sheets[k].is_empty() {
                sheets[k] = vec![0u8; n * sz];
            }
            sheets[k][i * sz..(i + 1) * sz].copy_from_slice(&crop.rgba(rgba, bw));
        }
        for (k, e) in emit.iter().enumerate() {
            let Some(e) = e else { continue };
            if emits[k].is_empty() {
                emits[k] = vec![0u8; n * ez];
            }
            let mut at = i * ez;
            for y in crop.y..crop.y + crop.h {
                emits[k][at..at + crop.w].copy_from_slice(&e[y * bw + crop.x..y * bw + crop.x + crop.w]);
                at += crop.w;
            }
        }
    }
    let names = |s: &[Vec<u8>; 4]| Layer::ALL.iter().zip(s).filter(|(_, s)| !s.is_empty()).map(|(l, _)| l.name().into()).collect();
    Ok(LayerFrames { layers: names(&sheets), emit_layers: names(&emits), emission: emits.concat(), sheet: SheetFrames { w: crop.w, h: crop.h, pivot: crop.pivot(origin), pixels: sheets.concat() } })
}
