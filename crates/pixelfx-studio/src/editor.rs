//! The editor panels' state, without a window: the open effect's file as Studio read it, its model, the options
//! being changed live, the source view's buffer, and the history. The panels draw it and pass the input
//! back; every write to the effect file goes through here (one writer at a time, compare-and-swap, snapshotted).

use crate::controls::{self, ControlDef};
use crate::edit::{Document, OwnWrites, WriteError};
use crate::history::{History, Reverted, RevertError, Scope};
use crate::knobs::{self, MetaInput, OptKind, OptionRow};
use crate::model::{parse, EffectModel};
use crate::scan::EffectEntry;
use crate::session::Request;
use crate::rewrite::TextEdit;
use crate::watch::Change;
use serde_json::{Map, Value};
use std::io;
use std::path::{Path, PathBuf};

/// Why the editors cannot write now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocked {
    NoEffect,
    /// An agent turn runs (the reason is shown).
    Locked(String),
    /// The source view holds edits that are not saved.
    DirtyBuffer,
    /// The file does not parse, so there is nothing to edit by span.
    NoModel,
    /// `Meta` edits are pending and the source view has edits too: a save writes one or the other.
    MetaAndSource,
    /// The open effect has edits (options, `Meta` or source) that are not saved, and the operation would change files
    /// under it (see `Editor::tree_blocked`).
    Unsaved,
}

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Blocked::NoEffect => f.write_str("No effect is open."),
            Blocked::Locked(why) => f.write_str(why),
            Blocked::DirtyBuffer => f.write_str("The source has unsaved edits: save or discard them first."),
            Blocked::NoModel => f.write_str("The file does not parse, so its values cannot be edited here."),
            Blocked::MetaAndSource => f.write_str("Meta edits are pending and the source has unsaved edits: discard one of them first."),
            Blocked::Unsaved => f.write_str("The open effect has unsaved changes: save or discard them first."),
        }
    }
}

/// What a write did.
#[derive(Debug, PartialEq, Eq)]
pub enum Commit {
    Nothing,
    Written {
        /// The history entry of the write.
        entry: Option<u32>,
        /// The preview must be rebuilt (a source or `Meta` change; an option is live already).
        rebuild: bool,
    },
    /// The file had changed on disk: nothing was written and the file was read again. A clean buffer followed the
    /// file (the source view must be refreshed); pending edits are kept and `conflict()` is set.
    Stale,
    Blocked(Blocked),
    Failed(String),
}

/// What changes on disk meant for the open effect.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct DiskEffect {
    pub rebuild: bool,
    /// The source buffer was clean and now holds the new file: the view must be refreshed.
    pub buffer_replaced: bool,
    /// The buffer has edits and the file changed: the banner asks what to do.
    pub conflict: bool,
    /// The effect's file was removed.
    pub gone: bool,
}

struct Open {
    entry: EffectEntry,
    doc: Document,
    /// The `_lib.rs` files the effect inherits, outermost first (those that load).
    libs: Vec<Document>,
    model: Option<EffectModel>,
    parse_error: Option<String>,
    rows: Vec<OptionRow>,
    /// Option values the author set (a key not here is at the file's value).
    current: Map<String, Value>,
    /// `Meta` edits waiting for a save, by field: the last input of each. They need a rebuild, so the preview shows
    /// them after the save.
    meta_pending: Vec<(String, MetaInput)>,
    /// The model of the file as it will read once the pending `Meta` edits are saved (what the Effect panel's clip fields show).
    meta_view: Option<EffectModel>,
    /// The source view's text.
    buffer: String,
    conflict: bool,
    /// The preview is being built: the runner may not be the file's yet.
    building: bool,
}

pub struct Editor {
    repo: PathBuf,
    history: History,
    own: OwnWrites,
    open: Option<Open>,
    locked: Option<String>,
}

impl Editor {
    pub fn new(project: &crate::project::Project) -> io::Result<Editor> {
        Ok(Editor { repo: project.root.clone(), history: History::start(project)?, own: OwnWrites::default(), open: None, locked: None })
    }

    pub fn own_writes(&self) -> OwnWrites {
        self.own.clone()
    }
    pub fn history(&self) -> &History {
        &self.history
    }
    pub fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }
    /// The app is quitting: delete the session's snapshots.
    pub fn end_session(&mut self) {
        self.history.end();
    }

    // -----------------------------------------------------------------------------------------------------
    // The open effect

    pub fn open(&mut self, entry: &EffectEntry) -> io::Result<()> {
        let doc = Document::load(&entry.path)?;
        let libs: Vec<Document> = entry.lib_paths.iter().filter_map(|p| Document::load(p).ok()).collect();
        let buffer = doc.text().to_string();
        let mut o = Open { entry: entry.clone(), doc, libs, model: None, parse_error: None, rows: Vec::new(), current: Map::new(), meta_pending: Vec::new(), meta_view: None, buffer, conflict: false, building: true };
        reparse(&mut o);
        self.open = Some(o);
        Ok(())
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn id(&self) -> Option<&str> {
        self.open.as_ref().map(|o| o.entry.id.as_str())
    }
    pub fn path(&self) -> Option<&Path> {
        self.open.as_ref().map(|o| o.entry.path.as_path())
    }
    pub fn model(&self) -> Option<&EffectModel> {
        self.open.as_ref()?.model.as_ref()
    }
    pub fn parse_error(&self) -> Option<&str> {
        self.open.as_ref()?.parse_error.as_deref()
    }
    /// The file's text as last read or written.
    pub fn text(&self) -> Option<&str> {
        self.open.as_ref().map(|o| o.doc.text())
    }
    pub fn rows(&self) -> &[OptionRow] {
        self.open.as_ref().map_or(&[], |o| &o.rows)
    }
    /// The controls the file declares (`meta.controls`), in display order.
    pub fn controls(&self) -> &[ControlDef] {
        self.model().map_or(&[], |m| &m.controls)
    }

    /// Why a write is not possible now, if so.
    pub fn blocked(&self) -> Option<Blocked> {
        let Some(o) = &self.open else { return Some(Blocked::NoEffect) };
        if let Some(why) = &self.locked {
            return Some(Blocked::Locked(why.clone()));
        }
        if o.buffer != o.doc.text() {
            return Some(Blocked::DirtyBuffer);
        }
        o.model.is_none().then_some(Blocked::NoModel)
    }

    /// Why the effects tree may not be changed from outside the editors now (creating an effect): an agent turn runs, or
    /// the open effect has unsaved edits. Unlike `blocked`, no open effect is needed.
    pub fn tree_blocked(&self) -> Option<Blocked> {
        if let Some(why) = &self.locked {
            return Some(Blocked::Locked(why.clone()));
        }
        self.dirty().then_some(Blocked::Unsaved)
    }

    /// An agent turn runs (`Some(reason)`) or ended: the option and source editors are read-only meanwhile.
    pub fn lock(&mut self, reason: Option<String>) {
        self.locked = reason;
    }
    pub fn locked(&self) -> Option<&str> {
        self.locked.as_deref()
    }

    /// Runs `f` as one of the agent's own host tools: the lock of an agent turn refuses the author's edits, not the
    /// agent's, so the turn keeps one writer at a time and the tools it calls still work.
    pub fn as_agent<R>(&mut self, f: impl FnOnce(&mut Editor) -> R) -> R {
        let held = self.locked.take();
        let r = f(self);
        self.locked = held;
        r
    }

    /// The file on disk holds something the editor has not read: someone wrote it and the watcher has not reported it
    /// yet (so a rebuild is on its way). False when nothing is open, and over a conflict, which waits for the author.
    pub fn disk_ahead(&self) -> bool {
        let Some(o) = &self.open else { return false };
        !o.conflict && std::fs::read(&o.entry.path).is_ok_and(|b| crate::edit::hash(&b) != o.doc.hash())
    }

    /// A rebuild of the preview started: the running build may not be the file's any more.
    pub fn rebuild_started(&mut self) {
        if let Some(o) = &mut self.open {
            o.building = true;
        }
    }

    /// The preview built; returns the options to send when the author changed any (the new runner starts from the
    /// file's defaults).
    pub fn built(&mut self) -> Option<Request> {
        let o = self.open.as_mut()?;
        o.building = false;
        o.current.retain(|k, _| o.rows.iter().any(|r| &r.key == k));
        let plain = knobs::options_object(&o.rows, &Map::new());
        let now = knobs::options_object(&o.rows, &o.current);
        (plain != now).then_some(Request::Opts(now))
    }

    /// Whether the preview is being built.
    pub fn building(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.building)
    }

    // -----------------------------------------------------------------------------------------------------
    // Options

    /// An option's current value: the author's, else the file's.
    pub fn option_value(&self, key: &str) -> Option<Value> {
        let o = self.open.as_ref()?;
        o.current.get(key).cloned().or_else(|| o.rows.iter().find(|r| r.key == key).map(|r| r.default.clone()))
    }

    /// Whether the option differs from the file's value.
    pub fn option_changed(&self, key: &str) -> bool {
        self.open.as_ref().and_then(|o| Some(!same(o.current.get(key)?, &o.rows.iter().find(|r| r.key == key)?.default))).unwrap_or(false)
    }

    /// The whole options object for the runner.
    pub fn options_request(&self) -> Option<Request> {
        let o = self.open.as_ref()?;
        Some(Request::Opts(knobs::options_object(&o.rows, &o.current)))
    }

    /// Move a control, as its widget does: the value is fitted to what the control takes (a number rounded to the
    /// step, a count in range), then set as the option. None for a value of the wrong kind.
    pub fn set_control(&mut self, key: &str, v: &Value) -> Option<Request> {
        let v = controls::fit(self.controls().iter().find(|d| d.key == key)?, v)?;
        self.set_option(key, None, v)
    }

    /// Swap a palette control's whole ramp for the named one (`default` is the file's own).
    pub fn set_palette(&mut self, key: &str, name: &str) -> Option<Request> {
        self.controls().iter().find(|d| d.key == key && d.kind == controls::ControlKind::Palette)?;
        let ramp = controls::ramp_of(&self.rows().iter().find(|r| r.key == key)?.default);
        let choice = controls::palette_choices(&ramp).into_iter().find(|c| c.name == name)?;
        self.set_option(key, None, controls::palette_value(&choice))
    }

    /// Set an option (`seed` is the preview's, not sent). `elem` addresses one colour of a ramp.
    pub fn set_option(&mut self, key: &str, elem: Option<usize>, v: Value) -> Option<Request> {
        if self.locked.is_some() {
            return None;
        }
        let o = self.open.as_mut()?;
        let row = o.rows.iter().find(|r| r.key == key)?;
        let new = match (elem, &row.kind) {
            (None, OptKind::Number { .. } | OptKind::Bool | OptKind::Color | OptKind::Text) => v,
            // a whole ramp, as a palette swap
            (None, OptKind::Ramp) if v.is_array() => v,
            (Some(i), OptKind::Ramp) => {
                let mut arr = o.current.get(key).unwrap_or(&row.default).clone();
                *arr.get_mut(i)? = v;
                arr
            }
            _ => return None,
        };
        o.current.insert(key.to_string(), new);
        self.options_request()
    }

    /// The options whose value differs from the file's, in file order (`seed` is the preview's, not an option).
    pub fn changed_options(&self) -> Vec<String> {
        self.open.as_ref().map_or_else(Vec::new, |o| o.rows.iter().filter(|r| o.current.get(&r.key).is_some_and(|v| !same(v, &r.default))).map(|r| r.key.clone()).collect())
    }

    /// Go back to the file's value of an option.
    pub fn reset_option(&mut self, key: &str) -> Option<Request> {
        if self.locked.is_some() {
            return None;
        }
        self.open.as_mut()?.current.remove(key)?;
        self.options_request()
    }

    /// Go back to the file's value of every option.
    pub fn reset_options(&mut self) -> Option<Request> {
        if self.locked.is_some() {
            return None;
        }
        let o = self.open.as_mut()?;
        if std::mem::take(&mut o.current).is_empty() {
            return None;
        }
        self.options_request()
    }

    /// The edits that make the file's default of `key` its current value: one per changed colour of a ramp of the
    /// same length, else the whole value.
    fn default_edits(o: &Open, key: &str) -> Vec<TextEdit> {
        let (Some(row), Some(opts), Some(now)) = (o.rows.iter().find(|r| r.key == key), o.model.as_ref().and_then(|m| m.options.as_ref()), o.current.get(key)) else { return Vec::new() };
        match (&row.default, now) {
            (Value::Array(old), Value::Array(new)) if old.len() == new.len() => old.iter().zip(new).enumerate().filter(|(_, (a, b))| !same(a, b)).filter_map(|(i, (_, b))| knobs::option_edit(o.doc.text(), opts, &format!("{key}[{i}]"), b)).collect(),
            (old, new) if !same(old, new) => knobs::option_edit(o.doc.text(), opts, key, new).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    // -----------------------------------------------------------------------------------------------------
    // Pending edits and Save

    /// Whether the options the author moved differ from the file's values (they go into the file on Save).
    fn options_pending(o: &Open) -> bool {
        o.rows.iter().any(|r| o.current.get(&r.key).is_some_and(|v| !same(v, &r.default)))
    }

    fn has_pending(o: &Open) -> bool {
        Self::options_pending(o) || !o.meta_pending.is_empty() || o.buffer != o.doc.text()
    }

    /// Whether anything is waiting for a save: moved options, `Meta` edits, or source edits.
    pub fn dirty(&self) -> bool {
        self.open.as_ref().is_some_and(Self::has_pending)
    }

    /// The `Meta` fields with a pending edit.
    pub fn meta_pending(&self) -> Vec<&str> {
        self.open.as_ref().map_or_else(Vec::new, |o| o.meta_pending.iter().map(|(k, _)| k.as_str()).collect())
    }

    /// The `Meta` fields as they will read after a save (the file's, with the pending edits applied).
    pub fn meta_rows(&self) -> Vec<knobs::MetaRow> {
        let Some(o) = &self.open else { return Vec::new() };
        o.meta_view.as_ref().or(o.model.as_ref()).map_or_else(Vec::new, knobs::meta_rows)
    }

    /// The fit of the file's `canvas: reach!(..)`; `None` when the effect has no `reach!` canvas the editor can rewrite
    /// (a `fixed!` one, a fit that is not two literals, a file that does not parse).
    pub fn file_fit(&self) -> Option<[f64; 2]> {
        let f = self.open.as_ref()?.model.as_ref()?.meta_field("canvas")?;
        crate::fitbox::parse_canvas(&f.text).map(|s| s.fit)
    }

    /// The fit the preview's box shows: the pending one, else the file's. `None` when `file_fit` is.
    pub fn fit(&self) -> Option<[f64; 2]> {
        let file = self.file_fit()?;
        let pending = self.open.as_ref()?.meta_pending.iter().find_map(|(k, i)| match i {
            MetaInput::Fit(f) if k == "canvas" => Some(*f),
            _ => None,
        });
        Some(pending.unwrap_or(file))
    }

    /// Whether a fit is waiting for a save.
    pub fn fit_pending(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.meta_pending.iter().any(|(k, _)| k == "canvas"))
    }

    /// Set the effect's fit: pending until a save like any `Meta` edit (a rebuild shows it). The file's own value takes
    /// it back to the file's; an effect whose `canvas` the editor cannot rewrite takes nothing (`file_fit` is `None`).
    pub fn set_fit(&mut self, fit: [f64; 2]) -> Result<(), Blocked> {
        self.set_meta("canvas", &MetaInput::Fit(fit))
    }

    /// Set a `Meta` field. The edit is pending until a save: a rebuild is needed to show it, and the file is not
    /// written. A value the field already has takes the field back to the file's.
    pub fn set_meta(&mut self, key: &str, input: &MetaInput) -> Result<(), Blocked> {
        if let Some(b) = self.blocked() {
            return Err(b);
        }
        let o = self.open.as_mut().expect("blocked() checks");
        o.meta_pending.retain(|(k, _)| k != key);
        if o.model.as_ref().and_then(|m| m.meta_field(key)).and_then(|f| knobs::meta_edit(f, input)).is_some() {
            o.meta_pending.push((key.to_string(), input.clone()));
        }
        refresh_meta_view(o);
        Ok(())
    }

    /// Write every pending change in one write and one history entry: the moved options as the file's defaults, the
    /// `Meta` edits, or the source view's text. A file that changed on disk is not written (`Commit::Stale`).
    pub fn save(&mut self) -> Commit {
        if let Some(why) = &self.locked {
            return Commit::Blocked(Blocked::Locked(why.clone()));
        }
        let Some(o) = &self.open else { return Commit::Blocked(Blocked::NoEffect) };
        if o.buffer != o.doc.text() {
            // the pending options stay pending (their spans belong to the file, not to the buffer)
            return if o.meta_pending.is_empty() { self.save_buffer() } else { Commit::Blocked(Blocked::MetaAndSource) };
        }
        let mut names = Vec::new();
        let mut edits: Vec<TextEdit> = Vec::new();
        for r in &o.rows {
            let e = Self::default_edits(o, &r.key);
            if !e.is_empty() {
                names.push(r.key.clone());
                edits.extend(e);
            }
        }
        let meta = meta_edits(o);
        names.extend(o.meta_pending.iter().map(|(k, _)| k.clone()));
        let rebuild = !meta.is_empty();
        edits.extend(meta);
        if edits.is_empty() {
            return Commit::Nothing;
        }
        self.write(&format!("Save {}", names.join(", ")), &edits, rebuild)
    }

    /// Drop every pending edit: the options go back to the file's values (the returned request shows them in the
    /// preview), the `Meta` edits are forgotten and the source buffer is the file again.
    pub fn discard(&mut self) -> Option<Request> {
        if self.locked.is_some() {
            return None;
        }
        let o = self.open.as_mut()?;
        let had = Self::options_pending(o);
        o.current.clear();
        o.meta_pending.clear();
        o.meta_view = None;
        o.buffer = o.doc.text().to_string();
        had.then(|| self.options_request()).flatten()
    }

    // -----------------------------------------------------------------------------------------------------
    // Source

    /// The source view's buffer, as the view reports every change.
    pub fn set_buffer(&mut self, text: &str) {
        if let Some(o) = &mut self.open {
            if o.buffer != text {
                o.buffer = text.to_string();
            }
        }
    }
    pub fn buffer(&self) -> Option<&str> {
        self.open.as_ref().map(|o| o.buffer.as_str())
    }
    pub fn buffer_dirty(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.buffer != o.doc.text())
    }

    /// Write the buffer to the file.
    fn save_buffer(&mut self) -> Commit {
        if let Some(why) = &self.locked {
            return Commit::Blocked(Blocked::Locked(why.clone()));
        }
        let Some(o) = &self.open else { return Commit::Blocked(Blocked::NoEffect) };
        if !self.buffer_dirty() {
            return Commit::Nothing;
        }
        let text = o.buffer.clone();
        let edit = TextEdit { span: 0..o.doc.text().len(), text };
        self.write("Save source", &[edit], true)
    }

    /// The file changed on disk under the open effect (Studio's own writes never arrive here).
    pub fn on_disk_changes(&mut self, changes: &[Change]) -> DiskEffect {
        let mut fx = DiskEffect::default();
        let Some(o) = &mut self.open else { return fx };
        for c in changes {
            if c.path == o.entry.path {
                match c.hash {
                    None => fx.gone = true,
                    Some(h) if h == o.doc.hash() => {}
                    Some(_) if Self::has_pending(o) || o.conflict => {
                        o.conflict = true;
                        fx.conflict = true;
                    }
                    Some(_) => {
                        if o.doc.reload().is_ok() {
                            o.buffer = o.doc.text().to_string();
                            reparse(o);
                            fx.rebuild = true;
                            fx.buffer_replaced = true;
                        }
                    }
                }
            } else if let Some(l) = o.libs.iter_mut().find(|l| l.path == c.path) {
                if c.hash != Some(l.hash()) && l.reload().is_ok() {
                    reparse(o);
                    fx.rebuild = true;
                }
            } else if o.entry.lib_paths.contains(&c.path) {
                // a helper of the chain that could not be read before: retry it
                if Document::load(&c.path).is_ok() {
                    o.libs = o.entry.lib_paths.iter().filter_map(|p| Document::load(p).ok()).collect();
                    reparse(o);
                    fx.rebuild = true;
                }
            }
        }
        fx
    }

    /// The effect's helper chain changed (a `_lib.rs` came or went above it): the helper documents follow it; the
    /// effect's own pending edits stay. True when the chain differs, so the build is stale.
    pub fn sync_libs(&mut self, lib_paths: &[PathBuf]) -> bool {
        let Some(o) = &mut self.open else { return false };
        if o.entry.lib_paths == lib_paths {
            return false;
        }
        o.entry.lib_paths = lib_paths.to_vec();
        o.libs = lib_paths.iter().filter_map(|p| Document::load(p).ok()).collect();
        true
    }

    /// Whether the file changed on disk while edits were pending (the banner shows).
    pub fn conflict(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.conflict)
    }

    /// Take the file as it is on disk; every pending edit is dropped. The text for the view.
    pub fn reload_from_disk(&mut self) -> io::Result<Option<&str>> {
        let Some(o) = &mut self.open else { return Ok(None) };
        o.doc.reload()?;
        o.buffer = o.doc.text().to_string();
        o.conflict = false;
        o.current.clear();
        o.meta_pending.clear();
        reparse(o);
        Ok(Some(&o.buffer))
    }

    /// Keep the pending edits: the file on disk is the baseline now, so a save writes them over it. Whether the
    /// source buffer was clean and now holds the new file (the view must be refreshed).
    pub fn keep_mine(&mut self) -> io::Result<bool> {
        let Some(o) = &mut self.open else { return Ok(false) };
        let clean = o.buffer == o.doc.text();
        o.doc.reload()?;
        if clean {
            o.buffer = o.doc.text().to_string();
        }
        o.conflict = false;
        reparse(o);
        Ok(clean)
    }

    /// The file on disk against the buffer, as a unified diff.
    pub fn conflict_diff(&self) -> Option<String> {
        let o = self.open.as_ref()?;
        let disk = std::fs::read_to_string(&o.entry.path).ok()?;
        let rel = o.entry.path.strip_prefix(&self.repo).unwrap_or(&o.entry.path).to_string_lossy().into_owned();
        Some(crate::textdiff::unified(&rel, Some(&disk), Some(&o.buffer)))
    }

    // -----------------------------------------------------------------------------------------------------
    // History

    /// Revert a history entry; the open effect is reloaded from what the revert left. Studio's own writes are
    /// recorded, so the watcher does not report them. The preview must be rebuilt after it.
    pub fn revert(&mut self, n: u32, force: bool) -> Result<Reverted, RevertError> {
        if let Some(why) = &self.locked {
            return Err(RevertError::Io(io::Error::other(why.clone())));
        }
        if self.dirty() {
            return Err(RevertError::Io(io::Error::other("There are unsaved edits: save or discard them first.")));
        }
        let r = self.history.revert(n, force)?;
        for p in &r.restored {
            if let Ok(bytes) = std::fs::read(self.repo.join(p)) {
                self.own.record(&self.repo.join(p), crate::edit::hash(&bytes));
            }
        }
        if let Some(o) = &mut self.open {
            if o.doc.reload().is_ok() {
                o.buffer = o.doc.text().to_string();
                o.conflict = false;
                reparse(o);
            }
        }
        Ok(r)
    }

    // -----------------------------------------------------------------------------------------------------

    /// The one write path: snapshot the file, write the edits if it still holds what was read, keep the entry.
    fn write(&mut self, label: &str, edits: &[TextEdit], rebuild: bool) -> Commit {
        let o = self.open.as_mut().expect("callers checked");
        let pending = match self.history.begin(label, &Scope::file(&o.entry.path)) {
            Ok(p) => p,
            Err(e) => return Commit::Failed(format!("could not snapshot the file: {e}")),
        };
        // a source save writes with unsaved edits in the buffer; pending options and `Meta` edits are kept too
        let buffer_dirty = o.buffer != o.doc.text();
        let dirty = Self::has_pending(o);
        let written = o.doc.write_edits(edits, &self.own);
        let entry = self.history.finish(pending).ok().flatten();
        match written {
            Ok(()) => {
                o.buffer = o.doc.text().to_string();
                o.meta_pending.clear();
                reparse(o);
                Commit::Written { entry, rebuild }
            }
            Err(WriteError::Stale) => {
                // pending edits are never dropped: the banner asks what to do with them. The file was read again,
                // and a clean buffer follows it.
                if dirty {
                    o.conflict = true;
                }
                if !buffer_dirty {
                    o.buffer = o.doc.text().to_string();
                }
                reparse(o);
                Commit::Stale
            }
            Err(e) => Commit::Failed(e.to_string()),
        }
    }
}

/// The `Meta` edits of the pending inputs, over the text as read.
fn meta_edits(o: &Open) -> Vec<TextEdit> {
    let Some(m) = &o.model else { return Vec::new() };
    o.meta_pending.iter().filter_map(|(k, input)| m.meta_field(k).and_then(|f| knobs::meta_edit(f, input))).collect()
}

/// The model of the file with the pending `Meta` edits applied, for the Effect panel's clip fields.
fn refresh_meta_view(o: &mut Open) {
    o.meta_view = if o.meta_pending.is_empty() { None } else { crate::rewrite::apply_edits(o.doc.text(), &meta_edits(o)).ok().and_then(|t| parse(&t).ok()) };
}

/// Whether two option values are the same: a number written `20` in the file and set as `20.0` by a control is.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        _ => a == b,
    }
}

/// Parse the file again after it changed; the options the author set that are still options stay set.
fn reparse(o: &mut Open) {
    match parse(o.doc.text()) {
        Ok(m) => {
            o.rows = m.options.as_ref().map(|op| knobs::option_rows(o.doc.text(), op)).unwrap_or_default();
            o.model = Some(m);
            o.parse_error = None;
        }
        Err(e) => {
            o.model = None;
            o.parse_error = Some(e.to_string());
            o.rows.clear();
        }
    }
    let model = o.model.as_ref();
    o.meta_pending.retain(|(k, input)| model.and_then(|m| m.meta_field(k)).and_then(|f| knobs::meta_edit(f, input)).is_some());
    o.current.retain(|k, _| o.rows.iter().any(|r| &r.key == k));
    refresh_meta_view(o);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{ChangeKind, Status};
    use crate::scan::FX_DIR;
    use crate::testutil::Tmp;
    use crate::watch::Change;
    use serde_json::json;

    const SRC: &str = r####"use super::lib_::helper;
use pixelfx::core::*;
pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "x",
        duration: 2.0,
        loop_: true,
        fps: 30.0,
        options: r##"{ "n": 12, "f": 0.5, "tint": "#ff8800", "ramp": ["#000000", "#ffffff"], "seed": 4 }"##,
        controls: &[
            Control { key: "n", label: "Count", group: "Rings", help: "How many.", kind: ControlKind::Count { min: 1, max: 20 } },
            Control { key: "f", label: "Blend", group: "Smoke", help: "", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "ramp", label: "Palette", group: "Smoke", help: "", kind: ControlKind::Palette },
            Control { key: "tint", label: "Tint", group: "Smoke", help: "", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};
fn draw(p: &mut Painter, t: f64, o: &Opts) {
    p.glow(1.0, 0.35, "#ff8800");
    p.glow(2.0, 40.5, "#00ff00");
}
"####;
    const REL: &str = "fire/torch.rs";

    struct Fx {
        tmp: Tmp,
        ed: Editor,
        path: PathBuf,
    }

    fn setup(name: &str) -> Fx {
        setup_src(name, SRC)
    }

    fn setup_src(name: &str, src: &str) -> Fx {
        let tmp = Tmp::new(name);
        let path = tmp.put(&format!("{FX_DIR}/{REL}"), src);
        tmp.put(&format!("{FX_DIR}/fire/_lib.rs"), "pub fn helper() {}\n");
        tmp.put(&format!("{FX_DIR}/index.rs"), "// index\n");
        let mut ed = Editor::new(&crate::project::Project::pixelfx(tmp.path())).unwrap();
        let entry = EffectEntry { id: "fire/torch".into(), path: path.clone(), lib_paths: vec![tmp.join(format!("{FX_DIR}/fire/_lib.rs"))], draft: false };
        ed.open(&entry).unwrap();
        ed.built();
        Fx { tmp, ed, path }
    }

    fn disk(fx: &Fx) -> String {
        std::fs::read_to_string(&fx.path).unwrap()
    }

    #[test]
    fn save_writes_the_moved_option_in_one_edit_and_one_history_entry_and_nothing_before() {
        let mut fx = setup("ed-default");
        assert!(fx.ed.set_option("f", None, json!(0.9)).is_some());
        assert_eq!(disk(&fx), SRC, "nothing is written while the option moves");
        assert_eq!(fx.ed.changed_options(), ["f"]);
        let c = fx.ed.save();
        let Commit::Written { entry: Some(n), rebuild: false } = c else { panic!("{c:?}") };
        assert_eq!(disk(&fx), SRC.replace("\"f\": 0.5", "\"f\": 0.9"));
        assert!(fx.ed.changed_options().is_empty());
        assert_eq!(fx.ed.history().entries().len(), 1);
        let e = fx.ed.history().entry(n).unwrap();
        assert_eq!((e.changes.len(), e.changes[0].kind, e.label.as_str()), (1, ChangeKind::Modified, "Save f"));
        // the watcher is told it was Studio's own write
        assert!(fx.ed.own_writes().consume(&fx.path, Some(crate::edit::hash(disk(&fx).as_bytes()))));
    }

    #[test]
    fn a_changed_helper_chain_follows_the_files_and_keeps_pending_edits() {
        let mut fx = setup("ed-libs");
        let lib = fx.tmp.join(format!("{FX_DIR}/fire/_lib.rs"));
        fx.ed.set_option("f", None, json!(0.9));
        assert!(!fx.ed.sync_libs(std::slice::from_ref(&lib)), "same chain: nothing to rebuild");
        // the helper is removed: its file is gone and the chain is empty; reading its change must not fail
        std::fs::remove_file(&lib).unwrap();
        assert!(fx.ed.sync_libs(&[]));
        let gone = Change { path: lib.clone(), hash: None };
        assert!(!fx.ed.on_disk_changes(&[gone]).rebuild, "the removed helper is no longer followed");
        assert_eq!(fx.ed.changed_options(), ["f"]);
        // a helper added again is followed: its edits rebuild
        std::fs::write(&lib, "pub fn helper() {}\n").unwrap();
        assert!(fx.ed.sync_libs(std::slice::from_ref(&lib)));
        std::fs::write(&lib, "pub fn helper() { }\n").unwrap();
        let h = Some(crate::edit::hash(b"pub fn helper() { }\n"));
        assert!(fx.ed.on_disk_changes(&[Change { path: lib, hash: h }]).rebuild);
        assert_eq!(fx.ed.changed_options(), ["f"]);
    }

    #[test]
    fn a_helper_that_could_not_be_read_is_followed_once_it_can() {
        let mut fx = setup("ed-libs-bad");
        let lib = fx.tmp.join(format!("{FX_DIR}/fire/_lib.rs"));
        fx.ed.sync_libs(&[]);
        std::fs::write(&lib, [0xff, 0xfe]).unwrap();
        assert!(fx.ed.sync_libs(std::slice::from_ref(&lib)));
        let bad = Some(crate::edit::hash(&[0xff, 0xfe]));
        assert!(!fx.ed.on_disk_changes(&[Change { path: lib.clone(), hash: bad }]).rebuild, "still unreadable");
        std::fs::write(&lib, "pub fn helper() {}\n").unwrap();
        let h = Some(crate::edit::hash(b"pub fn helper() {}\n"));
        assert!(fx.ed.on_disk_changes(&[Change { path: lib.clone(), hash: h }]).rebuild);
        std::fs::write(&lib, "pub fn helper() { }\n").unwrap();
        let h = Some(crate::edit::hash(b"pub fn helper() { }\n"));
        assert!(fx.ed.on_disk_changes(&[Change { path: lib, hash: h }]).rebuild, "now loaded, edits rebuild");
    }

    #[test]
    fn an_option_back_at_the_files_value_writes_nothing() {
        let mut fx = setup("ed-back");
        fx.ed.set_option("f", None, json!(0.9));
        fx.ed.set_option("f", None, json!(0.5));
        assert!(fx.ed.changed_options().is_empty());
        assert_eq!(fx.ed.save(), Commit::Nothing);
        assert_eq!(disk(&fx), SRC);
        assert!(fx.ed.history().entries().is_empty());
    }

    #[test]
    fn several_options_are_one_write_and_one_entry() {
        let mut fx = setup("ed-multi");
        fx.ed.set_option("f", None, json!(0.7));
        fx.ed.set_option("n", None, json!(20));
        fx.ed.set_option("tint", None, json!("#010203"));
        assert_eq!(fx.ed.changed_options(), ["n", "f", "tint"], "in file order");
        assert!(matches!(fx.ed.save(), Commit::Written { rebuild: false, .. }));
        assert_eq!(disk(&fx), SRC.replace("\"f\": 0.5", "\"f\": 0.7").replace("\"n\": 12", "\"n\": 20").replace("#ff8800\", \"ramp", "#010203\", \"ramp"));
        assert_eq!(fx.ed.history().entries().len(), 1);
        assert!(fx.ed.changed_options().is_empty());
    }

    #[test]
    fn reset_goes_back_to_the_files_value_for_one_option_or_all() {
        let mut fx = setup("ed-reset");
        fx.ed.set_option("f", None, json!(0.7));
        fx.ed.set_option("n", None, json!(20));
        let Some(Request::Opts(o)) = fx.ed.reset_option("f") else { panic!() };
        assert_eq!((o["f"].clone(), o["n"].clone()), (json!(0.5), json!(20)));
        assert_eq!(fx.ed.changed_options(), ["n"]);
        assert!(fx.ed.reset_option("f").is_none(), "already the file's value");
        let Some(Request::Opts(o)) = fx.ed.reset_options() else { panic!() };
        assert_eq!(o["n"], 12);
        assert!(fx.ed.changed_options().is_empty() && fx.ed.reset_options().is_none());
        assert_eq!(disk(&fx), SRC);
    }

    #[test]
    fn the_effects_controls_are_read_from_its_source() {
        let fx = setup("ed-controls");
        assert_eq!(fx.ed.controls().iter().map(|c| (c.key.as_str(), c.group.as_str())).collect::<Vec<_>>(), [("n", "Rings"), ("f", "Smoke"), ("ramp", "Smoke"), ("tint", "Smoke")]);
        assert!(crate::controls::usable(fx.ed.controls(), fx.ed.rows()).len() == 4);
    }

    #[test]
    fn moving_a_control_fits_the_value_and_drives_the_preview_without_writing() {
        let mut fx = setup("ed-control");
        let Some(Request::Opts(o)) = fx.ed.set_control("f", &json!(0.93)) else { panic!() };
        assert_eq!(o["f"], json!(0.95), "rounded to the step");
        let Some(Request::Opts(o)) = fx.ed.set_control("n", &json!(99)) else { panic!() };
        assert_eq!(o["n"], json!(20), "clamped to the range");
        assert!(fx.ed.set_control("tint", &json!("#AA00BB")).is_some());
        assert_eq!(fx.ed.option_value("tint"), Some(json!("#aa00bb")));
        assert!(fx.ed.set_control("n", &json!("many")).is_none(), "the wrong kind of value");
        assert!(fx.ed.set_control("seed", &json!(5)).is_none() && fx.ed.set_control("nothing", &json!(1)).is_none(), "not a control");
        assert_eq!(disk(&fx), SRC);
        fx.ed.lock(Some("agent".into()));
        assert!(fx.ed.set_control("n", &json!(3)).is_none());
    }

    #[test]
    fn a_palette_swap_sets_the_whole_ramp_and_save_writes_it_whole() {
        let mut fx = setup("ed-palette");
        let Some(Request::Opts(o)) = fx.ed.set_palette("ramp", "fire") else { panic!() };
        assert_eq!(o["ramp"], json!(pixelfx::core::color::pal::FIRE));
        assert!(fx.ed.set_palette("ramp", "no-such").is_none() && fx.ed.set_palette("f", "fire").is_none());
        let fire = pixelfx::core::color::pal::FIRE.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
        assert!(matches!(fx.ed.save(), Commit::Written { .. }));
        assert_eq!(disk(&fx), SRC.replace("[\"#000000\", \"#ffffff\"]", &format!("[{fire}]")));
        // after the write the file's own ramp is fire; "default" is that, and another swap can be reset
        fx.ed.set_palette("ramp", "ice").unwrap();
        assert_eq!(fx.ed.changed_options(), ["ramp"]);
        let Some(Request::Opts(o)) = fx.ed.set_palette("ramp", "default") else { panic!() };
        assert_eq!(o["ramp"], json!(pixelfx::core::color::pal::FIRE));
        assert!(fx.ed.changed_options().is_empty());
    }

    #[test]
    fn a_stale_save_writes_nothing_keeps_the_pending_edits_and_raises_the_conflict() {
        let mut fx = setup("ed-stale");
        fx.ed.set_option("f", None, json!(0.6));
        fx.ed.set_meta("fps", &MetaInput::Number(24.0)).unwrap();
        let theirs = SRC.replace("duration: 2.0", "duration: 3.0");
        std::fs::write(&fx.path, &theirs).unwrap();
        assert_eq!(fx.ed.save(), Commit::Stale);
        assert_eq!(disk(&fx), theirs, "their bytes survive");
        assert!(fx.ed.history().entries().is_empty());
        assert!(fx.ed.conflict() && fx.ed.dirty());
        // the author's values are still pending, and the preview still shows them
        assert_eq!(fx.ed.option_value("f"), Some(json!(0.6)));
        assert_eq!(fx.ed.meta_pending(), ["fps"]);
        // keep mine: the disk is the baseline, and a save now lands the pending edits on top of their change
        assert!(fx.ed.keep_mine().unwrap());
        assert!(!fx.ed.conflict());
        assert!(matches!(fx.ed.save(), Commit::Written { rebuild: true, .. }));
        assert_eq!(disk(&fx), theirs.replace("\"f\": 0.5", "\"f\": 0.6").replace("fps: 30.0", "fps: 24.0"));
        assert!(!fx.ed.dirty());
    }

    #[test]
    fn a_disk_change_while_edits_are_pending_is_a_conflict_not_a_reload() {
        let mut fx = setup("ed-pending-disk");
        fx.ed.set_option("f", None, json!(0.6));
        let theirs = SRC.replace("duration: 2.0", "duration: 3.0");
        std::fs::write(&fx.path, &theirs).unwrap();
        let ch = [Change { path: fx.path.clone(), hash: Some(crate::edit::hash(theirs.as_bytes())) }];
        assert_eq!(fx.ed.on_disk_changes(&ch), DiskEffect { conflict: true, ..Default::default() });
        assert!(fx.ed.conflict());
        assert_eq!(fx.ed.option_value("f"), Some(json!(0.6)));
        assert_eq!(fx.ed.text(), Some(SRC), "the file is not taken until the author says so");
        // the save that follows is refused too
        assert_eq!(fx.ed.save(), Commit::Stale);
        assert_eq!(disk(&fx), theirs);
        // reload: the pending edits are dropped and the file is the model
        fx.ed.reload_from_disk().unwrap();
        assert!(!fx.ed.conflict() && !fx.ed.dirty());
        assert_eq!(fx.ed.option_value("f"), Some(json!(0.5)));
        assert_eq!(fx.ed.text(), Some(theirs.as_str()));
    }

    #[test]
    fn a_whole_ramp_swap_of_another_length_is_written_whole_and_the_ramp_of_the_same_length_by_element() {
        let mut fx = setup("ed-swap");
        let three = json!(["#111111", "#222222", "#333333"]);
        let Some(Request::Opts(o)) = fx.ed.set_option("ramp", None, three.clone()) else { panic!() };
        assert_eq!(o["ramp"], three);
        assert!(matches!(fx.ed.save(), Commit::Written { .. }));
        assert_eq!(disk(&fx), SRC.replace("[\"#000000\", \"#ffffff\"]", "[\"#111111\", \"#222222\", \"#333333\"]"));
        assert!(fx.ed.changed_options().is_empty());
        // the same length again: only the changed colour is touched
        fx.ed.set_option("ramp", None, json!(["#111111", "#222222", "#444444"]));
        assert!(matches!(fx.ed.save(), Commit::Written { .. }));
        assert_eq!(disk(&fx), SRC.replace("[\"#000000\", \"#ffffff\"]", "[\"#111111\", \"#222222\", \"#444444\"]"));
        // a ramp is not a scalar
        assert!(fx.ed.set_option("f", None, json!(1)).is_some());
    }

    #[test]
    fn options_go_to_the_runner_whole_and_save_writes_the_value() {
        let mut fx = setup("ed-options");
        let Some(Request::Opts(o)) = fx.ed.set_option("f", None, json!(0.9)) else { panic!() };
        assert_eq!((o["f"].clone(), o["n"].clone(), o.get("seed")), (json!(0.9), json!(12), None));
        assert!(fx.ed.option_changed("f") && !fx.ed.option_changed("n"));
        assert_eq!(disk(&fx), SRC, "an option change is live only");
        let c = fx.ed.save();
        assert!(matches!(c, Commit::Written { rebuild: false, .. }), "{c:?}");
        assert_eq!(disk(&fx), SRC.replace("\"f\": 0.5", "\"f\": 0.9"));
        assert!(!fx.ed.option_changed("f"), "now it is the file's value");
        assert_eq!(fx.ed.option_value("f"), Some(json!(0.9)));
        // an option nobody changed has nothing to write
        assert_eq!(fx.ed.save(), Commit::Nothing);
        // the seed is not an option the runner takes
        assert!(matches!(fx.ed.options_request(), Some(Request::Opts(o)) if o.get("seed").is_none()));
    }

    #[test]
    fn a_ramp_colour_is_set_one_element_at_a_time_and_only_the_changed_ones_are_written() {
        let mut fx = setup("ed-ramp");
        fx.ed.set_option("ramp", Some(1), json!("#123456")).unwrap();
        assert_eq!(fx.ed.option_value("ramp"), Some(json!(["#000000", "#123456"])));
        assert!(fx.ed.set_option("ramp", Some(5), json!("#123456")).is_none(), "no such element");
        assert!(fx.ed.set_option("ramp", None, json!("#123456")).is_none(), "a ramp is set by element or as a whole list");
        assert!(matches!(fx.ed.save(), Commit::Written { .. }));
        assert_eq!(disk(&fx), SRC.replace("\"#ffffff\"]", "\"#123456\"]"));
    }

    #[test]
    fn options_the_author_set_are_sent_again_to_a_new_build() {
        let mut fx = setup("ed-resend");
        assert!(fx.ed.built().is_none(), "nothing changed, nothing to send");
        fx.ed.set_option("n", None, json!(20));
        fx.ed.rebuild_started();
        assert!(fx.ed.building());
        let Some(Request::Opts(o)) = fx.ed.built() else { panic!() };
        assert_eq!(o["n"], 20);
        assert!(!fx.ed.building());
    }

    #[test]
    fn a_meta_edit_is_pending_until_save_which_writes_and_asks_for_a_rebuild() {
        let mut fx = setup("ed-meta");
        assert_eq!(fx.ed.set_meta("duration", &MetaInput::Number(1.5)), Ok(()));
        assert_eq!(disk(&fx), SRC, "nothing is written");
        assert!(fx.ed.dirty());
        assert_eq!(fx.ed.meta_pending(), ["duration"]);
        let shown = fx.ed.meta_rows().into_iter().find(|r| r.key == "duration").unwrap();
        assert_eq!((shown.text.as_str(), shown.value.clone()), ("1.5", crate::model::MetaValue::Float(1.5)), "the panel shows the pending value");
        assert_eq!(fx.ed.model().unwrap().meta_field("duration").unwrap().text, "2.0", "the model is the file's");
        let c = fx.ed.save();
        assert!(matches!(c, Commit::Written { rebuild: true, entry: Some(_) }), "{c:?}");
        assert_eq!(disk(&fx), SRC.replace("duration: 2.0", "duration: 1.5"));
        assert!(!fx.ed.dirty() && fx.ed.meta_pending().is_empty());
        // the file's own value again is no edit; a value of the wrong kind is none either
        assert_eq!(fx.ed.set_meta("duration", &MetaInput::Number(1.5)), Ok(()));
        assert_eq!(fx.ed.set_meta("duration", &MetaInput::Bool(true)), Ok(()));
        assert!(!fx.ed.dirty());
        // moving a field and moving it back leaves nothing pending
        fx.ed.set_meta("duration", &MetaInput::Number(2.5)).unwrap();
        assert!(fx.ed.dirty());
        fx.ed.set_meta("duration", &MetaInput::Number(1.5)).unwrap();
        assert!(!fx.ed.dirty());
    }

    #[test]
    fn save_writes_every_pending_change_in_one_write_and_one_snapshot() {
        let mut fx = setup("ed-save-all");
        fx.ed.set_option("f", None, json!(0.7));
        fx.ed.set_control("n", &json!(20)).unwrap();
        fx.ed.set_palette("ramp", "fire").unwrap();
        fx.ed.set_meta("duration", &MetaInput::Number(1.5)).unwrap();
        assert_eq!(disk(&fx), SRC, "nothing is written while editing");
        assert!(fx.ed.dirty());
        let c = fx.ed.save();
        let Commit::Written { entry: Some(n), rebuild: true } = c else { panic!("{c:?}") };
        let fire = pixelfx::core::color::pal::FIRE.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
        let want = SRC
            .replace("\"f\": 0.5", "\"f\": 0.7")
            .replace("\"n\": 12", "\"n\": 20")
            .replace("[\"#000000\", \"#ffffff\"]", &format!("[{fire}]"))
            .replace("duration: 2.0", "duration: 1.5");
        assert_eq!(disk(&fx), want);
        assert_eq!(fx.ed.history().entries().len(), 1, "one snapshot");
        assert_eq!(fx.ed.history().entry(n).unwrap().changes.len(), 1);
        assert!(!fx.ed.dirty() && fx.ed.changed_options().is_empty());
        assert_eq!(fx.ed.save(), Commit::Nothing);
    }

    #[test]
    fn discard_gives_the_preview_the_files_values_again() {
        let mut fx = setup("ed-discard");
        fx.ed.set_option("f", None, json!(0.7));
        fx.ed.set_meta("duration", &MetaInput::Number(1.5)).unwrap();
        assert!(fx.ed.dirty());
        let Some(Request::Opts(o)) = fx.ed.discard() else { panic!("the runner must be told the file's values") };
        assert_eq!((o["f"].clone(), o["n"].clone()), (json!(0.5), json!(12)));
        assert!(!fx.ed.dirty() && fx.ed.changed_options().is_empty() && fx.ed.meta_pending().is_empty());
        assert_eq!(fx.ed.option_value("f"), Some(json!(0.5)));
        assert_eq!(fx.ed.meta_rows().into_iter().find(|r| r.key == "duration").unwrap().text, "2.0");
        assert_eq!(disk(&fx), SRC);
        assert!(fx.ed.history().entries().is_empty());
        assert!(fx.ed.discard().is_none(), "nothing left to drop");
    }

    #[test]
    fn pending_edits_leave_the_file_untouched_when_the_editor_goes_away() {
        let mut fx = setup("ed-quit");
        fx.ed.set_option("f", None, json!(0.7));
        fx.ed.set_meta("fps", &MetaInput::Number(12.0)).unwrap();
        fx.ed.end_session();
        assert_eq!(disk(&fx), SRC);
    }

    #[test]
    fn a_save_with_source_edits_and_pending_meta_is_refused_and_one_with_options_keeps_them() {
        let mut fx = setup("ed-both");
        fx.ed.set_meta("fps", &MetaInput::Number(12.0)).unwrap();
        fx.ed.set_buffer(&SRC.replace("0.35", "0.36"));
        assert_eq!(fx.ed.save(), Commit::Blocked(Blocked::MetaAndSource));
        assert_eq!(disk(&fx), SRC);
        fx.ed.discard();
        fx.ed.set_option("f", None, json!(0.7));
        fx.ed.set_buffer(&SRC.replace("0.35", "0.36"));
        assert!(matches!(fx.ed.save(), Commit::Written { rebuild: true, .. }));
        assert_eq!(disk(&fx), SRC.replace("0.35", "0.36"), "the source text is what was written");
        assert_eq!(fx.ed.changed_options(), ["f"], "the moved option is still pending");
        assert!(matches!(fx.ed.save(), Commit::Written { rebuild: false, .. }));
        assert_eq!(disk(&fx), SRC.replace("0.35", "0.36").replace("\"f\": 0.5", "\"f\": 0.7"));
    }

    #[test]
    fn source_edits_block_the_writes_until_saved_and_a_save_rebuilds() {
        let mut fx = setup("ed-source");
        assert!(!fx.ed.buffer_dirty());
        fx.ed.set_buffer(&SRC.replace("0.35", "0.36"));
        assert!(fx.ed.buffer_dirty());
        assert_eq!(fx.ed.blocked(), Some(Blocked::DirtyBuffer));
        assert_eq!(fx.ed.set_meta("fps", &MetaInput::Number(24.0)), Err(Blocked::DirtyBuffer));
        // options are live; a source save leaves them pending
        assert!(fx.ed.set_option("n", None, json!(3)).is_some());
        let c = fx.ed.save_buffer();
        assert!(matches!(c, Commit::Written { rebuild: true, entry: Some(_) }), "{c:?}");
        assert_eq!(disk(&fx), SRC.replace("0.35", "0.36"));
        assert!(!fx.ed.buffer_dirty() && fx.ed.blocked().is_none());
        assert_eq!(fx.ed.save_buffer(), Commit::Nothing);
        // discarding goes back to the file
        fx.ed.set_buffer("junk");
        assert!(fx.ed.discard().is_some(), "the moved option goes back too");
        assert_eq!(fx.ed.buffer(), Some(SRC.replace("0.35", "0.36").as_str()));
    }

    #[test]
    fn a_file_that_does_not_parse_can_still_be_saved_and_has_no_options() {
        let mut fx = setup("ed-broken");
        fx.ed.set_buffer("fn broken( {");
        assert!(matches!(fx.ed.save_buffer(), Commit::Written { rebuild: true, .. }));
        assert!(fx.ed.model().is_none() && fx.ed.parse_error().is_some());
        assert_eq!(fx.ed.blocked(), Some(Blocked::NoModel));
        assert!(fx.ed.rows().is_empty());
        // fixing it brings the model back
        fx.ed.set_buffer(SRC);
        assert!(matches!(fx.ed.save_buffer(), Commit::Written { .. }));
        assert!(fx.ed.model().is_some() && fx.ed.blocked().is_none());
    }

    #[test]
    fn a_save_over_a_file_that_changed_is_a_conflict_not_an_overwrite() {
        let mut fx = setup("ed-save-stale");
        let mine = SRC.replace("0.35", "0.36");
        fx.ed.set_buffer(&mine);
        let theirs = SRC.replace("duration: 2.0", "duration: 3.0");
        std::fs::write(&fx.path, &theirs).unwrap();
        assert_eq!(fx.ed.save_buffer(), Commit::Stale);
        assert_eq!(disk(&fx), theirs, "their bytes survive");
        assert_eq!(fx.ed.buffer(), Some(mine.as_str()), "my edits are not dropped");
        assert!(fx.ed.conflict() && fx.ed.buffer_dirty());
        // the watcher's later report of the same change adds nothing
        assert_eq!(fx.ed.on_disk_changes(&[Change { path: fx.path.clone(), hash: Some(crate::edit::hash(theirs.as_bytes())) }]), DiskEffect::default());
    }

    #[test]
    fn a_disk_change_reloads_a_clean_buffer_and_tells_a_dirty_one() {
        let mut fx = setup("ed-disk");
        let theirs = SRC.replace("duration: 2.0", "duration: 3.0");
        std::fs::write(&fx.path, &theirs).unwrap();
        let h = crate::edit::hash(theirs.as_bytes());
        let ch = |hash| [Change { path: fx.path.clone(), hash }];
        // the same content as already read is nothing
        assert_eq!(fx.ed.on_disk_changes(&[Change { path: fx.path.clone(), hash: Some(crate::edit::hash(SRC.as_bytes())) }]), DiskEffect::default());
        // a clean buffer follows the file
        assert_eq!(fx.ed.on_disk_changes(&ch(Some(h))), DiskEffect { rebuild: true, buffer_replaced: true, ..Default::default() });
        assert_eq!(fx.ed.buffer(), Some(theirs.as_str()));
        assert_eq!(fx.ed.model().unwrap().meta_field("duration").unwrap().text, "3.0");
        // a dirty buffer is not touched
        fx.ed.set_buffer("my edits");
        let again = theirs.replace("fps: 30.0", "fps: 12.0");
        std::fs::write(&fx.path, &again).unwrap();
        let fxr = fx.ed.on_disk_changes(&ch(Some(crate::edit::hash(again.as_bytes()))));
        assert_eq!(fxr, DiskEffect { conflict: true, ..Default::default() });
        assert!(fx.ed.conflict());
        assert_eq!(fx.ed.buffer(), Some("my edits"));
        let d = fx.ed.conflict_diff().unwrap();
        assert!(d.contains("-fps: 12.0") || d.contains("-        fps: 12.0"), "the diff is disk against my buffer: {d}");
        assert!(d.contains("+my edits"));
        // a removed file
        assert!(fx.ed.on_disk_changes(&ch(None)).gone);
    }

    #[test]
    fn a_conflict_is_resolved_by_reloading_or_by_keeping_mine() {
        let mut fx = setup("ed-resolve");
        let theirs = SRC.replace("duration: 2.0", "duration: 3.0");
        fx.ed.set_buffer(&SRC.replace("0.35", "0.36"));
        std::fs::write(&fx.path, &theirs).unwrap();
        fx.ed.on_disk_changes(&[Change { path: fx.path.clone(), hash: Some(crate::edit::hash(theirs.as_bytes())) }]);
        assert!(fx.ed.conflict());
        // keep mine: the disk is the baseline, my buffer stays dirty, and saving overwrites the file
        fx.ed.keep_mine().unwrap();
        assert!(!fx.ed.conflict() && fx.ed.buffer_dirty());
        assert!(matches!(fx.ed.save_buffer(), Commit::Written { rebuild: true, .. }));
        assert_eq!(disk(&fx), SRC.replace("0.35", "0.36"));

        // reload: my edits are dropped
        fx.ed.set_buffer("more edits");
        std::fs::write(&fx.path, &theirs).unwrap();
        fx.ed.on_disk_changes(&[Change { path: fx.path.clone(), hash: Some(crate::edit::hash(theirs.as_bytes())) }]);
        assert!(fx.ed.conflict());
        assert_eq!(fx.ed.reload_from_disk().unwrap(), Some(theirs.as_str()));
        assert!(!fx.ed.conflict() && !fx.ed.buffer_dirty());
    }

    #[test]
    fn a_change_to_the_categorys_lib_rebuilds_without_touching_the_buffer() {
        let mut fx = setup("ed-lib");
        let lib = fx.tmp.join(format!("{FX_DIR}/fire/_lib.rs"));
        fx.ed.set_buffer("my edits");
        std::fs::write(&lib, "pub fn helper() { /* f32 */ }\n").unwrap();
        let e = fx.ed.on_disk_changes(&[Change { path: lib, hash: Some(1) }]);
        assert_eq!(e, DiskEffect { rebuild: true, ..Default::default() });
        assert_eq!(fx.ed.buffer(), Some("my edits"));
        // a file that is none of ours is not ours to react to
        assert_eq!(fx.ed.on_disk_changes(&[Change { path: fx.tmp.join("other.rs"), hash: Some(1) }]), DiskEffect::default());
    }

    #[test]
    fn an_agent_turn_locks_every_editor() {
        let mut fx = setup("ed-lock");
        fx.ed.lock(Some("The agent is working.".into()));
        assert_eq!(fx.ed.blocked(), Some(Blocked::Locked("The agent is working.".into())));
        assert!(fx.ed.set_option("n", None, json!(3)).is_none());
        assert!(fx.ed.reset_options().is_none());
        assert!(matches!(fx.ed.set_meta("fps", &MetaInput::Number(24.0)), Err(Blocked::Locked(_))));
        assert!(matches!(fx.ed.save(), Commit::Blocked(Blocked::Locked(_))));
        fx.ed.set_buffer("x");
        assert!(matches!(fx.ed.save_buffer(), Commit::Blocked(Blocked::Locked(_))));
        assert!(fx.ed.revert(1, false).is_err());
        fx.ed.lock(None);
        assert!(fx.ed.set_option("n", None, json!(3)).is_some());
    }

    #[test]
    fn the_agents_own_tools_work_through_the_turn_lock_and_the_lock_comes_back() {
        let mut fx = setup("ed-agent");
        fx.ed.lock(Some("The agent is working.".into()));
        // what the author moved before the turn is not dropped by a Discard during it
        assert!(fx.ed.as_agent(|e| e.set_control("n", &json!(7))).is_some());
        assert!(fx.ed.discard().is_none(), "the author's Discard is refused during the turn");
        assert_eq!(fx.ed.option_value("n"), Some(json!(7)));
        let c = fx.ed.as_agent(|e| e.save());
        assert!(matches!(c, Commit::Written { entry: Some(_), rebuild: false }), "{c:?}");
        assert_eq!(disk(&fx), SRC.replace("\"n\": 12", "\"n\": 7"));
        // the author is still locked out afterwards
        assert_eq!(fx.ed.locked(), Some("The agent is working."));
        assert!(fx.ed.set_option("n", None, json!(3)).is_none());
    }

    #[test]
    fn a_file_written_by_someone_else_is_ahead_of_the_editor_until_it_is_read() {
        let mut fx = setup("ed-ahead");
        assert!(!fx.ed.disk_ahead());
        std::fs::write(&fx.path, SRC.replace("\"n\": 12", "\"n\": 13")).unwrap();
        assert!(fx.ed.disk_ahead(), "the watcher has not reported it yet");
        let h = crate::edit::hash(disk(&fx).as_bytes());
        let fxd = fx.ed.on_disk_changes(&[Change { path: fx.path.clone(), hash: Some(h) }]);
        assert!(fxd.rebuild);
        assert!(!fx.ed.disk_ahead());
        // a file that changed under pending edits waits for the author, so nothing is "on its way"
        fx.ed.set_option("f", None, json!(0.9));
        std::fs::write(&fx.path, SRC.replace("\"n\": 12", "\"n\": 14")).unwrap();
        let h = crate::edit::hash(disk(&fx).as_bytes());
        assert!(fx.ed.on_disk_changes(&[Change { path: fx.path.clone(), hash: Some(h) }]).conflict);
        assert!(!fx.ed.disk_ahead());
        fx.ed.close();
        assert!(!fx.ed.disk_ahead());
    }

    #[test]
    fn reverting_a_write_back_restores_the_file_and_the_model() {
        let mut fx = setup("ed-revert");
        fx.ed.set_option("f", None, json!(0.9));
        let Commit::Written { entry: Some(n), .. } = fx.ed.save() else { panic!() };
        assert_eq!(fx.ed.history().status(n), Some(Status::Revertable));
        // a revert over pending edits is refused: it would drop them
        fx.ed.set_option("n", None, json!(3));
        assert!(fx.ed.revert(n, false).is_err());
        assert_eq!(disk(&fx), SRC.replace("\"f\": 0.5", "\"f\": 0.9"));
        fx.ed.discard();
        let r = fx.ed.revert(n, false).unwrap();
        assert_eq!(r.restored.len(), 1);
        assert_eq!(disk(&fx), SRC);
        assert_eq!(fx.ed.model().unwrap().options.as_ref().map(|o| o.values.len()), Some(parse(SRC).unwrap().options.unwrap().values.len()));
        assert_eq!(fx.ed.buffer(), Some(SRC));
        assert_eq!(fx.ed.history().status(n), Some(Status::Reverted));
        // the revert was Studio's own write: the watcher drops it
        assert!(fx.ed.own_writes().consume(&fx.path, Some(crate::edit::hash(SRC.as_bytes()))));
    }

    /// `SRC` with a `canvas` field.
    fn with_canvas(canvas: &str) -> String {
        SRC.replace("        name: \"x\",\n", &format!("        name: \"x\",\n        canvas: {canvas},\n"))
    }

    #[test]
    fn a_dragged_fit_is_pending_until_save_which_writes_only_the_canvas_field() {
        let src = with_canvas("reach!(extent)");
        let mut fx = setup_src("ed-fit", &src);
        assert_eq!((fx.ed.file_fit(), fx.ed.fit(), fx.ed.fit_pending()), (Some([1.0, 1.0]), Some([1.0, 1.0]), false));
        fx.ed.set_fit([1.2, 1.0]).unwrap();
        assert_eq!(disk(&fx), src, "nothing is written while the box is dragged");
        assert_eq!((fx.ed.fit(), fx.ed.file_fit(), fx.ed.fit_pending(), fx.ed.dirty()), (Some([1.2, 1.0]), Some([1.0, 1.0]), true, true));
        // the clip fields keep working with the fit pending
        assert!(fx.ed.meta_rows().iter().any(|r| r.key == "duration"));
        let c = fx.ed.save();
        assert!(matches!(c, Commit::Written { rebuild: true, entry: Some(_) }), "{c:?}");
        assert_eq!(disk(&fx), src.replace("reach!(extent)", "reach!(extent, fit: [1.2, 1.0])"));
        assert_eq!((fx.ed.file_fit(), fx.ed.fit_pending(), fx.ed.dirty()), (Some([1.2, 1.0]), false, false));
        assert_eq!(fx.ed.history().entries().len(), 1);

        // back at the default fit the field is written short again
        fx.ed.set_fit([1.0, 1.0]).unwrap();
        assert!(fx.ed.fit_pending());
        fx.ed.save();
        assert_eq!(disk(&fx), src);
    }

    #[test]
    fn a_fit_goes_into_the_same_write_as_the_other_pending_edits() {
        let src = with_canvas("reach!(|o: &Opts| Extent::new(1.0, 2.0, 3.0, 4.0), fit: [1.5, 0.5],)");
        let mut fx = setup_src("ed-fit-all", &src);
        fx.ed.set_fit([2.0, 0.85]).unwrap();
        fx.ed.set_meta("duration", &MetaInput::Number(1.5)).unwrap();
        fx.ed.set_option("f", None, json!(0.7));
        let c = fx.ed.save();
        assert!(matches!(c, Commit::Written { rebuild: true, entry: Some(_) }), "{c:?}");
        let want = src.replace("fit: [1.5, 0.5],)", "fit: [2.0, 0.85])").replace("duration: 2.0", "duration: 1.5").replace("\"f\": 0.5", "\"f\": 0.7");
        assert_eq!(disk(&fx), want, "the closure keeps its bytes");
        assert_eq!(fx.ed.history().entries().len(), 1, "one write, one entry");
    }

    #[test]
    fn setting_the_files_own_fit_is_no_edit_and_discard_restores_it() {
        let src = with_canvas("reach!(extent, fit: [1.2, 1.0])");
        let mut fx = setup_src("ed-fit-discard", &src);
        fx.ed.set_fit([1.2, 1.0]).unwrap();
        assert!(!fx.ed.fit_pending() && !fx.ed.dirty());
        // moving away and back leaves nothing pending
        fx.ed.set_fit([2.0, 1.0]).unwrap();
        assert_eq!(fx.ed.fit(), Some([2.0, 1.0]));
        fx.ed.set_fit([1.2, 1.0]).unwrap();
        assert!(!fx.ed.dirty());
        fx.ed.set_fit([3.0, 3.0]).unwrap();
        assert!(fx.ed.dirty());
        fx.ed.discard();
        assert_eq!((fx.ed.fit(), fx.ed.dirty()), (Some([1.2, 1.0]), false));
        assert_eq!(disk(&fx), src);
        assert_eq!(fx.ed.save(), Commit::Nothing);
    }

    #[test]
    fn an_effect_whose_canvas_the_editor_cannot_rewrite_has_no_fit_to_edit() {
        // no canvas field at all, a fixed one, a fit that is not two literals
        for (i, src) in [SRC.to_string(), with_canvas("fixed!(size: [32.0, 24.0], origin: [16.0, 12.0])"), with_canvas("reach!(extent, fit: SOME_FIT)")].into_iter().enumerate() {
            let mut fx = setup_src(&format!("ed-nofit-{i}"), &src);
            assert_eq!(fx.ed.fit(), None, "case {i}");
            fx.ed.set_fit([2.0, 2.0]).unwrap();
            assert!(!fx.ed.dirty() && fx.ed.save() == Commit::Nothing, "case {i}");
            assert_eq!(disk(&fx), src);
        }
    }

    #[test]
    fn a_pending_fit_is_refused_next_to_source_edits_and_not_written_over_a_changed_file() {
        let src = with_canvas("reach!(extent)");
        let mut fx = setup_src("ed-fit-source", &src);
        fx.ed.set_fit([1.2, 1.0]).unwrap();
        fx.ed.set_buffer(&src.replace("0.35", "0.36"));
        assert_eq!(fx.ed.save(), Commit::Blocked(Blocked::MetaAndSource));
        assert_eq!(disk(&fx), src);
        fx.ed.discard();
        fx.ed.set_buffer(&src.replace("0.35", "0.36"));
        assert_eq!(fx.ed.set_fit([1.3, 1.0]), Err(Blocked::DirtyBuffer));

        // another writer changed the file: nothing is written and the fit stays pending (a conflict)
        let mut fx = setup_src("ed-fit-stale", &src);
        fx.ed.set_fit([1.2, 1.0]).unwrap();
        let theirs = src.replace("duration: 2.0", "duration: 3.0");
        std::fs::write(&fx.path, &theirs).unwrap();
        assert_eq!(fx.ed.save(), Commit::Stale);
        assert_eq!(disk(&fx), theirs);
        assert_eq!(fx.ed.fit(), Some([1.2, 1.0]));
    }

    #[test]
    fn a_pending_fit_survives_an_unrelated_change_on_disk_and_goes_when_the_canvas_changed_under_it() {
        let src = with_canvas("reach!(extent)");
        let mut fx = setup_src("ed-fit-disk", &src);
        fx.ed.set_fit([1.2, 1.0]).unwrap();
        let theirs = src.replace("duration: 2.0", "duration: 3.0");
        std::fs::write(&fx.path, &theirs).unwrap();
        fx.ed.on_disk_changes(&[Change { path: fx.path.clone(), hash: Some(crate::edit::hash(theirs.as_bytes())) }]);
        assert!(fx.ed.conflict());
        fx.ed.keep_mine().unwrap();
        assert_eq!(fx.ed.fit(), Some([1.2, 1.0]), "kept");
        fx.ed.save();
        assert_eq!(disk(&fx), theirs.replace("reach!(extent)", "reach!(extent, fit: [1.2, 1.0])"));

        let mut fx = setup_src("ed-fit-fixed", &src);
        fx.ed.set_fit([1.2, 1.0]).unwrap();
        let theirs = src.replace("reach!(extent)", "fixed!(size: [32.0, 24.0], origin: [16.0, 12.0])");
        std::fs::write(&fx.path, &theirs).unwrap();
        fx.ed.on_disk_changes(&[Change { path: fx.path.clone(), hash: Some(crate::edit::hash(theirs.as_bytes())) }]);
        fx.ed.keep_mine().unwrap();
        assert_eq!((fx.ed.fit(), fx.ed.dirty()), (None, false), "the field is no reach! any more: nothing to write");
        // another disk change drops it the same way a reload does
        let mut fx = setup_src("ed-fit-reload", &src);
        fx.ed.set_fit([1.2, 1.0]).unwrap();
        fx.ed.reload_from_disk().unwrap();
        assert!(!fx.ed.fit_pending());
    }
}

#[cfg(test)]
mod same_tests {
    use super::same;
    use serde_json::json;

    #[test]
    fn a_whole_number_is_the_same_as_the_float_of_it() {
        assert!(same(&json!(30), &json!(30.0)));
        assert!(same(&json!([1, "a"]), &json!([1.0, "a"])));
        assert!(!same(&json!(30), &json!(30.5)) && !same(&json!([1]), &json!([1, 2])) && !same(&json!("30"), &json!(30)));
    }
}
