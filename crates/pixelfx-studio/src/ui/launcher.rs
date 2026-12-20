//! The window shown when no project could be opened: why not, a button to pick a game folder, and the projects
//! opened before. A choice starts a Studio for that folder and ends this process.

use crate::projects::{self, Recent};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{div, px, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window};
use std::path::PathBuf;

pub struct Launcher {
    message: Option<String>,
    recents: Vec<Recent>,
    /// Why the last choice did not start a Studio.
    hint: Option<String>,
}

impl Launcher {
    pub fn new(message: Option<String>, recents: Vec<Recent>) -> Launcher {
        Launcher { message, recents, hint: None }
    }

    fn pick(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Open project".into()) });
        cx.spawn(async move |this, cx| {
            match paths.await {
                Ok(Ok(Some(mut chosen))) => {
                    if let Some(dir) = chosen.pop() {
                        this.update(cx, |l, cx| l.open(dir, cx)).ok();
                    }
                }
                Ok(Err(e)) => {
                    this.update(cx, |l, cx| {
                        l.hint = Some(format!("Could not open the folder picker: {e}"));
                        cx.notify();
                    })
                    .ok();
                }
                _ => {}
            }
        })
        .detach();
    }

    fn open(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        match projects::relaunch(&dir) {
            Ok(()) => cx.quit(),
            Err(e) => {
                self.hint = Some(format!("Could not start Studio for {}: {e}", dir.display()));
                cx.notify();
            }
        }
    }
}

impl Render for Launcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = cx.theme().colors;
        let mut card = div().id("launcher-card").w(px(520.)).max_w_full().max_h_full().overflow_y_scroll().p_4().rounded_md().bg(c.secondary).text_color(c.secondary_foreground).flex().flex_col().gap_3().child(div().text_lg().child("pixelfx Studio"));
        if let Some(m) = &self.message {
            card = card.child(div().text_sm().text_color(c.danger).child(m.clone()));
        }
        card = card
            .child(div().text_sm().child("Open a game folder, a Cargo workspace with an effects crate, or the pixelfx repository."))
            .child(div().flex().flex_row().child(Button::new("launcher-open").primary().label("Open project…").on_click(cx.listener(|l, _, _, cx| l.pick(cx)))));
        if let Some(h) = &self.hint {
            card = card.child(div().text_sm().text_color(c.danger).child(h.clone()));
        }
        for (i, r) in self.recents.iter().enumerate() {
            let dir = r.path.clone();
            card = card.child(
                div()
                    .id(("launcher-recent", i))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|s| s.bg(c.list_hover))
                    .flex()
                    .flex_col()
                    .child(div().text_sm().child(r.name.clone()))
                    .child(div().text_xs().text_color(c.muted_foreground).child(r.path.display().to_string()))
                    .on_click(cx.listener(move |l, _, _, cx| l.open(dir.clone(), cx))),
            );
        }
        div().size_full().bg(c.background).flex().justify_center().items_center().child(card)
    }
}
