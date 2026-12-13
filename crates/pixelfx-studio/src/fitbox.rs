//! The fit box of the preview, without a window: where an effect's canvas lies in a picture for a fit, which edge a
//! drag moves and the fit it gives, how far the drawing passes the box, how much margin the picture needs to show
//! a box that grew, and the `canvas` field's source text.
//!
//! An effect's canvas is `reach.fitted(fit).geometry()` (`pixelfx::core::extent`): each side of the reach times its
//! axis' factor plus `PAD`, rounded outward. The box is that canvas, placed by the effect's origin in the picture.

use crate::knobs::number_text;
use pixelfx::core::extent::{Extent, FIT, PAD};
use pixelfx::core::math::Rect;

/// The largest factor a drag gives: the box stays on the picture's side of sanity.
pub const MAX_FIT: f64 = 16.0;
/// Pixels shown around the box beyond what its growth needs: what the effect draws outside it lands here.
pub const SLACK: usize = 32;

/// A side of the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    pub const ALL: [Edge; 4] = [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom];
    pub fn vertical(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

fn extent(reach: [f64; 4]) -> Extent {
    Extent::new(reach[0], reach[1], reach[2], reach[3])
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The canvas of `fit` in a picture with `margin` px around the canvas of an effect whose origin is `origin` in it:
/// in picture pixels. For the fit the effect is built with this is `(margin, margin, canvas w, canvas h)`.
pub fn box_rect(reach: [f64; 4], fit: [f64; 2], origin: [f64; 2], margin: usize) -> Rect {
    let g = extent(reach).fitted(fit).geometry();
    let m = margin as f64;
    Rect { x: (m + origin[0] - g.origin[0]).round() as i32, y: (m + origin[1] - g.origin[1]).round() as i32, w: g.size[0].round() as i32, h: g.size[1].round() as i32 }
}

/// Whether the author can move `edge`: a side the reach does not extend to (it lies on the other side of the origin)
/// has no factor to scale.
pub fn draggable(reach: [f64; 4], edge: Edge) -> bool {
    side(reach, edge) > 0.0
}

fn side(reach: [f64; 4], edge: Edge) -> f64 {
    match edge {
        Edge::Left => reach[0],
        Edge::Top => reach[1],
        Edge::Right => reach[2],
        Edge::Bottom => reach[3],
    }
}

/// The fit that puts `edge` at `pos` (picture pixels along its axis; `origin` is the effect's origin in the picture):
/// the axis' factor is `(distance from the origin - PAD) / reach`, to 0.01 and within `0..=MAX_FIT`; the other axis
/// keeps its factor. `None` for an edge that cannot be dragged.
pub fn drag_fit(reach: [f64; 4], fit: [f64; 2], origin: [f64; 2], edge: Edge, pos: f64) -> Option<[f64; 2]> {
    let s = side(reach, edge);
    if s <= 0.0 || !pos.is_finite() {
        return None;
    }
    let d = match edge {
        Edge::Left => origin[0] - pos,
        Edge::Right => pos - origin[0],
        Edge::Top => origin[1] - pos,
        Edge::Bottom => pos - origin[1],
    };
    let f = round2((d - PAD) / s).clamp(0.0, MAX_FIT);
    let mut out = fit;
    out[usize::from(!edge.vertical())] = f;
    Some(out)
}

/// How many pixels the drawing (`x`, `y`, `w`, `h`) passes each side of the box: left, top, right, bottom; 0 inside.
pub fn overflow(drawn: [u32; 4], b: Rect) -> [u32; 4] {
    let (x0, y0, x1, y1) = (i64::from(drawn[0]), i64::from(drawn[1]), i64::from(drawn[0]) + i64::from(drawn[2]), i64::from(drawn[1]) + i64::from(drawn[3]));
    let past = |v: i64| v.max(0) as u32;
    [past(i64::from(b.x) - x0), past(i64::from(b.y) - y0), past(x1 - i64::from(b.x + b.w)), past(y1 - i64::from(b.y + b.h))]
}

/// The margin a picture needs to show the box of `fit` beside the box of the fit the effect is built with: the
/// largest growth of a side, rounded up, plus `SLACK`.
pub fn needed_margin(reach: [f64; 4], built: [f64; 2], fit: [f64; 2]) -> usize {
    let (gb, gf) = (extent(reach).fitted(built).geometry(), extent(reach).fitted(fit).geometry());
    let grow = |f: f64, b: f64| (f - b).max(0.0);
    let sides = [
        grow(gf.origin[0], gb.origin[0]),
        grow(gf.origin[1], gb.origin[1]),
        grow(gf.size[0] - gf.origin[0], gb.size[0] - gb.origin[0]),
        grow(gf.size[1] - gf.origin[1], gb.size[1] - gb.origin[1]),
    ];
    sides.into_iter().fold(0.0, f64::max).ceil() as usize + SLACK
}

/// A position in picture pixels as logical pixels, for a picture drawn at `device_zoom` device pixels per picture
/// pixel on a window of `scale`: a whole picture pixel lands on whole device pixels.
pub fn to_logical(v: f64, device_zoom: usize, scale: f32) -> f32 {
    (v * device_zoom as f64) as f32 / scale
}

/// The picture pixel at a logical offset from the picture's corner (fractional).
pub fn from_logical(v: f32, device_zoom: usize, scale: f32) -> f64 {
    f64::from(v) * f64::from(scale) / device_zoom as f64
}

// ---------------------------------------------------------------------------------------------------------
// Source text

/// A `canvas: reach!(..)` field read as text.
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasSrc {
    /// The macro as written, `reach!` or a path to it.
    pub head: String,
    /// The reach expression, as written.
    pub reach: String,
    /// `[width, height]`: `FIT` when the field has none.
    pub fit: [f64; 2],
}

/// The text of a `canvas` field (`reach!(extent)`, `reach!(extent, fit: [1.2, 1.0],)`, any reach expression). `None`
/// for a `fixed!` canvas, any other expression, and a fit that is not an array of two number literals: the editor
/// cannot rewrite those.
pub fn parse_canvas(text: &str) -> Option<CanvasSrc> {
    let text = text.trim();
    let at = text.find('!')?;
    let head = &text[..=at];
    let name = head[..head.len() - 1].rsplit("::").next()?;
    if name != "reach" || !head.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '$' | '!')) {
        return None;
    }
    let rest = text[at + 1..].trim_start();
    let close = match rest.chars().next()? {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => return None,
    };
    let body = rest[1..].strip_suffix(close)?.trim();
    let body = body.strip_suffix(',').unwrap_or(body).trim_end();
    let (reach, fit) = match fit_at(body) {
        Some(i) => (body[..i].trim_end(), Some(&body[i + 1..])),
        None => (body, None),
    };
    if reach.is_empty() {
        return None;
    }
    let fit = match fit {
        None => FIT,
        Some(f) => fit_literal(f.trim_start().strip_prefix("fit")?.trim_start().strip_prefix(':')?)?,
    };
    Some(CanvasSrc { head: head.to_string(), reach: reach.to_string(), fit })
}

/// The byte of the comma, outside any brackets and strings, that comes before a `fit:`.
fn fit_at(body: &str) -> Option<usize> {
    let (mut depth, mut in_str, mut escaped) = (0i32, false, false);
    for (i, c) in body.char_indices() {
        if in_str {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                let after = body[i + 1..].trim_start();
                if after.strip_prefix("fit").is_some_and(|r| r.trim_start().starts_with(':') && !r.trim_start().starts_with("::")) {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// `[1.2, 1]` as `[1.2, 1.0]`: two number literals and nothing else.
fn fit_literal(t: &str) -> Option<[f64; 2]> {
    let inner = t.trim().strip_prefix('[')?.strip_suffix(']')?;
    let num = |s: &str| {
        let s = s.trim();
        let s = s.strip_suffix("f64").unwrap_or(s);
        if !s.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
            return None;
        }
        s.replace('_', "").parse::<f64>().ok().filter(|v| v.is_finite())
    };
    let (a, b) = inner.split_once(',')?;
    Some([num(a)?, num(b)?])
}

/// The field for `fit`: `reach!(<expr>)` at the default fit, else `reach!(<expr>, fit: [w, h])`.
pub fn canvas_text(head: &str, reach: &str, fit: [f64; 2]) -> String {
    if fit == FIT {
        format!("{head}({reach})")
    } else {
        format!("{head}({reach}, fit: [{}, {}])", number_text(fit[0], false), number_text(fit[1], false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a drawing 40 left, 30 up, 50 right and 20 down of the origin
    const REACH: [f64; 4] = [40.0, 30.0, 50.0, 20.0];

    fn built_box(reach: [f64; 4], fit: [f64; 2]) -> (Rect, [f64; 2]) {
        let g = extent(reach).fitted(fit).geometry();
        (box_rect(reach, fit, g.origin, 0), g.origin)
    }

    #[test]
    fn the_box_of_the_built_fit_is_exactly_the_canvas_inside_the_margin() {
        for fit in [[1.0, 1.0], [1.2, 0.85], [0.5, 2.0]] {
            let g = extent(REACH).fitted(fit).geometry();
            for margin in [0usize, 40] {
                let r = box_rect(REACH, fit, g.origin, margin);
                assert_eq!((r.x, r.y, r.w, r.h), (margin as i32, margin as i32, g.size[0] as i32, g.size[1] as i32), "fit {fit:?} margin {margin}");
            }
        }
    }

    #[test]
    fn a_larger_fit_grows_the_box_around_the_origin_without_moving_it() {
        // the canvas the effect is built with has its origin at (48, 38) in a 106 x 66 px box
        let g = extent(REACH).fitted([1.0, 1.0]).geometry();
        assert_eq!((g.origin, g.size), ([48.0, 38.0], [106.0, 66.0]));
        let r = box_rect(REACH, [1.5, 1.0], g.origin, 40);
        // left 40 * 1.5 + 8 = 68 and right 83 px from the origin, which stays at (40 + 48, 40 + 38) in the picture
        assert_eq!((r.x, r.y, r.w, r.h), (40 + 48 - 68, 40, 68 + 83, 66));
    }

    #[test]
    fn a_side_that_does_not_reach_the_origin_stays_at_the_origin_and_cannot_be_dragged() {
        // everything lies right of the origin: the left side is 0 (the canvas always holds its origin)
        let reach = [-10.0, 30.0, 50.0, 20.0];
        let (r, origin) = built_box(reach, [1.0, 1.0]);
        assert_eq!((r.x as f64, r.w), (0.0, 58));
        assert_eq!(origin[0], 0.0);
        assert!(!draggable(reach, Edge::Left) && draggable(reach, Edge::Right));
        assert_eq!(drag_fit(reach, [1.0, 1.0], origin, Edge::Left, -20.0), None);
        // the other edges still work
        assert_eq!(drag_fit(reach, [1.0, 1.0], origin, Edge::Right, 108.0), Some([2.0, 1.0]));
        // a zero reach cannot be scaled either
        assert!(!draggable([0.0, 0.0, 5.0, 0.0], Edge::Top));
    }

    #[test]
    fn dragging_an_edge_gives_the_factor_that_puts_it_there_and_leaves_the_other_axis_alone() {
        let origin = [100.0, 80.0];
        // right edge 108 px from the origin: (108 - 8) / 50 = 2
        assert_eq!(drag_fit(REACH, [1.0, 1.3], origin, Edge::Right, 208.0), Some([2.0, 1.3]));
        // left edge: 40 * 1.2 + 8 = 56 px away
        assert_eq!(drag_fit(REACH, [1.0, 1.3], origin, Edge::Left, 44.0), Some([1.2, 1.3]));
        // vertical edges move the vertical factor: bottom 48 px below = (48 - 8) / 20 = 2
        assert_eq!(drag_fit(REACH, [1.7, 1.0], origin, Edge::Bottom, 128.0), Some([1.7, 2.0]));
        assert_eq!(drag_fit(REACH, [1.7, 1.0], origin, Edge::Top, 80.0 - 8.0 - 30.0 * 0.85), Some([1.7, 0.85]));
        // rounded to 0.01
        assert_eq!(drag_fit(REACH, [1.0, 1.0], origin, Edge::Right, 100.0 + 8.0 + 50.0 * 1.234), Some([1.23, 1.0]));
    }

    #[test]
    fn a_drag_past_what_pad_allows_clamps_at_0_and_one_past_the_top_at_16() {
        let origin = [100.0, 80.0];
        // inside the padding, and across the origin
        assert_eq!(drag_fit(REACH, [1.0, 1.0], origin, Edge::Right, 103.0), Some([0.0, 1.0]));
        assert_eq!(drag_fit(REACH, [1.0, 1.0], origin, Edge::Right, 10.0), Some([0.0, 1.0]));
        assert_eq!(drag_fit(REACH, [1.0, 1.0], origin, Edge::Right, 5000.0), Some([MAX_FIT, 1.0]));
        assert_eq!(drag_fit(REACH, [1.0, 1.0], origin, Edge::Bottom, f64::NAN), None);
    }

    #[test]
    fn a_dragged_fit_puts_the_edge_where_it_was_dragged_to() {
        let (_, origin) = built_box(REACH, [1.0, 1.0]);
        for target in [30.0, 70.0, 130.0] {
            let fit = drag_fit(REACH, [1.0, 1.0], origin, Edge::Right, origin[0] + target).unwrap();
            let moved = box_rect(REACH, fit, origin, 0);
            assert_eq!(f64::from(moved.x + moved.w) - origin[0], target, "fit {fit:?}");
        }
    }

    #[test]
    fn the_overflow_is_how_far_the_drawing_passes_each_side_of_the_box() {
        let b = Rect { x: 10, y: 10, w: 20, h: 20 };
        assert_eq!(overflow([12, 12, 5, 5], b), [0, 0, 0, 0]);
        assert_eq!(overflow([10, 10, 20, 20], b), [0, 0, 0, 0], "touching is inside");
        assert_eq!(overflow([4, 7, 30, 10], b), [6, 3, 4, 0]);
        assert_eq!(overflow([12, 12, 25, 22], b), [0, 0, 7, 4]);
        assert_eq!(overflow([0, 0, 100, 100], b), [10, 10, 70, 70]);
    }

    #[test]
    fn the_margin_needed_is_the_largest_growth_of_a_side_plus_slack() {
        // nothing grew, or the box shrank: the slack alone
        assert_eq!(needed_margin(REACH, [1.0, 1.0], [1.0, 1.0]), SLACK);
        assert_eq!(needed_margin(REACH, [1.0, 1.0], [0.5, 0.5]), SLACK);
        // right side 50 * 1.0 + 8 = 58 -> 50 * 2 + 8 = 108: 50 px more; the left grew 40
        assert_eq!(needed_margin(REACH, [1.0, 1.0], [2.0, 1.0]), 50 + SLACK);
        // against a built fit other than 1.0
        assert_eq!(needed_margin(REACH, [1.5, 1.0], [2.0, 1.0]), 25 + SLACK);
        // a side that rounds up: 18.5 -> 19 px becomes 23.75 -> 24 px
        assert_eq!(needed_margin([10.5, 0.0, 0.0, 0.0], [1.0, 1.0], [1.5, 1.0]), 5 + SLACK);
        // sides with no reach still hold the pad and do not grow
        assert_eq!(needed_margin([-4.0, 0.0, 30.0, 0.0], [1.0, 1.0], [3.0, 1.0]), 60 + SLACK);
    }

    #[test]
    fn logical_and_picture_pixels_map_onto_whole_device_pixels() {
        // 5 device pixels per picture pixel on a window of scale 2.5
        let dz = 5;
        assert_eq!(to_logical(7.0, dz, 2.5), 14.0);
        assert_eq!(from_logical(to_logical(7.0, dz, 2.5), dz, 2.5), 7.0);
        assert_eq!(from_logical(1.0, 4, 2.0), 0.5);
    }

    #[test]
    fn a_canvas_field_is_read_as_a_reach_expression_and_a_fit() {
        let p = |t: &str| parse_canvas(t).map(|s| (s.reach, s.fit));
        assert_eq!(p("reach!(extent)"), Some(("extent".into(), [1.0, 1.0])));
        assert_eq!(p("reach!(extent, fit: [1.2, 1.0])"), Some(("extent".into(), [1.2, 1.0])));
        assert_eq!(p("reach!(extent, fit: [1.0, 1.0],)"), Some(("extent".into(), [1.0, 1.0])));
        assert_eq!(p("reach!(extent,)"), Some(("extent".into(), [1.0, 1.0])));
        assert_eq!(p("reach!(\n    extent,\n    fit: [0.85, 2],\n)"), Some(("extent".into(), [0.85, 2.0])));
        assert_eq!(p("pixelfx::reach!(super::extent, fit: [1_0.5f64, 1.0])"), Some(("super::extent".into(), [10.5, 1.0])));
        // any reach expression: a closure with commas of its own, a call, a path
        assert_eq!(p("reach!(|o: &Opts| Extent::new(1.0, 2.0, o.num(\"r\"), 4.0), fit: [1.1, 1.3])"), Some(("|o: &Opts| Extent::new(1.0, 2.0, o.num(\"r\"), 4.0)".into(), [1.1, 1.3])));
        assert_eq!(p("reach!(|a, b| a + b,)"), Some(("|a, b| a + b".into(), [1.0, 1.0])));
        assert_eq!(p("reach!(crate::fx::lib_::reach)"), Some(("crate::fx::lib_::reach".into(), [1.0, 1.0])));
        assert_eq!(p("reach!(f(\"fit: [3.0, 3.0]\"))"), Some(("f(\"fit: [3.0, 3.0]\")".into(), [1.0, 1.0])));
    }

    #[test]
    fn a_canvas_the_editor_cannot_rewrite_is_not_read() {
        assert_eq!(parse_canvas("fixed!(size: [320.0, 180.0], origin: [160.0, 170.0])"), None);
        assert_eq!(parse_canvas("CanvasSpec::Reach(extent, FIT)"), None);
        assert_eq!(parse_canvas("preach!(extent)"), None);
        assert_eq!(parse_canvas("reach!()"), None);
        assert_eq!(parse_canvas("reach!(extent, fit: FIT2)"), None);
        assert_eq!(parse_canvas("reach!(extent, fit: [W, 1.0])"), None);
        assert_eq!(parse_canvas("reach!(extent, fit: [1.0])"), None);
        assert_eq!(parse_canvas("reach!(extent, fit: [1.0, 1.0, 1.0])"), None);
        assert_eq!(parse_canvas("reach!(extent, fit: [1.0, 1.0]) + 1"), None);
    }

    #[test]
    fn the_field_is_written_short_at_the_default_fit_and_with_the_fit_otherwise() {
        assert_eq!(canvas_text("reach!", "extent", [1.0, 1.0]), "reach!(extent)");
        assert_eq!(canvas_text("reach!", "extent", [1.2, 1.0]), "reach!(extent, fit: [1.2, 1.0])");
        assert_eq!(canvas_text("reach!", "extent", [0.85, 16.0]), "reach!(extent, fit: [0.85, 16.0])");
        assert_eq!(canvas_text("pixelfx::reach!", "e", [0.0, 1.5]), "pixelfx::reach!(e, fit: [0.0, 1.5])");
    }

    #[test]
    fn writing_and_reading_agree_and_the_reach_expression_keeps_its_bytes() {
        let reach = "|o: &Opts| {\n        let r = o.num(\"r\");\n        Extent::new(r, 2.0, r, 4.0)\n    }";
        for fit in [[1.0, 1.0], [1.2, 1.0], [0.85, 3.0], [16.0, 0.0], [1.01, 0.99]] {
            let text = canvas_text("reach!", reach, fit);
            let back = parse_canvas(&text).expect("reads back");
            assert_eq!((back.reach.as_str(), back.fit, back.head.as_str()), (reach, fit, "reach!"), "{text}");
        }
    }
}
