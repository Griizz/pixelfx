//! The banner above the preview: a build in progress, or what is wrong with the effect.

use crate::state::Banner;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{div, px, App, IntoElement, ParentElement as _, Styled as _};

/// How many compiler errors the banner lists.
const SHOWN_ERRORS: usize = 4;

pub fn banner(b: &Banner, cx: &App) -> impl IntoElement {
    let c = &cx.theme().colors;
    let (bg, fg) = if b.is_error() { (c.danger, c.danger_foreground) } else { (c.secondary, c.secondary_foreground) };
    let mut col = div().w_full().px_3().py_2().bg(bg).text_color(fg).text_sm().flex().flex_col().gap_1().child(b.text());
    if let Banner::BuildFailed { errors } = b {
        for e in errors.iter().skip(1).take(SHOWN_ERRORS - 1) {
            col = col.child(div().text_xs().child(if e.line > 0 { format!("line {}:{}: {}", e.line, e.column, e.message) } else { e.message.clone() }));
        }
        if errors.len() > SHOWN_ERRORS {
            col = col.child(div().text_xs().child(format!("and {} more", errors.len() - SHOWN_ERRORS)));
        }
    }
    col.min_h(px(0.))
}
