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

/// Whether `p` is drawable for an effect declaring `placements` and `free_angle`.
pub fn validate(p: &Placement, placements: Placements, free_angle: bool) -> Result<(), PlacementError> {
    let (needs, axis) = match p.mode {
        Mode::Frame => (Placements::FRAME, true),
        Mode::Strip { to } => (Placements::STRIP, to.x == p.pos.x || to.y == p.pos.y),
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

/// `(x offset, width)` of the regions tiling `len` art px with frames `w` wide: `⌈len / w⌉` of them, end to end, the
/// last cropped to the remainder.
pub(crate) fn strip_tiles(len: u32, w: u32) -> impl Iterator<Item = (u32, u32)> {
    let n = if w == 0 { 0 } else { len.div_ceil(w) };
    (0..n).map(move |i| (i * w, w.min(len - i * w)))
}

/// The local destination and the source rect of each region of one play, in art px.
pub(crate) fn regions(src: Rect, x0: f32, y0: f32, len: u32) -> impl Iterator<Item = (Rect2, Rect2)> {
    let w = u32::try_from(src.w).unwrap_or(0);
    let h = src.h.max(0) as f32;
    strip_tiles(len, w).map(move |(x, tw)| {
        let dst = Rect2::from_components(x0 + x as f32, y0, tw as f32, h);
        let from = Rect2::from_components(src.x as f32, src.y as f32, tw as f32, h);
        (dst, from)
    })
}

/// The transform and regions one play records: `pivot_offset` is the effect origin inside `src`, in art px.
/// `None` when nothing is drawn (an empty source or a zero-length strip).
pub(crate) fn commands(
    src: Rect,
    pivot_offset: Vector2,
    p: &Placement,
    art_px: f32,
) -> Option<(Transform2D, impl Iterator<Item = (Rect2, Rect2)>)> {
    if src.w <= 0 || src.h <= 0 {
        return None;
    }
    let pos = snap(p.pos, art_px);
    let (t, x0, len) = match p.mode {
        Mode::Frame => (transform(pos, p.rotation, p.mirror, false, art_px), -pivot_offset.x, src.w as u32),
        Mode::Strip { to } => {
            let (rotation, len) = line(pos, snap(to, art_px), art_px)?;
            (transform(pos, rotation, false, p.mirror, art_px), 0.0, len)
        }
    };
    Some((t, regions(src, x0, -pivot_offset.y, len)))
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

    /// Records one play's frame on `layer`: `src` is its rect inside `tex` (from the uploader's `region`), and
    /// `pivot_offset` the effect origin inside `src` in art px. Positions round to whole art px of `art_px` canvas
    /// units.
    pub fn draw(
        &mut self,
        layer: Layer,
        tex: TextureRef,
        src: Rect,
        pivot_offset: Vector2,
        p: &Placement,
        art_px: f32,
    ) {
        let Some((t, regions)) = commands(src, pivot_offset, p, art_px) else { return };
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
        assert_eq!(strip_tiles(40, 16).collect::<Vec<_>>(), [(0, 16), (16, 16), (32, 8)]);
        assert_eq!(strip_tiles(32, 16).collect::<Vec<_>>(), [(0, 16), (16, 16)]);
        assert_eq!(strip_tiles(5, 16).collect::<Vec<_>>(), [(0, 5)]);
        assert_eq!(strip_tiles(0, 16).count(), 0);
        assert_eq!(strip_tiles(10, 0).count(), 0);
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
        let (t, regions) = commands(SRC, v(8.0, 5.0), &p, 1.0).unwrap();
        assert_eq!(t.origin, v(10.0, 21.0));
        let regions: Vec<_> = regions.collect();
        assert_eq!(regions, [(Rect2::from_components(-8.0, -5.0, 16.0, 10.0), Rect2::from_components(40.0, 8.0, 16.0, 10.0))]);
        // The effect origin lands on the snapped position.
        assert_eq!(apply(t, regions[0].0.position + v(8.0, 5.0)), v(10.0, 21.0));
    }

    #[test]
    fn horizontal_strip_crops_the_last_region_and_never_stretches() {
        let p = Placement::strip(v(0.0, 0.0), v(40.0, 0.0));
        let (t, regions) = commands(SRC, v(8.0, 5.0), &p, 1.0).unwrap();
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
    fn vertical_strip_runs_down_its_line() {
        let p = Placement::strip(v(5.0, 5.0), v(5.0, 37.0));
        let (t, regions) = commands(SRC, v(8.0, 5.0), &p, 2.0).unwrap();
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
        let (t, regions) = commands(SRC, v(0.0, 5.0), &p, 1.0).unwrap();
        let regions: Vec<_> = regions.collect();
        assert_eq!(regions.iter().map(|(d, _)| d.size.x).collect::<Vec<_>>(), [16.0, 16.0, 16.0, 2.0]);
        let (dst, _) = regions[3];
        assert!(close(apply(t, v(dst.position.x + dst.size.x, 0.0)), v(30.0, 40.0)));
    }

    #[test]
    fn mirrored_strip_flips_across_its_line() {
        let p = Placement::strip(v(0.0, 0.0), v(32.0, 0.0)).mirrored();
        let (t, _) = commands(SRC, v(0.0, 5.0), &p, 1.0).unwrap();
        assert_eq!(apply(t, v(32.0, 0.0)), v(32.0, 0.0));
        assert_eq!(apply(t, v(0.0, 3.0)), v(0.0, -3.0));
    }

    #[test]
    fn empty_source_or_zero_length_draws_nothing() {
        let empty = Rect { w: 0, ..SRC };
        assert!(commands(empty, v(0.0, 0.0), &Placement::frame(v(0.0, 0.0)), 1.0).is_none());
        let p = Placement::strip(v(1.2, 1.0), v(1.4, 1.0));
        assert!(commands(SRC, v(0.0, 0.0), &p, 1.0).is_none());
    }

    #[test]
    fn validate_checks_mode_quarter_and_free_angle() {
        let frame = Placement::frame(v(0.0, 0.0));
        let strip = Placement::strip(v(0.0, 0.0), v(10.0, 0.0));
        let diagonal = Placement::strip(v(0.0, 0.0), v(10.0, 3.0));
        let both = Placements::FRAME | Placements::STRIP;
        assert_eq!(validate(&frame, Placements::FRAME, false), Ok(()));
        assert_eq!(validate(&strip, Placements::FRAME, true), Err(PlacementError::Unsupported));
        assert_eq!(validate(&frame, Placements::STRIP, true), Err(PlacementError::Unsupported));
        assert_eq!(validate(&strip, Placements::STRIP, false), Ok(()));
        assert_eq!(validate(&Placement::strip(v(2.0, 0.0), v(2.0, -9.0)), both, false), Ok(()));
        assert_eq!(validate(&diagonal, Placements::STRIP, false), Err(PlacementError::FreeAngle));
        assert_eq!(validate(&diagonal, Placements::STRIP, true), Ok(()));
        assert_eq!(validate(&frame.rotated(Rotation::Quarter(3)), both, false), Ok(()));
        assert_eq!(validate(&frame.rotated(Rotation::Quarter(4)), both, true), Err(PlacementError::Unsupported));
        assert_eq!(validate(&frame.rotated(Rotation::Free(0.3)), both, false), Err(PlacementError::FreeAngle));
        assert_eq!(validate(&frame.rotated(Rotation::Free(0.3)), both, true), Ok(()));
        assert_eq!(validate(&frame.mirrored().modulated(Color::RED), Placements::FRAME, false), Ok(()));
    }
}
