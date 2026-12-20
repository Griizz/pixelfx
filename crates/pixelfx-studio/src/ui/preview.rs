//! The preview panel: controls, banner, the picture, the timeline.

use super::app::Studio;
use super::banner::banner;
use super::controls::controls;
use super::fitbox::fit_overlay;
use super::dock_panel;
use super::tree;
use crate::users_tree::{self, UserRow};
use crate::host_tools::HelperView;
use crate::state::Selection;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{ActiveTheme as _, ElementExt as _, Icon, IconName, Sizable as _, StyledExt as _};
use gpui_kit::{div, img, px, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, ImageSource, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window};

pub struct PreviewPanel {
    studio: Entity<Studio>,
    timeline: Entity<SliderState>,
    focus: FocusHandle,
}

impl PreviewPanel {
    pub const NAME: &'static str = "Preview";

    pub fn new(studio: &Entity<Studio>, window: &mut Window, cx: &mut gpui_kit::App) -> Entity<PreviewPanel> {
        cx.new(|cx| {
            let timeline = cx.new(|_| SliderState::new().min(0.0).max(1.0).step(1.0));
            cx.subscribe(&timeline, {
                let studio = studio.clone();
                move |_: &mut PreviewPanel, _, ev: &SliderEvent, cx| {
                    if let SliderEvent::Change(v) = ev {
                        let frame = v.start().round().max(0.0) as usize;
                        studio.update(cx, |s, cx| s.scrub(frame, cx));
                    }
                }
            })
            .detach();
            // the playhead moves the slider, not only the other way round
            cx.observe_in(studio, window, |this: &mut PreviewPanel, studio, window, cx| {
                let (frame, frames) = {
                    let pb = &studio.read(cx).state.playback;
                    (pb.frame(), pb.frames())
                };
                this.timeline.update(cx, |t, cx| {
                    t.set_max((frames.max(2) - 1) as f32, window, cx);
                    t.set_value(frame as f32, window, cx);
                });
                cx.notify();
            })
            .detach();
            PreviewPanel { studio: studio.clone(), timeline, focus: cx.focus_handle() }
        })
    }
}

dock_panel!(PreviewPanel, PreviewPanel::NAME, "Preview");

impl Render for PreviewPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scale = window.scale_factor();
        let studio_entity = self.studio.clone();
        // a `_lib.rs` or an effect still being written is not previewed
        match self.studio.read(cx).selection.clone() {
            Some(Selection::Helper(lib)) => return helper_list(&self.studio, &lib, cx),
            Some(Selection::Effect(id)) if self.studio.read(cx).is_draft(&id) => return waiting(&self.studio, &id, cx),
            _ => {}
        }
        let pic = studio_entity.update(cx, |s, cx| s.picture(window, cx));
        let studio = self.studio.read(cx);
        let st = &studio.state;
        let zoom = pic.as_ref().map_or_else(|| studio.zoom(scale), |p| p.zoom);
        let dim = st.banner.as_ref().is_some_and(|b| b.is_error());
        let pb = &st.playback;
        let caption = format!("frame {} / {}   {:.2} s", pb.frame() + 1, pb.frames(), pb.time());

        let mut stage = div()
            .id("stage")
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .on_prepaint({
                let studio = studio_entity.clone();
                move |bounds, _, cx| {
                    if studio.read(cx).avail != bounds.size {
                        studio.update(cx, |s, cx| {
                            s.avail = bounds.size;
                            cx.notify();
                        });
                    }
                }
            });
        stage = match pic {
            Some(p) => {
                let overlay = (!dim).then(|| st.fit_view().map(|v| fit_overlay(&studio_entity, &v, &p, cx))).flatten();
                stage.child(div().relative().flex_none().w(px(p.width)).h(px(p.height)).child(img(ImageSource::Render(p.image.clone())).w(px(p.width)).h(px(p.height)).flex_none().object_fit(ObjectFit::Fill).opacity(if dim { 0.4 } else { 1.0 })).children(overlay))
            }
            None if st.id.is_none() => stage.child(div().text_sm().text_color(cx.theme().colors.muted_foreground).child("Pick an effect in the list.")),
            None => stage,
        };

        let mut col = div().size_full().flex().flex_col();
        if st.id.is_some() {
            col = col.child(controls(&studio_entity, st, scale, zoom, cx));
        }
        if let Some(b) = &st.banner {
            col = col.child(banner(b, cx));
        }
        col.child(stage).child(div().w_full().px_3().py_2().flex().flex_row().items_center().gap_3().child(div().flex_1().child(Slider::new(&self.timeline))).child(div().text_sm().w_48().child(caption))).into_any_element()
    }
}

/// What the preview says of a draft (an empty effect file): waiting only while a turn for it runs.
fn waiting(studio: &Entity<Studio>, id: &str, cx: &App) -> AnyElement {
    let s = studio.read(cx);
    let text = if s.sessions.turn_active(id) { format!("Waiting for the agent to write {}", s.draft_rel(id)) } else { format!("{} is an empty draft: describe the effect in the chat and the agent writes it (editing the file in an external editor works too).", s.draft_rel(id)) };
    div().size_full().flex().items_center().justify_center().text_sm().text_color(cx.theme().colors.muted_foreground).child(text).into_any_element()
}

/// The helpers of a `_lib.rs`: name, kind and line, what the item does (its doc comment), and under it the effects
/// that use it as a small tree; a click opens the effect. An effect that reaches the helper only through another
/// helper is marked `via helpers`.
fn helper_list(studio: &Entity<Studio>, lib: &std::path::Path, cx: &App) -> AnyElement {
    let (view, current): (HelperView, bool) = {
        let s = studio.read(cx);
        (s.helper_view(lib), s.helpers.is_current(s.fx_rev))
    };
    let c = cx.theme().colors;
    let mut col = div().id("helper-view").size_full().overflow_y_scroll().p_3().flex().flex_col().gap_4();
    col = col.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(Icon::new(IconName::BookOpen).small().text_color(c.primary))
            .child(div().text_sm().font_family("monospace").child(view.path.clone()))
            .child(div().text_xs().text_color(c.muted_foreground).child(if view.error.is_some() { "helpers unknown".to_string() } else { format!("{} helper{}", view.helpers.len(), if view.helpers.len() == 1 { "" } else { "s" }) })),
    );
    if let Some(e) = &view.error {
        // a file that does not parse has no known helpers or users: never "none", whatever the last map said
        col = col.child(div().text_sm().text_color(c.danger).child(format!("This file does not parse: {e}")));
        let note = if view.last_users.is_empty() { "Its helpers and users are unknown until it parses again.".to_string() } else { format!("Its helpers and current users are unknown until it parses again. Before it broke it was used by {}.", view.last_users.join(", ")) };
        col = col.child(div().text_xs().text_color(c.muted_foreground).child(note));
    }
    if !current {
        col = col.child(div().text_xs().text_color(c.muted_foreground).child("Reading who uses what..."));
    }
    if view.helpers.is_empty() && current && view.error.is_none() {
        col = col.child(div().text_sm().text_color(c.muted_foreground).child("This file defines no helpers."));
    }
    let mut n = 0usize;
    for h in view.helpers {
        let head = div().flex().flex_row().items_baseline().gap_2().child(div().text_sm().font_semibold().font_family("monospace").child(h.name)).child(div().text_xs().text_color(c.muted_foreground).child(format!("{} · line {}", h.kind, h.line)));
        let doc = match h.doc {
            Some(text) => div().text_sm().text_color(c.muted_foreground).child(text),
            None => div().text_sm().italic().text_color(c.muted_foreground).child("No description"),
        };
        let users: Vec<(String, bool)> = h.users.into_iter().map(|u| (u.id, u.direct)).collect();
        let tree = if users.is_empty() {
            div().px_2().py_1().text_xs().text_color(c.muted_foreground).child("No effect uses it.").into_any_element()
        } else {
            let mut t = div().flex().flex_col().py_1();
            for r in users_tree::rows(&users) {
                n += 1;
                t = t.child(match r {
                    UserRow::Folder { name, depth } => tree::row(("helper-user-folder", n), depth, cx)
                        .cursor_default()
                        .hover(|s| s)
                        .text_color(c.foreground)
                        .child(tree::chevron(false, cx))
                        .child(tree::folder_icon(false, cx))
                        .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
                        .into_any_element(),
                    UserRow::Effect { id, name, depth, direct } => {
                        let studio = studio.clone();
                        tree::row(("helper-user", n), depth, cx)
                            .text_color(c.foreground)
                            .child(tree::slot())
                            .child(Icon::new(IconName::FileText).small().text_color(c.muted_foreground))
                            .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
                            .children((!direct).then(|| div().flex_none().text_xs().italic().text_color(c.muted_foreground).child("via helpers")))
                            .on_click(move |_, _, cx: &mut App| studio.update(cx, |s, cx| s.open(&id, cx)))
                            .into_any_element()
                    }
                });
            }
            t.into_any_element()
        };
        let used = div().text_xs().text_color(c.muted_foreground).child("Used by");
        col = col.child(div().flex().flex_col().gap_1p5().child(head).child(doc).child(used).child(div().rounded_md().border_1().border_color(c.border).overflow_hidden().child(tree)));
    }
    col.into_any_element()
}
