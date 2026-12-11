//! The right and bottom panels: the open effect's facts, and the build output.

use super::app::Studio;
use super::dock_panel;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{div, px, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window};

fn fact(label: &str, value: String) -> impl IntoElement {
    div().flex().flex_row().gap_2().text_sm().child(div().w_24().flex_none().child(label.to_string())).child(div().child(value))
}

pub struct InfoPanel {
    studio: Entity<Studio>,
    focus: FocusHandle,
}

impl InfoPanel {
    pub const NAME: &'static str = "Effect";

    pub fn new(studio: &Entity<Studio>, cx: &mut gpui_kit::App) -> Entity<InfoPanel> {
        cx.new(|cx| {
            cx.observe(studio, |_, _, cx| cx.notify()).detach();
            InfoPanel { studio: studio.clone(), focus: cx.focus_handle() }
        })
    }
}

dock_panel!(InfoPanel, InfoPanel::NAME, "Effect");

impl Render for InfoPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = &self.studio.read(cx).state;
        let mut col = div().size_full().p_3().flex().flex_col().gap_1().text_color(cx.theme().colors.foreground);
        let Some(id) = &st.id else {
            return col.child(div().text_sm().text_color(cx.theme().colors.muted_foreground).child("No effect open."));
        };
        col = col.child(div().text_base().pb_2().child(id.clone()));
        if let Some(r) = &st.ready {
            col = col
                .child(fact("name", r.name.clone()))
                .child(fact("kind", format!("{}, {}", if r.loop_ { "loop" } else { "one-shot" }, if r.sim { "sim" } else { "draw-only" })))
                .child(fact("length", format!("{:.2} s, {} frames at {} fps", r.duration, st.playback.frames(), r.fps)))
                .child(fact("canvas", st.canvas().map_or_else(String::new, |[w, h]| format!("{w} x {h} px"))));
            if !st.layers.is_empty() {
                col = col.child(fact("layers", st.layers.join(", ")));
            }
        }
        if let Some(ms) = st.build_ms {
            col = col.child(fact("build", format!("{ms:.0} ms")));
        }
        if let Some(ms) = st.render_ms {
            col = col.child(fact("render", format!("{ms:.1} ms")));
        }
        col
    }
}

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
