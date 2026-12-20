//! Rows of a file-explorer tree: a fixed height, indentation per depth with a thin guide line under each ancestor's
//! chevron, and the icons. The effects list and the helper view draw their rows with it.

use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::{div, px, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Stateful, Styled as _};

pub const ROW_HEIGHT: f32 = 24.;
const BASE: f32 = 6.;
const INDENT: f32 = 16.;
/// The width of the chevron slot, which files leave empty so their icon lines up with a folder's.
const SLOT: f32 = 16.;

/// A row at `depth` with its guide lines and left padding; the caller adds the content and the click.
pub fn row(id: impl Into<ElementId>, depth: usize, cx: &App) -> Stateful<gpui_kit::Div> {
    let hover = cx.theme().colors.list_hover;
    inert_row(id, depth, cx).cursor_pointer().hover(move |s| s.bg(hover))
}

/// A row like `row` that does not react to the pointer (no hover, default cursor). gpui allows one hover style per element.
pub fn inert_row(id: impl Into<ElementId>, depth: usize, cx: &App) -> Stateful<gpui_kit::Div> {
    let c = cx.theme().colors;
    let mut r = div().id(id).relative().flex().flex_row().items_center().gap_1().h(px(ROW_HEIGHT)).w_full().flex_none().pl(px(BASE + INDENT * depth as f32)).pr_2().text_sm();
    for level in 0..depth {
        r = r.child(div().absolute().top_0().bottom_0().left(px(BASE + INDENT * level as f32 + SLOT / 2.)).w(px(1.)).bg(c.border));
    }
    r
}

/// The left edge of the selected row.
pub fn accent_bar(cx: &App) -> impl IntoElement {
    div().absolute().top_0().bottom_0().left_0().w(px(2.)).bg(cx.theme().colors.primary)
}

/// The chevron of a folder.
pub fn chevron(collapsed: bool, cx: &App) -> impl IntoElement {
    div().flex_none().w(px(SLOT)).flex().items_center().justify_center().child(Icon::new(if collapsed { IconName::ChevronRight } else { IconName::ChevronDown }).small().text_color(cx.theme().colors.muted_foreground))
}

/// The empty chevron slot of a file.
pub fn slot() -> impl IntoElement {
    div().flex_none().w(px(SLOT))
}

pub fn folder_icon(collapsed: bool, cx: &App) -> impl IntoElement {
    Icon::new(if collapsed { IconName::FolderClosed } else { IconName::FolderOpen }).small().text_color(cx.theme().colors.muted_foreground)
}

/// The tag after the name of a draft.
pub fn draft_tag(cx: &App) -> impl IntoElement {
    let c = cx.theme().colors;
    div().flex_none().px_1().rounded_sm().bg(c.muted).text_color(c.muted_foreground).text_size(Pixels::from(10.)).child("draft")
}
