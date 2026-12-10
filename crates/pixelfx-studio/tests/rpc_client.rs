//! The `omp` RPC client against a scripted fake process.
//!
//! This test target has no libtest harness: the binary re-executes itself as the
//! fake `omp` (selected by an environment variable) and the harness would print to
//! the protocol's stdout. `main` below is a small runner with the usual filters.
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
//! * `{"op":"eof"}`: read until stdin closes. `{"op":"sleep","ms":n}`. `{"op":"exit","code":n}`.
//!
//! A mismatch makes the fake exit with code 3; every test ends by checking for a clean exit.

use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::process;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use pixelfx_studio::rpc::*;
use serde_json::{json, Value};

const FAKE_ENV: &str = "PIXELFX_FAKE_OMP_SCRIPT";

// ---------------------------------------------------------------- the fake process

fn subset(expected: &Value, actual: Option<&Value>) -> bool {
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

fn chunk_frames(chunk_id: &str, frame: &Value, size: usize) -> Vec<Value> {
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

fn run_fake(script: &str) -> ! {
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

fn send(frame: Value) -> Value {
    json!({"op":"send","frame":frame})
}

/// Sends `frame` with the `id` of the captured request `name`.
fn reply(name: &str, frame: Value) -> Value {
    json!({"op":"send","frame":frame,"id_from":name})
}

fn chunked(name: &str, frame: Value, size: usize, mode: &str) -> Value {
    json!({"op":"send_chunked","frame":frame,"id_from":name,"size":size,"mode":mode})
}

fn read(m: Value) -> Value {
    json!({"op":"read","match":m})
}

fn read_any() -> Value {
    json!({"op":"read"})
}

fn eof() -> Value {
    json!({"op":"eof"})
}

fn ok(command: &str, data: Value) -> Value {
    json!({"type":"response","command":command,"success":true,"data":data})
}

fn ready_frame(supported: Value) -> Value {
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
fn v2() -> Vec<Value> {
    vec![
        send(ready_frame(json!([1, 2]))),
        read(json!({"id":"protocol-1","type":"negotiate_protocol","protocolVersion":2})),
        send(json!({"id":"protocol-1","type":"response","command":"negotiate_protocol","success":true,"data":{"protocolVersion":2}})),
    ]
}

fn script(parts: impl IntoIterator<Item = Vec<Value>>) -> Vec<Value> {
    parts.into_iter().flatten().collect()
}

// ---------------------------------------------------------------- helpers

fn config(script: &[Value]) -> SpawnConfig {
    let mut c = SpawnConfig::new(std::env::current_exe().unwrap()).env(FAKE_ENV, Value::from(script.to_vec()).to_string());
    c.inherit_stderr = true;
    c.startup_timeout = Duration::from_secs(10);
    c.request_timeout = Duration::from_secs(10);
    c
}

fn start(script: &[Value]) -> (Client, Receiver<Event>) {
    Client::spawn(config(script)).unwrap_or_else(|e| panic!("spawn failed: {e}"))
}

fn recv(rx: &Receiver<Event>) -> Event {
    rx.recv_timeout(Duration::from_secs(10)).expect("an event within 10 s")
}

fn until<T>(rx: &Receiver<Event>, mut f: impl FnMut(Event) -> Option<T>) -> T {
    loop {
        if let Some(t) = f(recv(rx)) {
            return t;
        }
    }
}

/// The fake ran its whole script and exited 0 once stdin closed.
fn finish(client: &Client) {
    assert_eq!(client.close(Duration::from_secs(10)), ExitInfo { code: Some(0), killed: false });
}

fn tag(e: &Event) -> String {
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

// ---------------------------------------------------------------- tests: startup

fn ready_then_v2_negotiation() {
    let (client, _rx) = start(&v2());
    assert_eq!(client.protocol_version(), 2);
    let r = client.ready();
    assert_eq!((r.protocol_version, r.max_frame_bytes, r.max_reassembled_frame_bytes), (1, 1 << 20, 64 << 20));
    assert!(r.supports_bash_exclude_from_context);
    finish(&client);
}

fn v1_only_ready_falls_back_without_negotiating() {
    // The first request the fake sees must be get_state: nothing was negotiated.
    for supported in [json!([1]), Value::Null] {
        let s = script([vec![
            send(ready_frame(supported)),
            read(json!({"type":"get_state"})),
            reply("get_state", ok("get_state", json!({"messageCount":3,"isSettled":true}))),
        ]]);
        let (client, _rx) = start(&s);
        assert_eq!(client.protocol_version(), 1);
        let st = client.get_state().unwrap();
        assert_eq!((st.message_count, st.is_settled), (3, true));
        finish(&client);
    }
}

fn refused_negotiation_falls_back_to_v1() {
    let s = vec![
        send(ready_frame(json!([1, 2]))),
        read(json!({"id":"protocol-1","type":"negotiate_protocol"})),
        send(json!({"id":"protocol-1","type":"response","command":"negotiate_protocol","success":false,"error":"nope"})),
        read(json!({"type":"get_state"})),
        reply("get_state", ok("get_state", json!({}))),
    ];
    let (client, _rx) = start(&s);
    assert_eq!(client.protocol_version(), 1);
    client.get_state().unwrap();
    finish(&client);
}

fn missing_binary_reports_a_spawn_error() {
    let Err(err) = Client::spawn(SpawnConfig::new("/definitely/not/here/omp")) else { panic!("spawned") };
    assert!(matches!(err, RpcError::Spawn { .. }));
    assert!(err.is_missing_binary(), "{err}");
    assert!(err.to_string().contains("/definitely/not/here/omp"));
}

fn exit_before_ready_reports_the_notice() {
    let s = vec![
        send(json!({"type":"notice","level":"error","message":"Could not restore model a/b","source":"session-model-restore"})),
        json!({"op":"exit","code":1}),
    ];
    let Err(err) = Client::spawn(config(&s)) else { panic!("spawned") };
    match err {
        RpcError::ExitedBeforeReady { code, notices } => {
            assert_eq!(code, Some(1));
            assert_eq!(notices, ["Could not restore model a/b"]);
        }
        other => panic!("unexpected error: {other}"),
    }
}

fn omp_config_builds_the_command_line() {
    let c = SpawnConfig::omp("/repo", Some("be brief"));
    assert_eq!(c.program, "omp");
    assert_eq!(c.args, ["--mode", "rpc", "--cwd", "/repo", "--append-system-prompt", "be brief"]);
    assert_eq!(SpawnConfig::omp("/repo", None).args.len(), 4);
}

// ---------------------------------------------------------------- tests: framing and correlation

fn chunked_response_of_several_chunks() {
    let pad = "é".repeat(300); // multi-byte, so chunk boundaries fall inside characters
    let s = script([
        v2(),
        vec![
            read(json!({"type":"get_state"})),
            chunked("get_state", ok("get_state", json!({"sessionId":"s1","pad":pad})), 64, "ok"),
        ],
    ]);
    let (client, _rx) = start(&s);
    let data = client.request("get_state", Value::Null).unwrap();
    assert_eq!(data["sessionId"], "s1");
    assert_eq!(data["pad"].as_str().unwrap(), pad);
    finish(&client);
}

fn interleaved_chunk_sequence_is_rejected() {
    let s = script([
        v2(),
        vec![
            read(json!({"type":"get_state"})),
            chunked("get_state", ok("get_state", json!({"which":"first","pad":"x".repeat(200)})), 64, "interleaved"),
            reply("get_state", ok("get_state", json!({"which":"second"}))),
        ],
    ]);
    let (client, rx) = start(&s);
    // The corrupt sequence yields nothing; the request is answered by the clean frame after it.
    assert_eq!(client.request("get_state", Value::Null).unwrap()["which"], "second");
    let events: Vec<Event> = rx.try_iter().collect();
    assert!(events.iter().any(|e| matches!(e, Event::FrameError(m) if m.contains("interleaved"))), "{events:?}");
    assert!(!events.iter().any(|e| matches!(e, Event::AgentStart)), "chunks of the other sequence leaked: {events:?}");
    finish(&client);
}

fn interrupted_chunk_sequence_is_rejected() {
    let s = script([
        v2(),
        vec![
            read(json!({"type":"get_state"})),
            chunked("get_state", ok("get_state", json!({"which":"first","pad":"x".repeat(200)})), 64, "interrupted"),
            reply("get_state", ok("get_state", json!({"which":"second"}))),
        ],
    ]);
    let (client, rx) = start(&s);
    assert_eq!(client.request("get_state", Value::Null).unwrap()["which"], "second");
    let events: Vec<Event> = rx.try_iter().collect();
    assert!(events.iter().any(|e| matches!(e, Event::FrameError(m) if m.contains("interrupted"))), "{events:?}");
    finish(&client);
}

fn out_of_order_responses_are_matched_by_id() {
    let s = script([
        v2(),
        vec![
            read_any(),
            read_any(),
            // Whichever request arrived first, the answers go out in the opposite order.
            reply("get_session_stats", ok("get_session_stats", json!({"who":"stats"}))),
            reply("get_state", ok("get_state", json!({"who":"state"}))),
        ],
    ]);
    let (client, _rx) = start(&s);
    let (a, b) = (client.clone(), client.clone());
    let t1 = thread::spawn(move || a.request("get_state", Value::Null));
    let t2 = thread::spawn(move || b.request("get_session_stats", Value::Null));
    assert_eq!(t1.join().unwrap().unwrap()["who"], "state");
    assert_eq!(t2.join().unwrap().unwrap()["who"], "stats");
    finish(&client);
}

fn unknown_and_malformed_frames_do_not_stop_the_reader() {
    let s = script([
        v2(),
        vec![
            send(json!({"type":"available_commands_update","commands":[]})),
            json!({"op":"send_raw","line":"this is not json"}),
            json!({"op":"send_raw","line":"[1,2]"}),
            send(json!({"type":"response","command":"parse","success":false,"error":"bad line"})),
            send(json!({"type":"future_event","x":1,"yielded":"odd"})),
            read(json!({"type":"get_state"})),
            reply("get_state", ok("get_state", json!({}))),
        ],
    ]);
    let (client, rx) = start(&s);
    client.get_state().unwrap();
    let events: Vec<Event> = rx.try_iter().collect();
    assert!(matches!(&events[0], Event::Other(v) if v["type"] == "available_commands_update"), "{events:?}");
    assert!(matches!(&events[1], Event::FrameError(m) if m.contains("JSON")), "{events:?}");
    assert!(matches!(&events[2], Event::FrameError(_)), "{events:?}");
    assert!(matches!(&events[3], Event::Response(r) if r.command == "parse" && r.id.is_none()), "{events:?}");
    assert!(matches!(&events[4], Event::Other(v) if v["type"] == "future_event"), "{events:?}");
    finish(&client);
}

fn request_timeout_and_late_response() {
    let s = script([
        v2(),
        vec![
            read(json!({"type":"get_state"})),
            json!({"op":"sleep","ms":400}),
            reply("get_state", ok("get_state", json!({"late":true}))),
        ],
    ]);
    let (client, rx) = start(&s);
    let err = client.request_timeout("get_state", Value::Null, Duration::from_millis(100)).unwrap_err();
    assert!(matches!(err, RpcError::Timeout { .. }), "{err}");
    // The abandoned request's response is not lost silently.
    let late = until(&rx, |e| if let Event::Response(r) = e { Some(r) } else { None });
    assert_eq!(late.data["late"], true);
    finish(&client);
}

fn command_failure_carries_message_and_code() {
    let s = script([
        v2(),
        vec![
            read(json!({"type":"set_model","provider":"nope","modelId":"zzz"})),
            reply("set_model", json!({"type":"response","command":"set_model","success":false,"error":"Model not found: nope/zzz","code":"model_not_found"})),
        ],
    ]);
    let (client, _rx) = start(&s);
    match client.set_model("nope", "zzz", None).unwrap_err() {
        RpcError::Command { command, message, code } => {
            assert_eq!((command.as_str(), message.as_str()), ("set_model", "Model not found: nope/zzz"));
            assert_eq!(code.as_deref(), Some("model_not_found"));
        }
        other => panic!("{other}"),
    }
    finish(&client);
}

fn process_exit_fails_the_pending_request() {
    let s = script([v2(), vec![read(json!({"type":"get_state"})), json!({"op":"exit","code":0})]]);
    let (client, rx) = start(&s);
    assert!(matches!(client.get_state().unwrap_err(), RpcError::Closed));
    until(&rx, |e| matches!(e, Event::Closed).then_some(()));
    assert!(client.is_closed());
    // Later requests fail fast.
    assert!(matches!(client.get_state().unwrap_err(), RpcError::Closed));
    finish(&client);
}

// ---------------------------------------------------------------- tests: prompts and commands

fn prompt_turn_streams_events_and_ends_with_prompt_result() {
    let s = script([
        v2(),
        vec![
            read(json!({"type":"prompt","message":"hi","images":[{"type":"image","mimeType":"image/png","data":"AA=="}],"streamingBehavior":{"$absent":true}})),
            reply("prompt", ok("prompt", json!({"agentInvoked":true}))),
            send(json!({"type":"agent_start"})),
            send(json!({"type":"message_start","messageId":"m1","message":{"role":"assistant","content":[]}})),
            send(json!({"type":"message_update","messageId":"m1","message":{"role":"assistant"},"assistantMessageEvent":{"type":"text_delta","delta":"Hel","contentIndex":0}})),
            send(json!({"type":"message_update","messageId":"m1","message":{"role":"assistant"},"assistantMessageEvent":{"type":"text_delta","delta":"lo","contentIndex":0}})),
            send(json!({"type":"message_end","messageId":"m1","message":{"role":"assistant"}})),
            send(json!({"type":"tool_execution_start","toolCallId":"t1","toolName":"bash","args":{"command":"ls"}})),
            send(json!({"type":"tool_execution_end","toolCallId":"t1","toolName":"bash","isError":false,"result":{}})),
            send(json!({"type":"queue_update","steering":[],"followUp":["more"]})),
            send(json!({"type":"agent_end","messages":[],"isTerminal":true,"yielded":true})),
            reply("prompt", json!({"type":"prompt_result","agentInvoked":true,"status":"completed","sessionSettled":false})),
            send(json!({"type":"session_settled"})),
            // A second prompt, queued behind a running turn, finished locally (a builtin command).
            read(json!({"type":"prompt","message":"/session","streamingBehavior":"followUp"})),
            reply("prompt", ok("prompt", json!({"agentInvoked":false}))),
        ],
    ]);
    let (client, rx) = start(&s);
    let img = ImageContent { mime_type: "image/png".into(), data: "AA==".into() };
    let ack = client.prompt("hi", &[img], None).unwrap();
    assert_eq!(ack.agent_invoked, Some(true));
    assert!(!ack.completed_locally());

    let mut tags = Vec::new();
    let mut text = String::new();
    let mut result_id = None;
    loop {
        let e = recv(&rx);
        if let Event::MessageUpdate(m) = &e {
            assert_eq!(m.message_id.as_deref(), Some("m1"));
            text += m.text_delta().unwrap();
        }
        if let Event::PromptResult(p) = &e {
            result_id = p.id.clone();
        }
        tags.push(tag(&e));
        if matches!(e, Event::SessionSettled) {
            break;
        }
    }
    assert_eq!(
        tags,
        [
            "agent_start", "message_start", "delta:Hel", "delta:lo", "message_end", "tool_start:bash",
            "tool_end:bash", "queue:more", "agent_end:true", "prompt_result:Completed:false", "settled"
        ]
    );
    assert_eq!(text, "Hello");
    assert_eq!(result_id.as_deref(), Some(ack.id.as_str()), "prompt_result is matched to its prompt by id");

    let local = client.prompt("/session", &[], Some(StreamingBehavior::FollowUp)).unwrap();
    assert!(local.completed_locally());
    finish(&client);
}

fn prompt_error_result_and_failed_prompt() {
    let s = script([
        v2(),
        vec![
            read(json!({"type":"prompt","message":"a"})),
            reply("prompt", ok("prompt", json!({"agentInvoked":true}))),
            reply("prompt", json!({"type":"prompt_result","agentInvoked":true,"status":"error","sessionSettled":true,
                "error":{"message":"overloaded","provider":"anthropic","retryable":true,"httpStatus":529,"code":"x"}})),
            read(json!({"type":"prompt","message":"b"})),
            reply("prompt", json!({"type":"response","command":"prompt","success":false,"error":"No model selected"})),
            read(json!({"type":"abort"})),
            reply("abort", ok("abort", Value::Null)),
        ],
    ]);
    let (client, rx) = start(&s);
    client.prompt("a", &[], None).unwrap();
    let p = until(&rx, |e| if let Event::PromptResult(p) = e { Some(p) } else { None });
    assert_eq!(p.status, PromptStatus::Error);
    let err = p.error.unwrap();
    assert_eq!((err.message.as_str(), err.http_status, err.retryable), ("overloaded", Some(529), true));
    assert!(p.session_settled);

    assert!(matches!(client.prompt("b", &[], None).unwrap_err(), RpcError::Command { .. }));
    client.abort().unwrap();
    finish(&client);
}

fn model_picker_and_session_commands() {
    let row = json!({"provider":"anthropic","id":"claude-opus-5-5","name":"Claude Opus 5.5",
        "roles":[{"role":"default","label":"default"},{"role":"widget","label":"widget","auto":true}],
        "thinking":["auto","off","low"],"thinkingLevel":"auto","current":true});
    let s = script([
        v2(),
        vec![
            read(json!({"type":"get_model_picker","query":"opus","limit":2})),
            reply("get_model_picker", ok("get_model_picker", json!({"rows":[row],"recent":1,"total":21}))),
            read(json!({"type":"get_model_picker","query":{"$absent":true},"limit":{"$absent":true}})),
            reply("get_model_picker", ok("get_model_picker", json!({"rows":[],"recent":0,"total":0}))),
            read(json!({"type":"get_available_models"})),
            reply("get_available_models", ok("get_available_models", json!({"models":[
                {"provider":"anthropic","id":"m1","name":"M1","reasoning":true,"contextWindow":1000000,"input":["text","image"],"cost":{}}]}))),
            read(json!({"type":"set_model","provider":"anthropic","modelId":"m1","thinkingLevel":"high"})),
            reply("set_model", ok("set_model", json!({"provider":"anthropic","id":"m1"}))),
            read(json!({"type":"set_thinking_level","level":"low"})),
            reply("set_thinking_level", ok("set_thinking_level", json!({}))),
            read(json!({"type":"new_session"})),
            reply("new_session", ok("new_session", json!({"cancelled":false}))),
            read(json!({"type":"get_state"})),
            reply("get_state", ok("get_state", json!({
                "model":{"provider":"anthropic","id":"m1","api":"x"},"thinkingLevel":"low","isStreaming":false,
                "sessionId":"abc","messageCount":2,"isSettled":true,"future":1}))),
            read(json!({"type":"set_event_filter","events":null,"messageUpdates":"delta"})),
            reply("set_event_filter", ok("set_event_filter", json!({"events":null,"messageUpdates":"delta"}))),
            read(json!({"type":"set_event_filter","events":["agent_end"],"messageUpdates":{"$absent":true}})),
            reply("set_event_filter", ok("set_event_filter", json!({"events":["agent_end"]}))),
        ],
    ]);
    let (client, _rx) = start(&s);

    let picker = client.get_model_picker(Some("opus"), Some(2)).unwrap();
    assert_eq!((picker.recent, picker.total, picker.rows.len()), (1, 21, 1));
    let r = &picker.rows[0];
    assert_eq!((r.provider.as_str(), r.id.as_str(), r.current), ("anthropic", "claude-opus-5-5", true));
    assert_eq!(r.roles[1].role, "widget");
    assert!(r.roles[1].auto && !r.roles[0].auto);
    assert_eq!((r.thinking.len(), r.thinking_level.as_deref()), (3, Some("auto")));
    assert_eq!(client.get_model_picker(None, None).unwrap().total, 0);

    let models = client.get_available_models().unwrap();
    assert_eq!((models[0].id.as_str(), models[0].reasoning, models[0].context_window), ("m1", true, Some(1_000_000)));
    assert_eq!(client.set_model("anthropic", "m1", Some("high")).unwrap().id, "m1");
    client.set_thinking_level("low").unwrap();
    client.new_session().unwrap();
    let st = client.get_state().unwrap();
    assert_eq!(st.model.unwrap().id, "m1");
    assert_eq!((st.session_id.as_deref(), st.thinking_level.as_deref(), st.is_settled), (Some("abc"), Some("low"), true));

    let f = client.set_event_filter(None, true).unwrap();
    assert_eq!(f.message_updates.as_deref(), Some("delta"));
    let f = client.set_event_filter(Some(&["agent_end"]), false).unwrap();
    assert_eq!((f.message_updates, f.events), (None, Some(vec!["agent_end".to_owned()])));
    finish(&client);
}

// ---------------------------------------------------------------- tests: host tools

fn set_host_tools_registers_definitions() {
    let params = json!({"type":"object","properties":{"message":{"type":"string"}},"required":["message"]});
    let s = script([
        v2(),
        vec![
            read(json!({"type":"set_host_tools","tools":[{
                "name":"echo_host","label":"Echo Host","description":"Echo a value","parameters":params,
                "loadMode":"essential","hidden":{"$absent":true}}]})),
            reply("set_host_tools", ok("set_host_tools", json!({"toolNames":["echo_host"]}))),
        ],
    ]);
    let (client, _rx) = start(&s);
    let mut def = HostToolDef::new("echo_host", "Echo Host", "Echo a value", params);
    def.load_mode = Some(LoadMode::Essential);
    assert_eq!(client.set_host_tools(&[def]).unwrap(), ["echo_host"]);
    finish(&client);
}

fn host_tool_call_is_answered_with_a_result_and_with_is_error() {
    let call = |id: &str, tool_call: &str| {
        send(json!({"type":"host_tool_call","id":id,"toolCallId":tool_call,"toolName":"echo_host","arguments":{"message":"hello"}}))
    };
    let s = script([
        v2(),
        vec![
            call("host_1", "toolu_1"),
            read(json!({"type":"host_tool_result","id":"host_1","isError":{"$absent":true},
                "result":{"content":[{"type":"text","text":"echo: hello"},{"type":"image","mimeType":"image/png","data":"AA=="}]}})),
            call("host_2", "toolu_2"),
            read(json!({"type":"host_tool_result","id":"host_2","isError":true,
                "result":{"content":[{"type":"text","text":"boom"}]}})),
        ],
    ]);
    let (client, rx) = start(&s);

    let first = until(&rx, |e| if let Event::HostToolCall(c) = e { Some(c) } else { None });
    assert_eq!((first.id.as_str(), first.tool_call_id.as_str(), first.tool_name.as_str()), ("host_1", "toolu_1", "echo_host"));
    assert_eq!(first.arguments["message"], "hello");
    let result = HostToolResult {
        content: vec![Content::text("echo: hello"), Content::Image { mime_type: "image/png".into(), data: "AA==".into() }],
        is_error: false,
    };
    client.host_tool_result(&first.id, &result).unwrap();

    let second = until(&rx, |e| if let Event::HostToolCall(c) = e { Some(c) } else { None });
    assert_eq!(second.id, "host_2");
    client.host_tool_result(&second.id, &HostToolResult::error("boom")).unwrap();
    finish(&client);
}

fn host_tool_cancel_mid_call() {
    let s = script([
        v2(),
        vec![
            send(json!({"type":"host_tool_call","id":"host_1","toolCallId":"toolu_1","toolName":"slow","arguments":{}})),
            send(json!({"type":"host_tool_call","id":"host_2","toolCallId":"toolu_2","toolName":"slow","arguments":{}})),
            read(json!({"type":"host_tool_update","id":"host_1","partialResult":{"content":[{"type":"text","text":"working"}]}})),
            send(json!({"type":"host_tool_cancel","id":"host_cancel_1","targetId":"host_1"})),
            send(json!({"type":"host_tool_cancel","id":"host_cancel_2","targetId":"ghost"})),
            eof(),
        ],
    ]);
    let (client, rx) = start(&s);
    let calls: Vec<HostToolCall> = (0..2)
        .map(|_| until(&rx, |e| if let Event::HostToolCall(c) = e { Some(c) } else { None }))
        .collect();
    let (call, other) = (&calls[0], &calls[1]);
    assert!(!call.is_cancelled());

    // A worker thread polling the token, as a host tool handler would.
    let token = call.cancel_token();
    let worker = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !token.is_cancelled() {
            assert!(Instant::now() < deadline, "cancellation never arrived");
            thread::sleep(Duration::from_millis(1));
        }
    });
    client.host_tool_update(&call.id, &[Content::text("working")]).unwrap();

    let cancel = until(&rx, |e| if let Event::HostToolCancel(c) = e { Some(c) } else { None });
    assert_eq!((cancel.id.as_str(), cancel.target_id.as_str()), ("host_cancel_1", "host_1"));
    assert!(call.is_cancelled(), "the flag is set before the event is delivered");
    worker.join().unwrap();
    let ghost = until(&rx, |e| if let Event::HostToolCancel(c) = e { Some(c) } else { None });
    assert_eq!(ghost.target_id, "ghost");
    assert!(!other.is_cancelled(), "only the targeted call is cancelled");
    finish(&client);
}

// ---------------------------------------------------------------- tests: shutdown

fn stdin_closed_then_stdout_still_drained() {
    let s = script([
        v2(),
        vec![
            eof(),
            json!({"op":"sleep","ms":50}),
            send(json!({"type":"message_end","messageId":"m9","message":{"role":"assistant"}})),
            send(json!({"type":"notice","level":"error","message":"persistence failed","source":"session-persistence"})),
            send(json!({"type":"agent_end","messages":[],"isTerminal":true,"yielded":true})),
        ],
    ]);
    let (client, rx) = start(&s);
    let exit = client.close(Duration::from_secs(10));
    assert_eq!(exit, ExitInfo { code: Some(0), killed: false });
    let mut tags = Vec::new();
    loop {
        let e = recv(&rx);
        let last = matches!(e, Event::Closed);
        tags.push(tag(&e));
        if last {
            break;
        }
    }
    assert_eq!(tags, ["message_end", "Notice(Notice { level: \"error\", message: \"persistence failed\", source: Some(\"session-persistence\") })", "agent_end:true", "Closed"]);
    assert!(matches!(client.get_state().unwrap_err(), RpcError::Closed));
    // Closing twice is harmless.
    assert_eq!(client.close(Duration::from_secs(1)).code, Some(0));
}

fn close_kills_a_process_that_does_not_exit() {
    let s = script([v2(), vec![eof(), json!({"op":"sleep","ms":60000})]]);
    let (client, rx) = start(&s);
    let t = Instant::now();
    let exit = client.close(Duration::from_millis(200));
    assert!(exit.killed && exit.code.is_none(), "{exit:?}");
    assert!(t.elapsed() < Duration::from_secs(5));
    until(&rx, |e| matches!(e, Event::Closed).then_some(()));
}

fn dropped_event_receiver_does_not_block_the_process() {
    let flood = json!({"op":"flood","count":20000});
    let s = script([v2(), vec![flood, read(json!({"type":"get_state"})), reply("get_state", ok("get_state", json!({})))]]);
    let (client, rx) = start(&s);
    drop(rx);
    client.get_state().unwrap();
    finish(&client);
}

// ---------------------------------------------------------------- live smoke (opt in)

/// Needs the installed `omp`; sends no prompt, so it costs nothing.
fn live_omp_smoke() {
    let cfg = SpawnConfig::omp(std::env::temp_dir(), None).arg("--no-session");
    let (client, _rx) = Client::spawn(cfg).expect("omp starts");
    assert_eq!(client.ready().protocol_version, 1);
    assert!(client.ready().supported_protocol_versions.contains(&2));
    assert_eq!(client.protocol_version(), 2);
    let echo = HostToolDef::new(
        "echo_host",
        "Echo Host",
        "Echo a value from the embedding host",
        json!({"type":"object","properties":{"message":{"type":"string"}},"required":["message"],"additionalProperties":false}),
    );
    assert_eq!(client.set_host_tools(&[echo]).unwrap(), ["echo_host"]);
    let picker = client.get_model_picker(None, Some(3)).unwrap();
    println!("live: {} models in the picker, first {:?}", picker.total, picker.rows.first().map(|r| &r.id));
    let exit = client.close(Duration::from_secs(10));
    assert_eq!(exit, ExitInfo { code: Some(0), killed: false });
}

// ---------------------------------------------------------------- runner

const TESTS: &[(&str, fn(), bool)] = &[
    ("ready_then_v2_negotiation", ready_then_v2_negotiation, false),
    ("v1_only_ready_falls_back_without_negotiating", v1_only_ready_falls_back_without_negotiating, false),
    ("refused_negotiation_falls_back_to_v1", refused_negotiation_falls_back_to_v1, false),
    ("missing_binary_reports_a_spawn_error", missing_binary_reports_a_spawn_error, false),
    ("exit_before_ready_reports_the_notice", exit_before_ready_reports_the_notice, false),
    ("omp_config_builds_the_command_line", omp_config_builds_the_command_line, false),
    ("chunked_response_of_several_chunks", chunked_response_of_several_chunks, false),
    ("interleaved_chunk_sequence_is_rejected", interleaved_chunk_sequence_is_rejected, false),
    ("interrupted_chunk_sequence_is_rejected", interrupted_chunk_sequence_is_rejected, false),
    ("out_of_order_responses_are_matched_by_id", out_of_order_responses_are_matched_by_id, false),
    ("unknown_and_malformed_frames_do_not_stop_the_reader", unknown_and_malformed_frames_do_not_stop_the_reader, false),
    ("request_timeout_and_late_response", request_timeout_and_late_response, false),
    ("command_failure_carries_message_and_code", command_failure_carries_message_and_code, false),
    ("process_exit_fails_the_pending_request", process_exit_fails_the_pending_request, false),
    ("prompt_turn_streams_events_and_ends_with_prompt_result", prompt_turn_streams_events_and_ends_with_prompt_result, false),
    ("prompt_error_result_and_failed_prompt", prompt_error_result_and_failed_prompt, false),
    ("model_picker_and_session_commands", model_picker_and_session_commands, false),
    ("set_host_tools_registers_definitions", set_host_tools_registers_definitions, false),
    ("host_tool_call_is_answered_with_a_result_and_with_is_error", host_tool_call_is_answered_with_a_result_and_with_is_error, false),
    ("host_tool_cancel_mid_call", host_tool_cancel_mid_call, false),
    ("stdin_closed_then_stdout_still_drained", stdin_closed_then_stdout_still_drained, false),
    ("close_kills_a_process_that_does_not_exit", close_kills_a_process_that_does_not_exit, false),
    ("dropped_event_receiver_does_not_block_the_process", dropped_event_receiver_does_not_block_the_process, false),
    ("live_omp_smoke", live_omp_smoke, true),
];

fn main() {
    if let Ok(script) = std::env::var(FAKE_ENV) {
        run_fake(&script);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let include_ignored = args.iter().any(|a| a == "--ignored" || a == "--include-ignored");
    let only_ignored = args.iter().any(|a| a == "--ignored");
    let exact = args.iter().any(|a| a == "--exact");
    let filters: Vec<&str> = args.iter().filter(|a| !a.starts_with('-')).map(String::as_str).collect();
    let selected = |name: &str| {
        filters.is_empty() || filters.iter().any(|f| if exact { name == *f } else { name.contains(f) })
    };

    // Failures are reported below; keep the default hook's message for the log.
    let mut failed = Vec::new();
    let mut ran = 0;
    for &(name, test, ignored) in TESTS {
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
