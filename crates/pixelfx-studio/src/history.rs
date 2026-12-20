//! Session history: snapshots of the files an edit or an agent turn may change, kept under
//! `target/studio/history/<session>/<n>/` for undo while Studio runs. Each snapshot is pruned to the files that
//! changed. Git is the durable history, so the session directory is deleted on exit, and a leftover one from a crash at
//! the next start; a session's owner lock (`.lock`, held for its lifetime) keeps another Studio from deleting it.

use crate::edit::hash;
use crate::project::Project;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What a snapshot covers.
#[derive(Clone, Debug, Default)]
pub struct Scope {
    /// The effects tree, `README.md` and `docs/CATALOG.md` (what `pixelfx new` and `pixelfx index` rewrite).
    pub tree: bool,
    /// Further files, absolute or relative to the repository.
    pub files: Vec<PathBuf>,
}

impl Scope {
    pub fn tree() -> Scope {
        Scope { tree: true, files: Vec::new() }
    }
    pub fn file(p: impl Into<PathBuf>) -> Scope {
        Scope { tree: false, files: vec![p.into()] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Modified,
    Created,
    Deleted,
}

/// One file an entry changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Relative to the repository.
    pub path: PathBuf,
    pub kind: ChangeKind,
    /// The content hash the change ended with; `None` when the file is gone.
    pub end_hash: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub n: u32,
    pub label: String,
    pub time: SystemTime,
    pub changes: Vec<Change>,
    /// Undone by a revert (see `History::revert`).
    pub reverted: bool,
}

/// A snapshot taken and not yet finished.
pub struct Pending {
    n: u32,
    label: String,
    scope: Scope,
    /// Each file the snapshot looked at with its hash then; `None` when it did not exist.
    before: BTreeMap<PathBuf, Option<u64>>,
}

#[derive(Debug)]
pub enum RevertError {
    NoSuchEntry(u32),
    /// Files that no longer hold what the entry left in them (someone edited them after).
    Refused(Vec<PathBuf>),
    Io(io::Error),
}

impl std::fmt::Display for RevertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RevertError::NoSuchEntry(n) => write!(f, "no history entry {n}"),
            RevertError::Refused(p) => write!(f, "changed since: {}", p.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")),
            RevertError::Io(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for RevertError {}
impl From<io::Error> for RevertError {
    fn from(e: io::Error) -> Self {
        RevertError::Io(e)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Indexed {
    /// No effect or helper file was created or removed.
    NotNeeded,
    Ran,
    Failed(String),
}

#[derive(Debug)]
pub struct Reverted {
    pub restored: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    /// The entry the revert became, when it changed anything.
    pub entry: Option<u32>,
    pub index: Indexed,
}

/// Whether an entry can be reverted now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Revertable,
    /// These files were edited after the entry ended.
    EditedSince(Vec<PathBuf>),
    Reverted,
}

/// One file of an entry's diff: before the entry (the snapshot) against the file now.
pub struct FileDiff {
    pub path: PathBuf,
    pub patch: String,
}

pub struct History {
    project: Project,
    dir: PathBuf,
    /// The text of the last index run's failure, until a run succeeds.
    index_failure: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    entries: Vec<Entry>,
    next: u32,
    /// The owner lock: held while this session lives (the OS drops it if the process dies), so another Studio can
    /// tell a live session from a crashed one.
    _lock: std::fs::File,
}

/// The lock file inside a session directory.
const LOCK: &str = ".lock";

/// Whether a Studio still holds the session directory's lock. A directory without a lock file has no owner.
fn owner_alive(dir: &Path) -> bool {
    let Ok(f) = std::fs::OpenOptions::new().write(true).open(dir.join(LOCK)) else { return false };
    matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock))
}

impl History {
    /// Start a session: remove the session directories whose owner is dead (a crash left them), make this one.
    /// `index` runs with the project's CLI (`create::cli_path(&project.cli_home)`), looked up when it runs, not now.
    pub fn start(project: &Project) -> io::Result<History> {
        let root = crate::preview::studio_dir(&project.root).join("history");
        let millis = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        // the counter keeps two sessions of one process apart when they start in the same millisecond
        static SESSIONS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let seq = SESSIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = root.join(format!("{}-{millis}-{seq}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        // this session's lock comes first, so a Studio starting at the same moment sees it held
        let lock = std::fs::OpenOptions::new().create(true).truncate(true).write(true).open(dir.join(LOCK))?;
        lock.try_lock().map_err(|e| io::Error::other(format!("cannot lock {}: {e}", dir.display())))?;
        for e in std::fs::read_dir(&root)? {
            let p = e?.path();
            if p == dir {
                continue;
            }
            if !p.is_dir() {
                std::fs::remove_file(&p)?;
            } else if !owner_alive(&p) {
                std::fs::remove_dir_all(&p)?;
            }
        }
        Ok(History { project: project.clone(), dir, index_failure: Default::default(), entries: Vec::new(), next: 1, _lock: lock })
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    /// Oldest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    pub fn entry(&self, n: u32) -> Option<&Entry> {
        self.entries.iter().find(|e| e.n == n)
    }

    fn rel(&self, p: &Path) -> PathBuf {
        p.strip_prefix(&self.project.root).unwrap_or(p).to_path_buf()
    }

    /// The files `scope` covers that exist now, relative to the repository.
    fn covered(&self, scope: &Scope) -> io::Result<Vec<PathBuf>> {
        let mut out: Vec<PathBuf> = scope.files.iter().map(|f| self.rel(f)).collect();
        if scope.tree {
            walk(&self.project.root, self.project.fx_rel(), &mut out)?;
            // a game's registry is generated: a snapshot never holds it, so no revert can put an old one back
            if self.generated_index() {
                let index = self.project.fx_rel().join("index.rs");
                out.retain(|p| *p != index);
            }
            for f in self.project.tracked() {
                out.push(PathBuf::from(f));
            }
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    /// Whether `index.rs` is left out of snapshots and rebuilt after every turn and revert: in a game it is only the
    /// registry of the effect files. (The pixelfx repository's index run also rewrites README and catalog, and its
    /// snapshots keep the registry: its CLI is needed to rebuild it, and a missing one must not leave it stale.)
    fn generated_index(&self) -> bool {
        self.project.kind == crate::project::Kind::Game
    }

    /// Copy what `scope` covers.
    pub fn begin(&mut self, label: &str, scope: &Scope) -> io::Result<Pending> {
        let n = self.next;
        self.next += 1;
        let mut before = BTreeMap::new();
        for rel in self.covered(scope)? {
            let src = self.project.root.join(&rel);
            match std::fs::read(&src) {
                Ok(bytes) => {
                    let dst = self.dir.join(n.to_string()).join(&rel);
                    std::fs::create_dir_all(dst.parent().expect("a file path"))?;
                    std::fs::write(&dst, &bytes)?;
                    before.insert(rel, Some(hash(&bytes)));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    before.insert(rel, None);
                }
                Err(e) => return Err(e),
            }
        }
        Ok(Pending { n, label: label.to_string(), scope: scope.clone(), before })
    }

    /// Keep what changed since `begin`. The entry's number, or `None` (and nothing kept) when nothing changed.
    pub fn finish(&mut self, p: Pending) -> io::Result<Option<u32>> {
        let snap = self.dir.join(p.n.to_string());
        let mut paths: Vec<PathBuf> = p.before.keys().cloned().collect();
        paths.extend(self.covered(&p.scope)?);
        paths.sort();
        paths.dedup();
        let mut changes = Vec::new();
        for rel in paths {
            let was = p.before.get(&rel).copied().flatten();
            let now = match std::fs::read(self.project.root.join(&rel)) {
                Ok(b) => Some(hash(&b)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            let kind = match (was, now) {
                (Some(a), Some(b)) if a == b => {
                    let _ = std::fs::remove_file(snap.join(&rel));
                    continue;
                }
                (Some(_), Some(_)) => ChangeKind::Modified,
                (Some(_), None) => ChangeKind::Deleted,
                (None, Some(_)) => ChangeKind::Created,
                (None, None) => continue,
            };
            changes.push(Change { path: rel, kind, end_hash: now });
        }
        if changes.is_empty() {
            let _ = std::fs::remove_dir_all(&snap);
            return Ok(None);
        }
        prune_empty_dirs(&snap);
        self.entries.push(Entry { n: p.n, label: p.label, time: SystemTime::now(), changes, reverted: false });
        Ok(Some(p.n))
    }

    fn current_hash(&self, rel: &Path) -> Option<u64> {
        std::fs::read(self.project.root.join(rel)).ok().map(|b| hash(&b))
    }

    /// The files whose content is not what the entry left.
    fn edited_since(&self, e: &Entry) -> Vec<PathBuf> {
        e.changes.iter().filter(|c| self.current_hash(&c.path) != c.end_hash).map(|c| c.path.clone()).collect()
    }

    pub fn status(&self, n: u32) -> Option<Status> {
        let e = self.entry(n)?;
        if e.reverted {
            return Some(Status::Reverted);
        }
        let edited = self.edited_since(e);
        Some(if edited.is_empty() { Status::Revertable } else { Status::EditedSince(edited) })
    }

    pub fn diff(&self, n: u32) -> io::Result<Vec<FileDiff>> {
        let e = self.entry(n).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no history entry {n}")))?;
        let text = |p: PathBuf| std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
        Ok(e.changes
            .iter()
            .map(|c| {
                let old = (c.kind != ChangeKind::Created).then(|| text(self.dir.join(n.to_string()).join(&c.path))).flatten();
                let now = text(self.project.root.join(&c.path));
                FileDiff { path: c.path.clone(), patch: crate::textdiff::unified(&c.path.to_string_lossy(), old.as_deref(), now.as_deref()) }
            })
            .collect())
    }

    /// Put back what entry `n` changed. Refuses (naming the files) when any file differs from what the entry left,
    /// unless `force`. The revert is snapshotted itself, so it can be reverted.
    pub fn revert(&mut self, n: u32, force: bool) -> Result<Reverted, RevertError> {
        let entry = self.entry(n).ok_or(RevertError::NoSuchEntry(n))?.clone();
        let edited = self.edited_since(&entry);
        if !force && !edited.is_empty() {
            return Err(RevertError::Refused(edited));
        }
        let mut scope = Scope::tree();
        scope.files = entry.changes.iter().map(|c| c.path.clone()).collect();
        let pending = self.begin(&format!("Revert: {}", entry.label), &scope)?;
        let (mut restored, mut removed, mut effect_changed) = (Vec::new(), Vec::new(), false);
        for c in &entry.changes {
            let dst = self.project.root.join(&c.path);
            match c.kind {
                ChangeKind::Created => {
                    effect_changed |= self.mounted(&c.path, std::fs::read(&dst).ok().as_deref());
                    match std::fs::remove_file(&dst) {
                        Ok(()) => {}
                        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                        Err(e) => return Err(e.into()),
                    }
                    removed.push(c.path.clone());
                }
                ChangeKind::Modified | ChangeKind::Deleted => {
                    let now = std::fs::read(&dst).ok();
                    std::fs::create_dir_all(dst.parent().expect("a file path"))?;
                    let snap = self.dir.join(n.to_string()).join(&c.path);
                    std::fs::copy(&snap, &dst)?;
                    restored.push(c.path.clone());
                    effect_changed |= self.mounted(&c.path, now.as_deref()) != self.mounted(&c.path, std::fs::read(&dst).ok().as_deref());
                }
            }
        }
        let index = if effect_changed || self.generated_index() { self.run_index() } else { Indexed::NotNeeded };
        let rev = self.finish(pending)?;
        if let Some(e) = self.entries.iter_mut().find(|e| e.n == n) {
            e.reverted = true;
        }
        Ok(Reverted { restored, removed, entry: rev, index })
    }

    /// Whether `pixelfx index` mounts the file `rel` with this content (`None`: it does not exist): a registry file,
    /// and an effect that is not a draft (an empty or whitespace-only file is left out).
    fn mounted(&self, rel: &Path, content: Option<&[u8]>) -> bool {
        let Some(bytes) = content else { return false };
        let helper = rel.file_name().is_some_and(|f| f.to_string_lossy().starts_with('_'));
        is_registry_file(rel, self.project.fx_rel()) && (helper || !crate::scan::is_draft_bytes(bytes))
    }

    /// A turn ended (`n`: its entry, `None` when it changed nothing). In a game `index.rs` is regenerated every time,
    /// whatever the turn did: another turn's snapshot or revert may have touched the effect files meanwhile.
    pub fn reindex_after_turn(&self, n: Option<u32>) -> Indexed {
        match n {
            Some(n) => self.reindex_if_needed(n),
            None if self.generated_index() => self.run_index(),
            None => Indexed::NotNeeded,
        }
    }

    /// The turn that became entry `n` ended: in the pixelfx repository run `pixelfx index` when it changed whether the registry mounts a file
    /// (an effect that is not a draft, or a `_*.rs` helper), as a revert does. A safety net: the preview mirrors helpers directly, so it
    /// builds either way while the game's `index.rs` would never mount a new `_lib.rs`.
    pub fn reindex_if_needed(&self, n: u32) -> Indexed {
        if self.generated_index() {
            return self.run_index();
        }
        let Some(entry) = self.entry(n) else { return Indexed::NotNeeded };
        let flips = |c: &Change| {
            let before = (c.kind != ChangeKind::Created).then(|| std::fs::read(self.dir.join(n.to_string()).join(&c.path)).ok()).flatten();
            let after = std::fs::read(self.project.root.join(&c.path)).ok();
            self.mounted(&c.path, before.as_deref()) != self.mounted(&c.path, after.as_deref())
        };
        if entry.changes.iter().any(flips) {
            self.run_index()
        } else {
            Indexed::NotNeeded
        }
    }

    /// `pixelfx index` for the project: the registry, catalog and README follow the effect files.
    fn run_index(&self) -> Indexed {
        self.index_job().run()
    }

    /// The index run as a value that can leave this thread (it shares the stored failure): what a tool's retry runs.
    pub fn index_job(&self) -> IndexJob {
        IndexJob { project: self.project.clone(), failure: self.index_failure.clone() }
    }

    /// The failure of the last index run (turn end, revert), with the exact command; `None` once a run succeeded.
    pub fn index_failure(&self) -> Option<String> {
        self.index_failure.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// End the session: delete its directory (a process that exits without dropping the history calls this).
    pub fn end(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        self.entries.clear();
    }

    pub fn close(mut self) {
        self.end();
    }
}

/// One way to run the project's index command; a run stores its failure (or clears it) in the history it came from.
#[derive(Clone)]
pub struct IndexJob {
    project: Project,
    failure: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

impl IndexJob {
    pub fn run(&self) -> Indexed {
        let r = self.run_once();
        *self.failure.lock().unwrap_or_else(|e| e.into_inner()) = match &r {
            Indexed::Failed(why) => Some(why.clone()),
            _ => None,
        };
        r
    }

    fn run_once(&self) -> Indexed {
        // an old binary ignores `PIXELFX_FX_DIR` and would rewrite the pixelfx checkout instead of the project
        let project = &self.project;
        let cmd = match crate::create::cli_status(&project.cli_home) {
            crate::create::CliStatus::Ready(cmd) => cmd,
            crate::create::CliStatus::Missing => return Indexed::Failed(format!("the pixelfx binary was not found: build it (\"Build the CLI\" in New effect, or `cargo build --release -p pixelfx-effects` in {}), then run `{}`", project.cli_home.display(), crate::host_tools::index_command(project))),
            crate::create::CliStatus::Stale { newer } => return Indexed::Failed(format!("the pixelfx binary is older than {}: rebuild it (\"Build the CLI\" in New effect, or `cargo build --release -p pixelfx-effects` in {}), then run `{}`", newer.display(), project.cli_home.display(), crate::host_tools::index_command(project))),
        };
        let mut c = std::process::Command::new(&cmd);
        c.arg("index");
        project.cli_env(&mut c);
        match c.output() {
            Ok(o) if o.status.success() => Indexed::Ran,
            Ok(o) => Indexed::Failed(format!("`{}` failed: {}", crate::host_tools::index_command(project), String::from_utf8_lossy(&o.stderr).trim())),
            Err(e) => Indexed::Failed(format!("could not run {}: {e}", cmd.display())),
        }
    }
}

impl Drop for History {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A file `index.rs` mounts: a `.rs` file under the effects directory at any depth, in folders none of which starts
/// with `_` (an effect, or a `_*.rs` helper such as `_lib.rs`). A file directly in the effects directory counts only
/// when it is a helper: `index.rs` and the repository's `categories.rs` are not mounted by the registry.
fn is_registry_file(rel: &Path, fx_rel: &Path) -> bool {
    let Ok(rest) = rel.strip_prefix(fx_rel) else { return false };
    let parts: Vec<_> = rest.components().map(|c| c.as_os_str().to_string_lossy()).collect();
    let Some((file, folders)) = parts.split_last() else { return false };
    file.ends_with(".rs") && folders.iter().all(|f| !f.starts_with('_')) && (!folders.is_empty() || file.starts_with('_'))
}

/// Every file under `repo/dir`, relative to `repo`.
fn walk(repo: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let rd = match std::fs::read_dir(repo.join(dir)) {
        Ok(rd) => rd,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for e in rd {
        let e = e?;
        let rel = dir.join(e.file_name());
        if e.file_type()?.is_dir() {
            walk(repo, &rel, out)?;
        } else {
            out.push(rel);
        }
    }
    Ok(())
}

/// Remove the empty directories under `dir` (not `dir` itself).
fn prune_empty_dirs(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if e.path().is_dir() {
            prune_empty_dirs(&e.path());
            let _ = std::fs::remove_dir(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::FX_DIR;
    use crate::testutil::{game_project, Tmp};

    const TORCH: &str = "fire/torch.rs";
    const FIREBALL: &str = "fire/fireball.rs";

    fn fx(rel: &str) -> String {
        format!("{FX_DIR}/{rel}")
    }

    /// A small repository: three effects, a helper, the index, the README and the catalog.
    fn repo(tmp: &Tmp) {
        tmp.put(&fx(TORCH), "let a = 1.5;\n");
        tmp.put(&fx(FIREBALL), "let b = 2.5;\n");
        tmp.put(&fx("fire/_lib.rs"), "pub fn helper() {}\n");
        tmp.put(&fx("ice/shard.rs"), "let c = 3.5;\n");
        tmp.put(&fx("index.rs"), "// index\n");
        tmp.put("README.md", "readme\n");
        tmp.put("docs/CATALOG.md", "catalog\n");
        tmp.put("unrelated.txt", "not covered\n");
    }

    /// A stand-in for the `pixelfx` CLI: `index` notes that it ran and appends to the index file.
    fn fake_cli(tmp: &Tmp) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let p = tmp.put("target/release/pixelfx", &format!("#!/bin/sh\necho \"$1\" >> \"$PIXELFX_ROOT/index-ran\"\necho \"// rebuilt\" >> \"$PIXELFX_ROOT/{}\"\n", fx("index.rs")));
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn session_dirs(repo: &Path) -> Vec<String> {
        let root = repo.join("target/studio/history");
        let mut v: Vec<String> = std::fs::read_dir(root).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn starting_removes_stale_sessions_and_closing_deletes_this_one() {
        let tmp = Tmp::new("hist-session");
        repo(&tmp);
        tmp.put("target/studio/history/1234-1/1/crates/x.rs", "left by a crash");
        tmp.put("target/studio/history/other/note", "x");
        let h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        assert_eq!(session_dirs(tmp.path()).len(), 1, "only this session's directory remains");
        assert!(h.dir().is_dir() && h.dir().starts_with(tmp.join("target/studio/history")));
        let dir = h.dir().to_path_buf();
        h.close();
        assert!(!dir.exists());
        assert!(session_dirs(tmp.path()).is_empty());
    }

    #[test]
    fn a_live_sessions_directory_survives_another_session_starting() {
        let tmp = Tmp::new("hist-live");
        repo(&tmp);
        let mut first = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p = first.begin("tune", &Scope::file(fx(TORCH))).unwrap();
        std::fs::write(tmp.join(fx(TORCH)), "let a = 9.5;\n").unwrap();
        let n = first.finish(p).unwrap().expect("a change");
        let second = History::start(&Project::pixelfx(tmp.path())).unwrap();
        assert_eq!(session_dirs(tmp.path()).len(), 2, "both sessions keep their directory");
        assert!(first.dir().is_dir() && second.dir().is_dir());
        // the first still reverts from its snapshots
        first.revert(n, false).unwrap();
        // the second ending leaves the first alone
        drop(second);
        assert_eq!(session_dirs(tmp.path()).len(), 1);
        assert!(first.dir().is_dir());
    }

    #[test]
    fn a_dead_sessions_directory_is_removed_even_with_its_lock_file() {
        let tmp = Tmp::new("hist-dead");
        repo(&tmp);
        // what a crashed Studio leaves: snapshots and a lock file nobody holds
        tmp.put("target/studio/history/4242-1/.lock", "");
        tmp.put("target/studio/history/4242-1/1/crates/x.rs", "left by a crash");
        let h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        assert_eq!(session_dirs(tmp.path()), [h.dir().file_name().unwrap().to_string_lossy().into_owned()]);
    }

    #[test]
    fn dropping_the_history_deletes_its_directory_too() {
        let tmp = Tmp::new("hist-drop");
        repo(&tmp);
        let dir = {
            let h = History::start(&Project::pixelfx(tmp.path())).unwrap();
            h.dir().to_path_buf()
        };
        assert!(!dir.exists());
    }

    #[test]
    fn snapshot_change_revert_restores_the_bytes() {
        let tmp = Tmp::new("hist-revert");
        repo(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p = h.begin("tune", &Scope::file(fx(TORCH))).unwrap();
        std::fs::write(tmp.join(fx(TORCH)), "let a = 9.5;\n").unwrap();
        let n = h.finish(p).unwrap().expect("a change");
        assert_eq!(h.entry(n).unwrap().changes, [Change { path: fx(TORCH).into(), kind: ChangeKind::Modified, end_hash: Some(hash(b"let a = 9.5;\n")) }]);
        assert_eq!(h.status(n), Some(Status::Revertable));

        let r = h.revert(n, false).unwrap();
        assert_eq!(tmp.read(&fx(TORCH)), "let a = 1.5;\n");
        assert_eq!(r.restored, [PathBuf::from(fx(TORCH))]);
        assert_eq!(r.index, Indexed::NotNeeded);
        assert_eq!(h.status(n), Some(Status::Reverted));
    }

    #[test]
    fn a_revert_is_snapshotted_so_it_can_be_reverted() {
        let tmp = Tmp::new("hist-revert-revert");
        repo(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p = h.begin("tune", &Scope::file(fx(TORCH))).unwrap();
        std::fs::write(tmp.join(fx(TORCH)), "let a = 9.5;\n").unwrap();
        let n = h.finish(p).unwrap().unwrap();
        let rev = h.revert(n, false).unwrap().entry.expect("the revert is an entry");
        assert_eq!(tmp.read(&fx(TORCH)), "let a = 1.5;\n");
        h.revert(rev, false).unwrap();
        assert_eq!(tmp.read(&fx(TORCH)), "let a = 9.5;\n");
    }

    #[test]
    fn only_the_files_that_changed_are_kept() {
        let tmp = Tmp::new("hist-prune");
        repo(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p = h.begin("agent turn", &Scope::tree()).unwrap();
        let snap = h.dir().join("1");
        assert!(snap.join(fx(TORCH)).is_file() && snap.join(fx("ice/shard.rs")).is_file() && snap.join("README.md").is_file() && snap.join("docs/CATALOG.md").is_file());
        assert!(!snap.join("unrelated.txt").exists(), "files outside the effects tree, README and catalog are not copied");
        std::fs::write(tmp.join(fx(TORCH)), "let a = 7.5;\n").unwrap();
        let n = h.finish(p).unwrap().unwrap();
        assert!(snap.join(fx(TORCH)).is_file());
        assert!(!snap.join(fx("ice/shard.rs")).exists() && !snap.join("README.md").exists(), "unchanged copies are deleted");
        assert_eq!(h.entry(n).unwrap().changes.len(), 1);
    }

    #[test]
    fn a_snapshot_with_no_change_leaves_no_entry_and_no_directory() {
        let tmp = Tmp::new("hist-noop");
        repo(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p = h.begin("noop", &Scope::tree()).unwrap();
        assert_eq!(h.finish(p).unwrap(), None);
        assert!(h.entries().is_empty());
        assert!(!h.dir().join("1").exists());
    }

    #[test]
    fn revert_refuses_a_file_edited_later_unless_forced() {
        let tmp = Tmp::new("hist-refuse");
        repo(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p = h.begin("turn", &Scope::tree()).unwrap();
        std::fs::write(tmp.join(fx(TORCH)), "let a = 9.5;\n").unwrap();
        std::fs::write(tmp.join(fx(FIREBALL)), "let b = 9.5;\n").unwrap();
        let n = h.finish(p).unwrap().unwrap();
        // someone edits one of the two files afterwards
        std::fs::write(tmp.join(fx(TORCH)), "let a = 9.5; // mine\n").unwrap();
        assert_eq!(h.status(n), Some(Status::EditedSince(vec![fx(TORCH).into()])));
        match h.revert(n, false) {
            Err(RevertError::Refused(files)) => assert_eq!(files, [PathBuf::from(fx(TORCH))]),
            other => panic!("{other:?}"),
        }
        assert_eq!((tmp.read(&fx(TORCH)).as_str(), tmp.read(&fx(FIREBALL)).as_str()), ("let a = 9.5; // mine\n", "let b = 9.5;\n"), "a refused revert changes nothing");
        h.revert(n, true).unwrap();
        assert_eq!((tmp.read(&fx(TORCH)).as_str(), tmp.read(&fx(FIREBALL)).as_str()), ("let a = 1.5;\n", "let b = 2.5;\n"));
    }

    #[test]
    fn a_created_file_is_removed_on_revert_and_the_registry_regenerated() {
        let tmp = Tmp::new("hist-created");
        repo(&tmp);
        fake_cli(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p = h.begin("turn", &Scope::tree()).unwrap();
        tmp.put(&fx("fire/new-one.rs"), "let n = 1.0;\n");
        tmp.put(&fx("fire/_scratch.rs"), "helper\n");
        let n = h.finish(p).unwrap().unwrap();
        let kinds: Vec<_> = h.entry(n).unwrap().changes.iter().map(|c| (c.path.to_string_lossy().into_owned(), c.kind)).collect();
        assert_eq!(kinds, [(fx("fire/_scratch.rs"), ChangeKind::Created), (fx("fire/new-one.rs"), ChangeKind::Created)]);
        assert_eq!(h.reindex_if_needed(n), Indexed::Ran, "the turn made an effect");
        std::fs::remove_file(tmp.join("index-ran")).unwrap();

        let r = h.revert(n, false).unwrap();
        assert!(!tmp.join(fx("fire/new-one.rs")).exists() && !tmp.join(fx("fire/_scratch.rs")).exists());
        assert_eq!(r.removed.len(), 2);
        assert_eq!(r.index, Indexed::Ran, "an effect file was removed");
        assert_eq!(tmp.read("index-ran"), "index\n");
        assert!(tmp.read(&fx("index.rs")).ends_with("// rebuilt\n"));
    }

    #[test]
    fn index_runs_for_a_helper_that_came_or_went_but_not_for_one_that_changed() {
        let tmp = Tmp::new("hist-index");
        repo(&tmp);
        fake_cli(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        // a helper that is only edited: the registry does not change
        tmp.put(&fx("fire/_lib.rs"), "helper\n");
        let p = h.begin("tune helper", &Scope::tree()).unwrap();
        tmp.put(&fx("fire/_lib.rs"), "helper 2\n");
        let n = h.finish(p).unwrap().unwrap();
        assert_eq!(h.reindex_if_needed(n), Indexed::NotNeeded);
        assert_eq!(h.revert(n, false).unwrap().index, Indexed::NotNeeded);
        assert!(!tmp.join("index-ran").exists());
        // a helper created: the registry has to mount it, and a revert mounts it no more
        let p = h.begin("extract", &Scope::tree()).unwrap();
        tmp.put(&fx("fire/deeper/_lib.rs"), "helper\n");
        let n = h.finish(p).unwrap().unwrap();
        assert_eq!(h.reindex_if_needed(n), Indexed::Ran);
        assert_eq!(h.revert(n, false).unwrap().index, Indexed::Ran);
        assert!(!tmp.join(fx("fire/deeper/_lib.rs")).exists());
        std::fs::remove_file(tmp.join("index-ran")).unwrap();
        // an effect file deleted: reverting brings it back
        let p = h.begin("delete", &Scope::tree()).unwrap();
        std::fs::remove_file(tmp.join(fx(FIREBALL))).unwrap();
        let n = h.finish(p).unwrap().unwrap();
        assert_eq!(h.entry(n).unwrap().changes[0].kind, ChangeKind::Deleted);
        let r = h.revert(n, false).unwrap();
        assert_eq!(tmp.read(&fx(FIREBALL)), "let b = 2.5;\n");
        assert_eq!(r.index, Indexed::Ran);
        // the index the CLI rewrote is part of the revert's own snapshot
        let rev = r.entry.unwrap();
        assert!(h.entry(rev).unwrap().changes.iter().any(|c| c.path == Path::new(&fx("index.rs"))));
    }

    #[test]
    fn index_runs_when_a_change_turns_a_draft_into_an_effect_or_back_and_not_for_a_draft_that_came_or_went() {
        let tmp = Tmp::new("hist-draft");
        repo(&tmp);
        fake_cli(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let ran = || tmp.join("index-ran").exists();
        // a creation turn that leaves the placeholder empty: the registry does not mount it, so there is nothing to do
        let p = h.begin("New effect", &Scope::tree()).unwrap();
        tmp.put(&fx("fire/draft.rs"), "");
        let created = h.finish(p).unwrap().unwrap();
        assert_eq!(h.reindex_if_needed(created), Indexed::NotNeeded);
        // a second turn fills it: now the registry has to mount it
        let p = h.begin("Write it", &Scope::tree()).unwrap();
        tmp.put(&fx("fire/draft.rs"), "let d = 1.0;\n");
        let filled = h.finish(p).unwrap().unwrap();
        assert_eq!(h.entry(filled).unwrap().changes[0].kind, ChangeKind::Modified);
        assert!(!ran());
        assert_eq!(h.reindex_if_needed(filled), Indexed::Ran);
        std::fs::remove_file(tmp.join("index-ran")).unwrap();
        // reverting it empties the file again: the registry must drop it
        assert_eq!(h.revert(filled, false).unwrap().index, Indexed::Ran);
        assert_eq!(tmp.read(&fx("fire/draft.rs")), "");
        std::fs::remove_file(tmp.join("index-ran")).unwrap();
        // an edit between two real effects, and reverting the draft's creation, change nothing for the registry
        let p = h.begin("tune", &Scope::tree()).unwrap();
        tmp.put(&fx(TORCH), "let a = 2.0;\n");
        let tuned = h.finish(p).unwrap().unwrap();
        assert_eq!(h.reindex_if_needed(tuned), Indexed::NotNeeded);
        assert_eq!(h.revert(created, true).unwrap().index, Indexed::NotNeeded);
        assert!(!ran());
    }

    #[test]
    fn registry_files_are_effects_and_helpers_at_any_depth_but_not_the_index() {
        let fx_rel = Path::new("fx/src/fx");
        let is = |p: &str| is_registry_file(Path::new(p), fx_rel);
        assert!(is("fx/src/fx/fire/torch.rs") && is("fx/src/fx/weapons/guns/smg.rs") && is("fx/src/fx/weapons/guns/_lib.rs") && is("fx/src/fx/_lib.rs"));
        assert!(!is("fx/src/fx/index.rs") && !is("fx/src/fx/categories.rs") && !is("fx/src/fx/_private/x.rs") && !is("fx/src/fx/fire/notes.txt") && !is("other/fire/torch.rs"));
    }

    #[test]
    fn a_missing_cli_is_reported_not_fatal() {
        let tmp = Tmp::new("hist-nocli");
        repo(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p = h.begin("turn", &Scope::tree()).unwrap();
        tmp.put(&fx("fire/new-one.rs"), "x\n");
        let n = h.finish(p).unwrap().unwrap();
        let r = h.revert(n, false).unwrap();
        assert!(!tmp.join(fx("fire/new-one.rs")).exists());
        assert!(matches!(r.index, Indexed::Failed(_)), "{:?}", r.index);
    }

    /// A turn that created an effect, finished: the entry number.
    fn made_an_effect(tmp: &Tmp, h: &mut History) -> u32 {
        let p = h.begin("turn", &Scope::tree()).unwrap();
        tmp.put(&fx("fire/new-one.rs"), "x\n");
        h.finish(p).unwrap().unwrap()
    }

    #[test]
    fn a_cli_built_after_the_session_started_is_used() {
        let tmp = Tmp::new("hist-late-cli");
        repo(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let n = made_an_effect(&tmp, &mut h);
        assert!(matches!(h.reindex_if_needed(n), Indexed::Failed(_)), "no binary yet");
        fake_cli(&tmp);
        assert_eq!(h.reindex_if_needed(n), Indexed::Ran);
        assert_eq!(tmp.read("index-ran"), "index\n");
    }

    #[test]
    fn a_stale_cli_is_not_run_and_the_notice_says_to_rebuild_it() {
        let tmp = Tmp::new("hist-stale-cli");
        repo(&tmp);
        let cli = fake_cli(&tmp);
        let past = SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(&cli).unwrap().set_modified(past).unwrap();
        tmp.put("crates/pixelfx-effects/src/cli/new.rs", "// newer than the binary\n");
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let n = made_an_effect(&tmp, &mut h);
        let Indexed::Failed(why) = h.reindex_if_needed(n) else { panic!("a stale CLI must not run") };
        assert!(why.contains("rebuild") && why.contains("cargo build --release -p pixelfx-effects"), "{why}");
        assert!(!tmp.join("index-ran").exists(), "the stale binary never ran");
        assert!(matches!(h.revert(n, false).unwrap().index, Indexed::Failed(_)));
        assert!(!tmp.join("index-ran").exists());
    }

    #[test]
    fn an_entrys_diff_is_the_snapshot_against_the_file_now() {
        let tmp = Tmp::new("hist-diff");
        repo(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p = h.begin("turn", &Scope::tree()).unwrap();
        std::fs::write(tmp.join(fx(TORCH)), "let a = 9.5;\n").unwrap();
        tmp.put(&fx("fire/new-one.rs"), "n\n");
        std::fs::remove_file(tmp.join(fx("ice/shard.rs"))).unwrap();
        let n = h.finish(p).unwrap().unwrap();
        let d = h.diff(n).unwrap();
        let by: BTreeMap<String, &str> = d.iter().map(|f| (f.path.to_string_lossy().into_owned(), f.patch.as_str())).collect();
        assert!(by[&fx(TORCH)].contains("-let a = 1.5;\n+let a = 9.5;\n"));
        assert!(by[&fx("fire/new-one.rs")].contains("new file mode") && by[&fx("fire/new-one.rs")].contains("+n\n"));
        assert!(by[&fx("ice/shard.rs")].contains("deleted file mode") && by[&fx("ice/shard.rs")].contains("-let c = 3.5;\n"));
    }

    #[test]
    fn entries_are_numbered_in_order_and_a_file_scope_sees_a_created_file() {
        let tmp = Tmp::new("hist-order");
        repo(&tmp);
        let mut h = History::start(&Project::pixelfx(tmp.path())).unwrap();
        let p1 = h.begin("one", &Scope::file(tmp.join(fx(TORCH)))).unwrap();
        std::fs::write(tmp.join(fx(TORCH)), "let a = 2.5;\n").unwrap();
        let n1 = h.finish(p1).unwrap().unwrap();
        let p2 = h.begin("two", &Scope::file(fx("fire/made.rs"))).unwrap();
        tmp.put(&fx("fire/made.rs"), "m\n");
        let n2 = h.finish(p2).unwrap().unwrap();
        assert!(n2 > n1);
        assert_eq!(h.entries().iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), ["one", "two"]);
        assert_eq!(h.entry(n2).unwrap().changes[0].kind, ChangeKind::Created);
        assert!(h.entry(n1).unwrap().time <= h.entry(n2).unwrap().time);
    }

    #[test]
    fn a_game_tree_is_its_effects_directory_and_the_cli_is_told_where_it_is() {
        let tmp = Tmp::new("hist-game");
        let g = game_project(tmp.path(), false);
        tmp.put("fx/src/fx/fire/torch.rs", "let a = 1.5;\n");
        tmp.put("fx/src/fx/index.rs", "// index\n");
        tmp.put("README.md", "readme\n");
        let cli = tmp.put("target/release/pixelfx", "#!/bin/sh\necho \"$PIXELFX_FX_DIR\" > \"$PWD/seen\"\n");
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut h = History::start(&g).unwrap();
        let p = h.begin("turn", &Scope::tree()).unwrap();
        tmp.put("fx/src/fx/fire/new-one.rs", "x\n");
        tmp.put("fx/src/fx/weapons/guns/_lib.rs", "pub fn a() {}\n");
        tmp.put("README.md", "changed\n");
        let n = h.finish(p).unwrap().unwrap();
        let paths: Vec<_> = h.entry(n).unwrap().changes.iter().map(|c| c.path.to_string_lossy().into_owned()).collect();
        assert_eq!(paths, ["fx/src/fx/fire/new-one.rs", "fx/src/fx/weapons/guns/_lib.rs"], "README.md is not part of a game's tree; folders of any depth are");
        assert_eq!(h.revert(n, false).unwrap().index, Indexed::Ran);
        assert_eq!(tmp.read("seen").trim(), tmp.join("fx/src/fx").display().to_string());
        assert!(!tmp.join("fx/src/fx/fire/new-one.rs").exists() && !tmp.join("fx/src/fx/weapons/guns/_lib.rs").exists());
    }

    /// A stand-in CLI for a game: `index` writes the helper files it finds into `index.rs`.
    fn game_cli(tmp: &Tmp) {
        use std::os::unix::fs::PermissionsExt;
        let cli = tmp.put("target/release/pixelfx", "#!/bin/sh\ncd \"$PIXELFX_FX_DIR\" && find . -name '_*.rs' | sort > index.rs\necho x >> \"$PWD/../../../ran\"\n");
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn a_games_index_is_generated_after_every_turn_and_revert_and_no_snapshot_restores_it() {
        let tmp = Tmp::new("hist-game-index");
        let g = game_project(tmp.path(), false);
        tmp.put("fx/src/fx/fire/torch.rs", "let a = 1.5;\n");
        tmp.put("fx/src/fx/index.rs", "// old\n");
        game_cli(&tmp);
        let mut h = History::start(&g).unwrap();
        // turn A makes a helper; turn B starts before A ends (and before A's index run)
        let a = h.begin("A", &Scope::tree()).unwrap();
        tmp.put("fx/src/fx/fire/_lib.rs", "pub fn x() {}\n");
        let b = h.begin("B", &Scope::tree()).unwrap();
        let na = h.finish(a).unwrap().unwrap();
        assert_eq!(h.reindex_after_turn(Some(na)), Indexed::Ran);
        assert!(tmp.read("fx/src/fx/index.rs").contains("fire/_lib.rs"));
        tmp.put("fx/src/fx/fire/torch.rs", "let a = 2.5;\n");
        let nb = h.finish(b).unwrap().unwrap();
        assert!(h.entry(nb).unwrap().changes.iter().all(|c| !c.path.ends_with("index.rs")), "{:?}", h.entry(nb).unwrap().changes);
        // revert B: the registry still lists A's helper
        assert_eq!(h.revert(nb, true).unwrap().index, Indexed::Ran);
        assert_eq!(tmp.read("fx/src/fx/fire/torch.rs"), "let a = 1.5;\n");
        assert!(tmp.read("fx/src/fx/index.rs").contains("fire/_lib.rs"));
        // a turn that changed nothing still regenerates, and so does a revert that touches no module
        std::fs::remove_file(tmp.join("ran")).unwrap();
        assert_eq!(h.reindex_after_turn(None), Indexed::Ran);
        assert!(tmp.join("ran").exists());
    }

    #[test]
    fn a_games_cli_notices_give_the_exact_index_command() {
        let tmp = Tmp::new("hist-game-notice");
        let g = game_project(tmp.path(), false);
        tmp.put("fx/src/fx/fire/torch.rs", "x\n");
        let h = History::start(&g).unwrap();
        let Indexed::Failed(why) = h.reindex_after_turn(None) else { panic!("no CLI") };
        assert!(why.contains("PIXELFX_FX_DIR=") && why.contains("index") && why.contains(&tmp.path().display().to_string()), "{why}");
    }

    #[test]
    fn a_failed_index_run_stays_visible_until_a_run_succeeds() {
        let tmp = Tmp::new("hist-index-failure");
        let g = game_project(tmp.path(), false);
        tmp.put("fx/src/fx/fire/torch.rs", "x\n");
        let h = History::start(&g).unwrap();
        assert_eq!(h.index_failure(), None);
        assert!(matches!(h.reindex_after_turn(None), Indexed::Failed(_)));
        assert!(h.index_failure().is_some_and(|t| t.contains("PIXELFX_FX_DIR=")));
        game_cli(&tmp);
        assert_eq!(h.reindex_after_turn(None), Indexed::Ran);
        assert_eq!(h.index_failure(), None);
    }
}
