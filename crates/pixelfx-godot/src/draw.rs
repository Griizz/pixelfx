//! Placements and per-layer drawing into a game's target set.
//!
//! A target set is the game's four parent canvas items (Back, Base, Front, Light) with one library child under each.
//! Every tick the children that held something are cleared and each live play records one transform plus its texture
//! regions on the child of each layer it has a resident frame on. Nothing is created or freed per play.
//!
//! The geometry (art-px rounding, rotation, mirror, strip tiling) is plain functions, testable without Godot.

use godot::builtin::{Color, Rect2, Rid, Transform2D, Vector2};
use godot::classes::canvas_item_material::BlendMode;
use godot::classes::rendering_server::CanvasItemTextureFilter;
use godot::classes::{CanvasItemMaterial, RenderingServer};
use godot::obj::{Gd, NewGd, Singleton};
use pixelfx::core::Layer;
use pixelfx::core::fx::Placements;
use pixelfx::core::math::Rect;
use pixelfx_baker::TextureRef;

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
}

impl Placement {
    /// One frame at `pos`: no rotation, no mirror, white.
    pub fn frame(pos: Vector2) -> Placement {
        Placement { pos, rotation: Rotation::Quarter(0), mirror: false, modulate: Color::WHITE, mode: Mode::Frame }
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

/// The game's four parent canvas items and the library's child under each, in `Layer::ALL` order.
pub struct TargetSet {
    pub parents: [Rid; 4],
    pub items: [Rid; 4],
    /// The Light child's additive material, alive as long as the set.
    light: Gd<CanvasItemMaterial>,
    /// Which children hold commands from the last tick.
    drawn: [bool; 4],
}

impl TargetSet {
    /// One child canvas item under each parent; the game's parents are not modified. The children have no z of their
    /// own and filter nearest-neighbour; the Light child blends additively.
    pub fn new(parents: [Rid; 4]) -> TargetSet {
        let mut rs = RenderingServer::singleton();
        let items = parents.map(|parent| {
            let item = rs.canvas_item_create();
            rs.canvas_item_set_parent(item, parent);
            rs.canvas_item_set_default_texture_filter(item, CanvasItemTextureFilter::NEAREST);
            item
        });
        let mut light = CanvasItemMaterial::new_gd();
        light.set_blend_mode(BlendMode::ADD);
        rs.canvas_item_set_material(items[Layer::Light as usize], light.get_rid());
        TargetSet { parents, items, light, drawn: [false; 4] }
    }

    /// Starts a tick: clears each child that holds last tick's commands. A child that was empty stays untouched.
    pub fn begin(&mut self) {
        let mut rs = RenderingServer::singleton();
        for (item, drawn) in self.items.iter().zip(&mut self.drawn) {
            if std::mem::take(drawn) {
                rs.canvas_item_clear(*item);
            }
        }
    }

    /// Records one play's frame on `layer`: `src` is its rect inside `tex` (from the uploader's `region`), placed in
    /// the effect's frame by `source`. Positions round to whole art px of `art_px` canvas units.
    pub fn draw(&mut self, layer: Layer, tex: TextureRef, src: Rect, source: Source, p: &Placement, art_px: f32) {
        let Some((t, regions)) = commands(src, source, p, art_px) else { return };
        let item = self.items[layer as usize];
        let tex = Rid::new(tex.0);
        let mut rs = RenderingServer::singleton();
        rs.canvas_item_add_set_transform(item, t);
        for (dst, from) in regions {
            rs.canvas_item_add_texture_rect_region_ex(item, dst, tex, from).modulate(p.modulate).done();
        }
        self.drawn[layer as usize] = true;
    }

    /// Frees the children, then the material.
    pub fn free(self) {
        let mut rs = RenderingServer::singleton();
        for item in self.items {
            rs.free_rid(item);
        }
        drop(self.light);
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
