//! What joins the host tools to the app, without a window: reading the state a tool asks for ([`snapshot`]), applying
//! `studio_set` to the editor ([`apply_set`]), rendering frames for `studio_frames` through the preview's runner
//! ([`CaptureQueue`]), and handing a tool's request from its own thread to the UI thread ([`Bridge`]).
//!
//! The editor and the preview state belong to the UI thread; a tool handler runs on its own thread and blocks. The
//! handler's [`Bridge`] sends an [`Envelope`] and waits; the UI thread takes envelopes in its tick, answers them
//! from these functions, and replies. A capture is answered later, when the runner has sent the frames.

use crate::controls::{self, ControlDef, ControlKind};
use crate::editor::{Commit, Editor};
use crate::host_tools::*;
use crate::knobs;
use crate::protocol::{Plane, PlaneFrame, RenderRequest};
use crate::rpc::CancelToken;
use crate::session::{BuildError, Request, Update};
use crate::state::{Banner, PreviewState};
use crate::supervisor::SupEvent;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------------------------------------
// The state

fn diag(repo: &Path, e: &BuildError) -> Diag {
    Diag { file: e.file.as_deref().map(|f| f.strip_prefix(repo).unwrap_or(f).display().to_string()), line: e.line, column: e.column, message: e.message.clone() }
}

fn build_of(editor: &Editor, state: &PreviewState, repo: &Path) -> Build {
    let mut b = Build { build_ms: state.build_ms, render_ms: state.render_ms, layers: state.layers.clone(), rendering: state.is_rendering(), reload_pending: editor.disk_ahead(), conflict: editor.conflict(), ..Build::default() };
    b.status = match &state.banner {
        Some(Banner::Building(_)) => BuildStatus::Building,
        Some(Banner::BuildFailed { errors }) => {
            b.errors = errors.iter().map(|e| diag(repo, e)).collect();
            BuildStatus::Failed
        }
        Some(Banner::Panic { message, location }) => {
            (b.message, b.location) = (Some(message.clone()), location.clone());
            BuildStatus::Panic
        }
        Some(Banner::TimedOut) => BuildStatus::TimedOut,
        Some(Banner::Crashed(status)) => {
            b.message = Some(status.clone());
            BuildStatus::Crashed
        }
        // built, but the editor has asked for another build (the file changed): the picture is the old file's
        None if state.ready.is_some() && !editor.building() => BuildStatus::Ok,
        None => BuildStatus::Building,
    };
    b
}

/// `studio_check` over a helper's users: the preview of `entry` is built on this thread (no render, nothing shown to the
/// author) and the outcome reported as a build.
pub fn check_build(project: &crate::project::Project, entry: &crate::scan::EffectEntry) -> Build {
    let failed = |errors: Vec<BuildError>, build_ms: Option<f64>| Build { status: BuildStatus::Failed, errors: errors.iter().map(|e| diag(&project.root, e)).collect(), build_ms, ..Build::default() };
    match crate::preview::build_preview(project, entry) {
        Err(e) => failed(vec![BuildError { file: Some(entry.path.clone()), line: 0, column: 0, message: e.to_string() }], None),
        Ok(b) => {
            let ms = b.result.elapsed.as_secs_f64() * 1000.0;
            if b.result.success && b.result.executable.is_some() {
                Build { status: BuildStatus::Ok, build_ms: Some(ms), ..Build::default() }
            } else {
                failed(b.result.errors().map(|d| BuildError { file: d.file.clone(), line: d.line, column: d.column, message: d.message.clone() }).collect(), Some(ms))
            }
        }
    }
}

/// `studio_check` of a helper file: `cargo check` of the whole effects crate. Its errors are the crate's (files of
/// any effect or `_lib.rs`, `index.rs`); a check that could not run or died without a diagnostic says why in `message`.
pub fn check_crate_build(project: &crate::project::Project, cancel: &CancelToken) -> Build {
    let failed = |errors: Vec<BuildError>, message: Option<String>, build_ms: Option<f64>| Build { status: BuildStatus::Failed, errors: errors.iter().map(|e| diag(&project.root, e)).collect(), message, build_ms, ..Build::default() };
    match crate::preview::check_crate(project, || cancel.is_cancelled()) {
        Err(e) => failed(Vec::new(), Some(format!("could not start cargo: {e}")), None),
        Ok(r) => {
            let ms = r.elapsed.as_secs_f64() * 1000.0;
            if r.success {
                return Build { status: BuildStatus::Ok, build_ms: Some(ms), ..Build::default() };
            }
            let errors: Vec<BuildError> = r.errors().map(|d| BuildError { file: d.file.clone(), line: d.line, column: d.column, message: d.message.clone() }).collect();
            let message = if r.cancelled {
                Some("cancelled".to_string())
            } else if errors.is_empty() {
                let tail: Vec<&str> = r.stderr.lines().rev().take(12).collect();
                Some(tail.into_iter().rev().collect::<Vec<_>>().join("\n"))
            } else {
                None
            };
            failed(errors, message, Some(ms))
        }
    }
}

/// What `studio_state` says: the open effect, the playhead, the view, the options and controls, the build and what is
/// unsaved. `repo` shortens the paths.
pub fn snapshot(editor: &Editor, state: &PreviewState, repo: &Path) -> Snapshot {
    let Some(id) = editor.id().map(str::to_string).or_else(|| state.id.clone()) else { return Snapshot::default() };
    let rows = editor.rows();
    let rel = |p: &Path| p.strip_prefix(repo).unwrap_or(p).display().to_string();
    Snapshot {
        effect: Some(EffectInfo { id, path: editor.path().map(rel).unwrap_or_default() }),
        frame: state.playback.frame(),
        frame_count: state.playback.frames(),
        fps: state.playback.fps(),
        playing: state.playback.playing,
        speed: state.playback.speed,
        repeat: state.playback.repeat,
        canvas: state.canvas(),
        view: View { plane: state.plane.name().into(), planes: state.planes().iter().map(|p| p.name().to_string()).collect(), backdrop: state.backdrop.clone(), zoom: state.zoom, seed: state.seed },
        // the preview's seed is the `seed` argument, not an option
        options: rows
            .iter()
            .filter(|r| !knobs::is_seed(&r.key))
            .map(|r| OptionInfo { key: r.key.clone(), kind: (&r.kind).into(), value: editor.option_value(&r.key).unwrap_or(Value::Null), default: r.default.clone(), changed: editor.option_changed(&r.key) })
            .collect(),
        controls: controls::usable(editor.controls(), rows).into_iter().map(|(d, _)| ControlInfo::new(d)).collect(),
        meta: editor.meta_rows().into_iter().map(|m| (m.key.to_string(), Value::from(m.text))).collect(),
        build: build_of(editor, state, repo),
        unsaved: Unsaved { options: editor.changed_options(), meta: editor.meta_pending().into_iter().map(str::to_string).collect(), source: editor.buffer_dirty() },
        elsewhere: None,
        helper: None,
        waiting: None,
        index_failure: None,
    }
}

// ---------------------------------------------------------------------------------------------------------
// studio_set

/// What applying a `studio_set` did, for the UI thread to carry out.
#[derive(Debug)]
pub struct Applied {
    /// The answer for the tool.
    pub result: Result<SetOutcome, String>,
    /// The options now in force, to send the runner (a render follows). `None` when no option moved.
    pub opts: Option<Request>,
    /// The seed to show (the preview renders with it).
    pub seed: Option<u32>,
    /// The write `persist` made, for the UI to treat like the author's Save (rebuild, notice).
    pub commit: Option<Commit>,
}

fn control_takes(d: &ControlDef) -> String {
    match &d.kind {
        ControlKind::Num { min, max, .. } => format!("a number from {min} to {max}"),
        ControlKind::Count { min, max } => format!("a whole number from {min} to {max}"),
        ControlKind::Glow => "a number from 0 to 2; 0 is off".into(),
        ControlKind::Flag => "true or false".into(),
        ControlKind::Color => "a colour like \"#ff8800\"".into(),
        ControlKind::Palette => "an array of colours".into(),
        ControlKind::Choice(list) => format!("one of {}", list.join(", ")),
    }
}

/// Applies a checked `studio_set` to the editor as the agent: the author's lock of an agent turn does not refuse it.
/// Values for a control are fitted as its widget would; nothing is applied when a value does not fit, or when
/// `persist` could not write. Options already applied stay when the write then fails.
pub fn apply_set(editor: &mut Editor, req: &SetRequest) -> Applied {
    let mut a = Applied { result: Err(String::new()), opts: None, seed: req.seed, commit: None };
    let mut changed = false;
    a.result = apply(editor, req, &mut changed, &mut a.commit);
    if changed {
        a.opts = editor.options_request();
    }
    a
}

fn apply(editor: &mut Editor, req: &SetRequest, changed: &mut bool, commit: &mut Option<Commit>) -> Result<SetOutcome, String> {
    if editor.id().is_none() {
        return Err("No effect is open. Open one with `studio_open`.".into());
    }
    if req.persist {
        if let Some(b) = editor.as_agent(|e| e.blocked()) {
            return Err(format!("Nothing was applied: the file cannot be written now. {b}"));
        }
    }
    let mut fitted = Vec::new();
    for (key, v) in &req.options {
        let v = match editor.controls().iter().find(|d| &d.key == key) {
            Some(d) => controls::fit(d, v).ok_or_else(|| format!("Nothing was applied: `{key}` has a control that takes {}; got {v}.", control_takes(d)))?,
            None => v.clone(),
        };
        fitted.push((key.clone(), v));
    }
    match &req.reset {
        Reset::No => {}
        Reset::All => *changed |= editor.as_agent(|e| e.reset_options()).is_some(),
        Reset::Keys(keys) => {
            for k in keys {
                *changed |= editor.as_agent(|e| e.reset_option(k)).is_some();
            }
        }
    }
    for (key, v) in &fitted {
        if editor.as_agent(|e| e.set_option(key, None, v.clone())).is_none() {
            return Err(format!("Option `{key}` could not be set to {v}."));
        }
        *changed = true;
    }
    let mut saved = None;
    if req.persist {
        let c = editor.as_agent(|e| e.save());
        let r = match &c {
            Commit::Written { entry, .. } => {
                saved = Some(Saved::Written(*entry));
                Ok(())
            }
            Commit::Nothing => {
                saved = Some(Saved::Nothing);
                Ok(())
            }
            Commit::Stale => Err("The file changed on disk after Studio read it, so nothing was written. Studio read it again; the values you set are still pending. Look at the file, then persist again.".to_string()),
            Commit::Blocked(b) => Err(format!("The file cannot be written now. {b}")),
            Commit::Failed(e) => Err(format!("Writing the file failed: {e}")),
        };
        *commit = Some(c);
        r?;
    }
    Ok(SetOutcome {
        applied: req.options.iter().map(|(k, _)| (k.clone(), editor.option_value(k).unwrap_or(Value::Null))).collect(),
        differs: editor.changed_options(),
        seed: req.seed,
        saved,
    })
}

// ---------------------------------------------------------------------------------------------------------
// Rendering frames for the agent

/// Render ids of a capture start here, far above the preview's own: the preview state ignores the planes and the end
/// of a render it did not ask for, so both can share the runner.
const CAPTURE_ID_BASE: u32 = 1 << 31;
/// A capture the preview supersedes this often (the author keeps changing the view) is given up.
const MAX_ATTEMPTS: u32 = 3;

pub fn is_capture_id(id: u32) -> bool {
    id >= CAPTURE_ID_BASE
}

struct Job {
    req: CaptureRequest,
    deadline: Instant,
    cancel: CancelToken,
    reply: Sender<Reply>,
    attempts: u32,
}

impl Job {
    /// Why nobody wants this capture any more.
    fn gone(&self, now: Instant) -> Option<&'static str> {
        if self.cancel.is_cancelled() {
            Some("Cancelled.")
        } else if now >= self.deadline {
            Some("The frames were not rendered in time.")
        } else {
            None
        }
    }

    fn fail(self, why: impl Into<String>) {
        let _ = self.reply.send(Reply::Failed(why.into()));
    }
}

struct Active {
    id: u32,
    job: Job,
    planes: HashMap<(u32, Plane), PlaneFrame>,
}

/// The captures waiting for the runner and the one using it. The runner renders one request at a time and a new one
/// supersedes the one in flight, so a capture starts only while the preview is not rendering, and starts again when
/// the preview superseded it.
#[derive(Default)]
pub struct CaptureQueue {
    next: u32,
    queue: VecDeque<Job>,
    active: Option<Active>,
}

impl CaptureQueue {
    pub fn push(&mut self, req: CaptureRequest, deadline: Instant, cancel: CancelToken, reply: Sender<Reply>) {
        self.queue.push_back(Job { req, deadline, cancel, reply, attempts: 0 });
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty() && self.active.is_none()
    }

    /// Drops the captures nobody waits for, and starts the next when the runner is free: the render to send. `seed`
    /// and `bg` are the preview's, so the frames are the ones the author sees.
    pub fn poll(&mut self, now: Instant, ui_rendering: bool, seed: Option<u32>, bg: &str) -> Option<RenderRequest> {
        if let Some(why) = self.active.as_ref().and_then(|a| a.job.gone(now)) {
            self.active.take().expect("checked").job.fail(why);
        }
        let mut waiting = VecDeque::new();
        for j in self.queue.drain(..) {
            match j.gone(now) {
                Some(why) => j.fail(why),
                None => waiting.push_back(j),
            }
        }
        self.queue = waiting;
        if self.active.is_some() || ui_rendering {
            return None;
        }
        let job = self.queue.pop_front()?;
        self.next += 1;
        let id = CAPTURE_ID_BASE + self.next;
        let r = RenderRequest { id, fps: None, seed: seed.map(f64::from), bg: job.req.backdrop.clone().unwrap_or_else(|| bg.to_string()), order: job.req.frames.clone(), planes: job.req.planes.clone(), margin: 0 };
        self.active = Some(Active { id, job, planes: HashMap::new() });
        Some(r)
    }

    /// Takes in the session's update. Returns what the preview state is to see of it: a capture's own frames and end
    /// are not for it.
    pub fn route(&mut self, u: Update) -> Option<Update> {
        match u {
            // the runner is replaced: what was rendering is gone
            Update::Building { .. } | Update::Built { .. } | Update::BuildFailed { .. } => {
                self.fail_all("The effect was rebuilt while the frames were rendered. Call studio_frames again.");
                Some(u)
            }
            Update::Runner(SupEvent::Plane(p)) if is_capture_id(p.id) => {
                if let Some(a) = self.active.as_mut().filter(|a| a.id == p.id) {
                    a.planes.insert((p.frame, p.plane), p);
                }
                None
            }
            Update::Runner(SupEvent::Done(d)) if is_capture_id(d.id) => {
                if self.active.as_ref().is_some_and(|a| a.id == d.id) {
                    let a = self.active.take().expect("checked");
                    self.finish(a, d.superseded);
                }
                None
            }
            Update::Runner(SupEvent::Error(e)) if e.id.is_some_and(is_capture_id) => {
                if let Some(a) = self.active.take_if(|a| Some(a.id) == e.id) {
                    a.job.fail(format!("The effect panicked{}: {}", e.location.map(|l| format!(" at {l}")).unwrap_or_default(), e.message));
                }
                None
            }
            Update::Runner(SupEvent::TimedOut { id }) if is_capture_id(id) => {
                if let Some(a) = self.active.take_if(|a| a.id == id) {
                    a.job.fail("The effect did not finish rendering in time; the runner was stopped.");
                }
                None
            }
            Update::Runner(SupEvent::Exited { ref status }) => {
                self.fail_all(format!("The preview runner stopped: {status}"));
                Some(u)
            }
            u => Some(u),
        }
    }

    fn fail_all(&mut self, why: impl Into<String>) {
        let why = why.into();
        if let Some(a) = self.active.take() {
            a.job.fail(why.clone());
        }
        for j in self.queue.drain(..) {
            j.fail(why.clone());
        }
    }

    fn finish(&mut self, mut a: Active, superseded: bool) {
        if superseded {
            // the preview asked for a render meanwhile: go again when it is done
            a.job.attempts += 1;
            if a.job.attempts > MAX_ATTEMPTS {
                a.job.fail("The preview kept re-rendering (the author is changing the view): try again.");
            } else {
                self.queue.push_front(a.job);
            }
            return;
        }
        let mut shots = Vec::new();
        let (frames, planes) = (a.job.req.frames.clone(), a.job.req.planes.clone());
        for &f in &frames {
            for &p in &planes {
                let Some(pf) = a.planes.remove(&(f as u32, p)) else {
                    a.job.fail(format!("The runner did not deliver frame {f} ({}).", p.name()));
                    return;
                };
                shots.push(Shot { frame: f, plane: p, w: pf.w as usize, h: pf.h as usize, rgba: pf.rgba });
            }
        }
        let _ = a.job.reply.send(Reply::Shots(shots));
    }
}

// ---------------------------------------------------------------------------------------------------------
// From a handler's thread to the UI thread

/// A request of a tool handler.
#[derive(Debug)]
pub enum Call {
    Snapshot,
    Capture { req: CaptureRequest, deadline: Instant, cancel: CancelToken },
    Set(SetRequest),
    Open(String),
    EffectIds,
    Seek(usize),
    Play(PlayRequest),
    /// Build the preview of another effect (a user of the selected helper).
    CheckEffect { id: String, cancel: CancelToken },
    /// `cargo check` of the whole effects crate (`check_crate_build`), on a thread of its own.
    CheckCrate { cancel: CancelToken },
    /// Run the project's index command again (`History::index_job`), on a thread of its own: `Done`, or `Failed` with its message.
    RetryIndex { cancel: CancelToken },
}

#[derive(Debug)]
pub enum Reply {
    Snapshot(Box<Snapshot>),
    Shots(Vec<Shot>),
    Set(SetOutcome),
    Ids(Vec<String>),
    Built(Box<Build>),
    Done,
    Failed(String),
}

#[derive(Debug)]
pub struct Envelope {
    /// The effect of the chat that asks (`None`: whatever is open).
    pub effect: Option<String>,
    pub call: Call,
    pub reply: Sender<Reply>,
}

/// The answer to a call of a chat whose effect is not the one shown, or `None` when the call is the shown effect's to
/// answer. A chat that is not looking at its effect never changes what the author sees: `studio_state` says where the
/// author is, `studio_open` stays with the chat's own effect, and the others are refused (file edits still work).
/// `path_of` gives an effect's file (for the note).
pub fn refuse(effect: Option<&str>, shown: Option<&str>, call: &Call, path_of: impl Fn(&str) -> Option<String>) -> Option<Reply> {
    let effect = effect?;
    if shown == Some(effect) {
        return match call {
            Call::Open(id) if id != effect => Some(Reply::Failed(format!("This chat belongs to `{effect}`: Studio's tools stay with it. The author opens `{id}` from the effects list, and it has its own chat."))),
            _ => None,
        };
    }
    let note = Elsewhere::new(effect, &path_of(effect).unwrap_or_default(), shown);
    match call {
        Call::EffectIds => None,
        Call::Snapshot => Some(Reply::Snapshot(Box::new(Snapshot { effect: Some(EffectInfo { id: effect.to_string(), path: path_of(effect).unwrap_or_default() }), elsewhere: Some(note), ..Snapshot::default() }))),
        _ => Some(Reply::Failed(note.note)),
    }
}

/// How long the UI thread may take to answer a call that is not a capture.
const ANSWER: Duration = Duration::from_secs(10);
/// How long a build of another effect may take.
const CHECK_BUILD: Duration = Duration::from_secs(300);
const WATCH: Duration = Duration::from_millis(25);

/// The handlers' view of Studio: each [`StudioState`] call goes to the UI thread and waits for its answer.
pub struct Bridge {
    tx: Sender<Envelope>,
    effect: Option<String>,
}

impl Bridge {
    /// The bridge, and the receiver the UI thread drains.
    pub fn new() -> (Bridge, Receiver<Envelope>) {
        let (tx, rx) = mpsc::channel();
        (Bridge { tx, effect: None }, rx)
    }

    /// A bridge for the chat of `effect`: its calls say whose they are, so the UI thread can tell the chat of the shown
    /// effect from the others.
    pub fn scoped(&self, effect: &str) -> Bridge {
        Bridge { tx: self.tx.clone(), effect: Some(effect.to_string()) }
    }

    fn ask(&self, call: Call, deadline: Instant, cancel: &CancelToken) -> Result<Reply, String> {
        let (reply, rx) = mpsc::channel();
        self.tx.send(Envelope { effect: self.effect.clone(), call, reply }).map_err(|_| "Studio is closing.".to_string())?;
        loop {
            match rx.recv_timeout(WATCH) {
                Ok(Reply::Failed(why)) => return Err(why),
                Ok(r) => return Ok(r),
                Err(RecvTimeoutError::Timeout) if cancel.is_cancelled() => return Err("Cancelled.".into()),
                Err(RecvTimeoutError::Timeout) if Instant::now() >= deadline => return Err("Studio did not answer in time.".into()),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err("Studio is closing.".into()),
            }
        }
    }

    fn quick(&self, call: Call) -> Result<Reply, String> {
        self.ask(call, Instant::now() + ANSWER, &CancelToken::default())
    }

    fn unit(&self, call: Call) -> Result<(), String> {
        match self.quick(call)? {
            Reply::Done => Ok(()),
            other => Err(format!("Unexpected answer from Studio: {other:?}")),
        }
    }
}

impl StudioState for Bridge {
    fn snapshot(&self) -> Result<Snapshot, String> {
        match self.quick(Call::Snapshot)? {
            Reply::Snapshot(s) => Ok(*s),
            other => Err(format!("Unexpected answer from Studio: {other:?}")),
        }
    }

    fn capture(&self, req: &CaptureRequest, deadline: Instant, cancel: &CancelToken) -> Result<Vec<Shot>, String> {
        match self.ask(Call::Capture { req: req.clone(), deadline, cancel: cancel.clone() }, deadline + ANSWER, cancel)? {
            Reply::Shots(s) => Ok(s),
            other => Err(format!("Unexpected answer from Studio: {other:?}")),
        }
    }

    fn set(&self, req: &SetRequest) -> Result<SetOutcome, String> {
        match self.quick(Call::Set(req.clone()))? {
            Reply::Set(o) => Ok(o),
            other => Err(format!("Unexpected answer from Studio: {other:?}")),
        }
    }

    fn open(&self, id: &str) -> Result<(), String> {
        self.unit(Call::Open(id.to_string()))
    }

    fn effect_ids(&self) -> Result<Vec<String>, String> {
        match self.quick(Call::EffectIds)? {
            Reply::Ids(ids) => Ok(ids),
            other => Err(format!("Unexpected answer from Studio: {other:?}")),
        }
    }

    fn seek(&self, frame: usize) -> Result<(), String> {
        self.unit(Call::Seek(frame))
    }

    fn play(&self, req: &PlayRequest) -> Result<(), String> {
        self.unit(Call::Play(*req))
    }

    fn check_effect(&self, id: &str, cancel: &CancelToken) -> Result<Build, String> {
        match self.ask(Call::CheckEffect { id: id.to_string(), cancel: cancel.clone() }, Instant::now() + CHECK_BUILD, cancel)? {
            Reply::Built(b) => Ok(*b),
            other => Err(format!("Unexpected answer from Studio: {other:?}")),
        }
    }

    fn check_crate(&self, cancel: &CancelToken) -> Result<Build, String> {
        match self.ask(Call::CheckCrate { cancel: cancel.clone() }, Instant::now() + CHECK_BUILD, cancel)? {
            Reply::Built(b) => Ok(*b),
            other => Err(format!("Unexpected answer from Studio: {other:?}")),
        }
    }

    fn retry_index(&self, cancel: &CancelToken) -> Result<(), String> {
        match self.ask(Call::RetryIndex { cancel: cancel.clone() }, Instant::now() + CHECK_BUILD, cancel)? {
            Reply::Done => Ok(()),
            other => Err(format!("Unexpected answer from Studio: {other:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Done;
    use crate::scan::{EffectEntry, FX_DIR};
    use crate::testutil::Tmp;
    use serde_json::json;
    use std::path::PathBuf;

    const SRC: &str = r####"use pixelfx::core::*;
pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "x",
        duration: 2.0,
        loop_: true,
        fps: 30.0,
        options: r##"{ "n": 12, "f": 0.5, "tint": "#ff8800", "ramp": ["#000000", "#ffffff"], "label": "hi", "seed": 4, "table": {"a": 1} }"##,
        controls: &[
            Control { key: "n", label: "Count", group: "Rings", help: "How many.", kind: ControlKind::Count { min: 1, max: 20 } },
            Control { key: "f", label: "Blend", group: "Smoke", help: "", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "tint", label: "Tint", group: "Smoke", help: "", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};
fn draw(p: &mut Painter, t: f64, o: &Opts) {
    p.glow(1.0, 0.35, "#ff8800");
}
"####;
    const REL: &str = "fire/torch.rs";

    struct Fx {
        tmp: Tmp,
        ed: Editor,
        path: PathBuf,
    }

    fn setup(name: &str) -> Fx {
        let tmp = Tmp::new(name);
        let path = tmp.put(&format!("{FX_DIR}/{REL}"), SRC);
        tmp.put(&format!("{FX_DIR}/index.rs"), "// index\n");
        let mut ed = Editor::new(&crate::project::Project::pixelfx(tmp.path())).unwrap();
        ed.open(&EffectEntry { id: "fire/torch".into(), path: path.clone(), lib_paths: Vec::new(), draft: false }).unwrap();
        ed.built();
        Fx { tmp, ed, path }
    }

    fn disk(fx: &Fx) -> String {
        std::fs::read_to_string(&fx.path).unwrap()
    }

    fn ready() -> crate::protocol::Ready {
        crate::protocol::Ready { name: "x".into(), size: [32.0, 32.0], origin: [16.0, 16.0], fps: 30.0, duration: 2.0, loop_: true, frames: 60, sim: false }
    }

    /// A preview that built the effect and finished a render with these layers.
    fn built_state(layers: &[&str]) -> PreviewState {
        let mut s = PreviewState::default();
        s.apply(Update::Building { id: "fire/torch".into() });
        s.apply(Update::Built { id: "fire/torch".into(), ready: ready(), build_ms: 1200.0, log: String::new() });
        let id = 1;
        s.apply(Update::Runner(SupEvent::Done(Done { id, ms: 31.0, layers: layers.iter().map(|l| l.to_string()).collect(), frames: 60, ..Done::default() })));
        s
    }

    fn set(options: &[(&str, Value)]) -> SetRequest {
        SetRequest { options: options.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(), ..SetRequest::default() }
    }

    // ---- snapshot

    #[test]
    fn the_snapshot_tells_what_the_author_sees_options_with_defaults_controls_and_what_is_unsaved() {
        let mut fx = setup("hb-snap");
        let state = built_state(&["base", "light"]);
        fx.ed.set_control("f", &json!(0.93));
        fx.ed.set_buffer("changed source");
        let s = snapshot(&fx.ed, &state, fx.tmp.path());
        assert_eq!(s.effect, Some(EffectInfo { id: "fire/torch".into(), path: format!("{FX_DIR}/{REL}") }));
        assert_eq!((s.frame, s.frame_count, s.fps), (0, 60, 30.0));
        assert_eq!(s.view.planes, ["composite", "base", "light", "emit-base"]);
        assert_eq!(s.canvas, Some([32, 32]));
        let keys: Vec<_> = s.options.iter().map(|o| o.key.as_str()).collect();
        assert_eq!(keys, ["n", "f", "tint", "ramp", "label", "table"], "the seed is the view's, not an option");
        let f = s.options.iter().find(|o| o.key == "f").unwrap();
        assert_eq!((f.kind, &f.value, &f.default, f.changed), (OptionKind::Number, &json!(0.95), &json!(0.5), true));
        assert_eq!(s.options.iter().find(|o| o.key == "n").map(|o| (o.kind, o.changed)), Some((OptionKind::Integer, false)));
        assert_eq!(s.options.iter().find(|o| o.key == "table").map(|o| o.kind), Some(OptionKind::Other));
        let c = s.controls.iter().find(|c| c.key == "f").unwrap();
        assert_eq!((c.kind, c.min, c.max, c.step, c.group.as_str()), ("number", Some(0.0), Some(1.0), Some(0.05), "Smoke"));
        assert_eq!(s.meta["fps"], json!("30.0"));
        assert_eq!(s.unsaved, Unsaved { options: vec!["f".into()], meta: vec![], source: true });
        assert_eq!((s.build.status, s.build.layers.as_slice(), s.build.rendering), (BuildStatus::Ok, ["base".to_string(), "light".to_string()].as_slice(), false));
        assert!(s.build.settled());
        // no effect open: nothing to say
        let other = Tmp::new("hb-snap-none");
        assert_eq!(snapshot(&Editor::new(&crate::project::Project::pixelfx(other.path())).unwrap(), &PreviewState::default(), other.path()), Snapshot::default());
    }

    #[test]
    fn the_build_status_follows_the_banner_and_a_rebuild_in_the_editors_hands() {
        let mut fx = setup("hb-build");
        let mut state = built_state(&["base"]);
        assert_eq!(snapshot(&fx.ed, &state, fx.tmp.path()).build.status, BuildStatus::Ok);
        // the file was rewritten: the editor asks for a build, the session has not answered yet
        fx.ed.rebuild_started();
        assert!(!snapshot(&fx.ed, &state, fx.tmp.path()).build.settled());
        fx.ed.built();
        // an edit on disk the watcher has not reported
        std::fs::write(&fx.path, SRC.replace("0.35", "0.45")).unwrap();
        let s = snapshot(&fx.ed, &state, fx.tmp.path());
        assert!(s.build.reload_pending && !s.build.settled());
        // failures carry what the agent needs to fix them, with the file relative to the repo
        state.apply(Update::BuildFailed { id: "fire/torch".into(), errors: vec![BuildError { file: Some(fx.path.clone()), line: 12, column: 5, message: "cannot find value `x`".into() }], log: String::new() });
        let b = snapshot(&fx.ed, &state, fx.tmp.path()).build;
        assert_eq!(b.status, BuildStatus::Failed);
        assert_eq!(b.summary(), format!("The effect does not build.\n  {FX_DIR}/{REL}:12:5: cannot find value `x`"));
        state.apply(Update::Runner(SupEvent::Error(crate::protocol::RunnerError { id: None, message: "boom".into(), location: Some("torch.rs:3:1".into()) })));
        let b = snapshot(&fx.ed, &state, fx.tmp.path()).build;
        assert_eq!((b.status, b.message.as_deref(), b.location.as_deref()), (BuildStatus::Panic, Some("boom"), Some("torch.rs:3:1")));
    }

    // ---- studio_set

    #[test]
    fn a_set_fits_values_to_the_controls_and_goes_through_the_turn_lock() {
        let mut fx = setup("hb-set");
        fx.ed.lock(Some("The agent is working.".into()));
        let a = apply_set(&mut fx.ed, &SetRequest { seed: Some(9), ..set(&[("f", json!(0.93)), ("n", json!(99)), ("label", json!("yo")), ("tint", json!("#AA00BB"))]) });
        let out = a.result.unwrap();
        let applied: Vec<(&str, Value)> = out.applied.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        assert_eq!(applied, [("f", json!(0.95)), ("n", json!(20)), ("label", json!("yo")), ("tint", json!("#aa00bb"))], "fitted to the step, clamped to the range, no control: as given");
        assert_eq!(out.differs, ["n", "f", "tint", "label"]);
        assert_eq!((a.seed, out.saved), (Some(9), None));
        let Some(Request::Opts(o)) = a.opts else { panic!("the runner is sent the options") };
        assert_eq!((o["f"].clone(), o["n"].clone(), o["label"].clone()), (json!(0.95), json!(20), json!("yo")));
        assert!(a.commit.is_none());
        assert_eq!(disk(&fx), SRC, "a set alone writes nothing");
        assert_eq!(fx.ed.locked(), Some("The agent is working."), "the author stays locked out");
        assert!(fx.ed.set_option("n", None, json!(3)).is_none());
    }

    #[test]
    fn a_value_a_control_does_not_take_applies_nothing() {
        let mut fx = setup("hb-set-bad");
        let a = apply_set(&mut fx.ed, &set(&[("label", json!("ok")), ("n", json!("many"))]));
        let e = a.result.unwrap_err();
        assert!(e.contains("`n` has a control that takes a whole number from 1 to 20"), "{e}");
        assert!(a.opts.is_none() && fx.ed.changed_options().is_empty(), "the valid one before it was not applied either");
    }

    #[test]
    fn reset_comes_before_options_and_goes_back_to_the_files_values() {
        let mut fx = setup("hb-reset");
        apply_set(&mut fx.ed, &set(&[("n", json!(3)), ("f", json!(0.9))]));
        let a = apply_set(&mut fx.ed, &SetRequest { reset: Reset::Keys(vec!["n".into()]), ..set(&[("label", json!("x"))]) });
        assert_eq!(a.result.unwrap().differs, ["f", "label"]);
        let a = apply_set(&mut fx.ed, &SetRequest { reset: Reset::All, ..set(&[("n", json!(5))]) });
        assert_eq!(a.result.unwrap().differs, ["n"]);
        let a = apply_set(&mut fx.ed, &SetRequest { reset: Reset::All, ..SetRequest::default() });
        assert!(a.result.unwrap().differs.is_empty());
        assert!(matches!(a.opts, Some(Request::Opts(_))), "the runner is told the file's values again");
        let a = apply_set(&mut fx.ed, &SetRequest { reset: Reset::All, ..SetRequest::default() });
        assert!(a.opts.is_none(), "nothing moved");
    }

    #[test]
    fn persist_writes_the_file_once_and_leaves_the_history_entry() {
        let mut fx = setup("hb-persist");
        let before = fx.ed.history().entries().len();
        let a = apply_set(&mut fx.ed, &SetRequest { persist: true, ..set(&[("n", json!(7))]) });
        let out = a.result.unwrap();
        let Some(Saved::Written(Some(n))) = out.saved else { panic!("{:?}", out.saved) };
        assert_eq!(disk(&fx), SRC.replace("\"n\": 12", "\"n\": 7"));
        assert_eq!(fx.ed.history().entries().len(), before + 1);
        assert_eq!(fx.ed.history().entries().last().map(|e| e.n), Some(n));
        assert!(out.differs.is_empty(), "what was written is the file's value now");
        assert!(matches!(a.commit, Some(Commit::Written { .. })));
        let a = apply_set(&mut fx.ed, &SetRequest { persist: true, ..SetRequest::default() });
        assert_eq!(a.result.unwrap().saved, Some(Saved::Nothing));
        assert_eq!(fx.ed.history().entries().len(), before + 1, "nothing pending, nothing written");
    }

    #[test]
    fn persist_over_source_edits_is_refused_before_anything_is_applied() {
        let mut fx = setup("hb-persist-dirty");
        fx.ed.set_buffer(&format!("{SRC}// an edit\n"));
        let a = apply_set(&mut fx.ed, &SetRequest { persist: true, ..set(&[("n", json!(7))]) });
        let e = a.result.unwrap_err();
        assert!(e.contains("Nothing was applied") && e.contains("unsaved edits"), "{e}");
        assert!(fx.ed.changed_options().is_empty() && a.opts.is_none());
        assert_eq!(disk(&fx), SRC);
        // without persist the values are fine over a dirty buffer
        assert!(apply_set(&mut fx.ed, &set(&[("n", json!(7))])).result.is_ok());
    }

    #[test]
    fn persist_over_a_file_that_changed_on_disk_writes_nothing_and_keeps_the_values_pending() {
        let mut fx = setup("hb-persist-stale");
        std::fs::write(&fx.path, SRC.replace("0.35", "0.45")).unwrap();
        let a = apply_set(&mut fx.ed, &SetRequest { persist: true, ..set(&[("n", json!(7))]) });
        let e = a.result.unwrap_err();
        assert!(e.contains("nothing was written") && e.contains("still pending"), "{e}");
        assert_eq!(disk(&fx), SRC.replace("0.35", "0.45"), "the other writer's file is untouched");
        assert!(matches!(a.commit, Some(Commit::Stale)), "the UI rebuilds from the new file");
        assert!(matches!(a.opts, Some(Request::Opts(_))));
        assert_eq!(fx.ed.changed_options(), ["n"]);
    }

    // ---- captures

    fn plane(id: u32, frame: u32, p: Plane, v: u8) -> Update {
        Update::Runner(SupEvent::Plane(PlaneFrame { id, frame, plane: p, w: 2, h: 1, rgba: vec![v; 8] }))
    }

    fn done(id: u32, superseded: bool) -> Update {
        Update::Runner(SupEvent::Done(Done { id, superseded, frames: 4, ..Done::default() }))
    }

    fn job(q: &mut CaptureQueue, frames: &[usize], planes: &[Plane]) -> Receiver<Reply> {
        let (tx, rx) = mpsc::channel();
        q.push(CaptureRequest { frames: frames.to_vec(), planes: planes.to_vec(), backdrop: None }, Instant::now() + Duration::from_secs(30), CancelToken::default(), tx);
        rx
    }

    #[test]
    fn a_capture_asks_the_runner_for_the_frames_with_the_views_seed_and_backdrop_and_answers_in_request_order() {
        let mut q = CaptureQueue::default();
        let rx = job(&mut q, &[3, 1], &[Plane::Composite, Plane::Light]);
        let now = Instant::now();
        let r = q.poll(now, false, Some(5), "dark").unwrap();
        assert!(is_capture_id(r.id));
        assert_eq!((r.order.clone(), r.planes.clone(), r.seed, r.bg.as_str(), r.margin), (vec![3, 1], vec![Plane::Composite, Plane::Light], Some(5.0), "dark", 0));
        // frames arrive in the runner's order, not the asked one
        for (f, p, v) in [(1, Plane::Composite, 11), (1, Plane::Light, 12), (3, Plane::Composite, 31), (3, Plane::Light, 32)] {
            assert!(q.route(plane(r.id, f, p, v)).is_none(), "a capture's frames are not the preview's");
        }
        assert!(q.route(done(r.id, false)).is_none());
        let Reply::Shots(s) = rx.recv().unwrap() else { panic!() };
        assert_eq!(s.iter().map(|s| (s.frame, s.plane, s.rgba[0])).collect::<Vec<_>>(), [(3, Plane::Composite, 31), (3, Plane::Light, 32), (1, Plane::Composite, 11), (1, Plane::Light, 12)]);
        assert_eq!((s[0].w, s[0].h), (2, 1));
        assert!(q.is_empty());
    }

    #[test]
    fn a_capture_waits_while_the_preview_renders_and_the_previews_own_frames_pass_through() {
        let mut q = CaptureQueue::default();
        let rx = job(&mut q, &[0], &[Plane::Composite]);
        assert!(q.poll(Instant::now(), true, None, "dark").is_none(), "the preview's render would supersede it");
        let r = q.poll(Instant::now(), false, None, "dark").unwrap();
        assert!(q.poll(Instant::now(), false, None, "dark").is_none(), "one at a time");
        assert!(matches!(q.route(plane(7, 0, Plane::Composite, 1)), Some(Update::Runner(SupEvent::Plane(_)))));
        assert!(q.route(done(7, false)).is_some());
        assert!(rx.try_recv().is_err());
        q.route(plane(r.id, 0, Plane::Composite, 1));
        q.route(done(r.id, false));
        assert!(matches!(rx.recv().unwrap(), Reply::Shots(_)));
        // the next one starts on its own id
        let rx2 = job(&mut q, &[0], &[Plane::Composite]);
        let r2 = q.poll(Instant::now(), false, None, "dark").unwrap();
        assert_ne!(r.id, r2.id);
        q.route(plane(r.id, 0, Plane::Composite, 9));
        q.route(done(r.id, false));
        assert!(rx2.try_recv().is_err(), "a late end of the first capture is not the second's");
    }

    #[test]
    fn a_capture_the_preview_superseded_goes_again_a_few_times_and_then_gives_up() {
        let mut q = CaptureQueue::default();
        let rx = job(&mut q, &[0], &[Plane::Composite]);
        for attempt in 1..=MAX_ATTEMPTS {
            let r = q.poll(Instant::now(), false, None, "dark").unwrap_or_else(|| panic!("attempt {attempt} starts"));
            q.route(plane(r.id, 0, Plane::Composite, 1));
            q.route(done(r.id, true));
            assert!(rx.try_recv().is_err(), "not answered while it can still go again");
            assert!(q.poll(Instant::now(), true, None, "dark").is_none(), "it waits for the preview's render");
        }
        let r = q.poll(Instant::now(), false, None, "dark").unwrap();
        q.route(done(r.id, true));
        let Reply::Failed(why) = rx.recv().unwrap() else { panic!() };
        assert!(why.contains("kept re-rendering"), "{why}");
        // and a retry that is not superseded answers with the planes of its own render only
        let rx = job(&mut q, &[0], &[Plane::Composite]);
        let r1 = q.poll(Instant::now(), false, None, "dark").unwrap();
        q.route(plane(r1.id, 0, Plane::Composite, 1));
        q.route(done(r1.id, true));
        let r2 = q.poll(Instant::now(), false, None, "dark").unwrap();
        q.route(done(r2.id, false));
        let Reply::Failed(why) = rx.recv().unwrap() else { panic!("the first attempt's plane is not the second's") };
        assert!(why.contains("did not deliver frame 0 (composite)"), "{why}");
    }

    #[test]
    fn a_capture_ends_when_cancelled_late_or_when_the_effect_fails_or_is_rebuilt() {
        let mut q = CaptureQueue::default();
        // cancelled while it waits
        let (tx, rx) = mpsc::channel();
        let cancel = CancelToken::default();
        q.push(CaptureRequest { frames: vec![0], planes: vec![Plane::Composite], backdrop: None }, Instant::now() + Duration::from_secs(30), cancel.clone(), tx);
        cancel.cancel();
        assert!(q.poll(Instant::now(), true, None, "dark").is_none());
        assert!(matches!(rx.recv().unwrap(), Reply::Failed(w) if w == "Cancelled."));
        assert!(q.is_empty());
        // out of time while running
        let (tx, rx) = mpsc::channel();
        let t0 = Instant::now();
        q.push(CaptureRequest { frames: vec![0], planes: vec![Plane::Composite], backdrop: None }, t0 + Duration::from_secs(1), CancelToken::default(), tx);
        q.poll(t0, false, None, "dark").unwrap();
        q.poll(t0 + Duration::from_secs(2), false, None, "dark");
        assert!(matches!(rx.recv().unwrap(), Reply::Failed(w) if w.contains("not rendered in time")));
        // a panic in the effect, with its location
        let rx = job(&mut q, &[0], &[Plane::Composite]);
        let r = q.poll(Instant::now(), false, None, "dark").unwrap();
        assert!(q.route(Update::Runner(SupEvent::Error(crate::protocol::RunnerError { id: Some(r.id), message: "boom".into(), location: Some("torch.rs:3:1".into()) }))).is_none());
        assert!(matches!(rx.recv().unwrap(), Reply::Failed(w) if w == "The effect panicked at torch.rs:3:1: boom"));
        // a new build replaces the runner; the runner exiting is also the preview's news
        let rx = job(&mut q, &[0], &[Plane::Composite]);
        q.poll(Instant::now(), false, None, "dark").unwrap();
        assert!(matches!(q.route(Update::Building { id: "fire/torch".into() }), Some(Update::Building { .. })));
        assert!(matches!(rx.recv().unwrap(), Reply::Failed(w) if w.contains("rebuilt")));
        let rx = job(&mut q, &[0], &[Plane::Composite]);
        q.poll(Instant::now(), false, None, "dark").unwrap();
        assert!(q.route(Update::Runner(SupEvent::Exited { status: "signal 11".into() })).is_some());
        assert!(matches!(rx.recv().unwrap(), Reply::Failed(w) if w.contains("signal 11")));
    }

    // ---- the bridge

    /// A UI thread that answers every call with a snapshot of this frame, and a capture with one shot.
    fn serve(rx: Receiver<Envelope>, frame: usize) -> std::thread::JoinHandle<Vec<String>> {
        std::thread::spawn(move || {
            let mut seen = Vec::new();
            while let Ok(env) = rx.recv() {
                seen.push(format!("{:?}", env.call).split([' ', '(']).next().unwrap().to_string());
                let _ = env.reply.send(match env.call {
                    Call::Snapshot => Reply::Snapshot(Box::new(Snapshot { frame, ..Snapshot::default() })),
                    Call::Capture { .. } => Reply::Shots(vec![Shot { frame, plane: Plane::Composite, w: 1, h: 1, rgba: vec![0; 4] }]),
                    Call::Set(_) => Reply::Set(SetOutcome::default()),
                    Call::EffectIds => Reply::Ids(vec!["a/b".into()]),
                    Call::CheckEffect { .. } | Call::CheckCrate { .. } => Reply::Built(Box::new(Build { status: BuildStatus::Ok, ..Build::default() })),
                    Call::Open(id) if id == "no/such" => Reply::Failed("no such effect".into()),
                    Call::Open(_) | Call::Seek(_) | Call::Play(_) | Call::RetryIndex { .. } => Reply::Done,
                });
            }
            seen
        })
    }

    #[test]
    fn the_bridge_carries_each_call_to_the_ui_thread_and_brings_the_answer_back() {
        let (bridge, rx) = Bridge::new();
        let ui = serve(rx, 4);
        assert_eq!(bridge.snapshot().unwrap().frame, 4);
        let shots = bridge.capture(&CaptureRequest { frames: vec![4], planes: vec![Plane::Composite], backdrop: None }, Instant::now() + Duration::from_secs(5), &CancelToken::default()).unwrap();
        assert_eq!(shots.len(), 1);
        assert_eq!(bridge.set(&SetRequest::default()).unwrap(), SetOutcome::default());
        assert_eq!(bridge.effect_ids().unwrap(), ["a/b"]);
        bridge.open("a/b").unwrap();
        assert_eq!(bridge.open("no/such").unwrap_err(), "no such effect");
        bridge.seek(2).unwrap();
        bridge.play(&PlayRequest { playing: Some(true), ..PlayRequest::default() }).unwrap();
        assert_eq!(bridge.check_effect("a/b", &CancelToken::default()).unwrap().status, BuildStatus::Ok);
        assert_eq!(bridge.check_crate(&CancelToken::default()).unwrap().status, BuildStatus::Ok);
        bridge.retry_index(&CancelToken::default()).unwrap();
        drop(bridge);
        assert_eq!(ui.join().unwrap(), ["Snapshot", "Capture", "Set", "EffectIds", "Open", "Open", "Seek", "Play", "CheckEffect", "CheckCrate", "RetryIndex"]);
    }

    #[test]
    fn a_call_stops_waiting_when_cancelled_or_when_the_app_is_gone() {
        let (bridge, rx) = Bridge::new();
        let cancel = CancelToken::default();
        let c = cancel.clone();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            c.cancel();
        });
        let start = Instant::now();
        // nobody serves the receiver: the capture would wait for its deadline
        let e = bridge.capture(&CaptureRequest { frames: vec![0], planes: vec![Plane::Composite], backdrop: None }, Instant::now() + Duration::from_secs(60), &cancel).unwrap_err();
        canceller.join().unwrap();
        assert_eq!(e, "Cancelled.");
        assert!(start.elapsed() < Duration::from_secs(5));
        drop(rx);
        assert_eq!(bridge.snapshot().unwrap_err(), "Studio is closing.");
    }

    fn path_of(id: &str) -> Option<String> {
        Some(format!("fx/{id}.rs"))
    }

    fn effect_call(c: Call) -> Call {
        c
    }

    #[test]
    fn a_chat_whose_effect_is_not_shown_gets_a_note_from_state_and_a_refusal_from_everything_else() {
        let (a, b) = (Some("fire/torch"), Some("ice/frost"));
        // state: its own effect and where the author is
        let Some(Reply::Snapshot(snap)) = refuse(a, b, &Call::Snapshot, path_of) else { panic!("state is answered with a note") };
        assert_eq!(snap.effect.as_ref().map(|e| e.id.as_str()), Some("fire/torch"));
        let note = snap.elsewhere.unwrap();
        assert!(note.note.contains("fire/torch") && note.note.contains("fx/fire/torch.rs") && note.note.contains("ice/frost") && note.note.contains("file edits still work"), "{}", note.note);
        let Some(Reply::Snapshot(snap)) = refuse(a, None, &Call::Snapshot, path_of) else { panic!() };
        assert!(snap.elsewhere.unwrap().note.contains("no effect is open"));
        // frames, set, open, seek and play do not reach Studio
        for call in [Call::Set(SetRequest::default()), Call::Open("ice/frost".into()), Call::Seek(3), Call::Play(PlayRequest::default()), Call::Capture { req: CaptureRequest { frames: vec![0], planes: vec![Plane::Composite], backdrop: None }, deadline: Instant::now(), cancel: CancelToken::default() }] {
            let Some(Reply::Failed(why)) = refuse(a, b, &call, path_of) else { panic!("{call:?} is refused") };
            assert!(why.contains("not shown in Studio") && why.contains("file edits still work"), "{why}");
        }
        // the list of effects is no one's state
        assert!(refuse(a, b, &Call::EffectIds, path_of).is_none());
    }

    #[test]
    fn the_chat_of_the_shown_effect_is_served_except_for_opening_another_effect() {
        let a = Some("fire/torch");
        for call in [Call::Snapshot, Call::Seek(1), Call::Set(SetRequest::default()), Call::Open("fire/torch".into()), Call::EffectIds] {
            assert!(refuse(a, a, &call, path_of).is_none(), "{call:?}");
        }
        let Some(Reply::Failed(why)) = refuse(a, a, &Call::Open("ice/frost".into()), path_of) else { panic!("a chat stays with its effect") };
        assert!(why.contains("fire/torch") && why.contains("ice/frost"), "{why}");
        // a call with no effect (a plain bridge) is the shown effect's
        assert!(refuse(None, a, &effect_call(Call::Seek(1)), path_of).is_none());
    }

    #[test]
    fn a_scoped_bridge_tells_the_ui_whose_call_it_is_and_a_refusal_changes_nothing() {
        let (bridge, rx) = Bridge::new();
        let background = bridge.scoped("fire/torch");
        let ui = std::thread::spawn(move || {
            // what the application does with each call: refuse, else apply (here: count what was applied)
            let mut applied = Vec::new();
            while let Ok(env) = rx.recv() {
                match refuse(env.effect.as_deref(), Some("ice/frost"), &env.call, path_of) {
                    Some(r) => env.reply.send(r).unwrap(),
                    None => {
                        applied.push(format!("{:?}", env.call));
                        env.reply.send(Reply::Done).unwrap();
                    }
                }
            }
            applied
        });
        assert!(background.seek(4).unwrap_err().contains("not shown in Studio"));
        assert!(background.open("ice/frost").unwrap_err().contains("not shown in Studio"));
        assert!(background.set(&SetRequest::default()).unwrap_err().contains("not shown in Studio"));
        assert!(background.snapshot().unwrap().elsewhere.is_some());
        bridge.seek(2).unwrap();
        drop((bridge, background));
        assert_eq!(ui.join().unwrap(), ["Seek(2)"], "only the shown effect's own call was applied");
    }
}
