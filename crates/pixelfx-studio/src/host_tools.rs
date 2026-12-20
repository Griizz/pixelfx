//! The host tools the agent of the Chat panel can call (`set_host_tools`): the definitions, and the handlers that turn
//! a call into a result. No window and no `Editor`: the handlers talk to Studio through [`StudioState`] (blocking; the
//! app implements it by handing work to its UI thread, see `host_bridge`), so they are tested against a fake.
//!
//! Handlers run on their own thread (one per call), never on the UI thread: they wait for builds and renders, and
//! encode pictures. A waiting handler gives up when its [`CancelToken`] turns true (`omp` cancelled the call).

use crate::controls::{ControlKind, NO_GROUP};
use crate::knobs::{parse_color, OptKind};
use crate::project::{Kind, Project};
use crate::protocol::Plane;
use crate::rpc::{CancelToken, Content, HostToolDef, HostToolResult, LoadMode};
use crate::view::{backdrops, png_from_pnm, upscale_pnm, MAX_ZOOM};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::time::{Duration, Instant};

/// The command that rewrites `index.rs` after an effect or a `_lib.rs` was created, deleted or moved, as the agent runs
/// it from the project root: in the pixelfx repository the skill's `pixelfx index`; in a game the CLI of the pixelfx
/// checkout, pointed at the game's effects.
pub fn index_command(project: &Project) -> String {
    match project.kind {
        Kind::Pixelfx => "pixelfx index".to_string(),
        Kind::Game => format!("PIXELFX_FX_DIR={} {} index", sh_quote(&project.fx_dir.display().to_string()), sh_quote(&crate::create::cli_path(&project.cli_home).display().to_string())),
    }
}

/// `s` as one shell word: unchanged when it holds only safe characters, else in single quotes.
fn sh_quote(s: &str) -> String {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-+=:,@%".contains(&b)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// The command that builds the crate holding the effects, `index.rs` included.
pub fn check_command(project: &Project) -> String {
    format!("cargo check -p {}", project.fx_package)
}

/// What `--append-system-prompt` adds: what Studio is, the tools, how to work in it. In the pixelfx repository it is
/// the text of `agent_prompt.md` with the repository's own passages; in a game three passages differ (the skill is
/// found in the pixelfx checkout, the `pixelfx` tool does not know the game's effects, and the lint rules are not the
/// repository's).
pub fn agent_prompt(project: &Project) -> String {
    let (skill, new, lint) = match project.kind {
        Kind::Pixelfx => (
            "`skills/pixelfx/SKILL.md`".to_string(),
            "The author asks Studio for a new effect: Studio writes an empty placeholder file and starts your turn, and you write the effect into that file. Never run `pixelfx new` for it; run the index command below afterwards.".to_string(),
            "`studio_check` only says the file compiles and renders: the preview is a plain `cargo build` of a separate crate, which runs no clippy, and the repository's lint rules (`[workspace.lints]` in `Cargo.toml`) do not apply to it. The repository keeps `cargo clippy -p pixelfx-effects --all-targets -- -D warnings` clean (it takes a few seconds and builds only that crate). When the effect looks right, and again after any later edit of its file, run exactly that from the repository root and fix every lint it reports in the files you wrote, in the code, not with `#[allow]`; a lint fix must not change a pixel. If `cargo clippy` is not installed, say so in your answer instead of skipping it silently.".to_string(),
        ),
        Kind::Game => (
            format!("`{}/skills/pixelfx/SKILL.md`", project.cli_home.display()),
            format!("This is a game project, not the pixelfx repository: its effects are the files `{}/<folder>/<name>.rs` (folders of any depth), and the `pixelfx` command-line tool of the skill does not know them, so `pixelfx render`, `check`, `act` and `sheets` do not apply here: look through `studio_check` and `studio_frames`. The author asks Studio for a new effect: Studio writes an empty placeholder file and starts your turn, and you write the effect into that file.", project.fx_rel().display()),
            "`studio_check` only says the file compiles and renders: the preview is a plain `cargo build` of a separate crate against the engine this game is pinned to.".to_string(),
        ),
    };
    let index = format!("After you create, delete or move any effect or `_lib.rs`, run `{}` and then `{}` from the project root: `studio_check` only builds the preview, which does not read `index.rs`, so a missing registry entry or an unmounted `_lib.rs` would go unnoticed until the game builds.", index_command(project), check_command(project));
    include_str!("agent_prompt.md").replace("@SKILL@", &skill).replace("@NEW@", &new).replace("@LINT@", &lint).replace("@INDEX@", &index)
}

/// Pictures one `studio_frames` call returns at most (frames times planes).
pub const MAX_IMAGES: usize = 12;
/// The longer side of a returned picture at most, in pixels (a zoom is lowered to fit).
pub const MAX_SIDE: usize = 1024;
/// All the pixels of one call's pictures at most.
pub const MAX_PIXELS: usize = 8_000_000;
/// The default zoom aims at a picture of about this long side.
const DEFAULT_SIDE: usize = 384;

// ---------------------------------------------------------------------------------------------------------
// What the app tells and does

/// The open effect, as the agent sees it (`studio_state`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Snapshot {
    pub effect: Option<EffectInfo>,
    pub frame: usize,
    pub frame_count: usize,
    pub fps: f64,
    pub playing: bool,
    pub speed: f64,
    pub repeat: bool,
    /// The canvas of the picture shown, in art pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canvas: Option<[usize; 2]>,
    pub view: View,
    pub options: Vec<OptionInfo>,
    pub controls: Vec<ControlInfo>,
    /// The `meta` fields as the file writes them.
    pub meta: Map<String, Value>,
    pub build: Build,
    pub unsaved: Unsaved,
    /// Set when the chat that asks belongs to an effect Studio does not show now: nothing else here is that effect's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elsewhere: Option<Elsewhere>,
    /// Set when a `_lib.rs` is selected instead of an effect: `effect` and everything about a preview is empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub helper: Option<HelperView>,
    /// Set when the effect being created is selected and its file is not there yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting: Option<Waiting>,
    /// A game's `index.rs` could not be regenerated after a turn or revert (the text names the command to run): the
    /// effects crate does not match the effect files until a run succeeds, so no check can vouch for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index_failure: Option<String>,
}

/// A selected `_lib.rs`: its helpers, and the effects that use each (syntactic, see `helpers`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HelperView {
    pub path: String,
    pub helpers: Vec<HelperItem>,
    /// The file does not parse: `file:line: message`. Its helpers and users are then unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The effects that used the file's helpers before it stopped parsing (empty when it parses or none were known).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub last_users: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HelperItem {
    pub name: String,
    pub kind: String,
    pub line: usize,
    /// The item's doc comment: what it does and what it is used for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    pub users: Vec<HelperUser>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HelperUser {
    pub id: String,
    /// The effect names the helper itself (not through another helper).
    pub direct: bool,
}

impl HelperView {
    /// The effects that use any helper of the file, in first-seen order.
    pub fn users(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for u in self.helpers.iter().flat_map(|h| &h.users) {
            if !out.contains(&u.id.as_str()) {
                out.push(&u.id);
            }
        }
        out
    }
}

/// A draft: an effect whose file is empty because the agent has not written it yet.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Waiting {
    pub id: String,
    pub path: String,
}

/// What a chat is told when its effect is not the one the author looks at.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Elsewhere {
    /// The effect Studio shows instead (`None`: none).
    pub shown: Option<String>,
    pub note: String,
}

impl Elsewhere {
    /// `id` (in the file `path`) is this chat's effect; `shown` is what the author has open.
    pub fn new(id: &str, path: &str, shown: Option<&str>) -> Elsewhere {
        let looking = match shown {
            Some(s) => format!("the author is looking at `{s}`"),
            None => "no effect is open".to_string(),
        };
        Elsewhere { shown: shown.map(str::to_string), note: format!("This chat's effect `{id}` ({path}) is not shown in Studio right now ({looking}), so Studio's tools cannot act on it. Your file edits still work: edit {path} directly; Studio shows the result when the author opens `{id}` again.") }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EffectInfo {
    pub id: String,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct View {
    pub plane: String,
    /// The planes the effect offers: the composite and each layer it drew on.
    pub planes: Vec<String>,
    pub backdrop: String,
    /// `None`: the largest that fits.
    pub zoom: Option<u32>,
    pub seed: Option<u32>,
}

/// How an option's value is written, so a value can be checked before it is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OptionKind {
    Number,
    Integer,
    Bool,
    Color,
    /// An array of colours.
    Colors,
    Text,
    /// An array of other things, an object, null: shown, not settable.
    Other,
}

impl From<&OptKind> for OptionKind {
    fn from(k: &OptKind) -> Self {
        match k {
            OptKind::Number { int: true } => OptionKind::Integer,
            OptKind::Number { int: false } => OptionKind::Number,
            OptKind::Bool => OptionKind::Bool,
            OptKind::Color => OptionKind::Color,
            OptKind::Ramp => OptionKind::Colors,
            OptKind::Text => OptionKind::Text,
            OptKind::Other => OptionKind::Other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OptionInfo {
    pub key: String,
    pub kind: OptionKind,
    pub value: Value,
    /// The file's value.
    pub default: Value,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub changed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ControlInfo {
    pub key: String,
    pub label: String,
    pub group: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub help: String,
    /// `number`, `count`, `flag`, `color`, `palette` or `choice`.
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<String>>,
}

impl ControlInfo {
    pub fn new(def: &crate::controls::ControlDef) -> ControlInfo {
        let mut c = ControlInfo {
            key: def.key.clone(),
            label: def.label.clone(),
            group: if def.group.is_empty() { NO_GROUP.to_string() } else { def.group.clone() },
            help: def.help.clone(),
            ..ControlInfo::default()
        };
        match &def.kind {
            ControlKind::Num { min, max, step } => (c.kind, c.min, c.max, c.step) = ("number", Some(*min), Some(*max), Some(*step)),
            ControlKind::Count { min, max } => (c.kind, c.min, c.max) = ("count", Some(f64::from(*min)), Some(f64::from(*max))),
            ControlKind::Glow => (c.kind, c.min, c.max, c.step) = ("glow", Some(0.0), Some(2.0), Some(0.1)),
            ControlKind::Flag => c.kind = "flag",
            ControlKind::Color => c.kind = "color",
            ControlKind::Palette => c.kind = "palette",
            ControlKind::Choice(list) => (c.kind, c.choices) = ("choice", Some(list.clone())),
        }
        c
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildStatus {
    /// No effect is open.
    #[default]
    None,
    Building,
    Ok,
    Failed,
    Panic,
    TimedOut,
    Crashed,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Diag {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Build {
    pub status: BuildStatus,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<Diag>,
    /// What went wrong when it did not fail to compile: the panic message, the runner's exit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render_ms: Option<f64>,
    /// The layers that held pixels in the last render.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<String>,
    /// A render is running: the picture is not the current options' yet.
    pub rendering: bool,
    /// The file on disk changed and the preview has not rebuilt yet (the watcher reports within a moment).
    pub reload_pending: bool,
    /// The file changed on disk under unsaved edits: nothing rebuilds until the author chooses.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub conflict: bool,
}

impl Build {
    /// Nothing is in flight: what the state says now is the file's and the options' result.
    pub fn settled(&self) -> bool {
        match self.status {
            BuildStatus::Building => false,
            BuildStatus::None => true,
            _ => !self.rendering && !self.reload_pending,
        }
    }

    /// One line (more for errors) on how the build went.
    pub fn summary(&self) -> String {
        match self.status {
            BuildStatus::None => "No effect is open.".into(),
            BuildStatus::Building => "The effect is still building.".into(),
            BuildStatus::Ok => {
                let mut s = String::from("Build ok");
                if let Some(ms) = self.build_ms {
                    s += &format!(" ({:.1} s)", ms / 1000.0);
                }
                s += ".";
                if let Some(ms) = self.render_ms {
                    s += &format!(" Rendered in {ms:.0} ms");
                    s += &if self.layers.is_empty() { ": no layer drew anything.".to_string() } else { format!(", layers drawn: {}.", self.layers.join(", ")) };
                }
                s
            }
            BuildStatus::Failed => {
                let mut s = String::from("The effect does not build.");
                for e in &self.errors {
                    let at = match (&e.file, e.line) {
                        (Some(f), l) if l > 0 => format!("{f}:{l}:{}: ", e.column),
                        (None, l) if l > 0 => format!("{l}:{}: ", e.column),
                        (Some(f), _) => format!("{f}: "),
                        _ => String::new(),
                    };
                    s += &format!("\n  {at}{}", e.message.trim_end());
                }
                s
            }
            BuildStatus::Panic => format!("The effect panicked{}: {}", self.location.as_deref().map(|l| format!(" at {l}")).unwrap_or_default(), self.message.as_deref().unwrap_or("")),
            BuildStatus::TimedOut => "The effect did not finish rendering in time; the runner was stopped.".into(),
            BuildStatus::Crashed => format!("The runner stopped: {}", self.message.as_deref().unwrap_or("it exited")),
        }
    }
}

/// What is waiting for the author's Save.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Unsaved {
    pub options: Vec<String>,
    pub meta: Vec<String>,
    pub source: bool,
}

impl Unsaved {
    pub fn any(&self) -> bool {
        self.source || !self.options.is_empty() || !self.meta.is_empty()
    }

    /// `option n, f; meta fps; source` or None.
    pub fn text(&self) -> Option<String> {
        let mut parts = Vec::new();
        if !self.options.is_empty() {
            parts.push(format!("options {}", self.options.join(", ")));
        }
        if !self.meta.is_empty() {
            parts.push(format!("meta {}", self.meta.join(", ")));
        }
        if self.source {
            parts.push("source".to_string());
        }
        (!parts.is_empty()).then(|| parts.join("; "))
    }
}

impl Snapshot {
    /// The line that starts each of the author's messages.
    pub fn context_header(&self) -> String {
        let head = self.context_line();
        match &self.index_failure {
            Some(f) => format!("{head} Index not regenerated, `index.rs` is out of date: {f}"),
            None => head,
        }
    }

    fn context_line(&self) -> String {
        if let Some(h) = &self.helper {
            if let Some(e) = &h.error {
                let before = if h.last_users.is_empty() { "no users were known before it broke".to_string() } else { format!("before it broke it was used by {}", h.last_users.join(", ")) };
                return format!("Studio context: helper file {} is selected; it does not parse ({e}), so its helpers and current users are unknown ({before}).", h.path);
            }
            let users = h.users();
            let users = if users.is_empty() { "no effect uses it".to_string() } else { format!("used by {}", users.join(", ")) };
            let names: Vec<&str> = h.helpers.iter().map(|i| i.name.as_str()).collect();
            return format!("Studio context: helper file {} is selected (helpers: {}; {users}).", h.path, if names.is_empty() { "none".to_string() } else { names.join(", ") });
        }
        if let Some(w) = &self.waiting {
            return format!("Studio context: the effect {} is selected; it is a draft: its file {} is empty.", w.id, w.path);
        }
        let Some(e) = &self.effect else { return "Studio context: no effect is open.".to_string() };
        let mut s = format!("Studio context: effect {} ({})", e.id, e.path);
        if self.frame_count > 0 {
            s += &format!("; frame {} of {}", self.frame, self.frame_count);
        }
        s += &format!("; view {} on the {} backdrop", self.view.plane, self.view.backdrop);
        if let Some(seed) = self.view.seed {
            s += &format!("; seed {seed}");
        }
        s += &match self.unsaved.text() {
            Some(t) => format!("; unsaved: {t}"),
            None => "; nothing unsaved".to_string(),
        };
        if self.build.status != BuildStatus::Ok && self.build.status != BuildStatus::Building {
            s += &format!("; build: {}", self.build.status_name());
        }
        s + "."
    }

    fn option(&self, key: &str) -> Option<&OptionInfo> {
        self.options.iter().find(|o| o.key == key)
    }
}

impl Build {
    fn status_name(&self) -> &'static str {
        match self.status {
            BuildStatus::None => "none",
            BuildStatus::Building => "building",
            BuildStatus::Ok => "ok",
            BuildStatus::Failed => "failed",
            BuildStatus::Panic => "panic",
            BuildStatus::TimedOut => "timed out",
            BuildStatus::Crashed => "crashed",
        }
    }
}

/// Frames of the open effect to render for the agent.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureRequest {
    pub frames: Vec<usize>,
    pub planes: Vec<Plane>,
    /// A backdrop name; `None`: the view's.
    pub backdrop: Option<String>,
}

/// One rendered plane of one frame, as the runner made it (straight RGBA).
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub frame: usize,
    pub plane: Plane,
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Reset {
    #[default]
    No,
    All,
    Keys(Vec<String>),
}

/// `studio_set`, checked: the keys are options of the open effect and the values are of their kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetRequest {
    /// Applied after the reset.
    pub options: Vec<(String, Value)>,
    pub seed: Option<u32>,
    pub reset: Reset,
    /// Write the pending values into the file once everything is applied.
    pub persist: bool,
}

/// What `persist` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    /// Nothing was pending.
    Nothing,
    /// The file was written; the history entry of the write.
    Written(Option<u32>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetOutcome {
    /// The values the asked options now have (a control fits a value to what it takes).
    pub applied: Vec<(String, Value)>,
    /// Every option that now differs from the file's.
    pub differs: Vec<String>,
    pub seed: Option<u32>,
    /// `Some` when `persist` was asked.
    pub saved: Option<Saved>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayRequest {
    pub playing: Option<bool>,
    pub speed: Option<f64>,
    pub repeat: Option<bool>,
}

/// What the handlers need of the app. Blocking: each call returns when the app has done it. The errors are texts
/// for the agent.
pub trait StudioState: Send + Sync {
    fn snapshot(&self) -> Result<Snapshot, String>;
    /// Renders the frames and planes of the open effect with its current options. Gives up at `deadline` or when
    /// `cancel` turns true.
    fn capture(&self, req: &CaptureRequest, deadline: Instant, cancel: &CancelToken) -> Result<Vec<Shot>, String>;
    fn set(&self, req: &SetRequest) -> Result<SetOutcome, String>;
    /// Refuses (with the reason) while the open effect has unsaved edits.
    fn open(&self, id: &str) -> Result<(), String>;
    fn effect_ids(&self) -> Result<Vec<String>, String>;
    /// Pauses and puts the playhead on `frame`.
    fn seek(&self, frame: usize) -> Result<(), String>;
    fn play(&self, req: &PlayRequest) -> Result<(), String>;
    /// Builds the preview of `id` (not the open effect) and reports how it went. Does not change what the author sees.
    fn check_effect(&self, id: &str, cancel: &CancelToken) -> Result<Build, String>;
    /// `cargo check` of the whole effects crate (`check_command`): what `studio_check` on a `_lib.rs` decides by.
    fn check_crate(&self, _cancel: &CancelToken) -> Result<Build, String> {
        Err("Studio cannot check the effects crate here.".into())
    }
    /// Runs the project's index command, as a game's `studio_check` does before a helper check and while a failure is
    /// stored (`index.rs` is what makes cargo compile a `_lib.rs`). `Err` carries the fresh failure. The pixelfx
    /// repository answers `Ok` without running it.
    fn retry_index(&self, _cancel: &CancelToken) -> Result<(), String> {
        Ok(())
    }
}

/// How long and how often the handlers wait.
#[derive(Clone, Debug)]
pub struct Limits {
    /// Between two looks at the state while waiting.
    pub poll: Duration,
    /// For a build and its render to finish.
    pub settle: Duration,
    /// For the runner to deliver the frames of a capture.
    pub capture: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { poll: Duration::from_millis(40), settle: Duration::from_secs(180), capture: Duration::from_secs(60) }
    }
}

// ---------------------------------------------------------------------------------------------------------
// The definitions

pub const STATE: &str = "studio_state";
pub const FRAMES: &str = "studio_frames";
pub const SET: &str = "studio_set";
pub const OPEN: &str = "studio_open";
pub const SEEK: &str = "studio_seek";
pub const PLAY: &str = "studio_play";
pub const CHECK: &str = "studio_check";

/// The tools to register with `set_host_tools`.
pub fn definitions() -> Vec<HostToolDef> {
    let tool = |name: &str, label: &str, description: &str, parameters: Value| {
        let mut d = HostToolDef::new(name, label, description, parameters);
        d.load_mode = Some(LoadMode::Essential);
        d
    };
    let none = json!({"type":"object","properties":{},"additionalProperties":false});
    let planes: Vec<&str> = Plane::ALL.iter().map(|p| p.name()).collect();
    vec![
        tool(STATE, "Studio state", "What pixelfx Studio shows now: the open effect (id, file), the frame shown and the clip's length, the view (plane, backdrop, zoom, seed), every option with its value and the file's default, the controls the effect declares, the build status (errors, panic, layers drawn) and what is unsaved. Read-only.", none.clone()),
        tool(
            FRAMES,
            "Studio frames",
            &format!("Pictures of frames of the open effect, rendered with its current options: this is how you look at your work. Waits for a pending build first. Default: the frame shown, composited on the backdrop. `frames` picks frames (0-based), `spread` N frames evenly over the clip, `planes` the composite and/or single layers (a layer shows its pixels alone, on the checker; `emit-<layer>` shows how strongly that layer's pixels glow, as grey, white the strongest). Pixels are enlarged by `zoom` (default: about {DEFAULT_SIDE} px on the long side). At most {MAX_IMAGES} pictures (frames times planes), {MAX_SIDE} px per side and {} megapixels per call; a larger zoom is lowered and the text says so.", MAX_PIXELS / 1_000_000),
            json!({"type":"object","properties":{
                "frames":{"type":"array","items":{"type":"integer","minimum":0},"description":"Frame indices, 0-based."},
                "spread":{"type":"integer","minimum":1,"description":"Instead of `frames`: this many frames evenly spaced over the clip, the first and the last included."},
                "planes":{"type":"array","items":{"type":"string","enum":planes},"description":"What to show of each frame. Default: composite. A layer the effect did not draw on is refused."},
                "backdrop":{"type":"string","description":format!("The backdrop of the composite: {}. Default: the one the author has chosen.", backdrops().join(", "))},
                "zoom":{"type":"integer","minimum":1,"maximum":MAX_ZOOM,"description":"Whole-number enlargement of the art pixels."}
            },"additionalProperties":false}),
        ),
        tool(
            SET,
            "Studio set",
            "Try values in the preview, without touching the file: `options` sets options by key (numbers, booleans, `#rrggbb` colours, arrays of colours, text), `seed` the preview's seed (1..9999), `reset` goes back to the file's values (true for all, or a list of keys; done before `options`). The author sees the preview change at once and the values stay pending until they Save. A control fits a value to what it takes (a number is rounded to the step and clamped to the range): the result says what was applied. `persist: true` writes every pending value into the effect file once: only when the author asked for it.",
            json!({"type":"object","properties":{
                "options":{"type":"object","description":"Option key to value. Keys and kinds are in studio_state's `options`.","additionalProperties":true},
                "seed":{"type":"integer","minimum":1,"maximum":9999},
                "reset":{"description":"true: every option back to the file's value; or the keys to reset.","oneOf":[{"type":"boolean"},{"type":"array","items":{"type":"string"}}]},
                "persist":{"type":"boolean","description":"Write the pending values into the file. Default false."}
            },"additionalProperties":false}),
        ),
        tool(
            OPEN,
            "Studio open",
            "Open an effect by id (its folder path and name, like `fire/torch`) in Studio and return its state once it has built. Refused while the open effect has unsaved edits. An effect you just wrote can be opened here once its file exists.",
            json!({"type":"object","properties":{"id":{"type":"string","description":"For example `fire/torch`."}},"required":["id"],"additionalProperties":false}),
        ),
        tool(SEEK, "Studio seek", "Pause the preview and put the playhead on a frame, so the author looks at what you are talking about. Returns the playhead.", json!({"type":"object","properties":{"frame":{"type":"integer","minimum":0}},"required":["frame"],"additionalProperties":false})),
        tool(
            PLAY,
            "Studio play",
            "Play or pause the preview, set its speed (a multiple, 0.25 to 4) or whether it repeats. Returns the playhead.",
            json!({"type":"object","properties":{"playing":{"type":"boolean"},"speed":{"type":"number","minimum":0.25,"maximum":4},"repeat":{"type":"boolean"}},"additionalProperties":false}),
        ),
        tool(CHECK, "Studio check", "Wait until the preview has built and rendered the open file as it is now (after you edited it) and report how it went: compile errors with their lines, a panic, a timeout, a crash, or the layers drawn and the render time. Use it after every edit, before you look at frames.", none),
    ]
}

// ---------------------------------------------------------------------------------------------------------
// The handlers

/// Runs a host tool call and returns what to answer `omp`.
pub fn handle(state: &dyn StudioState, limits: &Limits, name: &str, args: &Value, cancel: &CancelToken) -> HostToolResult {
    let r = match name {
        STATE => state_tool(state),
        FRAMES => frames_tool(state, limits, args, cancel),
        SET => set_tool(state, args),
        OPEN => open_tool(state, limits, args, cancel),
        SEEK => seek_tool(state, args),
        PLAY => play_tool(state, args),
        CHECK => check_tool(state, limits, cancel),
        other => Err(format!("Unknown tool `{other}`. Studio's tools are: {}.", [STATE, FRAMES, SET, OPEN, SEEK, PLAY, CHECK].join(", "))),
    };
    match r {
        Ok(content) => HostToolResult { content, is_error: false },
        Err(e) => HostToolResult::error(e),
    }
}

type Out = Result<Vec<Content>, String>;

fn json_text(v: &impl Serialize) -> String {
    serde_json::to_string_pretty(v).expect("plain data")
}

fn state_tool(state: &dyn StudioState) -> Out {
    let snap = state.snapshot()?;
    let with_failure = |mut v: Value| {
        if let (Some(f), Some(o)) = (&snap.index_failure, v.as_object_mut()) {
            o.insert("index_failure".into(), Value::from(f.as_str()));
        }
        v
    };
    if let Some(e) = &snap.elsewhere {
        // nothing of the shown effect is this chat's: its effect and the note are all there is
        return Ok(vec![Content::text(json_text(&with_failure(json!({"effect": snap.effect, "elsewhere": e}))))]);
    }
    if let Some(h) = &snap.helper {
        let note = if h.error.is_some() {
            "A helper file is selected, not an effect: there is no preview. The file does not parse: its helpers and current users are unknown (`last_users` are the effects that used it before). `studio_check` compiles the whole effects crate."
        } else {
            "A helper file is selected, not an effect: there is no preview. `studio_check` compiles the whole effects crate."
        };
        return Ok(vec![Content::text(json_text(&with_failure(json!({"helper": h, "note": note}))))]);
    }
    if let Some(w) = &snap.waiting {
        return Ok(vec![Content::text(json_text(&with_failure(json!({"waiting": w, "note": "The effect is a draft: its file is empty. Write it, then run `studio_check`."}))))]);
    }
    Ok(vec![Content::text(json_text(&snap))])
}

/// The state once nothing is in flight (the file read, the effect built, the frames rendered). An effect that is
/// open but fails to build is settled too: the caller reads the failure from it.
fn settle(state: &dyn StudioState, limits: &Limits, cancel: &CancelToken) -> Result<Snapshot, String> {
    let deadline = Instant::now() + limits.settle;
    loop {
        let snap = state.snapshot()?;
        if let Some(e) = &snap.elsewhere {
            return Err(e.note.clone());
        }
        if snap.build.settled() {
            return Ok(snap);
        }
        if cancel.is_cancelled() {
            return Err("Cancelled while waiting for the build.".into());
        }
        if Instant::now() >= deadline {
            return Err(format!("Still building after {} s. Call studio_check again, or look at the Output panel in Studio.", limits.settle.as_secs()));
        }
        std::thread::sleep(limits.poll);
    }
}

fn check_tool(state: &dyn StudioState, limits: &Limits, cancel: &CancelToken) -> Out {
    let mut first = state.snapshot()?;
    // a helper is compiled only once `index.rs` mounts it; an effect's preview does not read the registry, so it
    // retries only a stored failure (the cause may have been repaired in this turn). Either way: refuse only if the run fails
    if first.index_failure.is_some() || first.helper.is_some() {
        if let Err(f) = state.retry_index(cancel) {
            return Err(format!("Check failed: `index.rs` could not be regenerated, so the effects crate does not match the effect files and nothing was checked: {f}"));
        }
        first = state.snapshot()?;
    }
    if let Some(w) = &first.waiting {
        return Err(format!("The effect is empty: the agent has not written it yet (`{}`, {}).", w.id, w.path));
    }
    if let Some(h) = &first.helper {
        return check_helper(state, h, cancel);
    }
    let snap = settle(state, limits, cancel)?;
    let mut s = snap.build.summary();
    if snap.build.conflict {
        s += "\nThe file changed on disk while the author has unsaved edits in Studio: nothing rebuilds until they choose Reload or Keep mine, so this result may not be of your edit.";
    }
    if let Some(u) = snap.unsaved.text() {
        s += &format!("\nUnsaved in Studio: {u}.");
    }
    Ok(vec![Content::text(s)])
}

/// Previews of a helper's users `studio_check` builds besides the crate check (each is a cargo build of its own).
const USER_PREVIEWS: usize = 5;

/// `studio_check` with a helper file selected: `cargo check` of the whole effects crate decides (the helper map is
/// syntactic and does not know every effect that breaks). Then the previews of the first few users are built, one
/// by one; a user that is gone is reported by itself and the others go on.
fn check_helper(state: &dyn StudioState, helper: &HelperView, cancel: &CancelToken) -> Out {
    let crate_build = state.check_crate(cancel)?;
    let mut failed = usize::from(crate_build.status != BuildStatus::Ok);
    let mut lines = Vec::new();
    if let Some(e) = &helper.error {
        failed = failed.max(1);
        lines.push(format!("{} does not parse: {e}", helper.path));
    }
    let mut users = helper.users();
    if helper.error.is_some() {
        for u in &helper.last_users {
            if !users.contains(&u.as_str()) {
                users.push(u);
            }
        }
    }
    let mut user_lines = Vec::new();
    let mut user_failed = 0;
    let mut failed_ids: Vec<&str> = Vec::new();
    for id in users.iter().take(USER_PREVIEWS) {
        if cancel.is_cancelled() {
            return Err("Cancelled while building the effects that use the helper.".into());
        }
        match state.check_effect(id, cancel) {
            Ok(b) => {
                if b.status != BuildStatus::Ok {
                    user_failed += 1;
                    failed_ids.push(id);
                }
                user_lines.push(format!("{id}: {}", b.summary()));
            }
            Err(_) if cancel.is_cancelled() => return Err("Cancelled while building the effects that use the helper.".into()),
            Err(why) => {
                user_failed += 1;
                failed_ids.push(id);
                user_lines.push(format!("{id}: could not be built: {why}"));
            }
        }
    }
    let cmd = "`cargo check` of the whole effects crate";
    let head = match crate_build.status {
        BuildStatus::Ok => {
            let mut s = format!("{cmd} passed{}.", crate_build.build_ms.map(|ms| format!(" in {:.1} s", ms / 1000.0)).unwrap_or_default());
            if !failed_ids.is_empty() {
                failed = failed.max(1);
                s += &format!(" The crate compiles; the preview of {} does not build; most likely an import form Studio's preview does not support: see the supported import forms in the agent prompt and the skill.", failed_ids.join(", "));
            }
            s
        }
        _ => {
            let mut s = format!("{cmd} failed.");
            for l in crate_build.summary().lines().skip(1) {
                s += &format!("\n{l}");
            }
            if let Some(m) = &crate_build.message {
                s += &format!("\n  {m}");
            }
            s
        }
    };
    let verdict = if failed == 0 { "Check ok" } else { "Check failed" };
    let mut out = format!("{verdict}: {head}");
    for l in &lines {
        out += &format!("\n{l}");
    }
    if !users.is_empty() {
        let note = if helper.error.is_some() { "that used the helper before it broke" } else { "that use the helper" };
        out += &format!("\nPreviews of the effects {note} ({} of {} built, {user_failed} failed):", user_lines.len(), users.len());
        for l in &user_lines {
            out += &format!("\n{l}");
        }
    } else if helper.error.is_none() {
        out += "\nNo effect uses the helper file, as far as Studio can tell.";
    }
    Ok(vec![Content::text(out)])
}

fn open_tool(state: &dyn StudioState, limits: &Limits, args: &Value, cancel: &CancelToken) -> Out {
    let id = arg_str(args, "id")?.ok_or("`id` is required, for example `fire/torch`.")?;
    let ids = state.effect_ids()?;
    if !ids.iter().any(|i| i == id) {
        let near = near_ids(&ids, id, 8);
        return Err(if near.is_empty() {
            format!("There is no effect `{id}`. An effect you just wrote is found once its file exists.")
        } else {
            format!("There is no effect `{id}`. Closest: {}.", near.join(", "))
        });
    }
    state.open(id)?;
    let snap = settle(state, limits, cancel)?;
    Ok(vec![Content::text(format!("Opened {id}. {}\n\n{}", snap.build.summary(), json_text(&snap)))])
}

/// The ids that share words with `wanted`, the ones sharing most first.
fn near_ids(ids: &[String], wanted: &str, limit: usize) -> Vec<String> {
    let terms: Vec<&str> = wanted.split(|c: char| !c.is_alphanumeric()).filter(|t| t.len() >= 2).collect();
    let mut scored: Vec<(usize, &String)> = ids.iter().map(|id| (terms.iter().filter(|t| crate::catalog::matches(id, t)).count(), id)).filter(|(n, _)| *n > 0).collect();
    scored.sort_by_key(|a| std::cmp::Reverse(a.0));
    scored.into_iter().take(limit).map(|(_, id)| id.clone()).collect()
}

fn playhead(snap: &Snapshot) -> Content {
    Content::text(json_text(&json!({"frame": snap.frame, "frame_count": snap.frame_count, "playing": snap.playing, "speed": snap.speed, "repeat": snap.repeat})))
}

fn seek_tool(state: &dyn StudioState, args: &Value) -> Out {
    let frame = arg_uint(args, "frame")?.ok_or("`frame` is required.")? as usize;
    let snap = state.snapshot()?;
    open_effect(&snap)?;
    if frame >= snap.frame_count {
        return Err(format!("Frame {frame} is outside the clip: it has {} frames (0..={}).", snap.frame_count, snap.frame_count.saturating_sub(1)));
    }
    state.seek(frame)?;
    Ok(vec![playhead(&state.snapshot()?)])
}

fn play_tool(state: &dyn StudioState, args: &Value) -> Out {
    let req = PlayRequest { playing: arg_bool(args, "playing")?, speed: arg_f64(args, "speed")?, repeat: arg_bool(args, "repeat")? };
    if req == PlayRequest::default() {
        return Err("Pass at least one of `playing`, `speed` and `repeat`.".into());
    }
    if let Some(s) = req.speed.filter(|s| !(0.25..=4.0).contains(s)) {
        return Err(format!("`speed` {s} is outside 0.25..=4."));
    }
    open_effect(&state.snapshot()?)?;
    state.play(&req)?;
    Ok(vec![playhead(&state.snapshot()?)])
}

fn open_effect(snap: &Snapshot) -> Result<&EffectInfo, String> {
    if let Some(h) = &snap.helper {
        return Err(format!("No effect is open: the author has the helper file `{}` selected. Open an effect with `studio_open` first.", h.path));
    }
    if let Some(w) = &snap.waiting {
        return Err(format!("The effect is empty: the agent has not written it yet (`{}`, {}).", w.id, w.path));
    }
    snap.effect.as_ref().ok_or_else(|| "No effect is open. Open one with `studio_open`.".to_string())
}

// ---- studio_set

fn set_tool(state: &dyn StudioState, args: &Value) -> Out {
    let req = parse_set(&state.snapshot()?, args)?;
    let out = state.set(&req)?;
    let asked: Map<String, Value> = req.options.iter().cloned().collect();
    let applied: Map<String, Value> = out.applied.iter().cloned().collect();
    let adjusted: Map<String, Value> = applied.iter().filter(|(k, v)| asked.get(*k).is_some_and(|a| !same_value(a, v))).map(|(k, v)| (k.clone(), json!({"asked": asked[k], "applied": v}))).collect();
    let mut r = Map::new();
    r.insert("applied".into(), Value::Object(applied));
    if !adjusted.is_empty() {
        r.insert("adjusted".into(), Value::Object(adjusted));
    }
    if let Some(seed) = out.seed {
        r.insert("seed".into(), seed.into());
    }
    r.insert("differs_from_file".into(), json!(out.differs));
    r.insert("saved".into(), json!(matches!(out.saved, Some(Saved::Written(_)))));
    if let Some(Saved::Written(Some(entry))) = out.saved {
        r.insert("history_entry".into(), entry.into());
    }
    r.insert(
        "note".into(),
        match out.saved {
            Some(Saved::Written(_)) => "Written into the effect file.",
            Some(Saved::Nothing) => "Nothing was pending, so the file is unchanged.",
            None if out.differs.is_empty() => "The preview shows the file's values.",
            None => "Pending in Studio: the file is unchanged until the author saves.",
        }
        .into(),
    );
    Ok(vec![Content::text(json_text(&r))])
}

/// The request of a `studio_set` call, with every key and value checked against the open effect's options.
fn parse_set(snap: &Snapshot, args: &Value) -> Result<SetRequest, String> {
    let obj = args.as_object().ok_or("The arguments must be an object.")?;
    if let Some(k) = obj.keys().find(|k| !["options", "seed", "reset", "persist"].contains(&k.as_str())) {
        return Err(format!("Unknown argument `{k}`: studio_set takes `options`, `seed`, `reset` and `persist`."));
    }
    open_effect(snap)?;
    let valid = || snap.options.iter().filter(|o| o.kind != OptionKind::Other).map(|o| o.key.as_str()).collect::<Vec<_>>().join(", ");
    let key_of = |k: &str| -> Result<&OptionInfo, String> {
        if k == "seed" {
            return Err("`seed` is the preview's seed, not an option: pass it as the `seed` argument.".into());
        }
        snap.option(k).ok_or_else(|| format!("The effect has no option `{k}`. Options: {}.", valid()))
    };
    let mut req = SetRequest { persist: arg_bool(args, "persist")?.unwrap_or(false), ..SetRequest::default() };
    if let Some(o) = obj.get("options") {
        let o = o.as_object().ok_or("`options` must be an object of option key to value.")?;
        for (k, v) in o {
            check_value(key_of(k)?, v)?;
            req.options.push((k.clone(), v.clone()));
        }
    }
    if let Some(s) = arg_uint(args, "seed")? {
        if !(1..=9999).contains(&s) {
            return Err(format!("`seed` {s} is outside 1..=9999."));
        }
        req.seed = Some(s as u32);
    }
    req.reset = match obj.get("reset") {
        None | Some(Value::Bool(false)) | Some(Value::Null) => Reset::No,
        Some(Value::Bool(true)) => Reset::All,
        Some(Value::Array(keys)) => {
            let mut v = Vec::new();
            for k in keys {
                let k = k.as_str().ok_or("`reset` must be true or a list of option keys.")?;
                key_of(k)?;
                v.push(k.to_string());
            }
            Reset::Keys(v)
        }
        Some(_) => return Err("`reset` must be true or a list of option keys.".into()),
    };
    if req.options.is_empty() && req.seed.is_none() && req.reset == Reset::No && !req.persist {
        return Err("Nothing to do: pass `options`, `seed`, `reset` or `persist`.".into());
    }
    Ok(req)
}

fn check_value(o: &OptionInfo, v: &Value) -> Result<(), String> {
    let bad = |want: &str| Err(format!("Option `{}` is {want}; got {v}.", o.key));
    let colour = |s: &Value| s.as_str().is_some_and(|s| parse_color(s).is_some());
    match o.kind {
        OptionKind::Number if v.is_number() => Ok(()),
        OptionKind::Number => bad("a number"),
        OptionKind::Integer if v.as_f64().is_some_and(|n| n.fract() == 0.0) => Ok(()),
        OptionKind::Integer => bad("a whole number"),
        OptionKind::Bool if v.is_boolean() => Ok(()),
        OptionKind::Bool => bad("a boolean"),
        OptionKind::Color if colour(v) => Ok(()),
        OptionKind::Color => bad("a colour like \"#ff8800\""),
        OptionKind::Colors if v.as_array().is_some_and(|a| !a.is_empty() && a.iter().all(colour)) => Ok(()),
        OptionKind::Colors => bad("a non-empty array of colours like [\"#102\", \"#ff8800\"]"),
        OptionKind::Text if v.is_string() => Ok(()),
        OptionKind::Text => bad("text"),
        OptionKind::Other => Err(format!("Option `{}` holds a structure Studio cannot set; edit the file.", o.key)),
    }
}

/// Values the same up to what a control does to them: numbers to rounding noise, colours to case.
fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64().zip(y.as_f64()).is_some_and(|(x, y)| (x - y).abs() < 1e-9),
        (Value::String(x), Value::String(y)) => x.eq_ignore_ascii_case(y),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same_value(x, y)),
        _ => a == b,
    }
}

// ---- studio_frames

fn frames_tool(state: &dyn StudioState, limits: &Limits, args: &Value, cancel: &CancelToken) -> Out {
    let obj = args.as_object().ok_or("The arguments must be an object.")?;
    if let Some(k) = obj.keys().find(|k| !["frames", "spread", "planes", "backdrop", "zoom"].contains(&k.as_str())) {
        return Err(format!("Unknown argument `{k}`: studio_frames takes `frames`, `spread`, `planes`, `backdrop` and `zoom`."));
    }
    let frames_arg = match obj.get("frames") {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) => Some(a.iter().map(|f| f.as_u64().map(|f| f as usize).ok_or_else(|| format!("`frames` holds {f}: frame indices are whole numbers from 0."))).collect::<Result<Vec<_>, _>>()?),
        Some(_) => return Err("`frames` must be an array of frame indices.".into()),
    };
    let spread = arg_uint(args, "spread")?;
    if frames_arg.is_some() && spread.is_some() {
        return Err("Pass `frames` or `spread`, not both.".into());
    }
    let plane_names = match obj.get("planes") {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) => Some(a.iter().map(|p| p.as_str().map(str::to_string).ok_or_else(|| format!("`planes` holds {p}: plane names are strings."))).collect::<Result<Vec<_>, _>>()?),
        Some(_) => return Err("`planes` must be an array of plane names.".into()),
    };
    let zoom = match arg_uint(args, "zoom")? {
        None => None,
        Some(z) if (1..=u64::from(MAX_ZOOM)).contains(&z) => Some(z as usize),
        Some(z) => return Err(format!("`zoom` {z} is outside 1..={MAX_ZOOM}.")),
    };
    let backdrop = arg_str(args, "backdrop")?;
    if let Some(b) = backdrop.filter(|b| !backdrops().contains(b)) {
        return Err(format!("Unknown backdrop `{b}`. Backdrops: {}.", backdrops().join(", ")));
    }

    let snap = settle(state, limits, cancel)?;
    let effect = open_effect(&snap)?;
    if !matches!(snap.build.status, BuildStatus::Ok) {
        return Err(format!("There is nothing to show: {}", snap.build.summary()));
    }
    let frames = pick_frames(&snap, frames_arg, spread)?;
    let offered = &snap.view.planes;
    let mut planes = Vec::new();
    for name in plane_names.unwrap_or_else(|| vec![Plane::Composite.name().to_string()]) {
        let p = Plane::from_name(&name).ok_or_else(|| format!("Unknown plane `{name}`. Planes: {}.", Plane::ALL.map(Plane::name).join(", ")))?;
        if !offered.iter().any(|o| o == p.name()) {
            return Err(format!("This effect drew nothing on the `{name}` layer. Planes it offers: {}.", offered.join(", ")));
        }
        if !planes.contains(&p) {
            planes.push(p);
        }
    }
    let count = frames.len() * planes.len();
    if count > MAX_IMAGES {
        return Err(format!("{count} pictures asked ({} frames x {} planes): at most {MAX_IMAGES} per call. Ask for fewer frames or planes, or call again for the rest.", frames.len(), planes.len()));
    }

    let deadline = Instant::now() + limits.capture;
    let shots = state.capture(&CaptureRequest { frames: frames.clone(), planes: planes.clone(), backdrop: backdrop.map(str::to_string) }, deadline, cancel)?;
    let first = shots.first().ok_or("The runner delivered no frames.")?;
    let (w, h) = (first.w, first.h);
    let z = pick_zoom(w, h, shots.len(), zoom)?;
    let mut note = format!("{} pictures of {} (canvas {w}x{h} art px, zoom {z}, so {}x{} px each).", shots.len(), effect.id, w * z, h * z);
    if let Some(asked) = zoom.filter(|&a| a > z) {
        note += &format!(" Zoom {asked} was lowered to {z} to stay within {MAX_SIDE} px per side and {} megapixels in total.", MAX_PIXELS / 1_000_000);
    }
    if let Some(u) = snap.unsaved.text() {
        note += &format!(" The preview includes the author's unsaved changes ({u}).");
    }
    let mut out = vec![Content::text(note)];
    for s in &shots {
        let pnm = upscale_pnm(&s.rgba, s.w, s.h, z);
        let png = png_from_pnm(&pnm).ok_or("Could not encode a frame.")?;
        out.push(Content::text(format!("frame {} of {}, {}", s.frame, snap.frame_count, s.plane.name())));
        out.push(Content::Image { mime_type: "image/png".into(), data: STANDARD.encode(png) });
    }
    Ok(out)
}

/// The frames to show: those asked for, `spread` frames over the clip, or the one at the playhead.
fn pick_frames(snap: &Snapshot, frames: Option<Vec<usize>>, spread: Option<u64>) -> Result<Vec<usize>, String> {
    let n = snap.frame_count;
    let mut out = Vec::new();
    let mut add = |f: usize| {
        if !out.contains(&f) {
            out.push(f);
        }
    };
    match (frames, spread) {
        (Some(list), _) => {
            if list.is_empty() {
                return Err("`frames` is empty.".into());
            }
            for f in list {
                if f >= n {
                    return Err(format!("Frame {f} is outside the clip: it has {n} frames (0..={}).", n.saturating_sub(1)));
                }
                add(f);
            }
        }
        (None, Some(k)) => {
            let k = (k as usize).min(n);
            match k {
                0 => return Err("`spread` is at least 1.".into()),
                1 => add(n.saturating_sub(1) / 2),
                _ => (0..k).for_each(|i| add((i * (n - 1) + (k - 1) / 2) / (k - 1))),
            }
        }
        (None, None) => add(snap.frame.min(n.saturating_sub(1))),
    }
    Ok(out)
}

/// The zoom to render `count` pictures of `w` x `h` at: the one asked for, lowered to what the limits allow; without
/// one the picture aims at `DEFAULT_SIDE` px.
fn pick_zoom(w: usize, h: usize, count: usize, asked: Option<usize>) -> Result<usize, String> {
    let (w, h, count) = (w.max(1), h.max(1), count.max(1));
    let area = count * w * h;
    if area > MAX_PIXELS {
        return Err(format!("{count} pictures of {w}x{h} px are over the {} megapixel limit even unzoomed: ask for fewer frames or planes.", MAX_PIXELS / 1_000_000));
    }
    let by_side = (MAX_SIDE / w.max(h)).max(1);
    let by_total = ((MAX_PIXELS / area) as f64).sqrt() as usize;
    let cap = by_side.min(by_total).clamp(1, MAX_ZOOM as usize);
    let want = asked.unwrap_or_else(|| (DEFAULT_SIDE / w.max(h)).clamp(1, 8));
    Ok(want.min(cap))
}

// ---- arguments

fn arg<'a>(args: &'a Value, key: &str) -> Option<&'a Value> {
    args.get(key).filter(|v| !v.is_null())
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    arg(args, key).map(|v| v.as_str().ok_or_else(|| format!("`{key}` must be a string."))).transpose()
}

fn arg_bool(args: &Value, key: &str) -> Result<Option<bool>, String> {
    arg(args, key).map(|v| v.as_bool().ok_or_else(|| format!("`{key}` must be true or false."))).transpose()
}

fn arg_f64(args: &Value, key: &str) -> Result<Option<f64>, String> {
    arg(args, key).map(|v| v.as_f64().ok_or_else(|| format!("`{key}` must be a number."))).transpose()
}

fn arg_uint(args: &Value, key: &str) -> Result<Option<u64>, String> {
    arg(args, key).map(|v| v.as_u64().ok_or_else(|| format!("`{key}` must be a whole number from 0."))).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    #[test]
    fn the_prompt_in_the_pixelfx_repository_keeps_its_passages_and_adds_the_index_and_helper_rules() {
        let want = include_str!("agent_prompt.md")
            .replace("@SKILL@", "`skills/pixelfx/SKILL.md`")
            .replace("@NEW@", "The author asks Studio for a new effect: Studio writes an empty placeholder file and starts your turn, and you write the effect into that file. Never run `pixelfx new` for it; run the index command below afterwards.")
            .replace("@LINT@", "`studio_check` only says the file compiles and renders: the preview is a plain `cargo build` of a separate crate, which runs no clippy, and the repository's lint rules (`[workspace.lints]` in `Cargo.toml`) do not apply to it. The repository keeps `cargo clippy -p pixelfx-effects --all-targets -- -D warnings` clean (it takes a few seconds and builds only that crate). When the effect looks right, and again after any later edit of its file, run exactly that from the repository root and fix every lint it reports in the files you wrote, in the code, not with `#[allow]`; a lint fix must not change a pixel. If `cargo clippy` is not installed, say so in your answer instead of skipping it silently.")
            .replace("@INDEX@", "After you create, delete or move any effect or `_lib.rs`, run `pixelfx index` and then `cargo check -p pixelfx-effects` from the project root: `studio_check` only builds the preview, which does not read `index.rs`, so a missing registry entry or an unmounted `_lib.rs` would go unnoticed until the game builds.");
        let got = agent_prompt(&Project::pixelfx(Path::new("/repo")));
        assert_eq!(got, want);
        assert!(!got.contains('@'));
        for rule in ["at least two effects use it", "Never merge similar helpers of different `_lib.rs` files on your own initiative", "always proposed to the author first", "pub use super::super::lib_::*;", "nearest folder that contains both"] {
            assert!(got.contains(rule), "{rule}");
        }
    }

    #[test]
    fn the_prompt_in_a_game_names_its_effects_the_skill_and_the_index_command() {
        let mut project = crate::testutil::game_project(Path::new("/g/rust"), true);
        project.cli_home = "/home/pixelfx".into();
        let got = agent_prompt(&project);
        assert!(got.contains("`/home/pixelfx/skills/pixelfx/SKILL.md`"));
        assert!(got.contains("`fx/src/fx/<folder>/<name>.rs`"));
        assert!(got.contains(&format!("PIXELFX_FX_DIR={} /home/pixelfx/target/release/pixelfx index", project.fx_dir.display())));
        assert!(got.contains("`cargo check -p game-fx`"), "{got}");
        assert!(!got.contains('@') && !got.contains("[workspace.lints]") && !got.contains("do not create or delete"));
    }

    #[test]
    fn the_index_command_quotes_a_root_with_a_space_and_a_quote() {
        let mut project = crate::testutil::game_project(Path::new("/home/me/My Game's/rust"), true);
        project.cli_home = "/home/pixelfx".into();
        let cmd = index_command(&project);
        assert!(cmd.starts_with("PIXELFX_FX_DIR='/home/me/My Game'\\''s/rust/fx/src/fx' /home/pixelfx/target/release/pixelfx index"), "{cmd}");
    }

    /// A Studio with a scripted state: the snapshot it reports, what it records of the calls.
    struct Fake {
        snap: Mutex<Snapshot>,
        /// The first `n` snapshots read say the build is still going.
        building_for: AtomicUsize,
        calls: Mutex<Vec<String>>,
        shot_size: (usize, usize),
        set_outcome: Mutex<SetOutcome>,
        refuse_open: Option<&'static str>,
        /// What the crate check reports: empty is a pass.
        crate_errors: Mutex<Vec<Diag>>,
        /// Why the index command still fails (`None`: it succeeds); what `retry_index` runs against.
        index_cause: Mutex<Option<String>>,
    }

    fn option(key: &str, kind: OptionKind, value: Value) -> OptionInfo {
        OptionInfo { key: key.into(), kind, default: value.clone(), value, changed: false }
    }

    fn snap() -> Snapshot {
        Snapshot {
            effect: Some(EffectInfo { id: "fire/torch".into(), path: "crates/pixelfx-effects/src/fx/fire/torch.rs".into() }),
            frame: 5,
            frame_count: 24,
            fps: 12.0,
            speed: 1.0,
            repeat: true,
            canvas: Some([16, 20]),
            view: View { plane: "composite".into(), planes: vec!["composite".into(), "base".into(), "light".into()], backdrop: "dark".into(), zoom: None, seed: Some(7) },
            options: vec![
                option("n", OptionKind::Integer, json!(12)),
                option("f", OptionKind::Number, json!(0.5)),
                option("glow", OptionKind::Bool, json!(true)),
                option("tint", OptionKind::Color, json!("#ff8800")),
                option("ramp", OptionKind::Colors, json!(["#000", "#fff"])),
                option("label", OptionKind::Text, json!("hi")),
                option("table", OptionKind::Other, json!({"a": 1})),
            ],
            build: Build { status: BuildStatus::Ok, build_ms: Some(1500.0), render_ms: Some(40.0), layers: vec!["base".into(), "light".into()], ..Build::default() },
            ..Snapshot::default()
        }
    }

    impl Fake {
        fn new() -> Fake {
            Fake { snap: Mutex::new(snap()), building_for: AtomicUsize::new(0), calls: Mutex::new(Vec::new()), shot_size: (16, 20), set_outcome: Mutex::new(SetOutcome::default()), refuse_open: None, crate_errors: Mutex::new(Vec::new()), index_cause: Mutex::new(None) }
        }
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
        fn log(&self, s: String) {
            self.calls.lock().unwrap().push(s);
        }
    }

    impl StudioState for Fake {
        fn snapshot(&self) -> Result<Snapshot, String> {
            let mut s = self.snap.lock().unwrap().clone();
            if self.building_for.load(Ordering::SeqCst) > 0 {
                self.building_for.fetch_sub(1, Ordering::SeqCst);
                s.build.status = BuildStatus::Building;
            }
            Ok(s)
        }
        fn capture(&self, req: &CaptureRequest, _deadline: Instant, _cancel: &CancelToken) -> Result<Vec<Shot>, String> {
            self.log(format!("capture {:?} {:?} {:?}", req.frames, req.planes.iter().map(|p| p.name()).collect::<Vec<_>>(), req.backdrop));
            let (w, h) = self.shot_size;
            Ok(req.frames.iter().flat_map(|&f| req.planes.iter().map(move |&p| Shot { frame: f, plane: p, w, h, rgba: vec![200; w * h * 4] })).collect())
        }
        fn set(&self, req: &SetRequest) -> Result<SetOutcome, String> {
            self.log(format!("set {req:?}"));
            Ok(self.set_outcome.lock().unwrap().clone())
        }
        fn open(&self, id: &str) -> Result<(), String> {
            if let Some(why) = self.refuse_open {
                return Err(why.into());
            }
            self.log(format!("open {id}"));
            self.snap.lock().unwrap().effect.as_mut().unwrap().id = id.into();
            Ok(())
        }
        fn effect_ids(&self) -> Result<Vec<String>, String> {
            Ok(["fire/torch", "fire/fire-tornado", "ice/frost-nova", "ice/frost-torch"].map(String::from).to_vec())
        }
        fn seek(&self, frame: usize) -> Result<(), String> {
            self.log(format!("seek {frame}"));
            let mut s = self.snap.lock().unwrap();
            s.frame = frame;
            s.playing = false;
            Ok(())
        }
        fn play(&self, req: &PlayRequest) -> Result<(), String> {
            self.log(format!("play {req:?}"));
            let mut s = self.snap.lock().unwrap();
            s.playing = req.playing.unwrap_or(s.playing);
            s.speed = req.speed.unwrap_or(s.speed);
            Ok(())
        }
        fn check_effect(&self, id: &str, _cancel: &CancelToken) -> Result<Build, String> {
            self.log(format!("check {id}"));
            if id.contains("gone") {
                return Err(format!("There is no effect `{id}`."));
            }
            Ok(if id.contains("broken") { Build { status: BuildStatus::Failed, errors: vec![Diag { file: Some("x.rs".into()), line: 3, column: 1, message: "bad".into() }], ..Build::default() } } else { Build { status: BuildStatus::Ok, ..Build::default() } })
        }
        fn retry_index(&self, _cancel: &CancelToken) -> Result<(), String> {
            self.log("index".into());
            let cause = self.index_cause.lock().unwrap().clone();
            self.snap.lock().unwrap().index_failure = cause.clone();
            cause.map_or(Ok(()), Err)
        }
        fn check_crate(&self, _cancel: &CancelToken) -> Result<Build, String> {
            self.log("crate".into());
            let errors = self.crate_errors.lock().unwrap().clone();
            Ok(Build { status: if errors.is_empty() { BuildStatus::Ok } else { BuildStatus::Failed }, errors, ..Build::default() })
        }
    }

    fn quick() -> Limits {
        Limits { poll: Duration::from_millis(2), settle: Duration::from_millis(150), capture: Duration::from_secs(5) }
    }

    fn call(fake: &Fake, name: &str, args: Value) -> HostToolResult {
        handle(fake, &quick(), name, &args, &CancelToken::default())
    }

    fn text(r: &HostToolResult) -> String {
        r.content.iter().filter_map(|c| if let Content::Text { text } = c { Some(text.as_str()) } else { None }).collect::<Vec<_>>().join("\n")
    }

    fn images(r: &HostToolResult) -> Vec<Vec<u8>> {
        r.content.iter().filter_map(|c| if let Content::Image { data, .. } = c { Some(STANDARD.decode(data).unwrap()) } else { None }).collect()
    }

    fn png_size(png: &[u8]) -> (u32, u32) {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        (u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap()))
    }

    #[test]
    fn every_registered_tool_is_served() {
        let fake = Fake::new();
        for d in definitions() {
            let r = call(&fake, &d.name, json!({}));
            assert!(!text(&r).starts_with("Unknown tool"), "{} is registered but not served", d.name);
            assert_eq!(d.load_mode, Some(LoadMode::Essential));
        }
        assert!(call(&fake, "studio_nothing", json!({})).is_error);
    }

    #[test]
    fn state_reports_options_with_defaults_the_build_and_what_is_unsaved() {
        let fake = Fake::new();
        {
            let mut s = fake.snap.lock().unwrap();
            s.options[0].value = json!(7);
            s.options[0].changed = true;
            s.unsaved.options = vec!["n".into()];
        }
        let r = call(&fake, STATE, json!({}));
        assert!(!r.is_error);
        let v: Value = serde_json::from_str(&text(&r)).unwrap();
        assert_eq!(v["effect"]["id"], "fire/torch");
        assert_eq!((v["frame"].as_u64(), v["frame_count"].as_u64()), (Some(5), Some(24)));
        assert_eq!(v["options"][0], json!({"key":"n","kind":"integer","value":7,"default":12,"changed":true}));
        assert_eq!(v["options"][1]["kind"], "number");
        assert_eq!(v["build"]["status"], "ok");
        assert_eq!(v["unsaved"]["options"], json!(["n"]));
    }

    #[test]
    fn the_context_header_names_the_effect_the_frame_and_what_is_unsaved() {
        let mut s = snap();
        assert_eq!(s.context_header(), "Studio context: effect fire/torch (crates/pixelfx-effects/src/fx/fire/torch.rs); frame 5 of 24; view composite on the dark backdrop; seed 7; nothing unsaved.");
        s.unsaved.options = vec!["n".into(), "f".into()];
        s.build.status = BuildStatus::Failed;
        let h = s.context_header();
        assert!(h.contains("unsaved: options n, f") && h.contains("build: failed"), "{h}");
        assert_eq!(Snapshot::default().context_header(), "Studio context: no effect is open.");
    }

    #[test]
    fn frames_returns_the_shown_frame_as_a_png_the_size_of_the_zoomed_canvas() {
        let fake = Fake::new();
        let r = call(&fake, FRAMES, json!({}));
        assert!(!r.is_error, "{}", text(&r));
        assert_eq!(fake.calls(), ["capture [5] [\"composite\"] None"]);
        let imgs = images(&r);
        assert_eq!(imgs.len(), 1);
        // a 16x20 canvas aims at about 384 px: zoom 19 is more than the 8 a default allows
        assert_eq!(png_size(&imgs[0]), (16 * 8, 20 * 8));
        assert!(text(&r).contains("frame 5 of 24, composite"), "{}", text(&r));
    }

    #[test]
    fn frames_spread_picks_evenly_spaced_frames_with_the_first_and_the_last_and_planes_multiply() {
        let fake = Fake::new();
        let r = call(&fake, FRAMES, json!({"spread": 4, "planes": ["base", "light", "base"], "backdrop": "none", "zoom": 2}));
        assert!(!r.is_error, "{}", text(&r));
        assert_eq!(fake.calls(), ["capture [0, 8, 15, 23] [\"base\", \"light\"] Some(\"none\")"]);
        let imgs = images(&r);
        assert_eq!(imgs.len(), 8);
        assert_eq!(png_size(&imgs[0]), (32, 40));
        let one = call(&fake, FRAMES, json!({"spread": 1}));
        assert!(fake.calls()[1].starts_with("capture [11]"), "{:?}", fake.calls());
        assert!(!one.is_error);
        let all = call(&fake, FRAMES, json!({"spread": 100}));
        assert!(all.is_error && text(&all).contains("at most 12"), "{}", text(&all));
    }

    #[test]
    fn frames_refuses_what_cannot_be_shown_and_says_why() {
        let fake = Fake::new();
        for (args, want) in [
            (json!({"frames": [24]}), "outside the clip"),
            (json!({"frames": []}), "empty"),
            (json!({"frames": [1], "spread": 3}), "not both"),
            (json!({"planes": ["front"]}), "Planes it offers: composite, base, light"),
            (json!({"planes": ["sideways"]}), "Unknown plane"),
            (json!({"backdrop": "mars"}), "Unknown backdrop"),
            (json!({"zoom": 0}), "outside 1..="),
            (json!({"frames": (0..13).collect::<Vec<_>>()}), "at most 12"),
            (json!({"colour": 1}), "Unknown argument"),
        ] {
            let r = call(&fake, FRAMES, args.clone());
            assert!(r.is_error && text(&r).contains(want), "{args}: {}", text(&r));
        }
        assert!(fake.calls().is_empty(), "nothing was rendered for a call that is refused");
        fake.snap.lock().unwrap().build = Build { status: BuildStatus::Failed, errors: vec![Diag { file: Some("torch.rs".into()), line: 41, column: 9, message: "cannot find value `x`".into() }], ..Build::default() };
        let r = call(&fake, FRAMES, json!({}));
        assert!(r.is_error && text(&r).contains("torch.rs:41:9: cannot find value `x`"), "{}", text(&r));
        fake.snap.lock().unwrap().effect = None;
        fake.snap.lock().unwrap().build = Build::default();
        let r = call(&fake, FRAMES, json!({}));
        assert!(r.is_error && text(&r).contains("studio_open"), "{}", text(&r));
    }

    fn helper_view() -> HelperView {
        let user = |id: &str, direct| HelperUser { id: id.into(), direct };
        HelperView {
            path: "fx/src/fx/fire/_lib.rs".into(),
            helpers: vec![
                HelperItem { name: "ember".into(), kind: "fn".into(), line: 3, doc: None, users: vec![user("fire/torch", true), user("fire/broken-fan", false)] },
                HelperItem { name: "SPARKS".into(), kind: "const".into(), line: 9, doc: None, users: vec![user("fire/torch", true)] },
            ],
            error: None,
            last_users: vec![],
        }
    }

    fn broken_helper() -> HelperView {
        let mut broken = helper_view();
        broken.helpers.clear();
        broken.error = Some("fire/_lib.rs:4: expected `;`".into());
        broken
    }

    #[test]
    fn a_helper_file_that_does_not_parse_is_never_called_unused() {
        let fake = Fake::new();
        let mut broken = broken_view_with_users(&["fire/torch"]);
        fake.snap.lock().unwrap().helper = Some(broken.clone());
        let h = fake.snap.lock().unwrap().context_header();
        assert!(h.contains("does not parse") && h.contains("fire/_lib.rs:4") && h.contains("used by fire/torch") && !h.contains("none") && !h.contains("no effect uses it"), "{h}");
        broken.last_users.clear();
        fake.snap.lock().unwrap().helper = Some(broken);
        let h = fake.snap.lock().unwrap().context_header();
        assert!(h.contains("does not parse") && h.contains("unknown") && !h.contains("no effect uses it"), "{h}");
        let t = text(&call(&fake, STATE, json!({})));
        assert!(t.contains("does not parse") && t.contains("expected"), "{t}");
    }

    fn broken_view_with_users(users: &[&str]) -> HelperView {
        let mut v = broken_helper();
        v.last_users = users.iter().map(|s| s.to_string()).collect();
        v
    }

    #[test]
    fn a_helper_file_that_does_not_parse_fails_the_check_and_still_checks_the_known_users() {
        let fake = Fake::new();
        fake.snap.lock().unwrap().helper = Some(broken_helper());
        let r = call(&fake, CHECK, json!({}));
        assert!(text(&r).starts_with("Check failed") && text(&r).contains("does not parse") && text(&r).contains("fire/_lib.rs:4"), "{}", text(&r));
        // a user that was renamed or deleted since is reported by itself, the others are still checked
        fake.snap.lock().unwrap().helper = Some(broken_view_with_users(&["fire/gone", "fire/torch"]));
        let t = text(&call(&fake, CHECK, json!({})));
        assert!(t.starts_with("Check failed") && t.contains("fire/gone: could not be built") && t.contains("fire/torch: Build ok") && t.contains("fire/_lib.rs:4"), "{t}");
    }

    #[test]
    fn a_cancelled_helper_check_stops_instead_of_reporting_a_user_as_gone() {
        let fake = Fake::new();
        fake.snap.lock().unwrap().helper = Some(broken_view_with_users(&["fire/gone"]));
        let cancel = CancelToken::default();
        cancel.cancel();
        let r = handle(&fake, &quick(), CHECK, &json!({}), &cancel);
        assert!(r.is_error && text(&r).contains("Cancelled"), "{}", text(&r));
    }

    #[test]
    fn a_helper_check_is_decided_by_the_crate_check_even_when_no_user_is_known() {
        let fake = Fake::new();
        {
            let mut s = fake.snap.lock().unwrap();
            s.effect = None;
            let mut h = helper_view();
            h.helpers.clear();
            s.helper = Some(h);
        }
        // an effect the map does not know about breaks: the crate check says so
        *fake.crate_errors.lock().unwrap() = vec![Diag { file: Some("fx/ice/frost.rs".into()), line: 7, column: 2, message: "cannot find function `ember`".into() }];
        let t = text(&call(&fake, CHECK, json!({})));
        assert!(t.starts_with("Check failed") && t.contains("fx/ice/frost.rs:7:2: cannot find function `ember`"), "{t}");
        fake.crate_errors.lock().unwrap().clear();
        let t = text(&call(&fake, CHECK, json!({})));
        assert!(t.starts_with("Check ok") && t.contains("No effect uses"), "{t}");
        assert_eq!(fake.calls(), ["index", "crate", "index", "crate"]);
    }

    #[test]
    fn a_game_without_a_library_target_is_checked_by_package() {
        let mut project = crate::testutil::game_project(Path::new("/g/rust"), false);
        project.cli_home = "/home/pixelfx".into();
        assert!(agent_prompt(&project).contains("`cargo check -p game-fx`"));
    }

    #[test]
    fn with_a_helper_or_a_pending_effect_selected_the_preview_tools_refuse() {
        let fake = Fake::new();
        {
            let mut s = fake.snap.lock().unwrap();
            s.effect = None;
            s.helper = Some(helper_view());
        }
        for (name, args) in [(FRAMES, json!({})), (SET, json!({"seed": 3})), (SEEK, json!({"frame": 0})), (PLAY, json!({"playing": true}))] {
            let r = call(&fake, name, args);
            assert!(r.is_error && text(&r).starts_with("No effect is open") && text(&r).contains("fire/_lib.rs"), "{name}: {}", text(&r));
        }
        {
            let mut s = fake.snap.lock().unwrap();
            s.helper = None;
            s.waiting = Some(Waiting { id: "fire/new".into(), path: "fx/src/fx/fire/new.rs".into() });
        }
        for (name, args) in [(FRAMES, json!({})), (SET, json!({"seed": 3})), (SEEK, json!({"frame": 0})), (PLAY, json!({"playing": true})), (CHECK, json!({}))] {
            let r = call(&fake, name, args);
            assert!(r.is_error && text(&r).starts_with("The effect is empty: the agent has not written it yet") && text(&r).contains("fire/new"), "{name}: {}", text(&r));
        }
        let r = call(&fake, STATE, json!({}));
        assert!(!r.is_error && text(&r).contains("fx/src/fx/fire/new.rs"), "{}", text(&r));
        assert!(fake.calls().is_empty());
    }

    #[test]
    fn state_with_a_helper_selected_lists_its_helpers_and_users() {
        let fake = Fake::new();
        {
            let mut s = fake.snap.lock().unwrap();
            s.effect = None;
            s.helper = Some(helper_view());
        }
        let t = text(&call(&fake, STATE, json!({})));
        assert!(t.contains("\"ember\"") && t.contains("\"SPARKS\"") && t.contains("fire/broken-fan"), "{t}");
        let ctx = fake.snap.lock().unwrap().context_header();
        assert!(ctx.contains("helper file fx/src/fx/fire/_lib.rs") && ctx.contains("used by fire/torch, fire/broken-fan"), "{ctx}");
    }

    #[test]
    fn check_with_a_helper_selected_builds_every_user_once_and_reports_each() {
        let fake = Fake::new();
        {
            let mut s = fake.snap.lock().unwrap();
            s.effect = None;
            s.helper = Some(helper_view());
        }
        let r = call(&fake, CHECK, json!({}));
        let t = text(&r);
        assert!(!r.is_error, "{t}");
        assert_eq!(fake.calls(), ["index", "crate", "check fire/torch", "check fire/broken-fan"]);
        assert!(t.starts_with("Check failed") && t.contains("The crate compiles; the preview of fire/broken-fan does not build; most likely an import form") && t.contains("2 of 2 built, 1 failed") && t.contains("fire/broken-fan:") && t.contains("x.rs:3:1: bad"), "{t}");
        fake.snap.lock().unwrap().helper.as_mut().unwrap().helpers.clear();
        assert!(text(&call(&fake, CHECK, json!({}))).contains("No effect uses"));
    }

    #[test]
    fn a_zoom_over_the_limits_is_lowered_and_the_text_says_so() {
        // 100x100 art: 1024 px per side allows zoom 10
        assert_eq!(pick_zoom(100, 100, 1, Some(30)).unwrap(), 10);
        // twelve of them are 12 MP at zoom 10: the 8 MP total allows 8
        assert_eq!(pick_zoom(100, 100, 12, Some(30)).unwrap(), 8);
        // nothing asked: about 384 px on the long side, at most 8
        assert_eq!(pick_zoom(100, 100, 1, None).unwrap(), 3);
        assert_eq!(pick_zoom(16, 16, 1, None).unwrap(), 8);
        // an effect bigger than the side limit is still shown at zoom 1
        assert_eq!(pick_zoom(1500, 900, 1, Some(4)).unwrap(), 1);
        assert!(pick_zoom(3000, 3000, 1, None).is_err(), "9 MP at zoom 1 is over the total");

        let fake = Fake { shot_size: (100, 100), ..Fake::new() };
        let r = call(&fake, FRAMES, json!({"frames": [0, 1, 2], "zoom": 30}));
        assert!(!r.is_error);
        assert!(text(&r).contains("Zoom 30 was lowered to 10"), "{}", text(&r));
        assert_eq!(png_size(&images(&r)[0]), (1000, 1000));
    }

    #[test]
    fn frames_waits_for_the_build_and_gives_up_when_cancelled_or_out_of_time() {
        let fake = Fake::new();
        fake.building_for.store(5, Ordering::SeqCst);
        let r = call(&fake, FRAMES, json!({}));
        assert!(!r.is_error && fake.calls().len() == 1, "{}", text(&r));

        let fake = Fake::new();
        fake.building_for.store(usize::MAX / 2, Ordering::SeqCst);
        let cancel = CancelToken::default();
        let c = cancel.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            c.cancel();
        });
        let start = Instant::now();
        let r = handle(&fake, &Limits { settle: Duration::from_secs(30), ..quick() }, FRAMES, &json!({}), &cancel);
        t.join().unwrap();
        assert!(r.is_error && text(&r).contains("Cancelled"), "{}", text(&r));
        assert!(start.elapsed() < Duration::from_secs(5));

        let r = call(&fake, CHECK, json!({}));
        assert!(r.is_error && text(&r).contains("Still building"), "{}", text(&r));
        assert!(fake.calls().is_empty());
    }

    #[test]
    fn check_reports_the_build_a_panic_and_a_file_that_is_ahead() {
        let fake = Fake::new();
        let r = call(&fake, CHECK, json!({}));
        assert!(!r.is_error);
        assert_eq!(text(&r), "Build ok (1.5 s). Rendered in 40 ms, layers drawn: base, light.");

        // an edit the watcher has not reported yet is waited for, not reported as the old build
        fake.snap.lock().unwrap().build.reload_pending = true;
        let r = call(&fake, CHECK, json!({}));
        assert!(r.is_error && text(&r).contains("Still building"), "{}", text(&r));
        fake.snap.lock().unwrap().build.reload_pending = false;

        {
            let mut s = fake.snap.lock().unwrap();
            s.build = Build { status: BuildStatus::Panic, message: Some("index out of bounds".into()), location: Some("torch.rs:30:5".into()), ..Build::default() };
            s.unsaved.options = vec!["n".into()];
        }
        let r = call(&fake, CHECK, json!({}));
        assert!(!r.is_error, "a failed build is a report, not a failed call");
        assert_eq!(text(&r), "The effect panicked at torch.rs:30:5: index out of bounds\nUnsaved in Studio: options n.");
    }

    #[test]
    fn set_checks_keys_and_kinds_before_it_touches_the_preview() {
        let fake = Fake::new();
        for (args, want) in [
            (json!({"options": {"nope": 1}}), "no option `nope`. Options: n, f, glow, tint, ramp, label"),
            (json!({"options": {"n": 7.5}}), "whole number"),
            (json!({"options": {"n": "7"}}), "whole number"),
            (json!({"options": {"f": "x"}}), "a number"),
            (json!({"options": {"glow": 1}}), "a boolean"),
            (json!({"options": {"tint": "orange"}}), "a colour"),
            (json!({"options": {"ramp": []}}), "non-empty array of colours"),
            (json!({"options": {"label": 3}}), "text"),
            (json!({"options": {"table": 1}}), "cannot set"),
            (json!({"options": {"seed": 3}}), "`seed` argument"),
            (json!({"seed": 0}), "outside 1..=9999"),
            (json!({"reset": ["zzz"]}), "no option `zzz`"),
            (json!({"reset": 3}), "true or a list"),
            (json!({}), "Nothing to do"),
            (json!({"persist": "yes"}), "true or false"),
            (json!({"colour": 1}), "Unknown argument"),
        ] {
            let r = call(&fake, SET, args.clone());
            assert!(r.is_error && text(&r).contains(want), "{args}: {}", text(&r));
        }
        assert!(fake.calls().is_empty());
    }

    #[test]
    fn set_passes_the_request_on_and_says_what_was_applied_and_what_was_adjusted() {
        let fake = Fake::new();
        *fake.set_outcome.lock().unwrap() = SetOutcome { applied: vec![("f".into(), json!(0.95)), ("tint".into(), json!("#aa00bb"))], differs: vec!["f".into(), "tint".into()], seed: Some(4), saved: None };
        let r = call(&fake, SET, json!({"options": {"f": 0.93, "tint": "#AA00BB"}, "seed": 4, "reset": ["n"]}));
        assert!(!r.is_error, "{}", text(&r));
        let calls = fake.calls();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].contains("seed: Some(4)") && calls[0].contains("Keys([\"n\"])") && calls[0].contains("persist: false"), "{}", calls[0]);
        let v: Value = serde_json::from_str(&text(&r)).unwrap();
        assert_eq!(v["applied"]["f"], 0.95);
        assert_eq!(v["adjusted"], json!({"f": {"asked": 0.93, "applied": 0.95}}), "a colour only changed case: not an adjustment");
        assert_eq!(v["differs_from_file"], json!(["f", "tint"]));
        assert_eq!(v["saved"], false);
        assert!(v["history_entry"].is_null());
        assert!(v["note"].as_str().unwrap().contains("the file is unchanged"));
    }

    #[test]
    fn persist_is_one_request_that_reports_the_history_entry() {
        let fake = Fake::new();
        *fake.set_outcome.lock().unwrap() = SetOutcome { applied: vec![("n".into(), json!(7))], differs: vec![], seed: None, saved: Some(Saved::Written(Some(3))) };
        let r = call(&fake, SET, json!({"options": {"n": 7}, "persist": true}));
        assert!(!r.is_error);
        assert_eq!(fake.calls().iter().filter(|c| c.contains("persist: true")).count(), 1);
        let v: Value = serde_json::from_str(&text(&r)).unwrap();
        assert_eq!((v["saved"].as_bool(), v["history_entry"].as_u64()), (Some(true), Some(3)));
        let r = call(&fake, SET, json!({"persist": true}));
        assert!(!r.is_error, "persist alone saves what is pending");
        let r = call(&fake, SET, json!({"reset": true}));
        assert!(!r.is_error);
        assert!(fake.calls()[2].contains("reset: All"), "{:?}", fake.calls());
    }

    #[test]
    fn open_suggests_the_nearest_ids_for_an_unknown_one_and_returns_the_state_after_the_build() {
        let fake = Fake::new();
        let r = call(&fake, OPEN, json!({"id": "fire/torche"}));
        assert!(r.is_error);
        assert!(text(&r).contains("fire/torch") && text(&r).contains("Closest"), "{}", text(&r));
        let r = call(&fake, OPEN, json!({"id": "water/zzzz"}));
        assert!(r.is_error && text(&r).contains("just wrote"), "{}", text(&r));
        let r = call(&fake, OPEN, json!({}));
        assert!(r.is_error && text(&r).contains("`id` is required"));
        assert!(fake.calls().is_empty());

        fake.building_for.store(3, Ordering::SeqCst);
        let r = call(&fake, OPEN, json!({"id": "ice/frost-nova"}));
        assert!(!r.is_error, "{}", text(&r));
        assert!(text(&r).starts_with("Opened ice/frost-nova. Build ok"), "{}", text(&r));
        assert!(text(&r).contains("\"id\": \"ice/frost-nova\""));
    }

    #[test]
    fn open_passes_the_apps_refusal_on_untouched() {
        let fake = Fake { refuse_open: Some("fire/torch has unsaved edits: ask the author to save or discard them."), ..Fake::new() };
        let r = call(&fake, OPEN, json!({"id": "ice/frost-nova"}));
        assert!(r.is_error);
        assert_eq!(text(&r), "fire/torch has unsaved edits: ask the author to save or discard them.");
    }

    #[test]
    fn seek_and_play_move_the_playhead_and_return_it() {
        let fake = Fake::new();
        let r = call(&fake, SEEK, json!({"frame": 9}));
        let v: Value = serde_json::from_str(&text(&r)).unwrap();
        assert_eq!((v["frame"].as_u64(), v["playing"].as_bool()), (Some(9), Some(false)));
        let r = call(&fake, SEEK, json!({"frame": 24}));
        assert!(r.is_error && text(&r).contains("0..=23"), "{}", text(&r));
        let r = call(&fake, PLAY, json!({"playing": true, "speed": 2}));
        let v: Value = serde_json::from_str(&text(&r)).unwrap();
        assert_eq!((v["playing"].as_bool(), v["speed"].as_f64()), (Some(true), Some(2.0)));
        assert!(call(&fake, PLAY, json!({})).is_error);
        assert!(call(&fake, PLAY, json!({"speed": 9})).is_error);
        assert_eq!(fake.calls().len(), 2, "the refused calls did nothing");
    }

    #[test]
    fn while_an_index_run_has_failed_no_check_passes_and_the_header_and_state_say_so() {
        let fake = Fake::new();
        let why = "the pixelfx binary was not found, then run `PIXELFX_FX_DIR=/g/fx/src/fx /p/target/release/pixelfx index`";
        let ok = text(&call(&fake, CHECK, json!({})));
        assert!(ok.starts_with("Build ok"), "{ok}");
        fake.snap.lock().unwrap().index_failure = Some(why.into());
        *fake.index_cause.lock().unwrap() = Some(why.into());
        let r = call(&fake, CHECK, json!({}));
        assert!(r.is_error && text(&r).contains(why), "{}", text(&r));
        // a helper check too: the crate check never even runs
        {
            let mut s = fake.snap.lock().unwrap();
            s.effect = None;
            s.helper = Some(helper_view());
        }
        let r = call(&fake, CHECK, json!({}));
        assert!(r.is_error && text(&r).contains(why), "{}", text(&r));
        assert_eq!(fake.calls(), ["index", "index"], "only the index command ran, nothing was checked");
        let h = fake.snap.lock().unwrap().context_header();
        assert!(h.contains(why), "{h}");
        assert!(text(&call(&fake, STATE, json!({}))).contains("PIXELFX_FX_DIR="));
        // the agent removes the cause in the same turn: the check reruns the index and passes
        *fake.index_cause.lock().unwrap() = None;
        fake.snap.lock().unwrap().index_failure = Some(why.into());
        let r = call(&fake, CHECK, json!({}));
        assert!(!r.is_error, "{}", text(&r));
        assert!(fake.snap.lock().unwrap().index_failure.is_none());
        // a fresh failure replaces the stored text
        fake.snap.lock().unwrap().index_failure = Some(why.into());
        *fake.index_cause.lock().unwrap() = Some("another clash".into());
        let r = call(&fake, CHECK, json!({}));
        assert!(r.is_error && text(&r).contains("another clash") && !text(&r).contains(why), "{}", text(&r));
        *fake.index_cause.lock().unwrap() = None;
        assert!(!call(&fake, CHECK, json!({})).is_error);
        assert!(!fake.snap.lock().unwrap().context_header().contains("Index not regenerated"));
    }

    #[test]
    fn a_helper_check_runs_the_index_first_and_a_failing_crate_is_not_ok() {
        let fake = Fake::new();
        {
            let mut s = fake.snap.lock().unwrap();
            s.effect = None;
            s.helper = Some(helper_view());
        }
        *fake.crate_errors.lock().unwrap() = vec![Diag { file: Some("fx/fire/_lib.rs".into()), line: 2, column: 1, message: "mismatched types".into() }];
        let t = text(&call(&fake, CHECK, json!({})));
        assert!(t.starts_with("Check failed") && t.contains("mismatched types"), "{t}");
        assert_eq!(&fake.calls()[..2], ["index", "crate"], "the registry is regenerated before the crate is checked");
        // the index cannot run: nothing is checked
        *fake.index_cause.lock().unwrap() = Some("no CLI".into());
        let n = fake.calls().len();
        let r = call(&fake, CHECK, json!({}));
        assert!(r.is_error && text(&r).contains("nothing was checked: no CLI"), "{}", text(&r));
        assert_eq!(fake.calls()[n..], ["index"]);
    }
}
