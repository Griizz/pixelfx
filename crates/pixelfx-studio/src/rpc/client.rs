//! A blocking client for `omp --mode rpc`: process lifecycle, reader thread,
//! request/response correlation, host tools.
//!
//! One reader thread owns stdout for the whole life of the process, also after
//! stdin is closed, as the spec requires. Responses go to the thread waiting on
//! their `id`; everything else goes to the [`Event`] channel returned by
//! [`Client::spawn`]. Dropping the event receiver is harmless: the reader keeps
//! draining.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};

use super::frame::{FrameDecoder, FrameError, LineReader, LineStatus};
use super::types::{
    classify, CancelToken, Content, Event, EventFilter, Frame, HostToolDef, HostToolResult, ImageContent, Model,
    ModelPicker, PromptAck, Ready, Response, State, StreamingBehavior,
};

const NEGOTIATE_ID: &str = "protocol-1";
/// How much of the child's stderr is kept: the end of it, where the reason for an exit is.
pub const STDERR_TAIL: usize = 8 * 1024;

#[derive(Debug)]
pub enum RpcError {
    /// The binary could not be started (missing, not executable, bad cwd).
    Spawn { program: String, source: io::Error },
    Io(io::Error),
    /// The process is gone or stdin is closed.
    Closed,
    /// No answer within the time limit (`what` names the command or the ready frame).
    Timeout { what: String },
    /// The process exited without a `ready` frame; `notices` are the `notice` messages it wrote first and `stderr`
    /// the end of its error output (`omp` explains a missing login there, not in a frame).
    ExitedBeforeReady { code: Option<i32>, notices: Vec<String>, stderr: String },
    /// The server answered `success: false`.
    Command { command: String, message: String, code: Option<String> },
    /// The response data does not have the expected shape.
    Decode { command: String, message: String },
    /// The outgoing frame is larger than the server accepts.
    FrameTooLarge { bytes: usize, limit: usize },
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn { program, source } => write!(f, "cannot start {program}: {source}"),
            Self::Io(e) => write!(f, "i/o error talking to omp: {e}"),
            Self::Closed => f.write_str("omp is not running"),
            Self::Timeout { what } => write!(f, "timed out waiting for {what}"),
            Self::ExitedBeforeReady { code, notices, stderr } => {
                write!(f, "omp exited before it was ready")?;
                if let Some(c) = code {
                    write!(f, " (exit code {c})")?;
                }
                if !notices.is_empty() {
                    write!(f, ": {}", notices.join("; "))?;
                }
                if !stderr.trim().is_empty() {
                    write!(f, ": {}", stderr.trim())?;
                }
                Ok(())
            }
            Self::Command { command, message, .. } => write!(f, "{command} failed: {message}"),
            Self::Decode { command, message } => write!(f, "unexpected {command} response: {message}"),
            Self::FrameTooLarge { bytes, limit } => write!(f, "frame of {bytes} bytes exceeds the {limit} byte limit"),
        }
    }
}

impl std::error::Error for RpcError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Spawn { source, .. } | Self::Io(source) => Some(source),
            _ => None,
        }
    }
}

impl RpcError {
    /// The binary does not exist or cannot be executed.
    pub fn is_missing_binary(&self) -> bool {
        matches!(self, Self::Spawn { source, .. } if source.kind() == io::ErrorKind::NotFound)
    }
}

/// How to start the process.
#[derive(Debug, Clone)]
pub struct SpawnConfig {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub cwd: Option<PathBuf>,
    pub env: Vec<(OsString, OsString)>,
    /// Pass the child's stderr through; by default its last [`STDERR_TAIL`] bytes are kept for [`Client::stderr_tail`]
    /// and [`RpcError::ExitedBeforeReady`].
    pub inherit_stderr: bool,
    /// How long to wait for the `ready` frame.
    pub startup_timeout: Duration,
    /// Default limit for one command's response.
    pub request_timeout: Duration,
}

impl SpawnConfig {
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            cwd: None,
            env: Vec::new(),
            inherit_stderr: false,
            startup_timeout: Duration::from_secs(30),
            request_timeout: Duration::from_secs(30),
        }
    }

    /// `omp --mode rpc --cwd <cwd> [--append-system-prompt <text>]`.
    pub fn omp(cwd: impl Into<PathBuf>, append_system_prompt: Option<&str>) -> Self {
        let cwd = cwd.into();
        let mut c = Self::new("omp").arg("--mode").arg("rpc").arg("--cwd").arg(&cwd);
        if let Some(text) = append_system_prompt {
            c = c.arg("--append-system-prompt").arg(text);
        }
        c
    }

    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    pub fn env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }
}

/// How the process ended after [`Client::close`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitInfo {
    /// `None` when it was killed by a signal or its status could not be read.
    pub code: Option<i32>,
    /// It did not exit within the grace period and was killed.
    pub killed: bool,
}

#[derive(Default)]
struct SharedState {
    pending: HashMap<String, Sender<Response>>,
    host_calls: HashMap<String, CancelToken>,
    closed: bool,
}

struct Inner {
    shared: Arc<Mutex<SharedState>>,
    stderr: Arc<Mutex<Vec<u8>>>,
    stderr_thread: Mutex<Option<thread::JoinHandle<()>>>,
    stdin: Mutex<Option<ChildStdin>>,
    child: Mutex<Child>,
    next_id: AtomicU64,
    protocol: AtomicU32,
    ready: OnceLock<Ready>,
    request_timeout: Duration,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Inner {
    /// Closes stdin, waits up to `grace` for the process to exit, then kills it.
    fn shutdown(&self, grace: Duration) -> ExitInfo {
        drop(lock(&self.stdin).take());
        let mut child = lock(&self.child);
        let deadline = Instant::now() + grace;
        let mut killed = false;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
                Ok(None) => {
                    killed = true;
                    let _ = child.kill();
                    break child.wait().ok();
                }
                Err(_) => break None,
            }
        };
        ExitInfo { code: status.and_then(|s| s.code()), killed }
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.shutdown(Duration::ZERO);
    }
}

/// A running `omp --mode rpc` process. Cheap to clone; all clones share the process.
///
/// Dropping the last clone kills the process; call [`close`](Self::close) first for a clean exit.
#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

impl Client {
    /// Starts the process, waits for `ready` and negotiates protocol v2 when offered.
    ///
    /// A server whose ready frame lacks v2, or that refuses the negotiation, is used
    /// in v1 (see [`protocol_version`](Self::protocol_version)).
    pub fn spawn(config: SpawnConfig) -> Result<(Client, Receiver<Event>), RpcError> {
        let mut cmd = Command::new(&config.program);
        cmd.args(&config.args)
            .envs(config.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(if config.inherit_stderr { Stdio::inherit() } else { Stdio::piped() });
        if let Some(cwd) = &config.cwd {
            cmd.current_dir(cwd);
        }
        let mut child = cmd.spawn().map_err(|source| RpcError::Spawn {
            program: config.program.to_string_lossy().into_owned(),
            source,
        })?;
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");
        let stderr = Arc::new(Mutex::new(Vec::new()));
        // drained for the whole life of the process: a full pipe would stop it
        let stderr_thread = child.stderr.take().and_then(|err| {
            let tail = Arc::clone(&stderr);
            thread::Builder::new().name("omp-rpc-stderr".into()).spawn(move || drain_stderr(err, &tail)).ok()
        });

        let shared = Arc::new(Mutex::new(SharedState::default()));
        let (ev_tx, ev_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let reader = {
            let shared = Arc::clone(&shared);
            thread::Builder::new()
                .name("omp-rpc-reader".into())
                .spawn(move || reader_loop(stdout, &shared, &ev_tx, ready_tx))
        };
        if let Err(e) = reader {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RpcError::Io(e));
        }

        let client = Client {
            inner: Arc::new(Inner {
                shared,
                stderr,
                stderr_thread: Mutex::new(stderr_thread),
                stdin: Mutex::new(Some(stdin)),
                child: Mutex::new(child),
                next_id: AtomicU64::new(1),
                protocol: AtomicU32::new(1),
                ready: OnceLock::new(),
                request_timeout: config.request_timeout,
            }),
        };
        // From here on, an early return drops `client`, which kills the process.
        let ready = match ready_rx.recv_timeout(config.startup_timeout) {
            Ok(r) => r,
            Err(RecvTimeoutError::Timeout) => return Err(RpcError::Timeout { what: "the ready frame".into() }),
            Err(RecvTimeoutError::Disconnected) => {
                let exit = client.close(Duration::from_secs(2));
                let notices = ev_rx
                    .try_iter()
                    .filter_map(|e| if let Event::Notice(n) = e { Some(n.message) } else { None })
                    .collect();
                client.finish_stderr();
                return Err(RpcError::ExitedBeforeReady { code: exit.code, notices, stderr: client.stderr_tail() });
            }
        };
        let offers_v2 = ready.supports_v2();
        let _ = client.inner.ready.set(ready);
        if offers_v2 {
            let negotiated = client.call(
                NEGOTIATE_ID.to_owned(),
                "negotiate_protocol",
                json!({ "protocolVersion": 2 }),
                config.startup_timeout,
            );
            match negotiated {
                Ok(data) => {
                    let version = data.get("protocolVersion").and_then(Value::as_u64).unwrap_or(2);
                    client.inner.protocol.store(u32::try_from(version).unwrap_or(1), Ordering::Release);
                }
                // A refusal leaves the connection usable in v1.
                Err(RpcError::Command { .. }) => {}
                Err(e) => return Err(e),
            }
        }
        Ok((client, ev_rx))
    }

    /// The protocol version in force: 2 once negotiated, else 1 (oversized frames arrive truncated).
    pub fn protocol_version(&self) -> u32 {
        self.inner.protocol.load(Ordering::Acquire)
    }

    pub fn ready(&self) -> &Ready {
        self.inner.ready.get().expect("set before spawn returns")
    }

    /// stdout reached EOF.
    pub fn is_closed(&self) -> bool {
        lock(&self.inner.shared).closed
    }

    /// The end of what the process wrote to stderr (empty when it is passed through).
    pub fn stderr_tail(&self) -> String {
        String::from_utf8_lossy(&lock(&self.inner.stderr)).into_owned()
    }

    /// Waits (briefly) for the stderr drain to reach the end of the pipe, so the tail holds the last words of an
    /// exited process.
    fn finish_stderr(&self) {
        let Some(handle) = lock(&self.inner.stderr_thread).take() else { return };
        for _ in 0..100 {
            if handle.is_finished() {
                let _ = handle.join();
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Closes stdin so `omp` drains and exits, waits up to `grace`, then kills it.
    /// The event channel keeps delivering what the process still writes, ending with [`Event::Closed`].
    pub fn close(&self, grace: Duration) -> ExitInfo {
        self.inner.shutdown(grace)
    }

    fn next_request_id(&self) -> String {
        format!("studio-{}", self.inner.next_id.fetch_add(1, Ordering::Relaxed))
    }

    fn write_frame(&self, frame: &Value) -> Result<(), RpcError> {
        let mut line = serde_json::to_vec(frame).expect("a Value always serializes");
        line.push(b'\n');
        let limit = self.ready().max_reassembled_frame_bytes;
        if line.len() > limit {
            return Err(RpcError::FrameTooLarge { bytes: line.len(), limit });
        }
        let mut guard = lock(&self.inner.stdin);
        let stdin = guard.as_mut().ok_or(RpcError::Closed)?;
        match stdin.write_all(&line).and_then(|()| stdin.flush()) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Err(RpcError::Closed),
            Err(e) => Err(RpcError::Io(e)),
        }
    }

    fn call(&self, id: String, command: &str, params: Value, timeout: Duration) -> Result<Value, RpcError> {
        let mut frame = match params {
            Value::Object(m) => m,
            Value::Null => Map::new(),
            other => unreachable!("command parameters are an object, got {other}"),
        };
        frame.insert("id".into(), Value::String(id.clone()));
        frame.insert("type".into(), Value::String(command.to_owned()));

        let (tx, rx) = mpsc::channel();
        {
            let mut st = lock(&self.inner.shared);
            if st.closed {
                return Err(RpcError::Closed);
            }
            st.pending.insert(id.clone(), tx);
        }
        if let Err(e) = self.write_frame(&Value::Object(frame)) {
            lock(&self.inner.shared).pending.remove(&id);
            return Err(e);
        }
        match rx.recv_timeout(timeout) {
            Ok(r) if r.success => Ok(r.data),
            Ok(r) => Err(RpcError::Command {
                command: command.to_owned(),
                message: r.error.unwrap_or_else(|| "unspecified error".into()),
                code: r.code,
            }),
            Err(RecvTimeoutError::Timeout) => {
                lock(&self.inner.shared).pending.remove(&id);
                Err(RpcError::Timeout { what: format!("the {command} response") })
            }
            // The reader hit EOF and dropped the sender.
            Err(RecvTimeoutError::Disconnected) => Err(RpcError::Closed),
        }
    }

    /// Sends a command and returns its response `data` (`Null` when absent).
    /// `params` is a JSON object (or `Null`) with the command's fields besides `id` and `type`.
    pub fn request(&self, command: &str, params: Value) -> Result<Value, RpcError> {
        self.request_timeout(command, params, self.inner.request_timeout)
    }

    pub fn request_timeout(&self, command: &str, params: Value, timeout: Duration) -> Result<Value, RpcError> {
        self.call(self.next_request_id(), command, params, timeout)
    }

    fn typed<T: DeserializeOwned>(&self, command: &str, params: Value) -> Result<T, RpcError> {
        let data = self.request(command, params)?;
        serde_json::from_value(data)
            .map_err(|e| RpcError::Decode { command: command.to_owned(), message: e.to_string() })
    }

    /// Submits a prompt. Returns once the message is admitted; the turn's progress arrives as
    /// events and ends with a [`PromptResult`](super::PromptResult) carrying the returned id
    /// (unless [`PromptAck::completed_locally`]).
    pub fn prompt(
        &self,
        message: &str,
        images: &[ImageContent],
        streaming_behavior: Option<StreamingBehavior>,
    ) -> Result<PromptAck, RpcError> {
        let mut params = json!({ "message": message });
        if !images.is_empty() {
            params["images"] = images.iter().map(ImageContent::to_json).collect();
        }
        if let Some(b) = streaming_behavior {
            params["streamingBehavior"] = serde_json::to_value(b).expect("plain enum");
        }
        let id = self.next_request_id();
        let data = self.call(id.clone(), "prompt", params, self.inner.request_timeout)?;
        Ok(PromptAck { id, agent_invoked: data.get("agentInvoked").and_then(Value::as_bool) })
    }

    pub fn abort(&self) -> Result<(), RpcError> {
        self.request("abort", Value::Null).map(drop)
    }

    pub fn new_session(&self) -> Result<(), RpcError> {
        self.request("new_session", Value::Null).map(drop)
    }

    pub fn get_state(&self) -> Result<State, RpcError> {
        self.typed("get_state", Value::Null)
    }

    pub fn get_available_models(&self) -> Result<Vec<Model>, RpcError> {
        #[derive(serde::Deserialize)]
        struct Models {
            models: Vec<Model>,
        }
        self.typed::<Models>("get_available_models", Value::Null).map(|m| m.models)
    }

    pub fn get_model_picker(&self, query: Option<&str>, limit: Option<u32>) -> Result<ModelPicker, RpcError> {
        let mut params = Map::new();
        if let Some(q) = query {
            params.insert("query".into(), q.into());
        }
        if let Some(l) = limit {
            params.insert("limit".into(), l.into());
        }
        self.typed("get_model_picker", Value::Object(params))
    }

    /// Selects a model, optionally with a thinking level (a quick-role row also passes its `role`
    /// through [`request`](Self::request)). Returns the selected model.
    pub fn set_model(&self, provider: &str, model_id: &str, thinking_level: Option<&str>) -> Result<Model, RpcError> {
        let mut params = json!({ "provider": provider, "modelId": model_id });
        if let Some(t) = thinking_level {
            params["thinkingLevel"] = t.into();
        }
        self.typed("set_model", params)
    }

    pub fn set_thinking_level(&self, level: &str) -> Result<(), RpcError> {
        self.request("set_thinking_level", json!({ "level": level })).map(drop)
    }

    /// Restricts the forwarded session events (`None`: all). With `delta_message_updates`, asks for
    /// the compact `message_update` projection; the echo's `message_updates` is `None` when the
    /// server does not support it.
    pub fn set_event_filter(&self, events: Option<&[&str]>, delta_message_updates: bool) -> Result<EventFilter, RpcError> {
        let mut params = json!({ "events": events });
        if delta_message_updates {
            params["messageUpdates"] = "delta".into();
        }
        self.typed("set_event_filter", params)
    }

    /// Replaces the host tool set. Returns the registered names.
    pub fn set_host_tools(&self, tools: &[HostToolDef]) -> Result<Vec<String>, RpcError> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Names {
            tool_names: Vec<String>,
        }
        let tools = serde_json::to_value(tools).expect("plain data");
        self.typed::<Names>("set_host_tools", json!({ "tools": tools })).map(|n| n.tool_names)
    }

    /// Answers a [`HostToolCall`](super::HostToolCall). `is_error` rejects the call on the agent's side.
    pub fn host_tool_result(&self, call_id: &str, result: &HostToolResult) -> Result<(), RpcError> {
        lock(&self.inner.shared).host_calls.remove(call_id);
        let mut frame = json!({
            "type": "host_tool_result",
            "id": call_id,
            "result": { "content": result.content },
        });
        if result.is_error {
            frame["isError"] = true.into();
        }
        self.write_frame(&frame)
    }

    /// Streams progress for a running host tool call.
    pub fn host_tool_update(&self, call_id: &str, partial: &[Content]) -> Result<(), RpcError> {
        self.write_frame(&json!({
            "type": "host_tool_update",
            "id": call_id,
            "partialResult": { "content": partial },
        }))
    }
}

/// Keeps the last [`STDERR_TAIL`] bytes of `err` in `tail` until EOF.
fn drain_stderr(mut err: ChildStderr, tail: &Mutex<Vec<u8>>) {
    let mut buf = [0u8; 4096];
    while let Ok(n) = err.read(&mut buf) {
        if n == 0 {
            break;
        }
        let mut t = lock(tail);
        t.extend_from_slice(&buf[..n]);
        if t.len() > STDERR_TAIL {
            let cut = t.len() - STDERR_TAIL;
            t.drain(..cut);
        }
    }
}

fn reader_loop(stdout: ChildStdout, shared: &Mutex<SharedState>, events: &Sender<Event>, ready_tx: Sender<Ready>) {
    let mut lines = LineReader::new(BufReader::with_capacity(64 * 1024, stdout));
    let mut decoder = FrameDecoder::default();
    let mut ready_tx = Some(ready_tx);
    // The event receiver may be gone; reading on is still required.
    let emit = |e: Event| {
        let _ = events.send(e);
    };
    loop {
        match lines.next_line() {
            Ok(LineStatus::Line) => {}
            Ok(LineStatus::TooLong) => {
                emit(Event::FrameError(FrameError::LineTooLong.to_string()));
                continue;
            }
            Ok(LineStatus::Eof) | Err(_) => break,
        }
        let line = lines.line();
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let value = match decoder.push_line(line) {
            Ok(Some(v)) => v,
            Ok(None) => continue,
            Err(e) => {
                emit(Event::FrameError(e.to_string()));
                continue;
            }
        };
        match classify(value) {
            Frame::Ready(r) => match ready_tx.take() {
                Some(tx) => {
                    decoder.set_max_reassembled(r.max_reassembled_frame_bytes);
                    let _ = tx.send(r);
                }
                None => emit(Event::FrameError("unexpected second ready frame".into())),
            },
            Frame::Response(r) => {
                let waiter = r.id.as_deref().and_then(|id| lock(shared).pending.remove(id));
                match waiter {
                    Some(tx) => {
                        let _ = tx.send(r);
                    }
                    None => emit(Event::Response(r)),
                }
            }
            Frame::Event(e) => {
                match &e {
                    Event::HostToolCall(c) => {
                        lock(shared).host_calls.insert(c.id.clone(), c.cancel_token());
                    }
                    Event::HostToolCancel(c) => {
                        if let Some(token) = lock(shared).host_calls.remove(&c.target_id) {
                            token.cancel();
                        }
                    }
                    _ => {}
                }
                emit(e);
            }
        }
    }
    {
        let mut st = lock(shared);
        st.closed = true;
        // Dropping the senders wakes every waiting request with `Closed`.
        st.pending.clear();
    }
    emit(Event::Closed);
}
