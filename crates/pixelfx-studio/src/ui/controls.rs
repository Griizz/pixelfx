//! The preview toolbar: one bar of labelled groups, each wrapping as a whole. Transport (play from the start, step,
//! play/pause, loop), Speed, Layer, Background (dropdowns over the state, so what they show cannot drift from it), Seed,
//! Zoom and Canvas box. Under it the fit readout of the canvas box. The groups are set apart by spacing rather than
//! dividers: a divider at the end of a wrapped line would dangle.

use super::app::Studio;
use crate::playback::SPEEDS;
use crate::protocol::Plane;
use crate::state::PreviewState;
use crate::view::backdrops;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _};
use gpui_kit::{div, px, AnyElement, App, Entity, IntoElement, ParentElement as _, Styled as _, Window};
use std::rc::Rc;

fn row() -> gpui_kit::Div {
    div().flex().flex_row().flex_wrap().items_center().gap_1()
}

/// A control with its label to the left, on one line; the unit that wraps.
fn group(label: Option<&'static str>, cx: &App) -> gpui_kit::Div {
    let g = div().flex().flex_none().flex_row().items_center().gap_1p5();
    match label {
        Some(l) => g.child(div().text_xs().text_color(cx.theme().colors.muted_foreground).child(l)),
        None => g,
    }
}

/// The view's name for a person: the composite is every layer together.
fn plane_label(p: Plane) -> String {
    match p {
        Plane::Composite => "All layers".to_string(),
        Plane::EmitBack | Plane::EmitBase | Plane::EmitFront => format!("Emission ({})", other_layer(p)),
        other => capital(other.name()),
    }
}

fn other_layer(p: Plane) -> &'static str {
    p.layer_name().unwrap_or_default()
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn speed_label(s: f64) -> String {
    format!("{s}x")
}

/// A button showing `current` that opens a menu of `items` (label, value) with the current one checked; choosing one
/// calls `pick`. Stateless: the label is whatever the caller reads from the state this frame.
fn dropdown<T: PartialEq + Clone + 'static>(id: &'static str, current: &T, shown: String, items: Vec<(String, T)>, min_w: f32, disabled: bool, pick: impl Fn(T, &mut App) + 'static) -> AnyElement {
    let pick = Rc::new(pick);
    let current = current.clone();
    let button = Button::new(id).small().outline().min_w(px(min_w)).label(shown).dropdown_caret(true).disabled(disabled);
    button
        .dropdown_menu(move |menu, _, _| {
            items.iter().fold(menu, |menu, (label, value)| {
                let (pick, value) = (pick.clone(), value.clone());
                menu.item(PopupMenuItem::new(label.clone()).checked(value == current).on_click(move |_, _: &mut Window, cx: &mut App| pick(value.clone(), cx)))
            })
        })
        .into_any_element()
}

/// The toolbar, then the fit readout row when the canvas box is on.
pub fn controls(studio: &Entity<Studio>, st: &PreviewState, scale: f32, zoom: u32, cx: &App) -> impl IntoElement {
    let pb = &st.playback;
    let ready = st.ready.is_some();
    let again = {
        let s = studio.clone();
        Button::new("again").small().icon(IconName::Undo2).disabled(!ready).tooltip("Play from the start").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.again(cx)))
    };
    let step = |id: &'static str, icon: IconName, tip: &'static str, delta: i64| {
        let s = studio.clone();
        Button::new(id).small().icon(icon).disabled(!ready).tooltip(tip).on_click(move |_, _: &mut Window, cx: &mut App| s.update(cx, |s, cx| s.step(delta, cx)))
    };
    let play = {
        let s = studio.clone();
        Button::new("play").small().primary().icon(if pb.playing { IconName::Pause } else { IconName::Play }).disabled(!ready).tooltip(if pb.playing { "Pause" } else { "Play" }).on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.toggle_play(cx)))
    };
    let repeat = {
        let s = studio.clone();
        let tip = if pb.looping() { "Loop" } else { "Repeat: play on after the last frame; off stops on it" };
        Button::new("repeat").small().selected(pb.repeat).label(if pb.looping() { "Loop" } else { "Repeat" }).tooltip(tip).on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.toggle_repeat(cx)))
    };
    let transport = group(None, cx).child(again).child(step("prev", IconName::ChevronLeft, "Previous frame", -1)).child(play).child(step("next", IconName::ChevronRight, "Next frame", 1)).child(repeat);

    let speed = {
        let s = studio.clone();
        let items = SPEEDS.iter().map(|&sp| (speed_label(sp), sp)).collect();
        group(Some("Speed"), cx).child(dropdown("speed", &pb.speed, speed_label(pb.speed), items, 72., false, move |sp, cx| s.update(cx, |s, cx| s.set_speed(sp, cx))))
    };
    let layer = {
        let s = studio.clone();
        let planes = st.planes();
        let only = planes.len() < 2;
        let items = planes.into_iter().map(|p| (plane_label(p), p)).collect();
        group(Some("Layer"), cx).child(dropdown("layer", &st.plane, plane_label(st.plane), items, 112., only, move |p, cx| s.update(cx, |s, cx| s.set_plane(p, cx))))
    };
    let background = {
        let s = studio.clone();
        let items = backdrops().into_iter().map(|b| (capital(b), b.to_string())).collect();
        group(Some("Background"), cx).child(dropdown("backdrop", &st.backdrop, capital(&st.backdrop), items, 96., false, move |b: String, cx| s.update(cx, |s, cx| s.set_backdrop(&b, cx))))
    };
    let seed = {
        let (a, b) = (studio.clone(), studio.clone());
        let mut g = group(Some("Seed"), cx).child(div().text_sm().w(px(52.)).child(st.seed.map_or_else(|| "default".to_string(), |n| n.to_string()))).child(Button::new("seed-roll").small().icon(IconName::RefreshCw).tooltip("Roll a new seed").on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.reroll(cx))));
        if st.seed.is_some() {
            g = g.child(Button::new("seed-default").small().icon(IconName::Close).tooltip("Back to the default seed").on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.default_seed(cx))));
        }
        g
    };
    let zoom_group = {
        let (a, b, c) = (studio.clone(), studio.clone(), studio.clone());
        group(Some("Zoom"), cx)
            .child(Button::new("zoom-out").small().icon(IconName::Minus).tooltip("Zoom out").on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.zoom_by(-1, scale, cx))))
            .child(div().text_sm().w_10().flex().justify_center().child(format!("{zoom}x")))
            .child(Button::new("zoom-in").small().icon(IconName::Plus).tooltip("Zoom in").on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.zoom_by(1, scale, cx))))
            .child(Button::new("zoom-fit").small().selected(st.zoom.is_none()).label("Fit").tooltip("Fit the picture to the panel").on_click(move |_, _, cx: &mut App| c.update(cx, |s, cx| s.zoom_fit(cx))))
    };
    let fit_box = {
        let s = studio.clone();
        let on = st.fit_box;
        group(None, cx).child(Button::new("fit-box").small().selected(on).disabled(!on && !st.box_available()).label("Canvas box").tooltip("Show the effect's canvas over the picture and what is drawn outside it; drag its edges to change the fit").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.set_fit_box(!on, cx))))
    };

    // the fit being edited: its factors and size, what this look draws past it, and the way back
    let mut fit_row = None;
    if let Some(v) = st.fit_view() {
        let c = &cx.theme().colors;
        let mut r = row().gap_3().text_xs().child(div().text_color(c.muted_foreground).child(v.readout()));
        if let Some(t) = v.overflow_text() {
            r = r.child(div().text_color(c.warning).child(t));
        }
        if v.changed && v.editable {
            let s = studio.clone();
            r = r.child(Button::new("fit-reset").small().label("Reset fit").tooltip("Back to the fit in the file").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.reset_fit(cx))));
        }
        fit_row = Some(r);
    }

    div()
        .flex_none()
        .w_full()
        .p_2()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().flex().flex_row().flex_wrap().items_center().gap_x_5().gap_y_1().child(transport).child(speed).child(layer).child(background).child(seed).child(zoom_group).child(fit_box))
        .children(fit_row)
}
