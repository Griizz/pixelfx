//! The preview's state, independent of any window: which effect is open, its clip and planes, the view settings and
//! the banner. The front end feeds it [`Update`]s and asks it which render to request; it draws what the state says.

use crate::playback::{outward_order, Playback};
use crate::protocol::{Done, Plane, PlaneFrame, Ready, RenderRequest, RunnerError};
use crate::session::{BuildError, Update};
use crate::supervisor::SupEvent;
use crate::view::{backdrops, planes_for};
use std::collections::HashMap;
use std::sync::Arc;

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
    planes: HashMap<(u32, Plane), Arc<PlaneFrame>>,
}

/// A plane to draw, with the render it came from.
pub struct Shown {
    pub plane: Arc<PlaneFrame>,
    /// Comes from the render before the current one, which has not delivered this frame yet.
    pub previous: bool,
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
    /// The effect being left: nothing of it stays, not even a layer view; its layers are not known yet.
    pub fn open(&mut self, id: &str) {
        let keep = (Plane::Composite, self.backdrop.clone(), self.zoom, self.playback.speed, self.playback.playing, self.playback.repeat);
        *self = PreviewState { id: Some(id.to_string()), plane: keep.0, backdrop: keep.1, zoom: keep.2, ..PreviewState::default() };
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
            return Some(Shown { plane: p.clone(), previous: false });
        }
        self.previous.as_ref()?.planes.get(&key).map(|p| Shown { plane: p.clone(), previous: true })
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
        let ready = self.ready.as_ref()?;
        self.render_id += 1;
        if !self.current.planes.is_empty() {
            self.previous = Some(std::mem::take(&mut self.current));
        }
        self.current = Store { id: self.render_id, planes: HashMap::new() };
        self.rendering = true;
        let frames = self.playback.frames();
        Some(RenderRequest {
            id: self.render_id,
            fps: None,
            seed: self.seed.map(f64::from),
            bg: self.backdrop.clone(),
            // a sim paints in order whatever this says, and sends what is listed
            order: if ready.sim { Vec::new() } else { outward_order(self.playback.frame(), frames) },
            planes: vec![self.plane],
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
    use super::*;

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
        SupEvent::Done(Done { id, ms: 2.0, layers: layers.iter().map(|l| (*l).to_string()).collect(), frames, superseded: false })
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
        s.apply(Update::Runner(SupEvent::Done(Done { id: 1, ms: 1.0, layers: Vec::new(), frames: 3, superseded: true })));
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
        assert_eq!(s.planes(), [Plane::Composite, Plane::Back, Plane::Base]);
    }

    #[test]
    fn a_layer_the_render_did_not_draw_on_falls_back_to_the_composite() {
        let mut s = PreviewState::default();
        built(&mut s, ready(3, false));
        s.apply(Update::Runner(done_on(1, 3, &["back", "base"])));
        s.set_plane(Plane::Back);
        built(&mut s, ready(3, false));
        // the effect still shows its layers while it is built again
        assert_eq!(s.planes(), [Plane::Composite, Plane::Back, Plane::Base]);
        let r = s.apply(Update::Runner(done_on(3, 3, &["base"]))).expect("a render of the composite");
        assert_eq!((s.plane, r.planes), (Plane::Composite, vec![Plane::Composite]));
        assert_eq!((s.backdrop.as_str(), s.planes()), ("dark", vec![Plane::Composite, Plane::Base]));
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
}
