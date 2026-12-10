//! The Meta panel: the fields of `Meta` that shape the clip. A change is pending until the author saves; the save
//! writes it to the file and builds the preview again.

use super::app::Studio;
use super::dock_panel;
use super::knob::{conflict_bar, save_bar, status_lines};
use crate::editor::Blocked;
use crate::knobs::{self, MetaInput, MetaRow};
use crate::model::MetaValue;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _};
use gpui_kit::{div, Focusable as _, px, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window};
use std::collections::HashMap;

pub struct MetaPanel {
    studio: Entity<Studio>,
    focus: FocusHandle,
    subs: Vec<Subscription>,
    /// Text boxes by field (`size` has two: `size.0`, `size.1`).
    inputs: HashMap<String, Entity<InputState>>,
    seen: (u64, u64),
}

impl MetaPanel {
    pub const NAME: &'static str = "Meta";

    pub fn new(studio: &Entity<Studio>, _: &mut Window, cx: &mut App) -> Entity<MetaPanel> {
        cx.new(|cx| {
            cx.observe(studio, |_, _, cx| cx.notify()).detach();
            MetaPanel { studio: studio.clone(), focus: cx.focus_handle(), subs: Vec::new(), inputs: HashMap::new(), seen: (u64::MAX, u64::MAX) }
        })
    }

    /// A text box that sets `key` from what is typed when Enter is pressed or the box loses focus.
    fn input(&mut self, name: String, shown: String, window: &mut Window, cx: &mut Context<Self>, on: impl Fn(&mut Studio, &str, &mut Context<Studio>) + 'static) -> Input {
        let studio = self.studio.clone();
        let input = self
            .inputs
            .entry(name)
            .or_insert_with(|| {
                let input = cx.new(|cx| InputState::new(window, cx).default_value(shown.clone()));
                self.subs.push(cx.subscribe_in(&input, window, move |_: &mut MetaPanel, st, ev: &InputEvent, _, cx| {
                    if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        let text = st.read(cx).value().to_string();
                        studio.update(cx, |s, cx| on(s, &text, cx));
                    }
                }));
                input
            })
            .clone();
        // a field written by someone else shows its new text, unless it is being typed in
        if !input.read(cx).focus_handle(cx).is_focused(window) && input.read(cx).value().as_ref() != shown {
            input.update(cx, |i, cx| i.set_value(shown, window, cx));
        }
        Input::new(&input).small()
    }

    fn field(&mut self, row: &MetaRow, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let studio = self.studio.clone();
        let key = row.key;
        let muted = cx.theme().colors.muted_foreground;
        if !row.editable {
            return div().text_xs().text_color(muted).child(format!("{} (computed: edit it in the source)", row.text)).into_any_element();
        }
        match &row.value {
            MetaValue::Float(_) | MetaValue::Int(_) => {
                let shown = row.text.clone();
                self.input(key.to_string(), shown, window, cx, move |s, t, cx| {
                    if let Ok(v) = t.trim().parse::<f64>() {
                        s.set_meta(key, &MetaInput::Number(v), cx);
                    }
                })
                .into_any_element()
            }
            MetaValue::Bool(b) => Switch::new(format!("meta-{key}")).checked(*b).on_click(move |v, _, cx: &mut App| studio.update(cx, |s, cx| s.set_meta(key, &MetaInput::Bool(*v), cx))).into_any_element(),
            MetaValue::Array(a) if key == "size" && a.len() == 2 => {
                let texts: Vec<String> = a.iter().map(|x| match x { MetaValue::Int(i) => i.to_string(), MetaValue::Float(f) => knobs::number_text(*f, false), _ => String::new() }).collect();
                let both = [texts[0].clone(), texts[1].clone()];
                let mut line = div().flex().flex_row().gap_2().items_center();
                for i in 0..2 {
                    let other = both[1 - i].clone();
                    let el = self.input(format!("size.{i}"), both[i].clone(), window, cx, move |s, t, cx| {
                        if let (Ok(v), Ok(o)) = (t.trim().parse::<f64>(), other.trim().parse::<f64>()) {
                            s.set_meta("size", &MetaInput::Size(if i == 0 { [v, o] } else { [o, v] }), cx);
                        }
                    });
                    line = line.child(div().w(px(90.)).child(el));
                }
                line.into_any_element()
            }
            MetaValue::Array(a) => {
                let on: Vec<String> = a.iter().filter_map(|x| if let MetaValue::Path(p) = x { p.rsplit("::").next().map(str::to_string) } else { None }).collect();
                let mut line = div().flex().flex_row().gap_1();
                for l in knobs::LAYERS {
                    let is_on = on.iter().any(|n| n.eq_ignore_ascii_case(l));
                    let (s, now) = (studio.clone(), on.clone());
                    line = line.child(Button::new(format!("layer-{l}")).small().selected(is_on).label(l).on_click(move |_, _, cx: &mut App| {
                        let mut names: Vec<String> = now.iter().filter(|n| !n.eq_ignore_ascii_case(l)).cloned().collect();
                        if !is_on {
                            names.push(l.to_string());
                        }
                        s.update(cx, |s, cx| s.set_meta("layers", &MetaInput::Layers(names), cx));
                    }));
                }
                line.into_any_element()
            }
            _ => div().text_xs().text_color(muted).child(row.text.clone()).into_any_element(),
        }
    }
}

dock_panel!(MetaPanel, MetaPanel::NAME, "Meta");

impl Render for MetaPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let studio = self.studio.clone();
        let (gens, rows, pending, blocked, notice) = {
            let s = studio.read(cx);
            ((s.build_gen, s.source_gen), s.editor.meta_rows(), s.editor.meta_pending().into_iter().map(str::to_string).collect::<Vec<_>>(), s.editor.blocked(), s.notice.clone())
        };
        if gens != self.seen {
            self.seen = gens;
            self.subs.clear();
            self.inputs.clear();
        }
        let muted = cx.theme().colors.muted_foreground;
        let mut col = div().id("meta").size_full().overflow_y_scroll().p_3().flex().flex_col().gap_2().min_h(px(0.));
        let shown = blocked.clone().filter(|b| !matches!(b, Blocked::NoEffect)).map(|b| b.to_string());
        if !rows.is_empty() {
            col = col.child(save_bar(&studio, cx)).children(conflict_bar(&studio, cx));
        }
        col = col.child(status_lines(shown, notice, cx));
        if rows.is_empty() {
            return col.child(div().text_sm().text_color(muted).child("No effect open."));
        }
        col = col.child(div().text_xs().text_color(muted).child("A change is pending until you save it; the save writes it to the file and builds the preview again."));
        for row in &rows {
            let field = self.field(row, window, cx);
            let mark = if pending.iter().any(|k| k == row.key) { " *" } else { "" };
            col = col.child(div().flex().flex_col().gap_1().child(div().text_sm().child(format!("{}{mark}", row.key))).child(field));
        }
        col
    }
}
