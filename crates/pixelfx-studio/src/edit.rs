//! Write-back: the effect file as Studio last read it, changed only by a compare-and-swap on the file's hash, and
//! the record of Studio's own writes the file watcher consults.

use crate::rewrite::{EditError, TextEdit};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// A 64 bit FNV-1a hash of a file's bytes: the identity of a file's content.
pub fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// The content hash of each file Studio wrote last, shared with the watcher so it can tell Studio's own writes
/// from anyone else's.
#[derive(Clone, Default)]
pub struct OwnWrites(Arc<Mutex<HashMap<PathBuf, u64>>>);

impl OwnWrites {
    pub fn record(&self, path: &Path, hash: u64) {
        self.0.lock().unwrap().insert(path.to_path_buf(), hash);
    }
    /// Whether the file now holds what Studio wrote last (`hash`). The record is used up either way, so a later
    /// external change back to the same bytes is not mistaken for an own write.
    pub fn consume(&self, path: &Path, hash: Option<u64>) -> bool {
        let own = self.0.lock().unwrap().remove(path);
        own.is_some() && own == hash
    }
    fn forget(&self, path: &Path) {
        self.0.lock().unwrap().remove(path);
    }
}

#[derive(Debug)]
pub enum WriteError {
    /// The file changed on disk since Studio read it. The document was reloaded and the write dropped.
    Stale,
    Edit(EditError),
    Io(io::Error),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Stale => f.write_str("the file changed on disk; reloaded, the edit was dropped"),
            WriteError::Edit(e) => e.fmt(f),
            WriteError::Io(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for WriteError {}

/// A file as Studio last read it: its path, text and hash.
#[derive(Clone, Debug)]
pub struct Document {
    pub path: PathBuf,
    text: String,
    hash: u64,
}

impl Document {
    pub fn load(path: impl Into<PathBuf>) -> io::Result<Document> {
        let path = path.into();
        let text = std::fs::read_to_string(&path)?;
        Ok(Document { hash: hash(text.as_bytes()), text, path })
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn hash(&self) -> u64 {
        self.hash
    }
    /// Read the file again; whether its text changed.
    pub fn reload(&mut self) -> io::Result<bool> {
        let text = std::fs::read_to_string(&self.path)?;
        let h = hash(text.as_bytes());
        let changed = h != self.hash;
        self.text = text;
        self.hash = h;
        Ok(changed)
    }
    /// Whether the file on disk differs from what was read.
    pub fn changed_on_disk(&self) -> io::Result<bool> {
        Ok(hash(&std::fs::read(&self.path)?) != self.hash)
    }
    /// Replace the whole text, if the file still holds what was read. Nothing is written when `text` is the current
    /// text.
    pub fn write(&mut self, text: &str, own: &OwnWrites) -> Result<(), WriteError> {
        if text == self.text && !self.changed_on_disk().map_err(WriteError::Io)? {
            return Ok(());
        }
        // The check and the rename are not one step: a write landing between them is lost. The window is
        // microseconds, and the watcher shows such a write as an external change.
        if self.changed_on_disk().map_err(WriteError::Io)? {
            self.reload().map_err(WriteError::Io)?;
            return Err(WriteError::Stale);
        }
        let h = hash(text.as_bytes());
        own.record(&self.path, h);
        if let Err(e) = replace_file(&self.path, text) {
            own.forget(&self.path);
            return Err(WriteError::Io(e));
        }
        self.text = text.to_string();
        self.hash = h;
        Ok(())
    }
    /// Apply span edits to the text read and write the result, if the file still holds what was read.
    pub fn write_edits(&mut self, edits: &[TextEdit], own: &OwnWrites) -> Result<(), WriteError> {
        let text = crate::rewrite::apply_edits(&self.text, edits).map_err(WriteError::Edit)?;
        self.write(&text, own)
    }
}

/// Write `text` to `path` through a temporary file in the same directory and a rename, so a reader (cargo, the
/// agent, the watcher) never sees half a file. The mode of the file is kept.
fn replace_file(path: &Path, text: &str) -> io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".studio-tmp");
    let tmp = path.with_file_name(name);
    let result = (|| {
        std::fs::write(&tmp, text)?;
        if let Ok(meta) = std::fs::metadata(path) {
            std::fs::set_permissions(&tmp, meta.permissions())?;
        }
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knobs::{option_edit, option_rows, OptKind};
    use crate::model::parse;
    use crate::scan::{fx_dir, scan};
    use crate::testutil::{repo, Tmp};
    use serde_json::Value;

    #[test]
    fn the_hash_tells_contents_apart() {
        assert_eq!(hash(b"abc"), hash(b"abc"));
        assert_ne!(hash(b"abc"), hash(b"abd"));
        assert_ne!(hash(b""), hash(b"\0"));
    }

    /// 20 effect files across the categories: each option value written back changes exactly its bytes.
    #[test]
    fn write_back_keeps_the_formatting_of_20_sample_files() {
        let entries = scan(&fx_dir(&repo()));
        let step = entries.len() / 20;
        let sample: Vec<_> = (0..20).map(|i| &entries[i * step]).collect();
        let cats: std::collections::BTreeSet<_> = sample.iter().map(|e| e.category()).collect();
        assert!(cats.len() >= 10, "the sample spans the categories: {cats:?}");
        let tmp = Tmp::new("sample");
        let own = OwnWrites::default();
        let mut written = 0;
        for e in sample {
            let orig = std::fs::read_to_string(&e.path).unwrap();
            let dst = tmp.put(&format!("{}.rs", e.id.replace('/', "-")), &orig);
            let mut doc = Document::load(&dst).unwrap();
            // a number, a switch and a colour among the first, a middle and the last option that has one
            let rows = option_rows(&orig, parse(&orig).unwrap().options.as_ref().unwrap());
            let changeable: Vec<_> = rows.iter().filter(|r| !matches!(r.kind, OptKind::Text | OptKind::Ramp | OptKind::Other)).collect();
            let picks: Vec<_> = match changeable.len() {
                0 => vec![],
                n => vec![changeable[0], changeable[n / 2], changeable[n - 1]],
            };
            for row in picks {
                let m = parse(doc.text()).unwrap();
                let o = m.options.as_ref().unwrap();
                let new = match &row.kind {
                    OptKind::Number { .. } => Value::from(row.default.as_f64().unwrap() + 1.5),
                    OptKind::Bool => Value::from(!row.default.as_bool().unwrap()),
                    _ => Value::from("#123456"),
                };
                let Some(edit) = option_edit(doc.text(), o, &row.key, &new) else { continue };
                let before = doc.text().to_string();
                doc.write_edits(std::slice::from_ref(&edit), &own).unwrap();
                written += 1;
                let after = std::fs::read_to_string(&dst).unwrap();
                assert_eq!(after, doc.text(), "{}: the document is what was written", e.id);
                // everything before and after the value is untouched
                assert_eq!(&after[..edit.span.start], &before[..edit.span.start], "{}", e.id);
                assert_eq!(&after[edit.span.start + edit.text.len()..], &before[edit.span.end..], "{}", e.id);
                assert_eq!(&after[edit.span.start..edit.span.start + edit.text.len()], edit.text);
                // the file still parses, with that one option changed
                let rows2 = option_rows(&after, parse(&after).unwrap().options.as_ref().unwrap());
                assert_eq!(rows2.len(), rows.len(), "{}", e.id);
                assert_ne!(rows2.iter().find(|r| r.key == row.key).unwrap().default, row.default, "{} {}", e.id, row.key);
            }
        }
        assert!(written > 20, "{written}");
    }

    #[test]
    fn a_stale_write_is_dropped_and_the_document_reloaded() {
        let tmp = Tmp::new("cas");
        let p = tmp.put("a.rs", "let x = 1.5;\n");
        let own = OwnWrites::default();
        let mut doc = Document::load(&p).unwrap();
        std::fs::write(&p, "let x = 1.5; // changed elsewhere\n").unwrap();
        assert!(doc.changed_on_disk().unwrap());
        let r = doc.write_edits(&[TextEdit { span: 8..11, text: "9.0".into() }], &own);
        assert!(matches!(r, Err(WriteError::Stale)), "{r:?}");
        assert_eq!(tmp.read("a.rs"), "let x = 1.5; // changed elsewhere\n", "the other writer's bytes survive");
        assert_eq!(doc.text(), "let x = 1.5; // changed elsewhere\n", "the document reloaded");
        assert!(!own.consume(&p, Some(hash(b"let x = 9.0; // changed elsewhere\n"))), "nothing was recorded as written");
        // after the reload the same edit goes through
        doc.write_edits(&[TextEdit { span: 8..11, text: "9.0".into() }], &own).unwrap();
        assert_eq!(tmp.read("a.rs"), "let x = 9.0; // changed elsewhere\n");
    }

    #[test]
    fn a_write_is_recorded_as_own_until_it_is_seen_once() {
        let tmp = Tmp::new("own");
        let p = tmp.put("a.rs", "let x = 1.5;\n");
        let own = OwnWrites::default();
        let mut doc = Document::load(&p).unwrap();
        doc.write_edits(&[TextEdit { span: 8..11, text: "2.5".into() }], &own).unwrap();
        let written = hash(b"let x = 2.5;\n");
        assert_eq!(doc.hash(), written);
        assert!(!own.consume(&p, Some(hash(b"something else"))), "an external change is not an own write");
        // seeing anything used the record up: the same bytes arriving later are external
        assert!(!own.consume(&p, Some(written)));
        doc.write_edits(&[TextEdit { span: 8..11, text: "3.5".into() }], &own).unwrap();
        assert!(own.consume(&p, Some(doc.hash())));
        assert!(!own.consume(&p, Some(doc.hash())));
    }

    #[test]
    fn a_bad_edit_writes_nothing() {
        let tmp = Tmp::new("bad");
        let p = tmp.put("a.rs", "let x = 1.5;\n");
        let own = OwnWrites::default();
        let mut doc = Document::load(&p).unwrap();
        let r = doc.write_edits(&[TextEdit { span: 8..99, text: "2.5".into() }], &own);
        assert!(matches!(r, Err(WriteError::Edit(EditError::OutOfRange(_)))), "{r:?}");
        assert_eq!(tmp.read("a.rs"), "let x = 1.5;\n");
        assert_eq!(doc.text(), "let x = 1.5;\n");
    }

    #[test]
    fn writing_the_same_text_leaves_the_file_alone() {
        let tmp = Tmp::new("same");
        let p = tmp.put("a.rs", "x\n");
        let own = OwnWrites::default();
        let mut doc = Document::load(&p).unwrap();
        let before = std::fs::metadata(&p).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        doc.write("x\n", &own).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), before);
        assert!(!own.consume(&p, Some(hash(b"x\n"))));
    }

    #[test]
    fn a_write_keeps_the_file_mode_and_leaves_no_temporary_file() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = Tmp::new("mode");
        let p = tmp.put("a.rs", "x\n");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
        let own = OwnWrites::default();
        let mut doc = Document::load(&p).unwrap();
        doc.write("y\n", &own).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
}
