//! The chat driver against a scripted fake `omp`: the transcript a turn leaves, host tool calls served from
//! Studio's state, stop, errors, a missing or logged-out `omp`, and an `omp` that dies mid-turn.
//!
//! No libtest harness: the binary re-executes itself as the fake `omp` (see `fake_omp`, which documents the script
//! format), so `main` is the small runner of `fake_omp::run_main`.

mod fake_omp;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fake_omp::*;
use pixelfx_studio::chat::{png_attachment, Chat, Connection, Item, Launch, SendError, ToolStatus, Turn, TurnEnd, Unavailable};
use pixelfx_studio::describe::Describe;
use pixelfx_studio::host_tools::{Build, BuildStatus, CaptureRequest, EffectInfo, Limits, PlayRequest, SetOutcome, SetRequest, Shot, Snapshot, StudioState, View};
use pixelfx_studio::rpc::*;
use serde_json::{json, Value};

const T: Duration = Duration::from_secs(10);

// ---------------------------------------------------------------- a Studio for the agent to call

#[derive(Default)]
struct Host {
    /// The build never finishes: `studio_check` waits.
    building: AtomicBool,
    snapshots: AtomicUsize,
    log: Mutex<Vec<String>>,
}

impl StudioState for Host {
    fn snapshot(&self) -> Result<Snapshot, String> {
        self.snapshots.fetch_add(1, Ordering::SeqCst);
        let status = if self.building.load(Ordering::SeqCst) { BuildStatus::Building } else { BuildStatus::Ok };
        Ok(Snapshot {
            effect: Some(EffectInfo { id: "fire/torch".into(), path: "crates/pixelfx-effects/src/fx/fire/torch.rs".into() }),
            frame: 2,
            frame_count: 8,
            fps: 12.0,
            speed: 1.0,
            repeat: true,
            canvas: Some([16, 20]),
            view: View { plane: "composite".into(), planes: vec!["composite".into()], backdrop: "dark".into(), zoom: None, seed: Some(7) },
            build: Build { status, ..Build::default() },
            ..Snapshot::default()
        })
    }
    fn capture(&self, req: &CaptureRequest, _deadline: Instant, _cancel: &CancelToken) -> Result<Vec<Shot>, String> {
        Ok(req.frames.iter().flat_map(|&f| req.planes.iter().map(move |&p| Shot { frame: f, plane: p, w: 16, h: 20, rgba: vec![200; 16 * 20 * 4] })).collect())
    }
    fn set(&self, _req: &SetRequest) -> Result<SetOutcome, String> {
        Ok(SetOutcome::default())
    }
    fn open(&self, id: &str) -> Result<(), String> {
        self.log.lock().unwrap().push(format!("open {id}"));
        Ok(())
    }
    fn effect_ids(&self) -> Result<Vec<String>, String> {
        Ok(vec!["fire/torch".into(), "ice/frost".into()])
    }
    fn seek(&self, _frame: usize) -> Result<(), String> {
        Ok(())
    }
    fn play(&self, _req: &PlayRequest) -> Result<(), String> {
        Ok(())
    }
}

fn quick() -> Limits {
    Limits { poll: Duration::from_millis(5), settle: Duration::from_secs(30), capture: Duration::from_secs(5) }
}

// ---------------------------------------------------------------- script pieces

/// What the driver asks of `omp` while it connects, in this order.
fn startup(models: Value, picker_rows: Value) -> Vec<Value> {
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

fn model(provider: &str, id: &str) -> Value {
    json!({"provider":provider,"id":id,"name":id})
}

fn row(provider: &str, id: &str, current: bool) -> Value {
    json!({"provider":provider,"id":id,"name":id,"roles":[],"thinking":[],"overContext":false,"current":current})
}

fn standard_startup() -> Vec<Value> {
    startup(json!([model("anthropic", "claude-sonnet-4-5")]), json!([row("anthropic", "claude-sonnet-4-5", true), row("anthropic", "claude-opus-5-5", false)]))
}

/// `omp` takes the prompt and the agent starts.
fn turn_start(prompt: Value) -> Vec<Value> {
    let mut m = json!({"type":"prompt"});
    for (k, v) in prompt.as_object().unwrap() {
        m[k] = v.clone();
    }
    vec![read(m), reply("prompt", ok("prompt", json!({"agentInvoked":true}))), send(json!({"type":"agent_start"}))]
}

/// An assistant message that streams in two deltas.
fn assistant(id: &str, first: &str, second: &str) -> Vec<Value> {
    let delta = |d: &str| send(json!({"type":"message_update","messageId":id,"message":{"role":"assistant"},"assistantMessageEvent":{"type":"text_delta","delta":d,"contentIndex":0}}));
    vec![
        send(json!({"type":"message_start","messageId":id,"message":{"role":"assistant","content":[]}})),
        delta(first),
        delta(second),
        send(json!({"type":"message_end","messageId":id,"message":{"role":"assistant","content":[{"type":"text","text":format!("{first}{second}")}]}})),
    ]
}

fn tool(id: &str, name: &str, args: Value, result: &str) -> Vec<Value> {
    vec![
        send(json!({"type":"tool_execution_start","toolCallId":id,"toolName":name,"args":args})),
        send(json!({"type":"tool_execution_end","toolCallId":id,"toolName":name,"isError":false,"result":{"content":[{"type":"text","text":result}]}})),
    ]
}

fn turn_end(status: &str) -> Vec<Value> {
    vec![send(json!({"type":"agent_end","messages":[],"isTerminal":true,"yielded":true})), reply("prompt", json!({"type":"prompt_result","agentInvoked":true,"status":status,"sessionSettled":true}))]
}

fn host_call(id: &str, name: &str, args: Value) -> Value {
    send(json!({"type":"host_tool_call","id":id,"toolCallId":format!("tc-{id}"),"toolName":name,"arguments":args}))
}

// ---------------------------------------------------------------- helpers

fn launch(script: &[Value]) -> Launch {
    Launch { config: config(script), probe_version: false, describe: None }
}

fn connect(script: &[Value]) -> (Chat, Arc<Host>) {
    let host = Arc::new(Host::default());
    let chat = Chat::new();
    chat.connect(launch(script), host.clone(), quick());
    let settled = chat.wait_for(T, |s| !matches!(s.connection, Connection::Idle | Connection::Connecting));
    assert!(settled && chat.read(|s| matches!(s.connection, Connection::Ready { .. })), "not connected: {:?}", chat.read(|s| s.connection.clone()));
    (chat, host)
}

fn rows(chat: &Chat) -> Vec<String> {
    chat.read(|s| {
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
    })
}

fn turn_over(chat: &Chat, n: u64) {
    assert!(chat.wait_for(T, |s| s.turns_ended() >= n), "the turn did not end: {:?}", rows(chat));
}

/// Closes `omp` and checks the script ran to its end: the fake exits 0 only then.
fn close_clean(chat: &Chat) {
    chat.close(T);
    assert!(chat.wait_for(T, |s| matches!(s.connection, Connection::Exited { .. })));
    let c = chat.read(|s| s.connection.clone());
    assert!(matches!(c, Connection::Exited { code: Some(0), .. }), "the fake did not finish its script: {c:?}");
}

// ---------------------------------------------------------------- tests: turns

fn a_reply_streams_in_order_and_the_turn_ends_with_the_prompt_result() {
    let s = script([standard_startup(), turn_start(json!({"message":"Studio: fire/torch.\n\nhello"})), assistant("a1", "Hello ", "there"), turn_end("completed"), vec![eof()]]);
    let (chat, _host) = connect(&s);
    assert_eq!(chat.read(|s| s.current_model().map(|m| m.label.clone())), Some("anthropic/claude-sonnet-4-5".into()), "the model comes from the picker's current row");
    assert_eq!(chat.read(|s| s.models.len()), 2);
    chat.send("hello", Some("Studio: fire/torch.".into()), None).unwrap();
    assert_eq!(chat.read(|s| s.turn), Turn::Running);
    turn_over(&chat, 1);
    assert_eq!(rows(&chat), ["user: hello", "assistant: Hello there"]);
    chat.read(|s| {
        assert_eq!((s.turn, s.last_end()), (Turn::Idle, Some(TurnEnd::Completed)));
        assert!(matches!(&s.items()[0], Item::User { context: Some(c), frame: None, .. } if c == "Studio: fire/torch."));
    });
    close_clean(&chat);
}

fn the_shown_frame_goes_with_the_prompt() {
    let png = [0u8, 0, 0];
    let s = script([standard_startup(), turn_start(json!({"message":"look","images":[{"type":"image","mimeType":"image/png","data":"AAAA"}]})), turn_end("completed"), vec![eof()]]);
    let (chat, _host) = connect(&s);
    chat.send("look", None, Some(png_attachment(&png, 3))).unwrap();
    turn_over(&chat, 1);
    assert!(chat.read(|s| matches!(&s.items()[0], Item::User { frame: Some(3), .. })), "the row remembers which frame went along");
    close_clean(&chat);
}

fn tool_calls_between_two_messages_keep_their_place() {
    let s = script([
        standard_startup(),
        turn_start(json!({"message":"go"})),
        assistant("a1", "Let me ", "look."),
        tool("t1", "read", json!({"path":"skills/pixelfx/SKILL.md"}), "# pixelfx"),
        assistant("a2", "It is ", "a skill."),
        turn_end("completed"),
        vec![eof()],
    ]);
    let (chat, _host) = connect(&s);
    chat.send("go", None, None).unwrap();
    turn_over(&chat, 1);
    assert_eq!(rows(&chat), ["user: go", "assistant: Let me look.", "tool read Done", "assistant: It is a skill."]);
    chat.read(|s| {
        let Item::Tool(t) = &s.items()[2] else { panic!() };
        assert_eq!((t.summary().as_str(), t.result.as_deref(), t.status), ("skills/pixelfx/SKILL.md", Some("# pixelfx"), ToolStatus::Done));
        assert_eq!(s.turn_tools(), ["read"]);
    });
    close_clean(&chat);
}

fn a_prompt_that_fails_shows_one_error_and_the_turn_returns_to_idle() {
    let failed = json!({"type":"prompt_result","agentInvoked":false,"status":"error","error":{"message":"No API key found for anthropic.\n\nUse /login","retryable":false},"sessionSettled":true});
    let s = script([
        standard_startup(),
        vec![
            read(json!({"type":"prompt","message":"go"})),
            reply("prompt", ok("prompt", json!({"agentInvoked":true}))),
            // the legacy error response of a prompt that fails before the agent, then the result
            reply("prompt", json!({"type":"response","command":"prompt","success":false,"error":"No API key found for anthropic."})),
            reply("prompt", failed),
            // the next prompt is accepted: the failed turn left nothing behind
            read(json!({"type":"prompt","message":"again"})),
            reply("prompt", ok("prompt", json!({"agentInvoked":true}))),
            send(json!({"type":"agent_start"})),
        ],
        turn_end("completed"),
        vec![eof()],
    ]);
    let (chat, _host) = connect(&s);
    chat.send("go", None, None).unwrap();
    turn_over(&chat, 1);
    let r = rows(&chat);
    assert_eq!(r.len(), 2, "{r:?}");
    assert!(r[1].starts_with("error: No API key found for anthropic.") && r[1].contains("/login"), "{r:?}");
    assert_eq!(chat.read(|s| (s.turn, s.last_end())), (Turn::Idle, Some(TurnEnd::Failed)));
    chat.send("again", None, None).unwrap();
    turn_over(&chat, 2);
    assert_eq!(chat.read(|s| s.last_end()), Some(TurnEnd::Completed));
    close_clean(&chat);
}

fn sending_while_the_agent_works_is_refused_and_changes_nothing() {
    let s = script([
        standard_startup(),
        turn_start(json!({"message":"one"})),
        vec![send(json!({"type":"message_start","messageId":"a1","message":{"role":"assistant","content":[]}})), read(json!({"type":"abort"})), reply("abort", ok("abort", json!({})))],
        turn_end("aborted"),
        vec![eof()],
    ]);
    let (chat, _host) = connect(&s);
    chat.send("one", None, None).unwrap();
    assert!(chat.wait_for(T, |s| s.items().len() == 2), "the agent's message did not start");
    let before = chat.read(|s| (s.items().to_vec(), s.turn));
    assert_eq!(chat.send("two", None, None), Err(SendError::Busy));
    assert_eq!(chat.read(|s| (s.items().to_vec(), s.turn)), before, "nothing of the refused message is in the transcript");
    chat.abort();
    turn_over(&chat, 1);
    close_clean(&chat);
}

fn stop_ends_the_turn_and_keeps_what_was_said() {
    let s = script([
        standard_startup(),
        turn_start(json!({"message":"go"})),
        vec![
            send(json!({"type":"message_start","messageId":"a1","message":{"role":"assistant","content":[]}})),
            send(json!({"type":"message_update","messageId":"a1","message":{"role":"assistant"},"assistantMessageEvent":{"type":"text_delta","delta":"Wor","contentIndex":0}})),
            read(json!({"type":"abort"})),
            reply("abort", ok("abort", json!({}))),
        ],
        turn_end("aborted"),
        vec![eof()],
    ]);
    let (chat, _host) = connect(&s);
    chat.send("go", None, None).unwrap();
    assert!(chat.wait_for(T, |s| s.last_assistant_text() == Some("Wor")), "{:?}", rows(&chat));
    chat.abort();
    assert!(matches!(chat.read(|s| s.turn), Turn::Aborting | Turn::Idle));
    turn_over(&chat, 1);
    assert_eq!(rows(&chat), ["user: go", "assistant: Wor", "notice: Stopped."]);
    assert_eq!(chat.read(|s| (s.turn, s.last_end())), (Turn::Idle, Some(TurnEnd::Aborted)));
    close_clean(&chat);
}

// ---------------------------------------------------------------- tests: host tools

fn a_host_tool_call_is_served_from_the_studio_state_while_the_turn_runs() {
    let s = script([
        standard_startup(),
        turn_start(json!({"message":"what is open?"})),
        vec![
            host_call("h1", "studio_state", json!({})),
            read(json!({"type":"host_tool_result","id":"h1","isError":{"$absent":true},"result":{"content":[{"type":"text"}]}})),
            host_call("h2", "studio_open", json!({"id":"fire/torc"})),
            read(json!({"type":"host_tool_result","id":"h2","isError":true,"result":{"content":[{"type":"text"}]}})),
            host_call("h3", "studio_open", json!({"id":"ice/frost"})),
            read(json!({"type":"host_tool_result","id":"h3","isError":{"$absent":true}})),
        ],
        tool("t1", "studio_state", json!({}), "{}"),
        turn_end("completed"),
        vec![eof()],
    ]);
    let (chat, host) = connect(&s);
    chat.send("what is open?", None, None).unwrap();
    turn_over(&chat, 1);
    assert_eq!(rows(&chat), ["user: what is open?", "tool studio_state Done"]);
    assert!(host.snapshots.load(Ordering::SeqCst) >= 1);
    assert_eq!(*host.log.lock().unwrap(), ["open ice/frost"], "the near-miss id was refused, the real one opened");
    close_clean(&chat);
}

fn studio_frames_answers_with_the_picture_as_an_image_block() {
    let s = script([
        standard_startup(),
        turn_start(json!({"message":"show"})),
        vec![
            host_call("h1", "studio_frames", json!({"frames":[3]})),
            read(json!({"type":"host_tool_result","id":"h1","isError":{"$absent":true},"result":{"content":[{"type":"text"},{"type":"text"},{"type":"image","mimeType":"image/png"}]}})),
        ],
        turn_end("completed"),
        vec![eof()],
    ]);
    let (chat, _host) = connect(&s);
    chat.send("show", None, None).unwrap();
    turn_over(&chat, 1);
    close_clean(&chat);
}

fn omp_cancelling_a_host_call_ends_its_wait() {
    // the build never finishes, so studio_check would wait the 30 s of the limits
    let s = script([
        standard_startup(),
        turn_start(json!({"message":"check"})),
        vec![
            host_call("h1", "studio_check", json!({})),
            json!({"op":"sleep","ms":100}),
            send(json!({"type":"host_tool_cancel","id":"c1","targetId":"h1"})),
            read(json!({"type":"host_tool_result","id":"h1","isError":true})),
        ],
        turn_end("completed"),
        vec![eof()],
    ]);
    let (chat, host) = connect(&s);
    host.building.store(true, Ordering::SeqCst);
    let started = Instant::now();
    chat.send("check", None, None).unwrap();
    turn_over(&chat, 1);
    assert!(started.elapsed() < Duration::from_secs(8), "the wait outlived the cancel: {:?}", started.elapsed());
    close_clean(&chat);
}

// ---------------------------------------------------------------- tests: sessions and models

fn a_new_session_starts_over_and_says_so() {
    let s = script([
        standard_startup(),
        turn_start(json!({"message":"hi"})),
        turn_end("completed"),
        vec![
            read(json!({"type":"new_session"})),
            reply("new_session", ok("new_session", json!({"cancelled":false}))),
            read(json!({"type":"set_host_tools"})),
            reply("set_host_tools", ok("set_host_tools", json!({"toolNames":[]}))),
            eof(),
        ],
    ]);
    let (chat, _host) = connect(&s);
    chat.send("hi", None, None).unwrap();
    turn_over(&chat, 1);
    let epoch = chat.read(|s| s.epoch());
    chat.new_session();
    assert!(chat.wait_for(T, |s| s.epoch() > epoch), "{:?}", rows(&chat));
    assert!(chat.wait_for(T, |s| s.items().len() == 1));
    assert!(rows(&chat)[0].starts_with("notice: New session"), "{:?}", rows(&chat));
    close_clean(&chat);
}

fn choosing_a_model_switches_it_and_a_refused_model_says_why() {
    let s = script([
        standard_startup(),
        vec![
            read(json!({"type":"set_model","provider":"anthropic","modelId":"claude-opus-5-5"})),
            reply("set_model", ok("set_model", model("anthropic", "claude-opus-5-5"))),
            read(json!({"type":"set_model","provider":"anthropic","modelId":"claude-nope"})),
            reply("set_model", json!({"type":"response","command":"set_model","success":false,"error":"Model not found: anthropic/claude-nope"})),
            eof(),
        ],
    ]);
    let (chat, _host) = connect(&s);
    chat.set_model("anthropic", "claude-opus-5-5");
    assert!(chat.wait_for(T, |s| s.current_model().is_some_and(|m| m.id == "claude-opus-5-5")));
    chat.set_model("anthropic", "claude-nope");
    assert!(chat.wait_for(T, |s| !s.items().is_empty()));
    assert_eq!(chat.read(|s| s.current_model().map(|m| m.id.clone())), Some("claude-opus-5-5".into()), "the model stays when the switch is refused");
    assert!(rows(&chat)[0].contains("Model not found: anthropic/claude-nope"), "{:?}", rows(&chat));
    close_clean(&chat);
}

// ---------------------------------------------------------------- tests: omp is not there, or goes away

fn a_missing_omp_makes_the_chat_unavailable_with_an_install_hint() {
    let chat = Chat::new();
    let config = SpawnConfig::new(PathBuf::from("/nonexistent/dir/omp-for-the-test"));
    chat.connect(Launch { config, probe_version: false, describe: None }, Arc::new(Host::default()), quick());
    assert!(chat.wait_for(T, |s| matches!(s.connection, Connection::Unavailable(_))));
    let Connection::Unavailable(u) = chat.read(|s| s.connection.clone()) else { unreachable!() };
    assert!(matches!(&u, Unavailable::MissingBinary { program } if program.contains("omp-for-the-test")), "{u:?}");
    assert!(u.hint().contains("Install omp"));
    assert_eq!(chat.send("hi", None, None), Err(SendError::NotReady));
}

fn omp_without_a_login_exits_before_ready_and_the_chat_says_to_log_in() {
    // omp 19.6.0 with no default model and no credentials: nothing on stdout, this on stderr, exit 1
    let s = vec![json!({"op":"stderr","text":"No default model selected. Use /login, set an API key environment variable, or select a local model with /model or --model."}), json!({"op":"exit","code":1})];
    let mut config = config(&s);
    config.inherit_stderr = false;
    let chat = Chat::new();
    chat.connect(Launch { config, probe_version: false, describe: None }, Arc::new(Host::default()), quick());
    assert!(chat.wait_for(T, |s| matches!(s.connection, Connection::Unavailable(_))));
    let Connection::Unavailable(u) = chat.read(|s| s.connection.clone()) else { unreachable!() };
    assert!(matches!(&u, Unavailable::NoLogin { detail } if detail.starts_with("No default model selected")), "{u:?}");
    assert!(u.hint().contains("/login"));
}

fn a_model_without_credentials_is_a_missing_login_too() {
    // with --model chosen omp starts, but no model is available to it
    let mut setup = startup(json!([]), json!([]));
    setup.truncate(setup.len() - 2); // it never asks for the picker
    let s = script([setup, vec![eof()]]);
    let chat = Chat::new();
    chat.connect(launch(&s), Arc::new(Host::default()), quick());
    assert!(chat.wait_for(T, |s| matches!(s.connection, Connection::Unavailable(_))));
    assert!(matches!(chat.read(|s| s.connection.clone()), Connection::Unavailable(Unavailable::NoLogin { .. })));
}

fn omp_dying_mid_turn_ends_the_turn_with_an_error_and_a_reconnect_starts_a_new_session() {
    let first = script([standard_startup(), turn_start(json!({"message":"go"})), assistant("a1", "Par", "t"), vec![json!({"op":"exit","code":1})]]);
    let (chat, host) = connect(&first);
    chat.send("go", None, None).unwrap();
    assert!(chat.wait_for(T, |s| matches!(s.connection, Connection::Exited { .. })), "{:?}", rows(&chat));
    assert_eq!(chat.read(|s| (s.turn, s.last_end(), matches!(s.connection, Connection::Exited { code: Some(1), .. }))), (Turn::Idle, Some(TurnEnd::Failed), true));
    assert_eq!(rows(&chat), ["user: go", "assistant: Part", "error: omp stopped while the agent was working."]);
    assert_eq!(chat.send("more", None, None), Err(SendError::NotReady));

    let second = script([standard_startup(), turn_start(json!({"message":"again"})), assistant("b1", "Back.", ""), turn_end("completed"), vec![eof()]]);
    chat.connect(launch(&second), host, quick());
    assert!(chat.wait_for(T, |s| matches!(s.connection, Connection::Ready { .. })));
    assert!(rows(&chat)[3].starts_with("notice: Connected again"), "{:?}", rows(&chat));
    chat.send("again", None, None).unwrap();
    turn_over(&chat, 2);
    assert_eq!(rows(&chat)[4..], ["user: again", "assistant: Back."]);
    close_clean(&chat);
}

fn closing_while_the_agent_works_stops_it_and_omp_exits_cleanly() {
    let s = script([
        standard_startup(),
        turn_start(json!({"message":"go"})),
        vec![send(json!({"type":"message_start","messageId":"a1","message":{"role":"assistant","content":[]}})), read(json!({"type":"abort"})), reply("abort", ok("abort", json!({})))],
        turn_end("aborted"),
        vec![eof()],
    ]);
    let (chat, _host) = connect(&s);
    chat.send("go", None, None).unwrap();
    assert!(chat.wait_for(T, |s| s.items().len() == 2), "the agent's message did not start");
    close_clean(&chat);
    assert_eq!(chat.read(|s| s.turn), Turn::Idle, "the stopped turn is over, not stuck running");
}

// ---------------------------------------------------------------- tests: the sentences of the tool rows

/// The describer's `omp` up to its model: it lists a Haiku (twice, one dated) among others and gets the plain one.
fn describer_startup() -> Vec<Value> {
    script([
        v2(),
        vec![
            read(json!({"type":"get_available_models"})),
            reply("get_available_models", ok("get_available_models", json!({"models":[model("anthropic", "claude-sonnet-4-5"), model("anthropic", "claude-haiku-4-5-20251001"), model("anthropic", "claude-3-5-haiku-20241022"), model("anthropic", "claude-haiku-4-5")]}))),
            read(json!({"type":"set_model","provider":"anthropic","modelId":"claude-haiku-4-5","thinkingLevel":"off"})),
            reply("set_model", ok("set_model", model("anthropic", "claude-haiku-4-5"))),
        ],
    ])
}

/// One request of the describer, answered with `text` after `delay_ms`.
fn describer_answer(delay_ms: u64, text: &str) -> Vec<Value> {
    vec![
        read(json!({"type":"prompt"})),
        reply("prompt", ok("prompt", json!({"agentInvoked":true}))),
        json!({"op":"sleep","ms":delay_ms}),
        send(json!({"type":"message_end","messageId":"d1","message":{"role":"assistant","content":[{"type":"text","text":text}]}})),
        reply("prompt", json!({"type":"prompt_result","agentInvoked":true,"status":"completed","sessionSettled":true})),
    ]
}

fn connect_described(main: &[Value], describer: Option<Describe>) -> Chat {
    let chat = Chat::new();
    chat.connect(Launch { config: config(main), probe_version: false, describe: describer }, Arc::new(Host::default()), quick());
    assert!(chat.wait_for(T, |s| matches!(s.connection, Connection::Ready { .. })), "not connected: {:?}", chat.read(|s| s.connection.clone()));
    chat
}

fn described_by(script: &[Value], timeout_ms: u64) -> Option<Describe> {
    let mut d = Describe::new(config(script));
    d.timeout = Duration::from_millis(timeout_ms);
    Some(d)
}

/// The description and the placeholder of each tool row, in order.
fn tool_rows(chat: &Chat) -> Vec<(String, Option<String>)> {
    chat.read(|s| s.items().iter().filter_map(|i| if let Item::Tool(t) = i { Some((t.headline(), t.description.clone())) } else { None }).collect())
}

fn a_tool_row_shows_its_placeholder_then_the_sentence_in_place() {
    let main = script([standard_startup(), turn_start(json!({"message":"go"})), assistant("a1", "Let me ", "look."), tool("t1", "read", json!({"path":"a/b.rs"}), "# x"), assistant("a2", "Done", "."), turn_end("completed"), vec![eof()]]);
    let describer = script([describer_startup(), describer_answer(500, "\"Reading the torch effect's source.\""), vec![eof()]]);
    let chat = connect_described(&main, described_by(&describer, 5000));
    chat.send("go", None, None).unwrap();
    assert!(chat.wait_for(T, |s| s.items().iter().any(|i| matches!(i, Item::Tool(_)))));
    let order = ["user: go", "assistant: Let me look.", "tool read Done", "assistant: Done."];
    assert_eq!(tool_rows(&chat), [("read a/b.rs".to_string(), None)], "until the sentence comes the row shows the call");
    turn_over(&chat, 1);
    assert!(chat.wait_for(T, |s| s.undescribed_tools() == 0), "{:?}", tool_rows(&chat));
    assert_eq!(tool_rows(&chat), [("Reading the torch effect's source.".to_string(), Some("Reading the torch effect's source.".to_string()))], "quotes of the model are dropped");
    assert_eq!(rows(&chat), order, "the rows are where they were");
    assert_eq!(chat.read(|s| s.describer_model.clone()), Some("anthropic/claude-haiku-4-5".into()));
    close_clean(&chat);
}

fn the_intent_of_the_call_is_its_placeholder_when_it_has_one() {
    let main = script([standard_startup(), turn_start(json!({"message":"go"})), tool("t1", "read", json!({"path":"a/b.rs","i":"Reading model role settings"}), "# x"), turn_end("completed"), vec![eof()]]);
    let describer = script([describer_startup(), describer_answer(500, "Reading the role settings."), vec![eof()]]);
    let chat = connect_described(&main, described_by(&describer, 5000));
    chat.send("go", None, None).unwrap();
    turn_over(&chat, 1);
    assert_eq!(tool_rows(&chat), [("Reading model role settings".to_string(), None)]);
    assert!(chat.wait_for(T, |s| s.undescribed_tools() == 0));
    assert_eq!(tool_rows(&chat)[0].0, "Reading the role settings.");
    chat.read(|s| {
        let Item::Tool(t) = &s.items()[1] else { panic!() };
        assert_eq!((t.name.as_str(), t.args["path"].as_str()), ("read", Some("a/b.rs")), "expanding still shows the call itself");
    });
    close_clean(&chat);
}

/// A turn whose one tool call stays at its placeholder, and ends as any turn does.
fn placeholder_stays_and_the_turn_is_unaffected(chat: &Chat) {
    chat.send("go", None, None).unwrap();
    turn_over(chat, 1);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(tool_rows(chat), [("read a/b.rs".to_string(), None)]);
    assert_eq!(rows(chat), ["user: go", "tool read Done"], "no error or notice rows");
    assert_eq!(chat.read(|s| s.last_end()), Some(TurnEnd::Completed));
    close_clean(chat);
}

fn one_tool_turn() -> Vec<Value> {
    script([standard_startup(), turn_start(json!({"message":"go"})), tool("t1", "read", json!({"path":"a/b.rs"}), "# x"), turn_end("completed"), vec![eof()]])
}

fn a_missing_describer_leaves_the_placeholder_and_the_turn_unaffected() {
    let chat = connect_described(&one_tool_turn(), Some(Describe::new(SpawnConfig::new("/nonexistent/omp-for-the-describer"))));
    placeholder_stays_and_the_turn_is_unaffected(&chat);
}

fn a_describer_without_a_haiku_model_leaves_the_placeholder() {
    let describer = script([v2(), vec![read(json!({"type":"get_available_models"})), reply("get_available_models", ok("get_available_models", json!({"models":[model("anthropic", "claude-sonnet-4-5")]}))), eof()]]);
    let chat = connect_described(&one_tool_turn(), described_by(&describer, 5000));
    placeholder_stays_and_the_turn_is_unaffected(&chat);
    assert_eq!(chat.read(|s| s.describer_model.clone()), None);
}

fn a_slow_describer_times_out_and_the_placeholder_stays() {
    let describer = script([describer_startup(), describer_answer(5000, "Reading the file."), vec![eof()]]);
    let chat = connect_described(&one_tool_turn(), described_by(&describer, 300));
    let started = Instant::now();
    placeholder_stays_and_the_turn_is_unaffected(&chat);
    assert!(started.elapsed() < Duration::from_secs(6), "closing does not wait for the slow describer");
}

fn a_sentence_that_comes_after_a_new_session_is_dropped() {
    let main = script([
        standard_startup(),
        turn_start(json!({"message":"go"})),
        tool("t1", "read", json!({"path":"a/b.rs"}), "# x"),
        turn_end("completed"),
        vec![read(json!({"type":"new_session"})), reply("new_session", ok("new_session", json!({"cancelled":false}))), read(json!({"type":"set_host_tools"})), reply("set_host_tools", ok("set_host_tools", json!({"toolNames":[]}))), eof()],
    ]);
    let describer = script([describer_startup(), describer_answer(1000, "Reading the file."), vec![eof()]]);
    let chat = connect_described(&main, described_by(&describer, 5000));
    chat.send("go", None, None).unwrap();
    turn_over(&chat, 1);
    assert!(chat.wait_for(T, |s| s.describer_model.is_some()), "the describer is working on it");
    let epoch = chat.read(|s| s.epoch());
    chat.new_session();
    assert!(chat.wait_for(T, |s| s.epoch() > epoch && s.items().len() == 1));
    std::thread::sleep(Duration::from_millis(2000));
    let rows = rows(&chat);
    assert!(rows.len() == 1 && rows[0].starts_with("notice: New session"), "the late sentence made no row and no change: {rows:?}");
    close_clean(&chat);
}

fn a_long_answer_of_several_lines_is_cut_to_one_short_line() {
    let answer = "\n**Reading the torch effect's source file and thinking about how the flame is built up from many small parts.**\nA second line that must not show.";
    let describer = script([describer_startup(), describer_answer(0, answer), vec![eof()]]);
    let chat = connect_described(&one_tool_turn(), described_by(&describer, 5000));
    chat.send("go", None, None).unwrap();
    turn_over(&chat, 1);
    assert!(chat.wait_for(T, |s| s.undescribed_tools() == 0));
    let sentence = tool_rows(&chat)[0].1.clone().unwrap();
    assert!(sentence.starts_with("Reading the torch effect's source file") && sentence.chars().count() <= 90 && !sentence.contains('\n') && !sentence.contains('*') && !sentence.contains("second"), "{sentence}");
    close_clean(&chat);
}

fn calls_that_wait_together_are_described_in_one_request() {
    let main = script([
        standard_startup(),
        turn_start(json!({"message":"go"})),
        tool("t1", "read", json!({"path":"a.rs"}), "x"),
        tool("t2", "studio_set", json!({"options":{"puffs":12}}), "ok"),
        tool("t3", "studio_frames", json!({}), "pictures"),
        turn_end("completed"),
        vec![eof()],
    ]);
    // one prompt for all three: a second request would find the fake with nothing left to read, and it would exit
    let describer = script([describer_startup(), describer_answer(0, "1. Reading a source file.\n2. Setting puffs to 12.\n3. Looking at the frames."), vec![eof()]]);
    let chat = connect_described(&main, described_by(&describer, 5000));
    chat.send("go", None, None).unwrap();
    turn_over(&chat, 1);
    assert!(chat.wait_for(T, |s| s.undescribed_tools() == 0), "{:?}", tool_rows(&chat));
    let sentences: Vec<String> = tool_rows(&chat).into_iter().map(|r| r.0).collect();
    assert_eq!(sentences, ["Reading a source file.", "Setting puffs to 12.", "Looking at the frames."]);
    close_clean(&chat);
}

const TESTS: Tests = &[
    ("a_reply_streams_in_order_and_the_turn_ends_with_the_prompt_result", a_reply_streams_in_order_and_the_turn_ends_with_the_prompt_result, false),
    ("the_shown_frame_goes_with_the_prompt", the_shown_frame_goes_with_the_prompt, false),
    ("tool_calls_between_two_messages_keep_their_place", tool_calls_between_two_messages_keep_their_place, false),
    ("a_prompt_that_fails_shows_one_error_and_the_turn_returns_to_idle", a_prompt_that_fails_shows_one_error_and_the_turn_returns_to_idle, false),
    ("sending_while_the_agent_works_is_refused_and_changes_nothing", sending_while_the_agent_works_is_refused_and_changes_nothing, false),
    ("stop_ends_the_turn_and_keeps_what_was_said", stop_ends_the_turn_and_keeps_what_was_said, false),
    ("a_host_tool_call_is_served_from_the_studio_state_while_the_turn_runs", a_host_tool_call_is_served_from_the_studio_state_while_the_turn_runs, false),
    ("studio_frames_answers_with_the_picture_as_an_image_block", studio_frames_answers_with_the_picture_as_an_image_block, false),
    ("omp_cancelling_a_host_call_ends_its_wait", omp_cancelling_a_host_call_ends_its_wait, false),
    ("a_new_session_starts_over_and_says_so", a_new_session_starts_over_and_says_so, false),
    ("choosing_a_model_switches_it_and_a_refused_model_says_why", choosing_a_model_switches_it_and_a_refused_model_says_why, false),
    ("a_missing_omp_makes_the_chat_unavailable_with_an_install_hint", a_missing_omp_makes_the_chat_unavailable_with_an_install_hint, false),
    ("omp_without_a_login_exits_before_ready_and_the_chat_says_to_log_in", omp_without_a_login_exits_before_ready_and_the_chat_says_to_log_in, false),
    ("a_model_without_credentials_is_a_missing_login_too", a_model_without_credentials_is_a_missing_login_too, false),
    ("omp_dying_mid_turn_ends_the_turn_with_an_error_and_a_reconnect_starts_a_new_session", omp_dying_mid_turn_ends_the_turn_with_an_error_and_a_reconnect_starts_a_new_session, false),
    ("closing_while_the_agent_works_stops_it_and_omp_exits_cleanly", closing_while_the_agent_works_stops_it_and_omp_exits_cleanly, false),
    ("a_tool_row_shows_its_placeholder_then_the_sentence_in_place", a_tool_row_shows_its_placeholder_then_the_sentence_in_place, false),
    ("the_intent_of_the_call_is_its_placeholder_when_it_has_one", the_intent_of_the_call_is_its_placeholder_when_it_has_one, false),
    ("a_missing_describer_leaves_the_placeholder_and_the_turn_unaffected", a_missing_describer_leaves_the_placeholder_and_the_turn_unaffected, false),
    ("a_describer_without_a_haiku_model_leaves_the_placeholder", a_describer_without_a_haiku_model_leaves_the_placeholder, false),
    ("a_slow_describer_times_out_and_the_placeholder_stays", a_slow_describer_times_out_and_the_placeholder_stays, false),
    ("a_sentence_that_comes_after_a_new_session_is_dropped", a_sentence_that_comes_after_a_new_session_is_dropped, false),
    ("a_long_answer_of_several_lines_is_cut_to_one_short_line", a_long_answer_of_several_lines_is_cut_to_one_short_line, false),
    ("calls_that_wait_together_are_described_in_one_request", calls_that_wait_together_are_described_in_one_request, false),
];

fn main() {
    run_main(TESTS);
}
