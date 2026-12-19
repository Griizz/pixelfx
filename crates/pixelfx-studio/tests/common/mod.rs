//! Helpers shared by the integration tests.
#![allow(dead_code)]

use pixelfx::core::emission::layer_emit;
use pixelfx::core::fx::{composite_layers, Bg};
use pixelfx::core::painter::Layer;
use pixelfx::core::render::{canvas, RenderOpts};
use pixelfx::core::scene::backdrop;
use pixelfx::core::Bake;
use pixelfx_studio::preview::{build_preview, PreviewBuild};
use pixelfx_studio::project::Project;
use pixelfx_studio::protocol::{Plane, PlaneFrame, RenderRequest};
use pixelfx_studio::scan::EffectEntry;
use pixelfx_studio::supervisor::{Outcome, Supervisor};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

pub fn pixelfx() -> Project {
    Project::pixelfx(&repo())
}

/// False (with a message on stderr) when there is no `cargo` to build preview crates with.
pub fn have_cargo() -> bool {
    let ok = std::process::Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into())).arg("--version").output().is_ok_and(|o| o.status.success());
    if !ok {
        eprintln!("SKIPPED: `cargo` is not available, so no preview crate can be built");
    }
    ok
}

/// A fixture effect under `tests/fixtures/<name>.rs`, as the id `fixtures/<name>` with dashes.
pub fn fixture(name: &str) -> EffectEntry {
    EffectEntry { id: format!("fixtures/{}", name.replace('_', "-")), path: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(format!("{name}.rs")), lib_paths: Vec::new(), draft: false }
}

/// Build the preview of `entry`; panics with the diagnostics when it does not build.
pub fn build(entry: &EffectEntry) -> (PreviewBuild, PathBuf) {
    let b = build_preview(&pixelfx(), entry).unwrap();
    assert!(b.result.success, "{} did not build:\n{}", entry.id, b.result.diagnostics.iter().map(|d| d.rendered.as_str()).collect::<String>());
    let exe = b.result.executable.clone().expect("a bin artifact");
    (b, exe)
}

pub fn request(id: u32, order: &[usize], planes: &[Plane]) -> RenderRequest {
    RenderRequest { id, fps: None, seed: None, bg: "none".into(), order: order.to_vec(), planes: planes.to_vec(), margin: 0 }
}

/// The alpha-visible pixels of a plane as (x, y).
pub fn lit(p: &PlaneFrame) -> Vec<(usize, usize)> {
    (0..(p.w * p.h) as usize).filter(|&i| p.rgba[i * 4 + 3] != 0).map(|i| (i % p.w as usize, i / p.w as usize)).collect()
}

fn composite(bake: &Bake, bg: &[u32]) -> Vec<u8> {
    let (w, h) = bake.size();
    let mut out = vec![0u8; w * h * 4];
    composite_layers(bake.frame(), &mut out, Bg::Buf(bg), &Layer::ALL);
    out
}

pub fn plane_of(l: Layer) -> Plane {
    match l {
        Layer::Back => Plane::Back,
        Layer::Base => Plane::Base,
        Layer::Front => Plane::Front,
        Layer::Light => Plane::Light,
    }
}

/// What the registry's `Bake` yields for an effect.
pub struct Reference {
    /// Per frame the composite over the dark backdrop and each layer that holds pixels.
    pub frames: Vec<BTreeMap<Plane, Vec<u8>>>,
    pub frame_count: usize,
    pub size: (usize, usize),
}

pub fn registry(id: &str, seed: Option<f64>) -> Reference {
    let effect = pixelfx_effects::fx::get(id).unwrap();
    let opts = RenderOpts { seed, ..RenderOpts::default() };
    let mut bake = Bake::new(effect, &opts);
    let (w, h) = bake.size();
    let bg = backdrop("dark", w, h, canvas(effect, &opts, bake.fps()).origin[1]);
    let mut frames = Vec::new();
    while bake.step() {
        let mut planes = BTreeMap::new();
        planes.insert(Plane::Composite, composite(&bake, &bg));
        for (l, px) in bake.rgba() {
            planes.insert(plane_of(l), px);
        }
        for (plane, l) in [(Plane::EmitBack, Layer::Back), (Plane::EmitBase, Layer::Base), (Plane::EmitFront, Layer::Front)] {
            if let Some(e) = layer_emit(bake.frame(), l) {
                planes.insert(plane, e.iter().flat_map(|&b| [b, b, b, if b > 0 { 255 } else { 0 }]).collect());
            }
        }
        frames.push(planes);
    }
    Reference { frames, frame_count: bake.frames(), size: (w, h) }
}

fn first_diff(a: &[u8], b: &[u8]) -> Option<usize> {
    a.iter().zip(b).position(|(x, y)| x != y).or((a.len() != b.len()).then_some(a.len().min(b.len())))
}

/// Render `id` through the runner and compare every plane of every frame with the registry's, byte for byte.
pub fn compare_with_registry(id: &str, sup: &mut Supervisor, render_id: u32, seed: Option<f64>) -> Result<(), String> {
    let Reference { frames: want, frame_count: frames, size: (w, h) } = registry(id, seed);
    let mut req = request(render_id, &[], &Plane::ALL);
    req.bg = "dark".into();
    req.seed = seed;
    let (done, planes) = match sup.render_blocking(req).map_err(|e| e.to_string())? {
        Outcome::Done { done, planes } => (done, planes),
        Outcome::Panic(e) => return Err(format!("the runner panicked: {} at {:?}", e.message, e.location)),
        Outcome::TimedOut => return Err("the render timed out".into()),
        Outcome::Crashed(s) => return Err(format!("the runner exited: {s}")),
    };
    if done.frames != frames {
        return Err(format!("frames differ: runner {}, registry {frames}", done.frames));
    }
    let mut got: BTreeMap<(u32, Plane), PlaneFrame> = BTreeMap::new();
    for p in planes {
        if (p.w as usize, p.h as usize) != (w, h) {
            return Err(format!("plane size {}x{}, registry {w}x{h}", p.w, p.h));
        }
        got.insert((p.frame, p.plane), p);
    }
    // every plane asked for comes back, a layer empty in a frame as a transparent one
    let asked = Plane::ALL.len();
    if got.len() != frames * asked {
        return Err(format!("{} planes, asked for {}", got.len(), frames * asked));
    }
    for ((frame, plane), g) in &got {
        let drawn = want.get(*frame as usize).is_some_and(|m| m.contains_key(plane));
        if !drawn && g.rgba.iter().any(|b| *b != 0) {
            return Err(format!("frame {frame} plane {} holds pixels the registry's does not", plane.name()));
        }
    }
    let layers: std::collections::BTreeSet<&str> =
        want.iter().flat_map(BTreeMap::keys).filter_map(|p| p.layer_name()).collect();
    let reported: std::collections::BTreeSet<&str> = done.layers.iter().map(String::as_str).collect();
    if layers != reported {
        return Err(format!("layers: runner {reported:?}, registry {layers:?}"));
    }
    for (i, planes) in want.iter().enumerate() {
        for (plane, px) in planes {
            let g = got.get(&(i as u32, *plane)).ok_or_else(|| format!("frame {i} {} missing", plane.name()))?;
            if let Some(at) = first_diff(&g.rgba, px) {
                return Err(format!("frame {i} plane {}: first difference at byte {at} (pixel {}, {})", plane.name(), (at / 4) % w, (at / 4) / w));
            }
        }
    }
    Ok(())
}

/// A game laid out as the README describes: `godot/` and the Cargo workspace `rust/` with the effects crate `fx`.
pub struct Game {
    pub dir: PathBuf,
}

impl Game {
    pub fn rust(&self) -> PathBuf {
        self.dir.join("rust")
    }
    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel)).unwrap()
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A fixture game in a temp dir. Its effects: `demo/fx-draw` and `demo/linked`, which reads `demo/fx-draw` through
/// `crate::fx::`.
pub fn game(name: &str) -> Game {
    let dir = std::env::temp_dir().join(format!("pixelfx-studio-game-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let engine = repo().display().to_string();
    let put = |rel: &str, text: &str| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    put("godot/project.godot", "config_version=5\n");
    put(
        "rust/Cargo.toml",
        &format!("[package]\nname = \"fixture-game\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\nmembers = [\"fx\"]\n\n[dependencies]\npixelfx = {{ path = {engine:?} }}\nfixture-game-fx = {{ path = \"fx\" }}\n"),
    );
    put("rust/src/lib.rs", "");
    put("rust/fx/Cargo.toml", &format!("[package]\nname = \"fixture-game-fx\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\npixelfx = {{ path = {engine:?} }}\n"));
    put("rust/fx/src/lib.rs", "#[path = \"fx/index.rs\"]\npub mod fx;\n");
    put("rust/fx/src/fx/demo/fx-draw.rs", &std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fx_draw.rs")).unwrap());
    put(
        "rust/fx/src/fx/demo/linked.rs",
        "use pixelfx::core::*;\n\npub static EFFECT: Effect = Effect {\n    meta: Meta { name: \"Linked\", canvas: fixed!(size: [32.0, 24.0], origin: [16.0, 12.0]), duration: 0.5, fps: 10.0, options: \"{}\", ..Meta::DEFAULT },\n    draw: Some(draw),\n    ..Effect::EMPTY\n};\n\nfn draw(p: &mut Painter<'_>, _t: f64, _o: &Opts) {\n    let d = crate::fx::demo::fx_draw::EFFECT.meta.duration;\n    p.disc(0.0, 0.0, 2.0 + d, hex(\"#88ff00\"), 0.9);\n}\n",
    );
    put(
        "rust/fx/src/fx/index.rs",
        "pub mod demo {\n    #[path = \"../demo/fx-draw.rs\"]\n    pub mod fx_draw;\n    #[path = \"../demo/linked.rs\"]\n    pub mod linked;\n}\n",
    );
    Game { dir: dir.canonicalize().unwrap() }
}

/// A fixture game whose effects nest three folders deep: `weapons/_lib.rs` (a constant and `base_radius`),
/// `weapons/guns/_lib.rs` (inherits it with `pub use super::super::lib_::*;`, adds `muzzle`), `weapons/guns/smg` (uses
/// both by `super::` paths), `weapons/sword` (a glob import of its folder's lib).
pub fn nested_game(name: &str) -> Game {
    let g = game(name);
    let put = |rel: &str, text: &str| {
        let p = g.dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    let effect = |name: &str, radius: &str, uses: &str| {
        format!("use pixelfx::core::*;\n{uses}\npub static EFFECT: Effect = Effect {{\n    meta: Meta {{ name: {name:?}, canvas: fixed!(size: [32.0, 24.0], origin: [16.0, 12.0]), duration: 0.5, fps: 10.0, options: \"{{}}\", ..Meta::DEFAULT }},\n    draw: Some(draw),\n    ..Effect::EMPTY\n}};\n\nfn draw(p: &mut Painter<'_>, _t: f64, _o: &Opts) {{\n    p.disc(0.0, 0.0, {radius}, hex(\"#ff8800\"), 0.9);\n}}\n")
    };
    put("rust/fx/src/fx/weapons/_lib.rs", "pub const BASE_R: f64 = 2.0;\n\npub fn base_radius() -> f64 {\n    BASE_R\n}\n");
    put("rust/fx/src/fx/weapons/guns/_lib.rs", "pub use super::super::lib_::*;\n\npub fn muzzle() -> f64 {\n    base_radius() + 1.0\n}\n");
    put("rust/fx/src/fx/weapons/guns/smg.rs", &effect("Smg", "super::super::lib_::base_radius() + super::lib_::muzzle()", ""));
    put("rust/fx/src/fx/weapons/sword.rs", &effect("Sword", "base_radius() * 2.0", "use super::lib_::*;"));
    put(
        "rust/fx/src/fx/index.rs",
        "pub mod weapons {\n    #[path = \"_lib.rs\"]\n    pub mod lib_;\n    #[path = \"sword.rs\"]\n    pub mod sword;\n\n    pub mod guns {\n        #[path = \"_lib.rs\"]\n        pub mod lib_;\n        #[path = \"smg.rs\"]\n        pub mod smg;\n    }\n}\n",
    );
    g
}
