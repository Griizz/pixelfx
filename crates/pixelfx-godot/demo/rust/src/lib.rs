//! The pixelfx-godot demo: a throwaway smoke and measurement harness, not maintained API.
//!
//! `main.tscn` holds one `Demo` node. It creates the four layer parents a game would (Back, Base, Front, Light under
//! its own canvas item, z-indexed in that order), registers them as a target set, owns the `FxServer` and drives one
//! of five workloads chosen by the user arguments after `--`:
//!
//! - `--smoke`: 30 attachments over the four demo effects with varied looks, every look changed twice, plays spawned,
//!   moved and stopped; quits after 600 frames.
//! - `--burst=N`: 3 s of steady load (40 live plays), then N attachments change look in one game frame (N distinct
//!   looks over the four effects, colours and sizes), then 9 s more.
//! - `--storm=N`: `small-explosion` plays over 8 looks, ramped up over one effect duration to about N live, then held
//!   at about N for 10 s. With `--churn=L` the 8 looks are a window that moves along a pool of L looks, one look every
//!   [`CHURN_STEP`] s and wrapping, so released looks age out and come back; the hold then lasts two pool cycles.
//! - `--volley=N`: free-angle projectile plays over 6 looks (three projectile effects, two looks each), ramped up
//!   over [`VOLLEY_RAMP`] s to about N live, then held at about N for 10 s.
//! - `--showcase=ID`: one effect of the library (`fire/torch`, `explosions/nuke`, ...) on its default look, one play
//!   per `--emit-scales` entry (default: one play on the server's emit scale), spawned at the end of `--hold`; for
//!   screenshots of the glow.
//! - `--placements`: a static grid of the demo's own probe effect (asymmetric, every frame numbered): each quarter
//!   turn with and without mirroring, as frames and as strips in all four directions, free angles, modulated and
//!   overlapping plays. Runs until `--frames`; for comparing the drawing path's pixels between builds.
//!
//! Options: `--glow=off` (HDR 2D and the WorldEnvironment's glow off, to measure what they cost), `--emit-scale=X`
//! (`FxConfig::emit_scale`), `--vram-budget=MiB`, `--workers=N`, `--art-px=X`, `--out=PATH` (CSV, default `user://demo.csv`), `--frames=N` (cap),
//! `--shot=FRAME:PATH` (PNG of the viewport), `--hold=N` (no workload for the first N game frames, so the looks bake
//! before the first spawn; with Godot's `--fixed-fps` the frames after are then the same on every run).
//! Every game frame writes one CSV row. At exit it prints `pixelfx-demo: errors=E warnings=W skipped_short=S skipped_short_total=T` and
//! quits with 1 if an error was logged, or under `--workers=2` if a short effect skipped a frame (in `--burst`, only
//! frames skipped from the burst on count; start-up skips before it are outside the two-worker gate).

use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use godot::classes::rendering_server::{ViewportRenderInfo as Info, ViewportRenderInfoType as InfoType};
use godot::classes::image::Format;
use godot::classes::{CanvasModulate, Gradient, GradientTexture2D, PointLight2D, ILogger, INode2D, Image, Logger, Node2D, Os, ProjectSettings, RenderingServer, ScriptBacktrace, WorldEnvironment};
use godot::obj::GodotClass;
use godot::obj::EngineEnum;
use godot::prelude::*;
use pixelfx::core::fx::Placements;
use pixelfx::core::js::{self, Json};
use pixelfx::core::{Effect, Layer, Meta, Opts, Painter};
use pixelfx_godot::{FxConfig, FxServer, FxStats, Handle, PlayId, Placement, Rotation, TargetSetId};

struct DemoExtension;

#[gdextension]
unsafe impl ExtensionLibrary for DemoExtension {}

// ---------------------------------------------------------------------------------------------------------------
// Error detection

static ERRORS: AtomicU64 = AtomicU64::new(0);
static WARNINGS: AtomicU64 = AtomicU64::new(0);

/// Counts every error and warning Godot logs. Godot calls loggers from any thread, so the counts are atomics.
#[derive(GodotClass)]
#[class(base = Logger, init)]
struct ErrorCounter {
    base: Base<Logger>,
}

#[godot_api]
impl ILogger for ErrorCounter {
    #[allow(clippy::too_many_arguments)]
    fn log_error(
        &mut self,
        _function: GString,
        _file: GString,
        _line: i32,
        _code: GString,
        _rationale: GString,
        _editor_notify: bool,
        error_type: i32,
        _script_backtraces: Array<Gd<godot::classes::ScriptBacktrace>>,
    ) {
        if error_type == godot::classes::logger::ErrorType::WARNING.ord() {
            WARNINGS.fetch_add(1, Ordering::Relaxed);
        } else {
            ERRORS.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn log_message(&mut self, _message: GString, error: bool) {
        // `printerr` and friends: meant for stderr, so treated as an error.
        if error {
            ERRORS.fetch_add(1, Ordering::Relaxed);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Arguments

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Smoke,
    Burst(usize),
    Storm(usize),
    Volley(usize),
    Placements,
    /// `--mixed=N`: about N live plays of all four demo effects.
    Mixed(usize),
    /// `--showcase=ID`: the effect is `Args::showcase`.
    Showcase,
}

#[derive(Debug)]
struct Args {
    mode: Mode,
    vram_budget_mib: Option<u64>,
    workers: Option<usize>,
    art_px: Option<f32>,
    out: String,
    frames: Option<u64>,
    hold: u64,
    /// `--churn=L`: the storm's pool of looks.
    churn: Option<usize>,
    /// `(frame, path)`: save the viewport as PNG at that game frame.
    shots: Vec<(u64, String)>,
    /// `--showcase`: the effect id.
    showcase: String,
    /// `--emit-scales`: one showcase play per entry, with that emit scale.
    emit_scales: Vec<f32>,
    /// `--emit-scale`: `FxConfig::emit_scale`.
    emit_scale: Option<f32>,
    /// `--glow=off`: no HDR 2D, no glow.
    glow: bool,
    /// `--modulate=R,G,B`: a `CanvasModulate` of that colour.
    modulate: Option<[f32; 3]>,
    /// `--point-light=X,Y`: a `PointLight2D` at that canvas position.
    point_light: Option<[f32; 2]>,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut parsed = Args {
        mode: Mode::Smoke,
        vram_budget_mib: None,
        workers: None,
        art_px: None,
        out: "user://demo.csv".into(),
        frames: None,
        hold: 0,
        churn: None,
        shots: Vec::new(),
        showcase: String::new(),
        emit_scales: Vec::new(),
        emit_scale: None,
        glow: true,
        modulate: None,
        point_light: None,
    };
    fn num<T: std::str::FromStr>(key: &str, v: &str) -> Result<T, String> {
        v.parse().map_err(|_| format!("{key}: not a number: {v}"))
    }
    for arg in args {
        let (key, value) = match arg.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (arg.as_str(), None),
        };
        match (key, value) {
            ("--smoke", None) => parsed.mode = Mode::Smoke,
            ("--burst", Some(v)) => parsed.mode = Mode::Burst(num(key, v)?),
            ("--storm", Some(v)) => parsed.mode = Mode::Storm(num(key, v)?),
            ("--volley", Some(v)) => parsed.mode = Mode::Volley(num(key, v)?),
            ("--placements", None) => parsed.mode = Mode::Placements,
            ("--mixed", Some(v)) => parsed.mode = Mode::Mixed(num(key, v)?),
            ("--modulate", Some(v)) => {
                let c: Vec<f32> = v.split(',').map(|s| num(key, s)).collect::<Result<_, _>>()?;
                parsed.modulate = Some(c.try_into().map_err(|_| format!("--modulate needs R,G,B: {v}"))?);
            }
            ("--point-light", Some(v)) => {
                let c: Vec<f32> = v.split(',').map(|s| num(key, s)).collect::<Result<_, _>>()?;
                parsed.point_light = Some(c.try_into().map_err(|_| format!("--point-light needs X,Y: {v}"))?);
            }
            ("--showcase", Some(v)) => {
                parsed.mode = Mode::Showcase;
                parsed.showcase = v.to_string();
            }
            ("--emit-scales", Some(v)) => {
                parsed.emit_scales = v.split(',').map(|s| num(key, s)).collect::<Result<_, _>>()?;
            }
            ("--emit-scale", Some(v)) => parsed.emit_scale = Some(num(key, v)?),
            ("--glow", Some("on")) => parsed.glow = true,
            ("--glow", Some("off")) => parsed.glow = false,
            ("--art-px", Some(v)) => parsed.art_px = Some(num(key, v)?),
            ("--vram-budget", Some(v)) => parsed.vram_budget_mib = Some(num(key, v)?),
            ("--workers", Some(v)) => parsed.workers = Some(num(key, v)?),
            ("--out", Some(v)) => parsed.out = v.to_string(),
            ("--frames", Some(v)) => parsed.frames = Some(num(key, v)?),
            ("--hold", Some(v)) => parsed.hold = num(key, v)?,
            ("--churn", Some(v)) => parsed.churn = Some(num(key, v)?),
            ("--shot", Some(v)) => {
                let (frame, path) = v.split_once(':').ok_or_else(|| format!("--shot needs FRAME:PATH: {v}"))?;
                parsed.shots.push((num(key, frame)?, path.to_string()));
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    if let Mode::Burst(n) = parsed.mode
        && n == 0
    {
        return Err("--burst needs N > 0".into());
    }
    if let Some(pool) = parsed.churn {
        if !matches!(parsed.mode, Mode::Storm(_)) {
            return Err("--churn needs --storm".into());
        }
        if !(STORM_LOOKS..=56).contains(&pool) {
            return Err(format!("--churn needs {STORM_LOOKS} <= L <= 56 (distinct looks): {pool}"));
        }
    }
    Ok(parsed)
}

// ---------------------------------------------------------------------------------------------------------------
// Effects and looks

/// The four demo effects (design item 23).
const EFFECTS: [&str; 4] =
    ["explosions/small-explosion", "projectiles/bullet-tracer", "projectiles/laser-bolt", "projectiles/plasma-shot"];
const EXPLOSION: usize = 0;
/// The storm's live looks: attachments `0..8`, starting on looks `0..8`.
const STORM_LOOKS: usize = 8;
/// `--churn`: game seconds between two moves of the storm's look window. A look stays in the window for 8 steps (16 s),
/// its plays then finish within one effect duration (5.4 s), so about 8 + 5.4 / 2 ≈ 11 looks are pinned, and a
/// released look returns after L steps (2L s).
const CHURN_STEP: f64 = 2.0;
/// `--volley`: the looks of each projectile effect, and the seconds the live count ramps up over.
const VOLLEY_LOOKS: usize = 2;
const VOLLEY_RAMP: f64 = 1.0;

/// Colour ramps for looks, dark to light; each is resampled to the effect's own ramp length.
const PALETTES: [[&str; 6]; 8] = [
    ["#4a1712", "#c9281f", "#f2561d", "#ffc23d", "#fff3a6", "#ffffff"], // fire
    ["#0b1a3c", "#1d3f8a", "#2f7bd6", "#6cc3ff", "#c4ecff", "#ffffff"], // ice
    ["#14061f", "#3b0f5c", "#6a1fa0", "#a24be0", "#dca6ff", "#ffffff"], // void
    ["#061a0c", "#0f4a1c", "#1f8a2a", "#5fd03a", "#c8ff8a", "#ffffff"], // toxic
    ["#2a1a04", "#6a4a0c", "#b0821a", "#e8c040", "#fff0a0", "#ffffff"], // gold
    ["#1a0408", "#4a0a14", "#8a1424", "#d02a3a", "#ff8a94", "#ffffff"], // blood
    ["#04141f", "#0a3a5a", "#1a7aa0", "#3ad0e0", "#b0fff8", "#ffffff"], // electric
    ["#1f0614", "#5a0f3a", "#a01f6a", "#e04ba2", "#ffa6dc", "#ffffff"], // pink
];

/// Look `k` of effect `e`: palette `k % 8` and a size that changes with every `k`, so looks are distinct for
/// `k < 56` (`k % 8` with `k % 7`) and for any `k` within one palette cycle.
fn look(e: usize, k: usize) -> Opts {
    let mut o = Opts::new();
    let ramp: Vec<Json> = PALETTES[k % PALETTES.len()].iter().map(|&c| Json::from(c)).collect();
    o.set("palette", ramp);
    let s = (k % 7) as f64;
    match e {
        EXPLOSION => o.set("size", 0.7 + 0.1 * s),
        1 => o.set("length", 80.0 + 12.0 * s),
        2 => o.set("length", 24.0 + 6.0 * s),
        _ => o.set("size", 4.0 + s),
    };
    o
}

fn effect(e: usize) -> &'static Effect {
    pixelfx_effects::fx::get(EFFECTS[e]).unwrap_or_else(|| panic!("no effect {}", EFFECTS[e]))
}

/// `--placements`: the probe's look `hue` (0 or 1, two sheet sets).
fn probe_look(hue: usize) -> Opts {
    let mut o = Opts::new();
    o.set("hue", hue as f64);
    o
}

/// The `--placements` probe: a 24×16 frame with no symmetry (an "F", a corner mark, a translucent patch, an empty
/// last column with one pixel in it, a light off-centre) and the frame number in binary, so a wrong flip, turn, crop
/// or frame shows. Loops 60 frames; frames and strips, at any angle.
fn probe(p: &mut Painter<'_>, t: f64, o: &Opts) {
    // Colours are 0xAABBGGRR.
    let f = js::round(t * 30.0) as u32;
    let bg = if o.num("hue") == 0.0 { 0xff50_352a } else { 0xff2a_3050 };
    p.rect(-6.0, -10.0, 23.0, 16.0, bg, 1.0);
    p.px(17.0, 5.0, 0xffff_40ff);
    p.rect(-4.0, -8.0, 2.0, 12.0, 0xfff0_f0f0, 1.0);
    p.rect(-2.0, -8.0, 8.0, 2.0, 0xfff0_f0f0, 1.0);
    p.rect(-2.0, -3.0, 5.0, 2.0, 0xfff0_f0f0, 1.0);
    p.rect(14.0, -10.0, 3.0, 3.0, 0xff30_30ff, 1.0);
    p.rect(8.0, -6.0, 4.0, 5.0, 0x80a0_d030, 1.0);
    for b in 0..6 {
        let c = if f >> b & 1 == 1 { 0xff40_e0ff } else { 0xff40_4040 };
        p.rect(6.0 + 2.0 * f64::from(b), 2.0, 2.0, 2.0, c, 1.0);
    }
    p.on(Layer::Light);
    for (x, k) in [(11.0, 0.3), (12.0, 0.8), (13.0, 0.5)] {
        p.light(x, -4.0, 0xff40_a0ff, k);
        p.light(x, -3.0, 0xff40_a0ff, k * 0.5);
    }
}

static PROBE: Effect = Effect {
    meta: Meta {
        name: "demo/placement-probe",
        canvas: pixelfx::fixed!(size: [24.0, 16.0], origin: [6.0, 10.0]),
        duration: 2.0,
        loop_: true,
        options: r#"{ "hue": 0 }"#,
        placements: Placements::FRAME.union(Placements::STRIP),
        free_angle: true,
        ..Meta::DEFAULT
    },
    draw: Some(probe),
    ..Effect::EMPTY
};

/// `--placements`: `(look, placement)` in spawn order, in canvas units (laid out for art px up to 3).
fn probe_grid() -> Vec<(usize, Placement)> {
    let v = Vector2::new;
    let mut grid = Vec::new();
    // Frames: every quarter turn, plain and mirrored.
    for i in 0..8 {
        let mut p = Placement::frame(v(80.0 + 150.0 * i as f32, 90.0)).rotated(Rotation::Quarter(i as u8 / 2));
        if i % 2 == 1 {
            p = p.mirrored();
        }
        grid.push((i % 2, p));
    }
    // Strips 120 units long: right, down, left, up, each plain and mirrored (across the line).
    for k in 0..8 {
        let x = 60.0 + 150.0 * k as f32;
        let (from, to) = match k / 2 {
            0 => (v(x, 330.0), v(x + 120.0, 330.0)),
            1 => (v(x, 270.0), v(x, 390.0)),
            2 => (v(x + 120.0, 330.0), v(x, 330.0)),
            _ => (v(x, 390.0), v(x, 270.0)),
        };
        let mut p = Placement::strip(from, to);
        if k % 2 == 1 {
            p = p.mirrored();
        }
        grid.push(((k + 1) % 2, p));
    }
    let tint = Color::from_rgba(1.0, 0.6, 0.4, 0.75);
    grid.extend([
        // Free angles: a frame, a mirrored frame, a diagonal strip and a tinted one.
        (0, Placement::frame(v(80.0, 560.0)).rotated(Rotation::Free(0.5))),
        (1, Placement::frame(v(230.0, 560.0)).rotated(Rotation::Free(-2.0)).mirrored()),
        (0, Placement::strip(v(330.0, 500.0), v(450.0, 620.0))),
        (1, Placement::frame(v(560.0, 560.0)).rotated(Rotation::Quarter(1)).modulated(tint)),
        // Overlaps: two plays of one look (the later on top), then two of different looks.
        (0, Placement::frame(v(700.0, 560.0))),
        (0, Placement::frame(v(720.0, 570.0)).mirrored()),
        (1, Placement::frame(v(860.0, 560.0))),
        (0, Placement::frame(v(880.0, 570.0))),
        (1, Placement::strip(v(1000.0, 520.0), v(1180.0, 600.0)).mirrored().modulated(tint)),
    ]);
    // A fan of free-angle frames of one look, every third mirrored and every fourth tinted: one run of more than
    // `MIN_ARRAY` regions, so a separate render thread records it as a triangle array.
    for i in 0..20 {
        let mut p = Placement::frame(v(60.0 + 60.0 * i as f32, 670.0)).rotated(Rotation::Free(0.1 + 0.33 * i as f32));
        if i % 3 == 2 {
            p = p.mirrored();
        }
        if i % 4 == 3 {
            p = p.modulated(tint);
        }
        grid.push((0, p));
    }
    grid
}

/// `--placements`: game frames between two spawns. More than one effect frame at 160 fps (5.3 game frames), so
/// every play shows a different frame.
const PROBE_STEP: u64 = 6;

/// xorshift32: deterministic placements without a dependency.
#[derive(Default)]
struct Rand(u32);

impl Rand {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f32) as usize).min(n - 1)
    }
}

const W: f32 = 1280.0;
const H: f32 = 720.0;

/// A flying projectile play: moved every frame, stopped when its time is up.
struct Shot {
    id: PlayId,
    pos: Vector2,
    vel: Vector2,
    angle: f32,
    stop_at: f64,
}

struct Attachment {
    handle: Handle,
    effect: usize,
}

// ---------------------------------------------------------------------------------------------------------------
// The demo node

#[derive(GodotClass)]
#[class(base = Node2D, init)]
struct Demo {
    base: Base<Node2D>,
    args: Option<Args>,
    fx: Option<FxServer>,
    set: Option<TargetSetId>,
    /// The canvas items the demo made (the four layer parents, then the ground), freed at release.
    parents: Vec<Rid>,
    logger: Option<Gd<ErrorCounter>>,
    csv: Option<BufWriter<File>>,
    attachments: Vec<Attachment>,
    /// `--placements`: the probe's two looks.
    probes: Vec<Handle>,
    shots: Vec<Shot>,
    rand: Rand,
    /// Game frames processed.
    frame: u64,
    /// Game time in seconds (sum of `delta`).
    time: f64,
    /// When the current phase started (game time).
    phase_start: f64,
    /// When the workload started (game time, after `--hold`).
    workload_start: f64,
    /// `--churn`: window moves done so far.
    churn_steps: usize,
    /// `skipped_short_frames` when the burst fired; the two-worker gate counts only skips after it.
    skipped_short_at_burst: u64,
    phase: &'static str,
    last_process: Option<Instant>,
    /// The root viewport, whose render time Godot measures for the CSV; invalid under a separate render thread, where
    /// reading it would synchronise the render thread every frame (Godot warns each time).
    #[init(val = Rid::Invalid)]
    viewport: Rid,
    done: bool,
}

#[godot_api]
impl INode2D for Demo {
    fn ready(&mut self) {
        // gdext 0.5.6 allocates a static class's id on its first `class_id()` call and asserts no id with that name
        // exists yet. `log_error` receives an `Array<Gd<ScriptBacktrace>>`; converting it reads the array's element
        // class from Godot and registers "ScriptBacktrace" dynamically, so the static `ScriptBacktrace::class_id()`
        // made later in the same conversion panics. Taking the static id first makes the dynamic lookup reuse it.
        let _ = ScriptBacktrace::class_id();
        let logger = ErrorCounter::new_gd();
        Os::singleton().add_logger(&logger);
        self.logger = Some(logger);

        let user: Vec<String> = Os::singleton().get_cmdline_user_args().as_slice().iter().map(|s| s.to_string()).collect();
        let args = match parse_args(&user) {
            Ok(a) => a,
            Err(e) => {
                godot_error!("pixelfx-demo: {e}");
                self.finish();
                return;
            }
        };

        let path = ProjectSettings::singleton().globalize_path(&args.out).to_string();
        if let Some(dir) = std::path::Path::new(&path).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match File::create(&path) {
            Ok(f) => {
                let mut w = BufWriter::new(f);
                let _ = writeln!(w, "{}", header());
                self.csv = Some(w);
            }
            Err(e) => godot_error!("pixelfx-demo: cannot write {path}: {e}"),
        }

        let mut config = FxConfig::default();
        if let Some(mib) = args.vram_budget_mib {
            config.vram_budget_bytes = mib * 1024 * 1024;
            config.baker.vram_budget_bytes = config.vram_budget_bytes;
        }
        config.baker.workers = args.workers.or(config.baker.workers);
        config.art_px = args.art_px.unwrap_or(config.art_px);
        config.emit_scale = args.emit_scale.unwrap_or(config.emit_scale);
        let mut fx = FxServer::new(config);
        if !args.glow {
            // The project turns HDR 2D on and the scene's WorldEnvironment glows; `--glow=off` is the cost baseline.
            if let Some(mut viewport) = self.base().get_viewport() {
                viewport.set_use_hdr_2d(false);
            }
            if let Some(mut env) = self.base().try_get_node_as::<WorldEnvironment>("WorldEnvironment").and_then(|w| w.get_environment()) {
                env.set_glow_enabled(false);
            }
        }

        // The game's side: a ground to draw on and the four layer parents, z-ordered Back, Base, Front, Light.
        // The ground gets an item of its own: Godot clears the node's own item whenever it redraws the node (seen once
        // in a run as the ground vanishing mid-storm).
        let own = self.base().get_canvas_item();
        let mut rs = RenderingServer::singleton();
        let ground = rs.canvas_item_create();
        rs.canvas_item_set_parent(ground, own);
        // A showcase is dark, so the bloom shows.
        let ground_colour = if args.mode == Mode::Showcase { Color::from_rgb(0.012, 0.014, 0.025) } else { Color::from_rgb(0.16, 0.15, 0.13) };
        rs.canvas_item_add_rect(ground, Rect2::new(Vector2::ZERO, Vector2::new(W, H)), ground_colour);
        let mut parents = [Rid::Invalid; 4];
        for (z, parent) in parents.iter_mut().enumerate() {
            *parent = rs.canvas_item_create();
            rs.canvas_item_set_parent(*parent, own);
            rs.canvas_item_set_z_index(*parent, z as i32 + 1);
        }
        if let Some([r, g, b]) = args.modulate {
            let mut cm = CanvasModulate::new_alloc();
            cm.set_color(Color::from_rgb(r, g, b));
            self.base_mut().add_child(&cm);
        }
        if let Some([x, y]) = args.point_light {
            let mut gradient = Gradient::new_gd();
            gradient.set_colors(&PackedColorArray::from(&[Color::WHITE, Color::from_rgba(1.0, 1.0, 1.0, 0.0)]));
            let mut texture = GradientTexture2D::new_gd();
            texture.set_gradient(&gradient);
            texture.set_fill(godot::classes::gradient_texture_2d::Fill::RADIAL);
            texture.set_fill_from(Vector2::new(0.5, 0.5));
            texture.set_fill_to(Vector2::new(1.0, 0.5));
            texture.set_width(256);
            texture.set_height(256);
            let mut light = PointLight2D::new_alloc();
            light.set_texture(&texture);
            light.set_texture_scale(3.0);
            light.set_energy(1.6);
            light.set_position(Vector2::new(x, y));
            self.base_mut().add_child(&light);
        }
        self.parents = parents.to_vec();
        self.parents.push(ground);
        let set = fx.target_set(parents);
        self.set = Some(set);
        self.fx = Some(fx);
        self.rand = Rand(0x9e37_79b9);
        if let Some(viewport) = self.base().get_viewport()
            && rs.is_on_render_thread()
        {
            self.viewport = viewport.get_viewport_rid();
            rs.viewport_set_measure_render_time(self.viewport, true);
        }

        godot_print!("pixelfx-demo: {:?} -> {path}", args);
        self.args = Some(args);
        self.setup();
    }

    fn process(&mut self, delta: f64) {
        if self.done || self.fx.is_none() {
            return;
        }
        let now = Instant::now();
        let frame_ms = self.last_process.map_or(0.0, |t| (now - t).as_secs_f64() * 1000.0);
        self.last_process = Some(now);
        self.time += delta;

        let quit = self.drive();

        let fx = self.fx.as_mut().expect("server");
        let t0 = Instant::now();
        fx.tick(delta);
        let library_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let stats = fx.stats();
        let mut rs = RenderingServer::singleton();
        let measured = self.viewport.is_valid();
        let times = Times {
            frame_ms,
            library_ms,
            render_cpu_ms: measured.then(|| rs.viewport_get_measured_render_time_cpu(self.viewport)),
            render_gpu_ms: measured.then(|| rs.viewport_get_measured_render_time_gpu(self.viewport)),
            draw_calls: measured.then(|| rs.viewport_get_render_info(self.viewport, InfoType::CANVAS, Info::DRAW_CALLS_IN_FRAME)),
        };
        let row = row(self.frame, self.phase, &times, &stats);
        if let Some(w) = self.csv.as_mut() {
            let _ = writeln!(w, "{row}");
        }
        self.frame += 1;

        if self.take_shots(self.frame - 1) {
            // The capture stalls this frame only: the next frame's frame_ms starts after it.
            self.last_process = Some(Instant::now());
        }

        let capped = self.args.as_ref().and_then(|a| a.frames).is_some_and(|n| self.frame >= n);
        if quit || capped {
            self.finish();
        }
    }

    fn exit_tree(&mut self) {
        // Closed early (window closed): still release everything and keep the CSV.
        if !self.done {
            self.release();
        }
    }
}

impl Demo {
    fn fx(&mut self) -> &mut FxServer {
        self.fx.as_mut().expect("server")
    }

    fn mode(&self) -> Mode {
        self.args.as_ref().expect("args").mode
    }

    fn attach(&mut self, e: usize, k: usize) {
        let set = self.set.expect("target set");
        match self.fx().attach(effect(e), &look(e, k), None, set) {
            Ok(handle) => self.attachments.push(Attachment { handle, effect: e }),
            Err(err) => godot_error!("pixelfx-demo: attach {} look {k}: {err:?}", EFFECTS[e]),
        }
    }

    fn set_look(&mut self, i: usize, k: usize) {
        let Attachment { handle, effect: e } = self.attachments[i];
        if let Err(err) = self.fx().set_look(handle, &look(e, k)) {
            godot_error!("pixelfx-demo: set_look {} look {k}: {err:?}", EFFECTS[e]);
        }
    }

    fn setup(&mut self) {
        match self.mode() {
            Mode::Smoke => {
                self.phase = "smoke";
                for i in 0..30 {
                    self.attach(i % 4, i / 4);
                }
            }
            Mode::Burst(n) => {
                self.phase = "steady";
                // Every attachment starts on its effect's look 0, the steady load's looks.
                for i in 0..n.max(4) {
                    self.attach(i % 4, 0);
                }
            }
            Mode::Storm(_) => {
                self.phase = "ramp";
                for k in 0..STORM_LOOKS {
                    self.attach(EXPLOSION, k);
                }
            }
            Mode::Mixed(_) => {
                self.phase = "mixed";
                for e in 0..EFFECTS.len() {
                    for k in 0..VOLLEY_LOOKS {
                        self.attach(e, k);
                    }
                }
            }
            Mode::Volley(_) => {
                self.phase = "ramp";
                for e in 1..EFFECTS.len() {
                    for k in 0..VOLLEY_LOOKS {
                        self.attach(e, k);
                    }
                }
            }
            Mode::Showcase => {
                self.phase = "showcase";
                let set = self.set.expect("target set");
                let id = self.args.as_ref().expect("args").showcase.clone();
                match pixelfx_effects::fx::get(&id) {
                    Some(fx) => match self.fx().attach(fx, &Opts::new(), None, set) {
                        Ok(handle) => self.probes.push(handle),
                        Err(err) => godot_error!("pixelfx-demo: attach {id}: {err:?}"),
                    },
                    None => godot_error!("pixelfx-demo: no effect {id}"),
                }
            }
            Mode::Placements => {
                self.phase = "placements";
                let set = self.set.expect("target set");
                for hue in 0..2 {
                    match self.fx().attach(&PROBE, &probe_look(hue), None, set) {
                        Ok(handle) => self.probes.push(handle),
                        Err(err) => godot_error!("pixelfx-demo: attach the probe look {hue}: {err:?}"),
                    }
                }
            }
        }
    }

    /// Advances the workload by one game frame; true when the run is over.
    fn drive(&mut self) -> bool {
        if self.frame < self.args.as_ref().expect("args").hold {
            self.phase_start = self.time;
            self.workload_start = self.time;
            return false;
        }
        self.move_shots();
        let elapsed = self.time - self.phase_start;
        match self.mode() {
            Mode::Smoke => {
                // Every look changes twice, all in one frame each time.
                if self.frame == 200 || self.frame == 400 {
                    let round = (self.frame / 200) as usize;
                    for i in 0..self.attachments.len() {
                        self.set_look(i, i / 4 + 8 * round);
                    }
                }
                // Detach a third and attach replacements: exercises detach with live plays.
                if self.frame == 300 {
                    for a in self.attachments.drain(..10).collect::<Vec<_>>() {
                        self.fx().detach(a.handle);
                    }
                    for i in 0..10 {
                        self.attach(i % 4, 24 + i);
                    }
                }
                if self.frame.is_multiple_of(3) {
                    let i = self.rand.below(self.attachments.len());
                    let life = 0.3 + 0.7 * f64::from(self.rand.next());
                    self.spawn(i, life);
                }
                // Stop a random flying shot early now and then.
                if self.frame.is_multiple_of(7) && !self.shots.is_empty() {
                    let s = self.rand.below(self.shots.len());
                    let shot = self.shots.swap_remove(s);
                    self.fx().stop(shot.id);
                }
                self.frame + 1 >= 600
            }
            Mode::Burst(n) => {
                if self.phase == "steady" && elapsed >= 3.0 {
                    // The burst: every attachment gets a new, distinct look in this one game frame.
                    self.skipped_short_at_burst = self.fx.as_ref().map_or(0, |fx| fx.stats().skipped_short_frames);
                    for i in 0..n {
                        self.set_look(i, 1 + i / 4);
                    }
                    self.phase = "burst";
                    self.phase_start = self.time;
                } else if self.phase == "burst" {
                    self.phase = "after";
                }
                self.keep_live(40);
                self.phase != "steady" && self.time - self.phase_start >= 9.0
            }
            Mode::Storm(n) => {
                self.churn();
                let duration = effect(EXPLOSION).meta.duration;
                let target = if self.phase == "ramp" {
                    if elapsed >= duration {
                        self.phase = "storm";
                        self.phase_start = self.time;
                    }
                    ((n as f64) * (elapsed / duration).min(1.0)).round() as usize
                } else {
                    n
                };
                self.keep_live(target);
                let churn = self.args.as_ref().expect("args").churn;
                let hold = churn.map_or(10.0, |pool| (2.0 * pool as f64 * CHURN_STEP).max(10.0));
                self.phase == "storm" && self.time - self.phase_start >= hold
            }
            Mode::Volley(n) => {
                let target = if self.phase == "ramp" {
                    if elapsed >= VOLLEY_RAMP {
                        self.phase = "volley";
                        self.phase_start = self.time;
                    }
                    ((n as f64) * (elapsed / VOLLEY_RAMP).min(1.0)).round() as usize
                } else {
                    n
                };
                self.keep_live(target);
                self.phase == "volley" && self.time - self.phase_start >= 10.0
            }
            Mode::Mixed(n) => {
                self.keep_live(n);
                false
            }
            Mode::Showcase => {
                // One play per emit scale, side by side, spawned in the first workload frame.
                if self.frame == self.args.as_ref().expect("args").hold
                    && let Some(&handle) = self.probes.first()
                {
                    let scales = self.args.as_ref().expect("args").emit_scales.clone();
                    let n = scales.len().max(1);
                    for i in 0..n {
                        let mut p = Placement::frame(Vector2::new(W * (i as f32 + 1.0) / (n as f32 + 1.0), H * 0.72));
                        if let Some(&s) = scales.get(i) {
                            p = p.emit_scaled(s);
                        }
                        if let Err(err) = self.fx().spawn(handle, p) {
                            godot_error!("pixelfx-demo: spawn the showcase play: {err:?}");
                        }
                    }
                }
                false
            }
            Mode::Placements => {
                let step = self.frame - self.args.as_ref().expect("args").hold;
                let i = (step / PROBE_STEP) as usize;
                if step.is_multiple_of(PROBE_STEP)
                    && let Some(&(look, p)) = probe_grid().get(i)
                    && let Some(&handle) = self.probes.get(look)
                    && let Err(err) = self.fx().spawn(handle, p)
                {
                    godot_error!("pixelfx-demo: spawn probe {i}: {err:?}");
                }
                false
            }
        }
    }

    /// `--churn=L`: moves the storm's window of 8 looks along the pool of L once per [`CHURN_STEP`] of workload time.
    /// Step `c` gives attachment `(c - 1) % 8` look `(c + 7) % L`, so the window is looks `c..c + 8` (mod L) and the
    /// look that left it returns L steps later. With L = 8 every look stays put.
    fn churn(&mut self) {
        let Some(pool) = self.args.as_ref().expect("args").churn else { return };
        let due = ((self.time - self.workload_start) / CHURN_STEP) as usize;
        while self.churn_steps < due {
            self.churn_steps += 1;
            let c = self.churn_steps;
            if pool > STORM_LOOKS {
                self.set_look((c - 1) % STORM_LOOKS, (c + STORM_LOOKS - 1) % pool);
            }
        }
    }

    /// Spawns plays on random attachments until about `target` plays are live.
    fn keep_live(&mut self, target: usize) {
        let live = self.fx().stats().plays;
        for _ in live..target {
            let i = self.rand.below(self.attachments.len());
            let life = 0.6 + 0.6 * f64::from(self.rand.next());
            self.spawn(i, life);
        }
    }

    /// One play on attachment `i`: an explosion at a random ground point, or a projectile flying at a random angle
    /// for `life` seconds.
    fn spawn(&mut self, i: usize, life: f64) {
        let Attachment { handle, effect: e } = self.attachments[i];
        let r = &mut self.rand;
        if e == EXPLOSION {
            let pos = Vector2::new(r.range(60.0, W - 60.0), r.range(240.0, H - 20.0));
            let mut p = Placement::frame(pos);
            if r.next() < 0.5 {
                p = p.mirrored();
            }
            if let Err(err) = self.fx().spawn(handle, p) {
                godot_error!("pixelfx-demo: spawn {}: {err:?}", EFFECTS[e]);
            }
        } else {
            let pos = Vector2::new(r.range(0.0, W), r.range(0.0, H));
            let angle = r.range(0.0, std::f32::consts::TAU);
            let speed = r.range(200.0, 600.0);
            let vel = Vector2::new(angle.cos(), angle.sin()) * speed;
            let p = Placement::frame(pos).rotated(Rotation::Free(angle));
            let stop_at = self.time + life;
            match self.fx().spawn(handle, p) {
                Ok(id) => self.shots.push(Shot { id, pos, vel, angle, stop_at }),
                Err(err) => godot_error!("pixelfx-demo: spawn {}: {err:?}", EFFECTS[e]),
            }
        }
    }

    /// Moves every flying shot along its line; stops the ones whose time is up.
    fn move_shots(&mut self) {
        let dt = self.last_dt();
        let time = self.time;
        let mut shots = std::mem::take(&mut self.shots);
        let fx = self.fx.as_mut().expect("server");
        shots.retain_mut(|s| {
            if time >= s.stop_at {
                fx.stop(s.id);
                return false;
            }
            s.pos += s.vel * dt;
            if let Err(err) = fx.place(s.id, Placement::frame(s.pos).rotated(Rotation::Free(s.angle))) {
                godot_error!("pixelfx-demo: place: {err:?}");
            }
            true
        });
        self.shots = shots;
    }

    fn last_dt(&self) -> f32 {
        self.base().get_process_delta_time() as f32
    }

    /// Saves the viewport as PNG for every `--shot` at `frame`; true when one was taken. The image is the last frame
    /// the renderer finished, i.e. the one before this `process`.
    fn take_shots(&mut self, frame: u64) -> bool {
        let paths: Vec<String> =
            self.args.as_ref().map_or(Vec::new(), |a| a.shots.iter().filter(|s| s.0 == frame).map(|s| s.1.clone()).collect());
        if paths.is_empty() {
            return false;
        }
        let image = self.base().get_viewport().and_then(|v| v.get_texture()).and_then(|t| t.get_image());
        let Some(image) = image else {
            godot_error!("pixelfx-demo: no viewport image at frame {frame}");
            return true;
        };
        let image = srgb8(image);
        for path in paths {
            let err = image.save_png(&path);
            if err != godot::global::Error::OK {
                godot_error!("pixelfx-demo: saving {path}: {err:?}");
            } else {
                godot_print!("pixelfx-demo: shot frame {frame} -> {path}");
            }
        }
        true
    }

    /// Drops the server (cancels bakes, joins workers, frees its RIDs), then the layer parents, and flushes the CSV.
    fn release(&mut self) {
        self.shots.clear();
        self.attachments.clear();
        self.fx = None;
        let mut rs = RenderingServer::singleton();
        for rid in self.parents.drain(..) {
            rs.free_rid(rid);
        }
        if let Some(mut w) = self.csv.take()
            && let Err(e) = w.flush()
        {
            godot_error!("pixelfx-demo: writing the CSV: {e}");
        }
        self.done = true;
    }

    /// Releases everything first, so errors on shutdown are counted, then prints the counts and quits.
    fn finish(&mut self) {
        let stats = self.fx.as_ref().map(|fx| fx.stats().baker);
        let total_short = self.fx.as_ref().map_or(0, |fx| fx.stats().skipped_short_frames);
        let skipped_short = total_short - self.skipped_short_at_burst;
        self.release();
        if let Some(logger) = self.logger.take() {
            Os::singleton().remove_logger(&logger);
        }
        let errors = ERRORS.load(Ordering::Relaxed);
        let warnings = WARNINGS.load(Ordering::Relaxed);
        godot_print!(
            "pixelfx-demo: errors={errors} warnings={warnings} skipped_short={skipped_short} skipped_short_total={total_short}"
        );
        if let Some(b) = stats {
            // The idle-machine gate for the drawn-rect upload cost: ms a (frame, layer) upload took on the render
            // thread (RD) or the main thread (RS), and the most a single game frame admitted.
            let per = if b.uploads == 0 { 0.0 } else { b.batch_ms_total / b.uploads as f64 };
            godot_print!(
                "pixelfx-demo: uploads={} batch_ms_total={:.3} ms_per_upload={per:.5} most_uploads_in_a_tick={} worst_batch_ms={:.3}",
                b.uploads,
                b.batch_ms_total,
                b.most_uploads_in_a_tick,
                b.worst_batch_ms
            );
        }
        let two_workers = self.args.as_ref().is_some_and(|a| a.workers == Some(2));
        let failed = errors > 0 || (two_workers && skipped_short > 0);
        self.base().get_tree().quit_ex().exit_code(i32::from(failed)).done();
    }
}

/// A viewport image as 8-bit sRGB, what a display shows. Forward+ renders HDR 2D into linear floating point, which a
/// PNG of the raw values would show too dark; Compatibility keeps its HDR buffer sRGB-encoded (Godot's GLES3 glow and
/// post pass blend and write it as sRGB, and the screen blit copies it unchanged), so encoding it again would wash
/// every mid-tone out. Values above 1.0 (what the glow is made of) clip, as they do on a display.
fn srgb8(mut image: Gd<Image>) -> Gd<Image> {
    if !matches!(image.get_format(), Format::RGBH | Format::RGBAH | Format::RGBF | Format::RGBAF) {
        return image;
    }
    let method = RenderingServer::singleton().get_current_rendering_method().to_string();
    let linear = method != "gl_compatibility";
    let (w, h) = (image.get_width(), image.get_height());
    image.convert(Format::RGBAF);
    let data = image.get_data();
    let bytes: Vec<u8> = data
        .as_slice()
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let v = f32::from_le_bytes(*f);
            if i % 4 == 3 { (v.clamp(0.0, 1.0) * 255.0).round() as u8 } else { display_byte(v, linear) }
        })
        .collect();
    Image::create_from_data(w, h, false, Format::RGBA8, &PackedByteArray::from(bytes)).unwrap_or(image)
}

/// One colour channel of an HDR 2D buffer as the byte a display shows: the buffer's value is linear (`linear`,
/// Forward+) or already sRGB-encoded (Compatibility), clipped to the displayable range.
fn display_byte(value: f32, linear: bool) -> u8 {
    let c = value.clamp(0.0, 1.0);
    let s = if !linear {
        c
    } else if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::display_byte;

    /// Mid grey is 0.5 in a Compatibility buffer and 0.2142 in a Forward+ one (ramp experiment, docs/designs/runtime-glow.md):
    /// a screenshot must show the same 128 for both.
    #[test]
    fn mid_grey_screenshots_alike_on_both_renderers() {
        assert_eq!(display_byte(0.5, false), 128);
        assert_eq!(display_byte(0.2142, true), 128);
        assert_eq!(display_byte(7.0, false), 255);
        assert_eq!(display_byte(7.0, true), 255);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// CSV

/// The demo's own measurements of one game frame. `render_cpu_ms` and `render_gpu_ms` are Godot's measured render time
/// of the root viewport (`viewport_get_measured_render_time_cpu/gpu`), as of the last frame it finished measuring;
/// `None` (an empty column) under a separate render thread.
#[derive(Default)]
struct Times {
    frame_ms: f64,
    library_ms: f64,
    render_cpu_ms: Option<f64>,
    render_gpu_ms: Option<f64>,
    /// Canvas draw calls of the root viewport's last measured frame.
    draw_calls: Option<i32>,
}

/// `(column, value)` for one game frame, in a stable order: the demo's own measurements, then every `FxStats` field.
fn columns(frame: u64, phase: &str, t: &Times, s: &FxStats) -> Vec<(&'static str, String)> {
    let b = &s.baker;
    let opt = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.4}"));
    vec![
        ("frame", frame.to_string()),
        ("phase", phase.to_string()),
        ("frame_ms", format!("{:.4}", t.frame_ms)),
        ("library_ms", format!("{:.4}", t.library_ms)),
        ("render_cpu_ms", opt(t.render_cpu_ms)),
        ("render_gpu_ms", opt(t.render_gpu_ms)),
        ("draw_calls", t.draw_calls.map_or(String::new(), |v| v.to_string())),
        ("last_batch_ms", opt(s.last_batch_ms)),
        ("last_uploads", s.last_uploads.to_string()),
        ("uploads", b.uploads.to_string()),
        ("batch_ms_total", format!("{:.4}", b.batch_ms_total)),
        ("ms_per_upload", if b.uploads == 0 { String::new() } else { format!("{:.5}", b.batch_ms_total / b.uploads as f64) }),
        ("most_uploads_in_a_tick", b.most_uploads_in_a_tick.to_string()),
        ("upload_cap_bytes", b.upload_cap_bytes.to_string()),
        ("attachments", s.attachments.to_string()),
        ("plays", s.plays.to_string()),
        ("last_tick_ms", format!("{:.4}", s.last_tick_ms)),
        ("skipped_frames", s.skipped_frames.to_string()),
        ("skipped_short_frames", s.skipped_short_frames.to_string()),
        ("resident_bytes", b.resident_bytes.to_string()),
        ("pinned_bytes", b.pinned_bytes.to_string()),
        ("in_flight_bytes", b.in_flight_bytes.to_string()),
        ("open_bakes", b.open_bakes.to_string()),
        ("cpu_atlas_bytes", b.cpu_atlas_bytes.to_string()),
        ("budget_bytes", b.budget_bytes.to_string()),
        ("queue_depth", b.queue_depth.to_string()),
        ("hits", b.hits.to_string()),
        ("misses", b.misses.to_string()),
        ("evictions", b.evictions.to_string()),
        ("rebakes_after_eviction", b.rebakes_after_eviction.to_string()),
        ("failed", b.failed.to_string()),
        ("worst_batch_ms", format!("{:.4}", b.worst_batch_ms)),
        ("wasted_bakes", b.wasted_bakes.to_string()),
        ("look_changes", b.look_changes.to_string()),
        ("route", b.route.map_or(String::new(), |r| format!("{r:?}"))),
    ]
}

fn header() -> String {
    let names: Vec<&str> = columns(0, "", &Times::default(), &FxStats::default()).into_iter().map(|(k, _)| k).collect();
    names.join(",")
}

fn row(frame: u64, phase: &str, t: &Times, s: &FxStats) -> String {
    let values: Vec<String> = columns(frame, phase, t, s).into_iter().map(|(_, v)| v).collect();
    values.join(",")
}
