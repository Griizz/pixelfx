//! The chats of several effects against scripted fake `omp`s: a turn that goes on while another effect is open, two
//! turns at once, a restart that resumes the stored session, and a turn the quit cut off.
//!
//! No libtest harness (see `fake_omp`): `main` is the runner.

mod fake_omp;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fake_omp::*;
use pixelfx_studio::chat::{Chat, Connection, Item, Launch, Turn, TurnEnd};
use pixelfx_studio::editor::Editor;
use pixelfx_studio::host_tools::{CaptureRequest, Limits, PlayRequest, SetOutcome, SetRequest, Shot, Snapshot, StudioState};
use pixelfx_studio::rpc::CancelToken;
use pixelfx_studio::scan::FX_DIR;
use pixelfx_studio::sessions::{Env, Sessions, Spec, Symbol};
use pixelfx_studio::store::{self, Store};
use serde_json::{json, Value};

const T: Duration = Duration::from_secs(10);
const A: &str = "fire/torch";
const B: &str = "ice/frost";

struct NoHost;
impl StudioState for NoHost {
    fn snapshot(&self) -> Result<Snapshot, String> {
        Err("none".into())
    }
    fn capture(&self, _: &CaptureRequest, _: Instant, _: &CancelToken) -> Result<Vec<Shot>, String> {
        Err("none".into())
    }
    fn set(&self, _: &SetRequest) -> Result<SetOutcome, String> {
        Err("none".into())
    }
    fn open(&self, _: &str) -> Result<(), String> {
        Err("none".into())
    }
    fn effect_ids(&self) -> Result<Vec<String>, String> {
        Err("none".into())
    }
    fn seek(&self, _: usize) -> Result<(), String> {
        Err("none".into())
    }
    fn play(&self, _: &PlayRequest) -> Result<(), String> {
        Err("none".into())
    }
}

/// A scratch directory with a repository (two effects) and a data directory for the index and the sessions.
struct World {
    root: PathBuf,
}

impl World {
    fn new(name: &str) -> World {
        let root = std::env::temp_dir().join(format!("pixelfx-studio-sessions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for id in [A, B] {
            let p = root.join("repo").join(FX_DIR).join(format!("{id}.rs"));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "pub static EFFECT: Effect = Effect::EMPTY;\n").unwrap();
        }
        std::fs::write(root.join("repo").join(FX_DIR).join("index.rs"), "// index\n").unwrap();
        World { root }
    }
    fn editor(&self) -> Editor {
        Editor::new(&self.root.join("repo")).unwrap()
    }
    fn data(&self) -> PathBuf {
        self.root.join("data")
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The scripts the fake `omp`s of each effect play, one per start, and the arguments each start had.
#[derive(Default)]
struct Plan {
    scripts: Mutex<HashMap<String, VecDeque<Vec<Value>>>>,
    starts: Mutex<Vec<(String, Vec<String>)>>,
}

impl Plan {
    fn next(&self, effect: &str, script: Vec<Value>) {
        self.scripts.lock().unwrap().entry(effect.to_string()).or_default().push_back(script);
    }
    fn starts_of(&self, effect: &str) -> usize {
        self.starts.lock().unwrap().iter().filter(|(e, _)| e == effect).count()
    }
}

fn sessions(dir: &Path, plan: &Arc<Plan>) -> Sessions {
    let p = Arc::clone(plan);
    let env = Env {
        launch: Box::new(move |spec: &Spec| {
            let script = p.scripts.lock().unwrap().get_mut(spec.effect).and_then(VecDeque::pop_front).unwrap_or_else(|| panic!("an omp was started for {} that no script was planned for", spec.effect));
            p.starts.lock().unwrap().push((spec.effect.to_string(), spec.args().iter().map(|a| a.to_string_lossy().into_owned()).collect()));
            let mut config = config(&script);
            for a in spec.args() {
                config = config.arg(a);
            }
            Launch { config, probe_version: false, describer: None, scope: String::new() }
        }),
        host: Box::new(|_| Arc::new(NoHost)),
        limits: Limits { poll: Duration::from_millis(5), settle: Duration::from_secs(30), capture: Duration::from_secs(5) },
        describe: None,
    };
    Sessions::new(Store::open(dir, store::now()), env)
}

/// What `omp` did in a turn: takes the prompt (anything), waits `ms`, answers `reply`.
fn turn(session_has: &[&str], ms: u64, reply: &str) -> Vec<Value> {
    script([vec![has_args(session_has)], standard_startup(), turn_start(json!({})), vec![json!({"op":"sleep","ms":ms})], assistant("a1", reply, ""), turn_end("completed"), vec![eof()]])
}

fn rows(chat: &Chat) -> Vec<String> {
    chat.read(|s| {
        s.items()
            .iter()
            .map(|i| match i {
                Item::User { text, .. } => format!("user: {text}"),
                Item::Assistant { text, .. } => format!("assistant: {text}"),
                Item::Tool(t) => format!("tool {}", t.name),
                Item::Notice(t) => format!("notice: {t}"),
                Item::Error(t) => format!("error: {t}"),
            })
            .collect()
    })
}

/// Ticks `sessions` (as the application does) until `done` holds.
fn until(s: &mut Sessions, ed: &mut Editor, open: Option<&str>, what: &str, done: impl Fn(&Sessions) -> bool) {
    let end = Instant::now() + T;
    while !done(s) {
        assert!(Instant::now() < end, "timed out waiting for: {what}");
        s.sync(open, ed.history_mut());
        std::thread::sleep(Duration::from_millis(5));
    }
    s.sync(open, ed.history_mut());
}

fn say(s: &mut Sessions, ed: &mut Editor, effect: &str, text: &str) {
    s.send(effect, &format!("{FX_DIR}/{effect}.rs"), text, None, None, ed.history_mut(), "Agent").unwrap();
}

/// The session file `omp` writes for one exchange (the fake writes none).
fn session_file(data: &Path, id: &str, user: &str, reply: &str) {
    let dir = data.join("sessions");
    std::fs::create_dir_all(&dir).unwrap();
    let line = |v: Value| v.to_string();
    let text = [
        line(json!({"type":"session","version":3,"id":id,"cwd":"/tmp"})),
        line(json!({"type":"message","id":"u1","message":{"role":"user","content":[{"type":"text","text":user}],"attribution":"user"}})),
        line(json!({"type":"message","id":"a1","message":{"role":"assistant","content":[{"type":"text","text":reply}],"stopReason":"stop"}})),
    ]
    .join("\n");
    std::fs::write(dir.join(format!("2026-12-13T10-00-00-000Z_{id}.jsonl")), text + "\n").unwrap();
}


// ---------------------------------------------------------------- tests

fn a_turn_goes_on_while_another_effect_is_open_and_leaves_an_unseen_mark_until_it_is_opened() {
    let w = World::new("background");
    let plan = Arc::new(Plan::default());
    let (mut s, mut ed) = (sessions(&w.data(), &plan), w.editor());
    plan.next(A, turn(&["--session-id"], 400, "Done in A."));

    s.open(A);
    say(&mut s, &mut ed, A, "make it bluer");
    // the author goes to B: an empty chat that is usable, and A's turn goes on
    let b = s.open(B);
    assert_eq!(rows(&b), Vec::<String>::new());
    assert!(b.read(|s| s.can_send("hello").is_ok()) && !s.turn_active(B) && s.turn_active(A));
    assert_eq!((s.symbol(A), s.symbol(B)), (Symbol::Running, Symbol::None));
    assert_eq!(plan.starts_of(B), 0, "no omp for an effect that has no message yet");

    until(&mut s, &mut ed, Some(B), "A's turn to end", |s| !s.turn_active(A));
    assert_eq!(s.symbol(A), Symbol::Unseen);
    let a = s.chat(A).unwrap();
    assert!(a.wait_for(T, |s| s.connection == Connection::Idle), "the process of a background effect is closed once its turn has ended: {:?}", a.read(|s| s.connection.clone()));
    assert_eq!(a.read(|s| s.last_end()), Some(TurnEnd::Completed));

    // opening A shows the whole reply and clears the mark; the process starts again only with the next message
    let a = s.open(A);
    assert_eq!(rows(&a), ["user: make it bluer", "assistant: Done in A."]);
    assert_eq!(s.symbol(A), Symbol::Stored);
    assert_eq!(plan.starts_of(A), 1);
    s.close(T);
}

fn two_turns_at_once_keep_their_events_apart() {
    let w = World::new("two");
    let plan = Arc::new(Plan::default());
    let (mut s, mut ed) = (sessions(&w.data(), &plan), w.editor());
    plan.next(A, turn(&["--session-id"], 300, "Alpha."));
    plan.next(B, turn(&["--session-id"], 100, "Beta."));

    s.open(A);
    say(&mut s, &mut ed, A, "one");
    s.open(B);
    say(&mut s, &mut ed, B, "two");
    assert!(s.turn_active(A) && s.turn_active(B));
    let ids = (s.session_id(A).unwrap(), s.session_id(B).unwrap());
    assert_ne!(ids.0, ids.1, "each effect has a session of its own");

    until(&mut s, &mut ed, Some(B), "both turns to end", |s| !s.busy());
    assert_eq!(rows(&s.chat(A).unwrap()), ["user: one", "assistant: Alpha."]);
    assert_eq!(rows(&s.chat(B).unwrap()), ["user: two", "assistant: Beta."]);
    assert_eq!((s.symbol(A), s.symbol(B)), (Symbol::Unseen, Symbol::Stored), "the open effect's own turn is seen");
    s.close(T);
}

fn after_a_restart_the_stored_session_shows_and_the_next_message_resumes_it() {
    let w = World::new("restart");
    let plan = Arc::new(Plan::default());
    let id = {
        let (mut s, mut ed) = (sessions(&w.data(), &plan), w.editor());
        plan.next(A, turn(&["--session-id"], 0, "ok"));
        s.open(A);
        say(&mut s, &mut ed, A, "Remember the word plum. Reply ok.");
        until(&mut s, &mut ed, Some(A), "the turn to end", |s| !s.turn_active(A));
        let id = s.session_id(A).unwrap();
        s.close(T);
        id
    };
    // omp wrote the conversation under that id (the fake does not)
    session_file(&w.data(), &id, "Remember the word plum. Reply ok.", "ok");

    // Studio starts again: nothing is running, nothing was asked of omp, the transcript is there
    let plan = Arc::new(Plan::default());
    let (mut s, mut ed) = (sessions(&w.data(), &plan), w.editor());
    assert!(s.has_session(A) && !s.has_session(B));
    assert_eq!(s.symbol(A), Symbol::Stored);
    let a = s.open(A);
    assert_eq!(rows(&a), ["user: Remember the word plum. Reply ok.", "assistant: ok"]);
    assert_eq!((a.read(|s| s.connection.clone()), plan.starts_of(A)), (Connection::Idle, 0));

    // the next message goes to an omp started on the same session
    plan.next(A, turn(&["--session-id", &id], 0, "plum"));
    say(&mut s, &mut ed, A, "Which word?");
    until(&mut s, &mut ed, Some(A), "the resumed turn to end", |s| !s.turn_active(A));
    assert_eq!(rows(&a), ["user: Remember the word plum. Reply ok.", "assistant: ok", "user: Which word?", "assistant: plum"]);
    assert_eq!(s.session_id(A), Some(id), "still the same session");
    s.close(T);
}

fn a_turn_the_quit_cut_off_is_marked_interrupted_after_the_restart_and_the_session_is_usable() {
    let w = World::new("cut");
    let plan = Arc::new(Plan::default());
    let id = {
        let (mut s, mut ed) = (sessions(&w.data(), &plan), w.editor());
        // omp is working when Studio quits: it is asked to stop
        plan.next(
            A,
            script([
                vec![has_args(&["--session-id"])],
                standard_startup(),
                turn_start(json!({})),
                vec![send(json!({"type":"message_start","messageId":"a1","message":{"role":"assistant","content":[]}})), read(json!({"type":"abort"})), reply("abort", ok("abort", json!({})))],
                turn_end("aborted"),
                vec![eof()],
            ]),
        );
        s.open(A);
        say(&mut s, &mut ed, A, "go");
        assert!(s.chat(A).unwrap().wait_for(T, |s| s.items().len() == 2), "the agent started");
        s.close(T);
        s.session_id(A).unwrap()
    };
    session_file(&w.data(), &id, "go", "Working on");

    let plan = Arc::new(Plan::default());
    let (mut s, mut ed) = (sessions(&w.data(), &plan), w.editor());
    let a = s.open(A);
    let r = rows(&a);
    assert_eq!(r[..2], ["user: go", "assistant: Working on"]);
    assert!(r[2].contains("nterrupted"), "the cut-off turn is marked: {r:?}");
    assert_eq!(a.read(|s| (s.turn, s.last_end(), s.broken.clone())), (Turn::Idle, Some(TurnEnd::Failed), None));
    plan.next(A, turn(&["--session-id", &id], 0, "Back."));
    say(&mut s, &mut ed, A, "again");
    until(&mut s, &mut ed, Some(A), "the turn to end", |s| !s.turn_active(A));
    assert_eq!(rows(&a).last().map(String::as_str), Some("assistant: Back."));
    s.close(T);
}

fn a_new_session_is_refused_while_its_turn_runs_and_never_touches_the_other_effects_turn() {
    let w = World::new("fresh");
    let plan = Arc::new(Plan::default());
    let (mut s, mut ed) = (sessions(&w.data(), &plan), w.editor());
    plan.next(A, turn(&["--session-id"], 300, "A."));
    plan.next(B, turn(&["--session-id"], 0, "B."));
    s.open(A);
    say(&mut s, &mut ed, A, "one");
    s.open(B);
    say(&mut s, &mut ed, B, "two");
    until(&mut s, &mut ed, Some(B), "B's turn to end", |s| !s.turn_active(B));
    assert!(s.new_session(A).is_err(), "A is working");
    assert!(s.new_session(B).is_ok());
    assert!(s.turn_active(A) && s.has_session(A) && !s.has_session(B));
    until(&mut s, &mut ed, Some(B), "A's turn to end", |s| !s.turn_active(A));
    assert_eq!(rows(&s.chat(A).unwrap()), ["user: one", "assistant: A."]);
    s.close(T);
}

const TESTS: Tests = &[
    ("a_turn_goes_on_while_another_effect_is_open_and_leaves_an_unseen_mark_until_it_is_opened", a_turn_goes_on_while_another_effect_is_open_and_leaves_an_unseen_mark_until_it_is_opened, false),
    ("two_turns_at_once_keep_their_events_apart", two_turns_at_once_keep_their_events_apart, false),
    ("after_a_restart_the_stored_session_shows_and_the_next_message_resumes_it", after_a_restart_the_stored_session_shows_and_the_next_message_resumes_it, false),
    ("a_turn_the_quit_cut_off_is_marked_interrupted_after_the_restart_and_the_session_is_usable", a_turn_the_quit_cut_off_is_marked_interrupted_after_the_restart_and_the_session_is_usable, false),
    ("a_new_session_is_refused_while_its_turn_runs_and_never_touches_the_other_effects_turn", a_new_session_is_refused_while_its_turn_runs_and_never_touches_the_other_effects_turn, false),
];

fn main() {
    run_main(TESTS);
}
