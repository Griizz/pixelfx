//! The file watcher: one watcher on the effects tree (inotify on Linux, through `notify`) and a debounce, so a burst
//! of events from one save is one batch. Changes Studio made itself (`edit::OwnWrites`) are dropped.
//!
//! The watcher remembers the `.rs` files and folders it saw. When a folder came, went or was renamed (the events name
//! the folder, not the files in it), it compares the tree with that memory: every `.rs` file that appeared or
//! vanished is reported as a change, and every folder that appeared or vanished as a change of the folder's own path
//! (`Change::is_folder`), so an empty folder is noticed too.

use crate::edit::OwnWrites;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

/// How long the tree must be quiet before a batch is sent.
pub const DEBOUNCE: Duration = Duration::from_millis(150);

/// A `.rs` file that changed, with what it holds now; or a folder that came or went (`is_folder`, hash `None`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    /// The content hash (`edit::hash`); `None` when the file is gone.
    pub hash: Option<u64>,
}

impl Change {
    /// A folder came or went (the watcher reports no other path than `.rs` files and folders).
    pub fn is_folder(&self) -> bool {
        self.path.extension().is_none_or(|e| e != "rs")
    }
}

pub struct Watcher {
    _inner: RecommendedWatcher,
    rx: Receiver<Vec<Change>>,
}

impl Watcher {
    /// Watch `root` and everything under it.
    pub fn start(root: &Path, own: OwnWrites, debounce: Duration) -> notify::Result<Watcher> {
        let (raw_tx, raw_rx) = mpsc::channel();
        let mut inner = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
            let _ = raw_tx.send(ev);
        })?;
        inner.watch(root, RecursiveMode::Recursive)?;
        // surveyed with the watch live, so nothing made after this point is missed: it is an event or already known
        let mut known = Survey::default();
        survey(root, &mut known);
        let root = root.to_path_buf();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new().name("studio-watch".into()).spawn(move || debounce_loop(&raw_rx, &tx, &own, debounce, &root, known)).map_err(notify::Error::io)?;
        Ok(Watcher { _inner: inner, rx })
    }
    pub fn try_recv(&self) -> Option<Vec<Change>> {
        self.rx.try_recv().ok()
    }
    pub fn recv_timeout(&self, wait: Duration) -> Option<Vec<Change>> {
        self.rx.recv_timeout(wait).ok()
    }
}

/// The `.rs` files and the folders under a directory, as the watcher last saw them.
#[derive(Default)]
struct Survey {
    files: BTreeSet<PathBuf>,
    dirs: BTreeSet<PathBuf>,
}

/// Every folder and `.rs` file under `dir`, symlinked folders not followed.
fn survey(dir: &Path, out: &mut Survey) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            out.dirs.insert(p.clone());
            survey(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") && (t.is_file() || t.is_symlink() && std::fs::metadata(&p).is_ok_and(|m| m.is_file())) {
            out.files.insert(p);
        }
    }
}

/// Collect changed paths until the tree has been quiet for `debounce`, then send what they hold now. Ends when the
/// watcher is dropped (the raw channel closes) or nobody listens.
fn debounce_loop(raw: &Receiver<notify::Result<notify::Event>>, out: &Sender<Vec<Change>>, own: &OwnWrites, debounce: Duration, root: &Path, mut known: Survey) {
    let mut pending: BTreeSet<PathBuf> = BTreeSet::new();
    // a path that is not a `.rs` file came, went or was renamed: it may be a folder, whose files raise no events
    let mut folders_moved = false;
    loop {
        let next = if pending.is_empty() && !folders_moved { raw.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { raw.recv_timeout(debounce) };
        match next {
            Ok(Ok(ev)) => {
                if !matches!(ev.kind, EventKind::Access(_)) {
                    let structural = matches!(ev.kind, EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(notify::event::ModifyKind::Name(_)));
                    for p in ev.paths {
                        if p.extension().is_some_and(|e| e == "rs") {
                            pending.insert(p);
                        } else if structural {
                            folders_moved = true;
                        }
                    }
                }
            }
            Ok(Err(_)) => {}
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {
                let mut folders = Vec::new();
                if std::mem::take(&mut folders_moved) {
                    let mut now = Survey::default();
                    survey(root, &mut now);
                    pending.extend(now.files.symmetric_difference(&known.files).cloned());
                    folders = now.dirs.symmetric_difference(&known.dirs).cloned().collect();
                    known.dirs = now.dirs;
                }
                let mut batch: Vec<Change> = std::mem::take(&mut pending)
                    .into_iter()
                    .map(|path| {
                        let hash = std::fs::read(&path).ok().map(|b| crate::edit::hash(&b));
                        if hash.is_some() {
                            known.files.insert(path.clone());
                        } else {
                            known.files.remove(&path);
                        }
                        Change { path, hash }
                    })
                    .filter(|c| !own.consume(&c.path, c.hash))
                    .collect();
                batch.extend(folders.into_iter().map(|path| Change { path, hash: None }));
                batch.sort_by(|a, b| a.path.cmp(&b.path));
                if !batch.is_empty() && out.send(batch).is_err() {
                    return;
                }
                if matches!(next, Err(RecvTimeoutError::Disconnected)) {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{hash, Document};
    use crate::testutil::Tmp;
    use crate::rewrite::TextEdit;

    const QUICK: Duration = Duration::from_millis(40);
    const LONG: Duration = Duration::from_secs(10);

    fn started(tmp: &Tmp, own: &OwnWrites) -> Watcher {
        let w = Watcher::start(tmp.path(), own.clone(), QUICK).unwrap();
        // the watch is live when this returns; give inotify no excuse
        std::thread::sleep(Duration::from_millis(50));
        w
    }

    #[test]
    fn an_external_change_is_reported_with_its_hash() {
        let tmp = Tmp::new("watch-ext");
        let p = tmp.put("fire/a.rs", "1\n");
        let w = started(&tmp, &OwnWrites::default());
        std::fs::write(&p, "2\n").unwrap();
        let batch = w.recv_timeout(LONG).expect("a batch");
        assert_eq!(batch, [Change { path: p, hash: Some(hash(b"2\n")) }]);
    }

    #[test]
    fn files_in_nested_folders_and_in_folders_made_later_are_reported() {
        let tmp = Tmp::new("watch-nested");
        let deep = tmp.put("weapons/guns/smg.rs", "1\n");
        let w = started(&tmp, &OwnWrites::default());
        std::fs::write(&deep, "2\n").unwrap();
        assert_eq!(w.recv_timeout(LONG).expect("a batch"), [Change { path: deep.clone(), hash: Some(hash(b"2\n")) }]);
        // a folder that did not exist when the watch started, and a helper in it
        let made = tmp.join("melee/swords");
        std::fs::create_dir_all(&made).unwrap();
        let lib = made.join("_lib.rs");
        std::fs::write(&lib, "pub fn a() {}\n").unwrap();
        let batch = w.recv_timeout(LONG).expect("a batch");
        // the new folders are reported too, and a folder's own path is not a file
        assert_eq!(batch, [Change { path: tmp.join("melee"), hash: None }, Change { path: made, hash: None }, Change { path: lib, hash: Some(hash(b"pub fn a() {}\n")) }]);
        assert_eq!(batch.iter().map(Change::is_folder).collect::<Vec<_>>(), [true, true, false]);
    }

    /// The changes of the next batch that matter to the tree: files as `(path, present)`, folders as `path/`.
    fn shape(tmp: &Tmp, w: &Watcher) -> Vec<String> {
        let rel = |p: &Path| p.strip_prefix(tmp.path()).unwrap().display().to_string();
        let mut got: Vec<String> = w.recv_timeout(LONG).expect("a batch").iter().map(|c| if c.is_folder() { format!("{}/", rel(&c.path)) } else { format!("{} {}", rel(&c.path), if c.hash.is_some() { "now" } else { "gone" }) }).collect();
        got.sort();
        got
    }

    #[test]
    fn a_folder_renamed_outside_studio_reports_its_old_files_gone_and_its_new_files_there() {
        let tmp = Tmp::new("watch-rename");
        tmp.put("weapons/guns/smg.rs", "1\n");
        tmp.put("weapons/guns/_lib.rs", "2\n");
        let w = started(&tmp, &OwnWrites::default());
        std::fs::rename(tmp.join("weapons/guns"), tmp.join("weapons/rifles")).unwrap();
        assert_eq!(
            shape(&tmp, &w),
            ["weapons/guns/", "weapons/guns/_lib.rs gone", "weapons/guns/smg.rs gone", "weapons/rifles/", "weapons/rifles/_lib.rs now", "weapons/rifles/smg.rs now"]
        );
    }

    #[test]
    fn an_empty_folder_made_or_removed_outside_studio_is_reported() {
        let tmp = Tmp::new("watch-emptydir");
        tmp.put("fire/a.rs", "1\n");
        let w = started(&tmp, &OwnWrites::default());
        std::fs::create_dir(tmp.join("ice")).unwrap();
        assert_eq!(shape(&tmp, &w), ["ice/"]);
        std::fs::remove_dir(tmp.join("ice")).unwrap();
        assert_eq!(shape(&tmp, &w), ["ice/"]);
        // a note that is not a folder is not
        tmp.put("fire/notes.txt", "x");
        assert!(w.recv_timeout(Duration::from_millis(300)).is_none());
    }

    #[test]
    fn own_writes_are_ignored_and_external_ones_are_not() {
        let tmp = Tmp::new("watch-own");
        let a = tmp.put("fire/a.rs", "let x = 1.5;\n");
        let b = tmp.put("fire/b.rs", "1\n");
        let own = OwnWrites::default();
        let w = started(&tmp, &own);
        let mut doc = Document::load(&a).unwrap();
        doc.write_edits(&[TextEdit { span: 8..11, text: "2.5".into() }], &own).unwrap();
        std::fs::write(&b, "2\n").unwrap();
        // both land in the same debounce window; the batch holds only the file Studio did not write
        let batch = w.recv_timeout(LONG).expect("a batch");
        assert_eq!(batch.iter().map(|c| c.path.clone()).collect::<Vec<_>>(), std::slice::from_ref(&b));
        assert!(w.recv_timeout(Duration::from_millis(300)).is_none());
        assert_eq!(tmp.read("fire/a.rs"), "let x = 2.5;\n");

        // the same file changed by someone else afterwards is reported, even to the same bytes as before
        std::fs::write(&a, "let x = 2.5; // theirs\n").unwrap();
        let batch = w.recv_timeout(LONG).expect("a batch");
        assert_eq!(batch, [Change { path: a, hash: Some(hash(b"let x = 2.5; // theirs\n")) }]);
    }

    #[test]
    fn a_burst_of_writes_is_one_batch_with_the_last_content() {
        let tmp = Tmp::new("watch-burst");
        let p = tmp.put("a.rs", "0\n");
        let w = started(&tmp, &OwnWrites::default());
        for i in 1..=5 {
            std::fs::write(&p, format!("{i}\n")).unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        let batch = w.recv_timeout(LONG).expect("a batch");
        assert_eq!(batch, [Change { path: p, hash: Some(hash(b"5\n")) }]);
        assert!(w.recv_timeout(Duration::from_millis(300)).is_none(), "one batch for the whole burst");
    }

    #[test]
    fn created_and_removed_files_are_reported_and_only_rust_files() {
        let tmp = Tmp::new("watch-create");
        let gone = tmp.put("fire/gone.rs", "x\n");
        let w = started(&tmp, &OwnWrites::default());
        let made = tmp.put("fire/made.rs", "y\n");
        tmp.put("fire/notes.txt", "not rust\n");
        std::fs::remove_file(&gone).unwrap();
        let batch = w.recv_timeout(LONG).expect("a batch");
        let mut got: Vec<_> = batch.into_iter().map(|c| (c.path, c.hash)).collect();
        got.sort();
        assert_eq!(got, [(gone, None), (made, Some(hash(b"y\n")))]);
    }

    #[test]
    fn a_new_directory_is_watched_too() {
        let tmp = Tmp::new("watch-newdir");
        tmp.put("fire/a.rs", "x\n");
        let w = started(&tmp, &OwnWrites::default());
        std::fs::create_dir_all(tmp.join("newcat")).unwrap();
        let _ = w.recv_timeout(Duration::from_millis(300));
        let p = tmp.put("newcat/z.rs", "z\n");
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(&p, "zz\n").unwrap();
        let end = std::time::Instant::now() + LONG;
        let mut seen = false;
        while !seen && std::time::Instant::now() < end {
            seen = w.recv_timeout(Duration::from_millis(200)).is_some_and(|b| b.iter().any(|c| c.path == p && c.hash == Some(hash(b"zz\n"))));
        }
        assert!(seen);
    }
}
