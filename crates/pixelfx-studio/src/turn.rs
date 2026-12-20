//! What an agent turn does to the editors, without a window: while a turn of the open effect's session runs the editors
//! are locked (one writer at a time), and a snapshot of the effects tree is taken when it starts, so that what the
//! agent's own tools wrote can be reverted as one history entry. Each session has its own [`TurnTracker`]; the lock is
//! the open effect's alone.

use crate::editor::Editor;
use crate::history::{History, Pending, Scope};

/// The reason the editors give while the agent works (the read-only banner, the Source panel).
pub const LOCK_REASON: &str = "The agent is working: editing is paused until it is done.";

/// Locks the editors while the open effect's session has a turn running, and unlocks them when it has not. A lock of
/// another kind (an effect being created) is left alone.
pub fn sync_lock(editor: &mut Editor, running_here: bool) {
    match (running_here, editor.locked()) {
        (true, None) => editor.lock(Some(LOCK_REASON.to_string())),
        (false, Some(LOCK_REASON)) => editor.lock(None),
        _ => {}
    }
}

/// The turn that is running, and the history entry of the last one that changed files.
#[derive(Default)]
pub struct TurnTracker {
    active: Option<Option<Pending>>,
    last: Option<u32>,
}

impl TurnTracker {
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// The history entry of the last turn that changed files, until the next turn starts.
    pub fn last(&self) -> Option<u32> {
        self.last
    }

    /// A turn starts: the tree is snapshotted (the label is the author's message). A snapshot that cannot be taken
    /// leaves the turn without a revert, and says so in the error.
    pub fn begin(&mut self, history: &mut History, label: &str) -> Result<(), String> {
        if self.active.is_some() {
            return Ok(());
        }
        self.last = None;
        let snapshot = history.begin(label, &Scope::tree());
        match snapshot {
            Ok(p) => {
                self.active = Some(Some(p));
                Ok(())
            }
            Err(e) => {
                self.active = Some(None);
                Err(format!("The turn cannot be reverted: the history snapshot failed: {e}"))
            }
        }
    }

    /// The turn ended: the files it changed become a history entry. Returns its number.
    pub fn end(&mut self, history: &mut History) -> Option<u32> {
        let pending = self.active.take()?;
        let n = history.finish(pending?).ok().flatten();
        self.last = n;
        n
    }

    /// The entry was reverted (or the author no longer wants the button).
    pub fn forget(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Commit;
    use crate::history::Status;
    use crate::scan::{EffectEntry, FX_DIR};
    use crate::testutil::Tmp;
    use serde_json::json;

    const SRC: &str = "use pixelfx::core::*;\npub static EFFECT: Effect = Effect { meta: Meta { name: \"x\", options: r##\"{ \"n\": 12 }\"##, ..Meta::DEFAULT }, ..Effect::EMPTY };\n";

    fn setup(name: &str) -> (Tmp, Editor) {
        let tmp = Tmp::new(name);
        for (id, text) in [("fire/torch", SRC), ("ice/frost", SRC)] {
            tmp.put(&format!("{FX_DIR}/{id}.rs"), text);
        }
        tmp.put(&format!("{FX_DIR}/index.rs"), "// index\n");
        let mut ed = Editor::new(&crate::project::Project::pixelfx(tmp.path())).unwrap();
        ed.open(&EffectEntry { id: "fire/torch".into(), path: tmp.join(format!("{FX_DIR}/fire/torch.rs")), lib_paths: Vec::new(), draft: false }).unwrap();
        ed.built();
        (tmp, ed)
    }

    #[test]
    fn what_the_agent_wrote_in_a_turn_is_one_entry_that_reverts_whole() {
        let (tmp, mut ed) = setup("turn-basic");
        let mut t = TurnTracker::default();
        t.begin(ed.history_mut(), "Make it bluer").unwrap();
        assert!(t.is_active());
        sync_lock(&mut ed, true);
        assert_eq!(ed.locked(), Some(LOCK_REASON));
        assert!(ed.set_option("n", None, json!(3)).is_none(), "the author is locked out");
        // the agent's own edit tools write two files, one of them new
        tmp.put(&format!("{FX_DIR}/fire/torch.rs"), &SRC.replace("12", "13"));
        tmp.put(&format!("{FX_DIR}/fire/ember.rs"), SRC);
        let n = t.end(ed.history_mut()).expect("the turn changed files");
        sync_lock(&mut ed, false);
        assert_eq!((t.is_active(), t.last(), ed.locked()), (false, Some(n), None));
        let e = ed.history().entry(n).unwrap();
        assert_eq!((e.label.as_str(), e.changes.len()), ("Make it bluer", 2));
        assert_eq!(ed.history().status(n), Some(Status::Revertable));
        let r = ed.revert(n, false).unwrap();
        assert_eq!((r.restored.len(), r.removed.len()), (1, 1));
        assert_eq!(tmp.read(&format!("{FX_DIR}/fire/torch.rs")), SRC);
        assert!(!tmp.join(format!("{FX_DIR}/fire/ember.rs")).exists());
        t.forget();
        assert_eq!(t.last(), None);
    }

    #[test]
    fn the_lock_follows_the_turn_of_the_open_effect_and_leaves_another_lock_alone() {
        let (_tmp, mut ed) = setup("turn-lock");
        sync_lock(&mut ed, false);
        assert_eq!(ed.locked(), None);
        sync_lock(&mut ed, true);
        sync_lock(&mut ed, true);
        assert_eq!(ed.locked(), Some(LOCK_REASON));
        sync_lock(&mut ed, false);
        assert_eq!(ed.locked(), None);
        ed.lock(Some("An effect is being created.".into()));
        sync_lock(&mut ed, true);
        sync_lock(&mut ed, false);
        assert_eq!(ed.locked(), Some("An effect is being created."));
    }

    #[test]
    fn the_effect_whose_turn_runs_is_read_only_while_the_one_the_author_moved_to_is_editable_and_saveable() {
        let (tmp, mut ed) = setup("turn-two");
        let entry = |id: &str| EffectEntry { id: id.into(), path: tmp.join(format!("{FX_DIR}/{id}.rs")), lib_paths: Vec::new(), draft: false };
        // a turn runs in fire/torch (the open effect): read-only
        sync_lock(&mut ed, true);
        assert!(ed.set_option("n", None, json!(3)).is_none());
        // the author opens ice/frost: its session has no turn, so the lock goes
        ed.open(&entry("ice/frost")).unwrap();
        ed.built();
        sync_lock(&mut ed, false);
        assert!(ed.set_option("n", None, json!(3)).is_some(), "ice/frost is editable");
        assert!(matches!(ed.save(), Commit::Written { .. }), "and saveable");
        assert!(tmp.read(&format!("{FX_DIR}/ice/frost.rs")).contains("\"n\": 3"));
        // coming back to fire/torch, whose turn still runs: read-only again
        ed.open(&entry("fire/torch")).unwrap();
        ed.built();
        sync_lock(&mut ed, true);
        assert!(ed.set_option("n", None, json!(4)).is_none());
        assert_eq!(ed.locked(), Some(LOCK_REASON));
    }

    #[test]
    fn a_turn_that_changed_nothing_leaves_no_entry_and_no_revert() {
        let (_tmp, mut ed) = setup("turn-none");
        let mut t = TurnTracker::default();
        t.begin(ed.history_mut(), "Explain").unwrap();
        assert_eq!(t.end(ed.history_mut()), None);
        assert_eq!((t.last(), ed.history().entries().len()), (None, 0));
        assert_eq!(t.end(ed.history_mut()), None, "ending twice does nothing");
    }

    #[test]
    fn the_entry_is_by_number_over_the_whole_tree_so_switching_effects_mid_turn_is_safe() {
        let (tmp, mut ed) = setup("turn-switch");
        let mut t = TurnTracker::default();
        t.begin(ed.history_mut(), "Edit two effects").unwrap();
        tmp.put(&format!("{FX_DIR}/fire/torch.rs"), &SRC.replace("12", "14"));
        // the agent opens another effect (studio_open) and edits that one too
        ed.open(&EffectEntry { id: "ice/frost".into(), path: tmp.join(format!("{FX_DIR}/ice/frost.rs")), lib_paths: Vec::new(), draft: false }).unwrap();
        ed.built();
        tmp.put(&format!("{FX_DIR}/ice/frost.rs"), &SRC.replace("12", "15"));
        let n = t.end(ed.history_mut()).unwrap();
        assert_eq!(ed.history().entry(n).unwrap().changes.len(), 2);
        ed.revert(n, false).unwrap();
        assert_eq!(tmp.read(&format!("{FX_DIR}/fire/torch.rs")), SRC);
        assert_eq!(tmp.read(&format!("{FX_DIR}/ice/frost.rs")), SRC, "the effect that is open now was restored too");
    }

    #[test]
    fn editing_after_the_turn_makes_the_revert_ask_first() {
        let (tmp, mut ed) = setup("turn-edited");
        let mut t = TurnTracker::default();
        t.begin(ed.history_mut(), "x").unwrap();
        tmp.put(&format!("{FX_DIR}/fire/torch.rs"), &SRC.replace("12", "13"));
        let n = t.end(ed.history_mut()).unwrap();
        tmp.put(&format!("{FX_DIR}/fire/torch.rs"), &SRC.replace("12", "99"));
        assert!(matches!(ed.history().status(n), Some(Status::EditedSince(_))));
        assert!(ed.revert(n, false).is_err());
        assert!(ed.revert(n, true).is_ok());
    }

    #[test]
    fn a_turn_that_begins_twice_is_one_turn_and_a_new_turn_forgets_the_last_entry() {
        let (tmp, mut ed) = setup("turn-twice");
        let mut t = TurnTracker::default();
        t.begin(ed.history_mut(), "first").unwrap();
        t.begin(ed.history_mut(), "again").unwrap();
        tmp.put(&format!("{FX_DIR}/fire/torch.rs"), &SRC.replace("12", "13"));
        assert!(t.end(ed.history_mut()).is_some());
        assert!(t.last().is_some());
        t.begin(ed.history_mut(), "second").unwrap();
        assert_eq!(t.last(), None);
        t.end(ed.history_mut());
    }
}
