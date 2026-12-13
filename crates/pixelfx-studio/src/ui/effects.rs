//! The effect list: every effect by category, with a search box.

use super::app::{Studio, NEW_EFFECT};
use super::dock_panel;
use crate::catalog::group;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::{div, px, App, AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement as _, Render, Styled as _, Window};

pub struct EffectsPanel {
    studio: Entity<Studio>,
    list: Entity<CommandState>,
    query: String,
    /// The effect the list last showed as open, to redraw only when it changes.
    open: Option<String>,
    /// Whether the open effect has unsaved edits (its row carries a marker).
    dirty: bool,
    /// Whether an effect is being created (the New effect button is off).
    creating: bool,
    focus: FocusHandle,
}

impl EffectsPanel {
    pub const NAME: &'static str = "Effects";

    pub fn new(studio: &Entity<Studio>, window: &mut Window, cx: &mut gpui_kit::App) -> Entity<EffectsPanel> {
        cx.new(|cx| {
            cx.observe(studio, |this: &mut EffectsPanel, studio, cx| {
                let (id, dirty, creating) = {
                    let s = studio.read(cx);
                    (s.state.id.clone(), s.editor.dirty(), s.creating().is_some())
                };
                if id != this.open || dirty != this.dirty || creating != this.creating {
                    this.open = id;
                    this.dirty = dirty;
                    this.creating = creating;
                    cx.notify();
                }
            })
            .detach();
            EffectsPanel { studio: studio.clone(), list: cx.new(|cx| CommandState::new(window, cx)), query: String::new(), open: None, dirty: false, creating: false, focus: cx.focus_handle() }
        })
    }
}

dock_panel!(EffectsPanel, EffectsPanel::NAME, "Effects");

impl Render for EffectsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let studio = self.studio.read(cx);
        let open = studio.state.id.clone();
        let dirty = studio.editor.dirty();
        let groups = group(&studio.entries, &self.query);
        // what a (section, row) of the list is, as the list reports it
        let ids: Vec<Vec<String>> = groups.iter().map(|g| g.entries.iter().map(|e| e.id.clone()).collect()).collect();
        let mut list = Command::new(&self.list).filterable(false).placeholder("Search effects").max_h(gpui_kit::relative(1.0)).bordered(false);
        for g in &groups {
            list = list.group(
                CommandGroup::new().label(g.category.to_string()).items(g.entries.iter().map(|e| CommandItem::new().label(if dirty && open.as_deref() == Some(e.id.as_str()) { format!("{} *", e.name()) } else { e.name().to_string() }).checked(open.as_deref() == Some(e.id.as_str())))),
            );
        }
        let this = cx.entity();
        let studio = self.studio.clone();
        let opener = self.studio.clone();
        let busy = studio.read(cx).creating().is_some();
        let header = div()
            .px_2()
            .py_1()
            .flex()
            .flex_row()
            .child(Button::new("new-effect").small().label(NEW_EFFECT).tooltip("Write a scaffold for a new effect with `pixelfx new`").disabled(busy).on_click(move |_, _, cx: &mut App| opener.update(cx, |s, cx| s.open_create_dialog(cx))));
        let list = list
            .on_query({
                let this = this.clone();
                move |q, _, cx| {
                    let q = q.to_string();
                    this.update(cx, |p, cx| {
                        p.query = q;
                        cx.notify();
                    });
                }
            })
            .on_confirm(move |ix, _, cx| {
                if let Some(id) = ids.get(ix.section).and_then(|g| g.get(ix.row)) {
                    studio.update(cx, |s, cx| s.open(id, cx));
                }
            });
        div().size_full().flex().flex_col().child(header).child(div().flex_1().min_h(px(0.)).child(list))
    }
}
