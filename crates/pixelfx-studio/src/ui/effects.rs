//! The effect list: every effect by category in a scrolling list with a search box. Categories fold; an effect row
//! shows what its chat is doing (see `effects_list` for the rows and `sessions::Symbol` for the marks).

use super::app::Studio;
use super::dock_panel;
use super::tree;
use crate::catalog::matches;
use crate::effects_list::{self, Row, View};
use crate::project::Kind;
use crate::sessions::Symbol;
use crate::state::Selection;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _};
use gpui_kit::{div, px, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Window};

pub struct EffectsPanel {
    studio: Entity<Studio>,
    search: Entity<InputState>,
    query: String,
    scroll: ScrollHandle,
    /// What the list last showed, to redraw only when it changes: the selection, whether the open effect has unsaved
    /// edits, whether an effect is being created, the chats' state, how often an effect was opened, and how many
    /// helper maps were read, and how often the effect files changed.
    seen: (Option<String>, bool, bool, u64, u64, u64, u64),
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
                    (s.chat_key(), s.editor.dirty(), s.creating().is_some(), s.sessions.rev(), s.reveal_gen, s.helpers.gen(), s.fx_rev)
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
                        s.entries.iter().find(|e| matches(&e.id, &this.query)).map(|e| e.id.clone())
                    };
                    if let Some(id) = first {
                        this.studio.update(cx, |s, cx| s.open(&id, cx));
                    }
                }
                _ => {}
            }));
            EffectsPanel { studio: studio.clone(), search, query: String::new(), scroll: ScrollHandle::new(), seen: (None, false, false, 0, 0, 0, 0), scrolled: 0, focus: cx.focus_handle(), _subs: subs }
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
        let (rows, dirty, busy, gen, project_name, project_root, game, selected_lib, fx_dir) = {
            let studio = self.studio.read(cx);
            // the open effect marks the helper files it uses; a helper or a pending effect has no marks
            let open = match &studio.selection {
                Some(Selection::Effect(id)) => Some(id.as_str()),
                _ => None,
            };
            let used = open.map(|id| studio.helpers.map().used_by(id)).unwrap_or_default();
            let rows = effects_list::rows(&studio.tree, &View { folds: &studio.folds, query: &self.query, open, used_by_open: &used, symbols: &studio.sessions.symbols() });
            let selected_lib = match &studio.selection {
                Some(Selection::Helper(p)) => Some(p.clone()),
                _ => None,
            };
            (rows, studio.editor.dirty(), studio.creating().is_some(), studio.reveal_gen, studio.project.name.clone(), studio.project.root.display().to_string(), studio.project.kind == Kind::Game, selected_lib, std::rc::Rc::new(studio.project.fx_dir.clone()))
        };
        // the effect that was just opened comes into view
        if gen != self.scrolled {
            if let Some(i) = effects_list::open_index(&rows) {
                self.scroll.scroll_to_item(i);
            }
            self.scrolled = gen;
        }
        let mut list = div().id("effects-list").size_full().overflow_y_scroll().track_scroll(&self.scroll).flex().flex_col().py_1();
        for (i, row) in rows.into_iter().enumerate() {
            let studio = self.studio.clone();
            list = list.child(match row {
                Row::Folder { path, name, depth, count, collapsed, symbol } => {
                    let folder = std::rc::Rc::new(path);
                    let (menu_studio, menu_folder) = (studio.clone(), folder.clone());
                    tree::row(("effects-category", i), depth, cx)
                        .text_color(c.foreground)
                        .child(tree::chevron(collapsed, cx))
                        .child(tree::folder_icon(collapsed, cx))
                        .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
                        .children(mark(format!("effects-category-mark-{i}"), symbol, cx))
                        .child(div().flex_none().text_xs().text_color(c.muted_foreground).child(count.to_string()))
                        .on_click(move |_, _, cx: &mut App| studio.update(cx, |s, cx| s.toggle_fold(&folder, cx)))
                        .context_menu(move |menu, _, _| tree_menu(menu, &menu_studio, &menu_folder, game, busy, true))
                        .into_any_element()
                }
                Row::Helper { path, depth, used_by_open } => {
                    let used = !used_by_open.is_empty();
                    let selected = selected_lib.as_ref() == Some(&path);
                    let path = std::rc::Rc::new(path);
                    let menu_path = path.clone();
                    let menu_studio = studio.clone();
                    let fx_dir = fx_dir.clone();
                    let mut row = tree::row(("effects-helper", i), depth, cx)
                        .text_color(if selected { c.foreground } else { c.muted_foreground })
                        .child(tree::slot())
                        .child(Icon::new(IconName::BookOpen).small().text_color(if used { c.primary } else { c.muted_foreground }))
                        .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_ellipsis().child("_lib.rs"))
                        .children(used.then(|| div().flex_none().size(px(7.)).rounded_full().bg(c.primary)))
                        .on_click(move |_, _, cx: &mut App| studio.update(cx, |s, cx| s.show_helper(path.as_ref().clone(), cx)));
                    if used {
                        row = row.tooltip(move |window, cx| {
                            let names = used_by_open.clone();
                            Tooltip::element(move |_, cx| {
                                let c = cx.theme().colors;
                                div().flex().flex_col().gap_0p5().child(div().text_xs().text_color(c.muted_foreground).child("Used by the open effect:")).children(names.iter().map(|n| div().text_sm().font_family("monospace").child(n.clone())))
                            })
                            .build(window, cx)
                        });
                    }
                    let row = if selected { row.bg(c.list_active).child(tree::accent_bar(cx)) } else { row };
                    row.context_menu(move |menu, _, _| {
                        let folder = menu_path.parent().and_then(|p| p.strip_prefix(fx_dir.as_ref()).ok()).map_or_else(String::new, |p| p.to_string_lossy().into_owned());
                        tree_menu(menu, &menu_studio, &folder, game, busy, true)
                    })
                    .into_any_element()
                }
                Row::Effect { id, name, depth, symbol, open, draft } => {
                    let id = std::rc::Rc::new(id);
                    let target = id.clone();
                    let menu_studio = studio.clone();
                    let label = if dirty && open { format!("{name} *") } else { name };
                    let icon = Icon::new(IconName::FileText).small().text_color(if open { c.primary } else { c.muted_foreground });
                    let mut text = div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(label);
                    if draft {
                        text = text.italic().text_color(c.muted_foreground);
                    } else if open {
                        text = text.font_semibold();
                    }
                    let row = tree::row(("effects-row", i), depth, cx)
                        .text_color(c.foreground)
                        .child(tree::slot())
                        .child(icon)
                        .child(text)
                        .children(draft.then(|| tree::draft_tag(cx)))
                        .children(mark(format!("effects-mark-{i}"), symbol, cx))
                        .on_click(move |_, _, cx: &mut App| studio.update(cx, |s, cx| s.open(&target, cx)));
                    let row = if open { row.bg(c.list_active).child(tree::accent_bar(cx)) } else { row };
                    row.context_menu(move |menu, _, _| tree_menu(menu, &menu_studio, id.rsplit_once('/').map_or("", |(f, _)| f), game, busy, true)).into_any_element()
                }
            });
        }
        let list_studio = self.studio.clone();
        let list = list.context_menu(move |menu, _, _| tree_menu(menu, &list_studio, "", game, busy, false));
        let picker = self.studio.clone();
        let header = div()
            .px_2()
            .py_1()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("project-name")
                            .flex_1()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_xs()
                            .text_color(c.muted_foreground)
                            .child(project_name)
                            .tooltip(move |window, cx| Tooltip::new(project_root.clone()).build(window, cx)),
                    )
                    .child(Button::new("open-project").small().label("Open project…").on_click(move |_, _, cx: &mut App| picker.update(cx, |s, cx| s.pick_project(cx)))),
            )
            .child(Input::new(&self.search).small().cleanable(true));
        div().size_full().flex().flex_col().child(header).child(div().flex_1().min_h(px(0.)).relative().child(list).vertical_scrollbar(&self.scroll))
    }
}

/// The context menu of a row or of the list's empty space: a new effect in the folder, a new folder in it (a game
/// only). `here` words them for a row; the list's own is not about a folder.
fn tree_menu(menu: PopupMenu, studio: &Entity<Studio>, folder: &str, game: bool, busy: bool, here: bool) -> PopupMenu {
    let (s, f) = (studio.clone(), folder.to_string());
    let target = |f: &str| (!f.is_empty()).then(|| f.to_string());
    let mut menu = menu.item(PopupMenuItem::new(if here { "New effect here…" } else { "New effect…" }).disabled(busy).on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.open_create_dialog_in(target(&f).as_deref(), cx))));
    if game {
        let (s, f) = (studio.clone(), folder.to_string());
        menu = menu.item(PopupMenuItem::new(if here { "New folder here…" } else { "New folder…" }).on_click(move |_, _, cx: &mut App| s.update(cx, |s, cx| s.open_folder_dialog(target(&f).as_deref(), cx))));
    }
    menu
}
