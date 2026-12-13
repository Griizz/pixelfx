//! The Chat panel without a window: the transcript and connection state ([`ChatState`]) that the panel draws, and the
//! driver ([`Chat`]) that talks to `omp --mode rpc` on its own threads and keeps the state current. The panel only
//! reads the state and calls the driver; nothing here blocks the UI thread.
//!
//! One turn at a time: while the agent works, sending is refused (the panel keeps the text in the box). The turn
//! ends with the `prompt_result` of the prompt that started it, whatever else the agent did.

use crate::describe::{Describer, Request as DescribeRequest};
use crate::host_tools::{self, Limits, StudioState};
use crate::rpc::{CancelToken, Client, Event, HostToolCall, ImageContent, MessageEvent, PromptStatus, RpcError, SpawnConfig};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

/// A tool result is kept (for the expanded row) up to this many characters.
const RESULT_CHARS: usize = 6000;
/// The collapsed tool row shows this much of the arguments.
const SUMMARY_CHARS: usize = 90;
/// Models of the picker the panel offers.
const PICKER_ROWS: u32 = 60;

// ---------------------------------------------------------------------------------------------------------
// The state

#[derive(Clone, Debug, PartialEq)]
pub enum Connection {
    /// No `omp` runs for this chat: it starts with the first message (and again with the next one after Studio closed
    /// an idle process of an effect the author left).
    Idle,
    Connecting,
    Ready {
        /// `omp --version`, when it could be read.
        version: Option<String>,
    },
    Unavailable(Unavailable),
    /// The process ended: a crash, or Studio closed it.
    Exited { code: Option<i32>, detail: String },
}

/// Why the chat cannot start, with what the author does about it.
#[derive(Clone, Debug, PartialEq)]
pub enum Unavailable {
    MissingBinary { program: String },
    /// `omp` has no login, API key or default model.
    NoLogin { detail: String },
    Failed { detail: String },
}

impl Unavailable {
    pub fn title(&self) -> String {
        match self {
            Unavailable::MissingBinary { program } => format!("`{program}` was not found."),
            Unavailable::NoLogin { .. } => "omp has no login.".to_string(),
            Unavailable::Failed { .. } => "omp did not start.".to_string(),
        }
    }

    pub fn hint(&self) -> String {
        match self {
            Unavailable::MissingBinary { program } => format!("Install omp so that `{program}` is on the PATH, then choose Retry. Studio works without it."),
            Unavailable::NoLogin { detail } => format!("Run `omp` in a terminal and use /login (or set an API key), then choose Retry.\n{detail}"),
            Unavailable::Failed { detail } => detail.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Idle,
    Running,
    /// Stop was pressed; the turn ends when `omp` says so.
    Aborting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnEnd {
    Completed,
    Aborted,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStatus {
    Running,
    Done,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolItem {
    pub id: String,
    pub name: String,
    pub args: Value,
    pub status: ToolStatus,
    /// The text of the result (pictures as `[image]`), cut at [`RESULT_CHARS`].
    pub result: Option<String>,
    pub expanded: bool,
    /// What the call says it is for (the `i` argument of `omp`'s tools), shown until the sentence arrives.
    pub intent: Option<String>,
    /// The one sentence the describer wrote for the row.
    pub description: Option<String>,
}

impl ToolItem {
    /// A call that has just started.
    pub fn started(id: &str, name: &str, args: Value) -> ToolItem {
        let intent = args.get("i").and_then(Value::as_str).map(|i| shorten(i.trim(), SUMMARY_CHARS)).filter(|i| !i.is_empty());
        ToolItem { id: id.to_string(), name: name.to_string(), args, status: ToolStatus::Running, result: None, expanded: false, intent, description: None }
    }

    /// The collapsed row's line: the described sentence; until it arrives the call's own intent, else its name and
    /// summary.
    pub fn headline(&self) -> String {
        if let Some(d) = &self.description {
            return d.clone();
        }
        if let Some(i) = &self.intent {
            return i.clone();
        }
        let s = self.summary();
        if s.is_empty() {
            self.name.clone()
        } else {
            format!("{} {s}", self.name)
        }
    }

    /// The collapsed row's text: the one string an argument object holds, else the compact JSON, shortened.
    pub fn summary(&self) -> String {
        let text = match self.args.as_object().filter(|o| o.len() == 1).and_then(|o| o.values().next()).and_then(Value::as_str) {
            Some(s) => s.to_string(),
            None if self.args.as_object().is_some_and(|o| o.is_empty()) || self.args.is_null() => String::new(),
            None => self.args.to_string(),
        };
        shorten(&text.replace('\n', " "), SUMMARY_CHARS)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// What the author typed, the Studio context line sent with it (shown muted) and the number of the frame that
    /// went along as a picture.
    User { text: String, context: Option<String>, frame: Option<usize> },
    Assistant { id: String, text: String, done: bool },
    Tool(ToolItem),
    Notice(String),
    Error(String),
}

/// A model the picker offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelChoice {
    pub provider: String,
    pub id: String,
    /// `provider/id`, what the picker shows.
    pub label: String,
    pub current: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The text is empty.
    Empty,
    NotReady,
    /// A turn is running.
    Busy,
    /// The stored conversation cannot be continued: the author starts a new session.
    Broken,
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SendError::Empty => "Type a message first.",
            SendError::NotReady => "The agent is not connected.",
            SendError::Busy => "The agent is still working: wait for it, or press Stop.",
            SendError::Broken => "The stored conversation cannot be continued: start a new session.",
        })
    }
}

/// Everything the panel draws.
pub struct ChatState {
    pub connection: Connection,
    pub turn: Turn,
    items: Vec<Item>,
    by_message: HashMap<String, usize>,
    by_tool: HashMap<String, usize>,
    /// The assistant message being streamed.
    open_assistant: Option<usize>,
    /// The turn was started by a prompt of ours (its `prompt_result` ends it), as against `omp` waking on its own.
    prompted: bool,
    pub models: Vec<ModelChoice>,
    /// Changes with every change of the state.
    rev: u64,
    /// Changes when the transcript is cleared: rows the panel measured are not the rows now.
    epoch: u64,
    /// The first row changed since [`ChatState::take_dirty`].
    dirty_from: Option<usize>,
    /// Counts the turns that ended, and how the last one did.
    turns_ended: u64,
    last_end: Option<TurnEnd>,
    /// The tools of the current or last turn, in order.
    turn_tools: Vec<String>,
    /// When the running turn began.
    turn_started: Option<Instant>,
    /// The model the describer writes the tool rows' sentences with.
    pub describer_model: Option<String>,
    /// Why the stored conversation of this chat cannot be shown or continued (the panel offers a new session).
    pub broken: Option<String>,
}

impl Default for ChatState {
    fn default() -> Self {
        ChatState {
            connection: Connection::Idle,
            turn: Turn::Idle,
            items: Vec::new(),
            by_message: HashMap::new(),
            by_tool: HashMap::new(),
            open_assistant: None,
            prompted: false,
            models: Vec::new(),
            rev: 0,
            epoch: 0,
            dirty_from: None,
            turns_ended: 0,
            last_end: None,
            turn_tools: Vec::new(),
            turn_started: None,
            describer_model: None,
            broken: None,
        }
    }
}

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// The text of a tool result's content blocks, pictures as `[image]`.
pub(crate) fn result_text(result: Option<&Value>) -> String {
    let Some(blocks) = result.and_then(|r| r.get("content")).and_then(Value::as_array) else { return String::new() };
    let parts: Vec<String> = blocks
        .iter()
        .map(|b| match b.get("type").and_then(Value::as_str) {
            Some("text") => b.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
            Some("image") => "[image]".to_string(),
            _ => String::new(),
        })
        .filter(|s| !s.is_empty())
        .collect();
    shorten(&parts.join("\n"), RESULT_CHARS)
}

/// The text blocks of a finished assistant message.
pub(crate) fn message_text(message: &Value) -> String {
    let Some(blocks) = message.get("content").and_then(Value::as_array) else { return String::new() };
    blocks.iter().filter(|b| b.get("type").and_then(Value::as_str) == Some("text")).filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n\n")
}

pub(crate) fn role(m: &MessageEvent) -> Option<&str> {
    m.message.get("role").and_then(Value::as_str)
}

/// A failure that says the login is what is missing.
pub fn looks_like_no_login(text: &str) -> bool {
    text.contains("No default model selected") || text.contains("No API key") || text.contains("/login")
}

impl ChatState {
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// The first row that changed since the last call (rows from there on are to be drawn again).
    pub fn take_dirty(&mut self) -> Option<usize> {
        self.dirty_from.take()
    }

    pub fn turns_ended(&self) -> u64 {
        self.turns_ended
    }

    pub fn last_end(&self) -> Option<TurnEnd> {
        self.last_end
    }

    /// The tools called in the current or the last turn, in order.
    pub fn turn_tools(&self) -> &[String] {
        &self.turn_tools
    }

    pub fn current_model(&self) -> Option<&ModelChoice> {
        self.models.iter().find(|m| m.current)
    }

    /// The text of the last assistant message.
    pub fn last_assistant_text(&self) -> Option<&str> {
        self.items.iter().rev().find_map(|i| match i {
            Item::Assistant { text, .. } if !text.is_empty() => Some(text.as_str()),
            _ => None,
        })
    }

    fn touch(&mut self, i: usize) {
        self.rev += 1;
        self.dirty_from = Some(self.dirty_from.map_or(i, |d| d.min(i)));
    }

    fn push(&mut self, item: Item) -> usize {
        self.items.push(item);
        let i = self.items.len() - 1;
        self.touch(i);
        i
    }

    pub fn set_connection(&mut self, c: Connection) {
        self.connection = c;
        self.rev += 1;
    }

    pub fn notice(&mut self, text: impl Into<String>) {
        self.push(Item::Notice(text.into()));
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.push(Item::Error(text.into()));
    }

    /// Whether a message could be sent now: the panel asks before it does anything else for a turn.
    pub fn can_send(&self, text: &str) -> Result<(), SendError> {
        if self.broken.is_some() {
            return Err(SendError::Broken);
        }
        // not started (or closed while idle) is fine: the message starts omp
        if matches!(self.connection, Connection::Connecting | Connection::Unavailable(_)) {
            return Err(SendError::NotReady);
        }
        if self.turn != Turn::Idle {
            return Err(SendError::Busy);
        }
        if text.trim().is_empty() {
            return Err(SendError::Empty);
        }
        Ok(())
    }

    /// Starts a turn with the author's message; refused while one runs.
    /// `frame` is the number (as the preview shows it, from 1) of the frame that goes with the message as a picture.
    pub fn send(&mut self, text: &str, context: Option<String>, frame: Option<usize>) -> Result<(), SendError> {
        self.can_send(text)?;
        self.push(Item::User { text: text.to_string(), context, frame });
        self.turn = Turn::Running;
        self.turn_started = Some(Instant::now());
        self.prompted = true;
        self.turn_tools.clear();
        Ok(())
    }

    /// What the agent is doing, for the line under the transcript while a turn runs: the running tool call's line, else
    /// "Writing..." while a message streams, else "Thinking...". `None` when no turn runs.
    pub fn activity(&self) -> Option<String> {
        match self.turn {
            Turn::Idle => None,
            Turn::Aborting => Some("Stopping...".into()),
            Turn::Running => {
                let running = self.items.iter().rev().find_map(|i| match i {
                    Item::Tool(t) if t.status == ToolStatus::Running => Some(t.headline()),
                    _ => None,
                });
                let writing = self.open_assistant.is_some_and(|i| matches!(self.items.get(i), Some(Item::Assistant { text, .. }) if !text.is_empty()));
                Some(running.unwrap_or_else(|| if writing { "Writing...".into() } else { "Thinking...".into() }))
            }
        }
    }

    /// How long the running turn has gone on at `now`.
    pub fn turn_elapsed(&self, now: Instant) -> Option<Duration> {
        self.turn_started.filter(|_| self.turn != Turn::Idle).map(|t| now.saturating_duration_since(t))
    }

    /// Stop was pressed.
    pub fn abort(&mut self) {
        if self.turn == Turn::Running {
            self.turn = Turn::Aborting;
            self.rev += 1;
        }
    }

    /// The transcript starts over (a new session).
    pub fn clear(&mut self) {
        self.items.clear();
        self.by_message.clear();
        self.by_tool.clear();
        self.open_assistant = None;
        self.turn_tools.clear();
        self.last_end = None;
        self.broken = None;
        self.epoch += 1;
        self.rev += 1;
        self.dirty_from = Some(0);
    }

    /// The transcript of a stored session, in place of whatever the chat held; `last_end` is how its last turn ended.
    pub fn load(&mut self, items: Vec<Item>, last_end: Option<TurnEnd>) {
        self.clear();
        for (i, item) in items.iter().enumerate() {
            if let Item::Tool(t) = item {
                self.by_tool.insert(t.id.clone(), i);
            }
        }
        self.items = items;
        self.last_end = last_end;
        self.dirty_from = Some(0);
    }

    /// The sentence for the tool call `id`. A call the transcript no longer holds (a new session cleared it) is
    /// ignored.
    pub fn describe(&mut self, id: &str, text: &str) -> bool {
        let Some(&i) = self.by_tool.get(id) else { return false };
        match self.items.get_mut(i) {
            Some(Item::Tool(t)) if t.description.as_deref() != Some(text) => t.description = Some(text.to_string()),
            _ => return false,
        }
        self.touch(i);
        true
    }

    /// The tool calls of the current or last turn, in order.
    pub fn last_turn_tools(&self) -> Vec<&ToolItem> {
        let from = self.items.iter().rposition(|i| matches!(i, Item::User { .. })).map_or(0, |p| p + 1);
        self.items[from..].iter().filter_map(|i| if let Item::Tool(t) = i { Some(t) } else { None }).collect()
    }

    /// How many calls of the last turn have no sentence yet.
    pub fn undescribed_tools(&self) -> usize {
        self.last_turn_tools().iter().filter(|t| t.description.is_none()).count()
    }

    pub fn toggle_tool(&mut self, i: usize) {
        if let Some(Item::Tool(t)) = self.items.get_mut(i) {
            t.expanded = !t.expanded;
            self.touch(i);
        }
    }

    fn assistant(&mut self, id: Option<&str>) -> usize {
        let found = match id {
            Some(id) => self.by_message.get(id).copied(),
            None => self.open_assistant,
        };
        if let Some(i) = found {
            return i;
        }
        let i = self.push(Item::Assistant { id: id.unwrap_or("").to_string(), text: String::new(), done: false });
        if let Some(id) = id {
            self.by_message.insert(id.to_string(), i);
        }
        self.open_assistant = Some(i);
        i
    }

    /// Ends the turn: whatever was still streaming or running is over.
    fn finish_turn(&mut self, end: TurnEnd) -> TurnEnd {
        self.turn = Turn::Idle;
        self.turn_started = None;
        self.prompted = false;
        self.open_assistant = None;
        for i in 0..self.items.len() {
            let stop = match &mut self.items[i] {
                Item::Assistant { done, .. } if !*done => {
                    *done = true;
                    true
                }
                Item::Tool(t) if t.status == ToolStatus::Running => {
                    t.status = ToolStatus::Error;
                    t.result = Some("Interrupted.".into());
                    true
                }
                _ => false,
            };
            if stop {
                self.touch(i);
            }
        }
        self.turns_ended += 1;
        self.last_end = Some(end);
        self.rev += 1;
        end
    }

    /// `omp` could not take the prompt at all.
    pub fn prompt_failed(&mut self, why: &str) -> Option<TurnEnd> {
        if self.turn == Turn::Idle {
            return None;
        }
        self.error(why);
        Some(self.finish_turn(TurnEnd::Failed))
    }

    /// The prompt was a command `omp` ran itself (a slash command): no agent turn, no `prompt_result`.
    pub fn prompt_completed_locally(&mut self) -> Option<TurnEnd> {
        (self.turn != Turn::Idle).then(|| self.finish_turn(TurnEnd::Completed))
    }

    /// Takes in one event of `omp`. Returns how the turn ended, when this event ended it.
    pub fn on_event(&mut self, ev: &Event) -> Option<TurnEnd> {
        match ev {
            Event::AgentStart => {
                if self.turn == Turn::Idle {
                    self.turn = Turn::Running;
                    self.turn_started = Some(Instant::now());
                    self.prompted = false;
                    self.turn_tools.clear();
                    self.rev += 1;
                }
                None
            }
            // a turn that omp started by itself (background work) ends with the agent; ours with its prompt_result
            Event::AgentEnd(a) if !self.prompted && self.turn != Turn::Idle && a.yielded_turn() => Some(self.finish_turn(TurnEnd::Completed)),
            Event::MessageStart(m) if role(m) == Some("assistant") => {
                self.assistant(m.message_id.as_deref());
                None
            }
            Event::MessageUpdate(m) => {
                if let Some(d) = m.text_delta().filter(|d| !d.is_empty()) {
                    if role(m).is_none_or(|r| r == "assistant") {
                        let i = self.assistant(m.message_id.as_deref());
                        if let Item::Assistant { text, .. } = &mut self.items[i] {
                            text.push_str(d);
                        }
                        self.touch(i);
                    }
                }
                None
            }
            Event::MessageEnd(m) if role(m) == Some("assistant") => {
                let i = self.assistant(m.message_id.as_deref());
                let full = message_text(&m.message);
                if let Item::Assistant { text, done, .. } = &mut self.items[i] {
                    // the finished message is the authority over the deltas that built it
                    if !full.is_empty() && *text != full {
                        *text = full;
                    }
                    *done = true;
                }
                self.open_assistant = None;
                self.touch(i);
                None
            }
            Event::ToolExecutionStart(t) => {
                let (Some(id), Some(name)) = (t.tool_call_id.as_deref(), t.tool_name.as_deref()) else { return None };
                self.turn_tools.push(name.to_string());
                let i = self.push(Item::Tool(ToolItem::started(id, name, t.extra.get("args").cloned().unwrap_or(Value::Null))));
                self.by_tool.insert(id.to_string(), i);
                None
            }
            Event::ToolExecutionEnd(t) => {
                let &i = t.tool_call_id.as_deref().and_then(|id| self.by_tool.get(id))?;
                if let Item::Tool(tool) = &mut self.items[i] {
                    tool.status = if t.is_error == Some(true) { ToolStatus::Error } else { ToolStatus::Done };
                    tool.result = Some(result_text(t.extra.get("result"))).filter(|r| !r.is_empty());
                }
                self.touch(i);
                None
            }
            Event::Notice(n) => {
                if n.level == "error" {
                    self.error(n.message.clone());
                } else {
                    self.notice(n.message.clone());
                }
                None
            }
            Event::FrameError(e) => {
                self.notice(format!("omp sent something Studio could not read: {e}"));
                None
            }
            Event::PromptResult(p) if self.turn != Turn::Idle && self.prompted => {
                match p.status {
                    PromptStatus::Aborted => self.notice("Stopped."),
                    PromptStatus::Error => {
                        let msg = p.error.as_ref().map_or("The agent failed.", |e| e.message.as_str()).trim().to_string();
                        let hint = if looks_like_no_login(&msg) { "\nRun `omp` in a terminal and use /login (or set an API key), then try again." } else { "" };
                        self.error(format!("{msg}{hint}"));
                    }
                    PromptStatus::Completed | PromptStatus::Unknown => {}
                }
                Some(self.finish_turn(match p.status {
                    PromptStatus::Aborted => TurnEnd::Aborted,
                    PromptStatus::Error => TurnEnd::Failed,
                    PromptStatus::Completed | PromptStatus::Unknown => TurnEnd::Completed,
                }))
            }
            Event::Closed if self.turn != Turn::Idle => {
                self.error("omp stopped while the agent was working.");
                Some(self.finish_turn(TurnEnd::Failed))
            }
            _ => None,
        }
    }

    /// The transcript as short lines, for the script's `status`.
    pub fn transcript_lines(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|i| match i {
                Item::User { text, .. } => format!("user: {}", shorten(&text.replace('\n', " "), 80)),
                Item::Assistant { text, .. } => format!("assistant: {}", shorten(&text.replace('\n', " "), 80)),
                Item::Tool(t) => format!("tool {} {:?}", t.name, t.status),
                Item::Notice(t) => format!("notice: {}", shorten(&t.replace('\n', " "), 80)),
                Item::Error(t) => format!("error: {}", shorten(&t.replace('\n', " "), 80)),
            })
            .collect()
    }

    /// One line on the chat, for the script's `status`.
    pub fn status_line(&self) -> String {
        let last = self.last_assistant_text().map(|t| shorten(&t.replace('\n', " "), 120));
        format!("connection {:?}, turn {:?}, {} items, {} turns ended (last {:?}), tools of the last turn {:?}, last assistant text {:?}", self.connection, self.turn, self.items.len(), self.turns_ended, self.last_end, self.turn_tools, last)
    }
}

// ---------------------------------------------------------------------------------------------------------
// The driver

/// What the panel shares with the threads that talk to `omp`.
struct Shared {
    state: Mutex<ChatState>,
    changed: Condvar,
    client: Mutex<Option<Client>>,
    /// A message that waits for the process that is starting to be ready.
    pending: Mutex<Option<Pending>>,
    /// Counts the processes Studio let go on purpose: the thread of a released process leaves the state alone.
    generation: AtomicU64,
}

struct Pending {
    message: String,
    images: Vec<ImageContent>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, ChatState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn update<R>(&self, f: impl FnOnce(&mut ChatState) -> R) -> R {
        let r = f(&mut self.lock());
        self.changed.notify_all();
        r
    }

    fn client(&self) -> Option<Client> {
        self.client.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    fn take_pending(&self) -> Option<Pending> {
        self.pending.lock().unwrap_or_else(|p| p.into_inner()).take()
    }

    /// The process could not be started: a message that waited for it fails with it.
    fn unavailable(&self, u: Unavailable) {
        let waiting = self.take_pending().is_some();
        self.update(|s| {
            if waiting {
                s.prompt_failed(&u.title());
            }
            s.set_connection(Connection::Unavailable(u));
        });
    }
}

/// How to start `omp`.
pub struct Launch {
    pub config: SpawnConfig,
    /// Run `<program> --version` to show the version.
    pub probe_version: bool,
    /// Writes a sentence for each tool call (one for all the chats); `None`: the rows keep their placeholders.
    pub describer: Option<Arc<Describer>>,
    /// What the describer is told this chat is called (the effect), to bring a sentence back to its row.
    pub scope: String,
}

/// Everything a chat needs to start its `omp`.
pub struct Start {
    pub launch: Launch,
    pub host: Arc<dyn StudioState>,
    pub limits: Limits,
}

/// The chat: its state, and the threads behind it.
#[derive(Clone)]
pub struct Chat {
    shared: Arc<Shared>,
}

impl Default for Chat {
    fn default() -> Self {
        Self::new()
    }
}

fn omp_version(program: &OsStr) -> Option<String> {
    let out = std::process::Command::new(program).arg("--version").output().ok().filter(|o| o.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Some(text.strip_prefix("omp/").map_or(text.clone(), str::to_string)).filter(|t| !t.is_empty())
}

enum SetupError {
    NoLogin(String),
    Failed(String),
}

impl From<RpcError> for SetupError {
    fn from(e: RpcError) -> Self {
        SetupError::Failed(e.to_string())
    }
}

/// What a connection learned: the models the picker offers.
fn setup(client: &Client) -> Result<Vec<ModelChoice>, SetupError> {
    // the compact message updates: a stream of deltas, not the whole message every time. An old omp ignores it.
    let _ = client.set_event_filter(None, true);
    client.set_host_tools(&host_tools::definitions())?;
    let available = client.get_available_models()?;
    if available.is_empty() {
        return Err(SetupError::NoLogin("omp has no model it can use: no login and no API key.".into()));
    }
    let picker = client.get_model_picker(None, Some(PICKER_ROWS)).unwrap_or_default();
    let choice = |provider: &str, id: &str, current: bool| ModelChoice { provider: provider.to_string(), id: id.to_string(), label: format!("{provider}/{id}"), current };
    let mut models: Vec<ModelChoice> = Vec::new();
    // the Recent block repeats models of the list below it
    for r in picker.rows.iter().filter(|r| r.role.is_none()) {
        match models.iter_mut().find(|m| m.provider == r.provider && m.id == r.id) {
            Some(m) => m.current |= r.current,
            None => models.push(choice(&r.provider, &r.id, r.current)),
        }
    }
    if models.is_empty() {
        models = available.iter().map(|m| choice(&m.provider, &m.id, false)).collect();
    }
    Ok(models)
}

fn start_failure(program: &str, e: &RpcError) -> Unavailable {
    if e.is_missing_binary() {
        return Unavailable::MissingBinary { program: program.to_string() };
    }
    match e {
        RpcError::ExitedBeforeReady { stderr, notices, .. } if looks_like_no_login(stderr) || notices.iter().any(|n| looks_like_no_login(n)) => {
            let text = if stderr.trim().is_empty() { notices.join(" ") } else { stderr.trim().to_string() };
            Unavailable::NoLogin { detail: shorten(text.lines().next().unwrap_or(""), 300) }
        }
        other => Unavailable::Failed { detail: other.to_string() },
    }
}

impl Chat {
    pub fn new() -> Chat {
        Chat { shared: Arc::new(Shared { state: Mutex::new(ChatState::default()), changed: Condvar::new(), client: Mutex::new(None), pending: Mutex::new(None), generation: AtomicU64::new(0) }) }
    }

    pub fn read<R>(&self, f: impl FnOnce(&ChatState) -> R) -> R {
        f(&self.shared.lock())
    }

    /// Changes the state from the panel (a tool row toggled, the model chosen).
    pub fn update<R>(&self, f: impl FnOnce(&mut ChatState) -> R) -> R {
        self.shared.update(f)
    }

    /// Waits until `pred` holds of the state; false at the timeout. For scripts and tests.
    pub fn wait_for(&self, timeout: Duration, mut pred: impl FnMut(&ChatState) -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        let mut g = self.shared.lock();
        loop {
            if pred(&g) {
                return true;
            }
            let Some(left) = deadline.checked_duration_since(Instant::now()) else { return false };
            g = self.shared.changed.wait_timeout(g, left).unwrap_or_else(|p| p.into_inner()).0;
        }
    }

    /// Whether both handles are the same chat.
    pub fn same_as(&self, other: &Chat) -> bool {
        Arc::ptr_eq(&self.shared, &other.shared)
    }

    /// Whether an `omp` process is attached (running, or starting).
    pub fn is_live(&self) -> bool {
        self.read(|s| matches!(s.connection, Connection::Connecting | Connection::Ready { .. }))
    }

    /// Starts `omp` on its own thread (nothing when it is starting or running). The state says how it went.
    pub fn connect(&self, start: Start) {
        if self.is_live() {
            return;
        }
        self.start(start, None);
    }

    /// Starts the thread of an `omp` process; `pending` is the message that goes as soon as it is ready.
    fn start(&self, start: Start, pending: Option<Pending>) {
        *self.shared.pending.lock().unwrap_or_else(|p| p.into_inner()) = pending;
        self.shared.update(|s| s.set_connection(Connection::Connecting));
        let generation = self.shared.generation.load(Ordering::SeqCst);
        let shared = Arc::clone(&self.shared);
        let spawned = thread::Builder::new().name("omp-chat".into()).spawn(move || run(&shared, generation, start));
        if let Err(e) = spawned {
            self.shared.unavailable(Unavailable::Failed { detail: format!("could not start a thread: {e}") });
        }
    }

    /// Sends the author's message with the Studio context line (and a picture). The text goes into the transcript at
    /// once; the turn follows from `omp`'s events. Without a running `omp` the message starts one (`start`) and goes
    /// when it is ready.
    pub fn send(&self, text: &str, context: Option<String>, attachment: Option<Attachment>, start: Option<Start>) -> Result<(), SendError> {
        let client = self.shared.client();
        if client.is_none() && start.is_none() {
            return Err(SendError::NotReady);
        }
        let frame = attachment.as_ref().map(|a| a.frame);
        self.shared.lock().send(text, context.clone(), frame)?;
        self.shared.changed.notify_all();
        let message = prompt_text(text, context.as_deref(), frame);
        let images: Vec<ImageContent> = attachment.into_iter().map(|a| a.image).collect();
        match (client, start) {
            (Some(client), _) => send_prompt(&self.shared, client, message, images),
            (None, Some(start)) => self.start(start, Some(Pending { message, images })),
            (None, None) => unreachable!("checked above"),
        }
        Ok(())
    }

    /// Stops the turn.
    pub fn abort(&self) {
        let Some(client) = self.shared.client() else { return };
        self.shared.update(ChatState::abort);
        let shared = Arc::clone(&self.shared);
        thread::Builder::new()
            .name("omp-abort".into())
            .spawn(move || {
                if let Err(e) = client.abort() {
                    shared.update(|s| s.notice(format!("Could not stop the agent: {e}")));
                }
            })
            .expect("spawn the abort thread");
    }

    /// The transcript starts over with a note (a new session: the caller has let go of the old one).
    pub fn start_over(&self) {
        self.shared.update(|s| {
            s.clear();
            s.notice("New session: the agent does not remember the conversation before it.");
        });
    }

    /// Chooses the model for the next turns.
    pub fn set_model(&self, provider: &str, id: &str) {
        let Some(client) = self.shared.client() else { return };
        let (provider, id) = (provider.to_string(), id.to_string());
        let shared = Arc::clone(&self.shared);
        thread::Builder::new()
            .name("omp-model".into())
            .spawn(move || match client.set_model(&provider, &id, None) {
                Ok(_) => shared.update(|s| {
                    for m in &mut s.models {
                        m.current = m.provider == provider && m.id == id;
                    }
                    s.rev += 1;
                }),
                Err(e) => shared.update(|s| s.error(format!("Could not select {provider}/{id}: {e}"))),
            })
            .expect("spawn the model thread");
    }

    /// Lets go of an idle `omp` process (the author left the effect, or began a new session): it is closed gracefully on
    /// its own thread, the chat goes back to not started, and the next message starts a process again.
    pub fn release(&self) {
        let Some(client) = self.shared.client.lock().unwrap_or_else(|p| p.into_inner()).take() else { return };
        self.shared.generation.fetch_add(1, Ordering::SeqCst);
        self.shared.update(|s| s.set_connection(Connection::Idle));
        let spawned = thread::Builder::new().name("omp-release".into()).spawn(move || {
            let _ = client.close(Duration::from_secs(5));
        });
        if let Err(e) = spawned {
            eprintln!("pixelfx-studio: could not close omp on a thread: {e}");
        }
    }

    /// Closes `omp` (the app is quitting, or the author chose to): the running turn is stopped, then the process is
    /// given `grace` to exit before it is killed. Blocks up to `grace`.
    pub fn close(&self, grace: Duration) {
        let client = self.shared.client.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(c) = client {
            if self.read(|s| s.turn != Turn::Idle) {
                let _ = c.abort();
            }
            c.close(grace);
        }
    }
}

/// Sends a prompt on its own thread: the answer to it comes as events.
fn send_prompt(shared: &Arc<Shared>, client: Client, message: String, images: Vec<ImageContent>) {
    let shared = Arc::clone(shared);
    thread::Builder::new()
        .name("omp-prompt".into())
        .spawn(move || match client.prompt(&message, &images, None) {
            Ok(ack) if ack.completed_locally() => drop(shared.update(|s| s.prompt_completed_locally())),
            Ok(_) => {}
            Err(e) => drop(shared.update(|s| s.prompt_failed(&e.to_string()))),
        })
        .expect("spawn the prompt thread");
}

/// The thread of one `omp` process: start it, set it up, then serve its events until it ends.
fn run(shared: &Arc<Shared>, generation: u64, start: Start) {
    let Start { launch, host, limits } = start;
    let program = launch.config.program.to_string_lossy().into_owned();
    let (describer, scope) = (launch.describer, launch.scope);
    let version = launch.probe_version.then(|| omp_version(&launch.config.program)).flatten();
    let (client, events) = match Client::spawn(launch.config) {
        Ok(p) => p,
        Err(e) => return shared.unavailable(start_failure(&program, &e)),
    };
    let models = match setup(&client) {
        Ok(m) => m,
        Err(e) => {
            client.close(Duration::from_secs(2));
            return shared.unavailable(match e {
                SetupError::NoLogin(detail) => Unavailable::NoLogin { detail },
                SetupError::Failed(detail) => Unavailable::Failed { detail },
            });
        }
    };
    *shared.client.lock().unwrap_or_else(|p| p.into_inner()) = Some(client.clone());
    shared.update(|s| {
        s.models = models;
        s.set_connection(Connection::Ready { version });
    });
    if let Some(p) = shared.take_pending() {
        send_prompt(shared, client.clone(), p.message, p.images);
    }

    let current = || shared.generation.load(Ordering::SeqCst) == generation;
    for ev in events {
        match ev {
            Event::HostToolCall(call) => serve_host_call(&client, &host, &limits, call),
            _ if !current() => {}
            other => {
                if let (Event::ToolExecutionStart(t), Some(d)) = (&other, &describer) {
                    if let (Some(id), Some(name)) = (t.tool_call_id.as_deref(), t.tool_name.as_deref()) {
                        d.request(DescribeRequest { scope: scope.clone(), id: id.to_string(), name: name.to_string(), args: t.extra.get("args").cloned().unwrap_or(Value::Null) });
                    }
                }
                shared.update(|s| s.on_event(&other));
            }
        }
    }

    let exit = client.close(Duration::from_secs(2));
    if !current() {
        return;
    }
    *shared.client.lock().unwrap_or_else(|p| p.into_inner()) = None;
    let detail = client.stderr_tail().lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
    shared.update(|s| s.set_connection(Connection::Exited { code: exit.code, detail }));
}

/// Runs a host tool call on its own thread: it may wait for a build, and `omp` may cancel it.
fn serve_host_call(client: &Client, host: &Arc<dyn StudioState>, limits: &Limits, call: HostToolCall) {
    let (client, host, limits) = (client.clone(), Arc::clone(host), limits.clone());
    let spawned = thread::Builder::new().name("studio-host-tool".into()).spawn(move || {
        let cancel: CancelToken = call.cancel_token();
        let result = host_tools::handle(&*host, &limits, &call.tool_name, &call.arguments, &cancel);
        // a cancelled call is answered too: omp ignores a result it no longer waits for
        let _ = client.host_tool_result(&call.id, &result);
    });
    if let Err(e) = spawned {
        eprintln!("pixelfx-studio: could not serve a host tool call: {e}");
    }
}

/// A picture of one frame that goes with the prompt.
pub struct Attachment {
    pub image: ImageContent,
    /// The frame's number as the preview shows it (from 1).
    pub frame: usize,
}

/// The picture of the shown frame (number `frame`, from 1) as an attachment for the prompt.
pub fn png_attachment(png: &[u8], frame: usize) -> Attachment {
    Attachment { image: ImageContent { mime_type: "image/png".into(), data: STANDARD.encode(png) }, frame }
}

/// What `omp` is sent for a message: the Studio context line (and the note that a frame's picture goes with it), then
/// what the author typed. [`split_prompt`] takes it apart again when a stored session is shown.
pub fn prompt_text(text: &str, context: Option<&str>, frame: Option<usize>) -> String {
    let Some(context) = context else { return text.to_string() };
    match frame {
        Some(n) => format!("{context} A picture of frame {n} is attached.\n\n{text}"),
        None => format!("{context}\n\n{text}"),
    }
}

/// The context line, the author's text and the frame number of a message as [`prompt_text`] made it.
pub fn split_prompt(message: &str) -> (Option<String>, String, Option<usize>) {
    if message.starts_with("Studio context:") {
        if let Some((head, text)) = message.split_once("\n\n") {
            let attached = head.rsplit_once(" A picture of frame ").and_then(|(c, rest)| Some((c, rest.strip_suffix(" is attached.")?.parse::<usize>().ok()?)));
            return match attached {
                Some((context, n)) => (Some(context.to_string()), text.to_string(), Some(n)),
                None => (Some(head.to_string()), text.to_string(), None),
            };
        }
    }
    (None, message.to_string(), None)
}

/// A duration for the working line: `7 s`, `1 min 05 s`.
pub fn format_elapsed(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{} min {:02} s", s / 60, s % 60)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// An event from the frame `omp` writes. (The client's own decoder is exercised by the fake-omp tests.)
    fn ev(v: Value) -> Event {
        fn de<T: serde::de::DeserializeOwned>(v: Value) -> T {
            serde_json::from_value(v).unwrap()
        }
        match v["type"].as_str().unwrap() {
            "agent_start" => Event::AgentStart,
            "agent_end" => Event::AgentEnd(de(v)),
            "message_start" => Event::MessageStart(de(v)),
            "message_update" => Event::MessageUpdate(de(v)),
            "message_end" => Event::MessageEnd(de(v)),
            "tool_execution_start" => Event::ToolExecutionStart(de(v)),
            "tool_execution_end" => Event::ToolExecutionEnd(de(v)),
            "prompt_result" => Event::PromptResult(de(v)),
            "notice" => Event::Notice(de(v)),
            other => panic!("not an event of the test: {other}"),
        }
    }

    fn ready() -> ChatState {
        ChatState { connection: Connection::Ready { version: None }, ..ChatState::default() }
    }

    fn start_msg(id: &str) -> Event {
        ev(json!({"type":"message_start","messageId":id,"message":{"role":"assistant","content":[]}}))
    }

    fn delta(id: &str, d: &str) -> Event {
        ev(json!({"type":"message_update","messageId":id,"message":{"role":"assistant"},"assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":d}}))
    }

    fn end_msg(id: &str, blocks: Value) -> Event {
        ev(json!({"type":"message_end","messageId":id,"message":{"role":"assistant","content":blocks}}))
    }

    fn result(status: &str) -> Event {
        ev(json!({"type":"prompt_result","agentInvoked":true,"status":status,"sessionSettled":true}))
    }

    fn tool_start(id: &str, name: &str, args: Value) -> Event {
        ev(json!({"type":"tool_execution_start","toolCallId":id,"toolName":name,"args":args}))
    }

    fn tool_end(id: &str, name: &str, is_error: bool, content: Value) -> Event {
        ev(json!({"type":"tool_execution_end","toolCallId":id,"toolName":name,"isError":is_error,"result":{"content":content}}))
    }

    fn texts(s: &ChatState) -> Vec<String> {
        s.items()
            .iter()
            .map(|i| match i {
                Item::User { text, .. } => format!("user: {text}"),
                Item::Assistant { text, done, .. } => format!("assistant{}: {text}", if *done { "" } else { " (streaming)" }),
                Item::Tool(t) => format!("tool {} {:?}", t.name, t.status),
                Item::Notice(t) => format!("notice: {t}"),
                Item::Error(t) => format!("error: {t}"),
            })
            .collect()
    }

    #[test]
    fn a_reply_streams_in_order_and_the_finished_message_has_the_last_word() {
        let mut s = ready();
        s.send("hello", Some("Studio context: none.".into()), None).unwrap();
        assert_eq!(s.turn, Turn::Running);
        s.on_event(&ev(json!({"type":"agent_start"})));
        s.on_event(&ev(json!({"type":"message_start","messageId":"u1","message":{"role":"user"}})));
        s.on_event(&start_msg("a1"));
        s.on_event(&delta("a1", "Hel"));
        s.on_event(&delta("a1", "lo "));
        assert_eq!(texts(&s), ["user: hello", "assistant (streaming): Hello "], "the author's own message is not added twice");
        s.on_event(&tool_start("t1", "studio_state", json!({})));
        s.on_event(&end_msg("a1", json!([{"type":"text","text":"Hello there"},{"type":"toolCall","id":"t1","name":"studio_state","arguments":{}}])));
        s.on_event(&tool_end("t1", "studio_state", false, json!([{"type":"text","text":"{}"}])));
        s.on_event(&start_msg("a2"));
        s.on_event(&delta("a2", "Done."));
        s.on_event(&end_msg("a2", json!([{"type":"text","text":"Done."}])));
        assert_eq!(texts(&s), ["user: hello", "assistant: Hello there", "tool studio_state Done", "assistant: Done."]);
        assert_eq!(s.turn, Turn::Running, "the agent ending is not the turn ending: the prompt_result is");
        s.on_event(&ev(json!({"type":"agent_end","messages":[],"yielded":true})));
        assert_eq!(s.turn, Turn::Running);
        assert_eq!(s.on_event(&result("completed")), Some(TurnEnd::Completed));
        assert_eq!((s.turn, s.turns_ended(), s.last_end()), (Turn::Idle, 1, Some(TurnEnd::Completed)));
        assert_eq!(s.turn_tools(), ["studio_state"]);
        assert_eq!(s.last_assistant_text(), Some("Done."));
    }

    #[test]
    fn a_message_of_only_tool_calls_leaves_an_empty_finished_row_for_the_panel_to_skip() {
        let mut s = ready();
        s.send("go", None, None).unwrap();
        s.on_event(&start_msg("a1"));
        s.on_event(&end_msg("a1", json!([{"type":"toolCall","id":"t1","name":"read","arguments":{"path":"x"}}])));
        assert_eq!(s.items()[1], Item::Assistant { id: "a1".into(), text: String::new(), done: true });
        assert_eq!(s.last_assistant_text(), None);
    }

    #[test]
    fn tool_rows_show_running_then_done_or_error_with_the_result_text_and_toggle_open() {
        let mut s = ready();
        s.send("go", None, None).unwrap();
        s.on_event(&tool_start("t1", "read", json!({"path":"skills/pixelfx/SKILL.md"})));
        s.on_event(&tool_start("t2", "studio_frames", json!({"spread":4,"zoom":2})));
        let Item::Tool(t) = &s.items()[1] else { panic!() };
        assert_eq!((t.status, t.summary().as_str()), (ToolStatus::Running, "skills/pixelfx/SKILL.md"));
        let Item::Tool(t2) = &s.items()[2] else { panic!() };
        assert_eq!(t2.summary(), r#"{"spread":4,"zoom":2}"#);
        s.on_event(&tool_end("t2", "studio_frames", true, json!([{"type":"text","text":"No effect is open."},{"type":"image","mimeType":"image/png","data":"AAAA"}])));
        s.on_event(&tool_end("t1", "read", false, json!([{"type":"text","text":"# pixelfx"}])));
        let Item::Tool(t) = &s.items()[1] else { panic!() };
        assert_eq!((t.status, t.result.as_deref(), t.expanded), (ToolStatus::Done, Some("# pixelfx"), false));
        let Item::Tool(t2) = &s.items()[2] else { panic!() };
        assert_eq!((t2.status, t2.result.as_deref()), (ToolStatus::Error, Some("No effect is open.\n[image]")));
        s.take_dirty();
        s.toggle_tool(1);
        let Item::Tool(t) = &s.items()[1] else { panic!() };
        assert!(t.expanded);
        assert_eq!(s.take_dirty(), Some(1), "only the row that was opened is drawn again");
    }

    #[test]
    fn only_the_rows_that_changed_are_reported_dirty() {
        let mut s = ready();
        s.send("go", None, None).unwrap();
        s.on_event(&start_msg("a1"));
        assert_eq!(s.take_dirty(), Some(0), "the user row and the new row are new");
        assert_eq!(s.take_dirty(), None);
        s.on_event(&delta("a1", "x"));
        assert_eq!(s.take_dirty(), Some(1));
        s.on_event(&tool_start("t1", "read", json!({})));
        s.on_event(&delta("a1", "y"));
        assert_eq!(s.take_dirty(), Some(1), "the lowest of the rows that changed");
    }

    #[test]
    fn streaming_appends_in_place_instead_of_copying_the_text_each_time() {
        let mut s = ready();
        s.send("go", None, None).unwrap();
        s.on_event(&start_msg("a1"));
        let mut grown = 0;
        let mut cap = 0;
        for _ in 0..5000 {
            s.on_event(&delta("a1", "word "));
            let Item::Assistant { text, .. } = &s.items()[1] else { panic!() };
            if text.capacity() != cap {
                cap = text.capacity();
                grown += 1;
            }
        }
        assert!(grown < 40, "the buffer reallocated {grown} times for 5000 deltas");
        let Item::Assistant { text, .. } = &s.items()[1] else { panic!() };
        assert_eq!(text.len(), 25_000);
    }

    #[test]
    fn a_failed_prompt_shows_the_error_once_and_ends_the_turn_and_a_missing_login_says_what_to_do() {
        let mut s = ready();
        s.send("go", None, None).unwrap();
        let e = ev(json!({"type":"prompt_result","agentInvoked":false,"status":"error","error":{"message":"No API key found for anthropic.\n\nUse /login, set an API key environment variable","retryable":false},"sessionSettled":true}));
        assert_eq!(s.on_event(&e), Some(TurnEnd::Failed));
        assert_eq!(s.turn, Turn::Idle);
        let Item::Error(t) = &s.items()[1] else { panic!("{:?}", s.items()) };
        assert!(t.starts_with("No API key found for anthropic.") && t.contains("Run `omp` in a terminal and use /login"), "{t}");
        // the legacy error response and a repeated result are not a second error or a second end
        assert_eq!(s.on_event(&e), None);
        assert_eq!(s.items().len(), 2);
        s.send("again", None, None).unwrap();
        assert_eq!(s.turn, Turn::Running);
    }

    #[test]
    fn stop_ends_with_a_notice_and_only_the_prompt_result_returns_to_idle() {
        let mut s = ready();
        s.send("go", None, None).unwrap();
        s.on_event(&start_msg("a1"));
        s.on_event(&delta("a1", "Wor"));
        s.on_event(&tool_start("t1", "bash", json!({"command":"sleep 100"})));
        s.abort();
        assert_eq!(s.turn, Turn::Aborting);
        assert_eq!(s.send("more", None, None), Err(SendError::Busy), "still busy until omp says it stopped");
        assert_eq!(s.on_event(&result("aborted")), Some(TurnEnd::Aborted));
        assert_eq!(texts(&s), ["user: go", "assistant: Wor", "tool bash Error", "notice: Stopped."]);
        let Item::Tool(t) = &s.items()[2] else { panic!() };
        assert_eq!(t.result.as_deref(), Some("Interrupted."));
        assert_eq!(s.turn, Turn::Idle);
    }

    #[test]
    fn sending_while_a_turn_runs_is_refused_and_changes_nothing() {
        let mut s = ready();
        s.send("first", None, None).unwrap();
        s.on_event(&start_msg("a1"));
        let (items, rev) = (s.items().to_vec(), s.rev());
        assert_eq!(s.send("second", None, None), Err(SendError::Busy));
        assert_eq!((s.items(), s.rev(), s.turn), (items.as_slice(), rev, Turn::Running));
        assert_eq!(ready().send("  \n", None, None), Err(SendError::Empty));
        let mut starting = ChatState { connection: Connection::Connecting, ..ChatState::default() };
        assert_eq!(starting.send("x", None, None), Err(SendError::NotReady), "omp is still starting");
    }

    #[test]
    fn a_turn_omp_starts_by_itself_ends_with_the_agent() {
        let mut s = ready();
        s.on_event(&ev(json!({"type":"agent_start"})));
        assert_eq!(s.turn, Turn::Running);
        s.on_event(&start_msg("a1"));
        s.on_event(&end_msg("a1", json!([{"type":"text","text":"A background job finished."}])));
        assert_eq!(s.on_event(&ev(json!({"type":"agent_end","messages":[],"yielded":true}))), Some(TurnEnd::Completed));
        assert_eq!(s.turn, Turn::Idle);
    }

    #[test]
    fn the_process_ending_mid_turn_is_an_error_turn_and_nothing_else_is_reported() {
        let mut s = ready();
        s.send("go", None, None).unwrap();
        s.on_event(&start_msg("a1"));
        s.on_event(&delta("a1", "Part"));
        assert_eq!(s.on_event(&Event::Closed), Some(TurnEnd::Failed));
        assert_eq!(texts(&s), ["user: go", "assistant: Part", "error: omp stopped while the agent was working."]);
        assert_eq!(s.on_event(&Event::Closed), None, "no turn, no second error");
    }

    #[test]
    fn a_new_session_clears_the_transcript_and_tells_the_panel_to_start_over() {
        let mut s = ready();
        s.send("go", None, None).unwrap();
        s.on_event(&start_msg("a1"));
        s.on_event(&result("completed"));
        let epoch = s.epoch();
        s.clear();
        assert!(s.items().is_empty());
        assert_eq!((s.epoch(), s.take_dirty()), (epoch + 1, Some(0)));
        // ids from the old session do not find rows in the new one
        s.on_event(&delta("a1", "late"));
        assert_eq!(texts(&s), ["assistant (streaming): late"]);
    }

    #[test]
    fn notices_of_omp_are_rows_and_errors_are_error_rows() {
        let mut s = ready();
        s.on_event(&ev(json!({"type":"notice","level":"warning","message":"Context is 90% full"})));
        s.on_event(&ev(json!({"type":"notice","level":"error","message":"Could not restore model a/b"})));
        assert_eq!(texts(&s), ["notice: Context is 90% full", "error: Could not restore model a/b"]);
    }

    #[test]
    fn long_tool_arguments_and_results_are_shortened() {
        let t = ToolItem { status: ToolStatus::Done, ..ToolItem::started("t", "bash", json!({"command": "x".repeat(300)})) };
        let s = t.summary();
        assert_eq!(s.chars().count(), SUMMARY_CHARS);
        assert!(s.ends_with('…'));
        let big = json!({"content":[{"type":"text","text":"y".repeat(20_000)}]});
        assert_eq!(result_text(Some(&big)).chars().count(), RESULT_CHARS);
    }

    #[test]
    fn the_line_under_the_transcript_says_what_the_agent_is_doing() {
        let mut s = ready();
        assert_eq!(s.activity(), None, "nothing to show between turns");
        s.send("go", None, None).unwrap();
        assert_eq!(s.activity().as_deref(), Some("Thinking..."));
        s.on_event(&start_msg("a1"));
        assert_eq!(s.activity().as_deref(), Some("Thinking..."), "a message that has no text yet is still thinking");
        s.on_event(&delta("a1", "Let me"));
        assert_eq!(s.activity().as_deref(), Some("Writing..."));
        s.on_event(&end_msg("a1", json!([{"type":"text","text":"Let me look."}])));
        assert_eq!(s.activity().as_deref(), Some("Thinking..."), "the message is finished");
        s.on_event(&tool_start("t1", "read", json!({"path":"a/b.rs"})));
        assert_eq!(s.activity().as_deref(), Some("read a/b.rs"), "a running call: its row's line");
        s.describe("t1", "Reading the torch source.");
        assert_eq!(s.activity().as_deref(), Some("Reading the torch source."), "and the sentence once it is there");
        s.on_event(&tool_start("t2", "grep", json!({"pattern":"x","i":"Searching the effects"})));
        assert_eq!(s.activity().as_deref(), Some("Searching the effects"), "the latest running call");
        s.on_event(&start_msg("a2"));
        s.on_event(&delta("a2", "x"));
        assert_eq!(s.activity().as_deref(), Some("Searching the effects"), "a call that runs wins over the text");
        s.on_event(&tool_end("t2", "grep", false, json!([{"type":"text","text":"ok"}])));
        s.on_event(&tool_end("t1", "read", false, json!([{"type":"text","text":"ok"}])));
        assert_eq!(s.activity().as_deref(), Some("Writing..."));
        s.abort();
        assert_eq!(s.activity().as_deref(), Some("Stopping..."));
        s.on_event(&result("aborted"));
        assert_eq!(s.activity(), None, "it goes with the turn");
    }

    #[test]
    fn the_turn_clock_runs_from_the_send_and_a_turn_omp_starts_has_one_too() {
        let mut s = ready();
        assert_eq!(s.turn_elapsed(Instant::now()), None);
        s.send("go", None, None).unwrap();
        let later = Instant::now() + Duration::from_secs(12);
        assert!(s.turn_elapsed(later).is_some_and(|d| d >= Duration::from_secs(11) && d <= Duration::from_secs(13)));
        s.on_event(&result("completed"));
        assert_eq!(s.turn_elapsed(later), None, "stopped with the turn");
        s.on_event(&ev(json!({"type":"agent_start"})));
        assert!(s.turn_elapsed(Instant::now()).is_some());
        assert_eq!((format_elapsed(Duration::from_millis(12_900)), format_elapsed(Duration::from_secs(65)), format_elapsed(Duration::from_secs(600))), ("12 s".to_string(), "1 min 05 s".to_string(), "10 min 00 s".to_string()));
    }

    #[test]
    fn the_message_keeps_the_number_of_the_frame_that_was_sent_with_it() {
        let mut s = ready();
        s.send("look", None, Some(7)).unwrap();
        s.on_event(&result("completed"));
        s.send("again", None, None).unwrap();
        assert!(matches!(&s.items()[0], Item::User { frame: Some(7), .. }));
        assert!(matches!(&s.items()[1], Item::User { frame: None, .. }));
    }

    #[test]
    fn a_start_failure_names_what_the_author_does() {
        let missing = RpcError::Spawn { program: "omp".into(), source: std::io::Error::from(std::io::ErrorKind::NotFound) };
        assert_eq!(start_failure("omp", &missing), Unavailable::MissingBinary { program: "omp".into() });
        assert!(Unavailable::MissingBinary { program: "omp".into() }.hint().contains("Install omp"));
        let nologin = RpcError::ExitedBeforeReady { code: Some(1), notices: vec![], stderr: "No default model selected. Use /login, set an API key environment variable.\nmore".into() };
        let u = start_failure("omp", &nologin);
        assert_eq!(u, Unavailable::NoLogin { detail: "No default model selected. Use /login, set an API key environment variable.".into() });
        assert!(u.hint().contains("/login"));
        let other = RpcError::ExitedBeforeReady { code: Some(2), notices: vec![], stderr: "panic: whatever".into() };
        assert!(matches!(start_failure("omp", &other), Unavailable::Failed { detail } if detail.contains("panic: whatever")));
    }
}
