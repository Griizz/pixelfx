//! A project Studio edits: the pixelfx repository itself, or a game whose effects live in a library crate.

use crate::scan::{fx_dir, FX_DIR};
use serde_json::Value;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The pixelfx checkout this Studio was built from: its CLI and its library serve game projects.
pub const HOME: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pixelfx,
    Game,
}

/// A crate a preview can link: the manifest line is `{package} = {dep}`, the path in source `{ident}::`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lib {
    pub package: String,
    pub ident: String,
    pub dep: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub kind: Kind,
    pub name: String,
    /// The Cargo workspace root (pixelfx: the repository). Everything Studio reads or writes is under it.
    pub root: PathBuf,
    /// Absolute; under `root`.
    pub fx_dir: PathBuf,
    /// The value of the preview manifest's `pixelfx = …` line: the engine the effects crate resolves to.
    pub engine: String,
    /// The crate that mounts `fx_dir` as `crate::fx`, when it builds as a library.
    pub fx_lib: Option<Lib>,
    /// The package of the effects crate, also when it builds no library (`fx_lib` is `None`).
    pub fx_package: String,
    /// `pixelfx-effects`, when it is in the dependency graph and is not `fx_lib`.
    pub effects_lib: Option<Lib>,
    /// The repository whose `target/release/pixelfx` (and `crates/pixelfx-effects/src`) is the CLI.
    pub cli_home: PathBuf,
    /// The effects directory of the pixelfx library effects are copied from; `None` in the pixelfx repository.
    pub library: Option<PathBuf>,
}

/// Why a folder did not open as a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NotAProject(PathBuf),
    Cargo(String),
    NoEffects(PathBuf),
    ManyEffects(Vec<String>),
    NoEngine(String),
    /// The effects crate is a workspace member outside the workspace folder: (crate, its folder).
    OutsideRoot(String, PathBuf),
    /// `pixelfx` comes from a registry other than crates.io: (its source).
    Registry(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::NotAProject(d) => write!(f, "No project at {}: open a game folder (its Rust workspace in `rust/`), a Cargo workspace with an effects crate, or the pixelfx repository.", d.display()),
            Problem::Cargo(t) => write!(f, "`cargo metadata` failed: {t}. Run `cargo fetch --manifest-path <the game's Cargo.toml>` so its dependencies are fetched."),
            Problem::NoEffects(r) => write!(f, "No crate in {} has a `src/fx/` directory. A game keeps its effects in a library crate: see \"Effects in your game\" in crates/pixelfx-godot/README.md.", r.display()),
            Problem::ManyEffects(n) => write!(f, "More than one crate has `src/fx/` ({}): Studio opens one effects tree per workspace.", n.join(", ")),
            Problem::NoEngine(n) => write!(f, "The crate `{n}` holds effects but does not depend on `pixelfx`."),
            Problem::OutsideRoot(n, d) => write!(f, "The effects crate `{n}` is in {}, outside the workspace folder: move it inside the folder of the workspace's Cargo.toml.", d.display()),
            Problem::Registry(s) => write!(f, "`pixelfx` comes from the registry {s}: previews support pixelfx from a path, a git repository or crates.io only."),
        }
    }
}

impl std::error::Error for Problem {}

impl Project {
    /// The pixelfx repository at `repo`. No I/O.
    pub fn pixelfx(repo: &Path) -> Project {
        let shown = repo.display().to_string();
        Project {
            kind: Kind::Pixelfx,
            name: "pixelfx".into(),
            root: repo.to_path_buf(),
            fx_dir: repo.join(FX_DIR),
            engine: format!("{{ path = {shown:?} }}"),
            fx_lib: Some(Lib { package: "pixelfx-effects".into(), ident: "pixelfx_effects".into(), dep: format!("{{ path = {:?} }}", format!("{shown}/crates/pixelfx-effects")) }),
            fx_package: "pixelfx-effects".into(),
            effects_lib: None,
            cli_home: repo.to_path_buf(),
            library: None,
        }
    }

    /// Open the project that `dir` belongs to (see the discovery order in the module's plan).
    pub fn open(dir: &Path) -> Result<Project, Problem> {
        let dir = dir.canonicalize().map_err(|_| Problem::NotAProject(dir.to_path_buf()))?;
        if fx_dir(&dir).is_dir() {
            return Ok(Project::pixelfx(&dir));
        }
        let manifest = match find_manifest(&dir) {
            Some(m) => m,
            None => {
                let mut found = None;
                for a in dir.ancestors().skip(1) {
                    if fx_dir(a).is_dir() {
                        return Ok(Project::pixelfx(a));
                    }
                    let m = a.join("Cargo.toml");
                    if m.is_file() {
                        found = Some(m);
                        break;
                    }
                }
                found.ok_or_else(|| Problem::NotAProject(dir.clone()))?
            }
        };
        let out = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
            .args(["metadata", "--format-version", "1", "--offline", "--manifest-path"])
            .arg(&manifest)
            .current_dir(manifest.parent().unwrap_or(Path::new(".")))
            .env_remove("CARGO_MANIFEST_DIR")
            .output()
            .map_err(|e| Problem::Cargo(e.to_string()))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let lines: Vec<&str> = err.lines().collect();
            return Err(Problem::Cargo(lines[lines.len().saturating_sub(20)..].join("\n")));
        }
        let meta: Value = serde_json::from_slice(&out.stdout).map_err(|e| Problem::Cargo(e.to_string()))?;
        let root = PathBuf::from(meta["workspace_root"].as_str().unwrap_or_default());
        if fx_dir(&root).is_dir() {
            return Ok(Project::pixelfx(&root));
        }
        from_metadata(&meta)
    }

    /// `fx_dir` relative to `root`.
    pub fn fx_rel(&self) -> &Path {
        self.fx_dir.strip_prefix(&self.root).unwrap_or(&self.fx_dir)
    }

    /// Files outside `fx_dir` that the CLI's index run rewrites and history therefore tracks.
    pub fn tracked(&self) -> &'static [&'static str] {
        match self.kind {
            Kind::Pixelfx => &["README.md", "docs/CATALOG.md"],
            Kind::Game => &[],
        }
    }

    /// Working directory and environment under which the pixelfx CLI acts on this project.
    pub fn cli_env(&self, cmd: &mut Command) {
        cmd.current_dir(&self.root);
        match self.kind {
            Kind::Pixelfx => cmd.env_remove("PIXELFX_FX_DIR").env("PIXELFX_ROOT", &self.root),
            Kind::Game => cmd.env_remove("PIXELFX_ROOT").env("PIXELFX_FX_DIR", &self.fx_dir),
        };
    }
}

fn find_manifest(dir: &Path) -> Option<PathBuf> {
    let mut candidates = vec![dir.join("Cargo.toml"), dir.join("rust/Cargo.toml")];
    if dir.join("project.godot").is_file() {
        candidates.push(dir.join("../rust/Cargo.toml"));
    }
    if let Some(m) = candidates.into_iter().find(|m| m.is_file()) {
        return Some(m);
    }
    let mut subs: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.') && n != "target" && n != "addons")
        .collect();
    subs.sort();
    subs.into_iter().map(|n| dir.join(n).join("Cargo.toml")).find(|m| m.is_file())
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A dependency value that resolves to the package Cargo resolved (`source`, `version`, `manifest_path` of its metadata).
pub fn dep_spec(source: Option<&str>, version: &str, manifest_path: &Path) -> Result<String, Problem> {
    let path = || format!("{{ path = {:?} }}", manifest_path.parent().unwrap_or(manifest_path).display().to_string());
    let Some(source) = source else { return Ok(path()) };
    if let Some(rest) = source.strip_prefix("git+") {
        let rest = rest.split('#').next().unwrap_or(rest);
        let (url, query) = rest.split_once('?').unwrap_or((rest, ""));
        let mut s = format!("{{ git = {url:?}");
        if let Some((k, v)) = query.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| matches!(*k, "branch" | "tag" | "rev")) {
            s.push_str(&format!(", {k} = {:?}", percent_decode(v)));
        }
        s.push_str(" }");
        Ok(s)
    } else if source.starts_with("registry+") || source.starts_with("sparse+") {
        if matches!(source, "registry+https://github.com/rust-lang/crates.io-index" | "sparse+https://index.crates.io/") {
            Ok(format!("{:?}", format!("={version}")))
        } else {
            Err(Problem::Registry(source.to_string()))
        }
    } else {
        Ok(path())
    }
}

fn from_metadata(meta: &Value) -> Result<Project, Problem> {
    let root = PathBuf::from(meta["workspace_root"].as_str().unwrap_or_default());
    let empty = Vec::new();
    let packages = meta["packages"].as_array().unwrap_or(&empty);
    let members: Vec<&str> = meta["workspace_members"].as_array().unwrap_or(&empty).iter().filter_map(Value::as_str).collect();
    let pkg_dir = |p: &Value| PathBuf::from(p["manifest_path"].as_str().unwrap_or_default()).parent().map(Path::to_path_buf).unwrap_or_default();
    let candidates: Vec<&Value> = packages
        .iter()
        .filter(|p| p["id"].as_str().is_some_and(|id| members.contains(&id)))
        .filter(|p| pkg_dir(p).join("src/fx").is_dir())
        .collect();
    let name_of = |p: &Value| p["name"].as_str().unwrap_or_default().to_string();
    let p = match candidates.as_slice() {
        [] => return Err(Problem::NoEffects(root)),
        [p] => *p,
        many => {
            let mut names: Vec<String> = many.iter().map(|p| name_of(p)).collect();
            names.sort();
            return Err(Problem::ManyEffects(names));
        }
    };
    let dir = pkg_dir(p);
    let by_id = |id: &str| packages.iter().find(|q| q["id"].as_str() == Some(id));
    let spec = |q: &Value| dep_spec(q["source"].as_str(), q["version"].as_str().unwrap_or_default(), Path::new(q["manifest_path"].as_str().unwrap_or_default()));
    if !dir.starts_with(&root) {
        return Err(Problem::OutsideRoot(name_of(p), dir));
    }
    let engine_id = meta["resolve"]["nodes"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .find(|n| n["id"] == p["id"])
        .and_then(|n| n["deps"].as_array())
        .and_then(|d| d.iter().find(|d| d["name"] == "pixelfx"))
        .and_then(|d| d["pkg"].as_str());
    let engine = engine_id.and_then(by_id).map(spec).ok_or_else(|| Problem::NoEngine(name_of(p)))??;
    let fx_lib = p["targets"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .find(|t| t["kind"].as_array().is_some_and(|k| k.iter().any(|k| k == "lib" || k == "rlib")))
        .map(|t| Lib {
            package: name_of(p),
            ident: t["name"].as_str().unwrap_or_default().replace('-', "_"),
            dep: format!("{{ path = {:?} }}", dir.display().to_string()),
        });
    let effects_pkg = packages.iter().find(|q| q["name"] == "pixelfx-effects");
    let effects_lib = match effects_pkg.filter(|_| p["name"] != "pixelfx-effects") {
        Some(q) => Some(Lib { package: "pixelfx-effects".into(), ident: "pixelfx_effects".into(), dep: spec(q)? }),
        None => None,
    };
    let root_manifest = root.join("Cargo.toml");
    let name = packages
        .iter()
        .find(|q| Path::new(q["manifest_path"].as_str().unwrap_or_default()) == root_manifest)
        .map(name_of)
        .or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "project".into());
    let cli_home = Path::new(HOME).canonicalize().unwrap_or_else(|_| PathBuf::from(HOME));
    let library = effects_pkg
        .map(|q| pkg_dir(q).join("src/fx"))
        .filter(|d| d.is_dir())
        .or_else(|| Some(cli_home.join("crates/pixelfx-effects/src/fx")).filter(|d| d.is_dir()));
    Ok(Project { kind: Kind::Game, name, root, fx_dir: dir.join("src/fx"), engine, fx_lib, fx_package: name_of(p), effects_lib, cli_home, library })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Tmp;
    use serde_json::json;

    #[test]
    fn the_cli_env_clears_the_variable_of_the_other_kind() {
        let envs = |p: &Project| {
            let mut cmd = Command::new("true");
            p.cli_env(&mut cmd);
            cmd.get_envs().map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_owned()))).collect::<Vec<_>>()
        };
        let repo = envs(&Project::pixelfx(Path::new("/repo")));
        assert!(repo.contains(&("PIXELFX_FX_DIR".to_string(), None)) && repo.iter().any(|(k, v)| k == "PIXELFX_ROOT" && v.is_some()));
        let game = envs(&crate::testutil::game_project(Path::new("/g/rust"), true));
        assert!(game.contains(&("PIXELFX_ROOT".to_string(), None)) && game.iter().any(|(k, v)| k == "PIXELFX_FX_DIR" && v.is_some()));
    }

    fn meta(root: &Path, crates: &[(&str, &str, &[&str])], pixelfx_dep: bool) -> Value {
        // `crates`: (package, directory under root, target kinds)
        let id = |n: &str| format!("path+file:///{n}#0.1.0");
        let mut packages: Vec<Value> = crates
            .iter()
            .map(|(n, d, kinds)| json!({"id": id(n), "name": n, "version": "0.1.0", "source": null, "manifest_path": root.join(d).join("Cargo.toml"), "targets": [{"name": n, "kind": kinds}]}))
            .collect();
        packages.push(json!({"id": "pixelfx-id", "name": "pixelfx", "version": "0.3.1", "source": null, "manifest_path": "/engine/Cargo.toml", "targets": []}));
        let nodes: Vec<Value> = crates.iter().map(|(n, ..)| json!({"id": id(n), "deps": if pixelfx_dep { json!([{"name": "pixelfx", "pkg": "pixelfx-id"}]) } else { json!([]) }})).collect();
        json!({"packages": packages, "workspace_members": crates.iter().map(|(n, ..)| id(n)).collect::<Vec<_>>(), "workspace_root": root, "resolve": {"root": id(crates[0].0), "nodes": nodes}})
    }

    fn game(tmp: &Tmp, fx: &[&str]) {
        for d in fx {
            tmp.put(&format!("{d}/src/fx/index.rs"), "");
        }
    }

    #[test]
    fn a_workspace_with_one_effects_crate_is_a_game() {
        let tmp = Tmp::new("project-game");
        game(&tmp, &["fx"]);
        let m = meta(tmp.path(), &[("game", ".", &["cdylib"]), ("game-fx", "fx", &["lib"])], true);
        let p = from_metadata(&m).unwrap();
        assert_eq!((p.kind, p.name.as_str()), (Kind::Game, "game"));
        let mut m = m;
        m["resolve"]["root"] = json!("path+file:///game-fx#0.1.0");
        assert_eq!(from_metadata(&m).unwrap().name, "game", "the root package wins over the manifest Cargo was pointed at");
        assert_eq!(p.root, tmp.path());
        assert_eq!(p.fx_dir, tmp.join("fx/src/fx"));
        assert_eq!(p.fx_rel(), Path::new("fx/src/fx"));
        assert_eq!(p.engine, "{ path = \"/engine\" }");
        let lib = p.fx_lib.unwrap();
        assert_eq!((lib.package.as_str(), lib.ident.as_str()), ("game-fx", "game_fx"));
        assert_eq!(lib.dep, format!("{{ path = {:?} }}", tmp.join("fx").display().to_string()));
        assert!(p.effects_lib.is_none());
    }

    #[test]
    fn a_virtual_workspace_is_named_by_its_folder_from_any_entry_point() {
        let tmp = Tmp::new("project-virtual");
        game(&tmp, &["fx"]);
        let mut m = meta(tmp.path(), &[("a", "a", &["cdylib"]), ("game-fx", "fx", &["lib"])], true);
        let first = from_metadata(&m).unwrap().name;
        m["resolve"]["root"] = json!("path+file:///game-fx#0.1.0");
        assert_eq!(from_metadata(&m).unwrap().name, first);
        m["resolve"]["root"] = json!(null);
        assert_eq!(from_metadata(&m).unwrap().name, first);
        assert_eq!(first, tmp.path().file_name().unwrap().to_string_lossy());
    }

    #[test]
    fn a_cdylib_only_effects_crate_has_no_library_to_link() {
        let tmp = Tmp::new("project-cdylib");
        game(&tmp, &["."]);
        let m = meta(tmp.path(), &[("game", ".", &["cdylib"])], true);
        assert_eq!(from_metadata(&m).unwrap().fx_lib, None);
    }

    #[test]
    fn a_workspace_without_exactly_one_effects_tree_is_refused() {
        let tmp = Tmp::new("project-refused");
        let crates: &[(&str, &str, &[&str])] = &[("b", "b", &["lib"]), ("a", "a", &["lib"])];
        assert_eq!(from_metadata(&meta(tmp.path(), crates, true)).unwrap_err(), Problem::NoEffects(tmp.path().to_path_buf()));
        game(&tmp, &["a", "b"]);
        assert_eq!(from_metadata(&meta(tmp.path(), crates, true)).unwrap_err(), Problem::ManyEffects(vec!["a".into(), "b".into()]));
        let err = from_metadata(&meta(tmp.path(), &crates[..1], false));
        assert_eq!(err.unwrap_err(), Problem::NoEngine("b".into()));
    }

    #[test]
    fn dependencies_resolve_to_the_package_the_game_uses() {
        let m = Path::new("/x/Cargo.toml");
        let spec = |s: Option<&str>, v: &str, m: &Path| dep_spec(s, v, m).unwrap();
        assert_eq!(spec(None, "1.0.0", m), "{ path = \"/x\" }");
        assert_eq!(spec(Some("git+https://h/r?branch=feature%2Fa#abc"), "1.0.0", m), "{ git = \"https://h/r\", branch = \"feature/a\" }");
        assert_eq!(spec(Some("git+https://h/r#abc"), "1.0.0", m), "{ git = \"https://h/r\" }");
        assert_eq!(spec(Some("git+https://h/r?rev=abc#abc"), "1.0.0", m), "{ git = \"https://h/r\", rev = \"abc\" }");
        assert_eq!(spec(Some("registry+https://github.com/rust-lang/crates.io-index"), "0.3.1", m), "\"=0.3.1\"");
    }

    #[test]
    fn a_registry_other_than_crates_io_is_refused() {
        let m = Path::new("/x/Cargo.toml");
        assert_eq!(dep_spec(Some("sparse+https://index.crates.io/"), "0.3.1", m).unwrap(), "\"=0.3.1\"");
        let other = "registry+https://example.com/index";
        assert_eq!(dep_spec(Some(other), "0.3.1", m), Err(Problem::Registry(other.into())));
        assert!(Problem::Registry(other.into()).to_string().contains("path, a git repository or crates.io"));
    }

    #[test]
    fn an_effects_crate_outside_the_workspace_folder_is_refused() {
        let tmp = Tmp::new("project-outside");
        let ws = Tmp::new("project-outside-ws");
        game(&tmp, &["fx"]);
        let mut m = meta(tmp.path(), &[("game", ".", &["cdylib"]), ("game-fx", "fx", &["lib"])], true);
        m["workspace_root"] = json!(ws.path());
        let err = from_metadata(&m).unwrap_err();
        assert!(matches!(&err, Problem::OutsideRoot(n, _) if n == "game-fx"), "{err:?}");
        assert!(err.to_string().contains("outside the workspace folder"));
    }

    #[test]
    fn the_effects_package_is_known_without_a_library_target() {
        let tmp = Tmp::new("project-cdylib");
        game(&tmp, &["fx"]);
        let p = from_metadata(&meta(tmp.path(), &[("game", ".", &["cdylib"]), ("game-fx", "fx", &["cdylib"])], true)).unwrap();
        assert!(p.fx_lib.is_none());
        assert_eq!(p.fx_package, "game-fx");
    }

    #[test]
    fn the_pixelfx_repository_opens_as_itself() {
        let tmp = Tmp::new("project-pixelfx");
        tmp.put(&format!("{FX_DIR}/index.rs"), "");
        let p = Project::open(tmp.path()).unwrap();
        assert_eq!(p.kind, Kind::Pixelfx);
        assert_eq!(p.fx_dir, p.root.join(FX_DIR));
        assert_eq!(Project::open(&tmp.join("crates")).unwrap(), p, "found from inside");
        assert!(matches!(Project::open(&tmp.join("gone")), Err(Problem::NotAProject(_))));
    }
}
