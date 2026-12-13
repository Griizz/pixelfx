//! The effect list: every effect by category in a scrolling list with a search box. Categories fold; an effect row
//! shows what its chat is doing (see `effects_list` for the rows and `sessions::Symbol` for the marks).

use super::app::{Studio, NEW_EFFECT};
use super::dock_panel;
use crate::catalog::group;
use crate::effects_list::{self, Row};
use crate::sessions::Symbol;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _};
use gpui_kit::{div, px, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Window};

pub struct EffectsPanel {
    studio: Entity<Studio>,
    search: Entity<InputState>,
    query: String,
    scroll: ScrollHandle,
    /// What the list last showed, to redraw only when it changes: the open effect, whether it has unsaved edits, the
    /// chats' state, and how often an effect was opened.
    seen: (Option<String>, bool, bool, u64, u64),
    /// The opening the list has scrolled to.
    scrolled: u64,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl EffectsPanel {
    pub const NAME: &'static str = "Effects";

    pub fn new(studio: &Entity<Studio>, window: &mut Window, cx: &mut gpui_kit::App) -> Entity<EffectsPanel> {
        cx.new(|cx| {
            let mut subs = Vec::new();
            subs.push(cx.observe(studio, |this: &mut EffectsPanel, studio, cx| {
                let seen = {
                    let s = studio.read(cx);
                    (s.state.id.clone(), s.editor.dirty(), s.creating().is_some(), s.sessions.rev(), s.reveal_gen)
                };
                if seen != this.seen {
                    this.seen = seen;
                    cx.notify();
                }
            }));
            let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search effects"));
            subs.push(cx.subscribe_in(&search, window, |this: &mut EffectsPanel, state, ev: &InputEvent, _, cx| match ev {
                InputEvent::Change => {
                    this.query = state.read(cx).value().to_string();
                    cx.notify();
                }
                // Enter opens the first match
                InputEvent::PressEnter { .. } => {
                    let first = {
                        let s = this.studio.read(cx);
                        group(&s.entries, &this.query).first().and_then(|g| g.entries.first()).map(|e| e.id.clone())
                    };
                    if let Some(id) = first {
                        this.studio.update(cx, |s, cx| s.open(&id, cx));
                    }
                }
                _ => {}
            }));
            EffectsPanel { studio: studio.clone(), search, query: String::new(), scroll: ScrollHandle::new(), seen: (None, false, false, 0, 0), scrolled: 0, focus: cx.focus_handle(), _subs: subs }
        })
    }
}

dock_panel!(EffectsPanel, EffectsPanel::NAME, "Effects");

/// The mark at the right of a row or a folded header, with its tooltip.
fn mark(id: String, sym: Symbol, cx: &App) -> Option<AnyElement> {
    let c = cx.theme().colors;
    let tip = sym.tooltip()?;
    let glyph: AnyElement = match sym {
        Symbol::None => return None,
        Symbol::Running => Spinner::new().small().into_any_element(),
        Symbol::Unseen => div().size(px(8.)).rounded_full().bg(c.primary).into_any_element(),
        Symbol::UnseenError => div().size(px(8.)).rounded_full().bg(c.danger).into_any_element(),
        Symbol::Stored => Icon::new(IconName::Bot).small().text_color(c.muted_foreground).into_any_element(),
    };
    Some(div().id(id).flex_none().flex().items_center().justify_center().w(px(18.)).child(glyph).tooltip(move |window, cx| Tooltip::new(tip).build(window, cx)).into_any_element())
}

impl Render for EffectsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = cx.theme().colors;
        let (rows, dirty, busy, gen) = {
            let studio = self.studio.read(cx);
            let groups = group(&studio.entries, &self.query);
            let rows = effects_list::rows(&groups, &studio.folds, !self.query.trim().is_empty(), studio.state.id.as_deref(), &studio.sessions.symbols());
            (rows, studio.editor.dirty(), studio.creating().is_some(), studio.reveal_gen)
        };
        // the effect that was just opened comes into view
        if gen != self.scrolled {
            if let Some(i) = effects_list::open_index(&rows) {
                self.scroll.scroll_to_item(i);
            }
            self.scrolled = gen;
        }
        let mut list = div().id("effects-list").size_full().overflow_y_scroll().track_scroll(&self.scroll).flex().flex_col();
        for (i, row) in rows.into_iter().enumerate() {
            let studio = self.studio.clone();
            list = list.child(match row {
                Row::Header { category, count, collapsed, symbol } => {
                    let cat = category.clone();
                    div()
                        .id(("effects-category", i))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .px_2()
                        .py_1p5()
                        .mt_1()
                        .bg(c.muted)
                        .border_b_1()
                        .border_color(c.border)
                        .text_color(c.foreground)
                        .cursor_pointer()
                        .hover(|s| s.bg(c.list_hover))
                        .child(Icon::new(if collapsed { IconName::ChevronRight } else { IconName::ChevronDown }).small())
                        .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_sm().font_semibold().child(category.to_uppercase()))
                        .children(mark(format!("effects-category-mark-{i}"), symbol, cx))
                        .child(div().flex_none().text_xs().text_color(c.muted_foreground).child(count.to_string()))
                        .on_click(move |_, _, cx: &mut App| studio.update(cx, |s, cx| s.toggle_fold(&cat, cx)))
                        .into_any_element()
                }
                Row::Effect { id, name, symbol, open } => {
                    let target = id.clone();
                    let row = div()
                        .id(("effects-row", i))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .pl_6()
                        .pr_2()
                        .py_1()
                        .text_sm()
                        .text_color(c.foreground)
                        .cursor_pointer()
                        .hover(|s| s.bg(c.list_hover))
                        .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(if dirty && open { format!("{name} *") } else { name }))
                        .children(mark(format!("effects-mark-{i}"), symbol, cx))
                        .on_click(move |_, _, cx: &mut App| studio.update(cx, |s, cx| s.open(&target, cx)));
                    if open { row.bg(c.list_active).into_any_element() } else { row.into_any_element() }
                }
            });
        }
        let opener = self.studio.clone();
        let header = div()
            .px_2()
            .py_1()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().flex().flex_row().child(Button::new("new-effect").small().label(NEW_EFFECT).tooltip("Write a scaffold for a new effect with `pixelfx new`").disabled(busy).on_click(move |_, _, cx: &mut App| opener.update(cx, |s, cx| s.open_create_dialog(cx)))))
            .child(Input::new(&self.search).small().cleanable(true));
        div().size_full().flex().flex_col().child(header).child(div().flex_1().min_h(px(0.)).relative().child(list).vertical_scrollbar(&self.scroll))
    }
}
