//! Shared by the subcommands (port of tools/lib/fxlib.mjs): find effects, lay frames out, write PNG, GIF and
//! MP4, plus the JS argument and path semantics the tools relied on.

use super::png::{encode_png, encode_png_gray};
use pixelfx::core::act::act_timing;
use pixelfx::core::bake::{holds, Bake};
use pixelfx::core::emission::{layer_emit, BLOOM_MARGIN};
use pixelfx::core::fx::{clamp_u8, composite_layers, Bg, Effect, Frame};
use pixelfx::core::js::{self, Json};
use pixelfx::core::painter::Layer;
use pixelfx::core::render::{render_frames, Crop, RenderOpts, Rendered};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

// ---------------------------------------------------------------------------------------------------------
// Paths (node:path semantics on POSIX)

/// `path.normalize(p)`
pub fn normalize(p: &str) -> String {
    if p.is_empty() {
        return ".".into();
    }
    let abs = p.starts_with('/');
    let trailing = p.ends_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|l| *l != "..") {
                    parts.pop();
                } else if !abs {
                    parts.push("..");
                }
            }
            s => parts.push(s),
        }
    }
    let mut out = parts.join("/");
    if out.is_empty() {
        return if abs { "/".into() } else if trailing { "./".into() } else { ".".into() };
    }
    if trailing {
        out.push('/');
    }
    if abs {
        out.insert(0, '/');
    }
    out
}

/// `path.join(...parts)`
pub fn pjoin(parts: &[&str]) -> String {
    let joined = parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join("/");
    if joined.is_empty() {
        return ".".into();
    }
    normalize(&joined)
}

fn cwd() -> String {
    std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "/".into())
}

/// `path.resolve(p)` against the working directory.
pub fn resolve(p: &str) -> String {
    let s = if p.starts_with('/') { normalize(p) } else { normalize(&format!("{}/{}", cwd(), p)) };
    if s.len() > 1 { s.trim_end_matches('/').to_string() } else { s }
}

/// `path.relative(from, to)`
pub fn relative(from: &str, to: &str) -> String {
    let (f, t) = (resolve(from), resolve(to));
    if f == t {
        return String::new();
    }
    let fp: Vec<&str> = f.split('/').filter(|s| !s.is_empty()).collect();
    let tp: Vec<&str> = t.split('/').filter(|s| !s.is_empty()).collect();
    let common = fp.iter().zip(&tp).take_while(|(a, b)| a == b).count();
    let mut out: Vec<&str> = vec![".."; fp.len() - common];
    out.extend(&tp[common..]);
    out.join("/")
}

/// The repository root: `$PIXELFX_ROOT`, else the workspace root.
pub fn root() -> String {
    let r = std::env::var("PIXELFX_ROOT").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../..").to_string());
    resolve(&r)
}
/// A game's effects directory: `$PIXELFX_FX_DIR` when set and non-empty.
pub fn project_fx_dir() -> Option<String> {
    match fx_dir_value(std::env::var_os("PIXELFX_FX_DIR")) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
/// The value of `$PIXELFX_FX_DIR`: a value that is not UTF-8 is an error, never "unset".
fn fx_dir_value(v: Option<std::ffi::OsString>) -> Result<Option<String>, &'static str> {
    let Some(v) = v.filter(|s| !s.is_empty()) else { return Ok(None) };
    v.into_string().map(|s| Some(resolve(&s))).map_err(|_| "PIXELFX_FX_DIR is not valid UTF-8")
}
pub fn fx_dir() -> String {
    project_fx_dir().unwrap_or_else(|| pjoin(&[&root(), "crates", "pixelfx-effects", "src", "fx"]))
}

// ---------------------------------------------------------------------------------------------------------
// JS values

/// `+s`: JS ToNumber of a string.
pub fn js_number(s: &str) -> f64 {
    let ws = |c: char| {
        matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{feff}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
    };
    let t = s.trim_matches(ws);
    if t.is_empty() {
        return 0.0;
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let b = t.as_bytes();
    if b.len() > 2 && b[0] == b'0' {
        let radix = match b[1] {
            b'x' | b'X' => 16,
            b'o' | b'O' => 8,
            b'b' | b'B' => 2,
            _ => 0,
        };
        if radix != 0 {
            let mut v = 0.0f64;
            for &c in &b[2..] {
                match (c as char).to_digit(radix) {
                    Some(d) => v = v * radix as f64 + d as f64,
                    None => return f64::NAN,
                }
            }
            return v;
        }
    }
    // StrDecimalLiteral: [+-]? (digits [. digits?] | . digits) ([eE] [+-]? digits)?
    let mut i = 0;
    if matches!(b[0], b'+' | b'-') {
        i = 1;
    }
    let d0 = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - d0;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let f0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - f0;
    }
    if digits == 0 {
        return f64::NAN;
    }
    if i < b.len() && matches!(b[i], b'e' | b'E') {
        i += 1;
        if i < b.len() && matches!(b[i], b'+' | b'-') {
            i += 1;
        }
        let e0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == e0 {
            return f64::NAN;
        }
    }
    if i != b.len() {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// A tool flag as the JS tools stored it: `true`, a string, or `undefined` (a value flag with nothing after it).
#[derive(Clone, Debug, PartialEq)]
pub enum Flag {
    True,
    Str(String),
    Undef,
}

/// The `flags` object of a tool.
#[derive(Default, Debug)]
pub struct Flags(pub HashMap<String, Flag>);

impl Flags {
    pub fn set(&mut self, k: &str, v: Flag) {
        self.0.insert(k.to_string(), v);
    }
    /// `flags[k] = args[++i]`
    pub fn take(&mut self, k: &str, args: &[String], i: &mut usize) {
        *i += 1;
        let v = args.get(*i).map_or(Flag::Undef, |s| Flag::Str(s.clone()));
        self.set(k, v);
    }
    /// `!!flags[k]`
    pub fn on(&self, k: &str) -> bool {
        match self.0.get(k) {
            Some(Flag::True) => true,
            Some(Flag::Str(s)) => !s.is_empty(),
            _ => false,
        }
    }
    /// `flags[k]` when it is a string (`flags[k] ?? ...`).
    pub fn str(&self, k: &str) -> Option<&str> {
        match self.0.get(k) {
            Some(Flag::Str(s)) => Some(s),
            Some(Flag::True) => Some("true"),
            _ => None,
        }
    }
    /// `+(flags[k] ?? d)`
    pub fn num_or(&self, k: &str, d: f64) -> f64 {
        match self.0.get(k) {
            Some(Flag::Str(s)) => js_number(s),
            Some(Flag::True) => 1.0,
            _ => d,
        }
    }
    /// `flags[k] ? +flags[k] : undefined`
    pub fn num_if(&self, k: &str) -> Option<f64> {
        self.on(k).then(|| self.num_or(k, f64::NAN))
    }
}

/// A finite non-negative whole number used as a size or count; anything else is a JS RangeError.
pub fn size(x: f64) -> usize {
    if x.is_finite() && x >= 0.0 && x.fract() == 0.0 {
        x as usize
    } else {
        panic!("Invalid typed array length: {}", js::num_to_string(x))
    }
}

/// `String.prototype.padEnd(n)` (UTF-16 length).
pub fn pad_end(s: &str, n: usize) -> String {
    let len = s.encode_utf16().count();
    let mut out = s.to_string();
    for _ in len..n {
        out.push(' ');
    }
    out
}

// ---------------------------------------------------------------------------------------------------------
// Effects

/// A directory's entry names in UTF-16 order (`Array.prototype.sort`), none when it cannot be read.
fn names_utf16(d: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).map_or_else(|_| Vec::new(), |rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
    v.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    v
}

/// A draft: an effect file that is empty or only whitespace (Studio's placeholder before the agent writes the effect).
/// A draft is not an effect yet: it is neither listed nor mounted, so it never breaks the crate or `check`.
pub fn is_draft(file: &str) -> bool {
    std::fs::read_to_string(file).is_ok_and(|t| t.trim().is_empty())
}

/// A directory itself, not a symlink to one: the nested walks do not follow links (a link back up would never end).
pub fn is_real_dir(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// Every effect id ("fire/torch") on disk under dir, sorted. Files starting with _ are helpers, not effects, and
/// drafts (`is_draft`) are left out. In a
/// project (`$PIXELFX_FX_DIR`) the folders nest: see `all_ids_nested`.
pub fn all_ids_in(dir: &str) -> Vec<String> {
    if project_fx_dir().is_some() {
        return all_ids_nested(dir);
    }
    let mut out = Vec::new();
    for cat in names_utf16(dir) {
        let d = format!("{dir}/{cat}");
        if cat.starts_with('_') || !Path::new(&d).is_dir() {
            continue;
        }
        for f in names_utf16(&d) {
            if f.ends_with(".rs") && !f.starts_with('_') && !is_draft(&format!("{d}/{f}")) {
                out.push(format!("{cat}/{}", &f[..f.len() - 3]));
            }
        }
    }
    out
}

/// Every effect id under dir with folders of any depth: the `/`-joined path of a `.rs` file not starting with `_`,
/// in folders none of which starts with `_`. A file directly in `dir` is not an effect. Depth-first, names in
/// UTF-16 order; symlinked folders are skipped.
pub fn all_ids_nested(dir: &str) -> Vec<String> {
    fn walk(dir: &str, prefix: &str, out: &mut Vec<String>) {
        for n in names_utf16(dir) {
            if n.starts_with('_') {
                continue;
            }
            let p = format!("{dir}/{n}");
            if is_real_dir(&p) {
                walk(&p, &format!("{prefix}{n}/"), out);
            } else if !prefix.is_empty() && n.ends_with(".rs") && Path::new(&p).is_file() && !is_draft(&p) {
                out.push(format!("{prefix}{}", &n[..n.len() - 3]));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out);
    out
}
pub fn all_ids() -> Vec<String> {
    all_ids_in(&fx_dir())
}

/// `^` + the pattern with `*` as `.*` + `$`.
fn glob_match(pat: &str, s: &str) -> bool {
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return pat == s;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !s.starts_with(first) || s.len() < first.len() + last.len() || !s.ends_with(last) {
        return false;
    }
    let mut rest = &s[first.len()..s.len() - last.len()];
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

/// Ids matching patterns: "fire/torch", "fire" (a category), "fire/*", "*torch*", or a file path.
pub fn resolve_ids(patterns: &[String]) -> Vec<String> {
    let dir = fx_dir();
    let all = all_ids_in(&dir);
    let mut out: Vec<String> = Vec::new();
    for p in patterns {
        let mut p = p.clone();
        if p.ends_with(".rs") {
            let abs = if p.starts_with('/') { p.clone() } else { pjoin(&[&cwd(), &p]) };
            p = relative(&dir, &abs);
            p.truncate(p.len() - 3);
        }
        let hits: Vec<&String> = all.iter().filter(|id| **id == p || id.starts_with(&format!("{p}/")) || glob_match(&p, id)).collect();
        if hits.is_empty() {
            eprintln!("no effect matches {p}");
        }
        for h in hits {
            if !out.contains(h) {
                out.push(h.clone());
            }
        }
    }
    out
}

/// The compiled effect with this id (`loadEffect`).
pub fn load_effect(id: &str) -> Result<&'static Effect, String> {
    let fx = pixelfx_effects::fx::get(id).ok_or_else(|| format!("{id}: not in this build of pixelfx (run `pixelfx index`, then rebuild)"))?;
    if fx.draw.is_none() && fx.create.is_none() {
        return Err(format!("{id}: exports neither draw nor create"));
    }
    Ok(fx)
}

/// The first line of a panic's message.
pub fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_else(|| "panic".into())
}

// ---------------------------------------------------------------------------------------------------------
// Images

/// Nearest-neighbour upscale of RGBA.
pub fn upscale(rgba: &[u8], w: usize, h: usize, k: usize) -> std::borrow::Cow<'_, [u8]> {
    if k == 1 {
        return rgba.into();
    }
    let (ow, oh) = (w * k, h * k);
    let mut out = vec![0u8; ow * oh * 4];
    for y in 0..oh {
        let sy = y / k;
        for x in 0..ow {
            let s = (sy * w + x / k) * 4;
            let d = (y * ow + x) * 4;
            out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    out.into()
}

/// A blank RGBA canvas with helpers to paste images and write labels.
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

pub const LABEL: [u8; 3] = [200, 196, 214];

impl Canvas {
    pub fn new(w: usize, h: usize, fill: [u8; 4]) -> Canvas {
        let mut data = vec![0u8; w * h * 4];
        for px in data.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&fill);
        }
        Canvas { w, h, data }
    }
    pub fn paste(&mut self, src: &[u8], sw: usize, sh: usize, x: i64, y: i64) {
        let (w, h) = (self.w as i64, self.h as i64);
        for yy in 0..sh as i64 {
            let ty = y + yy;
            if ty < 0 || ty >= h {
                continue;
            }
            for xx in 0..sw as i64 {
                let tx = x + xx;
                if tx < 0 || tx >= w {
                    continue;
                }
                let s = ((yy * sw as i64 + xx) * 4) as usize;
                let d = ((ty * w + tx) * 4) as usize;
                let a = src[s + 3] as f64 / 255.0;
                for c in 0..3 {
                    self.data[d + c] = clamp_u8(src[s + c] as f64 * a + self.data[d + c] as f64 * (1.0 - a));
                }
                self.data[d + 3] = self.data[d + 3].max(src[s + 3]);
            }
        }
    }
    /// Copy RGBA rows in as they are (no blending), top-left at (x, y); it must fit.
    pub fn put(&mut self, src: &[u8], sw: usize, sh: usize, x: usize, y: usize) {
        for yy in 0..sh {
            let d = ((y + yy) * self.w + x) * 4;
            self.data[d..d + sw * 4].copy_from_slice(&src[yy * sw * 4..(yy + 1) * sw * 4]);
        }
    }
    /// Text in the `mini` font, k times scaled, top-left at (x, y).
    pub fn text(&mut self, s: &str, x: i64, y: i64, k: i64, rgb: [u8; 3]) {
        let (w, h) = (self.w as i64, self.h as i64);
        let data = &mut self.data;
        pixelfx::core::font::raster_text(s, "mini", |gx, gy| {
            for yy in 0..k {
                for xx in 0..k {
                    let tx = x + gx as i64 * k + xx;
                    let ty = y + gy as i64 * k + yy;
                    if tx >= 0 && ty >= 0 && tx < w && ty < h {
                        let d = ((ty * w + tx) * 4) as usize;
                        data[d..d + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                    }
                }
            }
        });
    }
    pub fn png(&self) -> Vec<u8> {
        encode_png(self.w, self.h, &self.data)
    }
}

/// Which frames a contact sheet shows: all of them up to max, else evenly spaced.
pub fn pick_frames(n: usize, max: f64) -> Vec<usize> {
    if n as f64 <= max {
        return (0..n).collect();
    }
    let len = if max.is_nan() || max <= 0.0 { 0 } else { max.trunc() as usize };
    (0..len).map(|i| js::round((i as f64 * (n as f64 - 1.0)) / (max - 1.0)) as usize).collect()
}

/// The heading of a contact sheet: the id, the size of the frames drawn (the look's, whatever its options), length, frame count and kind.
fn contact_title(id: &str, fx: &Effect, r: &Rendered) -> String {
    let m = &fx.meta;
    format!(
        "{id}  {}x{}  {}S  {}F @{}  {}",
        r.w,
        r.h,
        js::num_to_string(m.duration),
        r.frames.len(),
        js::num_to_string(r.fps),
        if m.loop_ { "LOOP" } else { "ONE-SHOT" }
    )
}

/// A contact sheet: frames in a grid, labelled, scaled to stay readable. Returns a PNG.
pub fn contact_sheet(id: &str, fx: &'static Effect, r: &Rendered, max: f64, zoom: Option<f64>) -> Vec<u8> {
    let width = 1600.0;
    let (w, h) = (r.w as f64, r.h as f64);
    let idx = pick_frames(r.frames.len(), max);
    let n = idx.len() as f64;
    let k = zoom.unwrap_or_else(|| js::max(1.0, js::min(6.0, ((width - 16.0) / js::min(n, 6.0) / (w + 6.0)).floor())));
    let (cw, ch, pad, label) = (w * k, h * k, 8.0, 16.0);
    let cols = js::max(1.0, js::min(n, ((js::max(width, cw + pad * 2.0) - pad) / (cw + pad)).floor()));
    let rows = (n / cols).ceil();
    let head = 30.0;
    let mut img = Canvas::new(size(pad + cols * (cw + pad)), size(head + rows * (ch + label + pad) + pad), [12, 11, 16, 255]);
    let title = contact_title(id, fx, r);
    img.text(&title, pad as i64, 8, 3, LABEL);
    let (k, cols) = (size(k), size(cols));
    let (cw, ch) = (r.w * k, r.h * k);
    for (j, &fi) in idx.iter().enumerate() {
        let x = (8 + (j % cols) * (cw + 8)) as i64;
        let y = (30 + (j / cols) * (ch + 16 + 8)) as i64;
        img.text(&format!("{fi}  {}", js::to_fixed(r.frames[fi].t, 2)), x, y, 2, [140, 134, 160]);
        img.paste(&upscale(&r.frames[fi].color, r.w, r.h, k), cw, ch, x, y + 16);
    }
    img.png()
}

fn obj(m: Vec<(&str, Json)>) -> Json {
    Json::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
fn num(x: f64) -> Json {
    Json::Num(x)
}

/// A sprite sheet's grid for n frames of w x h: (columns, rows).
pub fn sheet_grid(n: usize, w: usize, h: usize) -> (usize, usize) {
    let cols = js::min(n as f64, js::max(1.0, ((n as f64 * h as f64) / w as f64).sqrt().ceil())) as usize;
    (cols, n.div_ceil(cols.max(1)))
}

/// A sprite sheet (transparent frames in a grid) plus Aseprite-style JSON that most engines import. With `fit` every
/// cell is the union of the drawn pixels of all frames plus 1 px (`Crop::fit`), the pivot moving with it; without, the
/// whole canvas.
pub fn sprite_sheet(id: &str, fx: &Effect, r: &Rendered, name: &str, fit: bool) -> (Vec<u8>, Json) {
    let (fps, n) = (r.fps, r.frames.len());
    // `pivot` leaves the margin out; the crop and the sheet's pivot work in canvas pixels
    let origin = [r.pivot[0] + r.margin as f64, r.pivot[1] + r.margin as f64];
    let crop = if fit { Crop::fit(r.w, r.h, origin, r.frames.iter().map(|f| f.clear.as_slice())) } else { Crop::whole(r.w, r.h) };
    let (w, h) = (crop.w, crop.h);
    let (cols, rows) = sheet_grid(n, w, h);
    let mut img = Canvas::new(cols * w, rows * h, [0, 0, 0, 0]);
    for (i, f) in r.frames.iter().enumerate() {
        img.paste(&crop.rgba(&f.clear, r.w), w, h, ((i % cols) * w) as i64, ((i / cols) * h) as i64);
    }
    (img.png(), sheet_json(id, fx, w, h, fps, n, name, &format!("{name}.png"), crop.pivot(origin), None))
}

/// A flat sheet of `fx` as `opts` render it: the canvas grows by `BLOOM_MARGIN` on every side so the bloom the sheet
/// holds isn't cut at the canvas edge, and the crop then keeps what is drawn. Also gives the frames it was cut from.
pub fn flat_sheet(id: &str, fx: &'static Effect, opts: &RenderOpts, name: &str) -> (Rendered, Vec<u8>, Json) {
    let r = render_frames(fx, &RenderOpts { margin: Some(BLOOM_MARGIN), ..opts.clone() });
    let (png, json) = sprite_sheet(id, fx, &r, name, true);
    (r, png, json)
}

/// The JSON of a sprite sheet whose image is `image`; `layers` goes in as `meta.pixelfx.layers`.
#[allow(clippy::too_many_arguments)]
fn sheet_json(id: &str, fx: &Effect, w: usize, h: usize, fps: f64, n: usize, name: &str, image: &str, pivot: [f64; 2], layers: Option<Json>) -> Json {
    let (cols, rows) = sheet_grid(n, w, h);
    let wh = |x: usize, y: usize| obj(vec![("x", num(x as f64)), ("y", num(y as f64)), ("w", num(w as f64)), ("h", num(h as f64))]);
    let frames = (0..n)
        .map(|i| {
            obj(vec![
                ("filename", Json::Str(format!("{name} {i}"))),
                ("frame", wh((i % cols) * w, (i / cols) * h)),
                ("rotated", Json::Bool(false)),
                ("trimmed", Json::Bool(false)),
                ("spriteSourceSize", wh(0, 0)),
                ("sourceSize", obj(vec![("w", num(w as f64)), ("h", num(h as f64))])),
                ("duration", num(js::round(1000.0 / fps))),
            ])
        })
        .collect();
    let m = &fx.meta;
    let mut px = vec![
        ("id", Json::Str(id.into())),
        ("name", Json::Str(m.name.into())),
        ("fps", num(fps)),
        ("loop", Json::Bool(m.loop_)),
        ("frames", num(n as f64)),
        ("frameSize", Json::Arr(vec![num(w as f64), num(h as f64)])),
        ("pivot", Json::Arr(vec![num(pivot[0]), num(pivot[1])])),
        ("columns", num(cols as f64)),
    ];
    if let Some(a) = act_timing(fx) {
        px.push(("act", a));
    }
    if let Some(l) = layers {
        px.push(("layers", l));
    }
    let meta = obj(vec![
        ("app", Json::Str("https://github.com/patch-gg/pixelfx".into())),
        ("version", Json::Str("1".into())),
        ("image", Json::Str(image.into())),
        ("format", Json::Str("RGBA8888".into())),
        ("size", obj(vec![("w", num((cols * w) as f64)), ("h", num((rows * h) as f64))])),
        ("scale", Json::Str("1".into())),
        ("frameTags", Json::Arr(vec![obj(vec![("name", Json::Str(name.into())), ("from", num(0.0)), ("to", num(n as f64 - 1.0)), ("direction", Json::Str("forward".into()))])])),
        ("pixelfx", obj(px)),
    ]);
    obj(vec![("frames", Json::Arr(frames)), ("meta", meta)])
}

/// A layer that has a sheet and whether it also has an emission sheet.
pub type SheetLayer = (Layer, bool);

/// `[{ name, image: "<prefix>.<layer>.png", blend, emit? }, …]`: the layer sheets of an effect in draw order. `emit` is
/// `"<prefix>.<layer>.emit.png"`, on the layers that emit light in any frame.
pub fn layers_json(prefix: &str, layers: &[SheetLayer]) -> Json {
    let one = |&(l, emits): &SheetLayer| {
        let blend = if l == Layer::Light { "add" } else { "normal" };
        let mut o = vec![("name", Json::Str(l.name().into())), ("image", Json::Str(format!("{prefix}.{}.png", l.name()))), ("blend", Json::Str(blend.into()))];
        if emits {
            o.push(("emit", Json::Str(format!("{prefix}.{}.emit.png", l.name()))));
        }
        obj(o)
    };
    Json::Arr(layers.iter().map(one).collect())
}

/// The sheets of one layer: its colour PNG, and when it emits in any frame its emission as a grey PNG on the same grid
/// and crop.
pub struct LayerSheet {
    pub layer: Layer,
    pub png: Vec<u8>,
    pub emit: Option<Vec<u8>>,
}

impl LayerSheet {
    pub fn listed(&self) -> SheetLayer {
        (self.layer, self.emit.is_some())
    }
}

/// `src` (`sw` x `sh` grey bytes) into `dst` (`dw` wide) with its top-left at (x, y).
fn put_grey(dst: &mut [u8], dw: usize, src: &[u8], sw: usize, x: usize, y: usize) {
    for (yy, row) in src.chunks_exact(sw).enumerate() {
        dst[(y + yy) * dw + x..][..sw].copy_from_slice(row);
    }
}

/// The part of a `sw`-wide grey buffer `crop` keeps.
pub fn crop_grey(crop: &Crop, src: &[u8], sw: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(crop.w * crop.h);
    for y in crop.y..crop.y + crop.h {
        out.extend_from_slice(&src[y * sw + crop.x..y * sw + crop.x + crop.w]);
    }
    out
}

/// A sprite sheet per layer, all on the same frame grid, plus the JSON of the set (its image: the Base sheet). The
/// layers are the ones the bake drew on, in `Layer::ALL` order; a layer drawn in no frame has no sheet. Every cell is
/// the union of the drawn pixels of all frames and layers plus 1 px (`Crop::fit`), the pivot moving with it. A colour
/// layer that emits light in any frame also gets an emission sheet, grey, with the cells of its colour sheet.
pub fn layer_sheets(id: &str, fx: &Effect, mut bake: Bake, name: &str) -> (Vec<LayerSheet>, Json) {
    let ((bw, bh), fps, n, origin) = (bake.size(), bake.fps(), bake.frames(), bake.origin());
    let mut frames = Vec::with_capacity(n);
    while bake.step() {
        let emit = Layer::ALL.map(|l| layer_emit(bake.frame(), l));
        frames.push((bake.rgba(), emit));
    }
    let crop = Crop::fit(bw, bh, origin, frames.iter().flat_map(|(f, _)| f).map(|(_, rgba)| rgba.as_slice()));
    let (w, h) = (crop.w, crop.h);
    let (cols, rows) = sheet_grid(n, w, h);
    let mut imgs: [Option<Canvas>; 4] = Default::default();
    let mut emits: [Option<Vec<u8>>; 4] = Default::default();
    for (i, (frame, emit)) in frames.iter().enumerate() {
        let (x, y) = ((i % cols) * w, (i / cols) * h);
        for (l, rgba) in frame {
            let k = Layer::ALL.iter().position(|a| a == l).unwrap();
            imgs[k].get_or_insert_with(|| Canvas::new(cols * w, rows * h, [0, 0, 0, 0])).put(&crop.rgba(rgba, bw), w, h, x, y);
        }
        for (k, e) in emit.iter().enumerate() {
            if let Some(e) = e {
                put_grey(emits[k].get_or_insert_with(|| vec![0; cols * w * rows * h]), cols * w, &crop_grey(&crop, e, bw), w, x, y);
            }
        }
    }
    let sheets: Vec<LayerSheet> = Layer::ALL
        .into_iter()
        .zip(imgs)
        .zip(emits)
        .filter_map(|((layer, img), emit)| {
            let img = img?;
            Some(LayerSheet { layer, png: img.png(), emit: emit.map(|e| encode_png_gray(cols * w, rows * h, &e)) })
        })
        .collect();
    let layers: Vec<SheetLayer> = sheets.iter().map(LayerSheet::listed).collect();
    let main = layers.iter().find(|(l, _)| *l == Layer::Base).or(layers.first()).map_or("", |(l, _)| l.name());
    let json = sheet_json(id, fx, w, h, fps, n, name, &format!("{name}.{main}.png"), crop.pivot(origin), Some(layers_json(name, &layers)));
    (sheets, json)
}

/// Removes the `<stem>.<layer>.png` of every layer not in `written`, and the `<stem>.<layer>.emit.png` of every layer
/// without an emission sheet there, so an earlier run's sheet does not sit next to a JSON that no longer lists it.
pub fn remove_stale_layers(stem: &str, written: &[SheetLayer]) {
    for l in Layer::ALL {
        let now = written.iter().find(|(w, _)| *w == l);
        if now.is_none() {
            let _ = std::fs::remove_file(format!("{stem}.{}.png", l.name()));
        }
        if !now.is_some_and(|&(_, emits)| emits) {
            let _ = std::fs::remove_file(format!("{stem}.{}.emit.png", l.name()));
        }
    }
}

/// Each layer an effect drew on apart, then each emitting layer's emission (grey), then all put together, then the one
/// sheet, over picked frames. The put-together rows are the composites, bloom included. Returns a PNG. The layer rows
/// come from the whole bake, so the picked frames are kept until it ends.
pub fn layers_preview(id: &str, mut bake: Bake, flat: &Rendered, bg: Option<&[u32]>, max: f64, zoom: Option<f64>) -> Vec<u8> {
    let (w, h) = bake.size();
    let idx = pick_frames(bake.frames(), max);
    let mut drawn = [false; 4];
    let mut emitting = [false; 4];
    let mut picked: Vec<Frame> = Vec::with_capacity(idx.len());
    let mut fi = 0;
    while bake.step() {
        for ((seen, emits), l) in drawn.iter_mut().zip(&mut emitting).zip(Layer::ALL) {
            *seen = *seen || holds(bake.frame(), l);
            *emits = *emits || layer_emit(bake.frame(), l).is_some();
        }
        while picked.len() < idx.len() && idx[picked.len()] == fi {
            picked.push(bake.frame().clone());
        }
        fi += 1;
    }
    let layers: Vec<Layer> = Layer::ALL.into_iter().zip(drawn).filter(|&(_, d)| d).map(|(l, _)| l).collect();
    let emits: Vec<Layer> = Layer::ALL.into_iter().zip(emitting).filter(|&(_, e)| e).map(|(l, _)| l).collect();
    let cols = idx.len();
    let left = 104;
    let k = size(zoom.unwrap_or_else(|| js::max(1.0, js::min(6.0, ((1600.0 - left as f64 - 8.0) / cols as f64 / (w as f64 + 8.0)).floor()))));
    let (cw, ch) = (w * k, h * k);
    enum Row<'a> {
        Layer(&'a [Layer]),
        Emission(Layer),
        Flat,
    }
    let rows: Vec<(String, Row)> = layers
        .iter()
        .map(|l| (l.name().to_uppercase(), Row::Layer(std::slice::from_ref(l))))
        .chain(emits.iter().map(|&l| (format!("{} EMIT", l.name().to_uppercase()), Row::Emission(l))))
        .chain([("LAYERED".into(), Row::Layer(&Layer::ALL[..])), ("ONE SHEET".into(), Row::Flat)])
        .collect();
    let mut img = Canvas::new(left + cols * (cw + 8), 46 + rows.len() * (ch + 8), [12, 11, 16, 255]);
    let names: Vec<String> = layers.iter().map(|l| l.name().to_uppercase()).collect();
    img.text(&format!("{id}  LAYERS  {}", names.join(" ")), 8, 8, 3, LABEL);
    for (r, (label, _)) in rows.iter().enumerate() {
        img.text(label, 8, (46 + r * (ch + 8)) as i64, 2, LABEL);
    }
    let bg = bg.map_or(Bg::None, Bg::Buf);
    let mut rgba = vec![0u8; w * h * 4];
    for (j, (&want, frame)) in idx.iter().zip(&picked).enumerate() {
        let x = left + j * (cw + 8);
        img.text(&format!("{want}  {}", js::to_fixed(flat.frames[want].t, 2)), x as i64, 30, 2, [140, 134, 160]);
        for (r, (_, row)) in rows.iter().enumerate() {
            let grey;
            let cell: &[u8] = match row {
                Row::Layer(show) => composite_layers(frame, &mut rgba, bg, show),
                Row::Emission(l) => {
                    grey = grey_rgba(layer_emit(frame, *l).as_deref(), w * h);
                    &grey
                }
                Row::Flat => &flat.frames[want].color,
            };
            img.paste(&upscale(cell, w, h, k), cw, ch, x as i64, (46 + r * (ch + 8)) as i64);
        }
    }
    img.png()
}

/// `n` grey bytes (none: black) as opaque RGBA.
fn grey_rgba(grey: Option<&[u8]>, n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n * 4];
    for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let v = grey.map_or(0, |g| g[i]);
        *px = [v, v, v, 255];
    }
    out
}

/// Animated preview through ffmpeg (GIF or MP4), scaled k times. Ok(false) if ffmpeg is missing.
pub fn write_video(file: &str, w: usize, h: usize, fps: f64, frames: &[&[u8]], k: usize, loops: f64) -> Result<bool, String> {
    let (ww, hh) = (w * k, h * k);
    let (even_w, even_h, mp4) = (ww + ww % 2, hh + hh % 2, file.ends_with(".mp4"));
    let vf = if mp4 {
        format!("pad={even_w}:{even_h}:0:0:black,format=yuv420p")
    } else {
        "split[a][b];[a]palettegen=max_colors=255:stats_mode=full[p];[b][p]paletteuse=dither=none".into()
    };
    let mut args: Vec<String> = ["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"].iter().map(|s| s.to_string()).collect();
    args.extend([format!("{ww}x{hh}"), "-r".into(), js::num_to_string(fps), "-i".into(), "-".into(), "-vf".into(), vf]);
    if mp4 {
        args.extend(["-c:v", "libx264", "-crf", "14", "-preset", "slow", "-movflags", "+faststart"].iter().map(|s| s.to_string()));
    } else {
        args.extend(["-loop".to_string(), "0".to_string()]);
    }
    args.push(file.into());
    mkdir_for(file);
    let mut child = match Command::new("ffmpeg").args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(_) => return Ok(false),
    };
    let mut stdin = child.stdin.take().unwrap();
    let out = std::thread::scope(|s| {
        s.spawn(move || {
            let mut l = 0.0;
            'all: while l < loops {
                for f in frames {
                    if stdin.write_all(&upscale(f, w, h, k)).is_err() {
                        break 'all;
                    }
                }
                l += 1.0;
            }
        });
        child.wait_with_output()
    })
    .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    Ok(true)
}

fn mkdir_for(file: &str) {
    if let Some(d) = Path::new(file).parent() {
        if !d.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(d);
        }
    }
}

/// Write a file, creating its directory. Returns the file name.
pub fn save(file: &str, buf: &[u8]) -> String {
    mkdir_for(file);
    std::fs::write(file, buf).unwrap_or_else(|e| panic!("{e}: {file}"));
    file.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contact_sheet_is_titled_with_the_size_of_the_frames_it_shows_not_the_default_looks() {
        let fx = load_effect("fire/torch").unwrap();
        let r = Rendered { w: 7, h: 5, fps: 12.0, n: 0, frames: Vec::new(), margin: 0, pivot: [0.0, 0.0] };
        let title = contact_title("fire/torch", fx, &r);
        assert!(title.starts_with("fire/torch  7x5  "), "{title}");
        assert!(title.contains("0F @12"), "{title}");
    }

    #[test]
    fn a_flat_sheet_keeps_the_bloom_of_an_emitter_at_the_edge_of_the_canvas() {
        use super::super::png::decode_png;
        use pixelfx::core::fx::{CanvasSpec, Geometry, Meta, Opts};
        use pixelfx::core::painter::Painter;
        fn draw(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
            p.glowing(1.0, |p| {
                for j in 0..9 {
                    for i in 0..9 {
                        p.px(f64::from(i) + 0.5, f64::from(j) + 0.5, 0xff00_00ff);
                    }
                }
            });
        }
        static EDGE: Effect = Effect {
            meta: Meta { name: "edge", duration: 0.0, canvas: CanvasSpec::Fixed(|_| Geometry { size: [9.0, 9.0], origin: [0.0, 0.0] }), ..Meta::DEFAULT },
            draw: Some(draw),
            ..Effect::EMPTY
        };
        let (_, png, _) = flat_sheet("t/edge", &EDGE, &RenderOpts { bg: Some("none".into()), ..Default::default() }, "edge");
        let (w, h, _) = decode_png(&png).unwrap();
        assert!(w > 9 + 8 && h > 9 + 8, "the bloom reaches past the 9 x 9 canvas, got {w}x{h}");
    }

    #[test]
    fn an_emitting_layer_has_a_grey_sheet_on_the_grid_of_its_colour_sheet_and_the_json_names_it() {
        use super::super::png::decode_png;
        let fx = load_effect("fire/torch").unwrap();
        let (sheets, json) = layer_sheets("fire/torch", fx, Bake::new(fx, &Default::default()), "torch");
        let emitting: Vec<_> = sheets.iter().filter(|s| s.emit.is_some()).collect();
        assert!(!emitting.is_empty(), "a torch glows");
        let listed = json.get("meta").and_then(|m| m.get("pixelfx")).and_then(|p| p.get("layers")).unwrap();
        for s in &sheets {
            let entry = listed.as_array().unwrap().iter().find(|l| l.get("name") == Some(&Json::Str(s.layer.name().into()))).unwrap();
            assert_eq!(entry.get("emit").is_some(), s.emit.is_some(), "{}", s.layer.name());
            if let Some(e) = &s.emit {
                assert_eq!(entry.get("emit"), Some(&Json::Str(format!("torch.{}.emit.png", s.layer.name()))));
                let (colour, emit) = (decode_png(&s.png).unwrap(), decode_png(e).unwrap());
                assert_eq!((colour.0, colour.1), (emit.0, emit.1), "same size, so same cells");
                let (ep, cp) = (emit.2.as_chunks::<4>().0, colour.2.as_chunks::<4>().0);
                assert!(ep.iter().any(|p| p[0] > 0), "something emits");
                assert!(ep.iter().zip(cp).all(|(e, c)| e[0] == 0 || c[3] > 0), "only coloured pixels emit");
            }
        }
        assert!(sheets.iter().all(|s| s.layer != Layer::Light || s.emit.is_none()), "raw lights never emit");
    }

    #[test]
    fn stale_sheets_of_layers_and_emission_are_removed_and_current_ones_stay() {
        let dir = std::env::temp_dir().join(format!("pixelfx-stale-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let stem = dir.join("t").to_string_lossy().into_owned();
        let names = ["t.base.png", "t.base.emit.png", "t.front.png", "t.front.emit.png", "t.light.png"];
        for n in names {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        remove_stale_layers(&stem, &[(Layer::Base, true), (Layer::Front, false)]);
        let left: Vec<bool> = names.iter().map(|n| dir.join(n).exists()).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(left, [true, true, true, false, false]);
    }
}

#[cfg(test)]
mod fx_dir_tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn a_non_utf8_fx_dir_is_an_error_not_unset() {
        use std::os::unix::ffi::OsStringExt;
        assert_eq!(fx_dir_value(None), Ok(None));
        assert_eq!(fx_dir_value(Some(OsString::new())), Ok(None));
        assert_eq!(fx_dir_value(Some("/g/fx".into())), Ok(Some("/g/fx".into())));
        assert!(fx_dir_value(Some(OsString::from_vec(vec![b'/', 0xff]))).is_err());
    }
}
