//! The build output panel: the cargo and runner text of the last build.

use super::app::Studio;
use super::dock_panel;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{div, px, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window};

pub struct OutputPanel {
    studio: Entity<Studio>,
    focus: FocusHandle,
}

impl OutputPanel {
    pub const NAME: &'static str = "Build output";

    pub fn new(studio: &Entity<Studio>, _: &mut Window, cx: &mut gpui_kit::App) -> Entity<OutputPanel> {
        cx.new(|cx| {
            cx.observe(studio, |_, _, cx| cx.notify()).detach();
            OutputPanel { studio: studio.clone(), focus: cx.focus_handle() }
        })
    }
}

dock_panel!(OutputPanel, OutputPanel::NAME, "Build output");

impl Render for OutputPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = &self.studio.read(cx).state;
        let text = if st.log.trim().is_empty() { "Nothing to report.".to_string() } else { st.log.clone() };
        div().id("build-output").size_full().overflow_y_scroll().p_2().font_family("monospace").text_xs().text_color(cx.theme().colors.muted_foreground).min_h(px(0.)).child(text)
    }
}
