//! Wire types of the `omp --mode rpc` protocol, limited to what Studio uses.
//!
//! Parsing is tolerant: unknown fields are ignored and every optional field
//! has a default, so protocol additions do not break the client.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::frame::DEFAULT_MAX_REASSEMBLED;

const DEFAULT_MAX_FRAME: usize = 1024 * 1024;

/// The first frame `omp` writes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ready {
    pub protocol_version: u32,
    pub supported_protocol_versions: Vec<u32>,
    pub max_frame_bytes: usize,
    pub max_reassembled_frame_bytes: usize,
    pub supports_bash_exclude_from_context: bool,
}

impl Default for Ready {
    fn default() -> Self {
        Self {
            protocol_version: 1,
            supported_protocol_versions: Vec::new(),
            max_frame_bytes: DEFAULT_MAX_FRAME,
            max_reassembled_frame_bytes: DEFAULT_MAX_REASSEMBLED,
            supports_bash_exclude_from_context: false,
        }
    }
}

impl Ready {
    /// True when the server offers the lossless `rpc_chunk` transport.
    pub fn supports_v2(&self) -> bool {
        self.protocol_version < 2 && self.supported_protocol_versions.contains(&2)
    }
}

/// A command response (`type: "response"`).
#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(default)]
pub struct Response {
    pub id: Option<String>,
    pub command: String,
    pub success: bool,
    pub data: Value,
    pub error: Option<String>,
    pub code: Option<String>,
}

/// One `message_start` / `message_update` / `message_end` frame.
#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MessageEvent {
    pub message_id: Option<String>,
    /// The whole message (`message_start`, `message_end`) or just `{ role }` (delta projection).
    pub message: Value,
    /// Streaming detail of a `message_update`: `type` (`text_delta`, ...), `delta`, `contentIndex`.
    pub assistant_message_event: Option<Value>,
}

impl MessageEvent {
    /// The appended text of a `text_delta` update.
    pub fn text_delta(&self) -> Option<&str> {
        let e = self.assistant_message_event.as_ref()?;
        if e.get("type")?.as_str()? != "text_delta" {
            return None;
        }
        e.get("delta")?.as_str()
    }
}

/// `tool_execution_start` / `tool_execution_end`. The spec does not pin their
/// fields, so everything beyond the ids stays in `extra`.
#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ToolEvent {
    pub tool_call_id: Option<String>,
    pub tool_name: Option<String>,
    pub is_error: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentEnd {
    pub messages: Vec<Value>,
    /// `messages` is only the tail when the original was elided; this is the original count.
    pub message_count: Option<u64>,
    pub is_terminal: Option<bool>,
    /// `Some(true)` when the agent finished its turn. Older servers omit it: see [`AgentEnd::yielded_turn`].
    pub yielded: Option<bool>,
    pub awaiting_async_work: Option<bool>,
}

impl AgentEnd {
    /// The turn is over for the user: `yielded`, or for old servers a terminal end.
    pub fn yielded_turn(&self) -> bool {
        self.yielded.unwrap_or_else(|| self.is_terminal.unwrap_or(false))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct QueueUpdate {
    pub steering: Vec<String>,
    pub follow_up: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct Notice {
    pub level: String,
    pub message: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PromptStatus {
    Completed,
    Aborted,
    Error,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptError {
    pub message: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub http_status: Option<u16>,
    pub retryable: bool,
    pub code: Option<String>,
}

/// How a `prompt` ended; follows its response, matched by `id`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptResult {
    pub id: Option<String>,
    pub agent_invoked: bool,
    pub status: PromptStatus,
    pub error: Option<PromptError>,
    /// False: background work may still wake the agent; a `session_settled` follows.
    pub session_settled: bool,
}

/// An agent request to run a host tool.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostToolCall {
    /// Pass back to [`Client::host_tool_result`](super::Client::host_tool_result).
    pub id: String,
    #[serde(default)]
    pub tool_call_id: String,
    pub tool_name: String,
    #[serde(default)]
    pub arguments: Value,
    #[serde(skip, default)]
    cancel: CancelToken,
}

impl HostToolCall {
    /// A token that turns true when `omp` cancels this call. Clone it into the worker.
    pub fn cancel_token(&self) -> CancelToken {
        self.cancel.clone()
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }
}

/// `host_tool_cancel`: the call `target_id` is aborted. Its result is no longer wanted.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostToolCancel {
    #[serde(default)]
    pub id: String,
    pub target_id: String,
}

/// Shared flag set by the reader thread when a host tool call is cancelled.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub(crate) fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Everything the reader thread delivers besides command responses.
#[derive(Debug, Clone)]
pub enum Event {
    AgentStart,
    AgentEnd(AgentEnd),
    MessageStart(MessageEvent),
    MessageUpdate(MessageEvent),
    MessageEnd(MessageEvent),
    ToolExecutionStart(ToolEvent),
    ToolExecutionEnd(ToolEvent),
    QueueUpdate(QueueUpdate),
    Notice(Notice),
    PromptResult(PromptResult),
    SessionSettled,
    HostToolCall(HostToolCall),
    HostToolCancel(HostToolCancel),
    /// A response nobody waits for: no `id` (for instance a `parse` failure) or an abandoned request.
    Response(Response),
    /// A well-formed frame of a type this client does not use.
    Other(Value),
    /// A line or chunk sequence that could not be decoded; reading continues.
    FrameError(String),
    /// stdout reached EOF: the process is gone or going. Always the last event.
    Closed,
}

pub(crate) enum Frame {
    Ready(Ready),
    Response(Response),
    Event(Event),
}

fn parse<T: serde::de::DeserializeOwned>(value: Value, what: &str) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| format!("malformed {what} frame: {e}"))
}

/// Sorts a decoded frame by its `type`. Shape errors become [`Event::FrameError`].
pub(crate) fn classify(value: Value) -> Frame {
    let kind = value.get("type").and_then(Value::as_str).unwrap_or("").to_owned();
    let event = match kind.as_str() {
        "ready" => return parse(value, "ready").map_or_else(|e| Frame::Event(Event::FrameError(e)), Frame::Ready),
        "response" => return parse(value, "response").map_or_else(|e| Frame::Event(Event::FrameError(e)), Frame::Response),
        "agent_start" => Ok(Event::AgentStart),
        "agent_end" => parse(value, "agent_end").map(Event::AgentEnd),
        "message_start" => parse(value, "message_start").map(Event::MessageStart),
        "message_update" => parse(value, "message_update").map(Event::MessageUpdate),
        "message_end" => parse(value, "message_end").map(Event::MessageEnd),
        "tool_execution_start" => parse(value, "tool_execution_start").map(Event::ToolExecutionStart),
        "tool_execution_end" => parse(value, "tool_execution_end").map(Event::ToolExecutionEnd),
        "queue_update" => parse(value, "queue_update").map(Event::QueueUpdate),
        "notice" => parse(value, "notice").map(Event::Notice),
        "prompt_result" => parse(value, "prompt_result").map(Event::PromptResult),
        "session_settled" => Ok(Event::SessionSettled),
        "host_tool_call" => parse(value, "host_tool_call").map(Event::HostToolCall),
        "host_tool_cancel" => parse(value, "host_tool_cancel").map(Event::HostToolCancel),
        _ => Ok(Event::Other(value)),
    };
    Frame::Event(event.unwrap_or_else(Event::FrameError))
}

/// A content block of a host tool result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Content {
    Text { text: String },
    Image {
        #[serde(rename = "mimeType")]
        mime_type: String,
        /// Base64.
        data: String,
    },
}

impl Content {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text { text: text.into() }
    }
}

/// An image attached to a `prompt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageContent {
    pub mime_type: String,
    /// Base64.
    pub data: String,
}

impl ImageContent {
    pub(crate) fn to_json(&self) -> Value {
        serde_json::json!({ "type": "image", "mimeType": self.mime_type, "data": self.data })
    }
}

/// The outcome Studio returns for a host tool call.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HostToolResult {
    pub content: Vec<Content>,
    /// Rejects the call; the text content becomes the agent's tool error.
    pub is_error: bool,
}

impl HostToolResult {
    pub fn text(text: impl Into<String>) -> Self {
        Self { content: vec![Content::text(text)], is_error: false }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self { content: vec![Content::text(text)], is_error: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LoadMode {
    Essential,
    Discoverable,
}

/// A tool Studio serves, registered with `set_host_tools`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostToolDef {
    pub name: String,
    pub label: String,
    pub description: String,
    /// JSON Schema of the arguments.
    pub parameters: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    /// Host tools default to `discoverable` on the server; `Essential` keeps them in the prompt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_mode: Option<LoadMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reads_skill_uris: Option<bool>,
}

impl HostToolDef {
    pub fn new(
        name: impl Into<String>,
        label: impl Into<String>,
        description: impl Into<String>,
        parameters: Value,
    ) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            description: description.into(),
            parameters,
            hidden: None,
            load_mode: None,
            reads_skill_uris: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct ModelRef {
    pub provider: String,
    pub id: String,
    pub name: Option<String>,
}

/// A model of `get_available_models`; the server sends much more, which is dropped.
#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Model {
    pub provider: String,
    pub id: String,
    pub name: Option<String>,
    pub reasoning: bool,
    pub context_window: Option<u64>,
    pub input: Vec<String>,
}

/// A role a model holds, shown as a tag in the picker.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct RoleTag {
    pub role: String,
    pub label: String,
    pub auto: bool,
}

/// One row of `get_model_picker`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelRow {
    pub provider: String,
    pub id: String,
    pub name: Option<String>,
    pub roles: Vec<RoleTag>,
    /// Steps of the thinking slider, for example `["auto","off","low"]`.
    pub thinking: Vec<String>,
    /// The level the session would run this model at.
    pub thinking_level: Option<String>,
    pub over_context: bool,
    pub current: bool,
    /// Set on `@` quick-role rows; pass it back to `set_model`.
    pub role: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct ModelPicker {
    pub rows: Vec<ModelRow>,
    /// How many leading rows form the Recent block.
    pub recent: usize,
    pub total: usize,
}

/// The parts of `get_state` Studio reads.
#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub model: Option<ModelRef>,
    pub thinking_level: Option<String>,
    pub is_streaming: bool,
    pub is_compacting: bool,
    pub session_file: Option<String>,
    pub session_id: Option<String>,
    pub message_count: u64,
    pub queued_message_count: u64,
    pub has_pending_async_work: bool,
    pub is_settled: bool,
}

/// `set_event_filter`'s echo.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EventFilter {
    pub events: Option<Vec<String>>,
    /// `None`: an older server ignored `messageUpdates`.
    pub message_updates: Option<String>,
}

/// The acknowledgement of a `prompt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptAck {
    /// The request id; the later [`PromptResult`] carries the same one.
    pub id: String,
    /// `Some(false)`: finished locally, no `prompt_result` follows.
    pub agent_invoked: Option<bool>,
}

impl PromptAck {
    pub fn completed_locally(&self) -> bool {
        self.agent_invoked == Some(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StreamingBehavior {
    Steer,
    FollowUp,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ready_defaults_and_v2_detection() {
        let r: Ready = serde_json::from_value(json!({
            "type": "ready", "protocolVersion": 1, "supportedProtocolVersions": [1, 2],
            "maxFrameBytes": 1048576, "maxReassembledFrameBytes": 67108864,
            "supportsBashExcludeFromContext": true, "future": 7,
        }))
        .unwrap();
        assert!(r.supports_v2() && r.supports_bash_exclude_from_context);
        let bare: Ready = serde_json::from_value(json!({"type": "ready"})).unwrap();
        assert!(!bare.supports_v2());
        assert_eq!(bare.max_reassembled_frame_bytes, DEFAULT_MAX_REASSEMBLED);
        let only_v1: Ready = serde_json::from_value(json!({"protocolVersion": 1, "supportedProtocolVersions": [1]})).unwrap();
        assert!(!only_v1.supports_v2());
    }

    #[test]
    fn classifies_known_unknown_and_malformed_frames() {
        let f = |v: Value| classify(v);
        assert!(matches!(f(json!({"type":"agent_start"})), Frame::Event(Event::AgentStart)));
        assert!(matches!(f(json!({"type":"session_settled"})), Frame::Event(Event::SessionSettled)));
        let Frame::Event(Event::Other(v)) = f(json!({"type":"live_phase","phase":"x"})) else { panic!() };
        assert_eq!(v["phase"], "x");
        let Frame::Response(r) = f(json!({"id":"a","type":"response","command":"get_state","success":true,"data":{"k":1}})) else {
            panic!()
        };
        assert_eq!((r.id.as_deref(), r.success, r.data["k"].as_u64()), (Some("a"), true, Some(1)));
        let Frame::Event(Event::FrameError(e)) = f(json!({"type":"host_tool_call","id":"h"})) else { panic!() };
        assert!(e.contains("host_tool_call"), "{e}");
    }

    #[test]
    fn prompt_result_agent_end_and_deltas_parse() {
        let Frame::Event(Event::PromptResult(p)) = classify(json!({
            "type":"prompt_result","id":"r1","agentInvoked":true,"status":"error","sessionSettled":false,
            "error":{"message":"overloaded","retryable":true,"httpStatus":529,"code":"x"},
        })) else {
            panic!()
        };
        assert_eq!(p.status, PromptStatus::Error);
        assert_eq!(p.error.unwrap().http_status, Some(529));
        let Frame::Event(Event::PromptResult(p)) = classify(json!({"type":"prompt_result","status":"later"})) else { panic!() };
        assert_eq!(p.status, PromptStatus::Unknown);

        let Frame::Event(Event::AgentEnd(a)) = classify(json!({"type":"agent_end","messages":[],"isTerminal":true})) else { panic!() };
        assert!(a.yielded_turn());
        let Frame::Event(Event::AgentEnd(a)) =
            classify(json!({"type":"agent_end","isTerminal":true,"yielded":false})) else { panic!() };
        assert!(!a.yielded_turn());

        let Frame::Event(Event::MessageUpdate(m)) = classify(json!({
            "type":"message_update","messageId":"m1","message":{"role":"assistant"},
            "assistantMessageEvent":{"type":"text_delta","delta":"Hi","contentIndex":0},
        })) else {
            panic!()
        };
        assert_eq!(m.text_delta(), Some("Hi"));
    }

    #[test]
    fn host_tool_wire_shapes() {
        let def = HostToolDef::new("echo_host", "Echo", "Echo", json!({"type":"object"}));
        assert_eq!(
            serde_json::to_value(&def).unwrap(),
            json!({"name":"echo_host","label":"Echo","description":"Echo","parameters":{"type":"object"}})
        );
        let def = HostToolDef { load_mode: Some(LoadMode::Essential), hidden: Some(false), ..def };
        let v = serde_json::to_value(&def).unwrap();
        assert_eq!((&v["loadMode"], &v["hidden"]), (&json!("essential"), &json!(false)));
        assert_eq!(
            serde_json::to_value(Content::Image { mime_type: "image/png".into(), data: "AA==".into() }).unwrap(),
            json!({"type":"image","mimeType":"image/png","data":"AA=="})
        );
    }
}
