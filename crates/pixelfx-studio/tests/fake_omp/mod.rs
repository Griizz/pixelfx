//! The scripted fake `omp`, shared by the test targets that have no libtest harness (`rpc_client`, `chat`): the test
//! binary re-executes itself as the process (selected by `FAKE_ENV`) and plays a JSON script.
//!
//! The fake plays a JSON script, one step per element:
//!
//! * `{"op":"send","frame":{..},"id_from":"name"?}`: write a frame; `id_from` copies the `id`
//!   of a request captured earlier.
//! * `{"op":"send_raw","line":".."}`: write a raw line.
//! * `{"op":"send_chunked","frame":{..},"id_from"?,"size":n,"mode":"ok|interleaved|interrupted"}`:
//!   write a frame as `rpc_chunk` frames, optionally corrupted.
//! * `{"op":"read","match":{..}?,"as":"name"?}`: read one request; every field of `match` must be
//!   present in it (`{"$absent":true}` means the field must be missing). The request is captured
//!   under `as`, else under its `type`.
//! * `{"op":"flood","count":n}`: write n notices.
//! * `{"op":"stderr","text":".."}`: write a line to stderr.
//! * `{"op":"args","has":[..]}`: every string of `has` must be among the arguments the fake was started with
//!   (a session's `--session-id`, for instance).
//! * `{"op":"wait_file","path":".."}`: wait until that file exists (a gate the test opens), then go on; it fails
//!   after 30 s. Lets a test decide when the fake reaches its next step.
//! * `{"op":"write_file","path":"..","text":".."}`: create the file (and its parent directories) with that text, as an
//!   agent that writes an effect file during its turn does.
//! * `{"op":"eof"}`: read until stdin closes. `{"op":"sleep","ms":n}`. `{"op":"exit","code":n}`.
//!
//! A mismatch makes the fake exit with code 3; every test ends by checking for a clean exit.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::process;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use pixelfx_studio::rpc::*;
use serde_json::{json, Value};

pub const FAKE_ENV: &str = "PIXELFX_FAKE_OMP_SCRIPT";


// ---------------------------------------------------------------- the fake process

pub fn subset(expected: &Value, actual: Option<&Value>) -> bool {
    match expected {
        Value::Object(m) if m.len() == 1 && m.contains_key("$absent") => actual.is_none(),
        Value::Object(m) => match actual {
            Some(Value::Object(a)) => m.iter().all(|(k, v)| subset(v, a.get(k))),
            _ => false,
        },
        Value::Array(e) => match actual {
            Some(Value::Array(a)) => e.len() == a.len() && e.iter().zip(a).all(|(e, a)| subset(e, Some(a))),
            _ => false,
        },
        other => actual == Some(other),
    }
}

pub fn chunk_frames(chunk_id: &str, frame: &Value, size: usize) -> Vec<Value> {
    let bytes = serde_json::to_vec(frame).unwrap();
    let parts: Vec<&[u8]> = bytes.chunks(size).collect();
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            json!({
                "type": "rpc_chunk", "chunkId": chunk_id, "index": i, "count": parts.len(),
                "byteLength": bytes.len(), "data": STANDARD.encode(part),
            })
        })
        .collect()
}

pub fn run_fake(script: &str) -> ! {
    let steps: Vec<Value> = serde_json::from_str(script).expect("script is a JSON array");
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    let mut captured: HashMap<String, Value> = HashMap::new();
    let mut write = |line: &str| {
        out.write_all(line.as_bytes()).unwrap();
        out.write_all(b"\n").unwrap();
        out.flush().unwrap();
    };
    for (n, step) in steps.iter().enumerate() {
        let fail = |msg: String| -> ! {
            eprintln!("fake omp: step {n} {step}: {msg}");
            process::exit(3)
        };
        let with_id = |captured: &HashMap<String, Value>, step: &Value| {
            let mut frame = step["frame"].clone();
            if let Some(name) = step["id_from"].as_str() {
                let Some(id) = captured.get(name).and_then(|c| c.get("id")) else {
                    fail(format!("no captured request {name:?} with an id"))
                };
                frame["id"] = id.clone();
            }
            frame
        };
        match step["op"].as_str().unwrap() {
            "send" => write(&with_id(&captured, step).to_string()),
            "send_raw" => write(step["line"].as_str().unwrap()),
            "wait_file" => {
                let path = step["path"].as_str().unwrap();
                let end = std::time::Instant::now() + Duration::from_secs(30);
                while !std::path::Path::new(path).exists() {
                    if std::time::Instant::now() > end {
                        fail(format!("the gate {path} was never opened"));
                    }
                    thread::sleep(Duration::from_millis(5));
                }
            }
            "write_file" => {
                let path = std::path::Path::new(step["path"].as_str().unwrap());
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(e) = std::fs::write(path, step["text"].as_str().unwrap()) {
                    fail(format!("cannot write {}: {e}", path.display()));
                }
            }
            "args" => {
                let args: Vec<String> = std::env::args().collect();
                for want in step["has"].as_array().unwrap() {
                    if !args.iter().any(|a| Some(a.as_str()) == want.as_str()) {
                        fail(format!("started without {want}: {args:?}"));
                    }
                }
            }
            "send_chunked" => {
                let frame = with_id(&captured, step);
                let size = step["size"].as_u64().unwrap() as usize;
                let a = chunk_frames("rpc-1", &frame, size);
                assert!(a.len() > 1, "payload must need several chunks");
                let lines: Vec<Value> = match step["mode"].as_str().unwrap() {
                    "ok" => a,
                    "interleaved" => {
                        let b = chunk_frames("rpc-2", &json!({"type":"agent_start","pad":"y".repeat(200)}), size);
                        let (mut a, mut b) = (a.into_iter(), b.into_iter());
                        let mut v = vec![a.next().unwrap(), b.next().unwrap()];
                        v.extend(a);
                        v.extend(b);
                        v
                    }
                    "interrupted" => {
                        let mut a = a.into_iter();
                        let mut v = vec![a.next().unwrap(), json!({"type":"agent_start"})];
                        v.extend(a);
                        v
                    }
                    m => fail(format!("unknown mode {m}")),
                };
                for l in lines {
                    write(&l.to_string());
                }
            }
            "read" => {
                let mut line = String::new();
                if input.read_line(&mut line).unwrap() == 0 {
                    fail("stdin closed while a request was expected".into());
                }
                let req: Value = serde_json::from_str(&line).unwrap_or_else(|e| fail(format!("bad JSON {line:?}: {e}")));
                if let Some(m) = step.get("match") {
                    if !subset(m, Some(&req)) {
                        fail(format!("request {req} does not match {m}"));
                    }
                }
                let key = step["as"].as_str().or(req["type"].as_str()).unwrap_or("?").to_owned();
                captured.insert(key, req);
            }
            "eof" => {
                let mut line = String::new();
                while input.read_line(&mut line).unwrap() != 0 {
                    line.clear();
                }
            }
            "sleep" => thread::sleep(Duration::from_millis(step["ms"].as_u64().unwrap())),
            "stderr" => eprintln!("{}", step["text"].as_str().unwrap()),
            "flood" => {
                for i in 0..step["count"].as_u64().unwrap() {
                    write(&json!({"type":"notice","level":"info","message":format!("n{i}")}).to_string());
                }
            }
            "exit" => process::exit(step["code"].as_i64().unwrap() as i32),
            op => fail(format!("unknown op {op}")),
        }
    }
    process::exit(0)
}

// ---------------------------------------------------------------- script builders

pub fn send(frame: Value) -> Value {
    json!({"op":"send","frame":frame})
}

/// Sends `frame` with the `id` of the captured request `name`.
pub fn reply(name: &str, frame: Value) -> Value {
    json!({"op":"send","frame":frame,"id_from":name})
}

pub fn chunked(name: &str, frame: Value, size: usize, mode: &str) -> Value {
    json!({"op":"send_chunked","frame":frame,"id_from":name,"size":size,"mode":mode})
}

pub fn read(m: Value) -> Value {
    json!({"op":"read","match":m})
}

pub fn read_any() -> Value {
    json!({"op":"read"})
}

pub fn eof() -> Value {
    json!({"op":"eof"})
}

pub fn ok(command: &str, data: Value) -> Value {
    json!({"type":"response","command":command,"success":true,"data":data})
}

pub fn ready_frame(supported: Value) -> Value {
    let mut f = json!({
        "type":"ready","protocolVersion":1,"maxFrameBytes":1048576,
        "maxReassembledFrameBytes":67108864,"supportsBashExcludeFromContext":true,
    });
    if !supported.is_null() {
        f["supportedProtocolVersions"] = supported;
    }
    f
}

/// ready (v1, offers 2) and a successful negotiation.
pub fn v2() -> Vec<Value> {
    vec![
        send(ready_frame(json!([1, 2]))),
        read(json!({"id":"protocol-1","type":"negotiate_protocol","protocolVersion":2})),
        send(json!({"id":"protocol-1","type":"response","command":"negotiate_protocol","success":true,"data":{"protocolVersion":2}})),
    ]
}

pub fn script(parts: impl IntoIterator<Item = Vec<Value>>) -> Vec<Value> {
    parts.into_iter().flatten().collect()
}

// ---------------------------------------------------------------- helpers

pub fn config(script: &[Value]) -> SpawnConfig {
    let mut c = SpawnConfig::new(std::env::current_exe().unwrap()).env(FAKE_ENV, Value::from(script.to_vec()).to_string());
    c.inherit_stderr = true;
    c.startup_timeout = Duration::from_secs(10);
    c.request_timeout = Duration::from_secs(10);
    c
}

/// An `args` step.
pub fn has_args(has: &[&str]) -> Value {
    json!({"op":"args","has":has})
}

pub fn start(script: &[Value]) -> (Client, Receiver<Event>) {
    Client::spawn(config(script)).unwrap_or_else(|e| panic!("spawn failed: {e}"))
}

pub fn recv(rx: &Receiver<Event>) -> Event {
    rx.recv_timeout(Duration::from_secs(10)).expect("an event within 10 s")
}

pub fn until<T>(rx: &Receiver<Event>, mut f: impl FnMut(Event) -> Option<T>) -> T {
    loop {
        if let Some(t) = f(recv(rx)) {
            return t;
        }
    }
}

/// The fake ran its whole script and exited 0 once stdin closed.
pub fn finish(client: &Client) {
    assert_eq!(client.close(Duration::from_secs(10)), ExitInfo { code: Some(0), killed: false });
}

pub fn tag(e: &Event) -> String {
    match e {
        Event::AgentStart => "agent_start".into(),
        Event::AgentEnd(a) => format!("agent_end:{}", a.yielded_turn()),
        Event::MessageStart(_) => "message_start".into(),
        Event::MessageUpdate(m) => format!("delta:{}", m.text_delta().unwrap_or("")),
        Event::MessageEnd(_) => "message_end".into(),
        Event::ToolExecutionStart(t) => format!("tool_start:{}", t.tool_name.as_deref().unwrap_or("")),
        Event::ToolExecutionEnd(t) => format!("tool_end:{}", t.tool_name.as_deref().unwrap_or("")),
        Event::QueueUpdate(q) => format!("queue:{}", q.follow_up.join(",")),
        Event::PromptResult(p) => format!("prompt_result:{:?}:{}", p.status, p.session_settled),
        Event::SessionSettled => "settled".into(),
        other => format!("{other:?}"),
    }
}

// ---------------------------------------------------------------- runner

/// `(name, test, ignored)`
pub type Tests = &'static [(&'static str, fn(), bool)];

/// The `main` of a harness-less test target: plays the fake when it is re-executed as one, else runs the tests that
/// match the command line (`--ignored`, `--include-ignored`, `--exact` and name filters).
pub fn run_main(tests: Tests) {
    if let Ok(script) = std::env::var(FAKE_ENV) {
        run_fake(&script);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let include_ignored = args.iter().any(|a| a == "--ignored" || a == "--include-ignored");
    let only_ignored = args.iter().any(|a| a == "--ignored");
    let exact = args.iter().any(|a| a == "--exact");
    let filters: Vec<&str> = args.iter().filter(|a| !a.starts_with('-')).map(String::as_str).collect();
    let selected = |name: &str| filters.is_empty() || filters.iter().any(|f| if exact { name == *f } else { name.contains(f) });

    let mut failed = Vec::new();
    let mut ran = 0;
    for &(name, test, ignored) in tests {
        if !selected(name) || (ignored && !include_ignored) || (!ignored && only_ignored) {
            continue;
        }
        ran += 1;
        match panic::catch_unwind(AssertUnwindSafe(test)) {
            Ok(()) => println!("test {name} ... ok"),
            Err(_) => {
                println!("test {name} ... FAILED");
                failed.push(name);
            }
        }
    }
    println!("\ntest result: {}. {} passed; {} failed", if failed.is_empty() { "ok" } else { "FAILED" }, ran - failed.len(), failed.len());
    if !failed.is_empty() {
        println!("failures: {}", failed.join(", "));
        process::exit(101);
    }
}

// ---------------------------------------------------------------- script pieces of an omp chat

/// What the driver asks of `omp` while it connects, in this order.
pub fn startup(models: Value, picker_rows: Value) -> Vec<Value> {
    let total = picker_rows.as_array().map_or(0, Vec::len);
    script([
        v2(),
        vec![
            read(json!({"type":"set_event_filter","events":null,"messageUpdates":"delta"})),
            reply("set_event_filter", ok("set_event_filter", json!({"events":null,"messageUpdates":"delta"}))),
            read(json!({"type":"set_host_tools"})),
            reply("set_host_tools", ok("set_host_tools", json!({"toolNames":[]}))),
            read(json!({"type":"get_available_models"})),
            reply("get_available_models", ok("get_available_models", json!({"models":models}))),
            read(json!({"type":"get_model_picker"})),
            reply("get_model_picker", ok("get_model_picker", json!({"rows":picker_rows,"recent":0,"total":total}))),
        ],
    ])
}

pub fn model(provider: &str, id: &str) -> Value {
    json!({"provider":provider,"id":id,"name":id})
}

pub fn row(provider: &str, id: &str, current: bool) -> Value {
    json!({"provider":provider,"id":id,"name":id,"roles":[],"thinking":[],"overContext":false,"current":current})
}

pub fn standard_startup() -> Vec<Value> {
    startup(json!([model("anthropic", "claude-sonnet-4-5")]), json!([row("anthropic", "claude-sonnet-4-5", true), row("anthropic", "claude-opus-5-5", false)]))
}

/// `omp` takes the prompt and the agent starts.
pub fn turn_start(prompt: Value) -> Vec<Value> {
    let mut m = json!({"type":"prompt"});
    for (k, v) in prompt.as_object().unwrap() {
        m[k] = v.clone();
    }
    vec![read(m), reply("prompt", ok("prompt", json!({"agentInvoked":true}))), send(json!({"type":"agent_start"}))]
}

/// An assistant message that streams in two deltas.
pub fn assistant(id: &str, first: &str, second: &str) -> Vec<Value> {
    let delta = |d: &str| send(json!({"type":"message_update","messageId":id,"message":{"role":"assistant"},"assistantMessageEvent":{"type":"text_delta","delta":d,"contentIndex":0}}));
    vec![
        send(json!({"type":"message_start","messageId":id,"message":{"role":"assistant","content":[]}})),
        delta(first),
        delta(second),
        send(json!({"type":"message_end","messageId":id,"message":{"role":"assistant","content":[{"type":"text","text":format!("{first}{second}")}]}})),
    ]
}

pub fn tool(id: &str, name: &str, args: Value, result: &str) -> Vec<Value> {
    vec![
        send(json!({"type":"tool_execution_start","toolCallId":id,"toolName":name,"args":args})),
        send(json!({"type":"tool_execution_end","toolCallId":id,"toolName":name,"isError":false,"result":{"content":[{"type":"text","text":result}]}})),
    ]
}

pub fn turn_end(status: &str) -> Vec<Value> {
    vec![send(json!({"type":"agent_end","messages":[],"isTerminal":true,"yielded":true})), reply("prompt", json!({"type":"prompt_result","agentInvoked":true,"status":status,"sessionSettled":true}))]
}

pub fn host_call(id: &str, name: &str, args: Value) -> Value {
    send(json!({"type":"host_tool_call","id":id,"toolCallId":format!("tc-{id}"),"toolName":name,"arguments":args}))
}
