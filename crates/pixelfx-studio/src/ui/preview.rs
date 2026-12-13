//! The preview panel: controls, banner, the picture, the timeline.

use super::app::Studio;
use super::banner::banner;
use super::controls::controls;
use super::fitbox::fit_overlay;
use super::dock_panel;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{ActiveTheme as _, ElementExt as _};
use gpui_kit::{div, img, px, AppContext as _, Context, Entity, FocusHandle, ImageSource, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render, Styled as _, StyledImage as _, Window};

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
        col.child(stage).child(div().w_full().px_3().py_2().flex().flex_row().items_center().gap_3().child(div().flex_1().child(Slider::new(&self.timeline))).child(div().text_sm().w_48().child(caption)))
    }
}
