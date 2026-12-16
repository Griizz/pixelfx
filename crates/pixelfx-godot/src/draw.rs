//! Placements and per-layer drawing into a game's target set.
//!
//! A target set is the game's four parent canvas items (Back, Base, Front, Light) with one library child under each.
//! Every tick the children that held something are cleared, each live play queues its texture regions for the child
//! of each layer it has a resident frame on, and at the end of the tick each child records them grouped by sheet set
//! (spawn order within a set). Consecutive regions with one texture form a run, whatever their transforms. A run is
//! one triangle array (two triangles per region, quarter turns, mirroring and free angles folded into the corners)
//! under a separate render thread when it needs 16 or more rect calls, and under either thread model when 16 or more
//! of its regions change the free-angle transform; otherwise one rect per region (quarter turns and mirroring folded
//! into the destination rect, a free angle after a transform). Nothing is created or freed per play.
//!
//! The geometry (art-px rounding, rotation, mirror, strip tiling) is plain functions, testable without Godot.

use std::collections::HashMap;

use godot::builtin::{Color, PackedColorArray, PackedInt32Array, PackedVector2Array, Rect2, Rid, Transform2D, Vector2};
use godot::classes::rendering_server::CanvasItemTextureFilter;
use godot::classes::{RenderingServer, Shader, ShaderMaterial};
use godot::obj::{Gd, NewGd, Singleton};
use godot::prelude::ToGodot;
use pixelfx::core::Layer;
use pixelfx::core::emission::{EMIT_MAX, HUE_FLOOR};
use pixelfx::core::fx::Placements;
use pixelfx::core::math::Rect;
use pixelfx_baker::Region;

/// A game's registered target set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TargetSetId(pub(crate) u32);

/// A rotation of a play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rotation {
    /// `n` quarter turns, `n` in `0..=3`, clockwise on screen (Godot's y points down). Exact: every art px lands on
    /// one screen art px.
    Quarter(u8),
    /// An angle in radians, clockwise on screen. Resamples nearest-neighbour; needs `meta.free_angle`.
    Free(f32),
}

/// How a play's sheet is laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// One frame with its effect origin at `pos`.
    Frame,
    /// A horizontally seamless frame tiled from `pos` to `to`, never stretched.
    Strip { to: Vector2 },
}

/// Where and how a play is drawn: changes every frame at no bake cost.
///
/// For `Strip` the line's direction is the rotation, so `rotation` is not applied (it is still validated), and
/// `mirror` flips the strip across its line instead of along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub pos: Vector2,
    pub rotation: Rotation,
    pub mirror: bool,
    pub modulate: Color,
    pub mode: Mode,
    /// How much light the play's emitting pixels add to their colour (the layer shader's `emit_scale`); `None` takes
    /// [`FxConfig::emit_scale`](crate::FxConfig::emit_scale). Clamped to `0.0..=`[`EMIT_SCALE_MAX`], in steps of about
    /// 0.03. 0 draws the effect without its glow. Plays without emitting pixels ignore it.
    pub emit_scale: Option<f32>,
}

impl Placement {
    /// One frame at `pos`: no rotation, no mirror, white, the server's emit scale.
    pub fn frame(pos: Vector2) -> Placement {
        Placement { pos, rotation: Rotation::Quarter(0), mirror: false, modulate: Color::WHITE, mode: Mode::Frame, emit_scale: None }
    }

    /// A strip from `from` to `to`.
    pub fn strip(from: Vector2, to: Vector2) -> Placement {
        Placement { mode: Mode::Strip { to }, ..Placement::frame(from) }
    }

    pub fn rotated(self, rotation: Rotation) -> Placement {
        Placement { rotation, ..self }
    }

    pub fn mirrored(self) -> Placement {
        Placement { mirror: true, ..self }
    }

    pub fn modulated(self, modulate: Color) -> Placement {
        Placement { modulate, ..self }
    }

    /// Sets the play's emit scale: the light its emitting pixels add, relative to the server default of
    /// [`FxConfig::emit_scale`](crate::FxConfig::emit_scale) (1.5). Per play, so plays of one look can glow differently
    /// at no cost to batching, but a play with its own scale is always drawn as part of a triangle array.
    pub fn emit_scaled(self, scale: f32) -> Placement {
        Placement { emit_scale: Some(scale), ..self }
    }
}

/// The largest per-play emit scale; larger values are clamped to it.
pub const EMIT_SCALE_MAX: f32 = 8.0;

/// A play's emit scale as the 8 bits a triangle array carries in the fraction of its texel UVs: 0 is "the material's
/// default", `1 + round(scale / EMIT_SCALE_MAX * 254)` the scale (so 0 stays exactly 0).
pub(crate) fn emit_code(scale: Option<f32>) -> u8 {
    scale.map_or(0, |s| 1 + (s.clamp(0.0, EMIT_SCALE_MAX) / EMIT_SCALE_MAX * 254.0).round() as u8)
}

/// What the layer shader decodes `code` to; `None` for the default.
#[cfg(test)]
pub(crate) fn emit_decode(code: u8) -> Option<f32> {
    (code != 0).then(|| f32::from(code - 1) * (EMIT_SCALE_MAX / 254.0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementError {
    /// The effect does not declare the placement's mode, or the quarter turn is not in `0..=3`.
    Unsupported,
    /// A free angle (or a strip along a line that is neither horizontal nor vertical) on an effect without
    /// `meta.free_angle`.
    FreeAngle,
    /// `spawn` on a handle that was detached.
    StaleHandle,
}

/// Whether `p` is drawable for an effect declaring `placements` and `free_angle`. A strip is a quarter turn when its
/// end points, snapped to whole art px of `art_px` canvas units, share an x or a y.
pub fn validate(p: &Placement, placements: Placements, free_angle: bool, art_px: f32) -> Result<(), PlacementError> {
    let (needs, axis) = match p.mode {
        Mode::Frame => (Placements::FRAME, true),
        Mode::Strip { to } => {
            let (from, to) = (snap(p.pos, art_px), snap(to, art_px));
            (Placements::STRIP, to.x == from.x || to.y == from.y)
        }
    };
    if !placements.contains(needs) {
        return Err(PlacementError::Unsupported);
    }
    match p.rotation {
        Rotation::Quarter(n) if n > 3 => return Err(PlacementError::Unsupported),
        Rotation::Free(_) if !free_angle => return Err(PlacementError::FreeAngle),
        _ => {}
    }
    if !axis && !free_angle {
        return Err(PlacementError::FreeAngle);
    }
    Ok(())
}

/// `pos` (canvas units) rounded to whole art px of `art_px` canvas units each.
pub(crate) fn snap(pos: Vector2, art_px: f32) -> Vector2 {
    (pos / art_px).round() * art_px
}

/// The unit basis vectors `(a, b)` of a rotation; exact for quarter turns.
pub(crate) fn basis(rotation: Rotation) -> (Vector2, Vector2) {
    let (cos, sin) = match rotation {
        Rotation::Quarter(n) => [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][usize::from(n & 3)],
        Rotation::Free(angle) => (angle.cos(), angle.sin()),
    };
    (Vector2::new(cos, sin), Vector2::new(-sin, cos))
}

/// Art px (local, x along the frame or strip) to canvas units: scale by `art_px` with the given flips, then rotate,
/// then translate to `origin`.
pub(crate) fn transform(origin: Vector2, rotation: Rotation, flip_x: bool, flip_y: bool, art_px: f32) -> Transform2D {
    let (a, b) = basis(rotation);
    let sx = if flip_x { -art_px } else { art_px };
    let sy = if flip_y { -art_px } else { art_px };
    Transform2D { a: a * sx, b: b * sy, origin }
}

/// The rotation and length in whole art px of a strip between two snapped points; `None` when it is empty.
pub(crate) fn line(from: Vector2, to: Vector2, art_px: f32) -> Option<(Rotation, u32)> {
    let d = to - from;
    let len = (d.length() / art_px).round() as u32;
    if len == 0 {
        return None;
    }
    let rotation = match (d.x, d.y) {
        (x, 0.0) if x > 0.0 => Rotation::Quarter(0),
        (0.0, y) if y > 0.0 => Rotation::Quarter(1),
        (_, 0.0) => Rotation::Quarter(2),
        (0.0, _) => Rotation::Quarter(3),
        (x, y) => Rotation::Free(y.atan2(x)),
    };
    Some((rotation, len))
}

/// `(x offset, width)` of the regions tiling a strip `len` art px long with frames `period` wide whose source is the
/// part `x .. x + w` of the frame: region `i` at `i * period + x`, `w` wide, clipped to the strip's end. So a strip
/// tiles the same before its sheet is cropped (`x = 0`, `w = period`) and after.
pub(crate) fn strip_tiles(len: u32, period: u32, x: u32, w: u32) -> impl Iterator<Item = (u32, u32)> {
    let n = if period == 0 || w == 0 || x >= len { 0 } else { (len - x).div_ceil(period) };
    (0..n).map(move |i| {
        let at = i * period + x;
        (at, w.min(len - at))
    })
}

/// Where a play's source rect sits in its effect's frame, in art px.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    /// The frame width (`plan.size[0]`): a strip's tiling period.
    pub frame_w: u32,
    /// The source rect's top-left inside the frame: the crop's `(x, y)` once the sheet is complete, `(0, 0)` before.
    pub offset: [i32; 2],
    /// The effect origin inside the frame.
    pub origin: [i32; 2],
}

impl Source {
    /// The effect origin inside the source rect.
    pub fn pivot(&self) -> Vector2 {
        Vector2::new((self.origin[0] - self.offset[0]) as f32, (self.origin[1] - self.offset[1]) as f32)
    }
}

/// The local destination and the source rect of each region of one play, in art px: `tiles` from `strip_tiles`,
/// offset by `(x0, y0)`.
pub(crate) fn regions(src: Rect, x0: f32, y0: f32, tiles: impl Iterator<Item = (u32, u32)>) -> impl Iterator<Item = (Rect2, Rect2)> {
    let h = src.h.max(0) as f32;
    tiles.map(move |(x, tw)| {
        let dst = Rect2::from_components(x0 + x as f32, y0, tw as f32, h);
        let from = Rect2::from_components(src.x as f32, src.y as f32, tw as f32, h);
        (dst, from)
    })
}

/// The transform and regions one play records: `source` places `src` in the effect's frame. `None` when nothing is
/// drawn (an empty source or a zero-length strip).
pub(crate) fn commands(
    src: Rect,
    source: Source,
    p: &Placement,
    art_px: f32,
) -> Option<(Transform2D, impl Iterator<Item = (Rect2, Rect2)>)> {
    if src.w <= 0 || src.h <= 0 {
        return None;
    }
    let w = src.w as u32;
    let pivot = source.pivot();
    let pos = snap(p.pos, art_px);
    let (t, x0, tiles) = match p.mode {
        Mode::Frame => (transform(pos, p.rotation, p.mirror, false, art_px), -pivot.x, strip_tiles(w, w, 0, w)),
        Mode::Strip { to } => {
            let (rotation, len) = line(pos, snap(to, art_px), art_px)?;
            let x = source.offset[0].max(0) as u32;
            (transform(pos, rotation, false, p.mirror, art_px), 0.0, strip_tiles(len, source.frame_w, x, w))
        }
    };
    Some((t, regions(src, x0, -pivot.y, tiles)))
}

/// The single canvas command drawing `dst` (local art px) under `t`, when `t` is a quarter turn, mirroring and scale:
/// the destination rect in canvas units, a negative size asking Godot to flip that axis, and whether to transpose
/// (Godot then swaps the size it is given). `None` for a free angle, which needs `t` itself.
pub(crate) fn rect_command(t: Transform2D, dst: Rect2) -> Option<(Rect2, bool)> {
    let (a, b, o) = (t.a, t.b, t.origin);
    let (p0, p1) = (dst.position, dst.position + dst.size);
    if a.y == 0.0 && b.x == 0.0 {
        let (xa, xb) = (o.x + a.x * p0.x, o.x + a.x * p1.x);
        let (ya, yb) = (o.y + b.y * p0.y, o.y + b.y * p1.y);
        let size = Vector2::new((xb - xa).abs().copysign(a.x), (yb - ya).abs().copysign(b.y));
        Some((Rect2::new(Vector2::new(xa.min(xb), ya.min(yb)), size), false))
    } else if a.x == 0.0 && b.y == 0.0 {
        // Canvas x follows local y and canvas y local x. The flips apply to canvas axes and are read before Godot's
        // swap, so the size is given in local axes with the signs of the canvas axes.
        let (xa, xb) = (o.x + b.x * p0.y, o.x + b.x * p1.y);
        let (ya, yb) = (o.y + a.y * p0.x, o.y + a.y * p1.x);
        let size = Vector2::new((yb - ya).abs().copysign(b.x), (xb - xa).abs().copysign(a.y));
        Some((Rect2::new(Vector2::new(xa.min(xb), ya.min(yb)), size), true))
    } else {
        None
    }
}

/// Godot's corner order for a rect command, as fractions of the rect.
const CORNERS: [Vector2; 4] = [Vector2::new(0.0, 0.0), Vector2::new(0.0, 1.0), Vector2::new(1.0, 1.0), Vector2::new(1.0, 0.0)];

/// The corners of a rect `(rect, transpose)` from `rect_command` sampling `src`, computed as Godot 4.7 computes those
/// of a texture-region rect: a negative size flips that axis, `transpose` swaps the size and the source axes. In
/// Godot's corner order: each corner's position and its UV in texels.
pub(crate) fn quad(rect: Rect2, transpose: bool, src: Rect2) -> [(Vector2, Vector2); 4] {
    let (flip_h, flip_v) = (rect.size.x < 0.0, rect.size.y < 0.0);
    let size = rect.size.abs();
    let size = if transpose { Vector2::new(size.y, size.x) } else { size };
    CORNERS.map(|c| {
        let at = Vector2::new(if flip_h { 1.0 - c.x } else { c.x }, if flip_v { 1.0 - c.y } else { c.y });
        let uv = if transpose { Vector2::new(c.y, c.x) } else { c };
        (rect.position + size * at, src.position + src.size * uv)
    })
}

/// Under a separate render thread, runs needing fewer rect calls than this (one per region, one more per transform
/// change) are recorded as rects: a triangle array costs Godot a vertex buffer per call, which outweighs a few rects
/// (most runs are short on the Compatibility renderer's small sheet pages). Under either thread model a run with at
/// least this many free-angle transform changes is one triangle array: a rotated region costs two rect calls, more
/// than its share of an array.
const MIN_ARRAY: usize = 16;

/// One region to record: its rect as Godot takes it (`rect_command`, or the local rect under a free angle's
/// transform), its source in texels, its colour, and the transform its rect is drawn under (identity unless a free
/// angle).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Quad {
    rect: Rect2,
    transpose: bool,
    src: Rect2,
    modulate: Color,
    transform: Transform2D,
    /// The play's [`emit_code`].
    emit: u8,
}

/// The regions being gathered for one child: one texture, in order.
struct Batch {
    texture: Rid,
    quads: Vec<Quad>,
    /// Whether every quad has the first one's colour.
    uniform: bool,
    /// Whether any quad has an emit scale of its own, which only a triangle array can carry.
    scaled: bool,
    /// How many quads have another transform than the one before (the first: than identity), each a
    /// `canvas_item_add_set_transform` when recorded as rects.
    turns: usize,
}

impl Quad {
    /// The quad drawing `dst` (local art px) under `t`, sampling `src`: a rect under identity when `rect_command`
    /// folds `t` into one, else `dst` under `t`.
    fn new(t: Transform2D, dst: Rect2, src: Rect2, modulate: Color, emit: u8) -> Quad {
        match rect_command(t, dst) {
            Some((rect, transpose)) => Quad { rect, transpose, src, modulate, transform: Transform2D::IDENTITY, emit },
            None => Quad { rect: dst, transpose: false, src, modulate, transform: t, emit },
        }
    }
}

impl Batch {
    fn new() -> Batch {
        Batch { texture: Rid::Invalid, quads: Vec::new(), uniform: true, scaled: false, turns: 0 }
    }

    /// Whether the run is recorded as one triangle array: it has a quad with an emit scale of its own (a rect carries
    /// none), at least [`MIN_ARRAY`] turns, or at least `min_calls` rect calls (regions and turns).
    fn arrays(&self, min_calls: usize) -> bool {
        self.scaled || self.turns >= MIN_ARRAY || self.quads.len() + self.turns >= min_calls
    }

    fn push(&mut self, q: Quad) {
        self.uniform &= self.quads.first().is_none_or(|f| f.modulate == q.modulate);
        self.scaled |= q.emit != 0;
        self.turns += usize::from(self.quads.last().map_or(Transform2D::IDENTITY, |p| p.transform) != q.transform);
        self.quads.push(q);
    }
}

/// `a × b + c` rounded once to f32, as a fused multiply-add: the product is exact in f64, so only the sum rounds twice
/// (to f64, then f32), which differs from one rounding only when the f64 sum lies exactly halfway between two f32s.
/// Cheaper than `f32::mul_add`, which is a libm call on the x86-64 baseline.
fn fma(a: f32, b: f32, c: f32) -> f32 {
    (f64::from(a) * f64::from(b) + f64::from(c)) as f32
}

/// `p` under `t` in the order Godot 4.7's RD canvas shader computes a rect corner under its item's transform, as the
/// Vulkan driver here compiles it: `a·x + (b·y + origin)`, both fused. Exact for identity. With this order a free
/// angle's corners in a triangle array match the rect path's on the GPU in all but rare bits (see `flush`).
fn xform(t: Transform2D, p: Vector2) -> Vector2 {
    Vector2::new(fma(t.a.x, p.x, fma(t.b.x, p.y, t.origin.x)), fma(t.a.y, p.x, fma(t.b.y, p.y, t.origin.y)))
}

impl Batch {
    /// The triangle array's points and UVs, six per region: two triangles in the corner order Godot's rects use
    /// (0-1-2, 0-2-3), each corner under the quad's transform (`xform`). UVs are texels `u` encoded as `-1 - u`, which
    /// the children's shader turns into Godot's UVs; the quad's emit code is added to `u.x` as a fraction of 1/256,
    /// exact in f32 up to the largest texture (texels are whole numbers).
    fn vertices(&self, points: &mut [Vector2], uvs: &mut [Vector2]) {
        let (points, uvs) = (points.as_chunks_mut::<6>().0, uvs.as_chunks_mut::<6>().0);
        for ((q, points), uvs) in self.quads.iter().zip(points).zip(uvs) {
            let corners = quad(q.rect, q.transpose, q.src).map(|(at, uv)| (xform(q.transform, at), uv));
            let code = f32::from(q.emit) / 256.0;
            for (j, i) in [0, 1, 2, 0, 2, 3].into_iter().enumerate() {
                points[j] = corners[i].0;
                uvs[j] = Vector2::new(-1.0 - (corners[i].1.x + code), -1.0 - corners[i].1.y);
            }
        }
    }

    fn clear(&mut self) {
        self.quads.clear();
        self.uniform = true;
        self.scaled = false;
        self.turns = 0;
    }
}

/// The UV decode of every child's vertex shader: a UV below 0 is a triangle array's texel UV `u` encoded as `-1 - u`
/// (rect UVs are never negative), scaled by the texture's pixel size as Godot scales a rect's source. The fraction of
/// `u.x` is the play's [`emit_code`], set into `scale` by the glow shader (`emit`); the other children ignore it.
fn decode(emit: bool) -> String {
    let code = if emit {
        "\t\tfloat code = floor((u - texel) * 256.0 + 0.5);\n\t\tif (code > 0.0) {\n\t\t\tscale = (code - 1.0) * (EMIT_SCALE_MAX / 254.0);\n\t\t}\n"
    } else {
        ""
    };
    format!("\tif (UV.x < 0.0) {{\n\t\tfloat u = -1.0 - UV.x;\n\t\tfloat texel = floor(u);\n{code}\t\tUV = vec2(texel, -1.0 - UV.y) * TEXTURE_PIXEL_SIZE;\n\t}}\n")
}

/// The colour layers' canvas shader: Godot's default plus the UV decode. It is shaded, so Godot's 2D lights,
/// `CanvasModulate` and shadows act on it as on any sprite; the emission texture bound as the specular channel of the
/// `CanvasTexture` is not a specular map to Godot's lighting, which reads it only with a normal map (and none is bound).
fn colour_shader() -> String {
    format!(
        "shader_type canvas_item;\n\nvoid vertex() {{\n{}}}\n",
        decode(false),
    )
}

/// The glow children's shader, `unshaded` and additive so lighting and `CanvasModulate` leave the boost alone (a shaded
/// item multiplies its colour by the canvas modulate, which would dim it): where the colour texture has an `R8`
/// emission texture bound as the specular channel of its `CanvasTexture`, a pixel adds its own hue times its strength
/// and the play's emit scale, so it can pass the glow threshold of an HDR 2D viewport. Such a `CanvasTexture` has
/// shininess 0 (`SPECULAR_SHININESS.a`); a plain texture's is Godot's default 1, so it adds nothing. (The texture's own
/// colour cannot say: a plain texture's default specular is white, and an `R8` reads as grey on the RenderingDevice
/// route.) The emission is read raw (`SPECULAR_SHININESS_TEXTURE`). `blend_add` adds the colour times its alpha, so
/// the output carries the pixel's alpha.
fn glow_shader() -> String {
    format!(
        "shader_type canvas_item;\nrender_mode unshaded, blend_add;\n\nuniform float emit_scale = {scale:?};\nconst float EMIT_SCALE_MAX = {max:?};\nvarying flat float scale;\n\nvoid vertex() {{\n\tscale = emit_scale;\n{decode}}}\n\nvoid fragment() {{\n\tvec4 sp = texture(SPECULAR_SHININESS_TEXTURE, UV);\n\tfloat s = SPECULAR_SHININESS.a < 0.5 ? sp.r * {strength:?} : 0.0;\n\tvec3 hue = COLOR.rgb / max(max(COLOR.r, max(COLOR.g, COLOR.b)), {floor:?});\n\tCOLOR = vec4(hue * s * scale, COLOR.a);\n}}\n",
        scale = pixelfx::core::emission::EMIT_SCALE,
        max = EMIT_SCALE_MAX,
        strength = EMIT_MAX,
        floor = HUE_FLOOR,
        decode = decode(true),
    )
}

/// The Light child's: the texel decode only, blending additively.
fn light_shader() -> String {
    format!(
        "shader_type canvas_item;\nrender_mode blend_add;\n\nvoid vertex() {{\n{}}}\n",
        decode(false),
    )
}

fn material(code: &str) -> Gd<ShaderMaterial> {
    let mut shader = Shader::new_gd();
    shader.set_code(code);
    let mut material = ShaderMaterial::new_gd();
    material.set_shader(&shader);
    material
}

/// One texture region to record: `dst` (local art px) under `t`, sampling `src` of `texture`.
#[derive(Clone, Copy)]
struct Cmd {
    texture: Rid,
    t: Transform2D,
    dst: Rect2,
    src: Rect2,
    modulate: Color,
    emit: u8,
}

/// The children of a [`TargetSet`]: the colour child of each of the four layers in `Layer::ALL` order, then the glow
/// child of Back, Base and Front (the Light layer has none).
const CHILDREN: usize = 7;

/// This tick's regions per child, with the rank of their group.
type Pending = [Vec<(u32, Cmd)>; CHILDREN];

/// Queues one region on `layer`'s colour child (which has no emit code: its shader reads none) and, where its page
/// has `glows` and the play's effective emit scale (`scale`, already resolved against the server default) is not 0, on
/// the layer's glow child with `emit`, the play's [`emit_code`] that the glow shader reads.
fn enqueue(pending: &mut Pending, layer: Layer, glows: bool, rank: u32, cmd: Cmd, emit: u8, scale: f32) {
    let l = layer as usize;
    if glows && layer != Layer::Light && scale > 0.0 {
        pending[4 + l].push((rank, Cmd { emit, ..cmd }));
    }
    pending[l].push((rank, cmd));
}

/// Builds one play's frame on `layer` into `pending`; see [`TargetSet::draw`].
#[allow(clippy::too_many_arguments)]
fn build(
    pending: &mut Pending,
    ranks: &mut HashMap<u64, u32>,
    art_px: f32,
    default_scale: f32,
    layer: Layer,
    region: Region,
    source: Source,
    p: &Placement,
    group: u64,
) {
    let Some((t, regions)) = commands(region.rect, source, p, art_px) else { return };
    let texture = Rid::new(region.texture.0);
    let next = ranks.len() as u32;
    let rank = *ranks.entry(group).or_insert(next);
    let scale = p.emit_scale.unwrap_or(default_scale);
    let emit = emit_code(p.emit_scale);
    for (dst, src) in regions {
        let cmd = Cmd { texture, t, dst, src, modulate: p.modulate, emit: 0 };
        enqueue(pending, layer, region.emits, rank, cmd, emit, scale);
    }
}

/// The game's four parent canvas items and the library's children under them: a colour child under each, in
/// `Layer::ALL` order, and a glow child after the colour child of Back, Base and Front.
pub struct TargetSet {
    pub parents: [Rid; 4],
    pub items: [Rid; CHILDREN],
    /// The children's materials: shaded colour (Back, Base and Front), additive Light, unshaded additive glow. Alive as
    /// long as the set.
    materials: [Gd<ShaderMaterial>; 3],
    /// Which children hold commands from the last tick.
    drawn: [bool; CHILDREN],
    /// Each child's transform as of its last command (identity after a clear).
    transforms: [Transform2D; CHILDREN],
    /// Recorded at `end`.
    pending: Pending,
    /// Each group's rank this tick: the order of its first region.
    ranks: HashMap<u64, u32>,
    /// Canvas units per art px.
    art_px: f32,
    /// The server's emit scale, for plays that set none.
    emit_scale: f32,
    /// The run `end` is gathering.
    batch: Batch,
    /// The fewest rect calls a run takes to be recorded as one triangle array: [`MIN_ARRAY`] under a separate render
    /// thread, else never (a run with [`MIN_ARRAY`] free-angle turns is one under both).
    min_calls: usize,
}

impl TargetSet {
    /// One child canvas item under each parent; the game's parents are not modified. The children have no z of their
    /// own and filter nearest-neighbour; the Light child blends additively. Each colour child of Back, Base and Front
    /// has a glow child created right after it, so it draws directly above it under the same parent.
    ///
    /// Under a separate render thread each RenderingServer call is copied into that thread's command queue, so a run
    /// of regions is one triangle array. When the main thread renders (Godot's `safe` model) calls run at once, and a
    /// rect per region costs it less than building the array, so a run stays rects unless its free angles would add
    /// a transform call per region.
    pub fn new(parents: [Rid; 4], art_px: f32, emit_scale: f32) -> TargetSet {
        let mut rs = RenderingServer::singleton();
        let mut items = [Rid::Invalid; CHILDREN];
        for item in &mut items {
            *item = rs.canvas_item_create();
            rs.canvas_item_set_default_texture_filter(*item, CanvasItemTextureFilter::NEAREST);
        }
        // A colour child is parented before the glow child over it, which is what puts the glow above it.
        for (l, parent) in parents.into_iter().enumerate() {
            rs.canvas_item_set_parent(items[l], parent);
            if l < 3 {
                rs.canvas_item_set_parent(items[4 + l], parent);
            }
        }
        let mut materials = [material(&colour_shader()), material(&light_shader()), material(&glow_shader())];
        materials[2].set_shader_parameter("emit_scale", &emit_scale.to_variant());
        for (c, item) in items.iter().enumerate() {
            let m = match c {
                3 => &materials[1],
                0..=2 => &materials[0],
                _ => &materials[2],
            };
            rs.canvas_item_set_material(*item, m.get_rid());
        }
        TargetSet {
            parents,
            items,
            materials,
            drawn: [false; CHILDREN],
            transforms: [Transform2D::IDENTITY; CHILDREN],
            pending: Default::default(),
            ranks: HashMap::new(),
            art_px,
            emit_scale,
            batch: Batch::new(),
            min_calls: if rs.is_on_render_thread() { usize::MAX } else { MIN_ARRAY },
        }
    }

    /// Starts a tick: clears each child that holds last tick's commands. A child that was empty stays untouched.
    pub fn begin(&mut self) {
        let mut rs = RenderingServer::singleton();
        for (item, drawn) in self.items.iter().zip(&mut self.drawn) {
            if std::mem::take(drawn) {
                rs.canvas_item_clear(*item);
            }
        }
        self.transforms = [Transform2D::IDENTITY; CHILDREN];
        self.ranks.clear();
    }

    /// Queues one play's frame on `layer`: `region` (from the uploader) is its rect in its texture and whether that
    /// holds emission, placed in the effect's frame by `source`. Positions round to whole art px. `group` names the sheet set it comes from (one
    /// look and variant).
    pub fn draw(&mut self, layer: Layer, region: Region, source: Source, p: &Placement, group: u64) {
        build(&mut self.pending, &mut self.ranks, self.art_px, self.emit_scale, layer, region, source, p, group);
    }

    /// Ends a tick: records each child's queued regions grouped by set, so a set's regions that share a page form one
    /// run. Groups go in the order of their first region; within a group, regions keep the order they came in (spawn
    /// order). Plays of different sets are restacked, but never two plays of one set.
    pub fn end(&mut self) {
        for l in 0..CHILDREN {
            let mut pending = std::mem::take(&mut self.pending[l]);
            pending.sort_by_key(|&(rank, _)| rank);
            for (_, c) in pending.drain(..) {
                self.queue(l, c);
            }
            self.flush(l);
            self.pending[l] = pending;
        }
    }

    /// Adds one region of child `l` to the run, first recording the run when the texture changes. A free angle's
    /// region joins the run in local art px under its transform.
    fn queue(&mut self, l: usize, c: Cmd) {
        if self.batch.texture != c.texture {
            self.flush(l);
            self.batch.texture = c.texture;
        }
        self.batch.push(Quad::new(c.t, c.dst, c.src, c.modulate, c.emit));
    }

    /// Records the run on child `l`: one triangle array with free angles folded into the corners, or one rect per
    /// region, each after a transform when the child's last one differs, for a run of fewer rect calls than
    /// `min_calls` and fewer turns than [`MIN_ARRAY`].
    ///
    /// Both draw the same pixels for quarter turns and mirrors (bit-equal corners). For a free angle the GPU computes
    /// a rect's corners and UVs itself, so an array's CPU corners (`xform`) and texel UVs can differ from them in the
    /// last bit: a pixel whose centre lies within that rounding of a region's edge, or whose sample lies within it of
    /// a texel boundary, can take the neighbouring texel or coverage (a few pixels per frame with 2,000 plays in the
    /// demo's `--volley`, none in `--placements`).
    ///
    /// Neither samples outside its regions, without clamping: nearest filtering of whole-texel rects stays inside them.
    /// (A rect's `clip_uv`, on by default, would clamp to the source rect as Godot 4.7 passes it to the fragment
    /// shader: in half floats, which cut up to ~7 texels off a region's far edge on a 16k-wide texture.)
    fn flush(&mut self, l: usize) {
        let b = &mut self.batch;
        if b.quads.is_empty() {
            return;
        }
        let item = self.items[l];
        let current = &mut self.transforms[l];
        let mut rs = RenderingServer::singleton();
        if !b.arrays(self.min_calls) {
            for q in &b.quads {
                if *current != q.transform {
                    rs.canvas_item_add_set_transform(item, q.transform);
                    *current = q.transform;
                }
                rs.canvas_item_add_texture_rect_region_ex(item, q.rect, b.texture, q.src)
                    .modulate(q.modulate)
                    .transpose(q.transpose)
                    .clip_uv(false)
                    .done();
            }
        } else {
            if *current != Transform2D::IDENTITY {
                rs.canvas_item_add_set_transform(item, Transform2D::IDENTITY);
                *current = Transform2D::IDENTITY;
            }
            let n = 6 * b.quads.len();
            let (mut points, mut uvs) = (PackedVector2Array::new(), PackedVector2Array::new());
            points.resize(n);
            uvs.resize(n);
            b.vertices(points.as_mut_slice(), uvs.as_mut_slice());
            let first = b.quads[0].modulate;
            let colors = if b.uniform && first == Color::WHITE {
                PackedColorArray::new()
            } else if b.uniform {
                PackedColorArray::from(&[first])
            } else {
                b.quads.iter().flat_map(|q| [q.modulate; 6]).collect()
            };
            rs.canvas_item_add_triangle_array_ex(item, &PackedInt32Array::new(), &points, &colors)
                .uvs(&uvs)
                .texture(b.texture)
                .done();
        }
        b.clear();
        self.drawn[l] = true;
    }

    /// Frees the children, then the materials.
    pub fn free(self) {
        let mut rs = RenderingServer::singleton();
        for item in self.items {
            rs.free_rid(item);
        }
        drop(self.materials);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32) -> Vector2 {
        Vector2::new(x, y)
    }

    fn apply(t: Transform2D, p: Vector2) -> Vector2 {
        t.a * p.x + t.b * p.y + t.origin
    }

    fn close(a: Vector2, b: Vector2) -> bool {
        (a - b).length() < 1e-4
    }

    fn queued(region_emits: bool, layer: Layer, scale: Option<f32>, default: f32) -> Pending {
        let mut pending = Pending::default();
        let region = Region { texture: pixelfx_baker::TextureRef(7), rect: Rect { x: 0, y: 0, w: 4, h: 4 }, at: [0, 0], emits: region_emits };
        let p = Placement { emit_scale: scale, ..Placement::frame(v(0.0, 0.0)) };
        build(&mut pending, &mut HashMap::new(), 1.0, default, layer, region, Source { frame_w: 4, offset: [0, 0], origin: [0, 0] }, &p, 1);
        pending
    }

    #[test]
    fn an_emitting_region_gets_a_glow_command_with_its_plays_scale_after_its_colour_which_carries_none() {
        let pending = queued(true, Layer::Base, Some(2.0), 1.5);
        let lens = pending.iter().map(Vec::len).collect::<Vec<_>>();
        assert_eq!(lens, [0, 1, 0, 0, 0, 1, 0]);
        assert_eq!(pending[Layer::Base as usize][0].1.emit, 0, "the colour shader reads no emit code");
        let glow = pending[5][0].1;
        assert!((emit_decode(glow.emit).unwrap() - 2.0).abs() < 0.02);
    }

    #[test]
    fn a_cell_without_emission_queues_only_its_colour_command() {
        let pending = queued(false, Layer::Front, Some(2.0), 1.5);
        assert_eq!(pending.iter().map(Vec::len).collect::<Vec<_>>(), [0, 0, 1, 0, 0, 0, 0]);
    }

    #[test]
    fn a_zero_effective_scale_queues_no_glow_command_whether_set_by_the_play_or_the_server() {
        for (scale, default) in [(Some(0.0), 1.5), (None, 0.0), (Some(-1.0), 1.5)] {
            let pending = queued(true, Layer::Base, scale, default);
            assert_eq!(pending.iter().map(Vec::len).collect::<Vec<_>>(), [0, 1, 0, 0, 0, 0, 0], "{scale:?} {default}");
        }
        let server = queued(true, Layer::Base, None, 1.5);
        assert_eq!(server[5].len(), 1, "no scale of its own takes the server's");
        assert_eq!(server[5][0].1.emit, 0, "and the glow shader's own uniform");
    }

    #[test]
    fn the_light_layer_never_queues_a_glow_command() {
        let pending = queued(true, Layer::Light, Some(2.0), 1.5);
        assert_eq!(pending.iter().map(Vec::len).collect::<Vec<_>>(), [0, 0, 0, 1, 0, 0, 0]);
    }

    const SRC: Rect = Rect { x: 40, y: 8, w: 16, h: 10 };

    /// `SRC` as a whole 16 art px frame (no crop) with the effect origin at `(ox, oy)`.
    fn whole(ox: i32, oy: i32) -> Source {
        Source { frame_w: 16, offset: [0, 0], origin: [ox, oy] }
    }

    #[test]
    fn positions_round_to_whole_art_px() {
        assert_eq!(snap(v(10.4, -3.6), 1.0), v(10.0, -4.0));
        assert_eq!(snap(v(10.9, 5.0), 2.0), v(10.0, 6.0));
        assert_eq!(snap(v(11.1, -5.1), 2.0), v(12.0, -6.0));
        assert_eq!(snap(v(1.4, 0.76), 0.5), v(1.5, 1.0));
    }

    #[test]
    fn quarter_turns_are_exact_and_clockwise() {
        let x = v(1.0, 0.0);
        let want = [v(1.0, 0.0), v(0.0, 1.0), v(-1.0, 0.0), v(0.0, -1.0)];
        for (n, want) in want.into_iter().enumerate() {
            let t = transform(v(0.0, 0.0), Rotation::Quarter(n as u8), false, false, 1.0);
            assert_eq!(apply(t, x), want, "quarter {n}");
            let (a, b) = basis(Rotation::Quarter(n as u8));
            assert_eq!(b, v(-a.y, a.x), "quarter {n} keeps handedness");
        }
    }

    #[test]
    fn transform_scales_by_art_px_then_translates() {
        let t = transform(v(100.0, 50.0), Rotation::Quarter(1), false, false, 3.0);
        assert_eq!(apply(t, v(2.0, 1.0)), v(97.0, 56.0));
    }

    #[test]
    fn free_angle_rotates_by_radians() {
        let t = transform(v(5.0, 5.0), Rotation::Free(std::f32::consts::FRAC_PI_4), false, false, 1.0);
        let h = std::f32::consts::FRAC_1_SQRT_2;
        assert!(close(apply(t, v(1.0, 0.0)), v(5.0 + h, 5.0 + h)));
        assert!(close(apply(t, v(0.0, 1.0)), v(5.0 - h, 5.0 + h)));
    }

    #[test]
    fn mirror_flips_local_x_before_rotating() {
        let t = transform(v(0.0, 0.0), Rotation::Quarter(0), true, false, 2.0);
        assert_eq!(apply(t, v(3.0, 1.0)), v(-6.0, 2.0));
        let t = transform(v(0.0, 0.0), Rotation::Quarter(1), true, false, 1.0);
        assert_eq!(apply(t, v(1.0, 0.0)), v(0.0, -1.0));
    }

    #[test]
    fn strip_tiles_end_to_end_with_the_last_cropped() {
        assert_eq!(strip_tiles(40, 16, 0, 16).collect::<Vec<_>>(), [(0, 16), (16, 16), (32, 8)]);
        assert_eq!(strip_tiles(32, 16, 0, 16).collect::<Vec<_>>(), [(0, 16), (16, 16)]);
        assert_eq!(strip_tiles(5, 16, 0, 16).collect::<Vec<_>>(), [(0, 5)]);
        assert_eq!(strip_tiles(0, 16, 0, 16).count(), 0);
        assert_eq!(strip_tiles(10, 0, 0, 0).count(), 0);
    }

    #[test]
    fn cropped_strip_tiles_keep_the_frame_period() {
        assert_eq!(strip_tiles(60, 24, 4, 16).collect::<Vec<_>>(), [(4, 16), (28, 16), (52, 8)]);
        assert_eq!(strip_tiles(30, 24, 4, 16).collect::<Vec<_>>(), [(4, 16), (28, 2)]);
        assert_eq!(strip_tiles(4, 24, 4, 16).count(), 0, "the strip ends before the drawn part");
    }

    #[test]
    fn line_directions_map_to_quarter_turns() {
        assert_eq!(line(v(0.0, 0.0), v(40.0, 0.0), 1.0), Some((Rotation::Quarter(0), 40)));
        assert_eq!(line(v(0.0, 0.0), v(0.0, 40.0), 1.0), Some((Rotation::Quarter(1), 40)));
        assert_eq!(line(v(0.0, 0.0), v(-40.0, 0.0), 2.0), Some((Rotation::Quarter(2), 20)));
        assert_eq!(line(v(0.0, 0.0), v(0.0, -40.0), 1.0), Some((Rotation::Quarter(3), 40)));
        assert_eq!(line(v(3.0, 3.0), v(3.0, 3.0), 1.0), None);
    }

    #[test]
    fn diagonal_line_is_a_free_angle_of_rounded_length() {
        let Some((Rotation::Free(a), len)) = line(v(0.0, 0.0), v(30.0, 30.0), 1.0) else { panic!() };
        assert!((a - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
        assert_eq!(len, 42); // 42.43 rounds down
    }

    #[test]
    fn frame_draws_one_region_around_the_pivot() {
        let p = Placement::frame(v(10.3, 20.6));
        let (t, regions) = commands(SRC, whole(8, 5), &p, 1.0).unwrap();
        assert_eq!(t.origin, v(10.0, 21.0));
        let regions: Vec<_> = regions.collect();
        assert_eq!(regions, [(Rect2::from_components(-8.0, -5.0, 16.0, 10.0), Rect2::from_components(40.0, 8.0, 16.0, 10.0))]);
        // The effect origin lands on the snapped position.
        assert_eq!(apply(t, regions[0].0.position + v(8.0, 5.0)), v(10.0, 21.0));
    }

    #[test]
    fn horizontal_strip_crops_the_last_region_and_never_stretches() {
        let p = Placement::strip(v(0.0, 0.0), v(40.0, 0.0));
        let (t, regions) = commands(SRC, whole(8, 5), &p, 1.0).unwrap();
        assert_eq!((t.a, t.b), (v(1.0, 0.0), v(0.0, 1.0)));
        let regions: Vec<_> = regions.collect();
        assert_eq!(regions.len(), 3);
        for (dst, src) in &regions {
            assert_eq!(dst.size, src.size, "never stretched");
            assert_eq!(src.position, v(40.0, 8.0));
            assert_eq!(dst.position.y, -5.0);
        }
        assert_eq!(regions.iter().map(|(d, _)| d.position.x).collect::<Vec<_>>(), [0.0, 16.0, 32.0]);
        assert_eq!(regions[2].0.size.x, 8.0);
    }

    #[test]
    fn a_strip_looks_the_same_before_and_after_its_sheet_is_cropped() {
        // A 24×14 frame, origin (12, 7), whose drawn part is the 16×10 crop at (4, 2).
        let p = Placement::strip(v(0.0, 0.0), v(60.0, 0.0));
        let full = Rect { x: 0, y: 0, w: 24, h: 14 };
        let before = Source { frame_w: 24, offset: [0, 0], origin: [12, 7] };
        let after = Source { offset: [4, 2], ..before };
        let (t0, uncropped) = commands(full, before, &p, 1.0).unwrap();
        let (t1, cropped) = commands(SRC, after, &p, 1.0).unwrap();
        assert_eq!(t0, t1);
        let uncropped: Vec<_> = uncropped.collect();
        let cropped: Vec<_> = cropped.collect();
        let xs = |r: &[(Rect2, Rect2)]| r.iter().map(|(d, _)| (d.position.x, d.size.x)).collect::<Vec<_>>();
        assert_eq!(xs(&uncropped), [(0.0, 24.0), (24.0, 24.0), (48.0, 12.0)]);
        assert_eq!(xs(&cropped), [(4.0, 16.0), (28.0, 16.0), (52.0, 8.0)], "each crop sits in its frame's tile");
        assert_eq!(uncropped[0].0.position.y, -7.0);
        assert_eq!(cropped[0].0.position.y, -5.0, "the crop's rows stay where they were in the frame");
        for (dst, src) in &cropped {
            assert_eq!(src.position, v(40.0, 8.0));
            assert_eq!(dst.size, src.size, "never stretched");
        }
    }

    #[test]
    fn vertical_strip_runs_down_its_line() {
        let p = Placement::strip(v(5.0, 5.0), v(5.0, 37.0));
        let (t, regions) = commands(SRC, whole(8, 5), &p, 2.0).unwrap();
        let regions: Vec<_> = regions.collect();
        assert_eq!(regions.len(), 1); // 16 art px long
        let (dst, _) = regions[0];
        let end = apply(t, v(dst.position.x + dst.size.x, 0.0));
        assert_eq!(apply(t, v(0.0, 0.0)), v(6.0, 6.0));
        assert_eq!(end, v(6.0, 38.0));
    }

    #[test]
    fn diagonal_strip_ends_at_its_target() {
        let p = Placement::strip(v(0.0, 0.0), v(30.0, 40.0));
        let (t, regions) = commands(SRC, whole(0, 5), &p, 1.0).unwrap();
        let regions: Vec<_> = regions.collect();
        assert_eq!(regions.iter().map(|(d, _)| d.size.x).collect::<Vec<_>>(), [16.0, 16.0, 16.0, 2.0]);
        let (dst, _) = regions[3];
        assert!(close(apply(t, v(dst.position.x + dst.size.x, 0.0)), v(30.0, 40.0)));
    }

    #[test]
    fn mirrored_strip_flips_across_its_line() {
        let p = Placement::strip(v(0.0, 0.0), v(32.0, 0.0)).mirrored();
        let (t, _) = commands(SRC, whole(0, 5), &p, 1.0).unwrap();
        assert_eq!(apply(t, v(32.0, 0.0)), v(32.0, 0.0));
        assert_eq!(apply(t, v(0.0, 3.0)), v(0.0, -3.0));
    }

    /// Twice the signed area of a triangle.
    fn area(a: Vector2, b: Vector2, c: Vector2) -> f32 {
        (b - a).cross(c - a)
    }

    #[test]
    fn quad_corners_draw_every_quarter_turn_and_mirror_as_the_transform_does() {
        let dst = Rect2::from_components(-8.0, -5.0, 16.0, 10.0);
        let src = Rect2::from_components(40.0, 8.0, 16.0, 10.0);
        // The local point of `dst` that samples texel point `uv` of `src`.
        let local = |uv: Vector2| dst.position + (uv - src.position) / src.size * dst.size;
        let src_corners = |q: [(Vector2, Vector2); 4]| {
            let mut uvs = q.map(|(_, uv)| (uv.x as i32, uv.y as i32));
            uvs.sort();
            uvs
        };
        let all = [(40, 8), (40, 18), (56, 8), (56, 18)];
        for n in 0..4u8 {
            for (fx, fy) in [(false, false), (true, false), (false, true), (true, true)] {
                let t = transform(v(100.0, 50.0), Rotation::Quarter(n), fx, fy, 2.0);
                let (rect, transpose) = rect_command(t, dst).unwrap();
                let q = quad(rect, transpose, src);
                assert_eq!(src_corners(q), all, "quarter {n} flips {fx} {fy}: each source corner once");
                for (at, uv) in q {
                    assert_eq!(at, apply(t, local(uv)), "quarter {n} flips {fx} {fy} at texel {uv}");
                }
                // Triangles 0-1-2 and 0-2-3 tile the region without overlap.
                let ((p0, _), (p1, _), (p2, _), (p3, _)) = (q[0], q[1], q[2], q[3]);
                let (a, b) = (area(p0, p1, p2), area(p0, p2, p3));
                assert!(a != 0.0 && a.signum() == b.signum(), "quarter {n} flips {fx} {fy}: triangles fold");
                assert_eq!(a.abs() + b.abs(), 2.0 * rect.size.x.abs() * rect.size.y.abs());
            }
        }
        // A free angle draws in local art px under its transform.
        assert!(rect_command(transform(v(0.0, 0.0), Rotation::Free(0.3), false, false, 1.0), dst).is_none());
        let q = quad(dst, false, src);
        assert_eq!(src_corners(q), all);
        for (at, uv) in q {
            assert_eq!(at, local(uv));
        }
    }

    #[test]
    fn a_batch_tiles_each_region_with_two_triangles_and_shares_a_colour_only_when_all_have_it() {
        let src = Rect2::from_components(5.0, 6.0, 2.0, 1.0);
        let q = Quad {
            rect: Rect2::from_components(10.0, 20.0, -4.0, 2.0),
            transpose: true,
            src,
            modulate: Color::WHITE,
            transform: Transform2D::IDENTITY,
            emit: 0,
        };
        let mut b = Batch::new();
        b.push(q);
        b.push(Quad { rect: Rect2::from_components(0.0, 0.0, 2.0, 1.0), transpose: false, ..q });
        assert!(b.uniform);
        let (mut points, mut uvs) = (vec![Vector2::ZERO; 12], vec![Vector2::ZERO; 12]);
        b.vertices(&mut points, &mut uvs);
        for (k, q) in b.quads.iter().enumerate() {
            let corners = quad(q.rect, q.transpose, q.src);
            let (p, uv) = (&points[6 * k..6 * k + 6], &uvs[6 * k..6 * k + 6]);
            // Two triangles sharing the 0-2 diagonal, each corner with its texel (encoded `-1 - u`).
            for (j, i) in [0, 1, 2, 0, 2, 3].into_iter().enumerate() {
                assert_eq!((p[j], v(-1.0, -1.0) - uv[j]), corners[i]);
            }
            assert_eq!(area(p[0], p[1], p[2]).signum(), area(p[3], p[4], p[5]).signum());
        }
        b.push(Quad { modulate: Color::RED, ..q });
        assert!(!b.uniform);
        b.clear();
        b.push(Quad { modulate: Color::RED, ..q });
        assert!(b.uniform, "a cleared batch starts over");
    }

    /// `n` frames of `SRC` at free angles (every third mirrored), art px 2: each region with its play's transform.
    fn free_frames(n: usize) -> Vec<(Transform2D, Rect2, Rect2)> {
        (0..n)
            .flat_map(|i| {
                let at = v(300.0 + 7.3 * i as f32, 200.0 - 3.1 * i as f32);
                let mut p = Placement::frame(at).rotated(Rotation::Free(0.1 + 0.37 * i as f32));
                if i % 3 == 0 {
                    p = p.mirrored();
                }
                let (t, regions) = commands(SRC, whole(8, 5), &p, 2.0).unwrap();
                regions.map(move |(dst, src)| (t, dst, src)).collect::<Vec<_>>()
            })
            .collect()
    }

    fn batch_of(regions: &[(Transform2D, Rect2, Rect2)]) -> Batch {
        let mut b = Batch::new();
        for &(t, dst, src) in regions {
            b.push(Quad::new(t, dst, src, Color::WHITE, 0));
        }
        b
    }

    #[test]
    fn free_angle_regions_of_one_texture_form_one_triangle_array_at_their_rotated_corners() {
        let regions = free_frames(40);
        let b = batch_of(&regions);
        assert_eq!(b.turns, 40);
        assert!(b.arrays(usize::MAX), "one array when the main thread renders");
        assert!(b.arrays(MIN_ARRAY), "one array under a separate render thread");
        let n = 6 * regions.len();
        let (mut points, mut uvs) = (vec![Vector2::ZERO; n], vec![Vector2::ZERO; n]);
        b.vertices(&mut points, &mut uvs);
        for (k, &(t, dst, src)) in regions.iter().enumerate() {
            let p = &points[6 * k..6 * k + 6];
            let texels: Vec<Vector2> = uvs[6 * k..6 * k + 6].iter().map(|&uv| v(-1.0, -1.0) - uv).collect();
            // Each corner is where the play's transform puts the local point that samples the corner's texel.
            for (at, texel) in p.iter().zip(&texels) {
                let local = dst.position + (*texel - src.position) / src.size * dst.size;
                assert!((*at - apply(t, local)).length() < 1e-3, "region {k}: {at} for texel {texel}");
            }
            let mut corners = [0, 1, 2, 5].map(|j| (texels[j].x as i32, texels[j].y as i32));
            corners.sort();
            assert_eq!(corners, [(40, 8), (40, 18), (56, 8), (56, 18)], "region {k}: each source corner once");
            // Triangles 0-1-2 and 0-2-3 share the diagonal and tile the rotated region (2 × 2 art px squared).
            assert_eq!((p[0], p[2]), (p[3], p[4]));
            let (a, c) = (area(p[0], p[1], p[2]), area(p[3], p[4], p[5]));
            assert_eq!(a.signum(), c.signum(), "region {k}: triangles fold");
            assert!((a.abs() + c.abs() - 2.0 * 4.0 * 16.0 * 10.0).abs() < 0.05, "region {k}: area {}", a.abs() + c.abs());
        }
    }

    #[test]
    fn a_run_is_an_array_once_rects_would_cost_a_transform_per_region() {
        // Under a separate render thread: at least 16 rect calls, a free angle's transform counting as one.
        assert!(!batch_of(&free_frames(7)).arrays(MIN_ARRAY));
        assert!(batch_of(&free_frames(8)).arrays(MIN_ARRAY));
        // When the main thread renders: 16 turns, as rects stay cheaper below that.
        assert!(!batch_of(&free_frames(15)).arrays(usize::MAX));
        assert!(batch_of(&free_frames(16)).arrays(usize::MAX));
        // A free-angle strip's regions share one transform; going back to a rect's identity is a turn.
        let strip = Placement::strip(v(0.0, 0.0), v(300.0, 40.0));
        let (t, regions) = commands(SRC, whole(0, 5), &strip, 1.0).unwrap();
        let mut b = Batch::new();
        for (dst, src) in regions {
            b.push(Quad::new(t, dst, src, Color::WHITE, 0));
        }
        assert_eq!((b.quads.len(), b.turns), (19, 1));
        let (dst, src) = (Rect2::from_components(0.0, 0.0, 16.0, 10.0), Rect2::from_components(40.0, 8.0, 16.0, 10.0));
        b.push(Quad::new(transform(v(5.0, 5.0), Rotation::Quarter(1), false, false, 1.0), dst, src, Color::WHITE, 0));
        b.push(Quad::new(transform(v(9.0, 5.0), Rotation::Quarter(0), true, false, 1.0), dst, src, Color::WHITE, 0));
        assert_eq!(b.turns, 2);
        assert!(!b.arrays(usize::MAX));
    }

    /// What the layer shader's vertex stage decodes from a triangle array's UV: the texel and the emit code.
    fn shader_decode(uv: Vector2) -> (Vector2, u8) {
        let u = -1.0 - uv.x;
        let texel = u.floor();
        (v(texel, -1.0 - uv.y), ((u - texel) * 256.0 + 0.5).floor() as u8)
    }

    #[test]
    fn a_plays_emit_scale_reaches_the_shader_in_the_uv_fraction_and_leaves_its_texels_alone() {
        let (dst, src) = (Rect2::from_components(0.0, 0.0, 16.0, 10.0), Rect2::from_components(16300.0, 8.0, 16.0, 10.0));
        let mut b = Batch::new();
        for scale in [None, Some(0.0), Some(3.0), Some(100.0)] {
            b.push(Quad::new(Transform2D::IDENTITY, dst, src, Color::WHITE, emit_code(scale)));
        }
        let (mut points, mut uvs) = (vec![Vector2::ZERO; 24], vec![Vector2::ZERO; 24]);
        b.vertices(&mut points, &mut uvs);
        let decoded: Vec<Option<f32>> = (0..4).map(|k| emit_decode(shader_decode(uvs[6 * k]).1)).collect();
        assert_eq!(decoded[0], None, "no scale of its own: the material's");
        assert_eq!(decoded[1], Some(0.0), "0 is a scale, not the default");
        assert!((decoded[2].unwrap() - 3.0).abs() <= EMIT_SCALE_MAX / 254.0 / 2.0 + 1e-6);
        assert_eq!(decoded[3], Some(EMIT_SCALE_MAX), "clamped to the largest scale");
        for (k, q) in b.quads.iter().enumerate() {
            let corners = quad(q.rect, q.transpose, q.src);
            for (j, i) in [0, 1, 2, 0, 2, 3].into_iter().enumerate() {
                assert_eq!(shader_decode(uvs[6 * k + j]).0, corners[i].1, "region {k}, vertex {j}: the texel survives the code");
            }
        }
    }

    #[test]
    fn a_run_with_a_play_that_has_its_own_emit_scale_is_an_array_whatever_the_thread_model() {
        let (dst, src) = (Rect2::from_components(0.0, 0.0, 16.0, 10.0), Rect2::from_components(40.0, 8.0, 16.0, 10.0));
        let rects = |codes: &[u8]| {
            let mut b = Batch::new();
            codes.iter().for_each(|&c| b.push(Quad::new(Transform2D::IDENTITY, dst, src, Color::WHITE, c)));
            b
        };
        assert!(!rects(&[0, 0, 0]).arrays(usize::MAX), "plays on the default stay rects when the main thread renders");
        assert!(rects(&[0, 5, 0]).arrays(usize::MAX), "a rect carries no emit scale");
        let mut b = rects(&[7]);
        assert!(b.scaled);
        b.clear();
        assert!(!b.scaled, "a cleared run starts over");
    }

    #[test]
    fn emit_codes_keep_zero_as_a_scale_and_round_to_the_nearest_step() {
        assert_eq!(emit_code(None), 0);
        assert_eq!(emit_decode(emit_code(Some(0.0))), Some(0.0));
        assert_eq!(emit_decode(emit_code(Some(-2.0))), Some(0.0));
        assert_eq!(emit_decode(emit_code(Some(1.5))).map(|s| (s * 100.0).round()), Some(151.0));
        assert_eq!(emit_code(Some(f32::MAX)), 255);
        for step in 0..=254u8 {
            let scale = f32::from(step) * EMIT_SCALE_MAX / 254.0;
            assert_eq!(emit_code(Some(scale)), step + 1);
        }
    }

    #[test]
    fn empty_source_or_zero_length_draws_nothing() {
        let empty = Rect { w: 0, ..SRC };
        assert!(commands(empty, whole(0, 0), &Placement::frame(v(0.0, 0.0)), 1.0).is_none());
        let p = Placement::strip(v(1.2, 1.0), v(1.4, 1.0));
        assert!(commands(SRC, whole(0, 0), &p, 1.0).is_none());
    }

    #[test]
    fn validate_checks_mode_quarter_and_free_angle() {
        let frame = Placement::frame(v(0.0, 0.0));
        let strip = Placement::strip(v(0.0, 0.0), v(10.0, 0.0));
        let diagonal = Placement::strip(v(0.0, 0.0), v(10.0, 3.0));
        let both = Placements::FRAME | Placements::STRIP;
        assert_eq!(validate(&frame, Placements::FRAME, false, 1.0), Ok(()));
        assert_eq!(validate(&strip, Placements::FRAME, true, 1.0), Err(PlacementError::Unsupported));
        assert_eq!(validate(&frame, Placements::STRIP, true, 1.0), Err(PlacementError::Unsupported));
        assert_eq!(validate(&strip, Placements::STRIP, false, 1.0), Ok(()));
        assert_eq!(validate(&Placement::strip(v(2.0, 0.0), v(2.0, -9.0)), both, false, 1.0), Ok(()));
        assert_eq!(validate(&diagonal, Placements::STRIP, false, 1.0), Err(PlacementError::FreeAngle));
        assert_eq!(validate(&diagonal, Placements::STRIP, true, 1.0), Ok(()));
        assert_eq!(validate(&frame.rotated(Rotation::Quarter(3)), both, false, 1.0), Ok(()));
        assert_eq!(validate(&frame.rotated(Rotation::Quarter(4)), both, true, 1.0), Err(PlacementError::Unsupported));
        assert_eq!(validate(&frame.rotated(Rotation::Free(0.3)), both, false, 1.0), Err(PlacementError::FreeAngle));
        assert_eq!(validate(&frame.rotated(Rotation::Free(0.3)), both, true, 1.0), Ok(()));
        assert_eq!(validate(&frame.mirrored().modulated(Color::RED), Placements::FRAME, false, 1.0), Ok(()));
    }

    #[test]
    fn a_strip_axis_aligned_after_snapping_is_a_quarter_turn() {
        let nearly = Placement::strip(v(0.2, 0.0), v(10.0, 0.4));
        assert_eq!(validate(&nearly, Placements::STRIP, false, 1.0), Ok(()));
        let coarse = Placement::strip(v(0.0, 0.0), v(10.0, 1.5));
        assert_eq!(validate(&coarse, Placements::STRIP, false, 1.0), Err(PlacementError::FreeAngle));
        assert_eq!(validate(&coarse, Placements::STRIP, false, 4.0), Ok(()), "1.5 snaps to 0 with 4-unit art px");
    }
}
