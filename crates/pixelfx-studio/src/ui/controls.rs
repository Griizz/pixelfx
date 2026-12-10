//! The preview's controls, mirroring the gallery's detail dialog: play, step, again, speed, repeat, view, backdrop,
//! seed, zoom.

use super::app::Studio;
use crate::playback::SPEEDS;
use crate::protocol::Plane;
use crate::state::PreviewState;
use crate::view::backdrops;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::{div, App, Entity, IntoElement, ParentElement as _, Styled as _, Window};

fn row() -> gpui_kit::Div {
    div().flex().flex_row().flex_wrap().items_center().gap_1()
}

fn plane_label(p: Plane) -> &'static str {
    match p {
        Plane::Composite => "layered",
        other => other.name(),
    }
}

fn speed_label(s: f64) -> String {
    format!("{s}x")
}

/// Two rows of buttons: transport and playback on the first, what to look at on the second.
pub fn controls(studio: &Entity<Studio>, st: &PreviewState, scale: f32, zoom: u32) -> impl IntoElement {
    let pb = &st.playback;
    let play = {
        let s = studio.clone();
        Button::new("play").small().primary().label(if pb.playing { "Pause" } else { "Play" }).on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.toggle_play(cx)))
    };
    let step = |id: &'static str, label: &'static str, delta: i64| {
        let s = studio.clone();
        Button::new(id).small().label(label).on_click(move |_, _: &mut Window, cx: &mut App| s.update(cx, |s, cx| s.step(delta, cx)))
    };
    let again = {
        let s = studio.clone();
        Button::new("again").small().label("Again").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.again(cx)))
    };
    let repeat = {
        let s = studio.clone();
        Button::new("repeat").small().selected(pb.repeat).label(if pb.looping() { "Loop" } else { "Repeat" }).tooltip("Play on after the last frame; off stops on it").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.toggle_repeat(cx)))
    };
    let mut speeds = row();
    for sp in SPEEDS {
        let s = studio.clone();
        speeds = speeds.child(Button::new(("speed", (sp * 100.0) as usize)).small().ghost().selected(pb.speed == sp).label(speed_label(sp)).on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.set_speed(sp, cx))));
    }
    let seed = {
        let s = studio.clone();
        Button::new("seed").small().label(format!("Seed {}", st.seed.map_or_else(|| "default".to_string(), |n| n.to_string()))).tooltip("Roll a new seed").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.reroll(cx)))
    };

    let mut views = row();
    for (i, p) in st.planes().into_iter().enumerate() {
        let s = studio.clone();
        views = views.child(Button::new(("view", i)).small().ghost().selected(st.plane == p).label(plane_label(p)).on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.set_plane(p, cx))));
    }
    let mut backs = row();
    for (i, b) in backdrops().into_iter().enumerate() {
        let s = studio.clone();
        backs = backs.child(Button::new(("backdrop", i)).small().ghost().selected(st.backdrop == b).label(b).on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.set_backdrop(b, cx))));
    }
    let zoom_row = {
        let (a, b, c) = (studio.clone(), studio.clone(), studio.clone());
        row()
            .child(Button::new("zoom-out").small().label("-").on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.zoom_by(-1, scale, cx))))
            .child(div().text_sm().w_10().flex().justify_center().child(format!("{zoom}x")))
            .child(Button::new("zoom-in").small().label("+").on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.zoom_by(1, scale, cx))))
            .child(Button::new("zoom-fit").small().selected(st.zoom.is_none()).label("Fit").on_click(move |_, _, cx: &mut App| c.update(cx, |s, cx| s.zoom_fit(cx))))
    };

    div()
        .w_full()
        .p_2()
        .flex()
        .flex_col()
        .gap_1()
        .child(row().gap_3().child(row().child(play).child(step("prev", "-1", -1)).child(step("next", "+1", 1)).child(again).child(repeat)).child(speeds).child(seed))
        .child(row().gap_3().child(views).child(backs).child(zoom_row))
}
