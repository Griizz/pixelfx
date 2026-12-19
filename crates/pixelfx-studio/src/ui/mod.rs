//! The GPUI front end (cargo feature `gui`). Everything that can be decided without a window lives in the core
//! (`playback`, `state`, `view`, `catalog`, `layout_file`); these modules draw it and pass the clicks back.

mod app;
mod banner;
mod chat;
mod controls;
mod create;
mod effects;
mod fitbox;
mod fx_controls;
mod history;
mod knob;
mod launcher;
mod output;
mod preview;
mod source;
mod tree;

pub use app::run;

/// The dock plumbing every panel repeats: its name (the key the saved layout uses), its title, its focus handle.
macro_rules! dock_panel {
    ($ty:ty, $name:expr, $title:expr) => {
        impl gpui_kit::base::dock::Panel for $ty {
            fn panel_name(&self) -> &'static str {
                $name
            }
        }
        impl gpui_kit::component::dock::Panel for $ty {
            fn title(&mut self, _: &mut gpui_kit::Window, _: &mut gpui_kit::Context<Self>) -> impl gpui_kit::IntoElement {
                $title
            }
            fn tab_name(&self, _: &gpui_kit::App) -> Option<gpui_kit::SharedString> {
                Some($title.into())
            }
        }
        impl gpui_kit::EventEmitter<gpui_kit::component::dock::PanelEvent> for $ty {}
        impl gpui_kit::Focusable for $ty {
            fn focus_handle(&self, _: &gpui_kit::App) -> gpui_kit::FocusHandle {
                self.focus.clone()
            }
        }
    };
}
pub(crate) use dock_panel;
