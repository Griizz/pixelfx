//! The fit box over the picture: the canvas outline for the fit being edited (and for the built one while they
//! differ), the area outside it dimmed, and a handle on every edge the author can drag. Positions are the state's
//! picture pixels (`FitView`) scaled the way the picture is, so they land on whole device pixels; a drag turns the
//! pointer back into picture pixels and hands it to `Studio::drag_fit_edge`.

use super::app::{Pic, Studio};
use crate::fitbox::{from_logical, to_logical, Edge};
use crate::state::FitView;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{div, hsla, px, App, AppContext as _, Context, DragMoveEvent, Div, Empty, Entity, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window};

/// What a drag of an edge carries.
#[derive(Clone)]
struct DragFitEdge(Edge);

impl Render for DragFitEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Logical pixels a handle is thick: the strip that takes the pointer along an edge.
const HIT: f32 = 6.0;

fn bar(x: f32, y: f32, w: f32, h: f32, color: Hsla) -> Div {
    div().absolute().left(px(x)).top(px(y)).w(px(w.max(0.0))).h(px(h.max(0.0))).bg(color)
}

/// A one device pixel outline of the box `x0, y0, x1, y1`.
fn outline((x0, y0, x1, y1): (f32, f32, f32, f32), t: f32, color: Hsla) -> [Div; 4] {
    [bar(x0, y0, x1 - x0, t, color), bar(x0, y1 - t, x1 - x0, t, color), bar(x0, y0, t, y1 - y0, color), bar(x1 - t, y0, t, y1 - y0, color)]
}

/// The overlay for a picture of `pic`'s size: the same bounds as the picture, drawn over it.
pub fn fit_overlay(studio: &Entity<Studio>, v: &FitView, pic: &Pic, cx: &App) -> impl IntoElement {
    let (dz, scale) = (pic.device_zoom, pic.scale);
    let l = |p: f64| to_logical(p, dz, scale);
    let (w, h) = (pic.width, pic.height);
    let t = 1.0 / scale;
    let c = &cx.theme().colors;
    let r = (l(f64::from(v.rect.x)), l(f64::from(v.rect.y)), l(f64::from(v.rect.x + v.rect.w)), l(f64::from(v.rect.y + v.rect.h)));
    let shade = hsla(0.0, 0.0, 0.0, 0.5);
    // the picture outside the box, in four bands that meet at its corners
    let (cx0, cy0, cx1, cy1) = (r.0.clamp(0.0, w), r.1.clamp(0.0, h), r.2.clamp(0.0, w), r.3.clamp(0.0, h));

    let mut root = div()
        .id("fit-overlay")
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .w(px(w))
        .h(px(h))
        .child(bar(0.0, 0.0, w, cy0, shade))
        .child(bar(0.0, cy1, w, h - cy1, shade))
        .child(bar(0.0, cy0, cx0, cy1 - cy0, shade))
        .child(bar(cx1, cy0, w - cx1, cy1 - cy0, shade));
    if v.changed {
        let b = (l(f64::from(v.built.x)), l(f64::from(v.built.y)), l(f64::from(v.built.x + v.built.w)), l(f64::from(v.built.y + v.built.h)));
        root = root.children(outline(b, t, c.muted_foreground));
    }
    root = root.children(outline(r, t, c.primary));

    for (i, edge) in v.handles().into_iter().enumerate() {
        let strip = match edge {
            Edge::Left => div().left(px(r.0 - HIT / 2.0)).top(px(r.1)).w(px(HIT)).h(px(r.3 - r.1)).cursor_col_resize(),
            Edge::Right => div().left(px(r.2 - HIT / 2.0)).top(px(r.1)).w(px(HIT)).h(px(r.3 - r.1)).cursor_col_resize(),
            Edge::Top => div().left(px(r.0)).top(px(r.1 - HIT / 2.0)).w(px(r.2 - r.0)).h(px(HIT)).cursor_row_resize(),
            Edge::Bottom => div().left(px(r.0)).top(px(r.3 - HIT / 2.0)).w(px(r.2 - r.0)).h(px(HIT)).cursor_row_resize(),
        };
        root = root.child(
            strip
                .id(("fit-edge", i))
                .absolute()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_drag(DragFitEdge(edge), |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                }),
        );
    }

    let (moved, released) = (studio.clone(), studio.clone());
    root.on_drag_move(move |ev: &DragMoveEvent<DragFitEdge>, _, cx: &mut App| {
        let edge = ev.drag(cx).0;
        let rel = ev.event.position - ev.bounds.origin;
        let along = from_logical(f32::from(if edge.vertical() { rel.x } else { rel.y }), dz, scale);
        moved.update(cx, |s, cx| s.drag_fit_edge(edge, along, cx));
    })
    .capture_any_mouse_up(move |_, _, cx: &mut App| released.update(cx, |s, cx| s.fit_released(cx)))
}
