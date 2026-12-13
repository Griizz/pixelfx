//! The application: the `Studio` model (everything the panels share), the window's root view with its dock, and the
//! entry point.

use super::effects::EffectsPanel;
use super::history::HistoryPanel;
use super::info::{InfoPanel, OutputPanel};
use super::meta::MetaPanel;
use super::fx_controls::ControlsPanel;
use super::preview::PreviewPanel;
use super::source::SourcePanel;
use crate::catalog::rank;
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
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The version of the saved layout; a file with another one is ignored.
const LAYOUT_VERSION: usize = 3;
const TICK: Duration = Duration::from_millis(8);
/// Decoded pictures kept; the playing clip's frames fit, a long clip does not and decodes again.
const IMAGE_CACHE: usize = 96;
const PALETTE_ROWS: usize = 12;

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
        while let Some(u) = self.session.try_recv() {
            changed = true;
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
        while let Some(batch) = self.watcher.as_ref().and_then(Watcher::try_recv) {
            self.on_disk(&batch, cx);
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
        let idle = self.state.ready.is_some() && self.state.banner.is_none() && !self.editor.building();
        let may_open = matches!(self.script.front().map(|l| parse(l)), Some(Err(_) | Ok(Some(Cmd::Open(_) | Cmd::Sleep(_) | Cmd::Status | Cmd::Quit))));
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
            Cmd::Status => {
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

    /// The app is quitting: the snapshots go with the session.
    pub fn end_session(&mut self) {
        self.editor.end_session();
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
        let this = Workspace { dock, studio: studio.clone(), palette: None, focus: cx.focus_handle(), layout_path, saved: if loaded { restored } else { None }, title: String::new() };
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
        let ids: Vec<String> = ranked.iter().map(|e| e.id.clone()).collect();
        let open = self.studio.read(cx).state.id.clone();
        let items = ranked.iter().map(|e| CommandItem::new().label(e.id.clone()).checked(open.as_deref() == Some(e.id.as_str())));
        let this = cx.entity();
        let (this_q, this_c, this_x) = (this.clone(), this.clone(), this);
        let studio = self.studio.clone();
        let list = Command::new(&p.list)
            .filterable(false)
            .placeholder("Open an effect")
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
                if let Some(id) = ids.get(ix.row) {
                    studio.update(cx, |s, cx| s.open(id, cx));
                }
                this_c.update(cx, |w, cx| w.toggle_palette(window, cx));
            })
            .on_cancel(move |window, cx| this_x.update(cx, |w, cx| w.toggle_palette(window, cx)));
        Some(div().absolute().top_0().left_0().size_full().flex().justify_center().pt(px(80.)).child(div().w(px(560.)).h(px(420.)).child(list)))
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
        div().absolute().top_0().left_0().size_full().flex().justify_center().items_center().bg(gpui_kit::black().opacity(0.5)).child(card)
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
}

/// Left: effects; centre: preview; right: the effect's facts and its editors; bottom: source, build output, history.
fn default_layout(dock: &Entity<DockArea>, studio: &Entity<Studio>, window: &mut Window, cx: &mut Context<Workspace>) {
    let effects = panel_handle(EffectsPanel::new(studio, window, cx));
    let preview = panel_handle(PreviewPanel::new(studio, window, cx));
    let info = panel_handle(InfoPanel::new(studio, cx));
    let controls = panel_handle(ControlsPanel::new(studio, window, cx));
    let meta = panel_handle(MetaPanel::new(studio, window, cx));
    let source = panel_handle(SourcePanel::new(studio, window, cx));
    let output = panel_handle(OutputPanel::new(studio, window, cx));
    let history = panel_handle(HistoryPanel::new(studio, window, cx));
    dock.update(cx, |d, cx| {
        d.set_center(DockLayout::h_split().child(DockLayout::tabs().panel_view(preview, cx), None), window, cx);
        d.set_dock(DockPlacement::Left, DockLayout::tabs().panel_view(effects, cx), window, cx);
        d.set_dock(DockPlacement::Right, DockLayout::tabs().panel_view(info, cx).panel_view(controls, cx).panel_view(meta, cx).active_index(1), window, cx);
        d.set_dock(DockPlacement::Bottom, DockLayout::tabs().panel_view(source, cx).panel_view(output, cx).panel_view(history, cx), window, cx);
        d.set_dock_size(DockPlacement::Left, px(260.), window, cx);
        d.set_dock_size(DockPlacement::Right, px(380.), window, cx);
        d.set_dock_size(DockPlacement::Bottom, px(320.), window, cx);
    });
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
