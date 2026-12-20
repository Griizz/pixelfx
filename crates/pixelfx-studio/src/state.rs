//! The preview's state, independent of any window: which effect is open, its clip and planes, the view settings and
//! the banner. The front end feeds it [`Update`]s and asks it which render to request; it draws what the state says.

use crate::fitbox::{self, Edge};
use crate::playback::{outward_order, Playback};
use crate::protocol::{Done, Plane, PlaneFrame, Ready, RenderRequest, RunnerError};
use crate::session::{BuildError, Update};
use crate::supervisor::SupEvent;
use crate::view::{backdrops, planes_for};
use pixelfx::core::math::Rect;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What the author has selected in the effects list: an effect (a draft included) or a folder's `_lib.rs`. A chat session belongs to the selection's [`key`](Selection::key).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selection {
    Effect(String),
    /// A `_lib.rs` file.
    Helper(PathBuf),
}

impl Selection {
    /// The session key: the effect's id, a helper's `<folder>/_lib` (`_lib` at the top).
    pub fn key(&self, fx_dir: &Path) -> String {
        match self {
            Selection::Effect(id) => id.clone(),
            Selection::Helper(p) => {
                let rel = p.strip_prefix(fx_dir).unwrap_or(p).with_extension("");
                rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
            }
        }
    }

    /// The effect's id.
    pub fn id(&self) -> Option<&str> {
        match self {
            Selection::Effect(id) => Some(id),
            Selection::Helper(_) => None,
        }
    }

    /// The preview shows this selection's own picture: a written effect that is the one the preview has open. A draft
    /// or a helper has none (the picture on screen is the previous effect's).
    pub fn is_previewed(&self, draft: bool, active: Option<&str>) -> bool {
        matches!(self, Selection::Effect(id) if !draft && active == Some(id.as_str()))
    }
}

/// What the agent's tools may say about the selection, from what the preview and the editor have open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolView {
    /// The selected effect is the open one: its state is the answer.
    Open,
    /// A `_lib.rs` is selected.
    Helper,
    /// The selected effect is a placeholder the agent has not written yet.
    Draft,
    /// The selection is an effect that is not the open one, or nothing is selected: nothing of the open effect is its.
    Unavailable,
}

/// Which view the tools answer with: the open effect's state belongs to the selection only when it is that effect.
pub fn tool_view(selection: Option<&Selection>, draft: bool, editor_id: Option<&str>, preview_id: Option<&str>) -> ToolView {
    match selection {
        None => ToolView::Unavailable,
        Some(Selection::Helper(_)) => ToolView::Helper,
        Some(Selection::Effect(_)) if draft => ToolView::Draft,
        Some(Selection::Effect(id)) => {
            if preview_id == Some(id.as_str()) && editor_id.is_none_or(|e| e == id) {
                ToolView::Open
            } else {
                ToolView::Unavailable
            }
        }
    }
}

/// The selection once the list was read again: one whose effect or `_lib.rs` is gone moves to the open effect when
/// that is still listed, else it is cleared (the chat, the tools and the turn lock must not stay with a file that is
/// not there).
pub fn selection_after_rescan(selection: Option<Selection>, effect_listed: impl Fn(&str) -> bool, lib_listed: impl Fn(&Path) -> bool, open: Option<&str>) -> Option<Selection> {
    let gone = match &selection {
        Some(Selection::Effect(id)) => !effect_listed(id),
        Some(Selection::Helper(p)) => !lib_listed(p),
        None => false,
    };
    if gone {
        open.filter(|id| effect_listed(id)).map(|id| Selection::Effect(id.to_string()))
    } else {
        selection
    }
}

/// Whether `changes` touch the effects tree: any file or folder under `fx_dir` may change what a helper defines or
/// who uses it, so the helpers' map is stale.
pub fn sources_touched(fx_dir: &Path, changes: &[crate::watch::Change]) -> bool {
    changes.iter().any(|c| c.path.starts_with(fx_dir))
}

/// Whether a write left effect sources different (or possibly different) from what the helpers' map was read from.
pub fn commit_touched_sources(c: &crate::editor::Commit) -> bool {
    use crate::editor::Commit;
    matches!(c, Commit::Written { .. } | Commit::Stale | Commit::Failed(_))
}

/// Whether a changed file of the effects tree changes the tree: `before` is the draft state the list has of an effect
/// file (`None`: not listed), `is_helper` that it is a known `_lib.rs`, `now` its draft state on disk (`None`: gone).
/// A file that came, went or turned into (or out of) a draft does; a changed helper only changes who uses what.
pub fn tree_changed(before: Option<bool>, is_helper: bool, now: Option<bool>) -> bool {
    if is_helper {
        now.is_none()
    } else {
        before != now
    }
}

/// What stands in the way of the preview, shown above it.
#[derive(Clone, Debug, PartialEq)]
pub enum Banner {
    Building(String),
    /// The preview crate did not compile (or the runner did not start).
    BuildFailed { errors: Vec<BuildError> },
    /// The effect panicked; the runner is alive.
    Panic { message: String, location: Option<String> },
    TimedOut,
    /// The runner exited by itself (stack overflow, abort, out of memory).
    Crashed(String),
}

impl Banner {
    /// A failure, as against something in progress.
    pub fn is_error(&self) -> bool {
        !matches!(self, Banner::Building(_))
    }

    pub fn text(&self) -> String {
        match self {
            Banner::Building(id) => format!("Building {id}..."),
            Banner::BuildFailed { errors } => match errors.first() {
                None => "The build failed.".into(),
                Some(e) if e.line > 0 => format!("Build error at line {}:{}: {}", e.line, e.column, e.message),
                Some(e) => format!("Build error: {}", e.message),
            },
            Banner::Panic { message, location } => match location {
                Some(l) => format!("The effect panicked at {l}: {message}"),
                None => format!("The effect panicked: {message}"),
            },
            Banner::TimedOut => format!("The effect did not finish in {} s; the runner was stopped.", crate::session::RENDER_TIMEOUT.as_secs()),
            Banner::Crashed(status) => format!("The runner stopped: {status}"),
        }
    }
}

/// The planes of one render, by frame and plane.
#[derive(Default)]
struct Store {
    id: u32,
    /// The margin around the canvas in these planes.
    margin: usize,
    planes: HashMap<(u32, Plane), Arc<PlaneFrame>>,
}

/// A plane to draw, with the render it came from.
pub struct Shown {
    pub plane: Arc<PlaneFrame>,
    /// The margin around the canvas in this plane.
    pub margin: usize,
    /// Comes from the render before the current one, which has not delivered this frame yet.
    pub previous: bool,
}

/// What the last finished render said about the canvas (`Done`), with the margin it was rendered with.
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasInfo {
    /// The reach before the fit; `None` for an effect with a fixed canvas.
    pub reach: Option<[f64; 4]>,
    /// The fit the effect is built with.
    pub fit: Option<[f64; 2]>,
    /// The effect's origin in the canvas, margin not included.
    pub origin: [f64; 2],
    /// Everything the frames drew, in picture pixels of the render's own margin.
    pub drawn: Option<[u32; 4]>,
    pub margin: usize,
}

/// The fit box over the picture shown, in its picture pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct FitView {
    /// The box of the fit being edited (pending or the file's).
    pub rect: Rect,
    /// The box of the fit the effect is built with.
    pub built: Rect,
    pub fit: [f64; 2],
    pub built_fit: [f64; 2],
    /// The fit differs from the one the effect is built with.
    pub changed: bool,
    /// The editor can rewrite the fit, so the edges can be dragged.
    pub editable: bool,
    pub reach: [f64; 4],
    /// The effect's origin in the picture.
    pub origin: [f64; 2],
    /// How far the drawing passes the box: left, top, right, bottom.
    pub overflow: [u32; 4],
}

impl FitView {
    /// The edges that can be dragged.
    pub fn handles(&self) -> Vec<Edge> {
        if !self.editable {
            return Vec::new();
        }
        Edge::ALL.into_iter().filter(|&e| fitbox::draggable(self.reach, e)).collect()
    }

    /// `fit 1.20 x 1.00` and the box's size.
    pub fn readout(&self) -> String {
        format!("fit {:.2} x {:.2}   box {} x {} px", self.fit[0], self.fit[1], self.rect.w, self.rect.h)
    }

    /// Where the drawing passes the box, for this look: `None` when it stays inside.
    pub fn overflow_text(&self) -> Option<String> {
        let names = ["left", "top", "right", "bottom"];
        let parts: Vec<String> = self.overflow.iter().zip(names).filter(|(n, _)| **n > 0).map(|(n, name)| format!("{name} {n} px")).collect();
        (!parts.is_empty()).then(|| format!("drawn passes: {} (this look only)", parts.join(", ")))
    }
}

pub struct PreviewState {
    pub id: Option<String>,
    pub ready: Option<Ready>,
    /// The layers that held pixels in the last finished render, as `back`, `base`, `front`, `light`.
    pub layers: Vec<String>,
    pub playback: Playback,
    pub plane: Plane,
    pub backdrop: String,
    /// `None`: the largest zoom that fits.
    pub zoom: Option<u32>,
    pub seed: Option<u32>,
    /// Draw the effect's canvas over the picture and show what is drawn outside it. Kept across effects.
    pub fit_box: bool,
    /// The margin around the canvas of the last render asked for. It only grows while the box is on and the effect
    /// stays open, so the picture does not jump.
    pub margin: usize,
    /// The fit the box shows: the pending one, else the file's (the editor's); `None` when it cannot be edited.
    pub fit: Option<[f64; 2]>,
    /// What the last finished render said about the canvas.
    pub info: Option<CanvasInfo>,
    pub banner: Option<Banner>,
    pub build_ms: Option<f64>,
    pub render_ms: Option<f64>,
    /// The cargo and runner text of the last build, for the output panel.
    pub log: String,
    rendering: bool,
    /// The effect open is being built again (its file changed): its picture and playhead stay meanwhile.
    rebuilding: bool,
    render_id: u32,
    current: Store,
    previous: Option<Store>,
}

impl Default for PreviewState {
    fn default() -> Self {
        PreviewState {
            id: None,
            ready: None,
            layers: Vec::new(),
            playback: Playback::new(1, 1.0, true),
            plane: Plane::Composite,
            backdrop: "dark".into(),
            zoom: None,
            seed: None,
            fit_box: false,
            margin: 0,
            fit: None,
            info: None,
            banner: None,
            build_ms: None,
            render_ms: None,
            log: String::new(),
            rendering: false,
            rebuilding: false,
            render_id: 0,
            current: Store::default(),
            previous: None,
        }
    }
}

impl PreviewState {
    /// The effect being left: nothing of it stays, not even a layer view; its layers are not known yet. The render
    /// numbers go on counting: the window keeps its pictures by render number and frame, so a number used again
    /// would show the frames of the effect before. One number is skipped, so what the runner of the effect being
    /// left still says about its last render is not taken for a render of this one.
    pub fn open(&mut self, id: &str) {
        let keep = (Plane::Composite, self.backdrop.clone(), self.zoom, self.playback.speed, self.playback.playing, self.playback.repeat);
        let render_id = self.render_id + u32::from(self.id.is_some());
        *self = PreviewState { id: Some(id.to_string()), plane: keep.0, backdrop: keep.1, zoom: keep.2, fit_box: self.fit_box, render_id, ..PreviewState::default() };
        self.playback.speed = keep.3;
        self.playback.playing = keep.4;
        self.playback.repeat = keep.5;
        self.banner = Some(Banner::Building(id.to_string()));
    }

    pub fn is_rendering(&self) -> bool {
        self.rendering
    }

    /// The views this effect offers.
    pub fn planes(&self) -> Vec<Plane> {
        planes_for(&self.layers)
    }

    /// The plane at the playhead, from this render or else the one before it.
    pub fn shown(&self) -> Option<Shown> {
        let key = (self.playback.frame() as u32, self.plane);
        if let Some(p) = self.current.planes.get(&key) {
            return Some(Shown { plane: p.clone(), margin: self.current.margin, previous: false });
        }
        let old = self.previous.as_ref()?;
        old.planes.get(&key).map(|p| Shown { plane: p.clone(), margin: old.margin, previous: true })
    }

    /// The canvas size in pixels: that of the picture shown (it follows the options), else the default look's.
    pub fn canvas(&self) -> Option<[usize; 2]> {
        match self.shown() {
            Some(s) => Some([s.plane.w as usize, s.plane.h as usize]),
            None => self.ready.as_ref().map(|r| [r.size[0] as usize, r.size[1] as usize]),
        }
    }

    /// The render to ask for now, or `None` when no runner is up. Supersedes the one in flight.
    pub fn render_request(&mut self) -> Option<RenderRequest> {
        let sim = self.ready.as_ref()?.sim;
        self.render_id += 1;
        if !self.current.planes.is_empty() {
            self.previous = Some(std::mem::take(&mut self.current));
        }
        self.margin = self.wanted_margin();
        self.current = Store { id: self.render_id, margin: self.margin, planes: HashMap::new() };
        self.rendering = true;
        let frames = self.playback.frames();
        Some(RenderRequest {
            id: self.render_id,
            fps: None,
            seed: self.seed.map(f64::from),
            bg: self.backdrop.clone(),
            // a sim paints in order whatever this says, and sends what is listed
            order: if sim { Vec::new() } else { outward_order(self.playback.frame(), frames) },
            planes: vec![self.plane],
            margin: self.margin,
        })
    }

    /// Whether the effect has a canvas that follows its reach, so a fit box can be shown (known after its first render).
    pub fn box_available(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.reach.is_some() && i.fit.is_some())
    }

    /// The margin the next render wants: none without the box; with it, what the fit being edited needs, and never
    /// less than the render before had. An effect not known to have a reach is rendered plain until it is.
    fn wanted_margin(&self) -> usize {
        match (&self.info, self.fit_box) {
            (Some(CanvasInfo { reach: Some(reach), fit: Some(built), .. }), true) => self.margin.max(fitbox::needed_margin(*reach, *built, self.fit.unwrap_or(*built))),
            _ => 0,
        }
    }

    /// Turn the box on or off. Off renders without a margin again; on renders with one (the render that follows).
    pub fn set_fit_box(&mut self, on: bool) -> Option<RenderRequest> {
        if self.fit_box == on {
            return None;
        }
        self.fit_box = on;
        if !on {
            self.margin = 0;
        }
        (self.box_available() || !on).then(|| self.render_request()).flatten()
    }

    /// The fit the box shows changed (a drag, a reset, a save, a revert). A render when the picture needs more margin
    /// to show it.
    pub fn set_fit(&mut self, fit: Option<[f64; 2]>) -> Option<RenderRequest> {
        if self.fit == fit {
            return None;
        }
        self.fit = fit;
        self.grown().then(|| self.render_request()).flatten()
    }

    /// Whether the fit being edited needs more margin than the last render had.
    pub fn grown(&self) -> bool {
        self.box_available() && self.fit_box && self.wanted_margin() > self.margin
    }

    /// The box over the picture shown: `None` unless the box is on and the effect has a reach.
    pub fn fit_view(&self) -> Option<FitView> {
        let info = self.info.as_ref().filter(|_| self.fit_box)?;
        let (reach, built_fit) = (info.reach?, info.fit?);
        let margin = self.shown()?.margin;
        let fit = self.fit.unwrap_or(built_fit);
        let rect = fitbox::box_rect(reach, fit, info.origin, margin);
        let drawn = info.drawn.map(|[x, y, w, h]| {
            let shift = |v: u32| (i64::from(v) + margin as i64 - info.margin as i64).max(0) as u32;
            [shift(x), shift(y), w, h]
        });
        Some(FitView {
            rect,
            built: fitbox::box_rect(reach, built_fit, info.origin, margin),
            fit,
            built_fit,
            changed: fit != built_fit,
            editable: self.fit.is_some(),
            reach,
            origin: [margin as f64 + info.origin[0], margin as f64 + info.origin[1]],
            overflow: drawn.map_or([0; 4], |d| fitbox::overflow(d, rect)),
        })
    }

    pub fn set_plane(&mut self, p: Plane) -> Option<RenderRequest> {
        (self.plane != p).then(|| self.plane = p)?;
        self.render_request()
    }

    pub fn set_backdrop(&mut self, name: &str) -> Option<RenderRequest> {
        if self.backdrop == name || !backdrops().contains(&name) {
            return None;
        }
        self.backdrop = name.to_string();
        self.render_request()
    }

    pub fn set_seed(&mut self, seed: u32) -> Option<RenderRequest> {
        self.seed = Some(seed.clamp(1, 9999));
        self.render_request()
    }

    /// The effect's own seed again, not a rolled one.
    pub fn clear_seed(&mut self) -> Option<RenderRequest> {
        self.seed.take()?;
        self.render_request()
    }

    /// Take in one update. Returns a render to start, when the update calls for one.
    pub fn apply(&mut self, u: Update) -> Option<RenderRequest> {
        match u {
            Update::Building { id } => {
                if self.id.as_deref() == Some(id.as_str()) && (self.ready.is_some() || !self.current.planes.is_empty()) {
                    self.rebuilding = true;
                    self.rendering = false;
                    self.banner = Some(Banner::Building(id));
                } else {
                    self.open(&id);
                }
                None
            }
            Update::Built { id, ready, build_ms, log } => {
                if self.id.as_deref() != Some(&id) {
                    return None;
                }
                self.playback.set_clip(ready.frames, ready.fps, ready.loop_);
                if !std::mem::take(&mut self.rebuilding) {
                    self.playback.restart();
                }
                self.ready = Some(ready);
                self.build_ms = Some(build_ms);
                self.log = log;
                self.banner = None;
                self.render_request()
            }
            Update::BuildFailed { id, errors, log } => {
                if self.id.as_deref() == Some(&id) {
                    self.rebuilding = false;
                    self.ready = None;
                    self.banner = Some(Banner::BuildFailed { errors });
                    self.log = log;
                }
                None
            }
            Update::RunnerLog(t) => {
                if !t.is_empty() {
                    self.log = t;
                }
                None
            }
            Update::Runner(ev) => self.runner_event(ev),
        }
    }

    fn runner_event(&mut self, ev: SupEvent) -> Option<RenderRequest> {
        match ev {
            SupEvent::Ready(_) => {}
            SupEvent::Plane(p) => {
                if p.id == self.current.id {
                    self.current.planes.insert((p.frame, p.plane), Arc::new(p));
                }
            }
            SupEvent::Done(d) => return self.done(d),
            SupEvent::Error(RunnerError { id, message, location }) => {
                if id.is_none_or(|i| i == self.render_id) {
                    self.rendering = false;
                    self.banner = Some(Banner::Panic { message, location });
                }
            }
            SupEvent::TimedOut { id } => {
                if id == self.render_id {
                    self.rendering = false;
                    self.banner = Some(Banner::TimedOut);
                }
            }
            SupEvent::Exited { status } => {
                self.rendering = false;
                self.banner = Some(Banner::Crashed(status));
            }
        }
        None
    }

    /// A render ending. Returns a render when the plane shown is one the effect did not draw on.
    fn done(&mut self, d: Done) -> Option<RenderRequest> {
        // an older render ending: its planes were not wanted any more
        if d.id != self.render_id || d.superseded {
            return None;
        }
        self.rendering = false;
        self.render_ms = Some(d.ms);
        self.previous = None;
        if let Some(r) = &self.ready {
            // options and the seed can change the length
            let looping = self.playback.looping();
            if d.frames != self.playback.frames() {
                self.playback.set_clip(d.frames.max(1), r.fps, looping);
            }
        }
        // a render that finished clears the failure of the one before
        self.banner = None;
        self.layers = d.layers;
        self.info = Some(CanvasInfo { reach: d.reach, fit: d.fit, origin: d.origin, drawn: d.drawn, margin: self.current.margin });
        // an effect found to have a reach, with the box on, is shown again with its margin
        if self.grown() {
            return self.render_request();
        }
        if planes_for(&self.layers).contains(&self.plane) {
            return None;
        }
        self.plane = Plane::Composite;
        self.render_request()
    }
}

/// A seed in 1..=9999 (the gallery's range) from any entropy; the same input gives the same seed.
pub fn seed_from(entropy: u64) -> u32 {
    // splitmix64: one round is enough to spread nearby inputs (clock readings) over the range
    let mut z = entropy.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    1 + ((z ^ (z >> 31)) % 9999) as u32
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_tools_speak_for_the_selection_only_when_it_is_the_open_effect() {
        let fx = Selection::Effect("a/b".into());
        assert_eq!(tool_view(Some(&fx), false, Some("a/b"), Some("a/b")), ToolView::Open);
        assert_eq!(tool_view(Some(&fx), false, None, Some("a/b")), ToolView::Open, "its file could not be read");
        assert_eq!(tool_view(Some(&fx), false, Some("a/c"), Some("a/c")), ToolView::Unavailable, "another effect is open");
        assert_eq!(tool_view(Some(&fx), false, Some("a/b"), Some("a/c")), ToolView::Unavailable, "the preview is on another");
        assert_eq!(tool_view(Some(&Selection::Effect("a/d".into())), true, Some("a/b"), Some("a/b")), ToolView::Draft);
        assert_eq!(tool_view(Some(&Selection::Helper("x/_lib.rs".into())), false, Some("a/b"), Some("a/b")), ToolView::Helper);
        assert_eq!(tool_view(None, false, Some("a/b"), Some("a/b")), ToolView::Unavailable, "nothing selected");
    }

    #[test]
    fn a_selection_whose_file_vanished_moves_to_the_open_effect_or_is_cleared() {
        let listed = |id: &str| id == "a/b";
        let lib = |p: &Path| p == Path::new("/fx/x/_lib.rs");
        let draft = Some(Selection::Effect("a/draft".into()));
        assert_eq!(selection_after_rescan(draft.clone(), listed, lib, Some("a/b")), Some(Selection::Effect("a/b".into())));
        assert_eq!(selection_after_rescan(draft, listed, lib, Some("a/gone")), None, "the open effect is gone too");
        assert_eq!(selection_after_rescan(Some(Selection::Effect("a/b".into())), listed, lib, None), Some(Selection::Effect("a/b".into())));
        assert_eq!(selection_after_rescan(Some(Selection::Helper("/fx/y/_lib.rs".into())), listed, lib, None), None);
        assert_eq!(selection_after_rescan(Some(Selection::Helper("/fx/x/_lib.rs".into())), listed, lib, None), Some(Selection::Helper("/fx/x/_lib.rs".into())));
        assert_eq!(selection_after_rescan(None, listed, lib, Some("a/b")), None);
    }

    #[test]
    fn what_studio_writes_or_the_watcher_sees_under_the_effects_tree_makes_the_helper_map_stale() {
        use crate::editor::{Blocked, Commit};
        use crate::watch::Change;
        assert!(commit_touched_sources(&Commit::Written { entry: Some(1), rebuild: false }));
        assert!(commit_touched_sources(&Commit::Stale) && commit_touched_sources(&Commit::Failed("disk full".into())));
        assert!(!commit_touched_sources(&Commit::Nothing) && !commit_touched_sources(&Commit::Blocked(Blocked::Unsaved)));
        let fx = Path::new("/g/fx");
        let change = |p: &str| Change { path: PathBuf::from(p), hash: Some(1) };
        // a folder together with a helper edit is still a batch that touched the tree
        let folder = Change { path: PathBuf::from("/g/fx/melee"), hash: None };
        assert!(sources_touched(fx, &[folder, change("/g/fx/melee/_lib.rs")]));
        assert!(sources_touched(fx, &[change("/g/fx/fire/_lib.rs")]));
        assert!(!sources_touched(fx, &[change("/g/other/x.rs")]));
    }

    #[test]
    fn a_file_turning_into_or_out_of_a_draft_changes_the_tree_but_an_edit_does_not() {
        assert!(tree_changed(Some(true), false, Some(false)), "the draft got content");
        assert!(tree_changed(Some(false), false, Some(true)), "the effect was emptied");
        assert!(tree_changed(None, false, Some(false)) && tree_changed(Some(false), false, None));
        assert!(!tree_changed(Some(false), false, Some(false)) && !tree_changed(Some(true), false, Some(true)));
        assert!(tree_changed(None, true, None), "a known helper that went");
        assert!(!tree_changed(None, true, Some(false)));
    }

    #[test]
    fn only_a_written_effect_that_is_open_has_a_picture_of_its_own() {
        let fx = Selection::Effect("a/b".into());
        assert!(fx.is_previewed(false, Some("a/b")));
        assert!(!fx.is_previewed(true, Some("a/b")), "a draft");
        assert!(!fx.is_previewed(false, Some("c/d")), "another effect is open");
        assert!(!Selection::Helper("x/_lib.rs".into()).is_previewed(false, Some("x/_lib.rs")));
    }

    use super::*;

    #[test]
    fn a_selections_session_key_is_its_id_or_its_libs_folder() {
        let fx = Path::new("/g/fx/src/fx");
        assert_eq!(Selection::Effect("fire/torch".into()).key(fx), "fire/torch");
        assert_eq!(Selection::Effect("weapons/guns/smg".into()).key(fx), "weapons/guns/smg");
        assert_eq!(Selection::Helper(fx.join("weapons/guns/_lib.rs")).key(fx), "weapons/guns/_lib");
        assert_eq!(Selection::Helper(fx.join("_lib.rs")).key(fx), "_lib");
        assert_eq!((Selection::Effect("a/b".into()).id(), Selection::Helper(fx.join("_lib.rs")).id()), (Some("a/b"), None));
    }

    fn ready(frames: usize, sim: bool) -> Ready {
        Ready { name: "x".into(), size: [8.0, 8.0], origin: [4.0, 4.0], fps: 10.0, duration: frames as f64 / 10.0, loop_: false, frames, sim }
    }

    fn plane(id: u32, frame: u32, plane: Plane, fill: u8) -> SupEvent {
        SupEvent::Plane(PlaneFrame { id, frame, plane, w: 1, h: 1, rgba: vec![fill; 4] })
    }

    fn built(s: &mut PreviewState, r: Ready) -> RenderRequest {
        s.apply(Update::Building { id: "a/b".into() });
        s.apply(Update::Built { id: "a/b".into(), ready: r, build_ms: 1.0, log: String::new() }).expect("a render after the build")
    }

    fn done(id: u32, frames: usize) -> SupEvent {
        done_on(id, frames, &[])
    }

    fn done_on(id: u32, frames: usize, layers: &[&str]) -> SupEvent {
        SupEvent::Done(Done { id, ms: 2.0, layers: layers.iter().map(|l| (*l).to_string()).collect(), frames, superseded: false, ..Done::default() })
    }

    #[test]
    fn a_build_starts_the_first_render_from_the_playhead() {
        let mut s = PreviewState::default();
        let r = built(&mut s, ready(5, false));
        assert_eq!((r.id, r.order.clone(), r.planes.clone(), r.bg.as_str()), (1, vec![0, 1, 2, 3, 4], vec![Plane::Composite], "dark"));
        assert!(s.banner.is_none() && s.is_rendering());
        s.playback.scrub(3);
        let r = s.render_request().unwrap();
        assert_eq!(r.order, [3, 4, 2, 1, 0]);
        assert_eq!(r.id, 2);
    }

    #[test]
    fn a_frame_of_another_effect_is_never_taken_for_one_of_the_effect_before() {
        // a plane's render number and frame are what the window keeps its pictures by
        let mut s = PreviewState::default();
        let first = built(&mut s, ready(5, false));
        s.apply(Update::Runner(plane(first.id, 0, Plane::Composite, 10)));
        let old = s.shown().map(|x| (x.plane.id, x.plane.frame)).unwrap();

        s.open("c/d");
        s.apply(Update::Building { id: "c/d".into() });
        let second = s.apply(Update::Built { id: "c/d".into(), ready: ready(5, false), build_ms: 1.0, log: String::new() }).expect("a render");
        s.apply(Update::Runner(plane(second.id, 0, Plane::Composite, 20)));
        let new = s.shown().map(|x| (x.plane.id, x.plane.frame)).unwrap();
        assert_ne!(old, new, "the same frame of two effects must not look like one picture");
    }

    #[test]
    fn the_end_of_a_render_of_the_effect_before_does_not_touch_the_one_opened() {
        let mut s = PreviewState::default();
        let first = built(&mut s, ready(5, false));
        s.open("c/d");
        // the old runner's last words arrive after the switch
        s.apply(Update::Runner(done_on(first.id, 5, &["base"])));
        assert_eq!((s.banner.clone(), s.layers.len()), (Some(Banner::Building("c/d".into())), 0));
        s.apply(Update::Runner(SupEvent::TimedOut { id: first.id }));
        assert_eq!(s.banner, Some(Banner::Building("c/d".into())));
    }

    #[test]
    fn a_rebuild_of_the_open_effect_keeps_its_picture_and_playhead_a_new_effect_clears_them() {
        let mut s = PreviewState::default();
        built(&mut s, ready(5, false));
        s.apply(Update::Runner(plane(1, 2, Plane::Composite, 10)));
        s.apply(Update::Runner(done(1, 5)));
        s.playback.scrub(2);

        // the file changed: the same effect builds again
        assert!(s.apply(Update::Building { id: "a/b".into() }).is_none());
        assert_eq!(s.banner, Some(Banner::Building("a/b".into())));
        assert_eq!((s.shown().map(|x| x.plane.rgba[0]), s.playback.frame()), (Some(10), 2), "the old frame stays up");
        let r = s.apply(Update::Built { id: "a/b".into(), ready: ready(5, false), build_ms: 1.0, log: String::new() }).expect("a render");
        assert_eq!((s.playback.frame(), s.banner.clone(), r.order[0]), (2, None, 2), "the playhead did not jump to the start");
        assert_eq!(s.shown().map(|x| x.previous), Some(true), "until the new render delivers it");

        // another effect starts from nothing
        s.apply(Update::Building { id: "c/d".into() });
        assert!(s.shown().is_none() && s.ready.is_none());
        assert_eq!(s.id.as_deref(), Some("c/d"));
    }

    #[test]
    fn a_failed_rebuild_leaves_the_last_good_frame_under_the_error() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.apply(Update::Runner(plane(1, 0, Plane::Composite, 10)));
        s.apply(Update::Runner(done(1, 3)));
        s.apply(Update::Building { id: "a/b".into() });
        s.apply(Update::BuildFailed { id: "a/b".into(), errors: vec![], log: "oops".into() });
        assert!(matches!(s.banner, Some(Banner::BuildFailed { .. })));
        assert!(s.shown().is_some(), "the greyed last frame is still there");
        // fixing it builds a fresh clip from the start
        s.apply(Update::Building { id: "a/b".into() });
        s.apply(Update::Built { id: "a/b".into(), ready: ready(3, false), build_ms: 1.0, log: String::new() });
        assert_eq!(s.playback.frame(), 0);
    }

    #[test]
    fn a_sim_is_asked_for_everything_in_order() {
        let mut s = PreviewState::default();
        let r = built(&mut s, ready(4, true));
        assert!(r.order.is_empty());
    }

    #[test]
    fn the_canvas_is_that_of_the_shown_picture_so_an_option_that_grows_it_shows() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        assert_eq!(s.canvas(), Some([8, 8]));
        s.apply(Update::Runner(SupEvent::Plane(PlaneFrame { id: 1, frame: 0, plane: Plane::Composite, w: 20, h: 12, rgba: vec![0; 20 * 12 * 4] })));
        assert_eq!(s.canvas(), Some([20, 12]));
    }

    #[test]
    fn planes_of_an_older_render_are_ignored_and_the_old_frame_stays_until_the_new_one_arrives() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.apply(Update::Runner(plane(1, 0, Plane::Composite, 10)));
        s.apply(Update::Runner(done(1, 3)));
        assert_eq!(s.shown().map(|x| (x.plane.rgba[0], x.previous)), Some((10, false)));

        let r = s.render_request().unwrap();
        assert_eq!(r.id, 2);
        // nothing of render 2 yet: render 1's frame is still up
        assert_eq!(s.shown().map(|x| (x.plane.rgba[0], x.previous)), Some((10, true)));
        s.apply(Update::Runner(plane(1, 0, Plane::Composite, 99))); // late plane of render 1
        assert_eq!(s.shown().map(|x| x.plane.rgba[0]), Some(10));
        s.apply(Update::Runner(plane(2, 0, Plane::Composite, 20)));
        assert_eq!(s.shown().map(|x| (x.plane.rgba[0], x.previous)), Some((20, false)));
        s.apply(Update::Runner(done(2, 3)));
        assert!(!s.is_rendering());
    }

    #[test]
    fn a_superseded_done_does_not_end_the_render_in_flight() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.render_request();
        s.apply(Update::Runner(SupEvent::Done(Done { id: 1, ms: 1.0, frames: 3, superseded: true, ..Done::default() })));
        assert!(s.is_rendering());
        s.apply(Update::Runner(done(2, 3)));
        assert!(!s.is_rendering());
    }

    #[test]
    fn view_settings_ask_for_a_new_render_only_when_they_change() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.apply(Update::Runner(done_on(1, 3, &["back", "base"])));
        assert!(s.set_plane(Plane::Composite).is_none());
        assert_eq!(s.set_plane(Plane::Back).unwrap().planes, [Plane::Back]);
        assert!(s.set_backdrop("dark").is_none());
        assert!(s.set_backdrop("nonsense").is_none());
        assert_eq!(s.set_backdrop("none").unwrap().bg, "none");
        assert_eq!(s.set_seed(5000).unwrap().seed, Some(5000.0));
        assert_eq!(s.set_seed(0).unwrap().seed, Some(1.0));
        assert_eq!(s.planes(), [Plane::Composite, Plane::Back, Plane::Base, Plane::EmitBack, Plane::EmitBase]);
    }

    #[test]
    fn a_layer_the_render_did_not_draw_on_falls_back_to_the_composite() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.apply(Update::Runner(done_on(1, 3, &["back", "base"])));
        s.set_plane(Plane::Back);
        built(&mut s, ready(3, false));
        // the effect still shows its layers while it is built again
        assert_eq!(s.planes(), [Plane::Composite, Plane::Back, Plane::Base, Plane::EmitBack, Plane::EmitBase]);
        let r = s.apply(Update::Runner(done_on(3, 3, &["base"]))).expect("a render of the composite");
        assert_eq!((s.plane, r.planes), (Plane::Composite, vec![Plane::Composite]));
        assert_eq!((s.backdrop.as_str(), s.planes()), ("dark", vec![Plane::Composite, Plane::Base, Plane::EmitBase]));
    }

    #[test]
    fn opening_another_effect_drops_the_old_one_but_keeps_the_view_settings() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.set_backdrop("sky");
        s.zoom = Some(4);
        s.playback.speed = 0.5;
        s.playback.repeat = false;
        s.apply(Update::Runner(plane(2, 0, Plane::Composite, 1)));
        s.apply(Update::Runner(done_on(1, 3, &["base"])));
        s.set_plane(Plane::Base);
        s.apply(Update::Building { id: "c/d".into() });
        assert_eq!(s.plane, Plane::Composite);
        assert!(s.shown().is_none() && s.ready.is_none());
        assert_eq!((s.backdrop.as_str(), s.zoom, s.playback.speed, s.playback.repeat), ("sky", Some(4), 0.5, false));
        assert_eq!(s.banner, Some(Banner::Building("c/d".into())));
        // the build of the effect that was left finishing late is not taken
        assert!(s.apply(Update::Built { id: "a/b".into(), ready: ready(3, false), build_ms: 1.0, log: String::new() }).is_none());
        assert!(s.ready.is_none());
    }

    #[test]
    fn failures_become_banners_and_a_good_render_clears_them() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.apply(Update::Runner(SupEvent::Error(RunnerError { id: Some(1), message: "index out of bounds".into(), location: Some("fx.rs:12:5".into()) })));
        assert_eq!(s.banner, Some(Banner::Panic { message: "index out of bounds".into(), location: Some("fx.rs:12:5".into()) }));
        assert!(s.banner.as_ref().unwrap().text().contains("fx.rs:12:5") && !s.is_rendering());
        s.render_request();
        s.apply(Update::Runner(SupEvent::TimedOut { id: 2 }));
        assert_eq!(s.banner, Some(Banner::TimedOut));
        s.apply(Update::Runner(SupEvent::Exited { status: "signal: 11".into() }));
        assert!(s.banner.as_ref().unwrap().text().contains("signal: 11"));
        s.render_request();
        s.apply(Update::Runner(done(3, 3)));
        assert_eq!(s.banner, None);
    }

    #[test]
    fn a_timeout_of_an_older_render_is_not_this_ones() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.render_request();
        s.apply(Update::Runner(SupEvent::TimedOut { id: 1 }));
        assert_eq!(s.banner, None);
    }

    #[test]
    fn a_build_failure_shows_the_first_error_with_its_line() {
        let mut s = PreviewState::default();
        s.apply(Update::Building { id: "a/b".into() });
        s.apply(Update::BuildFailed { id: "a/b".into(), errors: vec![BuildError { file: None, line: 7, column: 3, message: "mismatched types".into() }], log: "log".into() });
        assert_eq!(s.banner.as_ref().unwrap().text(), "Build error at line 7:3: mismatched types");
        assert_eq!(s.log, "log");
        assert!(s.render_request().is_none());
    }

    #[test]
    fn seeds_stay_in_the_galleries_range_and_nearby_entropy_spreads() {
        let seeds: Vec<u32> = (0..2000u64).map(|i| seed_from(1_700_000_000_000 + i)).collect();
        assert!(seeds.iter().all(|s| (1..=9999).contains(s)));
        let distinct: std::collections::BTreeSet<_> = seeds.iter().collect();
        assert!(distinct.len() > 1500, "{}", distinct.len());
        assert_eq!(seed_from(7), seed_from(7));
    }

    #[test]
    fn a_render_that_changes_the_length_resizes_the_clip() {
        let mut s = PreviewState::default();
        built(&mut s, ready(10, false));
        s.playback.scrub(9);
        s.render_request();
        s.apply(Update::Runner(done(2, 4)));
        assert_eq!((s.playback.frames(), s.playback.frame()), (4, 3));
    }

    // an effect reaching 40 left, 30 up, 50 right and 20 down of its origin
    const REACH: [f64; 4] = [40.0, 30.0, 50.0, 20.0];

    /// The `Done` of a render of the effect built with `fit`.
    fn reach_done(id: u32, fit: [f64; 2], drawn: Option<[u32; 4]>) -> SupEvent {
        let g = pixelfx::core::extent::Extent::new(REACH[0], REACH[1], REACH[2], REACH[3]).fitted(fit).geometry();
        SupEvent::Done(Done { id, ms: 1.0, frames: 3, reach: Some(REACH), fit: Some(fit), origin: g.origin, drawn, layers: vec!["base".into()], ..Done::default() })
    }

    /// An effect built at `fit`, rendered once with the box off.
    fn reached(fit: [f64; 2]) -> PreviewState {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.apply(Update::Runner(plane(1, 0, Plane::Composite, 1)));
        s.apply(Update::Runner(reach_done(1, fit, None)));
        s
    }

    /// Deliver the render in flight: a plane of the canvas plus margin, then its `Done`.
    fn finish(s: &mut PreviewState, req: &RenderRequest, fit: [f64; 2], drawn: Option<[u32; 4]>) -> Option<RenderRequest> {
        let g = pixelfx::core::extent::Extent::new(REACH[0], REACH[1], REACH[2], REACH[3]).fitted(fit).geometry();
        let (w, h) = (g.size[0] as u32 + 2 * req.margin as u32, g.size[1] as u32 + 2 * req.margin as u32);
        s.apply(Update::Runner(SupEvent::Plane(PlaneFrame { id: req.id, frame: 0, plane: Plane::Composite, w, h, rgba: vec![0; (w * h * 4) as usize] })));
        s.apply(Update::Runner(reach_done(req.id, fit, drawn)))
    }

    #[test]
    fn with_the_box_off_a_render_has_no_margin() {
        let mut s = reached([1.0, 1.0]);
        assert_eq!((s.render_request().unwrap().margin, s.margin), (0, 0));
        s.set_fit(Some([3.0, 3.0]));
        assert_eq!(s.render_request().unwrap().margin, 0, "a pending fit alone adds no margin");
        assert!(s.fit_view().is_none());
    }

    #[test]
    fn turning_the_box_on_renders_with_a_margin_and_off_renders_without() {
        let mut s = reached([1.0, 1.0]);
        let on = s.set_fit_box(true).expect("a render");
        assert_eq!(on.margin, fitbox::SLACK);
        assert!(s.set_fit_box(true).is_none(), "already on");
        let off = s.set_fit_box(false).expect("a render");
        assert_eq!((off.margin, s.margin), (0, 0));
    }

    #[test]
    fn an_effect_not_known_to_have_a_reach_is_rendered_plain_and_again_with_its_margin_when_it_does() {
        let mut s = PreviewState { fit_box: true, ..PreviewState::default() };
        let first = built(&mut s, ready(3, false));
        assert_eq!(first.margin, 0, "nothing is known about its canvas yet");
        let again = finish(&mut s, &first, [1.0, 1.0], None).expect("the render with the box's margin");
        assert_eq!(again.margin, fitbox::SLACK);
        assert!(finish(&mut s, &again, [1.0, 1.0], None).is_none(), "and that is enough");

        // a fixed canvas has no box, and no margin
        let mut s = PreviewState { fit_box: true, ..PreviewState::default() };
        let first = built(&mut s, ready(3, false));
        s.apply(Update::Runner(plane(first.id, 0, Plane::Composite, 1)));
        assert!(s.apply(Update::Runner(done(first.id, 3))).is_none());
        assert!(!s.box_available() && s.fit_view().is_none());
        assert_eq!(s.render_request().unwrap().margin, 0);
    }

    #[test]
    fn a_pending_fit_that_needs_more_margin_asks_for_a_render_and_one_that_does_not_does_not() {
        let mut s = reached([1.0, 1.0]);
        let on = s.set_fit_box(true).unwrap();
        finish(&mut s, &on, [1.0, 1.0], None);
        assert_eq!(s.margin, fitbox::SLACK);
        // 50 px more to the right than the built box: 32 of slack is not enough for a margin of 50 + 32
        let r = s.set_fit(Some([2.0, 1.0])).expect("more margin");
        assert_eq!(r.margin, 50 + fitbox::SLACK);
        finish(&mut s, &r, [1.0, 1.0], None);
        // a smaller box, or a larger one that fits: no render
        assert!(s.set_fit(Some([1.5, 1.0])).is_none());
        assert!(s.set_fit(Some([1.9, 1.0])).is_none());
        assert_eq!(s.margin, 50 + fitbox::SLACK);
    }

    #[test]
    fn the_margin_only_grows_until_the_effect_is_opened_again_or_the_box_goes_off() {
        let mut s = reached([1.0, 1.0]);
        let on = s.set_fit_box(true).unwrap();
        finish(&mut s, &on, [1.0, 1.0], None);
        let big = s.set_fit(Some([3.0, 1.0])).unwrap();
        finish(&mut s, &big, [1.0, 1.0], None);
        let m = big.margin;
        // the fit comes back down: the picture keeps its margin, whatever asks for a render
        s.set_fit(Some([1.0, 1.0]));
        assert_eq!(s.render_request().unwrap().margin, m);
        assert_eq!(s.render_request().unwrap().margin, m);
        // off and on again starts from what the fit needs
        s.set_fit_box(false);
        assert_eq!(s.set_fit_box(true).unwrap().margin, fitbox::SLACK);
        // another effect starts from nothing, with the box still on
        s.apply(Update::Building { id: "c/d".into() });
        assert!(s.fit_box && s.margin == 0 && s.info.is_none() && s.fit.is_none());
    }

    #[test]
    fn the_box_of_the_built_fit_is_the_canvas_inside_the_margin_for_any_built_fit() {
        for fit in [[1.0, 1.0], [1.2, 1.0], [0.6, 2.5]] {
            let mut s = reached(fit);
            s.set_fit(Some(fit));
            let on = s.set_fit_box(true).unwrap();
            finish(&mut s, &on, fit, None);
            let v = s.fit_view().expect("the box");
            let g = pixelfx::core::extent::Extent::new(REACH[0], REACH[1], REACH[2], REACH[3]).fitted(fit).geometry();
            let m = on.margin as i32;
            assert_eq!((v.rect.x, v.rect.y, v.rect.w, v.rect.h), (m, m, g.size[0] as i32, g.size[1] as i32), "fit {fit:?}");
            assert_eq!((v.rect, v.changed, v.fit), (v.built, false, fit));
            assert_eq!(v.origin, [f64::from(m) + g.origin[0], f64::from(m) + g.origin[1]]);
            // the picture is the canvas and the margin round it
            assert_eq!(s.shown().map(|x| (x.plane.w as i32, x.plane.h as i32)), Some((g.size[0] as i32 + 2 * m, g.size[1] as i32 + 2 * m)));
        }
    }

    #[test]
    fn a_pending_fit_moves_the_box_and_keeps_the_built_one_for_comparison() {
        let mut s = reached([1.2, 1.0]);
        s.set_fit(Some([1.2, 1.0]));
        let on = s.set_fit_box(true).unwrap();
        finish(&mut s, &on, [1.2, 1.0], None);
        let built = s.fit_view().unwrap().built;
        let r = s.set_fit(Some([2.0, 1.0])).unwrap();
        // the picture shown is the render before until the new one delivers
        let v = s.fit_view().unwrap();
        assert_eq!((v.built, v.changed, v.editable), (built, true, true));
        assert!(v.rect.w > built.w && v.rect.h == built.h);
        assert!(v.rect.x < built.x && v.rect.x + v.rect.w > built.x + built.w, "both sides of the axis moved");
        finish(&mut s, &r, [1.2, 1.0], None);
        let v = s.fit_view().unwrap();
        assert_eq!(v.built.x, r.margin as i32, "the built box is inside the new margin");
        assert!(v.rect.x >= 0 && v.rect.y >= 0);
    }

    #[test]
    fn after_a_save_the_new_build_is_the_built_fit_and_the_box_still_lines_up() {
        let mut s = reached([1.0, 1.0]);
        s.set_fit(Some([1.0, 1.0]));
        let on = s.set_fit_box(true).unwrap();
        finish(&mut s, &on, [1.0, 1.0], None);
        let m = s.margin;
        s.set_fit(Some([1.4, 1.0]));
        // the save rewrote the file: the editor's fit is the file's now, the effect builds again with it
        s.apply(Update::Building { id: "a/b".into() });
        let r = s.apply(Update::Built { id: "a/b".into(), ready: ready(3, false), build_ms: 1.0, log: String::new() }).expect("a render");
        assert!(r.margin >= m, "the picture does not shrink");
        finish(&mut s, &r, [1.4, 1.0], None);
        let v = s.fit_view().unwrap();
        let g = pixelfx::core::extent::Extent::new(REACH[0], REACH[1], REACH[2], REACH[3]).fitted([1.4, 1.0]).geometry();
        assert_eq!((v.changed, v.built_fit, v.rect), (false, [1.4, 1.0], Rect { x: r.margin as i32, y: r.margin as i32, w: g.size[0] as i32, h: g.size[1] as i32 }));
        assert_eq!(v.rect, v.built);
    }

    #[test]
    fn the_overflow_is_that_of_the_drawing_in_the_picture_shown_against_the_box_being_edited() {
        let mut s = reached([1.0, 1.0]);
        s.set_fit(Some([1.0, 1.0]));
        let on = s.set_fit_box(true).unwrap();
        // the drawing reaches 6 px past the right and 2 past the bottom of the canvas, which lies at the margin
        let g = pixelfx::core::extent::Extent::new(REACH[0], REACH[1], REACH[2], REACH[3]).fitted([1.0, 1.0]).geometry();
        let m = on.margin as u32;
        finish(&mut s, &on, [1.0, 1.0], Some([m + 10, m + 10, g.size[0] as u32 - 10 + 6, g.size[1] as u32 - 10 + 2]));
        let v = s.fit_view().unwrap();
        assert_eq!(v.overflow, [0, 0, 6, 2]);
        assert_eq!(v.overflow_text().as_deref(), Some("drawn passes: right 6 px, bottom 2 px (this look only)"));
        // a bigger box takes it in
        s.set_fit(Some([1.2, 1.2]));
        assert_eq!(s.fit_view().unwrap().overflow, [0, 0, 0, 0]);
        assert_eq!(s.fit_view().unwrap().overflow_text(), None);
        assert!(s.fit_view().unwrap().readout().starts_with("fit 1.20 x 1.20"));
    }

    #[test]
    fn an_edge_can_be_dragged_only_when_the_fit_is_editable_and_the_side_has_reach() {
        let mut s = reached([1.0, 1.0]);
        let on = s.set_fit_box(true).unwrap();
        finish(&mut s, &on, [1.0, 1.0], None);
        let v = s.fit_view().unwrap();
        assert!(!v.editable && v.handles().is_empty(), "a fit the editor cannot rewrite has no handles");
        s.set_fit(Some([1.0, 1.0]));
        assert_eq!(s.fit_view().unwrap().handles().len(), 4);
    }
}
