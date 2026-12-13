//! The "New effect" dialog over the window: category, name, loop, and what the CLI binary needs. It draws
//! `create::Dialog` and passes every change to `Studio`, which runs the checks and the CLI.

use super::app::Studio;
use crate::create::{categories, BuildOutcome, Dialog, Invalid};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IndexPath, Sizable as _};
use gpui_kit::{div, px, AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window};

/// How many lines of the build's output the dialog shows.
const SHOWN_LINES: usize = 12;

pub struct CreateView {
    studio: Entity<Studio>,
    name: Entity<InputState>,
    category: Entity<SelectState<SearchableVec<String>>>,
    _subs: Vec<Subscription>,
}

impl CreateView {
    pub fn new(studio: &Entity<Studio>, window: &mut Window, cx: &mut App) -> Entity<CreateView> {
        let (cats, selected) = {
            let s = studio.read(cx);
            let cats = categories(&s.entries);
            let at = s.dialog.as_ref().and_then(|d| cats.iter().position(|c| *c == d.category)).map(IndexPath::new);
            (cats, at)
        };
        cx.new(|cx| {
            let name = cx.new(|cx| InputState::new(window, cx).placeholder("frost-ring"));
            let category = cx.new(|cx| SelectState::new(SearchableVec::new(cats), selected, window, cx));
            let mut subs = vec![cx.observe(studio, |_, _, cx| cx.notify())];
            let s = studio.clone();
            subs.push(cx.subscribe_in(&name, window, move |_: &mut CreateView, st, ev: &InputEvent, _, cx| match ev {
                InputEvent::Change => {
                    let text = st.read(cx).value().to_string();
                    s.update(cx, |s, cx| s.create_edit(|d| d.name = text, cx));
                }
                InputEvent::PressEnter { .. } => s.update(cx, |s, cx| {
                    if s.can_create() {
                        s.create_submit(cx);
                    }
                }),
                _ => {}
            }));
            let s = studio.clone();
            subs.push(cx.subscribe(&category, move |_: &mut CreateView, _, ev: &SelectEvent<SearchableVec<String>>, cx| {
                if let SelectEvent::Confirm(Some(c)) = ev {
                    let c = c.clone();
                    s.update(cx, |s, cx| s.create_edit(|d| d.category = c, cx));
                }
            }));
            name.update(cx, |n, cx| n.focus(window, cx));
            CreateView { studio: studio.clone(), name, category, _subs: subs }
        })
    }

    /// The CLI binary's part of the dialog: nothing when it is ready, else why not and the way to build it.
    fn cli_part(&self, d: &Dialog, cx: &App) -> Option<AnyElement> {
        let c = cx.theme().colors;
        if d.cli.is_ready() && d.build_outcome.is_none() {
            return None;
        }
        let studio = self.studio.clone();
        let mut col = div().flex().flex_col().gap_2().p_2().rounded_sm().bg(c.secondary).text_color(c.secondary_foreground).text_xs();
        if let Some(why) = d.cli.explain() {
            col = col.child(why);
        }
        if d.building() {
            let stop = studio.clone();
            col = col.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(Spinner::new().small())
                    .child(div().flex_1().child("Building: cargo build --release -p pixelfx-effects"))
                    .child(Button::new("cli-cancel").small().label("Cancel build").on_click(move |_, _, cx: &mut App| stop.update(cx, |s, cx| s.create_cancel_build(cx)))),
            );
            col = col.child(output(&d.build_tail(), c.muted_foreground));
        } else {
            if !d.cli.is_ready() {
                col = col.child(div().child(Button::new("cli-build").small().primary().label("Build the CLI").tooltip("cargo build --release -p pixelfx-effects").on_click(move |_, _, cx: &mut App| studio.update(cx, |s, cx| s.create_build_cli(cx)))));
            }
            match &d.build_outcome {
                Some(BuildOutcome::Failed { status, tail }) => {
                    col = col.child(div().text_color(c.danger).child(format!("The build failed ({status}). The end of its output:"))).child(output(tail, c.muted_foreground));
                }
                Some(BuildOutcome::Cancelled) => col = col.child("The build was cancelled."),
                Some(BuildOutcome::Built) if d.cli.is_ready() => col = col.child("The CLI is built."),
                _ => {}
            }
        }
        Some(col.into_any_element())
    }
}

/// The tail of a command's output, in a small box.
fn output(lines: &[String], color: gpui_kit::Hsla) -> impl IntoElement {
    let from = lines.len().saturating_sub(SHOWN_LINES);
    div().flex().flex_col().p_1().rounded_sm().text_color(color).font_family("monospace").children(lines[from..].iter().map(|l| div().child(l.clone())))
}

impl Render for CreateView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (dialog_ui, can_create, creating, blocked, hint) = {
            let s = self.studio.read(cx);
            let Some(d) = &s.dialog else { return div().into_any_element() };
            let problem = d.problem(&s.entries);
            // an empty name is not an error to shout about before anything was typed
            let hint = problem.filter(|p| !matches!(p, Invalid::EmptyName));
            (self.cli_part(d, cx), s.can_create(), s.creating(), s.editor.tree_blocked().map(|b| b.to_string()), hint)
        };
        let s = self.studio.read(cx);
        let d = s.dialog.as_ref().expect("checked above");
        let c = cx.theme().colors;
        let looping = d.looping;
        let error = d.error.clone();
        let busy = creating.is_some();
        let (a, b, e) = (self.studio.clone(), self.studio.clone(), self.studio.clone());
        let card = div()
            .w(px(460.))
            .p_4()
            .rounded_md()
            .bg(c.background)
            .border_1()
            .border_color(c.border)
            .text_color(c.foreground)
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_base().child("New effect"))
            .child(div().text_xs().text_color(c.muted_foreground).child("Studio runs `pixelfx new`: it writes a scaffold under crates/pixelfx-effects/src/fx and lists it in fx/index.rs. The Revert button of History takes it back."))
            .child(div().flex().flex_col().gap_1().child(div().text_sm().child("Category")).child(Select::new(&self.category).small().disabled(busy)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().child("Name"))
                    .child(Input::new(&self.name).small().disabled(busy))
                    .children(hint.map(|h| div().text_xs().text_color(c.danger).child(h.to_string()))),
            )
            .child(Checkbox::new("create-loop").label("Loops").checked(looping).on_click(move |v, _, cx: &mut App| a.update(cx, |s, cx| s.create_edit(|d| d.looping = *v, cx))))
            .children(dialog_ui)
            .children(blocked.map(|m| div().text_xs().text_color(c.warning).child(m)))
            .children(error.map(|m| div().text_xs().text_color(c.danger).child(m)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(Button::new("create-go").small().primary().label("Create").disabled(!can_create).on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.create_submit(cx))))
                    .child(Button::new("create-cancel").small().label("Cancel").disabled(busy).on_click(move |_, _, cx: &mut App| e.update(cx, |s, cx| s.close_create_dialog(cx))))
                    .children(creating.map(|id| div().flex().flex_row().items_center().gap_2().text_xs().text_color(c.muted_foreground).child(Spinner::new().small()).child(format!("Creating {id}...")))),
            );
        div().id("create-dialog").occlude().absolute().top_0().left_0().size_full().flex().justify_center().items_center().bg(gpui_kit::black().opacity(0.5)).child(card).into_any_element()
    }
}
