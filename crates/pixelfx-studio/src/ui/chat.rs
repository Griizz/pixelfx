//! The Chat panel: the conversation with the agent (`omp`), the message box, and what to do when `omp` is missing or
//! has no login. It draws the state of `crate::chat` and passes the clicks to `Studio`; the connection, the turns and
//! the tools the agent calls are handled there.

use super::app::Studio;
use super::dock_panel;
use super::knob::status_lines;
use crate::chat::{format_elapsed, Chat, Connection, Item, ModelChoice, ToolItem, ToolStatus, Turn};
use crate::history::{Entry, Status};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::shimmer::ShimmerText;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IndexPath, Sizable as _};
use gpui_kit::{div, px, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub struct ChatPanel {
    studio: Entity<Studio>,
    /// The effect whose chat the panel shows (always the open one), and that chat.
    effect: Option<String>,
    chat: Chat,
    /// What was typed in the box of an effect the author has left, by effect id.
    drafts: HashMap<String, String>,
    focus: FocusHandle,
    scroller: Entity<MessageScrollerState>,
    input: Entity<TextareaState>,
    /// The model picker, and the models it was made for.
    models: Option<Entity<SelectState<SearchableVec<String>>>>,
    choices: Vec<ModelChoice>,
    /// The transcript the scroller counts rows of: its epoch and length.
    epoch: u64,
    rows: usize,
    _subs: Vec<Subscription>,
    model_sub: Option<Subscription>,
    /// Redraws once a second for the clock of the working line: it exists only while a turn runs.
    ticker: Option<Task<()>>,
}

impl ChatPanel {
    pub const NAME: &'static str = "Chat";

    pub fn new(studio: &Entity<Studio>, window: &mut Window, cx: &mut App) -> Entity<ChatPanel> {
        let (effect, chat) = {
            let s = studio.read(cx);
            (s.state.id.clone(), s.chat().unwrap_or_default())
        };
        cx.new(|cx| {
            let (epoch, rows) = chat.read(|s| (s.epoch(), s.items().len()));
            let scroller = cx.new(|cx| MessageScrollerState::new(rows, cx));
            let input = cx.new(|cx| TextareaState::new(window, cx).placeholder("Ask the agent. Enter sends, Shift+Enter starts a new line.").submit_on_enter(true).auto_grow(1, 6));
            let mut subs = Vec::new();
            subs.push(cx.observe_in(studio, window, |this: &mut ChatPanel, _, window, cx| {
                this.follow(window, cx);
                this.sync_rows(cx);
                cx.notify();
            }));
            subs.push(cx.subscribe_in(&input, window, |this: &mut ChatPanel, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { shift: false, .. } => this.submit(window, cx),
                InputEvent::Change => this.studio.update(cx, |s, cx| {
                    if s.chat_hint.take().is_some() {
                        cx.notify();
                    }
                }),
                _ => {}
            }));
            ChatPanel { studio: studio.clone(), effect, chat, drafts: HashMap::new(), focus: cx.focus_handle(), scroller, input, models: None, choices: Vec::new(), epoch, rows, _subs: subs, model_sub: None, ticker: None }
        })
    }

    /// The panel shows the chat of the open effect: when another effect opens it swaps to that effect's chat (its
    /// transcript, its turn, its model) and its draft, and keeps the draft of the one it leaves.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (now, chat) = {
            let s = self.studio.read(cx);
            (s.state.id.clone(), s.chat())
        };
        let same = now == self.effect && chat.as_ref().is_none_or(|c| c.same_as(&self.chat));
        if same {
            return;
        }
        if let Some(old) = self.effect.take() {
            let typed = self.input.read(cx).value().to_string();
            if typed.is_empty() {
                self.drafts.remove(&old);
            } else {
                self.drafts.insert(old, typed);
            }
        }
        self.chat = chat.unwrap_or_default();
        let draft = now.as_ref().and_then(|id| self.drafts.remove(id)).unwrap_or_default();
        self.input.update(cx, |t, cx| t.set_value(draft, window, cx));
        self.effect = now;
        // the model picker, the clock and the rows are the new chat's
        (self.models, self.model_sub, self.ticker) = (None, None, None);
        self.choices.clear();
        let (epoch, len) = self.chat.update(|s| {
            s.take_dirty();
            (s.epoch(), s.items().len())
        });
        (self.epoch, self.rows) = (epoch, len);
        self.scroller.update(cx, |sc, cx| sc.reset(len, cx));
    }

    /// Tells the scroller which rows are new and which changed, so that only those are measured again.
    fn sync_rows(&mut self, cx: &mut Context<Self>) {
        let (epoch, len, dirty) = self.chat.update(|s| (s.epoch(), s.items().len(), s.take_dirty()));
        let (old_epoch, before) = (self.epoch, self.rows);
        (self.epoch, self.rows) = (epoch, len);
        self.scroller.update(cx, |sc, cx| {
            if epoch != old_epoch {
                // a new session: none of the rows measured are the rows now
                sc.reset(len, cx);
                return;
            }
            if len > before {
                sc.append(len - before, cx);
            }
            if let Some(d) = dirty.filter(|&d| d < before) {
                sc.remeasure_items(d..before, cx);
            }
        });
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        if self.studio.update(cx, |s, cx| s.chat_send(&text, cx)) {
            self.input.update(cx, |t, cx| t.set_value("", window, cx));
        }
    }

    /// The model picker follows the models `omp` offers and the one it runs.
    fn sync_models(&mut self, models: &[ModelChoice], window: &mut Window, cx: &mut Context<Self>) {
        if self.choices != models.iter().map(|m| ModelChoice { current: false, ..m.clone() }).collect::<Vec<_>>() {
            self.choices = models.iter().map(|m| ModelChoice { current: false, ..m.clone() }).collect();
            let labels: Vec<String> = models.iter().map(|m| m.label.clone()).collect();
            let at = models.iter().position(|m| m.current).map(IndexPath::new);
            let state = cx.new(|cx| SelectState::new(SearchableVec::new(labels), at, window, cx));
            let studio = self.studio.clone();
            self.model_sub = Some(cx.subscribe(&state, move |this: &mut ChatPanel, _, ev: &SelectEvent<SearchableVec<String>>, cx| {
                let SelectEvent::Confirm(Some(label)) = ev else { return };
                let Some(m) = this.choices.iter().find(|m| &m.label == label).cloned() else { return };
                if this.chat.read(|s| s.current_model().is_some_and(|c| c.label == m.label)) {
                    return;
                }
                studio.update(cx, |s, cx| s.chat_set_model(&m.provider, &m.id, cx));
            }));
            self.models = Some(state);
        }
        if let (Some(state), Some(now)) = (&self.models, models.iter().find(|m| m.current)) {
            if state.read(cx).selected_value() != Some(&now.label) {
                state.update(cx, |s, cx| s.set_selected_value(&now.label, window, cx));
            }
        }
    }
}

dock_panel!(ChatPanel, ChatPanel::NAME, "Chat");

/// The files an entry changed, for a line of text.
fn changed(e: &Entry) -> String {
    match e.changes.as_slice() {
        [c] => c.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        many => format!("{} files", many.len()),
    }
}

/// One row of the transcript.
fn row(i: usize, item: Item, scroller: &Entity<MessageScrollerState>, chat: &Chat, cx: &App) -> AnyElement {
    let c = cx.theme().colors;
    match item {
        Item::User { text, context, frame } => {
            let mut card = div().p_2().rounded_md().bg(c.secondary).text_color(c.secondary_foreground).flex().flex_col().gap_1().child(div().text_sm().child(text));
            if let Some(ctx) = context {
                card = card.child(div().text_xs().text_color(c.muted_foreground).child(match frame {
                    Some(n) => format!("{ctx} (frame {n} attached)"),
                    None => ctx,
                }));
            }
            card.into_any_element()
        }
        Item::Assistant { text, .. } if text.trim().is_empty() => div().h(px(1.)).into_any_element(),
        Item::Assistant { text, .. } => div().text_sm().text_color(c.foreground).child(TextView::markdown(("chat-msg", i), text)).into_any_element(),
        Item::Notice(text) => div().text_xs().text_color(c.muted_foreground).child(text).into_any_element(),
        Item::Error(text) => div().text_xs().px_2().py_1().rounded_sm().bg(c.secondary).text_color(c.warning).child(text).into_any_element(),
        Item::Tool(t) => tool_row(i, &t, scroller, chat, cx),
    }
}

/// A tool call: one collapsed line (its name and arguments, and how it went); a click opens the arguments and result.
fn tool_row(i: usize, t: &ToolItem, scroller: &Entity<MessageScrollerState>, chat: &Chat, cx: &App) -> AnyElement {
    let c = cx.theme().colors;
    let (state, color) = match t.status {
        ToolStatus::Running => ("running", c.muted_foreground),
        ToolStatus::Done => ("done", c.muted_foreground),
        ToolStatus::Error => ("failed", c.warning),
    };
    let (chat, scroller) = (chat.clone(), scroller.clone());
    let head = div()
        .id(("chat-tool", i))
        .flex()
        .flex_row()
        .gap_2()
        .items_center()
        .text_xs()
        .text_color(c.muted_foreground)
        .cursor_pointer()
        .child(div().flex_none().child(if t.expanded { "v" } else { ">" }))
        .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(t.headline()))
        .child(div().flex_none().text_color(color).child(state))
        .on_click(move |_, _, cx: &mut App| {
            chat.update(|s| s.toggle_tool(i));
            scroller.update(cx, |sc, cx| {
                sc.remeasure_items(i..i + 1, cx);
            });
        });
    let mut col = div().flex().flex_col().gap_1().child(head);
    if t.expanded {
        let args = serde_json::to_string_pretty(&t.args).unwrap_or_default();
        let body = match &t.result {
            Some(r) => format!("{}\n{args}\n\n{r}", t.name),
            None => format!("{}\n{args}", t.name),
        };
        col = col.child(div().px_2().py_1().rounded_sm().bg(c.secondary).text_color(c.secondary_foreground).font_family("monospace").text_xs().child(body));
    }
    col.into_any_element()
}

impl Render for ChatPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow(window, cx);
        let c = cx.theme().colors;
        let (connection, turn, models, empty, broken) = self.chat.read(|s| (s.connection.clone(), s.turn, s.models.clone(), s.items().is_empty(), s.broken.clone()));
        let has_effect = self.effect.is_some();
        let ready = matches!(connection, Connection::Ready { .. });
        // a message can go when there is an effect, its stored conversation can be continued, and omp is running or can be started
        let sendable = has_effect && broken.is_none() && matches!(connection, Connection::Idle | Connection::Ready { .. } | Connection::Exited { .. });
        self.sync_models(&models, window, cx);
        let studio = self.studio.clone();
        let (notice, hint, attach, last, frame) = {
            let s = studio.read(cx);
            (s.notice.clone(), s.chat_hint.clone(), s.attach_frame, s.last_turn(), s.state.playback.frame() + 1)
        };

        // the clock of the working line ticks while a turn runs, and not otherwise
        if turn == Turn::Idle {
            self.ticker = None;
        } else if self.ticker.is_none() {
            self.ticker = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }));
        }
        let working = self.chat.read(|s| s.activity().map(|a| (a, s.turn_elapsed(Instant::now()).map_or_else(String::new, format_elapsed))));
        let working = working.map(|(what, elapsed)| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .text_xs()
                .child(Spinner::new().small())
                .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().child(ShimmerText::new(what).id("chat-working")))
                .child(div().flex_none().text_color(c.muted_foreground).child(elapsed))
        });

        // the header: the model, and a new session
        let mut header = div().flex().flex_row().items_center().gap_2();
        if let (Some(state), true) = (&self.models, ready) {
            header = header.child(div().flex_1().min_w(px(0.)).child(Select::new(state).small()));
        } else {
            header = header.child(div().flex_1().text_xs().text_color(c.muted_foreground).child(match (&connection, &self.effect) {
                (_, None) => "No effect open",
                (Connection::Idle, _) => "omp starts with your first message",
                (Connection::Connecting, _) => "Connecting to omp...",
                (Connection::Ready { .. }, _) => "",
                (Connection::Unavailable(_) | Connection::Exited { .. }, _) => "Not connected",
            }));
        }
        let s2 = studio.clone();
        header = header.child(Button::new("chat-new").small().label("New session").tooltip("Start a new conversation for this effect: the agent forgets the one so far. Other effects keep theirs.").disabled(!has_effect || turn != Turn::Idle || connection == Connection::Connecting).on_click(move |_, _, cx: &mut App| s2.update(cx, |s, cx| s.chat_new_session(cx))));

        // why it is not connected
        let banner = match &connection {
            Connection::Unavailable(u) => Some((u.title(), u.hint())),
            Connection::Exited { code, detail } => Some((format!("omp stopped{}.", code.map_or(String::new(), |c| format!(" (exit code {c})"))), detail.clone())),
            _ => None,
        };
        // the stored conversation of this effect cannot be continued
        let stored = broken.map(|why| {
            let s3 = studio.clone();
            div()
                .p_2()
                .rounded_md()
                .bg(c.secondary)
                .text_color(c.secondary_foreground)
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_sm().child(why))
                .child(div().flex().flex_row().child(Button::new("chat-fresh").small().primary().label("Start a new session").on_click(move |_, _, cx: &mut App| s3.update(cx, |s, cx| s.chat_new_session(cx)))))
        });
        let banner = banner.map(|(title, hint)| {
            let s3 = studio.clone();
            let label = if matches!(connection, Connection::Exited { .. }) { "Reconnect" } else { "Retry" };
            div()
                .p_2()
                .rounded_md()
                .bg(c.secondary)
                .text_color(c.secondary_foreground)
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_sm().child(title))
                .child(div().text_xs().text_color(c.muted_foreground).child(hint))
                .child(div().flex().flex_row().child(Button::new("chat-retry").small().label(label).on_click(move |_, _, cx: &mut App| s3.update(cx, |s, cx| s.chat_connect(cx)))))
        });

        // the transcript
        let transcript = if !has_effect {
            div().p_2().text_xs().text_color(c.muted_foreground).child("Open an effect to talk to the agent about it: each effect has its own chat, and the agent keeps working on an effect while you look at another.").into_any_element()
        } else if empty && sendable {
            div().p_2().text_xs().text_color(c.muted_foreground).child("Ask the agent to change this effect or to make a new one. It sees the open effect and can look at its frames. While it works the editors are read-only, and afterwards the turn can be reverted here.").into_any_element()
        } else {
            let (chat, scroller) = (self.chat.clone(), self.scroller.clone());
            MessageScroller::new("chat-scroller", self.scroller.clone(), move |i, _, cx| match chat.read(|s| s.items().get(i).cloned()) {
                Some(item) => row(i, item, &scroller, &chat, cx),
                None => div().into_any_element(),
            })
            .size_full()
            .into_any_element()
        };

        // "Revert this turn", once the agent is done
        let revert = last.filter(|_| turn == Turn::Idle).and_then(|n| {
            let s = studio.read(cx);
            let h = s.editor.history();
            let entry = h.entry(n)?;
            let status = h.status(n);
            let (a, b) = (studio.clone(), studio.clone());
            let mut bar = div().flex().flex_row().flex_wrap().items_center().gap_2().text_xs().child(div().text_color(c.muted_foreground).child(format!("The last turn changed {}.", changed(entry))));
            bar = bar.child(Button::new("chat-revert").small().label("Revert this turn").tooltip("Put the files back as they were before the turn").disabled(!matches!(status, Some(Status::Revertable))).on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.revert_turn(false, cx))));
            if matches!(status, Some(Status::EditedSince(_))) {
                bar = bar.child(Button::new("chat-revert-force").small().label("Revert anyway").tooltip("The files were edited after the turn; those edits are lost").on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.revert_turn(true, cx))));
            }
            Some(bar)
        });

        // the message box
        let (s4, s5) = (studio.clone(), studio.clone());
        let running = turn != Turn::Idle;
        let send = if running {
            Button::new("chat-stop").small().label(if turn == Turn::Aborting { "Stopping..." } else { "Stop" }).disabled(turn == Turn::Aborting).on_click(move |_, _, cx: &mut App| s4.update(cx, |s, cx| s.chat_abort(cx)))
        } else {
            let this = cx.entity();
            Button::new("chat-send").small().primary().label("Send").disabled(!sendable).on_click(move |_, window, cx: &mut App| this.update(cx, |p, cx| p.submit(window, cx)))
        };
        let composer = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(Textarea::new(&self.input).disabled(!sendable))
            .children(hint.map(|h| div().text_xs().text_color(c.warning).child(h)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(Switch::new("chat-attach").checked(attach).label("Attach current frame").tooltip(format!("Sends only the single frame shown in the preview (frame {frame}) as an image with your message, not the whole animation. The agent can fetch other frames itself.")).on_click(move |v, _, cx: &mut App| s5.update(cx, |s, _| s.attach_frame = *v))))
                    .child(send),
            );

        div()
            .size_full()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .min_h(px(0.))
            .text_color(c.foreground)
            .child(header)
            .children(stored)
            .children(banner)
            .child(div().flex_1().min_h(px(0.)).child(transcript))
            .children(working)
            .children(revert)
            .child(status_lines(None, notice, cx))
            .child(composer)
    }
}
