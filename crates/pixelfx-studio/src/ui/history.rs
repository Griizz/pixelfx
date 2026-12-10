//! The History panel: what Studio wrote this session, newest first. An entry shows its diff and can be reverted; a
//! file edited since is refused unless forced. The history ends with the session (git is the durable one).

use super::app::Studio;
use super::dock_panel;
use super::knob::status_lines;
use crate::history::{Entry, Status};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::{Diff, DiffFile, DiffState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::{div, px, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window};
use std::time::SystemTime;

pub struct HistoryPanel {
    studio: Entity<Studio>,
    focus: FocusHandle,
    selected: Option<u32>,
    /// The diff of the selected entry, and which entry and how many entries it was made for.
    diff: Option<(u32, Entity<DiffState>)>,
    diff_error: Option<String>,
}

impl HistoryPanel {
    pub const NAME: &'static str = "History";

    pub fn new(studio: &Entity<Studio>, _: &mut Window, cx: &mut App) -> Entity<HistoryPanel> {
        cx.new(|cx| {
            cx.observe(studio, |_, _, cx| cx.notify()).detach();
            HistoryPanel { studio: studio.clone(), focus: cx.focus_handle(), selected: None, diff: None, diff_error: None }
        })
    }

    fn select(&mut self, n: u32, cx: &mut Context<Self>) {
        self.selected = Some(n);
        self.diff = None;
        self.diff_error = None;
        let patches = self.studio.read(cx).editor.history().diff(n);
        match patches {
            Ok(files) => {
                let patch: String = files.iter().map(|f| f.patch.as_str()).collect::<Vec<_>>().join("\n");
                match DiffFile::parse(&patch) {
                    Ok(parsed) => self.diff = Some((n, cx.new(|cx| DiffState::new(parsed, cx)))),
                    Err(e) => self.diff_error = Some(format!("Could not show the diff: {e}")),
                }
            }
            Err(e) => self.diff_error = Some(format!("Could not read the snapshot: {e}")),
        }
        cx.notify();
    }
}

fn ago(t: SystemTime) -> String {
    match SystemTime::now().duration_since(t) {
        Ok(d) if d.as_secs() < 90 => format!("{}s ago", d.as_secs()),
        Ok(d) if d.as_secs() < 5400 => format!("{} min ago", d.as_secs() / 60),
        Ok(d) => format!("{} h ago", d.as_secs() / 3600),
        Err(_) => "just now".to_string(),
    }
}

fn files(e: &Entry) -> String {
    match e.changes.as_slice() {
        [c] => c.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        many => format!("{} files", many.len()),
    }
}

dock_panel!(HistoryPanel, HistoryPanel::NAME, "History");

impl Render for HistoryPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let studio = self.studio.clone();
        let (entries, notice) = {
            let s = studio.read(cx);
            (s.editor.history().entries().iter().rev().cloned().collect::<Vec<Entry>>(), s.notice.clone())
        };
        let c = cx.theme().colors;
        // the entry list may have been shortened by the session ending, or the selection reverted
        if self.selected.is_some_and(|n| !entries.iter().any(|e| e.n == n)) {
            self.selected = None;
            self.diff = None;
        }

        let mut list = div().id("history-list").w(px(300.)).flex_none().h_full().overflow_y_scroll().flex().flex_col().min_h(px(0.));
        if entries.is_empty() {
            list = list.child(div().p_3().text_xs().text_color(c.muted_foreground).child("Nothing written yet. Edits made here appear in this list and can be reverted until Studio closes."));
        }
        for e in &entries {
            let n = e.n;
            let status = studio.read(cx).editor.history().status(n);
            let tag = match &status {
                Some(Status::Reverted) => "reverted",
                Some(Status::EditedSince(_)) => "edited since",
                _ => "",
            };
            let sel = self.selected == Some(n);
            list = list.child(
                div()
                    .id(("history-entry", n as usize))
                    .px_2()
                    .py_1()
                    .flex()
                    .flex_col()
                    .when_selected(sel, c.accent)
                    .child(div().text_sm().child(format!("#{n}  {}", e.label)))
                    .child(div().text_xs().text_color(c.muted_foreground).child(format!("{} - {} {tag}", files(e), ago(e.time))))
                    .on_click(cx.listener(move |this, _, _, cx| this.select(n, cx))),
            );
        }

        let detail = match (self.selected, &self.diff) {
            (Some(n), diff) => {
                let status = studio.read(cx).editor.history().status(n);
                let (a, b) = (studio.clone(), studio.clone());
                let revert = Button::new("revert").small().primary().label("Revert").disabled(!matches!(status, Some(Status::Revertable))).tooltip("Put the files back as they were before this entry").on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.revert(n, false, cx)));
                let mut bar = div().px_2().py_1().flex().flex_row().items_center().gap_2().child(revert);
                if let Some(Status::EditedSince(paths)) = &status {
                    let names = paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ");
                    bar = bar
                        .child(Button::new("force").small().label("Revert anyway").tooltip("The files were edited after this entry; their edits are lost").on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.revert(n, true, cx))))
                        .child(div().text_xs().text_color(c.warning).child(format!("Edited since: {names}")));
                }
                let body = match (diff, &self.diff_error) {
                    (Some((_, state)), _) => div().flex_1().min_h(px(0.)).child(Diff::new(state)).into_any_element(),
                    (None, Some(e)) => div().p_3().text_sm().text_color(c.warning).child(e.clone()).into_any_element(),
                    (None, None) => div().into_any_element(),
                };
                div().flex_1().min_w(px(0.)).h_full().flex().flex_col().child(bar).child(body)
            }
            _ => div().flex_1().p_3().text_sm().text_color(c.muted_foreground).child("Select an entry to see what it changed."),
        };
        div().size_full().flex().flex_col().min_h(px(0.)).child(div().px_2().child(status_lines(None, notice, cx))).child(div().flex_1().min_h(px(0.)).flex().flex_row().child(list).child(detail))
    }
}

/// Selected rows get the accent background.
trait WhenSelected: Sized {
    fn when_selected(self, on: bool, color: gpui_kit::Hsla) -> Self;
}
impl<T: gpui_kit::Styled> WhenSelected for T {
    fn when_selected(mut self, on: bool, color: gpui_kit::Hsla) -> Self {
        if on {
            self = self.bg(color);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::textdiff::unified;
    use gpui_kit::component::diff::DiffFile;

    /// The history shows `textdiff::unified` patches through the kit's `Diff`: its parser must take every shape of them.
    #[test]
    fn the_kits_diff_parser_takes_the_cores_patches() {
        let old = "a\nb\nc\nd\n";
        let new = "a\nB\nc\nd\ne\n";
        for (o, n) in [(Some(old), Some(new)), (None, Some(new)), (Some(old), None)] {
            let patch = unified("crates/x/src/fx/fire/torch.rs", o, n);
            let files = DiffFile::parse(&patch).unwrap_or_else(|e| panic!("{e}: {patch}"));
            assert_eq!(files.len(), 1, "{patch}");
        }
        // two entries' patches are joined into one list
        let two = format!("{}\n{}", unified("a.rs", Some(old), Some(new)), unified("b.rs", None, Some(new)));
        assert_eq!(DiffFile::parse(&two).unwrap().len(), 2, "{two}");
    }
}
