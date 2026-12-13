//! The widgets the Effect panel's controls build on: a number as a slider with a box to type in, and a colour. Each
//! keeps its own state entity and reports through the panel that made it.

use super::app::Studio;
use crate::knobs::Range;
use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _};
use gpui_kit::{div, Focusable as _, px, App, AppContext as _, Context, Entity, Hsla, IntoElement, ParentElement as _, Rgba, Styled as _, Subscription, Window};
use std::rc::Rc;

pub fn hsla_of(rgba: [u8; 4]) -> Hsla {
    Rgba { r: f32::from(rgba[0]) / 255.0, g: f32::from(rgba[1]) / 255.0, b: f32::from(rgba[2]) / 255.0, a: f32::from(rgba[3]) / 255.0 }.into()
}

pub fn rgba_of(c: Hsla) -> [u8; 4] {
    let c: Rgba = c.into();
    let b = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    [b(c.r), b(c.g), b(c.b), b(c.a)]
}

pub struct NumberKnob {
    slider: Entity<SliderState>,
    input: Entity<InputState>,
    range: Range,
    decimals: usize,
}

impl NumberKnob {
    pub fn new<T: 'static>(range: Range, decimals: usize, value: f64, window: &mut Window, cx: &mut Context<T>, subs: &mut Vec<Subscription>, on: impl Fn(&mut T, f64, &mut Context<T>) + 'static) -> NumberKnob {
        let on = Rc::new(on);
        let range = range.including(value);
        let slider = cx.new(|_| SliderState::new().min(range.min as f32).max(range.max as f32).step(range.step as f32).default_value(value as f32));
        let text = format!("{value:.decimals$}");
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        subs.push(cx.subscribe(&slider, {
            let on = on.clone();
            move |this: &mut T, _, ev: &SliderEvent, cx| {
                if let SliderEvent::Change(v) = ev {
                    on(this, f64::from(v.start()), cx);
                }
            }
        }));
        subs.push(cx.subscribe_in(&input, window, move |this: &mut T, st, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                if let Ok(v) = st.read(cx).value().trim().parse::<f64>() {
                    on(this, v, cx);
                }
            }
        }));
        NumberKnob { slider, input, range, decimals }
    }

    /// Show `value`, which changed from outside (a revert, a reload, the file's own value after a write).
    pub fn sync(&mut self, value: f64, window: &mut Window, cx: &mut App) {
        let v = value as f32;
        if (self.slider.read(cx).value().start() - v).abs() > self.range.step as f32 / 2.0 {
            if value > self.range.max || value < self.range.min {
                self.range = self.range.including(value);
                let r = self.range;
                self.slider.update(cx, |s, cx| {
                    s.set_max(r.max as f32, window, cx);
                    s.set_min(r.min as f32, window, cx);
                });
            }
            self.slider.update(cx, |s, cx| s.set_value(v, window, cx));
        }
        if !self.input.read(cx).focus_handle(cx).is_focused(window) {
            let text = format!("{value:.0$}", self.decimals);
            if self.input.read(cx).value().as_ref() != text {
                self.input.update(cx, |i, cx| i.set_value(text, window, cx));
            }
        }
    }

    pub fn element(&self) -> impl IntoElement {
        div().flex().flex_row().items_center().gap_2().child(div().flex_1().child(Slider::new(&self.slider))).child(div().w(px(70.)).flex_none().child(Input::new(&self.input).small()))
    }
}

pub struct ColorKnob {
    state: Entity<ColorPickerState>,
}

impl ColorKnob {
    pub fn new<T: 'static>(rgba: [u8; 4], window: &mut Window, cx: &mut Context<T>, subs: &mut Vec<Subscription>, on: impl Fn(&mut T, [u8; 4], &mut Context<T>) + 'static) -> ColorKnob {
        let state = cx.new(|cx| ColorPickerState::new(window, cx).default_value(hsla_of(rgba)));
        subs.push(cx.subscribe(&state, move |this: &mut T, _, ev: &ColorPickerEvent, cx| {
            if let ColorPickerEvent::Change(Some(c)) = ev {
                on(this, rgba_of(*c), cx);
            }
        }));
        ColorKnob { state }
    }

    pub fn sync(&self, rgba: [u8; 4], window: &mut Window, cx: &mut App) {
        if self.state.read(cx).value().map(rgba_of) != Some(rgba) {
            self.state.update(cx, |s, cx| s.set_value(hsla_of(rgba), window, cx));
        }
    }

    pub fn element(&self) -> impl IntoElement {
        ColorPicker::new(&self.state)
    }
}

/// Why the editors are read-only now, and the last thing they had to say: shown at the top of each editor panel.
pub fn status_lines(blocked: Option<String>, notice: Option<String>, cx: &App) -> impl IntoElement {
    use gpui_kit::component::ActiveTheme as _;
    let c = &cx.theme().colors;
    let mut col = div().flex().flex_col().gap_1().text_xs();
    if let Some(b) = blocked {
        col = col.child(div().px_2().py_1().rounded_sm().bg(c.secondary).text_color(c.secondary_foreground).child(b));
    }
    if let Some(n) = notice {
        col = col.child(div().px_2().py_1().rounded_sm().text_color(c.warning).child(n));
    }
    col
}

/// Save and Discard with the unsaved marker, at the top of every editor panel: the one way edits reach the file.
pub fn save_bar(studio: &Entity<Studio>, cx: &App) -> impl IntoElement {
    let (dirty, locked) = {
        let s = studio.read(cx);
        (s.editor.dirty(), s.editor.locked().is_some())
    };
    let c = &cx.theme().colors;
    let (a, b) = (studio.clone(), studio.clone());
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(Button::new("save").small().primary().label("Save").tooltip("Ctrl+S: write every pending change into the file").disabled(!dirty || locked).on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.save(cx))))
        .child(Button::new("discard").small().label("Discard").tooltip("Drop every pending change").disabled(!dirty).on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.discard(cx))))
        .child(div().text_xs().text_color(if dirty { c.warning } else { c.muted_foreground }).child(if dirty { "unsaved changes" } else { "saved" }))
}

/// The conflict banner for the panels that have no source view: the file changed on disk while edits are pending.
pub fn conflict_bar(studio: &Entity<Studio>, cx: &App) -> Option<impl IntoElement> {
    if !studio.read(cx).editor.conflict() {
        return None;
    }
    let c = &cx.theme().colors;
    let (a, b) = (studio.clone(), studio.clone());
    Some(
        div()
            .px_2()
            .py_1()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .bg(c.warning)
            .text_color(c.warning_foreground)
            .text_sm()
            .child(div().flex_1().child("This file changed on disk while you have unsaved changes."))
            .child(Button::new("reload").small().label("Reload").tooltip("Take the file on disk; your edits are dropped").on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.reload_source(cx))))
            .child(Button::new("keep").small().label("Keep mine").tooltip("A save writes your edits over the file").on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.keep_source(cx)))),
    )
}
