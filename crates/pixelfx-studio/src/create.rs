//! Creating an effect, without a window: the request and its checks, the `pixelfx` binary Studio runs (found, and built
//! when it is missing or too old), the run of `pixelfx new`, and the history entry the creation becomes. Studio never
//! writes the scaffold itself: the CLI does, so the template and the registry rewrite have one home.

use crate::editor::{Blocked, Editor};
use crate::history::{Pending, Scope};
use crate::scan::{fx_dir, scan, EffectEntry};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// The CLI binary, relative to the repository.
pub const CLI: &str = "target/release/pixelfx";
/// The sources the CLI is compared with: everything under it except the effects (`fx/`).
pub const CLI_SOURCES: &str = "crates/pixelfx-effects/src";
/// How many lines of a build's output are kept (the tail is what shows why it failed).
pub const TAIL_LINES: usize = 40;
/// What the editors say while the CLI runs.
pub const LOCK_REASON: &str = "An effect is being created: editing is paused until it is done.";

pub fn cli_path(repo: &Path) -> PathBuf {
    repo.join(CLI)
}

// ---------------------------------------------------------------------------------------------------------
// The request

/// What the author asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEffect {
    pub category: String,
    pub name: String,
    /// `--loop`: the scaffold is a loop, not a one-shot.
    pub looping: bool,
}

impl NewEffect {
    pub fn id(&self) -> String {
        format!("{}/{}", self.category, self.name)
    }

    /// `category/name` (the script's form) as a request.
    pub fn from_id(id: &str, looping: bool) -> Result<NewEffect, Invalid> {
        match id.split_once('/') {
            Some((category, name)) => Ok(NewEffect { category: category.to_string(), name: name.to_string(), looping }),
            None => Err(Invalid::NotAnId(id.to_string())),
        }
    }
}

/// Why a request is refused before anything runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// The script's `category/name` has no slash.
    NotAnId(String),
    UnknownCategory(String),
    EmptyName,
    /// The name breaks the CLI's rule; `suggestion` is the name with the offending characters turned into hyphens.
    BadName { name: String, suggestion: Option<String> },
    Exists(String),
}

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Invalid::NotAnId(s) => write!(f, "`{s}` is not `category/name`."),
            Invalid::UnknownCategory(c) if c.is_empty() => f.write_str("Pick a category."),
            Invalid::UnknownCategory(c) => write!(f, "There is no category `{c}`: pick one of the existing categories."),
            Invalid::EmptyName => f.write_str("Give the effect a name: lowercase words joined by hyphens, like `frost-ring`."),
            Invalid::BadName { name, suggestion } => {
                write!(f, "`{name}` is not a valid name: use lowercase letters, digits and hyphens only.")?;
                match suggestion {
                    Some(s) => write!(f, " Try `{s}`."),
                    None => Ok(()),
                }
            }
            Invalid::Exists(id) => write!(f, "`{id}` already exists: pick another name, or open it from the list."),
        }
    }
}

impl std::error::Error for Invalid {}

/// The CLI's rule for the category and the name (`pixelfx new`, `valid` of its `new.rs`, which the binary does not
/// export): not empty, and only `a-z`, `0-9` and `-`. `tests/create.rs` runs both on the same names.
pub fn valid_part(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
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

/// The categories a new effect can go in: those that have effects, in list order (the CLI would also make a new
/// directory, but a category is more than a directory: it has a catalog entry).
pub fn categories(entries: &[EffectEntry]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in entries {
        let c = e.category();
        if valid_part(c) && !out.iter().any(|x| x == c) {
            out.push(c.to_string());
        }
    }
    out
}

/// Whether the request can go to the CLI: an existing category, a name by the CLI's rule, an id nobody has.
pub fn validate(req: &NewEffect, entries: &[EffectEntry]) -> Result<(), Invalid> {
    if !categories(entries).contains(&req.category) {
        return Err(Invalid::UnknownCategory(req.category.clone()));
    }
    if req.name.is_empty() {
        return Err(Invalid::EmptyName);
    }
    if !valid_part(&req.name) {
        return Err(Invalid::BadName { name: req.name.clone(), suggestion: suggest(&req.name) });
    }
    if entries.iter().any(|e| e.id == req.id()) {
        return Err(Invalid::Exists(req.id()));
    }
    Ok(())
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
            CliStatus::Missing => Some(format!("The pixelfx command-line tool is not built yet (`{CLI}`). Studio runs it to write the new effect.")),
            CliStatus::Stale { newer } => Some(format!("The pixelfx command-line tool is older than its source (`{}`): build it again so the new effect gets the current template.", newer.display())),
        }
    }
}

/// The newest file under `<repo>/crates/pixelfx-effects/src` outside `src/fx` (the effects: editing one does not
/// change what `pixelfx new` does, and `new` itself rewrites `fx/index.rs`), with its time.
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
            } else if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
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

// ---------------------------------------------------------------------------------------------------------
// Running `pixelfx new`

/// What `pixelfx new` said and how it ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewOutput {
    pub ok: bool,
    /// The exit code; `None` when it did not start or a signal ended it.
    pub status: Option<i32>,
    /// On success the CLI's output (the path it wrote and the next steps); on failure its error output, verbatim.
    pub message: String,
}

/// `pixelfx new <id> [--loop]`, run on its own thread.
pub struct NewRun {
    done: Receiver<NewOutput>,
    output: Option<NewOutput>,
}

impl NewRun {
    /// Run `cli` with the working directory and `PIXELFX_ROOT` at `repo` (the CLI writes under `PIXELFX_ROOT`).
    pub fn start(repo: &Path, cli: &Path, req: &NewEffect) -> NewRun {
        let (tx, done) = mpsc::channel();
        let mut cmd = Command::new(cli);
        cmd.arg("new").arg(req.id());
        if req.looping {
            cmd.arg("--loop");
        }
        cmd.current_dir(repo).env("PIXELFX_ROOT", repo).stdin(Stdio::null());
        let cli = cli.to_path_buf();
        std::thread::spawn(move || {
            let out = match cmd.output() {
                Ok(o) if o.status.success() => NewOutput { ok: true, status: o.status.code(), message: String::from_utf8_lossy(&o.stdout).into_owned() },
                Ok(o) => NewOutput { ok: false, status: o.status.code(), message: String::from_utf8_lossy(&o.stderr).into_owned() },
                Err(e) => NewOutput { ok: false, status: None, message: format!("could not run {}: {e}", cli.display()) },
            };
            let _ = tx.send(out);
        });
        NewRun { done, output: None }
    }

    pub fn poll(&mut self) -> Option<&NewOutput> {
        if self.output.is_none() {
            self.output = self.done.try_recv().ok();
        }
        self.output.as_ref()
    }
}

// ---------------------------------------------------------------------------------------------------------
// One creation: checks, snapshot, run, history entry

/// Why a creation did not start. Nothing was written.
#[derive(Debug, PartialEq, Eq)]
pub enum StartError {
    /// An agent turn runs, or the open effect has unsaved edits.
    Blocked(Blocked),
    Invalid(Invalid),
    Cli(CliStatus),
    Snapshot(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Blocked(b) => b.fmt(f),
            StartError::Invalid(i) => i.fmt(f),
            StartError::Cli(c) => f.write_str(&c.explain().unwrap_or_default()),
            StartError::Snapshot(e) => write!(f, "Nothing was created: the history snapshot failed: {e}"),
        }
    }
}

impl std::error::Error for StartError {}

/// How a creation ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finished {
    /// The scaffold is written; `entry` is its history entry.
    Created { id: String, entry: Option<u32> },
    /// The CLI refused or failed: its exit code and message, verbatim. `entry` is set when it changed files anyway.
    Failed { id: String, status: Option<i32>, message: String, entry: Option<u32> },
}

impl Finished {
    /// One line for the notice and the script's status.
    pub fn summary(&self) -> String {
        match self {
            Finished::Created { id, entry } => format!("created {id}{}", entry.map_or_else(String::new, |n| format!(" (history entry {n})"))),
            Finished::Failed { id, status, message, .. } => format!("`pixelfx new {id}` failed ({}): {}", status.map_or_else(|| "no exit code".to_string(), |s| format!("exit {s}")), message.trim_end()),
        }
    }
}

/// A creation under way: the editors are locked, the tree is snapshotted, the CLI runs.
pub struct Creation {
    req: NewEffect,
    pending: Option<Pending>,
    run: NewRun,
}

impl Creation {
    /// Check, snapshot the tree as one history entry labelled with the new id, lock the editors, and start the CLI.
    /// The checks read the files again, so an effect an agent made a moment ago counts.
    pub fn start(editor: &mut Editor, repo: &Path, req: NewEffect) -> Result<Creation, StartError> {
        if let Some(b) = editor.tree_blocked() {
            return Err(StartError::Blocked(b));
        }
        validate(&req, &scan(&fx_dir(repo))).map_err(StartError::Invalid)?;
        let cli = match cli_status(repo) {
            CliStatus::Ready(cli) => cli,
            other => return Err(StartError::Cli(other)),
        };
        let pending = editor.history_mut().begin(&format!("New effect {}", req.id()), &Scope::tree()).map_err(|e| StartError::Snapshot(e.to_string()))?;
        editor.lock(Some(LOCK_REASON.to_string()));
        let run = NewRun::start(repo, &cli, &req);
        Ok(Creation { req, pending: Some(pending), run })
    }

    pub fn request(&self) -> &NewEffect {
        &self.req
    }

    /// When the CLI has ended: unlock the editors and keep what it changed as the history entry.
    pub fn poll(&mut self, editor: &mut Editor) -> Option<Finished> {
        let out = self.run.poll()?.clone();
        if editor.locked() == Some(LOCK_REASON) {
            editor.lock(None);
        }
        let entry = self.pending.take().and_then(|p| editor.history_mut().finish(p).ok().flatten());
        let id = self.req.id();
        Some(if out.ok { Finished::Created { id, entry } } else { Finished::Failed { id, status: out.status, message: out.message, entry } })
    }
}

// ---------------------------------------------------------------------------------------------------------
// The dialog

/// The "New effect" dialog's state: what is typed and chosen, and what the CLI binary needs.
pub struct Dialog {
    pub category: String,
    pub name: String,
    pub looping: bool,
    pub cli: CliStatus,
    /// The CLI build, while it runs and after it ended (its outcome stays until the next build starts).
    build: Option<CliBuild>,
    /// How the last build ended; `None` while it runs.
    pub build_outcome: Option<BuildOutcome>,
    /// What the last attempt to create said (a refusal or the CLI's error); cleared when the request changes.
    pub error: Option<String>,
}

impl Dialog {
    /// A dialog for `entries`' categories, on the category of the open effect (else the first).
    pub fn new(repo: &Path, entries: &[EffectEntry], open_id: Option<&str>) -> Dialog {
        let cats = categories(entries);
        let open = open_id.and_then(|id| id.split_once('/')).map(|(c, _)| c);
        let category = open.filter(|c| cats.iter().any(|x| x == c)).map(str::to_string).or_else(|| cats.first().cloned()).unwrap_or_default();
        Dialog { category, name: String::new(), looping: false, cli: cli_status(repo), build: None, build_outcome: None, error: None }
    }

    pub fn request(&self) -> NewEffect {
        NewEffect { category: self.category.clone(), name: self.name.clone(), looping: self.looping }
    }

    /// What is wrong with the request as typed (nothing, when it is fine). An empty name is reported too: the dialog
    /// shows it only once something was typed.
    pub fn problem(&self, entries: &[EffectEntry]) -> Option<Invalid> {
        validate(&self.request(), entries).err()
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
    use crate::edit::hash;
    use crate::scan::FX_DIR;
    use crate::testutil::Tmp;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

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

    /// A `pixelfx` that does what the real one does for `new` and `index` as far as Studio can tell: refuses an existing
    /// file with exit 1, writes a scaffold (a `loop=yes` line with `--loop`), and writes `fx/index.rs` from the files.
    /// `*/boom` fails with exit 7.
    fn fake_cli(tmp: &Tmp) -> PathBuf {
        exe(
            tmp,
            CLI,
            r#"cd "$PIXELFX_ROOT" || exit 3
fx=crates/pixelfx-effects/src/fx
printf '%s\n' "$PWD" > "$PIXELFX_ROOT/ran-in"
printf '%s\n' "$*" > "$PIXELFX_ROOT/ran-with"
gen() { for f in "$fx"/*/*.rs; do f=${f#"$fx"/}; echo "// registry ${f%.rs}"; done > "$fx/index.rs"; }
case "$1" in
new)
  case "$2" in */boom) echo "boom: nope" >&2; exit 7;; esac
  f="$fx/$2.rs"
  if [ -e "$f" ]; then echo "$f already exists" >&2; exit 1; fi
  mkdir -p "$(dirname "$f")"
  echo "loop=${3:+yes}" > "$f"
  gen
  echo "wrote $f";;
index) gen;;
esac
"#,
        )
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

    fn entries(ids: &[&str]) -> Vec<EffectEntry> {
        ids.iter().map(|id| EffectEntry { id: (*id).to_string(), path: PathBuf::new(), lib_path: None }).collect()
    }

    fn req(category: &str, name: &str, looping: bool) -> NewEffect {
        NewEffect { category: category.into(), name: name.into(), looping }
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

    fn finish(c: &mut Creation, ed: &mut Editor) -> Finished {
        wait_for(|| c.poll(ed))
    }

    fn bytes(tmp: &Tmp, rels: &[&str]) -> Vec<u64> {
        rels.iter().map(|r| hash(&std::fs::read(tmp.join(r)).unwrap())).collect()
    }

    const TRACKED: [&str; 3] = ["crates/pixelfx-effects/src/fx/index.rs", "README.md", "docs/CATALOG.md"];

    // -- the request

    #[test]
    fn names_follow_the_clis_rule_and_the_message_says_what_to_do() {
        let e = entries(&["fire/torch", "fire/ember", "ice/frost"]);
        for ok in ["frost-ring", "a", "2-fast", "-x-", "a--b", "x1"] {
            assert_eq!(validate(&req("fire", ok, false), &e), Ok(()), "{ok}");
        }
        let bad = |name: &str| match validate(&req("fire", name, false), &e) {
            Err(Invalid::BadName { suggestion, .. }) => suggestion,
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(bad("Frost Ring").as_deref(), Some("frost-ring"));
        assert_eq!(bad("frost_ring").as_deref(), Some("frost-ring"));
        assert_eq!(bad("  Ice  Lance!").as_deref(), Some("ice-lance"));
        assert_eq!(bad("a/b").as_deref(), Some("a-b"));
        assert_eq!(bad("!!!"), None);
        assert_eq!(validate(&req("fire", "", false), &e), Err(Invalid::EmptyName));
        let msg = validate(&req("fire", "Frost Ring", false), &e).unwrap_err().to_string();
        assert!(msg.contains("`Frost Ring`") && msg.contains("lowercase letters, digits and hyphens") && msg.contains("Try `frost-ring`"), "{msg}");
    }

    #[test]
    fn the_category_must_exist_and_the_id_must_be_free() {
        let e = entries(&["fire/torch", "ice/frost", "ice/shard"]);
        assert_eq!(categories(&e), ["fire", "ice"]);
        assert_eq!(validate(&req("arcane", "ring", false), &e), Err(Invalid::UnknownCategory("arcane".into())));
        assert_eq!(validate(&req("", "ring", false), &e), Err(Invalid::UnknownCategory(String::new())));
        assert_eq!(validate(&req("ice", "frost", false), &e), Err(Invalid::Exists("ice/frost".into())));
        assert_eq!(validate(&req("fire", "frost", true), &e), Ok(()), "the same name in another category is another id");
        assert!(Invalid::Exists("ice/frost".into()).to_string().contains("already exists"));
        assert_eq!(NewEffect::from_id("ice/frost", true), Ok(req("ice", "frost", true)));
        assert!(NewEffect::from_id("frost", false).is_err());
    }

    #[test]
    fn the_dialog_starts_on_the_open_effects_category() {
        let tmp = root("create-dialog", false);
        let e = entries(&["fire/torch", "ice/frost"]);
        assert_eq!(Dialog::new(tmp.path(), &e, Some("ice/frost")).category, "ice");
        assert_eq!(Dialog::new(tmp.path(), &e, None).category, "fire");
        assert_eq!(Dialog::new(tmp.path(), &e, Some("gone/x")).category, "fire");
        let mut d = Dialog::new(tmp.path(), &e, None);
        assert_eq!(d.problem(&e), Some(Invalid::EmptyName));
        d.name = "ember".into();
        assert_eq!(d.problem(&e), None);
        assert_eq!(d.request(), req("fire", "ember", false));
    }

    // -- the CLI binary

    #[test]
    fn a_missing_cli_is_offered_a_build_not_an_error() {
        let tmp = root("create-missing", false);
        assert_eq!(cli_status(tmp.path()), CliStatus::Missing);
        let mut ed = Editor::new(tmp.path()).unwrap();
        let err = Creation::start(&mut ed, tmp.path(), req("fire", "ember", false)).err().expect("refused");
        assert_eq!(err, StartError::Cli(CliStatus::Missing));
        assert!(err.to_string().contains("not built yet"), "{err}");
        assert!(!tmp.join(format!("{FX_DIR}/fire/ember.rs")).exists());
        assert!(ed.history().entries().is_empty() && ed.locked().is_none());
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
        assert_eq!(newest_source(tmp.path()).unwrap().1, tmp.join(format!("{CLI_SOURCES}/cli/new.rs")));
        assert_eq!(cli_status(tmp.path()), CliStatus::Ready(cli.clone()));
        // a source of the CLI (the template lives in cli/new.rs) makes it stale
        touch(&format!("{CLI_SOURCES}/cli/new.rs"));
        let status = cli_status(tmp.path());
        assert_eq!(status, CliStatus::Stale { newer: PathBuf::from(format!("{CLI_SOURCES}/cli/new.rs")) });
        assert!(status.explain().unwrap().contains("cli/new.rs"));
        let mut ed = Editor::new(tmp.path()).unwrap();
        assert!(matches!(Creation::start(&mut ed, tmp.path(), req("fire", "ember", false)), Err(StartError::Cli(CliStatus::Stale { .. }))));
        assert!(!tmp.join(format!("{FX_DIR}/fire/ember.rs")).exists());
    }

    // -- one creation

    #[test]
    fn a_creation_is_one_history_entry_and_reverting_it_restores_the_tracked_files() {
        let tmp = root("create-flow", true);
        let mut ed = Editor::new(tmp.path()).unwrap();
        let before = bytes(&tmp, &TRACKED);
        let mut c = Creation::start(&mut ed, tmp.path(), req("fire", "ember-ring", false)).unwrap();
        assert_eq!(ed.locked(), Some(LOCK_REASON), "one writer at a time while the CLI runs");
        assert_eq!(finish(&mut c, &mut ed), Finished::Created { id: "fire/ember-ring".into(), entry: Some(1) });
        assert_eq!(ed.locked(), None);
        // the CLI ran at the repository with PIXELFX_ROOT there, with the id and no flag
        assert_eq!(std::fs::canonicalize(tmp.read("ran-in").trim()).unwrap(), tmp.path().canonicalize().unwrap());
        assert_eq!(tmp.read("ran-with"), "new fire/ember-ring\n");
        let scaffold = tmp.join(format!("{FX_DIR}/fire/ember-ring.rs"));
        assert_eq!(std::fs::read_to_string(&scaffold).unwrap(), "loop=\n");
        let ids: Vec<String> = scan(&fx_dir(tmp.path())).into_iter().map(|e| e.id).collect();
        assert_eq!(ids, ["fire/ember-ring", "fire/torch", "ice/frost"]);
        // one entry, labelled with the id, with the new file and the registry
        let h = ed.history();
        assert_eq!(h.entries().len(), 1);
        let e = &h.entries()[0];
        assert_eq!(e.label, "New effect fire/ember-ring");
        let mut changes: Vec<_> = e.changes.iter().map(|c| (c.path.to_string_lossy().into_owned(), c.kind)).collect();
        changes.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(changes, [(format!("{FX_DIR}/fire/ember-ring.rs"), crate::history::ChangeKind::Created), (format!("{FX_DIR}/index.rs"), crate::history::ChangeKind::Modified)]);
        assert_ne!(bytes(&tmp, &TRACKED), before);

        let r = ed.revert(1, false).unwrap();
        assert_eq!(r.removed.len(), 1);
        assert!(!scaffold.exists());
        assert_eq!(bytes(&tmp, &TRACKED), before, "index.rs, README.md and docs/CATALOG.md are what they were");
        assert!(scan(&fx_dir(tmp.path())).iter().all(|e| e.id != "fire/ember-ring"));
    }

    #[test]
    fn loops_reaches_the_cli_as_the_flag() {
        let tmp = root("create-loop", true);
        let mut ed = Editor::new(tmp.path()).unwrap();
        let mut c = Creation::start(&mut ed, tmp.path(), req("ice", "glint", true)).unwrap();
        assert!(matches!(finish(&mut c, &mut ed), Finished::Created { .. }));
        assert_eq!(tmp.read("ran-with"), "new ice/glint --loop\n");
        assert_eq!(tmp.read(&format!("{FX_DIR}/ice/glint.rs")), "loop=yes\n");
    }

    #[test]
    fn an_existing_id_is_refused_before_the_cli_and_with_the_clis_own_message_when_it_gets_there() {
        let tmp = root("create-exists", true);
        let mut ed = Editor::new(tmp.path()).unwrap();
        let err = Creation::start(&mut ed, tmp.path(), req("fire", "torch", false)).err().expect("refused");
        assert_eq!(err, StartError::Invalid(Invalid::Exists("fire/torch".into())));
        assert!(err.to_string().contains("`fire/torch` already exists"));
        assert!(!tmp.join("ran-with").exists() && ed.history().entries().is_empty() && ed.locked().is_none());
        // someone else's file appearing between the check and the run: the CLI says no, and its words are kept
        let out = wait_for_run(tmp.path(), &req("fire", "torch", false));
        assert_eq!((out.ok, out.status), (false, Some(1)));
        assert_eq!(out.message, "crates/pixelfx-effects/src/fx/fire/torch.rs already exists\n");
        assert_eq!(tmp.read(&format!("{FX_DIR}/fire/torch.rs")), SRC, "the file is untouched");
    }

    fn wait_for_run(repo: &Path, req: &NewEffect) -> NewOutput {
        let mut run = NewRun::start(repo, &cli_path(repo), req);
        wait_for(|| run.poll().cloned())
    }

    #[test]
    fn a_failing_cli_leaves_no_entry_and_unlocks_and_reports_its_status_and_message() {
        let tmp = root("create-fail", true);
        let mut ed = Editor::new(tmp.path()).unwrap();
        let mut c = Creation::start(&mut ed, tmp.path(), req("fire", "boom", false)).unwrap();
        let done = finish(&mut c, &mut ed);
        assert_eq!(done, Finished::Failed { id: "fire/boom".into(), status: Some(7), message: "boom: nope\n".into(), entry: None });
        assert_eq!(done.summary(), "`pixelfx new fire/boom` failed (exit 7): boom: nope");
        assert!(ed.locked().is_none() && ed.history().entries().is_empty());
    }

    #[test]
    fn nothing_is_written_while_the_open_effect_has_unsaved_edits_or_an_agent_works() {
        let tmp = root("create-dirty", true);
        let mut ed = Editor::new(tmp.path()).unwrap();
        ed.open(&EffectEntry { id: "fire/torch".into(), path: tmp.join(format!("{FX_DIR}/fire/torch.rs")), lib_path: None }).unwrap();
        ed.built();
        let before = bytes(&tmp, &TRACKED);
        assert!(ed.set_option("n", None, json!(3)).is_some() && ed.dirty());
        let err = Creation::start(&mut ed, tmp.path(), req("ice", "glint", false)).err().expect("refused");
        assert_eq!(err, StartError::Blocked(Blocked::Unsaved));
        assert!(err.to_string().contains("unsaved changes"));
        assert!(!tmp.join(format!("{FX_DIR}/ice/glint.rs")).exists() && !tmp.join("ran-with").exists());
        assert_eq!((ed.history().entries().len(), bytes(&tmp, &TRACKED)), (0, before.clone()));
        // after a discard it goes; an agent turn refuses it again with the turn's reason
        ed.discard();
        ed.lock(Some("The agent is working.".into()));
        let err = Creation::start(&mut ed, tmp.path(), req("ice", "glint", false)).err().expect("refused");
        assert_eq!(err, StartError::Blocked(Blocked::Locked("The agent is working.".into())));
        assert_eq!(err.to_string(), "The agent is working.");
        assert!(!tmp.join(format!("{FX_DIR}/ice/glint.rs")).exists());
        assert_eq!(ed.locked(), Some("The agent is working."), "the turn's lock is left alone");
        ed.lock(None);
        let mut c = Creation::start(&mut ed, tmp.path(), req("ice", "glint", false)).unwrap();
        assert!(matches!(finish(&mut c, &mut ed), Finished::Created { .. }));
    }

    #[test]
    fn a_turn_that_locked_the_editors_during_the_run_keeps_its_lock() {
        let tmp = root("create-turn", true);
        let mut ed = Editor::new(tmp.path()).unwrap();
        let mut c = Creation::start(&mut ed, tmp.path(), req("ice", "glint", false)).unwrap();
        ed.lock(Some("The agent is working.".into()));
        assert!(matches!(finish(&mut c, &mut ed), Finished::Created { .. }));
        assert_eq!(ed.locked(), Some("The agent is working."));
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
        let e = entries(&["fire/torch"]);
        let mut d = Dialog::new(tmp.path(), &e, None);
        assert_eq!(d.cli, CliStatus::Missing);
        assert!(!d.tick(tmp.path()), "nothing runs");
        d.build = Some(CliBuild::start_with(tmp.path(), cargo.as_os_str()).unwrap());
        assert!(d.building());
        wait_for(|| (!d.tick(tmp.path())).then_some(()));
        assert_eq!((d.build_outcome.clone(), d.building()), (Some(BuildOutcome::Built), false));
        assert_eq!(d.cli, CliStatus::Ready(cli), "the new binary is found");
    }
}
