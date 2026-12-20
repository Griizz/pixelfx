//! The "New effect" dialog over the window: folder, name, loop, description, references, and what the CLI binary
//! needs. It draws `create::Dialog` and passes every change to `Studio`, which runs the checks and sends the agent its
//! turn. The "New folder" dialog (a game's context menu) is here too.

use super::app::Studio;
use crate::create::{categories, BuildOutcome, Dialog, Invalid};
use crate::project::Kind;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, IndexPath, Sizable as _};
use gpui_kit::{StatefulInteractiveElement as _, div, px, AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window};

/// How many lines of the build's output the dialog shows.
const SHOWN_LINES: usize = 12;

pub struct CreateView {
    studio: Entity<Studio>,
    name: Entity<InputState>,
    /// The pixelfx repository's folder is one of its categories.
    category: Entity<SelectState<SearchableVec<String>>>,
    /// A game's folder is typed: it may be new.
    folder_input: Entity<InputState>,
    description: Entity<TextareaState>,
    /// The effects that can still be added as references.
    references: Entity<SelectState<SearchableVec<String>>>,
    /// What `references` lists now, to set its items only when they change.
    listed: Vec<String>,
    _subs: Vec<Subscription>,
}

impl CreateView {
    pub fn new(studio: &Entity<Studio>, window: &mut Window, cx: &mut App) -> Entity<CreateView> {
        let (cats, selected, typed, listed) = {
            let s = studio.read(cx);
            let cats = categories(s.entries.iter());
            let at = s.dialog.as_ref().and_then(|d| cats.iter().position(|c| *c == d.folder)).map(IndexPath::new);
            let typed = s.dialog.as_ref().map(|d| d.folder.clone()).unwrap_or_default();
            let listed: Vec<String> = s.dialog.as_ref().map(|d| d.choices_left().iter().map(|r| r.label()).collect()).unwrap_or_default();
            (cats, at, typed, listed)
        };
        cx.new(|cx| {
            let name = cx.new(|cx| InputState::new(window, cx).placeholder("frost-ring"));
            let category = cx.new(|cx| SelectState::new(SearchableVec::new(cats), selected, window, cx));
            let folder_input = cx.new(|cx| {
                let mut st = InputState::new(window, cx).placeholder("weapons/guns");
                st.set_value(typed, window, cx);
                st
            });
            let description = cx.new(|cx| TextareaState::new(window, cx).placeholder("What it looks like and how it moves: colors, size, mood, what starts and ends it.").auto_grow(3, 8));
            let references = cx.new(|cx| SelectState::new(SearchableVec::new(listed.clone()), None, window, cx).searchable(true));
            let mut subs = vec![cx.observe_in(studio, window, |this: &mut CreateView, studio, window, cx| {
                this.sync_choices(&studio, window, cx);
                cx.notify();
            })];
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
                    s.update(cx, |s, cx| s.create_edit(|d| d.folder = c, cx));
                }
            }));
            let s = studio.clone();
            subs.push(cx.subscribe_in(&folder_input, window, move |_: &mut CreateView, st, ev: &InputEvent, _, cx| {
                if let InputEvent::Change = ev {
                    let text = st.read(cx).value().to_string();
                    s.update(cx, |s, cx| s.create_edit(|d| d.folder = text, cx));
                }
            }));
            let s = studio.clone();
            subs.push(cx.subscribe_in(&description, window, move |_: &mut CreateView, st, ev: &InputEvent, _, cx| {
                if let InputEvent::Change = ev {
                    let text = st.read(cx).value().to_string();
                    s.update(cx, |s, cx| s.create_edit(|d| d.description = text, cx));
                }
            }));
            // a chosen reference becomes a chip; the choice is gone from the list
            let s = studio.clone();
            subs.push(cx.subscribe(&references, move |_: &mut CreateView, _, ev: &SelectEvent<SearchableVec<String>>, cx| {
                if let SelectEvent::Confirm(Some(label)) = ev {
                    let label = label.clone();
                    s.update(cx, |s, cx| {
                        let pick = s.dialog.as_ref().and_then(|d| d.choices_left().into_iter().find(|r| r.label() == label).cloned());
                        if let Some(r) = pick {
                            s.create_edit(|d| d.add_reference(r), cx);
                        }
                    });
                }
            }));
            name.update(cx, |n, cx| n.focus(window, cx));
            CreateView { studio: studio.clone(), name, category, folder_input, description, references, listed, _subs: subs }
        })
    }

    /// The reference picker lists what is not yet a chip.
    fn sync_choices(&mut self, studio: &Entity<Studio>, window: &mut Window, cx: &mut Context<Self>) {
        let labels: Vec<String> = studio.read(cx).dialog.as_ref().map(|d| d.choices_left().iter().map(|r| r.label()).collect()).unwrap_or_default();
        if labels != self.listed {
            self.listed = labels.clone();
            self.references.update(cx, |r, cx| {
                r.set_items(SearchableVec::new(labels), window, cx);
                r.set_selected_index(None, window, cx);
            });
        }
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
        let (dialog_ui, can_create, creating, blocked, hint, kind, fx_rel) = {
            let s = self.studio.read(cx);
            let Some(d) = &s.dialog else { return div().into_any_element() };
            let problem = d.problem(&s.tree, s.project.kind, &s.tree_cache, s.fx_rev);
            // nothing is shouted before it is typed: the empty name and description show as the buttons' state
            let hint = problem.filter(|p| !matches!(p, Invalid::EmptyName | Invalid::EmptyDescription));
            (self.cli_part(d, cx), s.can_create(), s.creating(), s.editor.tree_blocked().map(|b| b.to_string()), hint, s.project.kind, s.project.fx_rel().display().to_string())
        };
        let s = self.studio.read(cx);
        let d = s.dialog.as_ref().expect("checked above");
        let c = cx.theme().colors;
        let looping = d.looping;
        let error = d.error.clone();
        let busy = creating.is_some();
        let folder = d.folder.trim_matches('/').to_string();
        let chips: Vec<String> = d.references.iter().map(|r| r.label()).collect();
        let has_choices = !d.choices.is_empty();
        let (a, b, e) = (self.studio.clone(), self.studio.clone(), self.studio.clone());
        let explain = format!("The agent writes the effect under {}{} from your description and the references.", fx_rel, if folder.is_empty() { String::new() } else { format!("/{folder}") });
        let folder_field: AnyElement = if kind == Kind::Game { Input::new(&self.folder_input).small().disabled(busy).into_any_element() } else { Select::new(&self.category).small().disabled(busy).into_any_element() };
        let label = |text: &str| div().text_sm().child(text.to_string());
        let chip_row = (!chips.is_empty()).then(|| {
            div().flex().flex_row().flex_wrap().gap_1().children(chips.into_iter().enumerate().map(|(i, text)| {
                let studio = self.studio.clone();
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .pl_2()
                    .pr_1()
                    .py_0p5()
                    .rounded_md()
                    .bg(c.muted)
                    .text_color(c.foreground)
                    .text_xs()
                    .child(text)
                    .child(Button::new(("reference-remove", i)).xsmall().icon(IconName::Close).tooltip("Remove this reference").disabled(busy).on_click(move |_, _, cx: &mut App| studio.update(cx, |s, cx| s.create_edit(|d| d.remove_reference(i), cx))))
            }))
        });
        let fields: Vec<AnyElement> = vec![
            div().flex().flex_col().gap_1().child(label("Folder")).child(folder_field).into_any_element(),
            div().flex().flex_col().gap_1().child(label("Name")).child(Input::new(&self.name).small().disabled(busy)).into_any_element(),
            Checkbox::new("create-loop").label("Loops").checked(looping).on_click(move |v, _, cx: &mut App| a.update(cx, |s, cx| s.create_edit(|d| d.looping = *v, cx))).into_any_element(),
            div().flex().flex_col().gap_1().child(label("Description (required)")).child(Textarea::new(&self.description).disabled(busy)).into_any_element(),
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(label("References"))
                .child(div().text_xs().text_color(c.muted_foreground).child("Effects the agent reads first and takes what fits from."))
                .children(chip_row)
                .children(has_choices.then(|| Select::new(&self.references).small().placeholder("Add a reference").disabled(busy)))
                .into_any_element(),
        ];
        let body = div()
            .id("create-body")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_xs().text_color(c.muted_foreground).child(explain))
            .children(fields)
            .children(hint.map(|h| div().text_xs().text_color(c.danger).child(h.to_string())))
            .children(dialog_ui)
            .children(blocked.map(|m| div().text_xs().text_color(c.warning).child(m)))
            .children(error.map(|m| div().text_xs().text_color(c.danger).child(m)));
        let card = div()
            .w(px(520.))
            .max_h(gpui_kit::relative(0.9))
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
            .child(body)
            .child(
                div()
                    .flex_none()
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

/// The "New folder" dialog: one name (`guns`, or `guns/rifles` for two levels at once) inside the folder that was
/// clicked. The refusal shows under the field as it is typed.
pub struct FolderView {
    studio: Entity<Studio>,
    name: Entity<InputState>,
    _subs: Vec<Subscription>,
}

impl FolderView {
    pub fn new(studio: &Entity<Studio>, window: &mut Window, cx: &mut App) -> Entity<FolderView> {
        cx.new(|cx| {
            let name = cx.new(|cx| InputState::new(window, cx).placeholder("guns"));
            let s = studio.clone();
            let subs = vec![
                cx.observe(studio, |_, _, cx| cx.notify()),
                cx.subscribe_in(&name, window, move |_: &mut FolderView, st, ev: &InputEvent, _, cx| match ev {
                    InputEvent::Change => {
                        let text = st.read(cx).value().to_string();
                        s.update(cx, |s, cx| s.folder_edit(text, cx));
                    }
                    InputEvent::PressEnter { .. } => s.update(cx, |s, cx| {
                        if s.folder_dialog.as_ref().is_some_and(|d| d.can_submit(&s.project, &s.tree, &s.tree_cache, s.fx_rev)) {
                            s.folder_submit(cx);
                        }
                    }),
                    _ => {}
                }),
            ];
            name.update(cx, |n, cx| n.focus(window, cx));
            FolderView { studio: studio.clone(), name, _subs: subs }
        })
    }
}

impl Render for FolderView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.studio.read(cx);
        let Some(d) = &s.folder_dialog else { return div().into_any_element() };
        let c = cx.theme().colors;
        let inside = if d.parent.is_empty() { "the top of the effects tree".to_string() } else { format!("{}/{}", s.project.fx_rel().display(), d.parent) };
        let message = d.error.clone().or_else(|| d.problem(&s.project, &s.tree, &s.tree_cache, s.fx_rev));
        let can = d.can_submit(&s.project, &s.tree, &s.tree_cache, s.fx_rev);
        let (go, cancel) = (self.studio.clone(), self.studio.clone());
        let card = div()
            .w(px(420.))
            .p_4()
            .rounded_md()
            .bg(c.background)
            .border_1()
            .border_color(c.border)
            .text_color(c.foreground)
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_base().child("New folder"))
            .child(div().text_xs().text_color(c.muted_foreground).child(format!("Made in {inside}. It shows in the list until something is in it. Lowercase letters, digits and hyphens; `a/b` makes two levels.")))
            .child(Input::new(&self.name).small())
            .children(message.map(|m| div().text_xs().text_color(c.danger).child(m)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(Button::new("folder-go").small().primary().label("Make folder").disabled(!can).on_click(move |_, _, cx: &mut App| go.update(cx, |s, cx| s.folder_submit(cx))))
                    .child(Button::new("folder-cancel").small().label("Cancel").on_click(move |_, _, cx: &mut App| cancel.update(cx, |s, cx| s.close_folder_dialog(cx)))),
            );
        div().id("folder-dialog").occlude().absolute().top_0().left_0().size_full().flex().justify_center().items_center().bg(gpui_kit::black().opacity(0.5)).child(card).into_any_element()
    }
}
