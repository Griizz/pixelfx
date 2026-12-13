//! The application: the `Studio` model (everything the panels share), the window's root view with its dock, and the
//! entry point.

use super::chat::ChatPanel;
use super::create::CreateView;
use super::effects::EffectsPanel;
use super::history::HistoryPanel;
use super::info::{InfoPanel, OutputPanel};
use super::meta::MetaPanel;
use super::fx_controls::ControlsPanel;
use super::preview::PreviewPanel;
use super::source::SourcePanel;
use crate::catalog::{matches as id_matches, rank};
use crate::chat::{png_attachment, Chat, Launch};
use crate::effects_list::Folds;
use crate::sessions::{Env, Sessions, Spec};
use crate::store::{self, Store};
use crate::create::{self, Creation, Dialog, NewEffect};
use crate::describe::Describe;
use crate::host_bridge::{self, Bridge, Call, CaptureQueue, Envelope, Reply};
use crate::host_tools::{Limits, AGENT_PROMPT};
use crate::rpc::SpawnConfig;
use crate::turn;
use crate::editor::{Commit, Editor};
use crate::knobs::MetaInput;
use crate::layout_file;
use crate::protocol::Plane;
use crate::scan::{fx_dir, scan, EffectEntry};
use crate::session::{Request, Session, Update};
use crate::state::{seed_from, PreviewState};
use crate::view::{device_zoom, fit_zoom, logical_size, png_from_pnm, upscale_pnm, MAX_ZOOM};
use crate::watch::{Watcher, DEBOUNCE};
use serde_json::Value;
use gpui_kit::component::dock::{panel_handle, DockSkin};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Theme, ThemeMode};
use gpui_kit::{
    div, px, size, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Image, ImageFormat, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, Render, RenderImage, Size, Styled as _,
    TaskExt as _, TitlebarOptions, Window, WindowBounds, WindowOptions,
};
use gpui_kit::base::dock::{register_panel, DockArea, DockAreaState, DockLayout, DockPlacement};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The version of the saved layout; a file with another one is ignored. 4: the Chat panel under the right dock's tabs.
const LAYOUT_VERSION: usize = 4;
/// How long `omp` has to exit when Studio quits before it is killed.
const OMP_GRACE: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(8);
/// Decoded pictures kept; the playing clip's frames fit, a long clip does not and decodes again.
const IMAGE_CACHE: usize = 96;
const PALETTE_ROWS: usize = 12;
/// The palette's command row, and the Effects panel's button.
pub(super) const NEW_EFFECT: &str = "New effect";

/// A picture ready to draw: GPUI's image and the logical size it must be shown at.
pub struct Pic {
    pub image: Arc<RenderImage>,
    pub width: f32,
    pub height: f32,
    pub zoom: u32,
    /// Device pixels per picture pixel and the window's scale: what positions over the picture are scaled by.
    pub device_zoom: usize,
    pub scale: f32,
}

#[derive(PartialEq, Eq, Hash)]
struct PicKey {
    render: u32,
    frame: u32,
    plane: Plane,
    device_zoom: usize,
}

/// What a Save / Discard / Cancel prompt is for: the action that was held back because edits are unsaved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Open this effect.
    Open(String),
    /// Close the window.
    Close,
}

/// Everything the panels share.
pub struct Studio {
    pub entries: Vec<EffectEntry>,
    pub state: PreviewState,
    session: Session,
    last_tick: Instant,
    images: HashMap<PicKey, Arc<RenderImage>>,
    /// The size of the preview area, as last measured.
    pub avail: Size<Pixels>,
    /// `PIXELFX_STUDIO_DUMP=<file.png>`: write the first picture handed to GPUI there, then exit.
    dump: Option<PathBuf>,
    dumped_frame: bool,
    /// The open effect's file, its options, source buffer and history.
    pub editor: Editor,
    watcher: Option<Watcher>,
    repo: PathBuf,
    /// Counts the times the source view must take the editor's buffer (an effect opened, a reload, a revert).
    pub source_gen: u64,
    /// Counts the builds; the option panels drop their widgets when it moves.
    pub build_gen: u64,
    /// The last thing the editors have to say that is not a banner (a refused write, a revert).
    pub notice: Option<String>,
    /// The prompt over the window: unsaved edits stand in the way of this.
    pub leave: Option<Leave>,
    /// `PIXELFX_STUDIO_SCRIPT`: what is left of the script, and when its next command may run.
    script: std::collections::VecDeque<String>,
    script_until: Instant,
    /// `chat-wait`: the script holds until the agent's turn ends, or this time.
    script_chat_until: Option<Instant>,
    script_describe_until: Option<Instant>,
    /// The chats, one session per effect: each has its own `omp`, its own turn and its stored record.
    pub sessions: Sessions,
    /// What the agents' tool calls have sent that the tick has not served yet.
    bridge_rx: Receiver<Envelope>,
    captures: CaptureQueue,
    /// The open effect's chat and the sessions as of the last tick: the panels redraw when either moves.
    chat_rev: (u64, u64),
    /// The effects list: the categories that are folded, and how often an effect was opened (the list scrolls to it).
    pub folds: Folds,
    pub reveal_gen: u64,
    /// The chat's "attach the shown frame" switch.
    pub attach_frame: bool,
    /// Why the last message did not go, shown under the input.
    pub chat_hint: Option<String>,
    /// The "New effect" dialog, while it is open.
    pub dialog: Option<Dialog>,
    /// The creation under way: the CLI runs and the editors are locked.
    creation: Option<Creation>,
    /// How the last creation ended (the script's `status` prints it).
    last_creation: Option<String>,
}

impl Studio {
    fn new(repo: PathBuf, cx: &mut Context<Self>) -> Studio {
        let entries = scan(&fx_dir(&repo));
        let editor = Editor::new(&repo).unwrap_or_else(|e| {
            eprintln!("pixelfx-studio: cannot start the edit history under {}: {e}", repo.display());
            std::process::exit(1)
        });
        let watcher = Watcher::start(&fx_dir(&repo), editor.own_writes(), DEBOUNCE)
            .map_err(|e| eprintln!("pixelfx-studio: not watching {}: {e}", fx_dir(&repo).display()))
            .ok();
        let (bridge, bridge_rx) = Bridge::new();
        let sessions = Sessions::new(Store::open(&store::data_dir(&repo), store::now()), session_env(&repo, bridge));
        let folds = Folds::load(&repo);
        let studio = Studio {
            entries,
            state: PreviewState::default(),
            session: Session::start(repo.clone()),
            last_tick: Instant::now(),
            images: HashMap::new(),
            avail: size(px(0.), px(0.)),
            dump: std::env::var_os("PIXELFX_STUDIO_DUMP").map(PathBuf::from),
            dumped_frame: false,
            editor,
            watcher,
            repo,
            source_gen: 0,
            build_gen: 0,
            notice: None,
            leave: None,
            script: std::env::var_os("PIXELFX_STUDIO_SCRIPT").and_then(|p| std::fs::read_to_string(p).ok()).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default(),
            script_until: Instant::now(),
            script_chat_until: None,
            script_describe_until: None,
            sessions,
            bridge_rx,
            captures: CaptureQueue::default(),
            chat_rev: (0, 0),
            folds,
            reveal_gen: 0,
            attach_frame: false,
            chat_hint: None,
            dialog: None,
            creation: None,
            last_creation: None,
        };
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(TICK).await;
            if this.update(cx, |s, cx| s.tick(cx)).is_err() {
                break;
            }
        })
        .detach();
        studio
    }

    /// Open an effect. With unsaved edits in the open one, the author is asked first (`Leave`).
    pub fn open(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.editor.dirty() && self.editor.id() != Some(id) {
            self.leave = Some(Leave::Open(id.to_string()));
            cx.notify();
            return;
        }
        self.open_now(id, cx);
    }

    fn open_now(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.iter().find(|e| e.id == id).cloned() else { return };
        self.leave = None;
        self.state.open(id);
        // the effect's chat (stored or new) is the panel's now, its result is seen, and the list shows the effect
        self.sessions.open(id);
        if self.folds.reveal(id) {
            self.save_folds();
        }
        self.reveal_gen += 1;
        if let Err(e) = self.editor.open(&entry) {
            self.notice = Some(format!("Could not read {}: {e}", entry.path.display()));
        }
        self.source_gen += 1;
        self.session.send(Request::Open(entry));
        cx.notify();
    }

    /// The window is asked to close: whether it may, or the prompt is up.
    pub fn request_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.editor.dirty() {
            self.leave = Some(Leave::Close);
            cx.notify();
            return false;
        }
        true
    }

    /// The prompt's "Save": write the pending edits, then go on if that worked.
    pub fn leave_save(&mut self, cx: &mut Context<Self>) {
        let c = self.editor.save();
        let done = matches!(c, Commit::Written { .. } | Commit::Nothing);
        self.after_commit(c, cx);
        if done {
            self.leave_go(cx);
        }
    }

    /// The prompt's "Discard": drop the pending edits and go on.
    pub fn leave_discard(&mut self, cx: &mut Context<Self>) {
        self.editor.discard();
        self.leave_go(cx);
    }

    /// The prompt's "Cancel": stay.
    pub fn leave_cancel(&mut self, cx: &mut Context<Self>) {
        self.leave = None;
        cx.notify();
    }

    fn leave_go(&mut self, cx: &mut Context<Self>) {
        match self.leave.take() {
            Some(Leave::Open(id)) => self.open_now(&id, cx),
            Some(Leave::Close) => {
                self.end_session();
                cx.quit();
            }
            None => {}
        }
    }

    /// Build the open effect again (its file changed): the picture stays up until the new build renders.
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.state.id.as_deref().and_then(|id| self.entries.iter().find(|e| e.id == id)).cloned() else { return };
        self.editor.rebuild_started();
        self.session.send(Request::Open(entry));
        cx.notify();
    }

    /// The effect files changed under the watcher: look at the open one and keep the list of effects current.
    fn on_disk(&mut self, changes: &[crate::watch::Change], cx: &mut Context<Self>) {
        let fx = self.editor.on_disk_changes(changes);
        let known = |p: &std::path::Path| self.entries.iter().any(|e| e.path == p);
        let is_effect = |p: &std::path::Path| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| !n.starts_with('_') && n.ends_with(".rs") && p.parent().and_then(|d| d.parent()) == Some(fx_dir(&self.repo).as_path()));
        if changes.iter().any(|c| is_effect(&c.path) && (known(&c.path) != c.hash.is_some())) {
            self.entries = scan(&fx_dir(&self.repo));
        }
        if fx.buffer_replaced {
            self.source_gen += 1;
        }
        if fx.gone {
            self.notice = Some("The open effect's file was removed.".to_string());
        }
        if fx.conflict {
            self.notice = Some("The file changed on disk while you have unsaved edits.".to_string());
        }
        if fx.rebuild {
            self.rebuild(cx);
        }
        cx.notify();
    }

    fn issue(&mut self, r: Option<crate::protocol::RenderRequest>, cx: &mut Context<Self>) {
        if let Some(r) = r {
            self.session.send(Request::Render(r));
        }
        cx.notify();
    }

    /// One step of the clock: take in what the session sent, move the playhead.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;
        let mut changed = false;
        while let Ok(env) = self.bridge_rx.try_recv() {
            self.serve(env, cx);
            changed = true;
        }
        while let Some(u) = self.session.try_recv() {
            changed = true;
            // the frames of a capture are the agent's, not the preview's
            let Some(u) = self.captures.route(u) else { continue };
            if let Update::Built { id, .. } = &u {
                self.build_gen += 1;
                if self.editor.id() == Some(id.as_str()) {
                    if let Some(opts) = self.editor.built() {
                        self.session.send(opts);
                    }
                }
            }
            let r = self.state.apply(u);
            if let Some(r) = r {
                self.session.send(Request::Render(r));
            }
        }
        if let Some(r) = self.captures.poll(now, self.state.is_rendering(), self.state.seed, &self.state.backdrop) {
            self.session.send(Request::Render(r));
        }
        while let Some(batch) = self.watcher.as_ref().and_then(Watcher::try_recv) {
            self.on_disk(&batch, cx);
        }
        self.sync_sessions();
        if self.creation_tick(cx) | self.dialog.as_mut().is_some_and(|d| d.tick(&self.repo)) {
            changed = true;
        }
        let rev = (self.chat().map_or(0, |c| c.read(|s| s.rev())), self.sessions.rev());
        if rev != self.chat_rev {
            self.chat_rev = rev;
            changed = true;
        }
        if self.run_script(now, cx) {
            changed = true;
        }
        self.sync_fit(cx);
        // a dump wants a frame with something in it: the middle of the clip, held
        if self.dump.is_some() && !self.dumped_frame && self.state.ready.is_some() && !self.state.is_rendering() {
            self.dumped_frame = true;
            self.state.playback.playing = false;
            let mid = self.state.playback.frames() / 2;
            self.state.playback.scrub(mid);
            changed = true;
        }
        if self.state.ready.is_some() && self.state.playback.advance(dt) {
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    // -------------------------------------------------------------------------------------------------
    // The editors

    /// Send what changes the picture, and ask for a new one.
    fn live(&mut self, req: Option<Request>, cx: &mut Context<Self>) {
        if let Some(r) = req {
            self.session.send(r);
            let render = self.state.render_request();
            self.issue(render, cx);
        }
    }

    /// What a write did to the preview and the views.
    fn after_commit(&mut self, c: Commit, cx: &mut Context<Self>) {
        match c {
            Commit::Nothing => {}
            Commit::Written { rebuild, .. } => {
                self.notice = None;
                if rebuild {
                    self.rebuild(cx);
                }
            }
            Commit::Stale => {
                if self.editor.conflict() {
                    self.notice = Some("The file changed on disk while you have unsaved edits.".to_string());
                } else {
                    self.notice = Some("The file changed on disk: it was read again and nothing was written.".to_string());
                    self.rebuild(cx);
                }
                self.source_gen += 1;
            }
            Commit::Blocked(b) => self.notice = Some(b.to_string()),
            Commit::Failed(e) => self.notice = Some(e),
        }
        cx.notify();
    }

    /// An option changes for the preview only, and is pending until a save.
    pub fn set_option(&mut self, key: &str, elem: Option<usize>, v: Value, cx: &mut Context<Self>) {
        let req = self.editor.set_option(key, elem, v);
        self.live(req, cx);
    }

    /// A control moves: its value is fitted to what the control takes and drives the preview.
    pub fn set_control(&mut self, key: &str, v: &Value, cx: &mut Context<Self>) {
        let req = self.editor.set_control(key, v);
        self.live(req, cx);
    }

    /// A palette control takes a named ramp whole.
    pub fn set_palette(&mut self, key: &str, name: &str, cx: &mut Context<Self>) {
        let req = self.editor.set_palette(key, name);
        self.live(req, cx);
    }

    /// Save (Ctrl+S, the Save button): every pending change goes into the file in one write.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        let c = self.editor.save();
        self.after_commit(c, cx);
    }

    /// Discard: every pending change is dropped and the preview shows the file's values again. Over a conflict
    /// that is the banner's "Reload".
    pub fn discard(&mut self, cx: &mut Context<Self>) {
        if let Some(why) = self.editor.locked() {
            self.notice = Some(why.to_string());
            cx.notify();
            return;
        }
        if self.editor.conflict() {
            self.reload_source(cx);
            return;
        }
        let req = self.editor.discard();
        self.notice = None;
        self.source_gen += 1;
        self.live(req, cx);
        cx.notify();
    }

    /// "Reset": an option goes back to the file's value.
    pub fn reset_option(&mut self, key: &str, cx: &mut Context<Self>) {
        let req = self.editor.reset_option(key);
        self.live(req, cx);
    }

    /// "Reset all".
    pub fn reset_options(&mut self, cx: &mut Context<Self>) {
        let req = self.editor.reset_options();
        self.live(req, cx);
    }

    pub fn set_seed(&mut self, seed: u32, cx: &mut Context<Self>) {
        let r = self.state.set_seed(seed);
        self.issue(r, cx);
    }

    /// A `Meta` field changes: pending until a save, which rebuilds.
    pub fn set_meta(&mut self, key: &str, input: &MetaInput, cx: &mut Context<Self>) {
        self.notice = self.editor.set_meta(key, input).err().map(|b| b.to_string());
        cx.notify();
    }

    /// The box's edge is dragged to `along` (picture pixels): the fit moves live, pending, and the picture is not
    /// rendered again until the pointer is released.
    pub fn drag_fit_edge(&mut self, edge: crate::fitbox::Edge, along: f64, cx: &mut Context<Self>) {
        let Some(v) = self.state.fit_view() else { return };
        if let Some(fit) = crate::fitbox::drag_fit(v.reach, v.fit, v.origin, edge, along).filter(|f| *f != v.fit) {
            self.set_fit(fit, cx);
        }
    }

    /// The effect's fit changes: pending until a save, like a `Meta` field.
    pub fn set_fit(&mut self, fit: [f64; 2], cx: &mut Context<Self>) {
        self.notice = self.editor.set_fit(fit).err().map(|b| b.to_string());
        self.state.fit = self.editor.fit();
        cx.notify();
    }

    /// The pointer is up: a fit that needs more margin than the picture has is rendered again.
    pub fn fit_released(&mut self, cx: &mut Context<Self>) {
        if self.state.grown() {
            let r = self.state.render_request();
            self.issue(r, cx);
        }
    }

    /// "Reset fit": the file's fit again.
    pub fn reset_fit(&mut self, cx: &mut Context<Self>) {
        if let Some(f) = self.editor.file_fit() {
            self.set_fit(f, cx);
        }
    }

    pub fn set_fit_box(&mut self, on: bool, cx: &mut Context<Self>) {
        let r = self.state.set_fit_box(on);
        self.issue(r, cx);
    }

    /// The preview shows the editor's fit (pending or the file's), whatever changed it.
    fn sync_fit(&mut self, cx: &mut Context<Self>) {
        if self.editor.id() != self.state.id.as_deref() {
            return;
        }
        let fit = self.editor.fit();
        if fit != self.state.fit {
            let r = self.state.set_fit(fit);
            self.issue(r, cx);
        }
    }

    /// The conflict banner's "Reload": take the file on disk, drop the edits.
    pub fn reload_source(&mut self, cx: &mut Context<Self>) {
        match self.editor.reload_from_disk() {
            Ok(_) => {
                self.notice = None;
                self.source_gen += 1;
                self.rebuild(cx);
            }
            Err(e) => self.notice = Some(format!("Could not read the file: {e}")),
        }
        cx.notify();
    }

    /// The conflict banner's "Keep mine": the pending edits stay, and a save writes them over the file.
    pub fn keep_source(&mut self, cx: &mut Context<Self>) {
        match self.editor.keep_mine() {
            Ok(buffer_replaced) => {
                self.notice = None;
                if buffer_replaced {
                    self.source_gen += 1;
                }
                self.rebuild(cx);
            }
            Err(e) => self.notice = Some(format!("Could not read the file: {e}")),
        }
        cx.notify();
    }

    pub fn revert(&mut self, n: u32, force: bool, cx: &mut Context<Self>) {
        match self.editor.revert(n, force) {
            Ok(r) => {
                self.notice = Some(format!("Reverted entry {n}: {} restored, {} removed{}.", r.restored.len(), r.removed.len(), match r.index {
                    crate::history::Indexed::Ran => ", index rewritten",
                    crate::history::Indexed::Failed(_) => ", index NOT rewritten (run `pixelfx index`)",
                    crate::history::Indexed::NotNeeded => "",
                }));
                if !r.removed.is_empty() || r.restored.iter().any(|p| !self.entries.iter().any(|e| e.path.ends_with(p))) {
                    self.entries = scan(&fx_dir(&self.repo));
                }
                self.source_gen += 1;
                self.rebuild(cx);
            }
            Err(e) => self.notice = Some(e.to_string()),
        }
        cx.notify();
    }

    /// Run the next command of the script when the effect is built and nothing is pending (see `script`). Returns
    /// whether it did.
    fn run_script(&mut self, now: Instant, cx: &mut Context<Self>) -> bool {
        use crate::script::{parse, Cmd};
        while matches!(self.script.front().map(|l| parse(l)), Some(Ok(None))) {
            self.script.pop_front();
        }
        // `chat-wait` holds the script while the agent works (its edits rebuild the preview meanwhile)
        if let Some(deadline) = self.script_chat_until {
            if now < deadline && self.sessions.busy() {
                return false;
            }
            // the sentences of the tool rows come a little after the turn
            let grace = *self.script_describe_until.get_or_insert(now + Duration::from_secs(30));
            if now < grace && self.chat().is_some_and(|c| c.read(|s| s.undescribed_tools() > 0)) {
                return false;
            }
            (self.script_chat_until, self.script_describe_until) = (None, None);
        }
        // `new` holds the script until the CLI has ended
        if self.creation.is_some() {
            return false;
        }
        let idle = self.state.ready.is_some() && self.state.banner.is_none() && !self.editor.building();
        let may_open = matches!(self.script.front().map(|l| parse(l)), Some(Err(_) | Ok(Some(Cmd::Open(_) | Cmd::New(..) | Cmd::Sleep(_) | Cmd::Status | Cmd::Quit | Cmd::ChatWait(_) | Cmd::ChatAbort | Cmd::Fold(_) | Cmd::Unfold(_)))));
        if self.script.is_empty() || now < self.script_until || !(idle || may_open) {
            return false;
        }
        let line = self.script.pop_front().expect("checked");
        let cmd = match parse(&line) {
            Ok(Some(c)) => c,
            Ok(None) => return false,
            Err(e) => {
                eprintln!("studio-script: {e}");
                return false;
            }
        };
        eprintln!("studio-script: {line}");
        match cmd {
            Cmd::Open(id) => self.open(&id, cx),
            Cmd::New(id, looping) => match NewEffect::from_id(&id, looping).map_err(create::StartError::Invalid).and_then(|req| self.create_effect(req)) {
                Ok(()) => {}
                Err(e) => {
                    self.last_creation = Some(format!("refused: {e}"));
                    self.notice = Some(e.to_string());
                }
            },
            Cmd::Option(k, v) => self.set_option(&k, None, v, cx),
            Cmd::Control(k, v) => self.set_control(&k, &v, cx),
            Cmd::Palette(k, n) => self.set_palette(&k, &n, cx),
            Cmd::Save => self.save(cx),
            Cmd::Discard => self.discard(cx),
            Cmd::Reset(k) => self.reset_option(&k, cx),
            Cmd::ResetAll => self.reset_options(cx),
            Cmd::Meta(k, v) => self.set_meta(&k, &MetaInput::Number(v), cx),
            Cmd::Box(on) => self.set_fit_box(on, cx),
            Cmd::Fit(w, h) => {
                self.set_fit([w, h], cx);
                self.fit_released(cx);
            }
            Cmd::Revert(n) => self.revert(n, false, cx),
            Cmd::RevertLast => match self.editor.history().entries().last().map(|e| e.n) {
                Some(n) => self.revert(n, false, cx),
                None => eprintln!("studio-script: nothing to revert"),
            },
            Cmd::Source(file) => match std::fs::read_to_string(&file) {
                Ok(text) => {
                    self.editor.set_buffer(&text);
                    self.save(cx);
                }
                Err(e) => eprintln!("studio-script: {file}: {e}"),
            },
            Cmd::Sleep(ms) => self.script_until = now + Duration::from_millis(ms),
            Cmd::Chat(text) => {
                if !self.chat_send(&text, cx) {
                    eprintln!("studio-script: chat: not sent: {}", self.chat_hint.as_deref().unwrap_or("?"));
                }
            }
            Cmd::ChatWait(secs) => self.script_chat_until = Some(now + Duration::from_secs(secs)),
            Cmd::ChatAbort => self.chat_abort(cx),
            Cmd::Fold(c) => self.set_fold(&c, true, cx),
            Cmd::Unfold(c) => self.set_fold(&c, false, cx),
            Cmd::Status => {
                let chat = self.chat();
                let open_id = self.state.id.clone();
                eprintln!("studio-script: status: chat of {:?}: {}; editors locked {:?}; last turn entry {:?}", open_id, chat.as_ref().map_or_else(|| "none".to_string(), |c| c.read(|s| s.status_line())), self.editor.locked(), self.last_turn());
                eprintln!("studio-script: status: transcript {:?}", chat.as_ref().map(|c| c.read(|s| s.transcript_lines())));
                eprintln!("studio-script: status: stored session {:?}; {}; folded {:?}", open_id.as_deref().and_then(|id| self.sessions.session_id(id)), self.sessions.status_line(), self.folds.collapsed().collect::<Vec<_>>());
                eprintln!("studio-script: status: describer model {:?}; tool rows of the last turn {:?}", chat.as_ref().and_then(|c| c.read(|s| s.describer_model.clone())), chat.as_ref().map(|c| c.read(|s| s.last_turn_tools().iter().map(|t| (t.name.clone(), t.intent.clone(), t.description.clone())).collect::<Vec<_>>())));
                eprintln!("studio-script: status: creating {}, last creation {:?}", self.creation.as_ref().map_or_else(|| "nothing".to_string(), |c| c.request().id()), self.last_creation);
                let h = self.editor.history();
                eprintln!("studio-script: status: effect {:?}, builds {}, source loads {}, file {:?} bytes, history {:?}, notice {:?}, blocked {:?}, changed options {:?}, pending meta {:?}, dirty {}, fit {:?} (file {:?}, pending {}), box {}, margin {}, overflow {:?}", self.editor.id(), self.build_gen, self.source_gen, self.editor.text().map(str::len), h.entries().iter().map(|e| format!("#{} {} {:?}", e.n, e.label, h.status(e.n))).collect::<Vec<_>>(), self.notice, self.editor.blocked(), self.editor.changed_options(), self.editor.meta_pending(), self.editor.dirty(), self.editor.fit(), self.editor.file_fit(), self.editor.fit_pending(), self.state.fit_box, self.state.margin, self.state.fit_view().map(|v| v.overflow));
            }
            Cmd::Quit => {
                self.end_session();
                cx.quit();
            }
        }
        if let Some(n) = &self.notice {
            eprintln!("studio-script: notice: {n}");
        }
        // a command that changes the preview is given time to take effect
        self.script_until = self.script_until.max(now + Duration::from_millis(300));
        true
    }

    // -------------------------------------------------------------------------------------------------
    // New effect

    /// Open the "New effect" dialog (the list is read again first: an agent may have added effects).
    pub fn open_create_dialog(&mut self, cx: &mut Context<Self>) {
        if self.dialog.is_none() {
            self.entries = scan(&fx_dir(&self.repo));
            self.dialog = Some(Dialog::new(&self.repo, &self.entries, self.state.id.as_deref()));
            cx.notify();
        }
    }

    /// Close the dialog: a running build is stopped. Nothing happens while the CLI runs (it ends in a moment).
    pub fn close_create_dialog(&mut self, cx: &mut Context<Self>) {
        if self.creation.is_some() {
            return;
        }
        if let Some(d) = self.dialog.take() {
            d.cancel_build();
        }
        cx.notify();
    }

    /// The author changed something in the dialog.
    pub fn create_edit(&mut self, f: impl FnOnce(&mut Dialog), cx: &mut Context<Self>) {
        if let Some(d) = &mut self.dialog {
            f(d);
            d.error = None;
            cx.notify();
        }
    }

    /// The dialog's "Create": the request goes to the CLI; the dialog stays until it succeeded.
    pub fn create_submit(&mut self, cx: &mut Context<Self>) {
        let Some(req) = self.dialog.as_ref().map(Dialog::request) else { return };
        let result = self.create_effect(req);
        if let Some(d) = &mut self.dialog {
            d.error = result.err().map(|e| e.to_string());
            d.cli = create::cli_status(&self.repo);
        }
        cx.notify();
    }

    /// The dialog's "Build the CLI".
    pub fn create_build_cli(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.dialog {
            d.error = d.start_build(&self.repo).err().map(|e| format!("Could not start cargo: {e}"));
        }
        cx.notify();
    }

    pub fn create_cancel_build(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = &self.dialog {
            d.cancel_build();
        }
        cx.notify();
    }

    /// The CLI runs for a creation.
    pub fn creating(&self) -> Option<String> {
        self.creation.as_ref().map(|c| c.request().id())
    }

    /// Whether "Create" may be pressed: a valid request, a usable CLI, nothing running, nothing in the way.
    pub fn can_create(&self) -> bool {
        self.dialog.as_ref().is_some_and(|d| d.problem(&self.entries).is_none() && d.cli.is_ready() && !d.building()) && self.creation.is_none() && self.editor.tree_blocked().is_none()
    }

    /// Start a creation: the checks, the snapshot and the CLI (see `Creation::start`).
    fn create_effect(&mut self, req: NewEffect) -> Result<(), create::StartError> {
        self.creation = Some(Creation::start(&mut self.editor, &self.repo, req)?);
        Ok(())
    }

    /// The CLI ended: the list is read again and the new effect opens, or the dialog keeps the CLI's message.
    fn creation_tick(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(done) = self.creation.as_mut().and_then(|c| c.poll(&mut self.editor)) else { return false };
        self.creation = None;
        self.entries = scan(&fx_dir(&self.repo));
        let summary = done.summary();
        self.last_creation = Some(summary.clone());
        self.notice = Some(summary.clone());
        match done {
            create::Finished::Created { id, .. } => {
                self.dialog = None;
                self.open(&id, cx);
            }
            create::Finished::Failed { .. } => {
                if let Some(d) = &mut self.dialog {
                    d.error = Some(summary);
                }
            }
        }
        true
    }

    /// The app is quitting: `omp` is stopped, and the snapshots go with the session.
    pub fn end_session(&mut self) {
        self.sessions.close(OMP_GRACE);
        self.editor.end_session();
    }

    // -------------------------------------------------------------------------------------------------
    // The agent: its tool calls, its turns, the chat

    /// Answers a tool call of the agent (it arrives from the thread that serves the call).
    fn serve(&mut self, env: Envelope, cx: &mut Context<Self>) {
        let Envelope { effect, call, reply } = env;
        // a chat whose effect is not the one shown never changes what the author sees
        let path_of = |id: &str| self.entries.iter().find(|e| e.id == id).map(|e| e.path.strip_prefix(&self.repo).unwrap_or(&e.path).display().to_string());
        if let Some(r) = host_bridge::refuse(effect.as_deref(), self.state.id.as_deref(), &call, path_of) {
            let _ = reply.send(r);
            return;
        }
        let answer = match call {
            Call::Snapshot => Reply::Snapshot(Box::new(host_bridge::snapshot(&self.editor, &self.state, &self.repo))),
            Call::Capture { req, deadline, cancel } => {
                self.captures.push(req, deadline, cancel, reply);
                return;
            }
            Call::Set(req) => {
                let applied = host_bridge::apply_set(&mut self.editor, &req);
                let moved = applied.opts.is_some();
                if let Some(o) = applied.opts {
                    self.session.send(o);
                }
                let render = match applied.seed {
                    Some(seed) => self.state.set_seed(seed),
                    None if moved => self.state.render_request(),
                    None => None,
                };
                self.issue(render, cx);
                if let Some(c) = applied.commit {
                    self.after_commit(c, cx);
                }
                match applied.result {
                    Ok(o) => Reply::Set(o),
                    Err(why) => Reply::Failed(why),
                }
            }
            Call::Open(id) => match self.open_for_agent(&id, cx) {
                Ok(()) => Reply::Done,
                Err(why) => Reply::Failed(why),
            },
            Call::EffectIds => {
                // the agent may have just made an effect with `pixelfx new`: the list is read again
                self.entries = scan(&fx_dir(&self.repo));
                Reply::Ids(self.entries.iter().map(|e| e.id.clone()).collect())
            }
            Call::Seek(frame) => {
                self.state.playback.playing = false;
                self.state.playback.scrub(frame);
                cx.notify();
                Reply::Done
            }
            Call::Play(req) => {
                if let Some(p) = req.playing {
                    self.state.playback.playing = p;
                }
                if let Some(s) = req.speed {
                    self.state.playback.speed = s;
                }
                if let Some(r) = req.repeat {
                    self.state.playback.repeat = r;
                }
                cx.notify();
                Reply::Done
            }
        };
        let _ = reply.send(answer);
    }

    /// `studio_open`: the agent switches the preview to another effect, unless unsaved edits of the author's stand in
    /// the way (it does not get to discard them).
    fn open_for_agent(&mut self, id: &str, cx: &mut Context<Self>) -> Result<(), String> {
        if !self.entries.iter().any(|e| e.id == id) {
            self.entries = scan(&fx_dir(&self.repo));
        }
        if !self.entries.iter().any(|e| e.id == id) {
            return Err(format!("There is no effect `{id}`."));
        }
        if self.editor.dirty() && self.editor.id() != Some(id) {
            return Err(format!("{} has unsaved changes (options, meta or source). Write them with `studio_set` and `persist: true`, drop them with `studio_set` and `reset: \"all\"`, or ask the author, before opening another effect.", self.editor.id().unwrap_or("The open effect")));
        }
        self.open_now(id, cx);
        Ok(())
    }

    /// The chat of the open effect (`None` with no effect open): the Chat panel always shows this one.
    pub fn chat(&self) -> Option<Chat> {
        self.sessions.chat(self.state.id.as_deref()?)
    }

    /// The file of an effect, relative to the repository (what the agent is told).
    fn rel_path(&self, id: &str) -> String {
        self.entries.iter().find(|e| e.id == id).map(|e| e.path.strip_prefix(&self.repo).unwrap_or(&e.path).display().to_string()).unwrap_or_default()
    }

    /// What the chats did since the last tick: the turns that began or ended (snapshots, the index, unseen results),
    /// the processes of effects that are not open let go, and the editors locked while the open effect's turn runs.
    fn sync_sessions(&mut self) {
        let open = self.state.id.clone();
        let report = self.sessions.sync(open.as_deref(), self.editor.history_mut());
        if let Some(w) = report.warnings.into_iter().next() {
            self.chat_hint = Some(w);
        }
        turn::sync_lock(&mut self.editor, open.as_deref().is_some_and(|id| self.sessions.turn_active(id)));
        if let Some(p) = self.sessions.take_problem() {
            self.notice = Some(p);
        }
    }

    /// The panel's "Retry" / "Reconnect": the open effect's `omp` starts again, and its stored session is resumed.
    pub fn chat_connect(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.state.id.clone() {
            let path = self.rel_path(&id);
            self.sessions.connect(&id, &path);
        }
        cx.notify();
    }

    /// Sends the author's message in the open effect's chat. False (and a hint under the input, the text kept) when it
    /// cannot go now.
    pub fn chat_send(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let text = text.trim();
        let Some(id) = self.state.id.clone() else {
            self.chat_hint = Some("Open an effect first: each effect has its own chat.".to_string());
            cx.notify();
            return false;
        };
        let refusal = match self.chat().map(|c| c.read(|s| s.can_send(text))) {
            Some(Err(e)) => Some(e.to_string()),
            _ if self.creation.is_some() => Some("An effect is being created: try again in a moment.".to_string()),
            _ if self.editor.buffer_dirty() || self.editor.conflict() => Some("The source has unsaved edits or differs from the file on disk: save or resolve that first. The agent edits the file itself.".to_string()),
            _ => None,
        };
        if refusal.is_some() {
            self.chat_hint = refusal;
            cx.notify();
            return false;
        }
        let context = host_bridge::snapshot(&self.editor, &self.state, &self.repo).context_header();
        let frame = self.state.playback.frame() + 1;
        let image = if self.attach_frame { self.shown_png().map(|p| png_attachment(&p, frame)) } else { None };
        let label: String = format!("Agent: {}", text.lines().next().unwrap_or_default().chars().take(60).collect::<String>());
        let no_frame = self.attach_frame && image.is_none();
        let path = self.rel_path(&id);
        match self.sessions.send(&id, &path, text, Some(context), image, self.editor.history_mut(), &label) {
            Ok(warning) => {
                self.chat_hint = warning.or_else(|| no_frame.then(|| "There is no frame to attach yet: the message went without one.".to_string()));
                // the editors are read-only from the moment the turn starts, not from the next tick
                turn::sync_lock(&mut self.editor, true);
                cx.notify();
                true
            }
            Err(e) => {
                self.chat_hint = Some(e);
                cx.notify();
                false
            }
        }
    }

    /// The shown plane as a PNG for a prompt: upscaled to about 384 px, at most 8 times.
    fn shown_png(&self) -> Option<Vec<u8>> {
        let shown = self.state.shown()?;
        let p = &shown.plane;
        let (w, h) = (p.w as usize, p.h as usize);
        let zoom = (384 / w.max(h).max(1)).clamp(1, 8);
        png_from_pnm(&upscale_pnm(&p.rgba, w, h, zoom))
    }

    pub fn chat_abort(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = &self.state.id {
            self.sessions.abort(id);
        }
        cx.notify();
    }

    /// The panel's "New session": the open effect's chat starts over (the other effects' chats are not touched).
    pub fn chat_new_session(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.state.id.clone() {
            self.chat_hint = self.sessions.new_session(&id).err();
        }
        cx.notify();
    }

    pub fn chat_set_model(&mut self, provider: &str, id: &str, cx: &mut Context<Self>) {
        if let Some(effect) = &self.state.id {
            self.sessions.set_model(effect, provider, id);
        }
        cx.notify();
    }

    /// The history entry of the open effect's last agent turn that changed files, while nothing has replaced it.
    pub fn last_turn(&self) -> Option<u32> {
        self.sessions.last_turn(self.state.id.as_deref()?)
    }

    /// "Revert this turn": the files the open effect's last turn changed go back as they were before it.
    pub fn revert_turn(&mut self, force: bool, cx: &mut Context<Self>) {
        let (Some(id), Some(n)) = (self.state.id.clone(), self.last_turn()) else { return };
        self.revert(n, force, cx);
        if self.editor.history().status(n) == Some(crate::history::Status::Reverted) {
            self.sessions.forget_turn(&id);
        }
    }

    /// Fold or unfold a category of the effects list (kept with the layout).
    pub fn toggle_fold(&mut self, category: &str, cx: &mut Context<Self>) {
        self.folds.toggle(category);
        self.save_folds();
        cx.notify();
    }

    pub fn set_fold(&mut self, category: &str, collapsed: bool, cx: &mut Context<Self>) {
        if self.folds.set(category, collapsed) {
            self.save_folds();
            cx.notify();
        }
    }

    fn save_folds(&self) {
        if let Err(e) = self.folds.save(&self.repo) {
            eprintln!("pixelfx-studio: could not save the folds of the effects list: {e}");
        }
    }

    pub fn toggle_play(&mut self, cx: &mut Context<Self>) {
        self.state.playback.playing = !self.state.playback.playing;
        cx.notify();
    }

    pub fn step(&mut self, delta: i64, cx: &mut Context<Self>) {
        self.state.playback.playing = false;
        self.state.playback.step(delta);
        cx.notify();
    }

    pub fn scrub(&mut self, frame: usize, cx: &mut Context<Self>) {
        if frame != self.state.playback.frame() {
            self.state.playback.scrub(frame);
            cx.notify();
        }
    }

    pub fn again(&mut self, cx: &mut Context<Self>) {
        self.state.playback.restart();
        self.state.playback.playing = true;
        cx.notify();
    }

    pub fn set_speed(&mut self, speed: f64, cx: &mut Context<Self>) {
        self.state.playback.speed = speed;
        cx.notify();
    }

    pub fn toggle_repeat(&mut self, cx: &mut Context<Self>) {
        self.state.playback.repeat = !self.state.playback.repeat;
        cx.notify();
    }

    pub fn set_plane(&mut self, p: Plane, cx: &mut Context<Self>) {
        let r = self.state.set_plane(p);
        self.issue(r, cx);
    }

    pub fn set_backdrop(&mut self, name: &str, cx: &mut Context<Self>) {
        let r = self.state.set_backdrop(name);
        self.issue(r, cx);
    }

    pub fn reroll(&mut self, cx: &mut Context<Self>) {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        let r = self.state.set_seed(seed_from(nanos));
        self.issue(r, cx);
    }

    /// The zoom in effect: the chosen one, or the largest that fits the preview area.
    pub fn zoom(&self, scale: f32) -> u32 {
        if let Some(z) = self.state.zoom {
            return z;
        }
        match (self.state.canvas(), self.avail.width > px(0.)) {
            (Some([w, h]), true) => fit_zoom(w, h, self.avail.width.into(), self.avail.height.into(), scale),
            _ => 1,
        }
    }

    pub fn zoom_by(&mut self, delta: i32, scale: f32, cx: &mut Context<Self>) {
        let z = (self.zoom(scale) as i32 + delta).clamp(1, MAX_ZOOM as i32) as u32;
        self.state.zoom = Some(z);
        cx.notify();
    }

    pub fn zoom_fit(&mut self, cx: &mut Context<Self>) {
        self.state.zoom = None;
        cx.notify();
    }

    /// The picture at the playhead, upscaled by the zoom in device pixels.
    pub fn picture(&mut self, window: &mut Window, cx: &App) -> Option<Pic> {
        let shown = self.state.shown()?;
        let scale = window.scale_factor();
        let zoom = self.zoom(scale);
        let dz = device_zoom(zoom, scale);
        let p = &shown.plane;
        let key = PicKey { render: p.id, frame: p.frame, plane: p.plane, device_zoom: dz };
        let image = match self.images.get(&key) {
            Some(i) => i.clone(),
            None => {
                if self.images.len() >= IMAGE_CACHE {
                    for (_, old) in self.images.drain() {
                        let _ = window.drop_image(old);
                    }
                }
                let pnm = upscale_pnm(&p.rgba, p.w as usize, p.h as usize, dz);
                if let (Some(path), true) = (&self.dump, self.dumped_frame && !self.state.is_rendering()) {
                    let png = png_from_pnm(&pnm).expect("upscale_pnm writes a valid P6");
                    std::fs::write(path, png).expect("write the dump");
                    eprintln!("dumped frame {} of {:?}: {}x{} px, device zoom {dz} (window scale {scale}), to {}", p.frame, self.state.id, p.w as usize * dz, p.h as usize * dz, path.display());
                    std::process::exit(0);
                }
                let image = Image::from_bytes(ImageFormat::Pnm, pnm).to_image_data(cx.svg_renderer()).ok()?;
                self.images.insert(key, image.clone());
                image
            }
        };
        let (width, height) = logical_size(p.w as usize, p.h as usize, dz, scale);
        Some(Pic { image, width, height, zoom, device_zoom: dz, scale })
    }
}

/// The command palette: a search over every effect, opened with Ctrl+P.
struct Palette {
    list: Entity<CommandState>,
    query: String,
}

/// The window's content: the dock, and the palette over it when open.
struct Workspace {
    dock: Entity<DockArea>,
    studio: Entity<Studio>,
    palette: Option<Palette>,
    focus: FocusHandle,
    layout_path: PathBuf,
    saved: Option<DockAreaState>,
    /// The window title as last set (it carries the effect and its unsaved marker).
    title: String,
    /// The "New effect" dialog's view, while `Studio::dialog` is set.
    create: Option<Entity<CreateView>>,
}

impl Workspace {
    fn new(studio: &Entity<Studio>, repo: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Workspace {
        let (dock, _skin) = DockSkin::dock_area("pixelfx-studio", Some(LAYOUT_VERSION), window, cx);
        register_panels(studio, cx);
        let layout_path = layout_file::path(&repo);
        let restored = layout_file::load::<DockAreaState>(&layout_path).filter(|s| s.version == Some(LAYOUT_VERSION));
        let loaded = restored.clone().is_some_and(|state| dock.update(cx, |d, cx| d.load(state, window, cx)).is_ok());
        if !loaded {
            default_layout(&dock, studio, window, cx);
        }
        let this = Workspace { dock, studio: studio.clone(), palette: None, focus: cx.focus_handle(), layout_path, saved: if loaded { restored } else { None }, title: String::new(), create: None };
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            if this.update(cx, |w, cx| w.save_layout(cx)).is_err() {
                break;
            }
        })
        .detach();
        this
    }

    /// Write the layout when it changed since it was last written or loaded.
    fn save_layout(&mut self, cx: &mut Context<Self>) {
        let state = self.dock.read(cx).dump(cx);
        if self.saved.as_ref() != Some(&state) {
            if let Err(e) = layout_file::save(&self.layout_path, &state) {
                eprintln!("could not save the layout to {}: {e}", self.layout_path.display());
            }
            self.saved = Some(state);
        }
    }
}

impl Workspace {
    fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.take().is_some() {
            window.focus(&self.focus, cx);
        } else {
            let list = cx.new(|cx| CommandState::new(window, cx));
            list.update(cx, |l, cx| l.focus(window, cx));
            self.palette = Some(Palette { list, query: String::new() });
        }
        cx.notify();
    }

    fn palette_element(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let p = self.palette.as_ref()?;
        let entries = &self.studio.read(cx).entries;
        let ranked = rank(entries, &p.query, PALETTE_ROWS);
        // the first row is the command, shown for an empty query and for what matches its label
        let command = id_matches(NEW_EFFECT, &p.query);
        let ids: Vec<Option<String>> = command.then_some(None).into_iter().chain(ranked.iter().map(|e| Some(e.id.clone()))).collect();
        let open = self.studio.read(cx).state.id.clone();
        let items = command.then(|| CommandItem::new().label(NEW_EFFECT)).into_iter().chain(ranked.iter().map(|e| CommandItem::new().label(e.id.clone()).checked(open.as_deref() == Some(e.id.as_str()))));
        let this = cx.entity();
        let (this_q, this_c, this_x) = (this.clone(), this.clone(), this);
        let studio = self.studio.clone();
        let list = Command::new(&p.list)
            .filterable(false)
            .placeholder("Open an effect, or type `new`")
            .items(items)
            .on_query(move |q, _, cx| {
                let q = q.to_string();
                this_q.update(cx, |w, cx| {
                    if let Some(p) = w.palette.as_mut() {
                        p.query = q;
                    }
                    cx.notify();
                });
            })
            .on_confirm(move |ix, window, cx| {
                match ids.get(ix.row) {
                    Some(Some(id)) => studio.update(cx, |s, cx| s.open(id, cx)),
                    Some(None) => studio.update(cx, |s, cx| s.open_create_dialog(cx)),
                    None => {}
                }
                this_c.update(cx, |w, cx| w.toggle_palette(window, cx));
            })
            .on_cancel(move |window, cx| this_x.update(cx, |w, cx| w.toggle_palette(window, cx)));
        Some(div().occlude().absolute().top_0().left_0().size_full().flex().justify_center().pt(px(80.)).child(div().w(px(560.)).h(px(420.)).child(list)))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (id, dirty, leave) = {
            let s = self.studio.read(cx);
            (s.editor.id().map(str::to_string), s.editor.dirty(), s.leave.clone())
        };
        let title = match &id {
            Some(id) => format!("pixelfx Studio: {id}{}", if dirty { " *" } else { "" }),
            None => "pixelfx Studio".to_string(),
        };
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let dialog_open = self.studio.read(cx).dialog.is_some();
        if dialog_open && self.create.is_none() {
            self.create = Some(CreateView::new(&self.studio, window, cx));
        } else if !dialog_open {
            self.create = None;
        }
        let palette = self.palette_element(cx);
        let prompt = leave.map(|l| self.leave_prompt(&l, id.as_deref().unwrap_or_default(), cx));
        div()
            .id("workspace")
            .size_full()
            .relative()
            .bg(cx.theme().colors.background)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                let m = ev.keystroke.modifiers;
                if m.control && ev.keystroke.key == "p" {
                    this.toggle_palette(window, cx);
                } else if m.control && ev.keystroke.key == "s" {
                    this.studio.update(cx, |s, cx| s.save(cx));
                }
            }))
            .child(self.dock.clone())
            .children(palette)
            .children(prompt)
            .children(self.create.clone())
    }
}

impl Workspace {
    /// The Save / Discard / Cancel prompt over the window, for the action held back by unsaved edits.
    fn leave_prompt(&self, leave: &Leave, id: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let what = match leave {
            Leave::Open(to) => format!("Open {to}"),
            Leave::Close => "Close Studio".to_string(),
        };
        let c = cx.theme().colors;
        let (a, b, d) = (self.studio.clone(), self.studio.clone(), self.studio.clone());
        let card = div()
            .w(px(440.))
            .p_4()
            .rounded_md()
            .bg(c.secondary)
            .text_color(c.secondary_foreground)
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_sm().child(format!("{id} has unsaved changes.")))
            .child(div().text_xs().text_color(c.muted_foreground).child(format!("{what}: save them into the file first, discard them, or stay.")))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(Button::new("leave-save").small().primary().label("Save").on_click(move |_, _, cx: &mut App| a.update(cx, |s, cx| s.leave_save(cx))))
                    .child(Button::new("leave-discard").small().label("Discard").on_click(move |_, _, cx: &mut App| b.update(cx, |s, cx| s.leave_discard(cx))))
                    .child(Button::new("leave-cancel").small().label("Cancel").on_click(move |_, _, cx: &mut App| d.update(cx, |s, cx| s.leave_cancel(cx)))),
            );
        div().occlude().absolute().top_0().left_0().size_full().flex().justify_center().items_center().bg(gpui_kit::black().opacity(0.5)).child(card)
    }
}


fn register_panels(studio: &Entity<Studio>, cx: &mut App) {
    let s = studio.clone();
    register_panel(cx, EffectsPanel::NAME, move |_, window, cx| panel_handle(EffectsPanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, PreviewPanel::NAME, move |_, window, cx| panel_handle(PreviewPanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, InfoPanel::NAME, move |_, _, cx| panel_handle(InfoPanel::new(&s, cx)));
    let s = studio.clone();
    register_panel(cx, OutputPanel::NAME, move |_, window, cx| panel_handle(OutputPanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, ControlsPanel::NAME, move |_, window, cx| panel_handle(ControlsPanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, MetaPanel::NAME, move |_, window, cx| panel_handle(MetaPanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, SourcePanel::NAME, move |_, window, cx| panel_handle(SourcePanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, HistoryPanel::NAME, move |_, window, cx| panel_handle(HistoryPanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, ChatPanel::NAME, move |_, window, cx| panel_handle(ChatPanel::new(&s, window, cx)));
}

/// Left: effects; centre: preview; right: the effect's facts and its editors over the chat with the agent; bottom:
/// source, build output, history.
fn default_layout(dock: &Entity<DockArea>, studio: &Entity<Studio>, window: &mut Window, cx: &mut Context<Workspace>) {
    let effects = panel_handle(EffectsPanel::new(studio, window, cx));
    let preview = panel_handle(PreviewPanel::new(studio, window, cx));
    let info = panel_handle(InfoPanel::new(studio, cx));
    let controls = panel_handle(ControlsPanel::new(studio, window, cx));
    let meta = panel_handle(MetaPanel::new(studio, window, cx));
    let source = panel_handle(SourcePanel::new(studio, window, cx));
    let output = panel_handle(OutputPanel::new(studio, window, cx));
    let history = panel_handle(HistoryPanel::new(studio, window, cx));
    let chat = panel_handle(ChatPanel::new(studio, window, cx));
    dock.update(cx, |d, cx| {
        d.set_center(DockLayout::h_split().child(DockLayout::tabs().panel_view(preview, cx), None), window, cx);
        d.set_dock(DockPlacement::Left, DockLayout::tabs().panel_view(effects, cx), window, cx);
        let editors = DockLayout::tabs().panel_view(info, cx).panel_view(controls, cx).panel_view(meta, cx).active_index(1);
        d.set_dock(DockPlacement::Right, DockLayout::v_split().child(editors, None).child(DockLayout::tabs().panel_view(chat, cx), Some(px(360.))), window, cx);
        d.set_dock(DockPlacement::Bottom, DockLayout::tabs().panel_view(source, cx).panel_view(output, cx).panel_view(history, cx), window, cx);
        d.set_dock_size(DockPlacement::Left, px(260.), window, cx);
        d.set_dock_size(DockPlacement::Right, px(380.), window, cx);
        d.set_dock_size(DockPlacement::Bottom, px(320.), window, cx);
    });
}

/// How Studio starts the `omp` of an effect's session: in the repository root, with Studio's addition to the system
/// prompt (naming the effect) and the session's directory and id, so that `omp` keeps the conversation there and
/// continues it. `PIXELFX_STUDIO_OMP` names another binary and `PIXELFX_STUDIO_OMP_ARGS` adds arguments (split at
/// whitespace), for trials and tests.
fn omp_launch(repo: &Path, spec: &Spec) -> Launch {
    let prompt = format!("{AGENT_PROMPT}\n\n## This chat\n\nThis chat belongs to the effect `{}` ({}). Work on that effect; Studio's tools act on it only while the author has it open.\n", spec.effect, spec.path);
    let mut config = SpawnConfig::omp(repo, Some(&prompt)).cwd(repo);
    if let Some(program) = std::env::var_os("PIXELFX_STUDIO_OMP") {
        config.program = program;
    }
    for arg in spec.args() {
        config = config.arg(arg);
    }
    if let Ok(extra) = std::env::var("PIXELFX_STUDIO_OMP_ARGS") {
        for arg in extra.split_whitespace() {
            config = config.arg(arg);
        }
    }
    Launch { config, probe_version: true, describer: None, scope: String::new() }
}

/// What the sessions start `omp` with, reach Studio through and describe their tool rows with.
fn session_env(repo: &Path, bridge: Bridge) -> Env {
    let repo = repo.to_path_buf();
    Env {
        launch: Box::new(move |spec| omp_launch(&repo, spec)),
        host: Box::new(move |effect| Arc::new(bridge.scoped(effect))),
        limits: Limits::default(),
        describe: describe_launch(),
    }
}

/// How the describer of the tool rows starts: `None` with `PIXELFX_STUDIO_DESCRIBE=off`. `PIXELFX_STUDIO_DESCRIBE_OMP`
/// names another binary and `PIXELFX_STUDIO_DESCRIBE_OMP_ARGS` adds arguments (split at whitespace), for tests.
fn describe_launch() -> Option<Describe> {
    if std::env::var("PIXELFX_STUDIO_DESCRIBE").is_ok_and(|v| matches!(v.as_str(), "off" | "0" | "no" | "false")) {
        return None;
    }
    let mut d = Describe::omp(std::env::temp_dir());
    if let Some(program) = std::env::var_os("PIXELFX_STUDIO_DESCRIBE_OMP") {
        d.config.program = program;
    }
    if let Ok(extra) = std::env::var("PIXELFX_STUDIO_DESCRIBE_OMP_ARGS") {
        for arg in extra.split_whitespace() {
            d.config = d.config.arg(arg);
        }
    }
    Some(d)
}

/// The repository root: `PIXELFX_ROOT`, else the nearest directory upward from the working directory that holds the
/// effects.
fn find_repo() -> Option<PathBuf> {
    if let Some(r) = std::env::var_os("PIXELFX_ROOT") {
        return Some(PathBuf::from(r));
    }
    let mut dir = std::env::current_dir().ok()?;
    loop {
        if fx_dir(&dir).is_dir() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

pub fn run() {
    let Some(repo) = find_repo() else {
        eprintln!("pixelfx-studio: run it inside the pixelfx repository (or set PIXELFX_ROOT)");
        std::process::exit(1);
    };
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        let studio = cx.new(|cx| Studio::new(repo.clone(), cx));
        // the snapshots belong to this run: delete them when it ends
        let quitting = studio.clone();
        cx.on_app_quit(move |cx| {
            quitting.update(cx, |s, _| s.end_session());
            async {}
        })
        .detach();
        // `pixelfx-studio explosions/big-explosion` opens that effect
        if let Some(id) = std::env::args().nth(1) {
            studio.update(cx, |s, cx| s.open(&id, cx));
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1500.), px(940.)), cx))),
            titlebar: Some(TitlebarOptions { title: Some("pixelfx Studio".into()), ..TitlebarOptions::default() }),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            let guard = studio.clone();
            window.on_window_should_close(cx, move |_, cx| guard.update(cx, |s, cx| s.request_close(cx)));
            cx.new(|cx| Workspace::new(&studio, repo, window, cx))
        })
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
