//! The Source panel: the effect's file in an editor with Rust highlighting. Save (Ctrl+S, the same action as in the other
//! panels) writes it and a rebuild follows; a
//! build error is marked on its line; a file that changed on disk while the
//! buffer has edits is never overwritten without asking.

use super::app::Studio;
use super::dock_panel;
use super::knob::status_lines;
use crate::state::{Banner, Selection};
use crate::textdiff;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::{Diff, DiffFile, DiffState};
use gpui_kit::base::input::Diagnostic;
use gpui_kit::component::input::{Editor, EditorState, InputEvent, Position};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use std::path::PathBuf;
use gpui_kit::{div, px, App, AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement as _, Render, Styled as _, Window};

pub struct SourcePanel {
    studio: Entity<Studio>,
    focus: FocusHandle,
    editor: Entity<EditorState>,
    seen_source: u64,
    seen_errors: Vec<(usize, usize, String)>,
    /// The `_lib.rs` the editor shows instead of the open effect (read-only), and the tree revision it was read at.
    helper: Option<(PathBuf, u64)>,
    /// The conflict banner's diff (the file on disk against the buffer), when asked for.
    diff: Option<Entity<DiffState>>,
    /// The selected draft's id: the panel shows an empty state naming it instead of the open effect's source.
    draft: Option<String>,
}

impl SourcePanel {
    pub const NAME: &'static str = "Source";

    pub fn new(studio: &Entity<Studio>, window: &mut Window, cx: &mut App) -> Entity<SourcePanel> {
        cx.new(|cx| {
            let editor = cx.new(|cx| EditorState::new(window, cx).language("rust").line_number(true));
            let st = studio.clone();
            cx.subscribe(&editor, move |this: &mut SourcePanel, ed, ev: &InputEvent, cx| {
                // a helper file shown here is not the effect's buffer
                if matches!(ev, InputEvent::Change) && this.helper.is_none() {
                    let text = ed.read(cx).value();
                    st.update(cx, |s, cx| {
                        s.editor.set_buffer(&text);
                        cx.notify();
                    });
                }
            })
            .detach();
            cx.observe_in(studio, window, |this: &mut SourcePanel, _, window, cx| this.sync(window, cx)).detach();
            let mut panel = SourcePanel { studio: studio.clone(), focus: cx.focus_handle(), editor, seen_source: u64::MAX, seen_errors: Vec::new(), helper: None, diff: None, draft: None };
            panel.sync(window, cx);
            panel
        })
    }

    /// Bring the view up to date with the studio: a replaced buffer, the build errors.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // the panel's own content (toolbar, empty states) follows the selection, not only the buffer
        let draft = {
            let s = self.studio.read(cx);
            s.selection_is_draft().then(|| s.selection.as_ref().and_then(|x| x.id()).map(str::to_string)).flatten()
        };
        if draft != self.draft {
            self.draft = draft;
            cx.notify();
        }
        let helper = {
            let s = self.studio.read(cx);
            match &s.selection {
                Some(Selection::Helper(lib)) => Some((lib.clone(), s.fx_rev)),
                _ => None,
            }
        };
        if let Some((lib, rev)) = helper {
            if self.helper.as_ref() != Some(&(lib.clone(), rev)) {
                let text = std::fs::read_to_string(&lib).unwrap_or_else(|e| format!("// could not read {}: {e}\n", lib.display()));
                self.helper = Some((lib, rev));
                self.diff = None;
                self.editor.update(cx, |e, cx| {
                    e.set_value(text, window, cx);
                    if let Some(d) = e.diagnostics_mut() {
                        d.clear();
                    }
                });
            }
            return;
        }
        if self.helper.take().is_some() {
            // the open effect's buffer comes back, and its errors
            self.seen_source = u64::MAX;
            self.seen_errors.clear();
        }
        let (source_gen, buffer, errors) = {
            let s = self.studio.read(cx);
            let errors: Vec<(usize, usize, String)> = match (&s.state.banner, s.editor.path()) {
                (Some(Banner::BuildFailed { errors }), Some(path)) => errors.iter().filter(|e| e.line > 0 && e.file.as_ref().is_none_or(|f| f == path || path.ends_with(f))).map(|e| (e.line, e.column, e.message.clone())).collect(),
                _ => Vec::new(),
            };
            (s.source_gen, s.editor.buffer().map(str::to_string), errors)
        };
        if source_gen != self.seen_source {
            self.seen_source = source_gen;
            self.seen_errors.clear();
            self.diff = None;
            self.editor.update(cx, |e, cx| {
                e.set_value(buffer.clone().unwrap_or_default(), window, cx);
                if let Some(d) = e.diagnostics_mut() {
                    d.clear();
                }
            });
        }
        if errors != self.seen_errors {
            self.seen_errors = errors.clone();
            self.editor.update(cx, |e, cx| {
                if let Some(d) = e.diagnostics_mut() {
                    d.clear();
                    for (line, col, message) in &errors {
                        let (l, c) = (*line as u32 - 1, col.saturating_sub(1) as u32);
                        d.push(Diagnostic::new(Position::new(l, c)..Position::new(l, c + 1), message.clone()));
                    }
                }
                cx.notify();
            });
        }
    }

    fn show_diff(&mut self, cx: &mut Context<Self>) {
        let Some(patch) = self.studio.read(cx).editor.conflict_diff() else { return };
        match DiffFile::parse(&patch) {
            Ok(files) => self.diff = Some(cx.new(|cx| DiffState::new(files, cx))),
            Err(e) => self.studio.update(cx, |s, cx| {
                s.notice = Some(format!("Could not show the difference: {e}"));
                cx.notify();
            }),
        }
        cx.notify();
    }
}

dock_panel!(SourcePanel, SourcePanel::NAME, "Source");

impl Render for SourcePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (has, dirty, conflict, locked, notice, rel, pending) = {
            let s = self.studio.read(cx);
            (s.editor.id().is_some() && (!s.selection_is_draft() || (s.selection.as_ref().and_then(|x| x.id()) == s.editor.id() && (s.editor.dirty() || s.editor.conflict()))), s.editor.dirty(), s.editor.conflict(), s.editor.locked().map(str::to_string), s.notice.clone(), s.editor.id().map(str::to_string), s.selection_is_draft())
        };
        let c = cx.theme().colors;
        let studio = self.studio.clone();
        if let Some((lib, _)) = &self.helper {
            let rel = lib.strip_prefix(&self.studio.read(cx).project.root).unwrap_or(lib).display().to_string();
            let toolbar = div().flex().flex_row().items_center().gap_2().px_2().py_1().child(div().text_xs().text_color(c.muted_foreground).child("read-only")).child(div().flex_1()).child(div().text_xs().text_color(c.muted_foreground).child(rel));
            return div().size_full().flex().flex_col().min_h(px(0.)).child(toolbar).child(div().flex_1().min_h(px(0.)).child(Editor::new(&self.editor).bordered(false).readonly(true).h_full())).into_any_element();
        }
        if !has {
            let text = match (pending, &self.draft) {
                (true, Some(id)) => format!("{} is an empty draft: describe it in the chat, and the agent writes its source.", self.studio.read(cx).draft_rel(id)),
                _ => "No effect open.".to_string(),
            };
            return div().size_full().p_3().text_sm().text_color(c.muted_foreground).child(text).into_any_element();
        }
        let (save, discard) = {
            let (a, b) = (studio.clone(), studio.clone());
            (
                Button::new("save").small().primary().label("Save").tooltip("Ctrl+S: write every pending change into the file").disabled(!dirty || locked.is_some()).on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.save(cx))),
                Button::new("discard").small().label("Discard").tooltip("Drop every pending change").disabled(!dirty).on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.discard(cx))),
            )
        };
        let toolbar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .child(save)
            .child(discard)
            .child(div().text_xs().text_color(if dirty { c.warning } else { c.muted_foreground }).child(if dirty { "unsaved changes" } else { "saved" }))
            .child(div().flex_1())
            .child(div().text_xs().text_color(c.muted_foreground).child(rel.unwrap_or_default()));

        let mut col = div().size_full().flex().flex_col().min_h(px(0.));
        col = col.child(toolbar);
        let status = status_lines(None, notice, cx);
        col = col.child(div().px_2().child(status));
        if conflict {
            let (a, b, d) = (studio.clone(), studio.clone(), cx.entity());
            col = col.child(
                div()
                    .px_2()
                    .py_1()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .bg(c.warning)
                    .text_color(c.warning_foreground)
                    .text_sm()
                    .child(div().flex_1().child("This file changed on disk while you have unsaved changes."))
                    .child(Button::new("reload").small().label("Reload").tooltip("Take the file on disk; your edits are dropped").on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.reload_source(cx))))
                    .child(Button::new("keep").small().label("Keep mine").tooltip("A save writes your edits over the file").on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.keep_source(cx))))
                    .child(Button::new("diff").small().label("Diff").on_click(move |_, _, cx: &mut App| d.update(cx, |p, cx| p.show_diff(cx)))),
            );
        }
        let body = match &self.diff {
            Some(state) if conflict => {
                let close = cx.listener(|this, _, _, cx| {
                    this.diff = None;
                    cx.notify();
                });
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_col()
                    .child(div().px_2().flex().flex_row().items_center().gap_2().text_xs().child("The file on disk (-) against your buffer (+)").child(Button::new("close-diff").small().label("Close").on_click(close)))
                    .child(div().flex_1().min_h(px(0.)).child(Diff::new(state)))
                    .into_any_element()
            }
            _ => div().flex_1().min_h(px(0.)).child(Editor::new(&self.editor).bordered(false).readonly(locked.is_some()).h_full()).into_any_element(),
        };
        let _ = textdiff::unified;
        col.child(body).into_any_element()
    }
}
