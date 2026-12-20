//! Creating an effect, without a window: the request and its checks, the `pixelfx` binary the agent runs (found, and
//! built when it is missing or too old), the message that asks the agent to write the effect, and the creation that
//! follows the agent's turn. Studio writes no scaffold: the agent writes the file and runs the index command, and the
//! turn is one history entry like any other.

use crate::editor::{Blocked, Editor};
use crate::host_tools::{check_command, index_command, Snapshot, Waiting};
use crate::project::{Kind, Project};
use crate::scan::{scan, tree, EffectEntry, Tree};
use crate::sessions::Sessions;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// The CLI binary, relative to the CLI home (the pixelfx checkout).
pub const CLI: &str = "target/release/pixelfx";
/// The sources the CLI is compared with: everything under it except the effects (`fx/`).
pub const CLI_SOURCES: &str = "crates/pixelfx-effects/src";
/// How many lines of a build's output are kept (the tail is what shows why it failed).
pub const TAIL_LINES: usize = 40;

/// `repo` is the CLI home: the pixelfx checkout whose binary the agent runs.
pub fn cli_path(repo: &Path) -> PathBuf {
    repo.join(CLI)
}

// ---------------------------------------------------------------------------------------------------------
// The request

/// An effect the agent reads before it writes the new one: one of the project, or one of the pixelfx library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub id: String,
    /// The effect's file (absolute).
    pub path: PathBuf,
    /// From the pixelfx library, not the project.
    pub library: bool,
}

impl Reference {
    /// What a picker shows: the id, with `library: ` in front for a library effect.
    pub fn label(&self) -> String {
        if self.library {
            format!("library: {}", self.id)
        } else {
            self.id.clone()
        }
    }
}

/// What the author asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEffect {
    /// The pixelfx repository: an existing category. A game: a folder path (`weapons/guns`), which may not exist yet.
    pub folder: String,
    pub name: String,
    /// The effect loops, not a one-shot.
    pub looping: bool,
    /// What the effect should look like; always required.
    pub description: String,
    pub references: Vec<Reference>,
}

impl NewEffect {
    pub fn id(&self) -> String {
        format!("{}/{}", self.folder, self.name)
    }

    /// `folder/name` (the script's form) as a request: the folder is every segment but the last.
    pub fn from_id(id: &str, looping: bool, description: &str, references: Vec<Reference>) -> Result<NewEffect, Invalid> {
        match id.rsplit_once('/') {
            Some((folder, name)) => Ok(NewEffect { folder: folder.to_string(), name: name.to_string(), looping, description: description.to_string(), references }),
            None => Err(Invalid::NotAnId(id.to_string())),
        }
    }
}

/// Why a request is refused before anything is asked of the agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// The script's `folder/name` has no slash.
    NotAnId(String),
    UnknownCategory(String),
    /// A game's folder has a segment that breaks the CLI's rule.
    BadCategory(String),
    EmptyName,
    /// The name breaks the CLI's rule; `suggestion` is the name with the offending characters turned into hyphens.
    BadName { name: String, suggestion: Option<String> },
    Exists(String),
    EmptyDescription,
    /// A reference whose file is not there.
    UnknownReference(String),
    /// The path goes through a symlink, which the scanner and `pixelfx index` do not follow.
    Link(String),
    /// The module name the registry would give a segment is unusable or already taken by a sibling.
    Module(String),
}

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Invalid::NotAnId(s) => write!(f, "`{s}` is not `folder/name`."),
            Invalid::UnknownCategory(c) if c.is_empty() => f.write_str("Pick a category."),
            Invalid::UnknownCategory(c) => write!(f, "There is no category `{c}`: pick one of the existing categories."),
            Invalid::BadCategory(c) if c.is_empty() => f.write_str("Give the effect a folder, like `fire`."),
            Invalid::BadCategory(c) => write!(f, "`{c}` is not a valid folder: use lowercase letters, digits and hyphens only, with `/` between folders."),
            Invalid::EmptyName => f.write_str("Give the effect a name: lowercase words joined by hyphens, like `frost-ring`."),
            Invalid::BadName { name, suggestion } => {
                write!(f, "`{name}` is not a valid name: use lowercase letters, digits and hyphens only.")?;
                match suggestion {
                    Some(s) => write!(f, " Try `{s}`."),
                    None => Ok(()),
                }
            }
            Invalid::Exists(id) => write!(f, "`{id}` already exists: pick another name, or open it from the list."),
            Invalid::EmptyDescription => f.write_str("Describe the effect."),
            Invalid::UnknownReference(id) => write!(f, "The reference `{id}` is not there any more: remove it."),
            Invalid::Link(p) => write!(f, "{p} is a link: Studio and `pixelfx index` do not follow links, so an effect there would never be listed."),
            Invalid::Module(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Invalid {}

/// The CLI's rule for a folder and a name (`pixelfx new`, `valid` of its `new.rs`, which the binary does not
/// export): not empty, and only `a-z`, `0-9` and `-`. `tests/create.rs` runs both on the same names.
pub fn valid_part(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// What `pixelfx index` would refuse for the path `segs` under `fx_dir` (the last segment an effect when `leaf`, else a
/// folder): a link on the way, a segment no module can be called, or a module name a sibling already has (`a-b` and
/// `a_b`, `guns.rs` and `guns/`, `lib-` and `_lib.rs`). Mirrors `new_problems` of the CLI's `index.rs`;
/// `tests/create.rs` runs both on the same names.
fn path_problem(fx_dir: &Path, segs: &[&str], leaf: bool) -> Option<Invalid> {
    let mut cur = fx_dir.to_path_buf();
    for (i, seg) in segs.iter().enumerate() {
        let is_leaf = leaf && i + 1 == segs.len();
        let path = if is_leaf { cur.join(format!("{seg}.rs")) } else { cur.join(seg) };
        if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
            return Some(Invalid::Link(path.display().to_string()));
        }
        let m = crate::scan::module_name(seg);
        if matches!(m.as_str(), "_" | "self" | "super" | "crate" | "Self") {
            return Some(Invalid::Module(format!("`{seg}` cannot be a Rust module name: pick another.")));
        }
        if let Some(other) = sibling_modules(&cur, i == 0).into_iter().find(|(n, p)| *n == m && *p != path) {
            return Some(Invalid::Module(format!("`{seg}` and {} are both the module `{m}`: pick another name.", other.1.display())));
        }
        cur = path;
    }
    None
}

/// What `pixelfx index` would refuse in the tree as it is (the CLI's `tree_problems`, which `pixelfx new` also runs in
/// a game before it writes): in every folder a module name two entries share (`a-b.rs` and `a_b.rs`, `guns.rs` and
/// `guns/`, `lib-` and `_lib.rs`), a name no module can have, and a name outside `a-z`, `0-9`, `-` and `_`. Folders
/// that are links are not followed; drafts are not effects. One line per problem.
pub fn tree_problems(fx_dir: &Path) -> Vec<String> {
    struct Dir {
        helpers: Vec<String>,
        effects: Vec<String>,
        dirs: Vec<(String, Dir)>,
    }
    fn read(dir: &Path, top: bool) -> Dir {
        let mut names: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        let mut d = Dir { helpers: Vec::new(), effects: Vec::new(), dirs: Vec::new() };
        for n in names {
            let p = dir.join(&n);
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) {
                if !n.starts_with('_') {
                    let sub = read(&p, false);
                    if !(sub.helpers.is_empty() && sub.effects.is_empty() && sub.dirs.is_empty()) {
                        d.dirs.push((n, sub));
                    }
                }
            } else if n.ends_with(".rs") && p.is_file() {
                if n.starts_with('_') {
                    d.helpers.push(n);
                } else if !top && !std::fs::read(&p).is_ok_and(|b| crate::scan::is_draft_bytes(&b)) {
                    d.effects.push(n);
                }
            }
        }
        d
    }
    fn walk(dir: &Path, d: &Dir, out: &mut Vec<String>) {
        let ok = |s: &str| s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
        let stem = |n: &String| n[..n.len() - 3].to_string();
        for n in d.helpers.iter().chain(&d.effects).map(stem).chain(d.dirs.iter().map(|(n, _)| n.clone())) {
            if !ok(&n) {
                out.push(format!("{} has a name outside a-z, 0-9, - and _", dir.join(&n).display().to_string().escape_debug()));
            }
        }
        let mut mods: Vec<(String, PathBuf)> = Vec::new();
        mods.extend(d.helpers.iter().map(|h| (crate::scan::module_name(&format!("{}_", &h[1..h.len() - 3])), dir.join(h))));
        mods.extend(d.effects.iter().map(|e| (crate::scan::module_name(&e[..e.len() - 3]), dir.join(e))));
        mods.extend(d.dirs.iter().map(|(n, _)| (crate::scan::module_name(n), dir.join(n))));
        for (i, (m, p)) in mods.iter().enumerate() {
            if matches!(m.as_str(), "_" | "self" | "super" | "crate" | "Self") {
                out.push(format!("{} cannot be a Rust module name", p.display()));
            }
            if let Some((_, q)) = mods[..i].iter().find(|(n, _)| n == m) {
                out.push(format!("{} and {} are both the module `{m}`", q.display(), p.display()));
            }
        }
        for (n, sub) in &d.dirs {
            walk(&dir.join(n), sub, out);
        }
    }
    let mut out = Vec::new();
    walk(fx_dir, &read(fx_dir, true), &mut out);
    out
}

/// What the dialogs show of `tree_refusal` while they are open: read once for a revision of the effects tree
/// (`Studio::fx_rev`, which moves on every change under the effects directory) instead of on every frame. Only the
/// dialogs' hints use it; the creation and `make_folder` check the tree afresh (`validate`, `check_folder`).
#[derive(Default)]
pub struct TreeProblems {
    cached: std::cell::RefCell<Option<(u64, Option<Invalid>)>>,
}

impl TreeProblems {
    /// The refusal for revision `rev`: `read` runs only when `rev` is not the one cached.
    pub fn get(&self, rev: u64, read: impl FnOnce() -> Option<Invalid>) -> Option<Invalid> {
        let mut c = self.cached.borrow_mut();
        match &*c {
            Some((r, v)) if *r == rev => v.clone(),
            _ => {
                let v = read();
                *c = Some((rev, v.clone()));
                v
            }
        }
    }

    /// Forget what was read (a dialog opens: it starts from the tree as it is).
    pub fn clear(&self) {
        self.cached.take();
    }
}

/// `tree_problems` as the refusal of a creation in a game.
fn tree_refusal(fx_dir: &Path) -> Option<Invalid> {
    let p = tree_problems(fx_dir);
    (!p.is_empty()).then(|| Invalid::Module(format!("`pixelfx index` would refuse this project's effects as they are: {}", p.join("; "))))
}

/// The modules the registry declares in `dir` (`top`: the effects directory, whose plain files are not effects).
fn sibling_modules(dir: &Path, top: bool) -> Vec<(String, PathBuf)> {
    fn has_rs(dir: &Path) -> bool {
        std::fs::read_dir(dir).is_ok_and(|rd| {
            rd.flatten().any(|e| {
                let p = e.path();
                let real_dir = std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_dir());
                if real_dir { has_rs(&p) } else { p.extension().is_some_and(|x| x == "rs") && p.is_file() }
            })
        })
    }
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let p = e.path();
        if std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_dir()) {
            if !n.starts_with('_') && has_rs(&p) {
                out.push((crate::scan::module_name(&n), p));
            }
        } else if let Some(stem) = n.strip_suffix(".rs").filter(|_| p.is_file()) {
            if let Some(h) = stem.strip_prefix('_') {
                out.push((crate::scan::module_name(&format!("{h}_")), p));
            } else if !top {
                out.push((crate::scan::module_name(stem), p));
            }
        }
    }
    out
}

/// A game's folder path: `/`-separated segments, each by the rule above.
pub fn valid_folder(s: &str) -> bool {
    s.split('/').all(valid_part)
}

/// `Frost Ring` as `frost-ring`: lower case, every other character a hyphen, no hyphen at either end or twice in a row.
/// `None` when nothing is left or the name is fine already.
fn suggest(name: &str) -> Option<String> {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    (!out.is_empty() && out != name).then_some(out)
}

/// The categories a new effect can go in in the pixelfx repository: those that have effects, in list order (a
/// category is more than a directory: it has a catalog entry).
pub fn categories<'a>(entries: impl IntoIterator<Item = &'a EffectEntry>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in entries {
        let c = e.category();
        if valid_part(c) && !out.iter().any(|x| x == c) {
            out.push(c.to_string());
        }
    }
    out
}

/// Whether the request can go to the agent: a folder (in the pixelfx repository an existing category; in a game any
/// valid path, made as needed), a name by the CLI's rule, an id nobody has (as an effect or as a folder), a
/// description, and references that exist.
pub fn validate(req: &NewEffect, tree: &Tree, kind: Kind) -> Result<(), Invalid> {
    validate_with(req, tree, kind, || tree_refusal(&tree.root.dir))
}

/// `validate` with the tree check (a game's `tree_refusal`) taken from `tree_check`: the dialogs pass a cached one.
fn validate_with(req: &NewEffect, tree: &Tree, kind: Kind, tree_check: impl FnOnce() -> Option<Invalid>) -> Result<(), Invalid> {
    let entries = tree.effects();
    match kind {
        Kind::Pixelfx if !categories(entries.iter().copied()).contains(&req.folder) => return Err(Invalid::UnknownCategory(req.folder.clone())),
        Kind::Game if !valid_folder(&req.folder) => return Err(Invalid::BadCategory(req.folder.clone())),
        _ => {}
    }
    if req.name.is_empty() {
        return Err(Invalid::EmptyName);
    }
    if !valid_part(&req.name) {
        return Err(Invalid::BadName { name: req.name.clone(), suggestion: suggest(&req.name) });
    }
    let id = req.id();
    // an effect and a folder of one name cannot both be a module: the id is taken by either, and so is each folder
    // above the new file when an effect has its name
    let prefixes = req.folder.match_indices('/').map(|(i, _)| &req.folder[..i]).chain(std::iter::once(req.folder.as_str()));
    let taken_above = prefixes.into_iter().find(|p| entries.iter().any(|e| e.id == *p));
    if let Some(p) = taken_above {
        return Err(Invalid::Exists(p.to_string()));
    }
    if entries.iter().any(|e| e.id == id) || tree.folders().iter().any(|f| f.path == id) {
        return Err(Invalid::Exists(id));
    }
    let segs: Vec<&str> = req.folder.split('/').filter(|s| !s.is_empty()).chain(std::iter::once(req.name.as_str())).collect();
    if let Some(p) = path_problem(&tree.root.dir, &segs, true) {
        return Err(p);
    }
    if kind == Kind::Game {
        if let Some(p) = tree_check() {
            return Err(p);
        }
    }
    if req.description.trim().is_empty() {
        return Err(Invalid::EmptyDescription);
    }
    if let Some(r) = req.references.iter().find(|r| !r.path.is_file()) {
        return Err(Invalid::UnknownReference(r.id.clone()));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------
// The message to the agent

/// The file the agent is asked to write.
pub fn effect_file(project: &Project, req: &NewEffect) -> PathBuf {
    project.fx_dir.join(&req.folder).join(format!("{}.rs", req.name))
}

/// The turn's first message: the effect, the file, the description, what to read first, and what to run afterwards.
pub fn create_prompt(project: &Project, req: &NewEffect) -> String {
    let file = effect_file(project, req);
    let file = file.strip_prefix(&project.root).unwrap_or(&file).display().to_string();
    let loops = if req.looping { "It is a loop (`loop_: true`)." } else { "It plays once (not a loop)." };
    let references = if req.references.is_empty() {
        "There are no reference effects.".to_string()
    } else {
        let list: Vec<String> = req.references.iter().map(|r| format!("- `{}` ({}): {}", r.id, if r.library { "from the pixelfx library" } else { "in this project" }, r.path.display())).collect();
        format!("Read these effects first and take from them what fits. Do not copy their helpers: reuse the `_lib.rs` of the folder, or ask the author.\n\n{}", list.join("\n"))
    };
    let start = match project.kind {
        Kind::Pixelfx | Kind::Game => "Write the effect into that existing file, following the skill. Never run `pixelfx new`.".to_string(),
    };
    include_str!("create_prompt.md")
        .replace("@ID@", &req.id())
        .replace("@FILE@", &file)
        .replace("@FOLDER@", &req.folder)
        .replace("@LOOPS@", loops)
        .replace("@REFERENCES@", &references)
        .replace("@START@", &start)
        .replace("@INDEX@", &index_command(project))
        .replace("@CHECK@", &check_command(project))
        .replace("@DESCRIPTION@", req.description.trim())
}

// ---------------------------------------------------------------------------------------------------------
// The CLI binary

/// Whether `target/release/pixelfx` can be run for a new effect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliStatus {
    Ready(PathBuf),
    Missing,
    /// Older than a source file of the CLI (`newer`, relative to the repository).
    Stale { newer: PathBuf },
}

impl CliStatus {
    pub fn is_ready(&self) -> bool {
        matches!(self, CliStatus::Ready(_))
    }

    /// What to tell the author when the CLI cannot be used; `None` when it can.
    pub fn explain(&self) -> Option<String> {
        match self {
            CliStatus::Ready(_) => None,
            CliStatus::Missing => Some(format!("The pixelfx command-line tool is not built yet (`{CLI}`). The agent runs it to list the new effect in `index.rs`.")),
            CliStatus::Stale { newer } => Some(format!("The pixelfx command-line tool is older than its source (`{}`): build it again so the agent runs the current one.", newer.display())),
        }
    }
}

/// The newest `.rs` file under `<repo>/crates/pixelfx-effects/src` outside `src/fx` (the effects: editing one does not
/// change what `pixelfx new` does, and `new` itself rewrites `fx/index.rs`; documents never change the build), with
/// its time.
pub fn newest_source(repo: &Path) -> Option<(SystemTime, PathBuf)> {
    fn walk(dir: &Path, skip: &Path, best: &mut Option<(SystemTime, PathBuf)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                if p != skip {
                    walk(&p, skip, best);
                }
            } else if let Some(t) = Some(&p).filter(|p| p.extension().is_some_and(|x| x == "rs")).and_then(|_| e.metadata().ok()).and_then(|m| m.modified().ok()) {
                if best.as_ref().is_none_or(|(b, _)| t > *b) {
                    *best = Some((t, p));
                }
            }
        }
    }
    let src = repo.join(CLI_SOURCES);
    let mut best = None;
    walk(&src, &src.join("fx"), &mut best);
    best
}

/// Is the CLI there, and no older than its sources (`newest_source`)?
pub fn cli_status(repo: &Path) -> CliStatus {
    let cli = cli_path(repo);
    let Some(built) = std::fs::metadata(&cli).ok().filter(|m| m.is_file()).and_then(|m| m.modified().ok()) else { return CliStatus::Missing };
    match newest_source(repo) {
        Some((t, p)) if t > built => CliStatus::Stale { newer: p.strip_prefix(repo).unwrap_or(&p).to_path_buf() },
        _ => CliStatus::Ready(cli),
    }
}

// ---------------------------------------------------------------------------------------------------------
// Building the CLI

/// How a build ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildOutcome {
    Built,
    Cancelled,
    /// `status` is the exit status as text (or why there was none); `tail` the last lines of the output.
    Failed { status: String, tail: Vec<String> },
}

struct BuildShared {
    tail: Mutex<VecDeque<String>>,
    cancel: AtomicBool,
}

/// `cargo build --release -p pixelfx-effects`, running on its own threads: the output is kept (its tail), the build
/// can be cancelled, and `poll` says when it ended.
pub struct CliBuild {
    shared: Arc<BuildShared>,
    done: Receiver<BuildOutcome>,
    outcome: Option<BuildOutcome>,
}

impl CliBuild {
    /// Start the build with the `cargo` of `$CARGO` (or the one on the path).
    pub fn start(repo: &Path) -> std::io::Result<CliBuild> {
        Self::start_with(repo, &std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
    }

    /// Start the build with this `cargo`.
    pub fn start_with(repo: &Path, cargo: &std::ffi::OsStr) -> std::io::Result<CliBuild> {
        // one pipe for both streams: the lines arrive in the order cargo wrote them, so the tail ends with its last words
        let (output, writer) = std::io::pipe()?;
        let mut cmd = Command::new(cargo);
        cmd.args(["build", "--release", "-p", "pixelfx-effects"])
            .current_dir(repo)
            // the binary must land where `cli_path` looks, whatever the environment says
            .env("CARGO_TARGET_DIR", repo.join("target"))
            .env("CARGO_TERM_COLOR", "never")
            .env("CARGO_TERM_PROGRESS_WHEN", "never")
            .env_remove("CARGO_MANIFEST_DIR")
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer);
        // its own process group: a cancel takes cargo and the compilers it started
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        let mut child = cmd.spawn()?;
        // the command holds the write ends: dropped, the reader sees the end when the build's processes are gone
        drop(cmd);
        let shared = Arc::new(BuildShared { tail: Mutex::new(VecDeque::new()), cancel: AtomicBool::new(false) });
        let reader = {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    let mut t = shared.tail.lock().expect("tail lock");
                    if t.len() == TAIL_LINES {
                        t.pop_front();
                    }
                    t.push_back(line);
                }
            })
        };
        let (tx, done) = mpsc::channel();
        let waiter = Arc::clone(&shared);
        std::thread::spawn(move || {
            let status = loop {
                if waiter.cancel.load(Ordering::Relaxed) {
                    kill_group(&mut child);
                    let _ = child.wait();
                    break None;
                }
                match child.try_wait() {
                    Ok(Some(s)) => break Some(Ok(s)),
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(25)),
                    Err(e) => break Some(Err(e)),
                }
            };
            // the outcome is assembled only after every line the build wrote has been read
            let _ = reader.join();
            let outcome = match status {
                None => BuildOutcome::Cancelled,
                Some(Ok(s)) if s.success() => BuildOutcome::Built,
                Some(Ok(s)) => BuildOutcome::Failed { status: s.to_string(), tail: waiter.tail.lock().expect("tail lock").iter().cloned().collect() },
                Some(Err(e)) => BuildOutcome::Failed { status: format!("could not wait for cargo: {e}"), tail: Vec::new() },
            };
            let _ = tx.send(outcome);
        });
        Ok(CliBuild { shared, done, outcome: None })
    }

    /// The outcome once the build has ended.
    pub fn poll(&mut self) -> Option<&BuildOutcome> {
        if self.outcome.is_none() {
            self.outcome = self.done.try_recv().ok();
        }
        self.outcome.as_ref()
    }

    /// The last lines of the output so far.
    pub fn tail(&self) -> Vec<String> {
        self.shared.tail.lock().expect("tail lock").iter().cloned().collect()
    }

    /// Stop the build; `poll` then yields `Cancelled` (or the outcome it had already reached).
    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }
}

/// Kill the child's process group (cargo and its compilers); the child itself when that fails.
fn kill_group(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let group = format!("-{}", child.id());
        if Command::new("kill").args(["-s", "KILL", "--", &group]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
            return;
        }
    }
    let _ = child.kill();
}
/// A new folder in a game's effects tree (the context menu's "New folder here"): made on disk, no history entry. An
/// empty folder shows in the tree until something is in it. The pixelfx repository's categories are fixed.
pub fn make_folder(project: &Project, tree: &Tree, path: &str) -> Result<(), String> {
    check_folder(project, tree, path)?;
    std::fs::create_dir_all(project.fx_dir.join(path)).map_err(|e| format!("Could not make the folder {path}: {e}"))
}

/// What stops `make_folder` for `path`: not a game, a segment that is not valid, an effect or a folder in the way.
pub fn check_folder(project: &Project, tree: &Tree, path: &str) -> Result<(), String> {
    check_folder_with(project, tree, path, || tree_refusal(&tree.root.dir))
}

fn check_folder_with(project: &Project, tree: &Tree, path: &str, tree_check: impl FnOnce() -> Option<Invalid>) -> Result<(), String> {
    if project.kind != Kind::Game {
        return Err("Folders are made in a game's effects tree: the categories of the pixelfx repository are fixed.".to_string());
    }
    if !valid_folder(path) {
        return Err(Invalid::BadCategory(path.to_string()).to_string());
    }
    let entries = tree.effects();
    let taken = path.match_indices('/').map(|(i, _)| &path[..i]).chain(std::iter::once(path)).find(|p| entries.iter().any(|e| e.id == *p));
    if let Some(p) = taken {
        return Err(Invalid::Exists(p.to_string()).to_string());
    }
    if tree.folders().iter().any(|f| f.path == path) {
        return Err(Invalid::Exists(path.to_string()).to_string());
    }
    let segs: Vec<&str> = path.split('/').collect();
    if let Some(p) = path_problem(&tree.root.dir, &segs, false) {
        return Err(p.to_string());
    }
    if let Some(p) = tree_check() {
        return Err(p.to_string());
    }
    Ok(())
}

/// The path of a folder typed as `name` (one segment or several, `guns/rifles`) inside `parent` (empty: at the top).
pub fn folder_path(parent: &str, name: &str) -> String {
    let name = name.trim().trim_matches('/');
    if parent.is_empty() { name.to_string() } else { format!("{parent}/{name}") }
}

/// The "New folder" dialog's state: the folder it goes into and the name typed.
pub struct FolderDialog {
    /// The folder the new one goes into (empty: the top of the effects tree).
    pub parent: String,
    pub name: String,
    /// What the last attempt to make the folder said (a refusal); cleared when the name changes.
    pub error: Option<String>,
}

impl FolderDialog {
    pub fn new(parent: &str) -> FolderDialog {
        FolderDialog { parent: parent.to_string(), name: String::new(), error: None }
    }

    /// The new folder's path under the effects directory.
    pub fn path(&self) -> String {
        folder_path(&self.parent, &self.name)
    }

    /// Why the name does not do. An empty name is not reported: nothing was typed yet.
    /// The tree check comes from `cache` at revision `rev`; `make_folder` checks afresh.
    pub fn problem(&self, project: &Project, tree: &Tree, cache: &TreeProblems, rev: u64) -> Option<String> {
        if self.name.trim().is_empty() {
            return None;
        }
        check_folder_with(project, tree, &self.path(), || cache.get(rev, || tree_refusal(&tree.root.dir))).err()
    }

    pub fn can_submit(&self, project: &Project, tree: &Tree, cache: &TreeProblems, rev: u64) -> bool {
        !self.name.trim().is_empty() && self.problem(project, tree, cache, rev).is_none()
    }
}

// ---------------------------------------------------------------------------------------------------------
// One creation: checks, then the agent's turn

/// Why a creation did not start. Nothing was sent.
#[derive(Debug, PartialEq, Eq)]
pub enum StartError {
    /// An agent turn runs, or the open effect has unsaved edits.
    Blocked(Blocked),
    /// A chat is working or starting: the tree is not Studio's to change meanwhile.
    Busy,
    Invalid(Invalid),
    Cli(CliStatus),
    /// The chat refused the message.
    Send(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Blocked(b) => b.fmt(f),
            StartError::Busy => f.write_str("An agent is working: try again when its turn has ended."),
            StartError::Invalid(i) => i.fmt(f),
            StartError::Cli(c) => f.write_str(&c.explain().unwrap_or_default()),
            StartError::Send(e) => write!(f, "The agent could not be asked: {e}"),
        }
    }
}

impl std::error::Error for StartError {}

/// Where a creation stands, from the effects found and whether the agent's turn still runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Waiting,
    /// The file is there and the list knows the effect: open it.
    Written,
    /// The turn ended and there is no effect.
    Missing,
}

/// A creation under way: an empty placeholder file is listed as a draft, and the agent of the new effect's chat has
/// been asked to write it.
#[derive(Debug)]
pub struct Creation {
    id: String,
    rel: String,
    warning: Option<String>,
}

impl Creation {
    /// Check the request against the files as they are now (so an effect an agent made a moment ago counts), then send
    /// the turn to the chat of the new id. The turn's snapshot, the lock of the editors and the history entry are the
    /// chat's, like any other turn's.
    pub fn start(editor: &mut Editor, project: &Project, sessions: &mut Sessions, req: NewEffect) -> Result<Creation, StartError> {
        if let Some(b) = editor.tree_blocked() {
            return Err(StartError::Blocked(b));
        }
        if sessions.busy() {
            return Err(StartError::Busy);
        }
        validate(&req, &tree(&project.fx_dir), project.kind).map_err(StartError::Invalid)?;
        if let status @ (CliStatus::Missing | CliStatus::Stale { .. }) = cli_status(&project.cli_home) {
            return Err(StartError::Cli(status));
        }
        let path = effect_file(project, &req);
        let rel = path.strip_prefix(&project.root).unwrap_or(&path).display().to_string();
        let id = req.id();
        let context = Snapshot { waiting: Some(Waiting { id: id.clone(), path: rel.clone() }), ..Snapshot::default() }.context_header();
        // the placeholder is written once the turn's snapshot is taken, so reverting the turn removes it
        let warning = sessions.send(&id, &rel, &create_prompt(project, &req), Some(context), None, editor.history_mut(), &format!("New effect {id}"), Some(&path)).map_err(StartError::Send)?;
        Ok(Creation { id, rel, warning })
    }

    /// The id being created.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The file the agent is to write, relative to the project root.
    pub fn rel(&self) -> &str {
        &self.rel
    }

    /// A warning of the turn's snapshot (it cannot be reverted as a whole).
    pub fn warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    /// The step, given the effects found now and whether the agent's turn runs: written once the file has content.
    pub fn step(&self, entries: &[EffectEntry], turn_active: bool) -> Step {
        if entries.iter().any(|e| e.id == self.id && !e.draft) {
            Step::Written
        } else if turn_active {
            Step::Waiting
        } else {
            Step::Missing
        }
    }

    /// What the notice says when the turn ended without the file.
    pub fn missing_notice(&self) -> String {
        format!("The agent did not write {}", self.rel)
    }
}

// ---------------------------------------------------------------------------------------------------------
// The dialog

/// The "New effect" dialog's state: what is typed and chosen, and what the CLI binary needs.
pub struct Dialog {
    /// The folder (a game: any path; the pixelfx repository: a category).
    pub folder: String,
    pub name: String,
    pub looping: bool,
    pub description: String,
    pub references: Vec<Reference>,
    /// Every effect that can be a reference: the project's, and in a game the library's.
    pub choices: Vec<Reference>,
    pub cli: CliStatus,
    /// The CLI build, while it runs and after it ended (its outcome stays until the next build starts).
    build: Option<CliBuild>,
    /// How the last build ended; `None` while it runs.
    pub build_outcome: Option<BuildOutcome>,
    /// What the last attempt to create said (a refusal); cleared when the request changes.
    pub error: Option<String>,
}

impl Dialog {
    /// A dialog on `preset` (the folder clicked, or the open effect's): in the pixelfx repository a category that
    /// exists, else the first; in a game the folder as given, else empty.
    pub fn new(project: &Project, tree: &Tree, preset: Option<&str>) -> Dialog {
        let cats = categories(tree.effects());
        let folder = match project.kind {
            Kind::Pixelfx => preset.filter(|c| cats.iter().any(|x| x == c)).map(str::to_string).or_else(|| cats.first().cloned()).unwrap_or_default(),
            Kind::Game => preset.unwrap_or_default().to_string(),
        };
        let mut choices: Vec<Reference> = tree.effects().into_iter().map(|e| Reference { id: e.id.clone(), path: e.path.clone(), library: false }).collect();
        if let (Kind::Game, Some(lib)) = (project.kind, &project.library) {
            choices.extend(scan(lib).into_iter().map(|e| Reference { id: e.id, path: e.path, library: true }));
        }
        Dialog { folder, name: String::new(), looping: false, description: String::new(), references: Vec::new(), choices, cli: cli_status(&project.cli_home), build: None, build_outcome: None, error: None }
    }

    pub fn request(&self) -> NewEffect {
        NewEffect { folder: self.folder.clone(), name: self.name.clone(), looping: self.looping, description: self.description.clone(), references: self.references.clone() }
    }

    /// What is wrong with the request as typed (nothing, when it is fine). An empty name is reported too: the dialog
    /// shows it only once something was typed.
    /// The tree check comes from `cache` at revision `rev`; the creation checks afresh (`validate`).
    pub fn problem(&self, tree: &Tree, kind: Kind, cache: &TreeProblems, rev: u64) -> Option<Invalid> {
        validate_with(&self.request(), tree, kind, || cache.get(rev, || tree_refusal(&tree.root.dir))).err()
    }

    /// The choices not yet taken as references.
    pub fn choices_left(&self) -> Vec<&Reference> {
        self.choices.iter().filter(|c| !self.references.contains(c)).collect()
    }

    pub fn add_reference(&mut self, r: Reference) {
        if !self.references.contains(&r) {
            self.references.push(r);
        }
    }

    pub fn remove_reference(&mut self, i: usize) {
        if i < self.references.len() {
            self.references.remove(i);
        }
    }

    /// A build is running.
    pub fn building(&self) -> bool {
        self.build.is_some() && self.build_outcome.is_none()
    }

    /// The last lines of the build's output so far.
    pub fn build_tail(&self) -> Vec<String> {
        self.build.as_ref().map(CliBuild::tail).unwrap_or_default()
    }

    /// Start building the CLI (the "Build the CLI" button).
    pub fn start_build(&mut self, repo: &Path) -> std::io::Result<()> {
        self.build = Some(CliBuild::start(repo)?);
        self.build_outcome = None;
        Ok(())
    }

    /// Stop the build; the next `tick` reports it ended.
    pub fn cancel_build(&self) {
        if let Some(b) = &self.build {
            b.cancel();
        }
    }

    /// One step of the clock: when the build has just ended its outcome is kept and the CLI is looked at again. True
    /// while a build runs and at the step it ends (the dialog redraws: the output tail moves, then the buttons change).
    pub fn tick(&mut self, repo: &Path) -> bool {
        let Some(b) = self.build.as_mut().filter(|_| self.build_outcome.is_none()) else { return false };
        match b.poll().cloned() {
            None => true,
            Some(outcome) => {
                self.build_outcome = Some(outcome);
                self.cli = cli_status(repo);
                true
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{fx_dir, tree};
    use crate::scan::FX_DIR;
    use crate::testutil::Tmp;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    #[test]
    fn a_game_tree_the_index_refuses_blocks_creations_and_folders_and_a_sound_one_does_not() {
        let t = Tmp::new("tree-problems");
        t.put("fx/fire/a-b.rs", "// x\n");
        t.put("fx/fire/ok.rs", "// x\n");
        let fx = t.path().join("fx");
        assert!(tree_problems(&fx).is_empty());
        let project = Project { kind: Kind::Game, fx_dir: fx.clone(), ..Project::pixelfx(t.path()) };
        let req = NewEffect { folder: "ice".into(), name: "frost".into(), looping: false, description: "d".into(), references: Vec::new() };
        assert_eq!(validate(&req, &tree(&fx), Kind::Game), Ok(()));
        assert!(check_folder(&project, &tree(&fx), "ice").is_ok());
        for (clash, shown) in [("fire/a_b.rs", "a_b.rs"), ("fire/Odd.rs", "Odd")] {
            t.put(&format!("fx/{clash}"), "// x\n");
            assert!(tree_problems(&fx).iter().any(|l| l.contains(shown)), "{clash}: {:?}", tree_problems(&fx));
            let Err(Invalid::Module(m)) = validate(&req, &tree(&fx), Kind::Game) else { panic!("{clash}") };
            assert!(m.contains(shown), "{m}");
            assert!(check_folder(&project, &tree(&fx), "ice").unwrap_err().contains(shown));
            std::fs::remove_file(fx.join(clash)).unwrap();
        }
        // the pixelfx repository's index does not nest: its tree is not judged
        t.put("fx/fire/a_b.rs", "// x\n");
        assert_eq!(validate(&req, &tree(&fx), Kind::Pixelfx), Err(Invalid::UnknownCategory("ice".into())));
    }

    #[test]
    fn the_dialogs_read_the_tree_once_per_revision_and_the_creation_reads_it_afresh() {
        let cache = TreeProblems::default();
        let reads = std::cell::Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            None
        };
        for _ in 0..5 {
            assert!(cache.get(7, read).is_none());
        }
        assert_eq!(reads.get(), 1, "unchanged revision: read once");
        cache.get(8, read);
        assert_eq!(reads.get(), 2, "a new revision reads again");
        cache.clear();
        cache.get(8, read);
        assert_eq!(reads.get(), 3, "a dialog opening reads again");

        // a clash that appeared after the cache was filled: the dialog may still say nothing, the creation refuses
        let t = Tmp::new("tree-cache");
        t.put("fx/fire/ok.rs", "// x\n");
        let fx = t.path().join("fx");
        let project = Project { kind: Kind::Game, fx_dir: fx.clone(), ..Project::pixelfx(t.path()) };
        let req = NewEffect { folder: "ice".into(), name: "frost".into(), looping: false, description: "d".into(), references: Vec::new() };
        let dialog = |tree: &Tree| validate_with(&req, tree, Kind::Game, || cache.get(1, || tree_refusal(&fx)));
        cache.clear();
        assert_eq!(dialog(&tree(&fx)), Ok(()));
        t.put("fx/fire/a-b.rs", "// x\n");
        t.put("fx/fire/a_b.rs", "// x\n");
        assert_eq!(dialog(&tree(&fx)), Ok(()), "the dialog's cached answer is stale on purpose");
        assert!(matches!(validate(&req, &tree(&fx), Kind::Game), Err(Invalid::Module(_))));
        assert!(check_folder(&project, &tree(&fx), "ice").is_err());
    }

    const SRC: &str = "use pixelfx::core::*;\npub static EFFECT: Effect = Effect { meta: Meta { name: \"x\", options: r##\"{ \"n\": 12 }\"##, ..Meta::DEFAULT }, ..Effect::EMPTY };\n";

    /// Write an executable script and make sure it can be started: a script that was just written can fail to start
    /// (`ETXTBSY`) while another thread's `fork` still holds the descriptor it was written with, so it is run once.
    fn exe(tmp: &Tmp, rel: &str, body: &str) -> PathBuf {
        let p = tmp.put(rel, &format!("#!/bin/sh\n[ \"$1\" = --probe ] && exit 0\n{body}"));
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        for _ in 0..200 {
            match Command::new(&p).arg("--probe").status() {
                Ok(_) => return p,
                Err(e) if e.raw_os_error() == Some(26) => std::thread::sleep(Duration::from_millis(10)),
                Err(e) => panic!("{}: {e}", p.display()),
            }
        }
        panic!("{} stayed busy", p.display());
    }

    /// A file in the place of the CLI binary: the creation only looks for it.
    fn fake_cli(tmp: &Tmp) -> PathBuf {
        exe(tmp, CLI, "exit 0\n")
    }

    /// A repository with two categories, a README and a catalog, the CLI's sources, and (with `cli`) a fake CLI.
    fn root(name: &str, cli: bool) -> Tmp {
        let tmp = Tmp::new(name);
        tmp.put(&format!("{FX_DIR}/fire/torch.rs"), SRC);
        tmp.put(&format!("{FX_DIR}/ice/frost.rs"), SRC);
        tmp.put(&format!("{FX_DIR}/index.rs"), "// registry fire/torch\n// registry ice/frost\n");
        tmp.put("README.md", "# readme\n| fire | 1 |\n");
        tmp.put("docs/CATALOG.md", "# catalog\n");
        tmp.put(&format!("{CLI_SOURCES}/cli/new.rs"), "// the CLI\n");
        if cli {
            fake_cli(&tmp);
        }
        tmp
    }

    fn wait_for<T>(mut f: impl FnMut() -> Option<T>) -> T {
        let end = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(v) = f() {
                return v;
            }
            assert!(std::time::Instant::now() < end, "timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // -- the request

    fn nested_tree(tmp: &Tmp) -> Tree {
        for f in ["fire/torch.rs", "ice/frost.rs", "weapons/_lib.rs", "weapons/sword.rs", "weapons/guns/smg.rs"] {
            tmp.put(&format!("{FX_DIR}/{f}"), SRC);
        }
        tree(&fx_dir(tmp.path()))
    }

    fn req(folder: &str, name: &str) -> NewEffect {
        NewEffect { folder: folder.into(), name: name.into(), looping: false, description: "a ring of sparks".into(), references: Vec::new() }
    }

    #[test]
    fn names_follow_the_clis_rule_and_the_message_says_what_to_do() {
        let tmp = root("create-names", false);
        let t = tree(&fx_dir(tmp.path()));
        for ok in ["frost-ring", "a", "2-fast", "-x-", "a--b", "x1"] {
            assert_eq!(validate(&req("fire", ok), &t, Kind::Pixelfx), Ok(()), "{ok}");
        }
        let bad = |name: &str| match validate(&req("fire", name), &t, Kind::Pixelfx) {
            Err(Invalid::BadName { suggestion, .. }) => suggestion,
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(bad("Frost Ring").as_deref(), Some("frost-ring"));
        assert_eq!(bad("frost_ring").as_deref(), Some("frost-ring"));
        assert_eq!(bad("a/b").as_deref(), Some("a-b"));
        assert_eq!(bad("!!!"), None);
        assert_eq!(validate(&req("fire", ""), &t, Kind::Pixelfx), Err(Invalid::EmptyName));
        let msg = validate(&req("fire", "Frost Ring"), &t, Kind::Pixelfx).unwrap_err().to_string();
        assert!(msg.contains("`Frost Ring`") && msg.contains("Try `frost-ring`"), "{msg}");
    }

    #[test]
    fn a_description_is_always_required() {
        let tmp = root("create-desc", false);
        let t = tree(&fx_dir(tmp.path()));
        for kind in [Kind::Pixelfx, Kind::Game] {
            let mut r = req("fire", "ember");
            r.description = " \n ".into();
            let err = validate(&r, &t, kind).unwrap_err();
            assert_eq!(err, Invalid::EmptyDescription);
            assert_eq!(err.to_string(), "Describe the effect.");
        }
    }

    #[test]
    fn the_pixelfx_repository_takes_an_existing_category_and_a_free_id() {
        let tmp = root("create-cats", false);
        let t = nested_tree(&tmp);
        assert_eq!(categories(t.effects()), ["fire", "ice", "weapons"]);
        assert_eq!(validate(&req("arcane", "ring"), &t, Kind::Pixelfx), Err(Invalid::UnknownCategory("arcane".into())));
        assert_eq!(validate(&req("", "ring"), &t, Kind::Pixelfx), Err(Invalid::UnknownCategory(String::new())));
        assert_eq!(validate(&req("weapons/guns", "ring"), &t, Kind::Pixelfx), Err(Invalid::UnknownCategory("weapons/guns".into())), "one level only");
        assert_eq!(validate(&req("ice", "frost"), &t, Kind::Pixelfx), Err(Invalid::Exists("ice/frost".into())));
        assert_eq!(validate(&req("fire", "frost"), &t, Kind::Pixelfx), Ok(()), "the same name in another category is another id");
    }

    #[test]
    fn a_game_takes_a_nested_folder_that_need_not_exist() {
        let tmp = root("create-game", false);
        let t = nested_tree(&tmp);
        assert_eq!(validate(&req("sparks", "pop"), &t, Kind::Game), Ok(()));
        assert_eq!(validate(&req("weapons/guns/rifles", "m16"), &t, Kind::Game), Ok(()), "a folder below an existing one");
        assert_eq!(validate(&req("a/b/c/d", "deep"), &t, Kind::Game), Ok(()));
        for bad in ["Bad Cat", "", "a//b", "/a", "a/", "a/B"] {
            assert_eq!(validate(&req(bad, "pop"), &t, Kind::Game), Err(Invalid::BadCategory(bad.into())), "{bad:?}");
        }
        assert_eq!(validate(&req("weapons/guns", "smg"), &t, Kind::Game), Err(Invalid::Exists("weapons/guns/smg".into())));
        // `weapons/guns` is a folder: an effect of that name cannot be added next to it; nor a folder under an effect
        assert_eq!(validate(&req("weapons", "guns"), &t, Kind::Game), Err(Invalid::Exists("weapons/guns".into())));
        assert_eq!(validate(&req("weapons/sword", "edge"), &t, Kind::Game), Err(Invalid::Exists("weapons/sword".into())));
        assert!(Invalid::BadCategory("Bad Cat".into()).to_string().contains("`Bad Cat` is not a valid folder"));
    }

    #[test]
    fn references_must_exist() {
        let tmp = root("create-refs", false);
        let t = tree(&fx_dir(tmp.path()));
        let mut r = req("fire", "ember");
        r.references = vec![Reference { id: "fire/torch".into(), path: tmp.join(format!("{FX_DIR}/fire/torch.rs")), library: false }];
        assert_eq!(validate(&r, &t, Kind::Pixelfx), Ok(()));
        r.references.push(Reference { id: "library/gone".into(), path: tmp.join("nowhere.rs"), library: true });
        assert_eq!(validate(&r, &t, Kind::Pixelfx), Err(Invalid::UnknownReference("library/gone".into())));
        assert_eq!(NewEffect::from_id("weapons/guns/smg", true, "d", Vec::new()).unwrap().folder, "weapons/guns");
        assert!(NewEffect::from_id("frost", false, "d", Vec::new()).is_err());
    }

    #[test]
    fn the_prompt_names_the_file_the_references_and_the_commands_of_the_kind() {
        let tmp = root("create-prompt", false);
        let mut r = req("fire", "ember");
        r.looping = true;
        r.references = vec![
            Reference { id: "fire/torch".into(), path: tmp.join(format!("{FX_DIR}/fire/torch.rs")), library: false },
            Reference { id: "explosions/small".into(), path: "/lib/explosions/small.rs".into(), library: true },
        ];
        let p = create_prompt(&Project::pixelfx(tmp.path()), &r);
        assert!(!p.contains('@'), "{p}");
        assert!(p.contains("`fire/ember`") && p.contains(&format!("{FX_DIR}/fire/ember.rs")) && p.contains("a ring of sparks") && p.contains("`loop_: true`"), "{p}");
        assert!(p.contains(&tmp.join(format!("{FX_DIR}/fire/torch.rs")).display().to_string()) && p.contains("/lib/explosions/small.rs") && p.contains("from the pixelfx library"), "{p}");
        assert!(p.contains("`pixelfx index`") && p.contains("`cargo check -p pixelfx-effects`") && !p.contains("pixelfx new fire") && p.contains("Never run `pixelfx new`") && p.contains("studio_check"), "{p}");

        let mut game = crate::testutil::game_project(Path::new("/g/rust"), true);
        game.cli_home = "/home/pixelfx".into();
        let p = create_prompt(&game, &req("weapons/guns", "smg"));
        assert!(!p.contains('@'), "{p}");
        assert!(p.contains("fx/src/fx/weapons/guns/smg.rs") && p.contains("There are no reference effects.") && p.contains("It plays once"), "{p}");
        assert!(p.contains("PIXELFX_FX_DIR=/g/rust/fx/src/fx /home/pixelfx/target/release/pixelfx index") && p.contains("`cargo check -p game-fx`"), "{p}");
        assert!(!p.contains("pixelfx new weapons"), "the CLI has no scaffold for a game: {p}");
    }

    #[test]
    fn the_dialog_offers_the_projects_effects_and_in_a_game_the_librarys() {
        let tmp = root("create-dialog", false);
        let lib = Tmp::new("create-dialog-lib");
        lib.put("ice/shard.rs", SRC);
        let t = tree(&fx_dir(tmp.path()));
        let d = Dialog::new(&Project::pixelfx(tmp.path()), &t, Some("ice"));
        assert_eq!(d.folder, "ice");
        assert_eq!(Dialog::new(&Project::pixelfx(tmp.path()), &t, Some("gone")).folder, "fire");
        assert_eq!(d.choices.iter().map(Reference::label).collect::<Vec<_>>(), ["fire/torch", "ice/frost"]);
        let mut game = crate::testutil::game_project(tmp.path(), false);
        game.fx_dir = fx_dir(tmp.path());
        game.library = Some(lib.path().to_path_buf());
        let mut d = Dialog::new(&game, &t, None);
        assert_eq!(d.folder, "");
        assert_eq!(d.choices.iter().map(Reference::label).collect::<Vec<_>>(), ["fire/torch", "ice/frost", "library: ice/shard"]);
        d.name = "ember".into();
        d.description = "x".into();
        d.folder = "fire".into();
        let pick = d.choices_left()[2].clone();
        d.add_reference(pick.clone());
        d.add_reference(pick);
        assert_eq!(d.references.len(), 1, "a reference is added once");
        assert_eq!(d.choices_left().len(), 2);
        assert_eq!(d.problem(&t, Kind::Game, &TreeProblems::default(), 0), None);
        assert_eq!(d.request().references[0].id, "ice/shard");
        d.remove_reference(0);
        assert!(d.references.is_empty());
    }

    #[test]
    fn a_new_folder_is_made_in_a_game_only_and_not_over_an_effect_or_a_folder() {
        let tmp = root("create-folder", false);
        let t = nested_tree(&tmp);
        let mut game = crate::testutil::game_project(tmp.path(), false);
        game.fx_dir = fx_dir(tmp.path());
        make_folder(&game, &t, "weapons/guns/rifles").unwrap();
        assert!(tmp.join(format!("{FX_DIR}/weapons/guns/rifles")).is_dir());
        assert!(tree(&fx_dir(tmp.path())).folders().iter().any(|f| f.path == "weapons/guns/rifles"), "an empty folder is in the tree");
        assert!(make_folder(&game, &t, "weapons/guns").unwrap_err().contains("already exists"));
        assert!(make_folder(&game, &t, "weapons/sword/edge").unwrap_err().contains("`weapons/sword` already exists"));
        assert!(make_folder(&game, &t, "Bad Folder").unwrap_err().contains("not a valid folder"));
        assert!(make_folder(&Project::pixelfx(tmp.path()), &t, "new").unwrap_err().contains("pixelfx repository"));
    }

    #[test]
    fn the_folder_dialog_joins_parent_and_name_and_says_nothing_before_a_name_is_typed() {
        let tmp = root("create-folder-dialog", false);
        let t = nested_tree(&tmp);
        let mut game = crate::testutil::game_project(tmp.path(), false);
        game.fx_dir = fx_dir(tmp.path());
        let mut d = FolderDialog::new("weapons");
        let cache = TreeProblems::default();
        assert!(d.problem(&game, &t, &cache, 0).is_none() && !d.can_submit(&game, &t, &cache, 0));
        d.name = " rifles/ ".into();
        assert_eq!(d.path(), "weapons/rifles");
        assert!(d.can_submit(&game, &t, &cache, 0));
        d.name = "guns".into();
        assert!(d.problem(&game, &t, &cache, 0).unwrap().contains("already exists") && !d.can_submit(&game, &t, &cache, 0));
        d.name = "Bad Name".into();
        assert!(d.problem(&game, &t, &cache, 0).unwrap().contains("not a valid folder"));
        assert_eq!(FolderDialog { name: "top".into(), ..FolderDialog::new("") }.path(), "top");
    }

    #[test]
    fn a_creation_waits_while_the_placeholder_is_empty_and_is_written_once_it_has_content() {
        let tmp = root("create-step", false);
        let c = Creation { id: "fire/ember".into(), rel: format!("{FX_DIR}/fire/ember.rs"), warning: None };
        let list = |t: &Tmp| scan(&fx_dir(t.path()));
        tmp.put(&format!("{FX_DIR}/fire/ember.rs"), " \n");
        assert!(list(&tmp)[0].draft, "the placeholder is listed, as a draft");
        assert_eq!(c.step(&list(&tmp), true), Step::Waiting);
        assert_eq!(c.step(&list(&tmp), false), Step::Missing, "the turn ended with the file still empty");
        assert_eq!(c.missing_notice(), format!("The agent did not write {FX_DIR}/fire/ember.rs"));
        tmp.put(&format!("{FX_DIR}/fire/ember.rs"), SRC);
        assert_eq!(c.step(&list(&tmp), true), Step::Written, "written while the turn goes on");
        assert_eq!(c.step(&list(&tmp), false), Step::Written);
        assert_eq!(c.step(&[], true), Step::Waiting, "the list does not know it yet");
    }

    // -- the CLI binary

    #[test]
    fn a_missing_cli_is_offered_a_build_not_an_error() {
        let tmp = root("create-missing", false);
        assert_eq!(cli_status(tmp.path()), CliStatus::Missing);
        assert!(CliStatus::Missing.explain().unwrap().contains("not built yet"));
    }

    #[test]
    fn the_cli_is_stale_when_a_cli_source_is_newer_but_not_when_an_effect_is() {
        let tmp = root("create-stale", true);
        let cli = cli_path(tmp.path());
        assert_eq!(cli_status(tmp.path()), CliStatus::Ready(cli.clone()));
        let later = std::fs::metadata(&cli).unwrap().modified().unwrap() + Duration::from_secs(60);
        let touch = |rel: &str| std::fs::File::options().write(true).open(tmp.join(rel)).unwrap().set_modified(later).unwrap();
        // editing an effect, its category's helpers, or the registry `new` rewrites itself: the CLI is as good as before
        for rel in [format!("{FX_DIR}/fire/torch.rs"), format!("{FX_DIR}/index.rs")] {
            touch(&rel);
        }
        tmp.put(&format!("{FX_DIR}/fire/_lib.rs"), "");
        touch(&format!("{FX_DIR}/fire/_lib.rs"));
        // nor is a document beside the sources: cargo does not rebuild for it
        tmp.put(&format!("{CLI_SOURCES}/cli/EGM.md"), "doc");
        touch(&format!("{CLI_SOURCES}/cli/EGM.md"));
        assert_eq!(newest_source(tmp.path()).unwrap().1, tmp.join(format!("{CLI_SOURCES}/cli/new.rs")));
        assert_eq!(cli_status(tmp.path()), CliStatus::Ready(cli.clone()));
        // a source of the CLI (the template lives in cli/new.rs) makes it stale
        touch(&format!("{CLI_SOURCES}/cli/new.rs"));
        let status = cli_status(tmp.path());
        assert_eq!(status, CliStatus::Stale { newer: PathBuf::from(format!("{CLI_SOURCES}/cli/new.rs")) });
        assert!(status.explain().unwrap().contains("cli/new.rs"));
    }

    // -- building the CLI

    fn fake_cargo(tmp: &Tmp, body: &str) -> PathBuf {
        exe(tmp, "bin/cargo", &format!("printf '%s\\n' \"$*\" > \"$0.args\"; printf '%s\\n' \"$PWD\" \"$CARGO_TARGET_DIR\" >> \"$0.args\"\n{body}"))
    }

    fn run_build(tmp: &Tmp, cargo: &Path) -> (BuildOutcome, Vec<String>) {
        let mut b = CliBuild::start_with(tmp.path(), cargo.as_os_str()).unwrap();
        let outcome = wait_for(|| b.poll().cloned());
        (outcome, b.tail())
    }

    #[test]
    fn the_build_runs_the_cargo_command_at_the_repository_and_keeps_its_output() {
        let tmp = root("create-build", false);
        let cargo = fake_cargo(&tmp, "echo 'Compiling a'; echo 'Compiling b' >&2; exit 0");
        let (outcome, tail) = run_build(&tmp, &cargo);
        assert_eq!(outcome, BuildOutcome::Built);
        assert_eq!(tail, ["Compiling a", "Compiling b"], "both streams, in the order they were written");
        let root = tmp.path().to_string_lossy().into_owned();
        assert_eq!(std::fs::read_to_string(format!("{}.args", cargo.display())).unwrap(), format!("build --release -p pixelfx-effects\n{root}\n{root}/target\n"));
    }

    #[test]
    fn a_failed_build_reports_its_status_and_only_the_end_of_its_output() {
        let tmp = root("create-build-fail", false);
        let cargo = fake_cargo(&tmp, "i=1; while [ $i -le 100 ]; do echo \"line $i\"; i=$((i+1)); done; echo 'error: could not compile' >&2; exit 101");
        let (outcome, tail) = run_build(&tmp, &cargo);
        let BuildOutcome::Failed { status, tail: kept } = outcome else { panic!("{outcome:?}") };
        assert!(status.contains("101"), "{status}");
        assert_eq!(kept.len(), TAIL_LINES);
        assert!(kept.contains(&"error: could not compile".to_string()) && kept.contains(&"line 100".to_string()) && !kept.contains(&"line 1".to_string()));
        assert_eq!(tail, kept);
    }

    #[test]
    fn a_cancelled_build_stops_cargo_and_what_it_started() {
        let tmp = root("create-build-cancel", false);
        let cargo = fake_cargo(&tmp, "sleep 60 &\necho $! > \"$0.child\"\necho started\nwait");
        let mut b = CliBuild::start_with(tmp.path(), cargo.as_os_str()).unwrap();
        wait_for(|| b.tail().contains(&"started".to_string()).then_some(()));
        let child: u32 = std::fs::read_to_string(format!("{}.child", cargo.display())).unwrap().trim().parse().unwrap();
        b.cancel();
        assert_eq!(wait_for(|| b.poll().cloned()), BuildOutcome::Cancelled);
        let gone = |pid: u32| std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().is_none_or(|s| s.rsplit(") ").next().is_some_and(|r| r.starts_with('Z')));
        wait_for(|| gone(child).then_some(()));
    }

    #[test]
    fn the_dialog_looks_at_the_cli_again_when_the_build_ends() {
        let tmp = root("create-dialog-build", true);
        let cli = cli_path(tmp.path());
        let keep = tmp.join("cli-copy");
        std::fs::copy(&cli, &keep).unwrap();
        std::fs::remove_file(&cli).unwrap();
        let cargo = fake_cargo(&tmp, &format!("mkdir -p target/release; cp -p {} target/release/pixelfx", keep.display()));
        let mut d = Dialog::new(&Project::pixelfx(tmp.path()), &tree(&fx_dir(tmp.path())), None);
        assert_eq!(d.cli, CliStatus::Missing);
        assert!(!d.tick(tmp.path()), "nothing runs");
        d.build = Some(CliBuild::start_with(tmp.path(), cargo.as_os_str()).unwrap());
        assert!(d.building());
        wait_for(|| (!d.tick(tmp.path())).then_some(()));
        assert_eq!((d.build_outcome.clone(), d.building()), (Some(BuildOutcome::Built), false));
        assert_eq!(d.cli, CliStatus::Ready(cli), "the new binary is found");
    }
}
