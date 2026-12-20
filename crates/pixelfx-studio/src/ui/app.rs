//! The application: the `Studio` model (everything the panels share), the window's root view with its dock, and the
//! entry point.

use super::chat::ChatPanel;
use super::create::{CreateView, FolderView};
use super::effects::EffectsPanel;
use super::history::HistoryPanel;
use super::output::OutputPanel;
use super::fx_controls::ControlsPanel;
use super::launcher::Launcher;
use super::preview::PreviewPanel;
use super::source::SourcePanel;
use crate::catalog::{matches as id_matches, rank};
use crate::chat::{png_attachment, Chat, Launch};
use crate::effects_list::Folds;
use crate::sessions::{Env, Sessions, Spec};
use crate::store::{self, Store};
use crate::create::{self, Creation, Dialog, FolderDialog, NewEffect, Reference, Step};
use crate::describe::Describe;
use crate::host_bridge::{self, Bridge, Call, CaptureQueue, Envelope, Reply};
use crate::host_tools::{agent_prompt, Elsewhere, HelperItem, HelperUser, HelperView, Limits, Snapshot, Waiting};
use crate::rpc::SpawnConfig;
use crate::turn;
use crate::editor::{Commit, Editor};
use crate::knobs::MetaInput;
use crate::layout_file;
use crate::protocol::Plane;
use crate::helpers::{self, HelperCache, MapState, Release};
use crate::project::{Kind, Project};
use crate::projects::{self, Recent};
use crate::scan::{tree, EffectEntry, Tree};
use crate::session::{Request, Session, Update};
use crate::state::{commit_touched_sources, seed_from, selection_after_rescan, sources_touched, tool_view, PreviewState, Selection, ToolView};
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
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The version of the saved layout; a file with another one is ignored. 5: one Effect tab (header and controls) over the Chat panel in the right dock.
const LAYOUT_VERSION: usize = 5;
/// How long `omp` has to exit when Studio quits before it is killed.
const OMP_GRACE: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(8);
/// Decoded pictures kept; the playing clip's frames fit, a long clip does not and decodes again.
const IMAGE_CACHE: usize = 96;
const PALETTE_ROWS: usize = 12;
/// The palette's command row, and the Effects panel's button.
pub(super) const NEW_EFFECT: &str = "New effect";
const OPEN_PROJECT: &str = "Open project…";
/// Why the helper chat has no data: the background read of the helpers died; the next change of a file reads again.
const HELPERS_UNREADABLE: &str = "The helpers could not be read for the current files: change or save a file in the effects tree to read them again.";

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
    /// Open another project (a new Studio process).
    Project(PathBuf),
}

/// Everything the panels share.
pub struct Studio {
    /// The effects directory as last scanned; `entries` are its effects.
    pub tree: Tree,
    /// Counts the changes of the tree and of any `.rs` file under it: what the helper map is read again for.
    pub fx_rev: u64,
    /// What the New effect and New folder dialogs show of the tree's problems, read once per `fx_rev`.
    pub tree_cache: create::TreeProblems,
    /// Who uses which helper, read on a thread of its own whenever `fx_rev` moves (the previous map shows meanwhile).
    pub helpers: HelperCache,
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
    pub project: Project,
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
    /// `new`: the script holds until the turn of this effect's chat has ended and been booked (history entry, index).
    script_new: Option<crate::script::NewWait>,
    script_describe_until: Option<Instant>,
    /// The chats, one session per effect: each has its own `omp`, its own turn and its stored record.
    pub sessions: Sessions,
    /// What the agents' tool calls have sent that the tick has not served yet.
    bridge_rx: Receiver<Envelope>,
    captures: CaptureQueue,
    /// Agent `studio_state` calls waiting for the helpers' map to catch up with the tree.
    /// Each with the session key of what was selected when it asked.
    snapshot_waiters: Vec<(Option<String>, Sender<Reply>)>,
    /// The open effect's helper chain changed in a rescan: it builds again on the next tick.
    libs_changed: bool,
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
    /// The "New folder" dialog, while it is open.
    pub folder_dialog: Option<FolderDialog>,
    /// The creation under way: the agent of the new effect's chat has been asked to write its file. It ends when the
    /// file is listed (the effect opens, when its pending selection is still the author's) or its turn ended without it.
    creation: Option<Creation>,
    /// What the author looks at: an effect, a `_lib.rs` or the effect being created. The chat panel and the agent's
    /// tools follow it; the preview shows `state.id`'s effect only for `Selection::Effect`.
    pub selection: Option<Selection>,
    /// How the last creation ended (the script's `status` prints it).
    last_creation: Option<String>,
    /// The projects opened before, newest first.
    pub recents: Vec<Recent>,
}

impl Studio {
    fn new(project: Project, cx: &mut Context<Self>) -> Studio {
        let tree = tree(&project.fx_dir);
        let entries: Vec<EffectEntry> = tree.effects().into_iter().cloned().collect();
        let editor = Editor::new(&project).unwrap_or_else(|e| {
            eprintln!("pixelfx-studio: cannot start the edit history under {}: {e}", project.root.display());
            std::process::exit(1)
        });
        let watcher = Watcher::start(&project.fx_dir, editor.own_writes(), DEBOUNCE)
            .map_err(|e| eprintln!("pixelfx-studio: not watching {}: {e}", project.fx_dir.display()))
            .ok();
        let (bridge, bridge_rx) = Bridge::new();
        let sessions = Sessions::new(Store::open(&store::data_dir(&project.root), store::now()), session_env(&project, bridge));
        let folds = Folds::load(&project.root);
        let studio = Studio {
            tree,
            fx_rev: 0,
            tree_cache: create::TreeProblems::default(),
            helpers: HelperCache::default(),
            entries,
            state: PreviewState::default(),
            session: Session::start(project.clone()),
            last_tick: Instant::now(),
            images: HashMap::new(),
            avail: size(px(0.), px(0.)),
            dump: std::env::var_os("PIXELFX_STUDIO_DUMP").map(PathBuf::from),
            dumped_frame: false,
            editor,
            watcher,
            project,
            source_gen: 0,
            build_gen: 0,
            notice: None,
            leave: None,
            script: std::env::var_os("PIXELFX_STUDIO_SCRIPT").and_then(|p| std::fs::read_to_string(p).ok()).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default(),
            script_until: Instant::now(),
            script_chat_until: None,
            script_new: None,
            script_describe_until: None,
            sessions,
            bridge_rx,
            captures: CaptureQueue::default(),
            snapshot_waiters: Vec::new(),
            libs_changed: false,
            chat_rev: (0, 0),
            folds,
            reveal_gen: 0,
            attach_frame: false,
            chat_hint: None,
            dialog: None,
            folder_dialog: None,
            creation: None,
            selection: None,
            last_creation: None,
            recents: projects::load(&projects::file()),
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
        if let Some(lib) = self.lib_of_key(id) {
            return self.show_helper(lib, cx);
        }
        let Some(entry) = self.entries.iter().find(|e| e.id == id).cloned() else { return };
        self.leave = None;
        self.selection = Some(Selection::Effect(id.to_string()));
        // the effect's chat (stored or new) is the panel's now, its result is seen, and the list shows the effect
        self.sessions.open(id);
        if self.folds.reveal(id) {
            self.save_folds();
        }
        self.reveal_gen += 1;
        if entry.draft {
            // an empty file is not built or previewed: the agent has not written the effect yet
            cx.notify();
            return;
        }
        self.state.open(id);
        if let Err(e) = self.editor.open(&entry) {
            self.notice = Some(format!("Could not read {}: {e}", entry.path.display()));
        }
        self.source_gen += 1;
        self.session.send(Request::Open(entry));
        cx.notify();
    }

    /// The `_lib.rs` whose session key is `key` (`<folder>/_lib`, `_lib` at the top).
    fn lib_of_key(&self, key: &str) -> Option<PathBuf> {
        let folder = crate::helpers::lib_folder_of_key(key)?;
        self.tree.libs().into_iter().find(|(f, _)| *f == folder).map(|(_, p)| p.to_path_buf())
    }

    /// Select a `_lib.rs`: its chat is the panel's, and the agent's tools talk about its helpers and their users.
    pub fn show_helper(&mut self, lib: PathBuf, cx: &mut Context<Self>) {
        self.leave = None;
        let selection = Selection::Helper(lib);
        let key = selection.key(&self.project.fx_dir);
        self.selection = Some(selection);
        self.sessions.open(&key);
        if self.folds.reveal(&key) {
            self.save_folds();
        }
        cx.notify();
    }

    /// The helpers of `lib` and who uses them, from the map as last read (the Preview panel's: it may be a moment
    /// behind the files).
    pub fn helper_view(&self, lib: &Path) -> HelperView {
        let rel = lib.strip_prefix(&self.project.root).unwrap_or(lib).display().to_string();
        let helpers = self.helpers.map()
            .helpers_of(lib)
            .into_iter()
            .map(|h| HelperItem { name: h.name, kind: h.kind.to_string(), line: h.line, doc: h.doc, users: h.users.into_iter().map(|(id, direct)| HelperUser { id, direct }).collect() })
            .collect();
        let error = self.helpers.map().error_of(lib).map(str::to_string);
        let last_users = if error.is_some() { self.helpers.last_users(lib) } else { Vec::new() };
        HelperView { path: rel, helpers, error, last_users }
    }

    /// An effect of the project, else of the library, as a reference for a new effect.
    fn reference(&self, id: &str) -> Option<Reference> {
        if let Some(e) = self.entries.iter().find(|e| e.id == id) {
            return Some(Reference { id: id.to_string(), path: e.path.clone(), library: false });
        }
        let lib = self.project.library.as_ref()?;
        crate::scan::scan(lib).into_iter().find(|e| e.id == id).map(|e| Reference { id: e.id, path: e.path, library: true })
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
            Some(Leave::Project(dir)) => self.relaunch_into(&dir, cx),
            None => {}
        }
    }

    /// Ask for a project folder and open it.
    pub fn pick_project(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Open project".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut chosen))) = paths.await {
                if let Some(dir) = chosen.pop() {
                    this.update(cx, |s, cx| s.switch_project(dir, cx)).ok();
                }
            }
        })
        .detach();
    }

    /// Open `dir` in a new Studio and end this one; unsaved edits are asked about first.
    pub fn switch_project(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if self.editor.dirty() {
            self.leave = Some(Leave::Project(dir));
            cx.notify();
            return;
        }
        self.relaunch_into(&dir, cx);
    }

    fn relaunch_into(&mut self, dir: &Path, cx: &mut Context<Self>) {
        self.leave = None;
        match projects::relaunch(dir) {
            Ok(()) => {
                self.end_session();
                cx.quit();
            }
            Err(e) => {
                self.notice = Some(format!("Could not start Studio for {}: {e}", dir.display()));
                cx.notify();
            }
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
        let known = |p: &std::path::Path| self.tree.libs().iter().any(|(_, l)| *l == p);
        // an effect or a `_*.rs` helper that came or went changes the tree; a changed file may change who uses what
        let is_tree_file = |p: &std::path::Path| {
            let Ok(rest) = p.strip_prefix(&self.project.fx_dir) else { return false };
            let parts: Vec<_> = rest.components().map(|c| c.as_os_str().to_string_lossy()).collect();
            parts.split_last().is_some_and(|(file, dirs)| file.ends_with(".rs") && dirs.iter().all(|d| !d.starts_with('_')) && (!dirs.is_empty() || file.starts_with('_')))
        };
        // a file that came, went, or turned into or out of a draft changes the list
        let tree_changed = |c: &crate::watch::Change| {
            let before = self.entries.iter().find(|e| e.path == c.path).map(|e| e.draft);
            let now = c.hash.map(|_| std::fs::read(&c.path).is_ok_and(|b| crate::scan::is_draft_bytes(&b)));
            crate::state::tree_changed(before, before.is_none() && known(&c.path), now)
        };
        // whatever the batch holds, the helpers' map is read again (a rescan that finds the tree equal does not)
        if sources_touched(&self.project.fx_dir, changes) {
            self.fx_rev += 1;
        }
        if changes.iter().any(|c| c.is_folder() || (is_tree_file(&c.path) && tree_changed(c))) {
            self.rescan();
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
        if self.helpers.sync(self.fx_rev, &self.tree) {
            changed = true;
        }
        self.release_snapshot_waiters();
        // a helper came or went above the open effect: it builds again with the new chain
        if std::mem::take(&mut self.libs_changed) {
            self.rebuild(cx);
        }
        self.sync_sessions();
        if self.creation_tick() | self.open_filled_draft(cx) | self.dialog.as_mut().is_some_and(|d| d.tick(&self.project.cli_home)) {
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
        // Studio's own writes are not reported by the watcher
        if commit_touched_sources(&c) {
            self.sources_changed();
        }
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
                self.sources_changed();
                self.notice = Some(format!("Reverted entry {n}: {} restored, {} removed{}.", r.restored.len(), r.removed.len(), match r.index {
                    crate::history::Indexed::Ran => ", index rewritten".to_string(),
                    crate::history::Indexed::Failed(_) => format!(", index NOT rewritten (run `{}`)", crate::host_tools::index_command(&self.project)),
                    crate::history::Indexed::NotNeeded => String::new(),
                }));
                if !r.removed.is_empty() || r.restored.iter().any(|p| !self.entries.iter().any(|e| e.path.ends_with(p))) {
                    self.rescan();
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
        // `new` holds the script until the agent has written the file, and then until its turn has ended and the
        // session has booked it (the turn's history entry and the index rerun happen in `sync_sessions`)
        if self.creation.is_some() {
            return false;
        }
        if let Some(w) = &mut self.script_new {
            if !w.over(self.sessions.turn_active(&w.id)) {
                return false;
            }
            self.script_new = None;
        }
        let idle = self.state.ready.is_some() && self.state.banner.is_none() && !self.editor.building();
        let may_open = matches!(self.script.front().map(|l| parse(l)), Some(Err(_) | Ok(Some(Cmd::Open(_) | Cmd::New { .. } | Cmd::Folder(_) | Cmd::Sleep(_) | Cmd::Status | Cmd::Quit | Cmd::ChatWait(_) | Cmd::ChatAbort | Cmd::Fold(_) | Cmd::Unfold(_)))));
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
            Cmd::New { id, looping, refs, description } => {
                let refs: Result<Vec<Reference>, String> = refs.iter().map(|r| self.reference(r).ok_or_else(|| format!("There is no effect `{r}` to take as a reference."))).collect();
                let started = refs.and_then(|refs| NewEffect::from_id(&id, looping, &description, refs).map_err(|e| e.to_string())).and_then(|req| self.create_effect(req).map_err(|e| e.to_string()));
                match started {
                    Ok(()) => self.script_new = self.creation.as_ref().map(|c| crate::script::NewWait::new(c.id())),
                    Err(e) => {
                        self.last_creation = Some(format!("refused: {e}"));
                        self.notice = Some(e);
                    }
                }
            }
            Cmd::Folder(path) => match create::make_folder(&self.project, &self.tree, &path) {
                Ok(()) => {
                    self.sources_changed();
                    self.rescan();
                    self.last_creation = Some(format!("made folder {path}"));
                    cx.notify();
                }
                Err(e) => self.notice = Some(e),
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
                let open_id = self.chat_key();
                eprintln!("studio-script: status: chat of {:?}: {}; editors locked {:?}; last turn entry {:?}", open_id, chat.as_ref().map_or_else(|| "none".to_string(), |c| c.read(|s| s.status_line())), self.editor.locked(), self.last_turn());
                eprintln!("studio-script: status: transcript {:?}", chat.as_ref().map(|c| c.read(|s| s.transcript_lines())));
                eprintln!("studio-script: status: stored session {:?}; {}; folded {:?}", open_id.as_deref().and_then(|id| self.sessions.session_id(id)), self.sessions.status_line(), self.folds.collapsed().collect::<Vec<_>>());
                eprintln!("studio-script: status: describer model {:?}; tool rows of the last turn {:?}", chat.as_ref().and_then(|c| c.read(|s| s.describer_model.clone())), chat.as_ref().map(|c| c.read(|s| s.last_turn_tools().iter().map(|t| (t.name.clone(), t.intent.clone(), t.description.clone())).collect::<Vec<_>>())));
                eprintln!("studio-script: status: creating {}, last creation {:?}", self.creation.as_ref().map_or_else(|| "nothing".to_string(), |c| c.id().to_string()), self.last_creation);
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

    /// Open the "New effect" dialog (the list is read again first: an agent may have added effects). `folder` presets
    /// the folder (the one clicked), else the open effect's.
    pub fn open_create_dialog(&mut self, cx: &mut Context<Self>) {
        self.open_create_dialog_in(None, cx);
    }

    pub fn open_create_dialog_in(&mut self, folder: Option<&str>, cx: &mut Context<Self>) {
        if self.dialog.is_none() {
            self.rescan();
            let open_folder = self.selection.as_ref().and_then(Selection::id).and_then(|id| id.rsplit_once('/')).map(|(f, _)| f.to_string());
            self.tree_cache.clear();
            self.dialog = Some(Dialog::new(&self.project, &self.tree, folder.or(open_folder.as_deref())));
            cx.notify();
        }
    }

    /// Open the "New folder" dialog on `parent` (a game only: the pixelfx repository's categories are fixed).
    pub fn open_folder_dialog(&mut self, parent: Option<&str>, cx: &mut Context<Self>) {
        if self.project.kind == Kind::Game && self.folder_dialog.is_none() {
            self.rescan();
            self.tree_cache.clear();
            self.folder_dialog = Some(FolderDialog::new(parent.unwrap_or_default()));
            cx.notify();
        }
    }

    pub fn close_folder_dialog(&mut self, cx: &mut Context<Self>) {
        self.folder_dialog = None;
        cx.notify();
    }

    pub fn folder_edit(&mut self, name: String, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.folder_dialog {
            d.name = name;
            d.error = None;
            cx.notify();
        }
    }

    /// The dialog's "Make folder": the directory is made (no history entry) and shown unfolded; a refusal stays in
    /// the dialog.
    pub fn folder_submit(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &self.folder_dialog else { return };
        let path = d.path();
        self.rescan();
        match create::make_folder(&self.project, &self.tree, &path) {
            Ok(()) => {
                self.folder_dialog = None;
                self.sources_changed();
                self.rescan();
                if self.folds.reveal(&format!("{path}/_")) {
                    self.save_folds();
                }
            }
            Err(e) => {
                if let Some(d) = &mut self.folder_dialog {
                    d.error = Some(e);
                }
            }
        }
        cx.notify();
    }

    /// Close the dialog: a running build is stopped.
    pub fn close_create_dialog(&mut self, cx: &mut Context<Self>) {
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

    /// The dialog's "Create": the request goes to the new effect's chat as a turn, and the dialog closes (the agent
    /// works on, the Chat shows it); a refusal stays in the dialog.
    pub fn create_submit(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.dialog.as_ref() else { return };
        let result = self.create_effect(d.request());
        match result {
            Ok(()) => {
                self.close_create_dialog(cx);
            }
            Err(e) => {
                if let Some(d) = &mut self.dialog {
                    d.error = Some(e.to_string());
                    d.cli = create::cli_status(&self.project.cli_home);
                }
            }
        }
        cx.notify();
    }

    /// The dialog's "Build the CLI".
    pub fn create_build_cli(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.dialog {
            d.error = d.start_build(&self.project.cli_home).err().map(|e| format!("Could not start cargo: {e}"));
        }
        cx.notify();
    }

    pub fn create_cancel_build(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = &self.dialog {
            d.cancel_build();
        }
        cx.notify();
    }

    /// The id of the effect the agent is asked to write, until its file is listed or its turn ended without it.
    pub fn creating(&self) -> Option<String> {
        self.creation.as_ref().map(|c| c.id().to_string())
    }

    /// The selection is an effect whose file is an empty placeholder.
    pub fn selection_is_draft(&self) -> bool {
        matches!(&self.selection, Some(Selection::Effect(id)) if self.is_draft(id))
    }

    /// Whether the effect's file is an empty placeholder (listed, not yet written by the agent).
    pub fn is_draft(&self, id: &str) -> bool {
        self.entries.iter().any(|e| e.id == id && e.draft)
    }

    /// Whether "Create" may be pressed: a valid request, a usable CLI, nothing running, nothing in the way.
    pub fn can_create(&self) -> bool {
        self.dialog.as_ref().is_some_and(|d| d.problem(&self.tree, self.project.kind, &self.tree_cache, self.fx_rev).is_none() && d.cli.is_ready() && !d.building()) && self.creation.is_none() && !self.sessions.busy() && self.editor.tree_blocked().is_none()
    }

    /// Start a creation: the checks, the empty placeholder file, then the turn to the new effect's chat; the draft is
    /// selected.
    fn create_effect(&mut self, req: NewEffect) -> Result<(), create::StartError> {
        let c = Creation::start(&mut self.editor, &self.project, &mut self.sessions, req)?;
        self.chat_hint = c.warning().map(str::to_string);
        self.sources_changed();
        self.rescan();
        self.selection = Some(Selection::Effect(c.id().to_string()));
        self.sessions.open(c.id());
        if self.folds.reveal(c.id()) {
            self.save_folds();
        }
        self.reveal_gen += 1;
        // the editors are read-only from the moment the turn starts, not from the next tick
        turn::sync_lock(&mut self.editor, true);
        self.creation = Some(c);
        Ok(())
    }

    /// The file of the draft `id`, relative to the project root: what the agent is to write.
    pub fn draft_rel(&self, id: &str) -> String {
        self.entries.iter().find(|e| e.id == id).map_or_else(|| self.project.fx_rel().join(format!("{id}.rs")), |e| e.path.strip_prefix(&self.project.root).unwrap_or(&e.path).to_path_buf()).display().to_string()
    }

    /// The agent's turn has written the file: the list is read again, and the creation is over. A turn that ended with
    /// the file still empty leaves the draft listed, with its chat, and says so.
    fn creation_tick(&mut self) -> bool {
        let Some(c) = &self.creation else { return false };
        let id = c.id().to_string();
        // while the agent works the watcher reports its writes (`on_disk`); the tree is read here once the turn ended
        if !self.sessions.turn_active(&id) {
            self.rescan();
        }
        let creation = self.creation.as_ref().expect("checked above");
        match creation.step(&self.entries, self.sessions.turn_active(&id)) {
            Step::Waiting => false,
            Step::Written => {
                self.sources_changed();
                self.creation = None;
                self.last_creation = Some(format!("created {id}"));
                true
            }
            Step::Missing => {
                let notice = creation.missing_notice();
                self.creation = None;
                self.last_creation = Some(notice.clone());
                self.notice = Some(notice);
                true
            }
        }
    }

    /// Answer the `studio_state` calls that waited for the helpers' map: for the selection that asked, when the map is
    /// current; with an error when the selection moved on or the map could not be read.
    fn release_snapshot_waiters(&mut self) {
        if self.snapshot_waiters.is_empty() {
            return;
        }
        let state = self.helpers.state(self.fx_rev);
        let shown = self.chat_key();
        for (asked, reply) in std::mem::take(&mut self.snapshot_waiters) {
            let answer = match helpers::release(state, asked.as_deref(), shown.as_deref()) {
                None => {
                    self.snapshot_waiters.push((asked, reply));
                    continue;
                }
                Some(Release::Answer) => Reply::Snapshot(Box::new(self.tool_snapshot())),
                Some(Release::SelectionChanged) => Reply::Failed("The author selected something else while the helpers were being read: call studio_state again for what is selected now.".to_string()),
                Some(Release::MapFailed) => Reply::Failed(HELPERS_UNREADABLE.to_string()),
            };
            let _ = reply.send(answer);
        }
    }

    /// The selected effect was a draft and now has content (the agent wrote it, or the author did): it opens.
    fn open_filled_draft(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(Selection::Effect(id)) = &self.selection else { return false };
        if self.state.id.as_deref() == Some(id) || !self.entries.iter().any(|e| e.id == *id && !e.draft) {
            return false;
        }
        let id = id.clone();
        self.open_now(&id, cx);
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
        let shown = self.chat_key();
        if let Some(mut r) = host_bridge::refuse(effect.as_deref(), shown.as_deref(), &call, |key| self.path_of_key(key)) {
            if let Reply::Snapshot(s) = &mut r {
                s.index_failure = self.index_failure();
            }
            let _ = reply.send(r);
            return;
        }
        // the open effect's state answers only for the selection that is that effect
        let view = tool_view(self.selection.as_ref(), self.selection_is_draft(), self.editor.id(), self.state.id.as_deref());
        if view != ToolView::Open && matches!(call, Call::Set(_) | Call::Capture { .. } | Call::Seek(_) | Call::Play(_)) {
            let _ = reply.send(Reply::Failed("The selected effect is not the one open in the preview, so Studio's tools cannot act on it. Your file edits still work; the author opens the effect from the effects list.".to_string()));
            return;
        }
        let answer = match call {
            Call::RetryIndex { cancel } => {
                // the CLI takes a moment: not on the UI thread
                let job = self.editor.history().index_job();
                // the pixelfx repository's index also rewrites README and catalog: its runs stay at turn end and revert
                let game = self.project.kind == crate::project::Kind::Game;
                std::thread::spawn(move || {
                    let r = if !game {
                        Reply::Done
                    } else if cancel.is_cancelled() {
                        Reply::Failed("Cancelled.".into())
                    } else {
                        match job.run() {
                            crate::history::Indexed::Failed(why) => Reply::Failed(why),
                            _ => Reply::Done,
                        }
                    };
                    let _ = reply.send(r);
                });
                return;
            }
            Call::CheckCrate { cancel } => {
                let project = self.project.clone();
                std::thread::spawn(move || {
                    let r = if cancel.is_cancelled() { Reply::Failed("Cancelled.".into()) } else { Reply::Built(Box::new(host_bridge::check_crate_build(&project, &cancel))) };
                    let _ = reply.send(r);
                });
                return;
            }
            // a helper's users come from the background map: the answer waits for the map of this revision
            Call::Snapshot if matches!(self.selection, Some(Selection::Helper(_))) && !self.helpers.is_current(self.fx_rev) => {
                self.snapshot_waiters.push((shown, reply));
                self.release_snapshot_waiters();
                return;
            }
            Call::Snapshot => Reply::Snapshot(Box::new(self.tool_snapshot())),
            Call::CheckEffect { id, cancel } => {
                let Some(entry) = self.entries.iter().find(|e| e.id == id).cloned() else {
                    let _ = reply.send(Reply::Failed(format!("There is no effect `{id}`.")));
                    return;
                };
                // a build takes seconds: not on the UI thread
                let project = self.project.clone();
                std::thread::spawn(move || {
                    let r = if cancel.is_cancelled() { Reply::Failed("Cancelled.".into()) } else { Reply::Built(Box::new(host_bridge::check_build(&project, &entry))) };
                    let _ = reply.send(r);
                });
                return;
            }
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
                self.rescan();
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
            self.rescan();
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
        self.sessions.chat(&self.chat_key()?)
    }

    /// The session key of what the author looks at: the effect's id, `<folder>/_lib` for a helper, the new id of a
    /// pending effect. The chat panel, the agent's tools and the turn lock follow it.
    pub fn chat_key(&self) -> Option<String> {
        self.selection.as_ref().map(|s| s.key(&self.project.fx_dir))
    }

    /// The file of the session `key`, relative to the project root (what the agent is told it belongs to).
    fn path_of_key(&self, key: &str) -> Option<String> {
        if let Some(lib) = self.lib_of_key(key) {
            return Some(lib.strip_prefix(&self.project.root).unwrap_or(&lib).display().to_string());
        }
        let e = self.entries.iter().find(|e| e.id == key)?;
        Some(e.path.strip_prefix(&self.project.root).unwrap_or(&e.path).display().to_string())
    }

    /// What `studio_state` and the handlers read: the open effect, or the helper or draft selected instead.
    fn tool_snapshot(&self) -> Snapshot {
        let mut snap = self.tool_snapshot_of_selection();
        snap.index_failure = self.index_failure();
        snap
    }

    /// A game's `index.rs` the last turn or revert could not regenerate: no check of the agent's may pass.
    fn index_failure(&self) -> Option<String> {
        (self.project.kind == crate::project::Kind::Game).then(|| self.editor.history().index_failure()).flatten()
    }

    fn tool_snapshot_of_selection(&self) -> Snapshot {
        let view = tool_view(self.selection.as_ref(), self.selection_is_draft(), self.editor.id(), self.state.id.as_deref());
        match (&self.selection, view) {
            (Some(Selection::Helper(lib)), _) => Snapshot { helper: Some(self.helper_view(lib)), ..Snapshot::default() },
            (Some(Selection::Effect(id)), ToolView::Draft) => Snapshot { waiting: Some(Waiting { id: id.clone(), path: self.draft_rel(id) }), ..Snapshot::default() },
            (Some(Selection::Effect(id)), ToolView::Unavailable) => {
                let path = self.rel_path(id);
                Snapshot { effect: Some(crate::host_tools::EffectInfo { id: id.clone(), path: path.clone() }), elsewhere: Some(Elsewhere::new(id, &path, self.state.id.as_deref())), ..Snapshot::default() }
            }
            (None, _) => Snapshot::default(),
            _ => host_bridge::snapshot(&self.editor, &self.state, &self.project.root),
        }
    }

    /// The file of an effect, relative to the repository (what the agent is told).
    fn rel_path(&self, key: &str) -> String {
        self.path_of_key(key).unwrap_or_default()
    }

    /// What the chats did since the last tick: the turns that began or ended (snapshots, the index, unseen results),
    /// the processes of effects that are not open let go, and the editors locked while the open effect's turn runs.
    /// Read the effects directory again: the tree and its effects.
    pub fn rescan(&mut self) {
        let now = tree(&self.project.fx_dir);
        if now != self.tree {
            self.sources_changed();
            self.entries = now.effects().into_iter().cloned().collect();
            self.tree = now;
            let chain = self.editor.id().and_then(|id| self.entries.iter().find(|e| e.id == id)).map(|e| e.lib_paths.clone());
            if let Some(chain) = chain {
                self.libs_changed |= self.editor.sync_libs(&chain);
            }
            // a selected effect or `_lib.rs` that is gone does not stay selected
            let kept = selection_after_rescan(self.selection.clone(), |id| self.entries.iter().any(|e| e.id == id), |p| self.tree.libs().iter().any(|(_, l)| *l == p), self.editor.id());
            if kept != self.selection {
                if let Some(sel) = &kept {
                    let key = sel.key(&self.project.fx_dir);
                    self.sessions.open(&key);
                }
                self.reveal_gen += 1;
            }
            self.selection = kept;
        }
    }

    /// The effect sources changed (Studio wrote them, or the watcher saw it): the helpers' map is read again.
    fn sources_changed(&mut self) {
        self.fx_rev += 1;
    }

    fn sync_sessions(&mut self) {
        let open = self.chat_key();
        let report = self.sessions.sync(open.as_deref(), self.editor.history_mut());
        if let Some(w) = report.warnings.into_iter().next() {
            self.chat_hint = Some(w);
        }
        if let Some(why) = report.index_failures.into_iter().next() {
            self.notice = Some(why);
        }
        turn::sync_lock(&mut self.editor, open.as_deref().is_some_and(|id| self.sessions.turn_active(id)));
        if let Some(p) = self.sessions.take_problem() {
            self.notice = Some(p);
        }
    }

    /// The panel's "Retry" / "Reconnect": the open effect's `omp` starts again, and its stored session is resumed.
    pub fn chat_connect(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.chat_key() {
            let path = self.rel_path(&id);
            self.sessions.connect(&id, &path);
        }
        cx.notify();
    }

    /// Sends the author's message in the open effect's chat. False (and a hint under the input, the text kept) when it
    /// cannot go now.
    pub fn chat_send(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let text = text.trim();
        let Some(id) = self.chat_key() else {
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
        // what the agent is told must match the files: the helpers' map is read in the background
        if matches!(self.selection, Some(Selection::Helper(_))) && !self.helpers.is_current(self.fx_rev) {
            self.chat_hint = Some(if self.helpers.state(self.fx_rev) == MapState::Failed { HELPERS_UNREADABLE } else { "The helpers are being read again: try again in a moment." }.to_string());
            cx.notify();
            return false;
        }
        let context = self.tool_snapshot().context_header();
        let frame = self.state.playback.frame() + 1;
        let effect_shown = self.selection.as_ref().is_some_and(|s| s.is_previewed(s.id().is_some_and(|id| self.is_draft(id)), self.state.id.as_deref()));
        let image = if self.attach_frame && effect_shown { self.shown_png().map(|p| png_attachment(&p, frame)) } else { None };
        let label: String = format!("Agent: {}", text.lines().next().unwrap_or_default().chars().take(60).collect::<String>());
        let no_frame = self.attach_frame && effect_shown && image.is_none();
        let path = self.rel_path(&id);
        match self.sessions.send(&id, &path, text, Some(context), image, self.editor.history_mut(), &label, None) {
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
        if let Some(key) = self.chat_key() {
            self.sessions.abort(&key);
        }
        cx.notify();
    }

    /// The panel's "New session": the open effect's chat starts over (the other effects' chats are not touched).
    pub fn chat_new_session(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.chat_key() {
            self.chat_hint = self.sessions.new_session(&id).err();
        }
        cx.notify();
    }

    pub fn chat_set_model(&mut self, provider: &str, id: &str, cx: &mut Context<Self>) {
        if let Some(effect) = &self.chat_key() {
            self.sessions.set_model(effect, provider, id);
        }
        cx.notify();
    }

    /// The history entry of the open effect's last agent turn that changed files, while nothing has replaced it.
    pub fn last_turn(&self) -> Option<u32> {
        self.sessions.last_turn(&self.chat_key()?)
    }

    /// "Revert this turn": the files the open effect's last turn changed go back as they were before it.
    pub fn revert_turn(&mut self, force: bool, cx: &mut Context<Self>) {
        let (Some(id), Some(n)) = (self.chat_key(), self.last_turn()) else { return };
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
        if let Err(e) = self.folds.save(&self.project.root) {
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

    /// Back to the effect's default seed.
    pub fn default_seed(&mut self, cx: &mut Context<Self>) {
        let r = self.state.clear_seed();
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

/// What a palette row does when confirmed.
enum PaletteRow {
    NewEffect,
    OpenProject,
    Recent(PathBuf),
    Effect(String),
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
    /// The "New folder" dialog's view, while `Studio::folder_dialog` is set.
    folder: Option<Entity<FolderView>>,
}

impl Workspace {
    fn new(studio: &Entity<Studio>, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Workspace {
        let (dock, _skin) = DockSkin::dock_area("pixelfx-studio", Some(LAYOUT_VERSION), window, cx);
        register_panels(studio, cx);
        let layout_path = layout_file::path(&root);
        let restored = layout_file::load::<DockAreaState>(&layout_path).filter(|s| s.version == Some(LAYOUT_VERSION));
        let loaded = restored.clone().is_some_and(|state| dock.update(cx, |d, cx| d.load(state, window, cx)).is_ok());
        if !loaded {
            default_layout(&dock, studio, window, cx);
        }
        let this = Workspace { dock, studio: studio.clone(), palette: None, focus: cx.focus_handle(), layout_path, saved: if loaded { restored } else { None }, title: String::new(), create: None, folder: None };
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
        let s = self.studio.read(cx);
        let ranked = rank(&s.entries, &p.query, PALETTE_ROWS);
        // the commands come first, each shown for an empty query and for what matches its label
        let mut rows: Vec<(PaletteRow, String)> = Vec::new();
        let mut command = |row: PaletteRow, label: String| {
            if id_matches(&label, &p.query) {
                rows.push((row, label));
            }
        };
        command(PaletteRow::NewEffect, NEW_EFFECT.to_string());
        command(PaletteRow::OpenProject, OPEN_PROJECT.to_string());
        for r in s.recents.iter().filter(|r| r.path != s.project.root) {
            command(PaletteRow::Recent(r.path.clone()), format!("Open project: {} ({})", r.name, r.path.display()));
        }
        let open = s.selection.as_ref().and_then(|sel| sel.id()).map(str::to_string);
        let commands = rows.len();
        rows.extend(ranked.iter().map(|e| (PaletteRow::Effect(e.id.clone()), e.id.clone())));
        let items: Vec<CommandItem> = rows.iter().enumerate().map(|(i, (_, label))| {
            let item = CommandItem::new().label(label.clone());
            if i >= commands { item.checked(open.as_deref() == Some(label.as_str())) } else { item }
        }).collect();
        let ids: Vec<PaletteRow> = rows.into_iter().map(|(r, _)| r).collect();
        let this = cx.entity();
        let (this_q, this_c, this_x) = (this.clone(), this.clone(), this);
        let studio = self.studio.clone();
        let list = Command::new(&p.list)
            .filterable(false)
            .placeholder("Open an effect, or type `new`, `project`")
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
                    Some(PaletteRow::Effect(id)) => studio.update(cx, |s, cx| s.open(id, cx)),
                    Some(PaletteRow::NewEffect) => studio.update(cx, |s, cx| s.open_create_dialog(cx)),
                    Some(PaletteRow::OpenProject) => studio.update(cx, |s, cx| s.pick_project(cx)),
                    Some(PaletteRow::Recent(path)) => studio.update(cx, |s, cx| s.switch_project(path.clone(), cx)),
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
        let (id, shown, dirty, leave, project) = {
            let s = self.studio.read(cx);
            (s.editor.id().map(str::to_string), s.chat_key(), s.editor.dirty(), s.leave.clone(), s.project.name.clone())
        };
        let title = match &shown {
            Some(id) => format!("pixelfx Studio: {project}: {id}{}", if dirty { " *" } else { "" }),
            None => format!("pixelfx Studio: {project}"),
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
        let folder_open = self.studio.read(cx).folder_dialog.is_some();
        if folder_open && self.folder.is_none() {
            self.folder = Some(FolderView::new(&self.studio, window, cx));
        } else if !folder_open {
            self.folder = None;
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
            .children(self.folder.clone())
    }
}

impl Workspace {
    /// The Save / Discard / Cancel prompt over the window, for the action held back by unsaved edits.
    fn leave_prompt(&self, leave: &Leave, id: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let what = match leave {
            Leave::Open(to) => format!("Open {to}"),
            Leave::Close => "Close Studio".to_string(),
            Leave::Project(dir) => format!("Open project {}", dir.display()),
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
    register_panel(cx, OutputPanel::NAME, move |_, window, cx| panel_handle(OutputPanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, ControlsPanel::NAME, move |_, window, cx| panel_handle(ControlsPanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, SourcePanel::NAME, move |_, window, cx| panel_handle(SourcePanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, HistoryPanel::NAME, move |_, window, cx| panel_handle(HistoryPanel::new(&s, window, cx)));
    let s = studio.clone();
    register_panel(cx, ChatPanel::NAME, move |_, window, cx| panel_handle(ChatPanel::new(&s, window, cx)));
}

/// Left: effects; centre: preview; right: the Effect panel (summary, clip, controls) over the chat with the agent; bottom:
/// source, build output, history.
fn default_layout(dock: &Entity<DockArea>, studio: &Entity<Studio>, window: &mut Window, cx: &mut Context<Workspace>) {
    let effects = panel_handle(EffectsPanel::new(studio, window, cx));
    let preview = panel_handle(PreviewPanel::new(studio, window, cx));
    let effect = panel_handle(ControlsPanel::new(studio, window, cx));
    let source = panel_handle(SourcePanel::new(studio, window, cx));
    let output = panel_handle(OutputPanel::new(studio, window, cx));
    let history = panel_handle(HistoryPanel::new(studio, window, cx));
    let chat = panel_handle(ChatPanel::new(studio, window, cx));
    dock.update(cx, |d, cx| {
        d.set_center(DockLayout::h_split().child(DockLayout::tabs().panel_view(preview, cx), None), window, cx);
        d.set_dock(DockPlacement::Left, DockLayout::tabs().panel_view(effects, cx), window, cx);
        let editors = DockLayout::tabs().panel_view(effect, cx);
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
fn omp_launch(project: &Project, spec: &Spec) -> Launch {
    let repo = project.root.as_path();
    let this_chat = if Path::new(spec.path).file_name().is_some_and(|n| n == "_lib.rs") {
        format!("This chat belongs to the helper file `{}`. Work on its helpers; Studio's tools act on it only while the author has it selected: `studio_state` lists its helpers and their users, and `studio_check` builds every effect that uses them.", spec.path)
    } else if !project.root.join(spec.path).exists() {
        format!("This chat belongs to the effect `{}`, whose file `{}` is not written yet: write it as the author's first message asks. Studio's tools act on it only while the author has it open.", spec.effect, spec.path)
    } else {
        format!("This chat belongs to the effect `{}` ({}). Work on that effect; Studio's tools act on it only while the author has it open.", spec.effect, spec.path)
    };
    let prompt = format!("{}\n\n## This chat\n\n{}\n", agent_prompt(project), this_chat);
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
fn session_env(project: &Project, bridge: Bridge) -> Env {
    let project = project.clone();
    Env {
        launch: Box::new(move |spec| omp_launch(&project, spec)),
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

/// The window every start opens: the workspace's, and the launcher's.
fn window_options(cx: &mut App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1500.), px(940.)), cx))),
        titlebar: Some(TitlebarOptions { title: Some("pixelfx Studio".into()), ..TitlebarOptions::default() }),
        ..WindowOptions::default()
    }
}

/// `pixelfx-studio [project folder] [effect id]`; the folder defaults to `PIXELFX_ROOT`, then the working directory.
pub fn run() {
    let (mut folder, mut effect) = (None, None);
    for arg in std::env::args().skip(1) {
        if folder.is_none() && Path::new(&arg).is_dir() {
            folder = Some(PathBuf::from(arg));
        } else if effect.is_none() {
            effect = Some(arg);
        }
    }
    let asked = folder.is_some() || std::env::var_os("PIXELFX_ROOT").is_some();
    let start = folder.or_else(|| std::env::var_os("PIXELFX_ROOT").map(PathBuf::from)).or_else(|| std::env::current_dir().ok());
    let opened = match &start {
        Some(dir) => Project::open(dir),
        None => Err(crate::project::Problem::NotAProject(PathBuf::new())),
    };
    let project = match opened {
        Ok(project) => project,
        Err(problem) => {
            if std::env::var_os("PIXELFX_STUDIO_SCRIPT").is_some() || std::env::var_os("PIXELFX_STUDIO_DUMP").is_some() {
                eprintln!("pixelfx-studio: {problem}");
                std::process::exit(1);
            }
            let message = asked.then(|| problem.to_string());
            gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
                gpui_kit::init(cx);
                Theme::change(ThemeMode::Dark, None, cx);
                let options = window_options(cx);
                let message = message.clone();
                gpui_kit::open_window(options, cx, move |_, cx| cx.new(|_| Launcher::new(message, projects::load(&projects::file())))).detach_and_log_err(cx);
                cx.on_window_closed(|cx, _| {
                    if cx.windows().is_empty() {
                        cx.quit();
                    }
                })
                .detach();
                cx.activate(true);
            });
            return;
        }
    };
    let mut recents = projects::load(&projects::file());
    projects::touch(&mut recents, &project.root, &project.name, store::now());
    if let Err(e) = projects::save(&projects::file(), &recents) {
        eprintln!("pixelfx-studio: could not save the recent projects: {e}");
    }
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        let studio = cx.new(|cx| Studio::new(project.clone(), cx));
        // the snapshots belong to this run: delete them when it ends
        let quitting = studio.clone();
        cx.on_app_quit(move |cx| {
            quitting.update(cx, |s, _| s.end_session());
            async {}
        })
        .detach();
        // `pixelfx-studio explosions/big-explosion` opens that effect
        if let Some(id) = effect.clone() {
            studio.update(cx, |s, cx| s.open(&id, cx));
        }
        let options = window_options(cx);
        gpui_kit::open_window(options, cx, move |window, cx| {
            let guard = studio.clone();
            window.on_window_should_close(cx, move |_, cx| guard.update(cx, |s, cx| s.request_close(cx)));
            cx.new(|cx| Workspace::new(&studio, project.root.clone(), window, cx))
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
