//! The chats of all effects, without a window: one session per effect (its transcript, its turn, its `omp` process,
//! its stored record), and the rules that tie them to what the author looks at.
//!
//! * An effect has at most one current session. It is made with the first message (no process before that), kept in
//!   the index of [`crate::store`] and resumed by `omp` itself (`--session-id`) with the next message after a restart.
//! * A turn goes on when the author opens another effect. The process of the effect that is open stays; one of an
//!   effect that is not open is closed (gracefully, its session stays stored) as soon as its turn has ended.
//! * A turn that ends while the author is looking elsewhere leaves the effect with an "unseen" result until it is
//!   opened.
//! * Each session has its own turn snapshot ([`TurnTracker`]): "Revert this turn" belongs to the session whose panel is
//!   shown, which is the open effect's.
//!
//! The describer of the tool rows is one process for all sessions.

use crate::chat::{Attachment, Chat, Connection, Launch, Start, Turn, TurnEnd};
use crate::describe::{Describe, Described, Describer, Sink};
use crate::history::{History, Indexed};
use crate::host_tools::{Limits, StudioState};
use crate::store::{self, Store, Unreadable};
use crate::turn::TurnTracker;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// What the effects list shows of an effect's chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// No chat.
    None,
    /// A chat is stored.
    Stored,
    /// A turn ended while the author was elsewhere.
    Unseen,
    /// ... and it ended in an error.
    UnseenError,
    /// A turn is running.
    Running,
}

impl Symbol {
    pub fn tooltip(self) -> Option<&'static str> {
        match self {
            Symbol::None => None,
            Symbol::Stored => Some("This effect has a chat with the agent."),
            Symbol::Unseen => Some("The agent finished here while you were looking at another effect."),
            Symbol::UnseenError => Some("The agent's turn here ended in an error while you were looking at another effect."),
            Symbol::Running => Some("The agent is working on this effect."),
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Symbol::None => "none",
            Symbol::Stored => "chat",
            Symbol::Unseen => "unseen",
            Symbol::UnseenError => "unseen-error",
            Symbol::Running => "running",
        }
    }
}

/// What a group of effects shows when it is folded: running before unseen (an error before a plain result); a stored
/// chat is not worth a mark on a folded header.
pub fn aggregate(symbols: impl IntoIterator<Item = Symbol>) -> Symbol {
    symbols.into_iter().fold(Symbol::None, |acc, s| match (acc, s) {
        (Symbol::Running, _) | (_, Symbol::Running) => Symbol::Running,
        (Symbol::UnseenError, _) | (_, Symbol::UnseenError) => Symbol::UnseenError,
        (Symbol::Unseen, _) | (_, Symbol::Unseen) => Symbol::Unseen,
        _ => Symbol::None,
    })
}

/// What a session's `omp` is started for.
pub struct Spec<'a> {
    pub effect: &'a str,
    /// The effect's file, relative to the repository.
    pub path: &'a str,
    /// The session `omp` stores the conversation under (it continues the file that has this id).
    pub session: &'a str,
    /// The directory of the session files.
    pub session_dir: &'a Path,
}

impl Spec<'_> {
    /// The arguments that make `omp` keep this session in the data directory and continue it when it is there.
    pub fn args(&self) -> [OsString; 4] {
        ["--session-dir".into(), self.session_dir.into(), "--session-id".into(), self.session.into()]
    }
}

/// The Studio an effect's chat reaches.
pub type HostFor = dyn Fn(&str) -> Arc<dyn StudioState> + Send + Sync;

/// How sessions start their `omp`, reach Studio and describe their tool rows.
pub struct Env {
    /// The launch of the session `spec` names (its `describer` and `scope` are filled in by [`Sessions`]).
    pub launch: Box<dyn Fn(&Spec) -> Launch + Send + Sync>,
    /// What the tools of the session of an effect reach Studio through.
    pub host: Box<HostFor>,
    pub limits: Limits,
    /// The describer's `omp`; `None`: the rows keep their placeholders.
    pub describe: Option<Describe>,
}

pub struct Sessions {
    env: Env,
    store: Arc<Mutex<Store>>,
    chats: Arc<Mutex<HashMap<String, Chat>>>,
    trackers: HashMap<String, TurnTracker>,
    /// How many turns of each chat the index has been told about.
    booked: HashMap<String, u64>,
    describer: Option<Arc<Describer>>,
    describer_model: Arc<Mutex<Option<String>>>,
    /// Changes when what the effects list shows of the chats changes.
    rev: u64,
    problem: Option<String>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Sessions {
    pub fn new(store: Store, env: Env) -> Sessions {
        let problem = store.notice.clone();
        Sessions { env, store: Arc::new(Mutex::new(store)), chats: Arc::new(Mutex::new(HashMap::new())), trackers: HashMap::new(), booked: HashMap::new(), describer: None, describer_model: Arc::new(Mutex::new(None)), rev: 0, problem }
    }

    /// What the last write of the index or the start said went wrong, once.
    pub fn take_problem(&mut self) -> Option<String> {
        self.problem.take()
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// The chat of the effect when it has been opened or used this run.
    pub fn chat(&self, effect: &str) -> Option<Chat> {
        lock(&self.chats).get(effect).cloned()
    }

    /// The chat of the effect, made (with its stored transcript) when there is none yet. No process starts.
    fn ensure_chat(&mut self, effect: &str) -> Chat {
        if let Some(c) = self.chat(effect) {
            return c;
        }
        let chat = Chat::new();
        if let Some(m) = lock(&self.describer_model).clone() {
            chat.update(|s| s.describer_model = Some(m));
        }
        {
            let mut store = lock(&self.store);
            if let Some(r) = store.get(effect).cloned() {
                match store.session_file(&r.session) {
                    Some(file) => {
                        let text = std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| Unreadable::Corrupt(e.to_string()));
                        match text.and_then(|t| store::transcript(&t, &r.session, &r.sentences, r.running)) {
                            Ok(items) => chat.update(|s| s.load(items, if r.running { Some(TurnEnd::Failed) } else { r.last_end })),
                            Err(u) => chat.update(|s| s.broken = Some(u.to_string())),
                        }
                    }
                    // omp writes the file with the first message: a session that never got one has none, and is simply new
                    None if r.last_end.is_some() => chat.update(|s| s.broken = Some(Unreadable::Missing.to_string())),
                    None => {}
                }
                if r.running {
                    store.edit(effect, |r| {
                        r.running = false;
                        r.last_end = Some(TurnEnd::Failed);
                    });
                }
            }
        }
        self.booked.insert(effect.to_string(), chat.read(|s| s.turns_ended()));
        lock(&self.chats).insert(effect.to_string(), chat.clone());
        self.rev += 1;
        chat
    }

    /// The author opens the effect: its chat (stored or new) is the one to show, and its result is seen.
    pub fn open(&mut self, effect: &str) -> Chat {
        let chat = self.ensure_chat(effect);
        if lock(&self.store).edit(effect, |r| std::mem::take(&mut r.unseen)) == Some(true) {
            self.rev += 1;
        }
        chat
    }

    pub fn has_session(&self, effect: &str) -> bool {
        lock(&self.store).get(effect).is_some()
    }

    /// The session id the effect's chat is stored under.
    pub fn session_id(&self, effect: &str) -> Option<String> {
        lock(&self.store).get(effect).map(|r| r.session.clone())
    }

    pub fn symbol(&self, effect: &str) -> Symbol {
        if self.chat(effect).is_some_and(|c| c.read(|s| s.turn != Turn::Idle)) {
            return Symbol::Running;
        }
        match lock(&self.store).get(effect) {
            None => Symbol::None,
            Some(r) if r.unseen && r.last_end == Some(TurnEnd::Failed) => Symbol::UnseenError,
            Some(r) if r.unseen => Symbol::Unseen,
            Some(_) => Symbol::Stored,
        }
    }

    /// Every effect that has a chat with its symbol, by effect id.
    pub fn symbols(&self) -> HashMap<String, Symbol> {
        let mut out: HashMap<String, Symbol> = lock(&self.store).effects().map(|(e, _)| (e.clone(), Symbol::Stored)).collect();
        let running: Vec<String> = lock(&self.chats).iter().filter(|(_, c)| c.read(|s| s.turn != Turn::Idle)).map(|(e, _)| e.clone()).collect();
        for (e, s) in out.iter_mut() {
            *s = self.symbol(e);
        }
        for e in running {
            out.insert(e, Symbol::Running);
        }
        out
    }

    /// One line for the script's `status`: the effects with a chat and what the list shows of each.
    pub fn status_line(&self) -> String {
        let mut v: Vec<(String, Symbol)> = self.symbols().into_iter().filter(|(_, s)| *s != Symbol::None).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        let live: Vec<String> = {
            let mut l: Vec<String> = lock(&self.chats).iter().filter(|(_, c)| c.is_live()).map(|(e, _)| e.clone()).collect();
            l.sort();
            l
        };
        format!("{} sessions {}; omp running for {live:?}", v.len(), v.iter().map(|(e, s)| format!("{e}={}", s.word())).collect::<Vec<_>>().join(", "))
    }

    // -------------------------------------------------------------------------------------------------
    // Starting, sending

    fn describer(&mut self) -> Option<Arc<Describer>> {
        if self.describer.is_none() {
            let cfg = self.env.describe.clone()?;
            let (chats, store, model) = (Arc::clone(&self.chats), Arc::clone(&self.store), Arc::clone(&self.describer_model));
            let sink: Sink = Arc::new(move |d| match d {
                Described::Model(m) => {
                    *lock(&model) = Some(m.clone());
                    let all: Vec<Chat> = lock(&chats).values().cloned().collect();
                    for c in all {
                        c.update(|s| s.describer_model = Some(m.clone()));
                    }
                }
                Described::Sentence { scope, id, text } => {
                    let chat = lock(&chats).get(&scope).cloned();
                    if let Some(c) = chat {
                        c.update(|s| s.describe(&id, &text));
                    }
                    lock(&store).note_sentence(&scope, &id, &text);
                }
            });
            self.describer = Some(Arc::new(Describer::new(cfg, sink)));
        }
        self.describer.clone()
    }

    fn start_for(&mut self, effect: &str, path: &str) -> Start {
        let (session, dir) = {
            let mut store = lock(&self.store);
            let session = store.ensure(effect, store::now()).session.clone();
            (session, store.session_dir())
        };
        let mut launch = (self.env.launch)(&Spec { effect, path, session: &session, session_dir: &dir });
        launch.describer = self.describer();
        launch.scope = effect.to_string();
        Start { launch, host: (self.env.host)(effect), limits: self.env.limits.clone() }
    }

    /// Starts `omp` for the effect's chat (the panel's Retry / Reconnect); the stored session is resumed.
    pub fn connect(&mut self, effect: &str, path: &str) {
        let chat = self.ensure_chat(effect);
        if chat.read(|s| s.broken.is_some()) || chat.is_live() {
            return;
        }
        let start = self.start_for(effect, path);
        chat.connect(start);
        self.rev += 1;
    }

    /// Sends the author's message in the effect's chat, starting its `omp` (and resuming its stored session) when none
    /// runs. A turn snapshot is taken first, then `placeholder` (a file the turn is to write) is created empty, so the
    /// turn records it as created. `Ok` carries a warning to show when the turn cannot be reverted.
    #[allow(clippy::too_many_arguments)]
    pub fn send(&mut self, effect: &str, path: &str, text: &str, context: Option<String>, attachment: Option<Attachment>, history: &mut History, label: &str, placeholder: Option<&Path>) -> Result<Option<String>, String> {
        let mut chat = self.ensure_chat(effect);
        // a creation is of an effect that is not in the tree, so a broken chat left by an earlier effect of this id
        // cannot be started over by the author: begin a fresh session (the old file stays, as for any new session)
        if placeholder.is_some() && chat.read(|s| s.broken.is_some()) {
            self.new_session(effect)?;
            chat = self.ensure_chat(effect);
        }
        chat.read(|s| s.can_send(text)).map_err(|e| e.to_string())?;
        // a live process takes the message itself: a launch is prepared only when one has to start
        let start = (!chat.is_live()).then(|| self.start_for(effect, path));
        let tracker = self.trackers.entry(effect.to_string()).or_default();
        let warning = tracker.begin(history, label).err();
        // `create_new`: a file that is already there is never taken for the placeholder, and only one made here is removed again
        let made = placeholder;
        if let Some(p) = made {
            let created = p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::OpenOptions::new().write(true).create_new(true).open(p).map(drop));
            if let Err(e) = created {
                tracker.end(history);
                return Err(if e.kind() == std::io::ErrorKind::AlreadyExists { format!("{} already exists", p.display()) } else { format!("{}: {e}", p.display()) });
            }
        }
        if let Err(e) = chat.send(text, context, attachment, start) {
            if let Some(p) = made {
                let _ = std::fs::remove_file(p);
            }
            tracker.end(history);
            return Err(e.to_string());
        }
        lock(&self.store).edit(effect, |r| {
            r.running = true;
            r.unseen = false;
            r.last_used = store::now();
        });
        self.rev += 1;
        self.save();
        Ok(warning)
    }

    pub fn abort(&self, effect: &str) {
        if let Some(c) = self.chat(effect) {
            c.abort();
        }
    }

    pub fn set_model(&self, effect: &str, provider: &str, id: &str) {
        if let Some(c) = self.chat(effect) {
            c.set_model(provider, id);
        }
    }

    /// A new session for the effect: its `omp` is let go, the transcript clears, and the next message starts a session
    /// of its own. The old one is no longer the effect's current one; its file stays until retention removes it.
    /// Refused while a turn runs.
    pub fn new_session(&mut self, effect: &str) -> Result<(), String> {
        let chat = self.ensure_chat(effect);
        if chat.read(|s| s.turn != Turn::Idle || s.connection == Connection::Connecting) {
            return Err("The agent is working: stop it first.".to_string());
        }
        chat.release();
        lock(&self.store).remove(effect);
        chat.start_over();
        self.trackers.remove(effect);
        self.booked.insert(effect.to_string(), chat.read(|s| s.turns_ended()));
        self.rev += 1;
        self.save();
        Ok(())
    }

    // -------------------------------------------------------------------------------------------------
    // Turns

    /// Whether a turn of the effect's session is running.
    pub fn turn_active(&self, effect: &str) -> bool {
        self.chat(effect).is_some_and(|c| c.read(|s| s.turn != Turn::Idle))
    }

    /// Whether any session has a turn running or an `omp` starting.
    pub fn busy(&self) -> bool {
        let chats: Vec<Chat> = lock(&self.chats).values().cloned().collect();
        chats.iter().any(|c| c.read(|s| s.turn != Turn::Idle || s.connection == Connection::Connecting))
    }

    /// The history entry of the effect's last turn that changed files, until the next turn starts.
    pub fn last_turn(&self, effect: &str) -> Option<u32> {
        self.trackers.get(effect)?.last()
    }

    pub fn forget_turn(&mut self, effect: &str) {
        if let Some(t) = self.trackers.get_mut(effect) {
            t.forget();
        }
    }

    /// Takes in what the chats did since the last call (called with every tick): a turn that `omp` started by itself
    /// is snapshotted too, a turn that ended becomes a history entry and a line of the index (unseen when the author is
    /// not looking at the effect), an idle process of an effect that is not open is let go, and the index is written
    /// when it changed. `open` is the effect the author looks at.
    pub fn sync(&mut self, open: Option<&str>, history: &mut History) -> SyncReport {
        let mut report = SyncReport::default();
        let chats: Vec<(String, Chat)> = lock(&self.chats).iter().map(|(e, c)| (e.clone(), c.clone())).collect();
        for (effect, chat) in chats {
            let (turn, ended, last_end, connection, model) = chat.read(|s| (s.turn, s.turns_ended(), s.last_end(), s.connection.clone(), s.current_model().map(|m| m.label.clone())));
            let tracker = self.trackers.entry(effect.clone()).or_default();
            if turn != Turn::Idle && !tracker.is_active() {
                if let Err(e) = tracker.begin(history, "Agent turn (started by omp)") {
                    report.warnings.push(e);
                }
                let mut store = lock(&self.store);
                store.ensure(&effect, store::now());
                store.edit(&effect, |r| r.running = true);
                self.rev += 1;
            } else if turn == Turn::Idle && tracker.is_active() {
                let ended_entry = tracker.end(history);
                if let Indexed::Failed(why) = history.reindex_after_turn(ended_entry) {
                    report.index_failures.push(why);
                }
            }
            if ended != self.booked.get(&effect).copied().unwrap_or(0) {
                self.booked.insert(effect.clone(), ended);
                let seen = open == Some(effect.as_str());
                let mut store = lock(&self.store);
                store.ensure(&effect, store::now());
                store.edit(&effect, |r| {
                    r.running = false;
                    r.last_end = last_end;
                    r.last_used = store::now();
                    r.unseen = !seen;
                });
                self.rev += 1;
                report.ended.push((effect.clone(), last_end));
            }
            if let (Connection::Ready { .. }, Some(m)) = (&connection, model) {
                lock(&self.store).edit(&effect, |r| {
                    if r.model.as_deref() != Some(m.as_str()) {
                        r.model = Some(m);
                    }
                });
            }
            if open != Some(effect.as_str()) && turn == Turn::Idle && matches!(connection, Connection::Ready { .. }) {
                chat.release();
                self.rev += 1;
            }
        }
        self.save();
        report
    }

    fn save(&mut self) {
        let mut store = lock(&self.store);
        if store.is_dirty() {
            if let Err(e) = store.save() {
                self.problem = Some(format!("Studio could not write the chat index {}: {e}", store.index_path().display()));
            }
        }
    }

    /// Studio is quitting: every `omp` is stopped (a running turn is aborted), all at once, and the index is written.
    /// A turn that was still running stays marked in it, so the next start shows it as interrupted.
    pub fn close(&mut self, grace: Duration) {
        let chats: Vec<Chat> = lock(&self.chats).values().cloned().collect();
        let handles: Vec<_> = chats.into_iter().map(|c| std::thread::spawn(move || c.close(grace))).collect();
        for h in handles {
            let _ = h.join();
        }
        if let Some(d) = self.describer.take() {
            d.close(grace);
        }
        self.save();
    }
}

/// What [`Sessions::sync`] saw.
#[derive(Default, Debug)]
pub struct SyncReport {
    /// The turns that ended, by effect.
    pub ended: Vec<(String, Option<TurnEnd>)>,
    /// Things to tell the author (a turn that cannot be reverted).
    pub warnings: Vec<String>,
    /// Turns that created or removed an effect or helper file, and `pixelfx index` failed after them.
    pub index_failures: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use crate::rpc::SpawnConfig;
    use crate::scan::FX_DIR;
    use crate::testutil::Tmp;
    use serde_json::json;

    struct NoHost;
    impl StudioState for NoHost {
        fn snapshot(&self) -> Result<crate::host_tools::Snapshot, String> {
            Err("none".into())
        }
        fn capture(&self, _: &crate::host_tools::CaptureRequest, _: std::time::Instant, _: &crate::rpc::CancelToken) -> Result<Vec<crate::host_tools::Shot>, String> {
            Err("none".into())
        }
        fn set(&self, _: &crate::host_tools::SetRequest) -> Result<crate::host_tools::SetOutcome, String> {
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
        fn play(&self, _: &crate::host_tools::PlayRequest) -> Result<(), String> {
            Err("none".into())
        }
        fn check_effect(&self, _: &str, _: &crate::rpc::CancelToken) -> Result<crate::host_tools::Build, String> {
            Err("none".into())
        }
    }

    /// Sessions whose `omp` is a program that does not exist; the sessions it was asked to start are recorded.
    type Seen = Arc<Mutex<Vec<(String, String)>>>;

    fn sessions(dir: &Path) -> (Sessions, Seen) {
        let seen: Seen = Arc::default();
        let s2 = Arc::clone(&seen);
        let env = Env {
            launch: Box::new(move |spec| {
                s2.lock().unwrap().push((spec.effect.to_string(), spec.session.to_string()));
                Launch { config: SpawnConfig::new("/nonexistent/omp-for-the-test"), probe_version: false, describer: None, scope: String::new() }
            }),
            host: Box::new(|_| Arc::new(NoHost)),
            limits: Limits::default(),
            describe: None,
        };
        (Sessions::new(Store::open(dir, store::now()), env), seen)
    }

    fn editor(tmp: &Tmp) -> Editor {
        for id in ["fire/torch", "ice/frost"] {
            tmp.put(&format!("{FX_DIR}/{id}.rs"), "pub static EFFECT: Effect = Effect::EMPTY;\n");
        }
        tmp.put(&format!("{FX_DIR}/index.rs"), "// index\n");
        Editor::new(&crate::project::Project::pixelfx(tmp.path())).unwrap()
    }

    /// A stored session file as `omp` writes it, with one exchange.
    fn stored_file(dir: &Path, id: &str, user: &str, reply: &str) {
        let head = json!({"type":"session","version":3,"id":id,"cwd":"/tmp"}).to_string();
        let u = json!({"type":"message","id":"u1","message":{"role":"user","content":[{"type":"text","text":user}],"attribution":"user"}}).to_string();
        let a = json!({"type":"message","id":"a1","message":{"role":"assistant","content":[{"type":"text","text":reply}],"stopReason":"stop"}}).to_string();
        std::fs::create_dir_all(dir.join("sessions")).unwrap();
        std::fs::write(dir.join(format!("sessions/2026-12-13T10-00-00-000Z_{id}.jsonl")), format!("{head}\n{u}\n{a}\n")).unwrap();
    }

    fn put_record(dir: &Path, effect: &str, id: &str, f: impl FnOnce(&mut store::Record)) {
        let mut st = Store::open(dir, store::now());
        f(st.ensure(effect, store::now()));
        st.edit(effect, |r| r.session = id.to_string());
        st.save().unwrap();
    }

    fn rows(chat: &Chat) -> Vec<String> {
        chat.read(|s| {
            s.items()
                .iter()
                .map(|i| match i {
                    crate::chat::Item::User { text, .. } => format!("user: {text}"),
                    crate::chat::Item::Assistant { text, .. } => format!("assistant: {text}"),
                    crate::chat::Item::Notice(t) => format!("notice: {t}"),
                    crate::chat::Item::Error(t) => format!("error: {t}"),
                    crate::chat::Item::Tool(t) => format!("tool {}", t.name),
                })
                .collect()
        })
    }

    #[test]
    fn opening_an_effect_with_a_stored_session_shows_its_transcript_and_starts_nothing() {
        let tmp = Tmp::new("sess-open");
        let id = "11111111-1111-4111-8111-111111111111";
        stored_file(tmp.path(), id, "Make it bluer", "Done: it is blue now.");
        put_record(tmp.path(), "fire/torch", id, |r| r.last_end = Some(TurnEnd::Completed));
        let (mut s, seen) = sessions(tmp.path());
        let chat = s.open("fire/torch");
        assert_eq!(rows(&chat), ["user: Make it bluer", "assistant: Done: it is blue now."]);
        assert_eq!(chat.read(|st| (st.connection.clone(), st.turn, st.last_end())), (Connection::Idle, Turn::Idle, Some(TurnEnd::Completed)));
        assert!(seen.lock().unwrap().is_empty(), "no omp is started by opening");
        // an effect with no session has an empty chat that is usable, and no entry in the index
        let other = s.open("ice/frost");
        assert!(rows(&other).is_empty() && other.read(|st| st.broken.is_none()));
        assert!(!s.has_session("ice/frost"));
        assert_eq!((s.symbol("fire/torch"), s.symbol("ice/frost")), (Symbol::Stored, Symbol::None));
    }

    #[test]
    fn the_next_message_resumes_the_stored_session_by_its_id() {
        let tmp = Tmp::new("sess-resume");
        let id = "22222222-2222-4222-8222-222222222222";
        stored_file(tmp.path(), id, "Remember plum", "ok");
        put_record(tmp.path(), "fire/torch", id, |r| r.last_end = Some(TurnEnd::Completed));
        let (mut s, seen) = sessions(tmp.path());
        let chat = s.open("fire/torch");
        let mut ed = editor(&tmp);
        // the omp of the test does not exist: the turn fails, but the launch asked for the stored session
        s.send("fire/torch", "fx/fire/torch.rs", "Which word?", None, None, ed.history_mut(), "Agent: Which word?", None).unwrap();
        assert_eq!(*seen.lock().unwrap(), [("fire/torch".to_string(), id.to_string())]);
        assert!(chat.wait_for(Duration::from_secs(10), |st| st.turns_ended() == 1));
        assert_eq!(s.session_id("fire/torch").as_deref(), Some(id), "the session stays the effect's");
        let a = Spec { effect: "e", path: "p", session: id, session_dir: Path::new("/d") }.args();
        assert_eq!(a.map(|x| x.to_string_lossy().into_owned()), ["--session-dir", "/d", "--session-id", id]);
    }

    #[test]
    fn a_turn_the_kill_cut_off_is_marked_interrupted_and_the_session_is_usable() {
        let tmp = Tmp::new("sess-killed");
        let id = "33333333-3333-4333-8333-333333333333";
        stored_file(tmp.path(), id, "Go", "Part of the answ");
        put_record(tmp.path(), "fire/torch", id, |r| r.running = true);
        let (mut s, _) = sessions(tmp.path());
        let chat = s.open("fire/torch");
        let r = rows(&chat);
        assert_eq!(r.len(), 3, "{r:?}");
        assert!(r[2].starts_with("notice: The last turn was interrupted"), "{r:?}");
        assert_eq!(chat.read(|st| (st.last_end(), st.broken.clone())), (Some(TurnEnd::Failed), None));
        assert!(chat.read(|st| st.can_send("go on")).is_ok());
        // it is booked once: the next start does not say it again
        s.save();
        let (mut again, _) = sessions(tmp.path());
        assert_eq!(rows(&again.open("fire/torch")).len(), 2);
    }

    #[test]
    fn a_stored_session_that_cannot_be_read_says_so_and_a_new_session_replaces_it() {
        let tmp = Tmp::new("sess-broken");
        let (gone, junk) = ("44444444-4444-4444-8444-444444444444", "55555555-5555-4555-8555-555555555555");
        put_record(tmp.path(), "a/gone", gone, |r| r.last_end = Some(TurnEnd::Completed));
        put_record(tmp.path(), "b/junk", junk, |r| r.last_end = Some(TurnEnd::Completed));
        tmp.put(&format!("sessions/x_{junk}.jsonl"), "this is not a session\n");
        let (mut s, seen) = sessions(tmp.path());
        let mut ed = editor(&tmp);
        for effect in ["a/gone", "b/junk"] {
            let chat = s.open(effect);
            let why = chat.read(|st| st.broken.clone()).unwrap_or_else(|| panic!("{effect} is not broken"));
            assert!(why.contains("stored conversation"), "{why}");
            assert!(s.send(effect, "p", "hello", None, None, ed.history_mut(), "x", None).unwrap_err().contains("start a new session"));
        }
        assert!(seen.lock().unwrap().is_empty());
        let old = s.session_id("b/junk").unwrap();
        s.new_session("b/junk").unwrap();
        let chat = s.chat("b/junk").unwrap();
        assert!(chat.read(|st| st.broken.is_none()) && !s.has_session("b/junk"), "the new session has no record until its first message");
        assert!(tmp.join(format!("sessions/x_{junk}.jsonl")).exists(), "the old file stays until retention");
        s.send("b/junk", "p", "hello", None, None, ed.history_mut(), "x", None).unwrap();
        assert_ne!(s.session_id("b/junk").unwrap(), old, "the old session is no longer the current one");
        // the index survived all this
        s.save();
        assert!(Store::open(tmp.path(), store::now()).get("a/gone").is_some());
    }

    #[test]
    fn a_creation_over_an_effect_whose_old_chat_is_broken_starts_a_fresh_session() {
        let tmp = Tmp::new("sess-create-broken");
        let gone = "99999999-9999-4999-8999-999999999999";
        put_record(tmp.path(), "a/gone", gone, |r| r.last_end = Some(TurnEnd::Completed));
        let (mut s, seen) = sessions(tmp.path());
        let mut ed = editor(&tmp);
        assert!(s.open("a/gone").read(|st| st.broken.is_some()));
        let placeholder = tmp.join("fx/a/gone.rs");
        s.send("a/gone", "p", "make it", None, None, ed.history_mut(), "New effect a/gone", Some(&placeholder)).unwrap();
        assert!(placeholder.is_file());
        let started = seen.lock().unwrap().clone();
        assert_eq!(started.len(), 1);
        assert_ne!(started[0].1, gone, "the broken session is not resumed");
        assert!(s.chat("a/gone").unwrap().read(|st| st.broken.is_none()));
    }

    #[test]
    fn a_session_whose_file_omp_never_wrote_is_simply_new() {
        let tmp = Tmp::new("sess-nofile");
        put_record(tmp.path(), "a/b", "66666666-6666-4666-8666-666666666666", |_| {});
        let (mut s, _) = sessions(tmp.path());
        assert!(s.open("a/b").read(|st| st.broken.is_none()));
    }

    #[test]
    fn a_new_session_in_one_effect_leaves_the_others_alone() {
        let tmp = Tmp::new("sess-new");
        let (a, b) = ("77777777-7777-4777-8777-777777777777", "88888888-8888-4888-8888-888888888888");
        stored_file(tmp.path(), a, "in a", "a ok");
        stored_file(tmp.path(), b, "in b", "b ok");
        put_record(tmp.path(), "fx/a", a, |r| r.last_end = Some(TurnEnd::Completed));
        put_record(tmp.path(), "fx/b", b, |r| r.last_end = Some(TurnEnd::Completed));
        let (mut s, _) = sessions(tmp.path());
        let (ca, cb) = (s.open("fx/a"), s.open("fx/b"));
        s.new_session("fx/a").unwrap();
        assert_eq!(rows(&ca).len(), 1, "a starts over with its note: {:?}", rows(&ca));
        assert!(rows(&ca)[0].starts_with("notice: New session"));
        assert_eq!(rows(&cb), ["user: in b", "assistant: b ok"]);
        assert_eq!((s.has_session("fx/a"), s.session_id("fx/b").as_deref()), (false, Some(b)));
    }

    #[test]
    fn a_turn_that_ends_in_another_effect_leaves_an_unseen_mark_that_opening_clears() {
        let tmp = Tmp::new("sess-unseen");
        let (mut s, _) = sessions(tmp.path());
        let mut ed = editor(&tmp);
        let (a, b) = (s.open("fx/a"), s.open("fx/b"));
        // a turn in a, as omp's events make it, while the author has b open
        let turn = |c: &Chat, status: crate::rpc::PromptStatus| {
            c.update(|st| {
                st.send("go", None, None).unwrap();
                st.on_event(&crate::rpc::Event::PromptResult(crate::rpc::PromptResult { status, ..Default::default() }));
            })
        };
        a.update(|st| st.send("go", None, None).unwrap());
        s.sync(Some("fx/b"), ed.history_mut());
        assert_eq!((s.symbol("fx/a"), s.turn_active("fx/a"), s.turn_active("fx/b")), (Symbol::Running, true, false));
        a.update(|st| {
            let _ = st.on_event(&crate::rpc::Event::PromptResult(crate::rpc::PromptResult { status: crate::rpc::PromptStatus::Completed, ..Default::default() }));
        });
        let report = s.sync(Some("fx/b"), ed.history_mut());
        assert_eq!(report.ended, [("fx/a".to_string(), Some(TurnEnd::Completed))]);
        assert_eq!((s.symbol("fx/a"), s.symbol("fx/b")), (Symbol::Unseen, Symbol::None));
        // a failure the author did not see is an error mark
        turn(&a, crate::rpc::PromptStatus::Error);
        s.sync(Some("fx/b"), ed.history_mut());
        assert_eq!(s.symbol("fx/a"), Symbol::UnseenError);
        assert_eq!(aggregate([s.symbol("fx/a"), s.symbol("fx/b")]), Symbol::UnseenError);
        // opening it clears the mark; what the chat holds is all there
        let again = s.open("fx/a");
        assert_eq!(s.symbol("fx/a"), Symbol::Stored);
        assert!(rows(&again)[0].starts_with("user: go"));
        // a turn that ends while its effect is open is seen at once
        turn(&b, crate::rpc::PromptStatus::Completed);
        s.sync(Some("fx/b"), ed.history_mut());
        assert_eq!(s.symbol("fx/b"), Symbol::Stored);
        // the marks are in the index, so they survive a restart
        let mut s2 = Store::open(tmp.path(), store::now());
        assert_eq!(s2.get("fx/a").map(|r| r.unseen), Some(false));
        s2.sweep(store::now());
    }

    #[test]
    fn the_symbol_of_a_group_is_running_before_unseen_and_a_stored_chat_does_not_count() {
        use Symbol::*;
        assert_eq!(aggregate([]), None);
        assert_eq!(aggregate([Stored, None]), None);
        assert_eq!(aggregate([Stored, Unseen, Stored]), Unseen);
        assert_eq!(aggregate([Unseen, UnseenError]), UnseenError);
        assert_eq!(aggregate([UnseenError, Running, Unseen]), Running);
        assert!(Running.tooltip().is_some() && Symbol::None.tooltip().is_none());
    }

    #[test]
    fn each_session_has_its_own_turn_entry_and_the_revert_belongs_to_the_session_that_made_it() {
        let tmp = Tmp::new("sess-revert");
        let (mut s, _) = sessions(tmp.path());
        let mut ed = editor(&tmp);
        let file = tmp.join(format!("{FX_DIR}/fire/torch.rs"));
        let (a, _b) = (s.open("fx/a"), s.open("fx/b"));
        a.update(|st| st.send("edit", None, None).unwrap());
        s.sync(Some("fx/a"), ed.history_mut());
        std::fs::write(&file, "// changed by a\n").unwrap();
        a.update(|st| {
            let _ = st.on_event(&crate::rpc::Event::PromptResult(crate::rpc::PromptResult { status: crate::rpc::PromptStatus::Completed, ..Default::default() }));
        });
        s.sync(Some("fx/a"), ed.history_mut());
        let n = s.last_turn("fx/a").expect("a's turn changed a file");
        assert_eq!(s.last_turn("fx/b"), None, "b's panel offers no revert of a's turn");
        s.forget_turn("fx/a");
        assert_eq!(s.last_turn("fx/a"), None);
        assert!(ed.history().entry(n).is_some());
    }
}
