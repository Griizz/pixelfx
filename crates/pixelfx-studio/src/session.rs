//! The preview session: one worker thread that builds the preview crate of the open effect, runs its runner, and talks
//! to the front end over two channels. The front end never blocks on cargo or the runner; it sends [`Request`]s and
//! drains [`Update`]s once per frame.

use crate::preview::{build_preview, Preview};
use crate::project::Project;
use crate::protocol::{Ready, RenderRequest, RunnerError};
use crate::scan::EffectEntry;
use crate::supervisor::{SupEvent, Supervisor};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

/// How long a render may take before the runner is killed.
pub const RENDER_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a fresh runner may take to say it is ready.
const READY_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, PartialEq)]
pub enum Request {
    /// Build and run this effect, replacing the open one.
    Open(EffectEntry),
    Opts(Value),
    Render(RenderRequest),
}

/// One compiler error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError {
    pub file: Option<PathBuf>,
    /// 1-based; 0 when the message has no position.
    pub line: usize,
    pub column: usize,
    pub message: String,
}

#[derive(Debug)]
pub enum Update {
    Building { id: String },
    Built { id: String, ready: Ready, build_ms: f64, log: String },
    BuildFailed { id: String, errors: Vec<BuildError>, log: String },
    /// An event of the runner; a panic's location is already the original file's.
    Runner(SupEvent),
    /// What the runner wrote to stderr so far, sent after a failure.
    RunnerLog(String),
}

pub struct Session {
    tx: Sender<Request>,
    rx: Receiver<Update>,
}

impl Session {
    pub fn start(project: Project) -> Session {
        let (tx, worker_rx) = mpsc::channel();
        let (worker_tx, rx) = mpsc::channel();
        std::thread::Builder::new().name("studio-session".into()).spawn(move || worker(&project, &worker_rx, &worker_tx)).expect("spawn the session thread");
        Session { tx, rx }
    }

    pub fn send(&self, r: Request) {
        // a dead worker means the app is closing
        let _ = self.tx.send(r);
    }

    pub fn try_recv(&self) -> Option<Update> {
        self.rx.try_recv().ok()
    }

    /// Wait for the next update; for tests and tools.
    pub fn recv_timeout(&self, t: Duration) -> Option<Update> {
        self.rx.recv_timeout(t).ok()
    }
}

fn worker(project: &Project, rx: &Receiver<Request>, tx: &Sender<Update>) {
    let mut sup: Option<Supervisor> = None;
    let mut preview: Option<Preview> = None;
    let out = |u: Update| tx.send(u).is_ok();
    loop {
        let req = if sup.is_some() {
            match rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        } else {
            match rx.recv() {
                Ok(r) => Some(r),
                Err(_) => return,
            }
        };
        let Some(req) = req else {
            let Some(s) = sup.as_mut() else { continue };
            if let Some(ev) = s.poll(Duration::from_millis(4)) {
                let ev = match (ev, &preview) {
                    (SupEvent::Error(e), Some(p)) => SupEvent::Error(map_error(e, p)),
                    (ev, _) => ev,
                };
                let failed = matches!(ev, SupEvent::Error(_) | SupEvent::TimedOut { .. } | SupEvent::Exited { .. });
                if !out(Update::Runner(ev)) {
                    return;
                }
                if failed && !out(Update::RunnerLog(s.log())) {
                    return;
                }
            }
            continue;
        };
        match req {
            Request::Open(mut entry) => {
                // only the newest open matters; anything else queued belonged to the effect being left
                while let Ok(next) = rx.try_recv() {
                    if let Request::Open(e) = next {
                        entry = e;
                    }
                }
                if let Some(mut s) = sup.take() {
                    s.kill();
                }
                preview = None;
                if !out(Update::Building { id: entry.id.clone() }) {
                    return;
                }
                let u = match build_preview(project, &entry) {
                    Err(e) => Update::BuildFailed { id: entry.id.clone(), errors: vec![BuildError { file: Some(entry.path.clone()), line: 0, column: 0, message: e.to_string() }], log: String::new() },
                    Ok(b) if !b.result.success || b.result.executable.is_none() => Update::BuildFailed {
                        id: entry.id.clone(),
                        errors: b.result.errors().map(|d| BuildError { file: d.file.clone(), line: d.line, column: d.column, message: d.message.clone() }).collect(),
                        log: b.result.stderr.clone(),
                    },
                    Ok(b) => {
                        let exe = b.result.executable.clone().expect("checked above");
                        match Supervisor::spawn(&exe, RENDER_TIMEOUT).map_err(|e| e.to_string()).and_then(|mut s| s.wait_ready(READY_TIMEOUT).map(|r| (s, r))) {
                            Ok((s, ready)) => {
                                sup = Some(s);
                                let u = Update::Built { id: entry.id.clone(), ready, build_ms: b.result.elapsed.as_secs_f64() * 1000.0, log: b.result.stderr.clone() };
                                preview = Some(b.preview);
                                u
                            }
                            Err(why) => Update::BuildFailed { id: entry.id.clone(), errors: vec![BuildError { file: None, line: 0, column: 0, message: format!("the runner did not start: {why}") }], log: b.result.stderr.clone() },
                        }
                    }
                };
                if !out(u) {
                    return;
                }
            }
            Request::Opts(v) => {
                if let Some(s) = sup.as_mut() {
                    let _ = s.opts(v);
                }
            }
            Request::Render(r) => {
                if let Some(s) = sup.as_mut() {
                    if let Err(e) = s.render(r) {
                        let _ = out(Update::Runner(SupEvent::Exited { status: e.to_string() }));
                    }
                }
            }
        }
    }
}

/// A panic's location in the original file, as `path:line:col`.
fn map_error(mut e: RunnerError, p: &Preview) -> RunnerError {
    if let Some(l) = e.location.as_deref().and_then(|l| p.map_location(l)) {
        e.location = Some(format!("{}:{}:{}", l.path.display(), l.line, l.column));
    }
    e
}
