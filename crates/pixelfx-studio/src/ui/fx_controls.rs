//! The Controls panel: the effect's `meta.controls` grouped by building block, in declared order. Moving a control
//! drives the preview at once (no rebuild) and is a pending edit: it goes into the file's `meta.options` when the
//! author saves. "Reset" goes back to the file's value. An effect without controls shows its raw options and a hint.

use super::app::Studio;
use super::dock_panel;
use super::knob::{conflict_bar, hsla_of, save_bar, status_lines, ColorKnob, NumberKnob};
use crate::controls::{self, ControlDef, ControlKind};
use crate::editor::Blocked;
use crate::knobs::{self, OptKind, OptionRow, Range};
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IndexPath, Sizable as _};
use gpui_kit::{div, px, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window};
use serde_json::{json, Value};
use std::collections::HashMap;

/// The hint an effect without controls shows above its raw options.
pub const NO_CONTROLS_HINT: &str = "No controls yet: ask the agent to add them";

/// What a colour picker sets: a control, a raw option, or one colour of a raw ramp option.
#[derive(Clone, Copy)]
enum Target {
    Control,
    Option,
    Elem(usize),
}

impl Target {
    fn slot(self) -> usize {
        match self {
            Target::Elem(i) => i,
            _ => usize::MAX,
        }
    }
}

type ChoiceSelect = Entity<SelectState<SearchableVec<String>>>;

pub struct ControlsPanel {
    studio: Entity<Studio>,
    focus: FocusHandle,
    subs: Vec<Subscription>,
    numbers: HashMap<String, NumberKnob>,
    colors: HashMap<(String, usize), ColorKnob>,
    texts: HashMap<String, Entity<InputState>>,
    choices: HashMap<String, ChoiceSelect>,
    /// The palette control whose list of ramps is open.
    palette_open: Option<String>,
    seen: (u64, u64),
}

impl ControlsPanel {
    pub const NAME: &'static str = "Controls";

    pub fn new(studio: &Entity<Studio>, _: &mut Window, cx: &mut App) -> Entity<ControlsPanel> {
        cx.new(|cx| {
            cx.observe(studio, |_, _, cx| cx.notify()).detach();
            ControlsPanel {
                studio: studio.clone(),
                focus: cx.focus_handle(),
                subs: Vec::new(),
                numbers: HashMap::new(),
                colors: HashMap::new(),
                texts: HashMap::new(),
                choices: HashMap::new(),
                palette_open: None,
                seen: (u64::MAX, u64::MAX),
            }
        })
    }

    /// A slider with a value field; `on` gets each new value.
    fn number(&mut self, key: &str, (range, decimals): (Range, usize), value: f64, window: &mut Window, cx: &mut Context<Self>, on: impl Fn(&mut Studio, f64, &mut Context<Studio>) + 'static) -> impl IntoElement {
        let studio = self.studio.clone();
        let knob = self.numbers.entry(key.to_string()).or_insert_with(|| {
            NumberKnob::new(range, decimals, value, window, cx, &mut self.subs, move |_: &mut ControlsPanel, v, cx| {
                studio.update(cx, |s, cx| on(s, v, cx));
            })
        });
        knob.sync(value, window, cx);
        knob.element()
    }

    /// A colour picker for `at`. `like` is the file's
    /// text of it, whose form (alpha or not) the new colour takes.
    fn color(&mut self, key: &str, at: Target, like: &str, rgba: [u8; 4], window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let studio = self.studio.clone();
        let (k, like) = (key.to_string(), like.to_string());
        let knob = self.colors.entry((key.to_string(), at.slot())).or_insert_with(|| {
            ColorKnob::new(rgba, window, cx, &mut self.subs, move |_: &mut ControlsPanel, c, cx| {
                let text = knobs::color_text_like(&like, c);
                studio.update(cx, |s, cx| match at { Target::Elem(i) => s.set_option(&k, Some(i), json!(text), cx), Target::Control => s.set_control(&k, &json!(text), cx), Target::Option => s.set_option(&k, None, json!(text), cx) });
            })
        });
        knob.sync(rgba, window, cx);
        knob.element()
    }

    fn text(&mut self, key: &str, value: &str, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let studio = self.studio.clone();
        let k = key.to_string();
        let input = self
            .texts
            .entry(key.to_string())
            .or_insert_with(|| {
                let input = cx.new(|cx| InputState::new(window, cx).default_value(value.to_string()));
                self.subs.push(cx.subscribe_in(&input, window, move |_: &mut ControlsPanel, st, ev: &InputEvent, _, cx| {
                    if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        let text = st.read(cx).value().to_string();
                        studio.update(cx, |s, cx| s.set_option(&k, None, json!(text), cx));
                    }
                }));
                input
            })
            .clone();
        Input::new(&input).small()
    }

    /// A dropdown over `items`, showing `value`.
    fn dropdown(&mut self, key: &str, items: &[String], value: &str, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let studio = self.studio.clone();
        let k = key.to_string();
        let at = items.iter().position(|i| i == value).map(IndexPath::new);
        let state = self
            .choices
            .entry(key.to_string())
            .or_insert_with(|| {
                let state = cx.new(|cx| SelectState::new(SearchableVec::new(items.to_vec()), at, window, cx));
                self.subs.push(cx.subscribe(&state, move |_: &mut ControlsPanel, _, ev: &SelectEvent<SearchableVec<String>>, cx| {
                    let SelectEvent::Confirm(Some(v)) = ev else { return };
                    studio.update(cx, |s, cx| s.set_control(&k, &json!(v), cx));
                }));
                state
            })
            .clone();
        if state.read(cx).selected_value().map(String::as_str) != Some(value) {
            state.update(cx, |s, cx| s.set_selected_value(&value.to_string(), window, cx));
        }
        Select::new(&state).small()
    }

    /// A strip of a ramp's colours.
    fn swatches(colors: &[String]) -> impl IntoElement {
        let mut row = div().flex().flex_row().h(px(14.)).rounded_sm().overflow_hidden().flex_1();
        for c in colors {
            row = row.child(div().flex_1().h_full().bg(hsla_of(knobs::parse_color(c).unwrap_or([0, 0, 0, 255]))));
        }
        row
    }

    /// The palette picker: the current ramp, and on request every ramp offered as swatches.
    fn palette(&mut self, def: &ControlDef, row: &OptionRow, current: &Value, cx: &mut Context<Self>) -> AnyElement {
        let current = controls::ramp_of(current);
        let choices = controls::palette_choices(&controls::ramp_of(&row.default));
        let shown = controls::selected_palette(&choices, &current).map(|c| c.name.clone());
        let open = self.palette_open.as_deref() == Some(def.key.as_str());
        let muted = cx.theme().colors.muted_foreground;
        let key = def.key.clone();
        let toggle = cx.listener({
            let key = key.clone();
            move |this, _, _, cx| {
                this.palette_open = if this.palette_open.as_deref() == Some(key.as_str()) { None } else { Some(key.clone()) };
                cx.notify();
            }
        });
        let head = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(Self::swatches(&current))
            .child(div().text_xs().text_color(muted).child(shown.clone().unwrap_or_else(|| "custom".into())))
            .child(Button::new(format!("palette-{key}")).small().label(if open { "Close" } else { "Change" }).on_click(move |ev, window, cx| toggle(ev, window, cx)));
        let mut col = div().flex().flex_col().gap_1().child(head);
        if open {
            let mut list = div().id(format!("palettes-{key}")).flex().flex_col().gap_1().max_h(px(260.)).overflow_y_scroll();
            for (i, c) in choices.iter().enumerate() {
                let (studio, k, name) = (self.studio.clone(), key.clone(), c.name.clone());
                let on = shown.as_deref() == Some(c.name.as_str());
                let pick = cx.listener(move |this, _, _, cx| {
                    studio.update(cx, |s, cx| s.set_palette(&k, &name, cx));
                    this.palette_open = None;
                    cx.notify();
                });
                list = list.child(
                    div()
                        .id(format!("palette-{key}-{i}"))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_1()
                        .py_0p5()
                        .rounded_sm()
                        .cursor_pointer()
                        .when_on(on, cx.theme().colors.accent)
                        .on_click(move |ev, window, cx| pick(ev, window, cx))
                        .child(div().w(px(64.)).text_xs().child(c.name.clone()))
                        .child(Self::swatches(&c.colors)),
                );
            }
            col = col.child(list);
        }
        col.into_any_element()
    }

    /// One control: its label and help, its widget, and Reset when it differs from the file.
    fn control(&mut self, def: &ControlDef, row: &OptionRow, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let studio = self.studio.clone();
        let current = studio.read(cx).editor.option_value(&def.key).and_then(|v| controls::fit(def, &v)).unwrap_or_else(|| row.default.clone());
        let changed = studio.read(cx).editor.option_changed(&def.key);
        let key = def.key.clone();
        let widget: AnyElement = match &def.kind {
            &ControlKind::Num { min, max, step } => {
                let k = key.clone();
                self.number(&key, (controls::num_range(min, max, step), controls::num_decimals(step)), current.as_f64().unwrap_or(min), window, cx, move |s, v, cx| s.set_control(&k, &json!(v), cx)).into_any_element()
            }
            &ControlKind::Count { min, max } => {
                let k = key.clone();
                self.number(&key, (Range { min: f64::from(min), max: f64::from(max), step: 1.0 }, 0), current.as_f64().unwrap_or(f64::from(min)), window, cx, move |s, v, cx| s.set_control(&k, &json!(v.round()), cx)).into_any_element()
            }
            ControlKind::Flag => {
                let (s, k) = (studio.clone(), key.clone());
                Switch::new(format!("control-{key}")).checked(current.as_bool().unwrap_or(false)).on_click(move |v, _, cx: &mut App| s.update(cx, |s, cx| s.set_control(&k, &json!(*v), cx))).into_any_element()
            }
            ControlKind::Color => {
                let rgba = knobs::parse_color(current.as_str().unwrap_or("#000000")).unwrap_or([0, 0, 0, 255]);
                self.color(&key, Target::Control, row.default.as_str().unwrap_or("#000000"), rgba, window, cx).into_any_element()
            }
            ControlKind::Palette => self.palette(def, row, &current, cx),
            ControlKind::Choice(items) => self.dropdown(&key, items, current.as_str().unwrap_or_default(), window, cx).into_any_element(),
        };
        let c = &cx.theme().colors;
        let mut head = div().flex().flex_row().items_center().justify_between().text_sm().child(div().child(format!("{}{}", def.label, if changed { " *" } else { "" })));
        if changed {
            let (s, k) = (studio, key.clone());
            head = head.child(div().flex().flex_row().gap_1().child(Button::new(format!("reset-{key}")).small().label("Reset").tooltip("Back to the file's value").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.reset_option(&k, cx)))));
        }
        let mut col = div().flex().flex_col().gap_1().child(head);
        if !def.help.is_empty() {
            col = col.child(div().text_xs().text_color(c.muted_foreground).child(def.help.clone()));
        }
        col.child(widget).into_any_element()
    }

    /// One raw option, for an effect without controls.
    fn raw(&mut self, row: &OptionRow, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let studio = self.studio.clone();
        let is_seed = knobs::is_seed(&row.key);
        let seed = studio.read(cx).state.seed;
        let current = if is_seed { seed.map_or_else(|| row.default.clone(), |n| json!(n)) } else { studio.read(cx).editor.option_value(&row.key).unwrap_or_else(|| row.default.clone()) };
        let changed = !is_seed && studio.read(cx).editor.option_changed(&row.key);
        let muted = cx.theme().colors.muted_foreground;
        let key = row.key.clone();
        let control: AnyElement = match (&row.kind, &current) {
            (OptKind::Number { int }, v) => {
                let (int, k) = (*int, key.clone());
                let range = knobs::option_range(row).expect("a number row has a range");
                let decimals = if int { 0 } else { knobs::decimals(&knobs::number_text(row.default.as_f64().unwrap_or(0.0), false)) };
                self.number(&key, (range, decimals), v.as_f64().unwrap_or(0.0), window, cx, move |s, v, cx| {
                    if is_seed {
                        s.set_seed(v.round().max(1.0) as u32, cx);
                    } else if int {
                        s.set_option(&k, None, json!(v.round() as i64), cx);
                    } else {
                        s.set_option(&k, None, json!(knobs::quantize(v, decimals)), cx);
                    }
                })
                .into_any_element()
            }
            (OptKind::Bool, Value::Bool(b)) => {
                let (s, k) = (studio.clone(), key.clone());
                Switch::new(format!("opt-{key}")).checked(*b).on_click(move |v, _, cx: &mut App| s.update(cx, |s, cx| s.set_option(&k, None, json!(*v), cx))).into_any_element()
            }
            (OptKind::Color, Value::String(t)) => {
                let rgba = knobs::parse_color(t).unwrap_or([0, 0, 0, 255]);
                self.color(&key, Target::Option, row.default.as_str().unwrap_or("#000000"), rgba, window, cx).into_any_element()
            }
            (OptKind::Ramp, Value::Array(a)) => {
                let mut line = div().flex().flex_row().flex_wrap().gap_1();
                let defaults = row.default.as_array().cloned().unwrap_or_default();
                for (i, el) in a.iter().enumerate() {
                    let t = el.as_str().unwrap_or("#000000");
                    let like = defaults.get(i).and_then(Value::as_str).unwrap_or(t);
                    line = line.child(self.color(&key, Target::Elem(i), like, knobs::parse_color(t).unwrap_or([0, 0, 0, 255]), window, cx));
                }
                line.into_any_element()
            }
            (OptKind::Text, Value::String(t)) => self.text(&key, t, window, cx).into_any_element(),
            _ => div().text_xs().text_color(muted).child(format!("{current} (not editable here)")).into_any_element(),
        };
        let mut head = div().flex().flex_row().items_center().justify_between().text_sm().child(div().child(format!("{}{}", row.key, if changed { " *" } else { "" })));
        if is_seed {
            let s = studio;
            head = head.child(Button::new("reroll").small().label("Re-roll").tooltip("The seed is the preview's, not the file's").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.reroll(cx))));
        } else if changed {
            let (s, k) = (studio, key.clone());
            head = head.child(Button::new(format!("reset-{key}")).small().label("Reset").tooltip("Back to the file's value").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.reset_option(&k, cx))));
        }
        div().flex().flex_col().gap_1().child(head).child(control).into_any_element()
    }
}

trait WhenOn: Sized {
    fn when_on(self, on: bool, color: gpui_kit::Hsla) -> Self;
}
impl<T: gpui_kit::Styled> WhenOn for T {
    fn when_on(mut self, on: bool, color: gpui_kit::Hsla) -> Self {
        if on {
            self = self.bg(color);
        }
        self
    }
}

dock_panel!(ControlsPanel, ControlsPanel::NAME, "Controls");

impl Render for ControlsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let studio = self.studio.clone();
        let (gens, rows, defs, blocked, notice, changed) = {
            let s = studio.read(cx);
            ((s.build_gen, s.source_gen), s.editor.rows().to_vec(), s.editor.controls().to_vec(), s.editor.blocked(), s.notice.clone(), s.editor.changed_options())
        };
        if gens != self.seen {
            self.seen = gens;
            self.subs.clear();
            self.numbers.clear();
            self.colors.clear();
            self.texts.clear();
            self.choices.clear();
            self.palette_open = None;
        }
        let muted = cx.theme().colors.muted_foreground;
        let mut col = div().id("controls").size_full().overflow_y_scroll().p_3().flex().flex_col().gap_2().min_h(px(0.));
        let shown = blocked.clone().filter(|b| !matches!(b, Blocked::NoEffect));
        if !matches!(blocked, Some(Blocked::NoEffect)) {
            col = col.child(save_bar(&studio, cx)).children(conflict_bar(&studio, cx));
        }
        col = col.child(status_lines(shown.map(|b| b.to_string()), notice, cx));
        if matches!(blocked, Some(Blocked::NoEffect)) {
            return col.child(div().text_sm().text_color(muted).child("No effect open."));
        }
        let usable = controls::usable(&defs, &rows);
        if usable.is_empty() {
            col = col.child(div().text_sm().text_color(muted).child(NO_CONTROLS_HINT));
            if rows.is_empty() {
                return col.child(div().text_sm().text_color(muted).child("This effect has no options."));
            }
            for row in &rows {
                col = col.child(self.raw(row, window, cx));
            }
            return col;
        }
        let s = studio;
        let any = !changed.is_empty();
        col = col.child(div().flex().flex_row().gap_1().child(Button::new("reset-all").small().label("Reset all").disabled(!any).tooltip("Back to the file's values").on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.reset_options(cx)))));
        let list: Vec<ControlDef> = usable.iter().map(|(d, _)| (*d).clone()).collect();
        let rows_of: Vec<OptionRow> = usable.iter().map(|(_, r)| (*r).clone()).collect();
        let groups = controls::groups(&list);
        for g in groups {
            let mut block = div().flex().flex_col().gap_3().child(div().pt_2().text_sm().child(g.name));
            for i in g.controls {
                block = block.child(self.control(&list[i], &rows_of[i], window, cx));
            }
            col = col.child(block);
        }
        col
    }
}
