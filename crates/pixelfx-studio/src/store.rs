//! What Studio keeps of the chats between runs, without a window: a small index (effect id -> session) in a per-user
//! data directory, and the transcript of a session read back from the file `omp` stores it in.
//!
//! `omp` owns the conversation: with `--session-dir <dir> --session-id <uuid>` it creates the session file there, or
//! continues the file that has this id, with the saved model and the whole context. Studio keeps only what `omp` does
//! not know: which session belongs to which effect, when it was used, how its last turn ended and whether the author
//! has seen that, and the sentences the describer wrote for the tool rows.
//!
//! The data lives under `$PIXELFX_STUDIO_DATA`, else `$XDG_DATA_HOME/pixelfx-studio`, else
//! `~/.local/share/pixelfx-studio`, in a directory per repository root, so a `cargo clean` keeps the chats and two
//! checkouts do not mix. Sessions not used for [`RETENTION_DAYS`] days are deleted when Studio starts.

use crate::chat::{split_prompt, Item, ToolItem, ToolStatus, TurnEnd};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A session that was not used for this many days is deleted when Studio starts.
pub const RETENTION_DAYS: u64 = 30;
const RETENTION_SECS: u64 = RETENTION_DAYS * 24 * 3600;
/// The describer's sentences kept per session (the newest).
const MAX_SENTENCES: usize = 400;
const INDEX_VERSION: u32 = 1;

/// Seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Where Studio keeps its per-user data.
pub fn data_base() -> PathBuf {
    std::env::var_os("PIXELFX_STUDIO_DATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(|d| PathBuf::from(d).join("pixelfx-studio")))
        .or_else(|| std::env::var_os("HOME").filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(".local/share/pixelfx-studio")))
        .unwrap_or_else(|| std::env::temp_dir().join("pixelfx-studio-data"))
}

/// Where the chats of the repository at `repo` are kept.
pub fn data_dir(repo: &Path) -> PathBuf {
    data_base().join(repo_key(repo))
}

/// A directory name for a repository root: its own name and a hash of its full path.
pub fn repo_key(repo: &Path) -> String {
    let full = repo.canonicalize().unwrap_or_else(|_| repo.to_path_buf());
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in full.to_string_lossy().bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let name: String = full.file_name().map_or_else(|| "repo".to_string(), |n| n.to_string_lossy().into_owned()).chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    format!("{name}-{h:016x}")
}

/// A new random session id (a version 4 UUID, lowercase, as `omp --session-id` takes it).
pub fn new_session_id() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut b = [0u8; 16];
    for (i, chunk) in b.chunks_mut(8).enumerate() {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64));
        h.write_u32(std::process::id());
        h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        h.write_usize(i);
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: Vec<String> = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", hex[0..4].concat(), hex[4..6].concat(), hex[6..8].concat(), hex[8..10].concat(), hex[10..16].concat())
}

/// What Studio knows of one effect's current session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// The id `omp` stores the session under.
    pub session: String,
    /// Seconds since the epoch of the last prompt or reply.
    pub last_used: u64,
    pub model: Option<String>,
    /// How the last turn ended; `None` before the first turn ended.
    pub last_end: Option<TurnEnd>,
    /// A turn ended while the author was not looking at the effect, and they have not opened it since.
    pub unseen: bool,
    /// A turn was under way when this was written: if it still says so at the next start, Studio was killed.
    pub running: bool,
    /// The describer's sentence for tool calls, by call id, oldest first.
    pub sentences: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct Index {
    version: u32,
    sessions: BTreeMap<String, Record>,
}

/// The index and the session files.
pub struct Store {
    dir: PathBuf,
    sessions: BTreeMap<String, Record>,
    dirty: bool,
    /// What Studio says about the index when it started (a file that could not be read).
    pub notice: Option<String>,
}

impl Store {
    /// Loads the index of `dir` and deletes what has not been used for [`RETENTION_DAYS`] days as of `now`. A missing
    /// index is an empty one; an index that cannot be read is kept as `index.json.broken` and starts empty.
    pub fn open(dir: &Path, now: u64) -> Store {
        let mut s = Store { dir: dir.to_path_buf(), sessions: BTreeMap::new(), dirty: false, notice: None };
        match std::fs::read(s.index_path()) {
            Ok(bytes) => match serde_json::from_slice::<Index>(&bytes) {
                Ok(i) if i.version == INDEX_VERSION => s.sessions = i.sessions,
                Ok(i) => s.set_aside(&format!("it is version {}, not {INDEX_VERSION}", i.version)),
                Err(e) => s.set_aside(&e.to_string()),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => s.notice = Some(format!("The chat index {} could not be read: {e}", s.index_path().display())),
        }
        s.sweep(now);
        s
    }

    fn set_aside(&mut self, why: &str) {
        let broken = self.dir.join("index.json.broken");
        let moved = std::fs::rename(self.index_path(), &broken).is_ok();
        self.notice = Some(format!("The chat index could not be read ({why}); {} Chats start empty.", if moved { format!("it was kept as {}.", broken.display()) } else { "it could not be set aside either.".to_string() }));
    }

    pub fn index_path(&self) -> PathBuf {
        self.dir.join("index.json")
    }

    /// The directory `omp` keeps the session files in.
    pub fn session_dir(&self) -> PathBuf {
        self.dir.join("sessions")
    }

    pub fn get(&self, effect: &str) -> Option<&Record> {
        self.sessions.get(effect)
    }

    pub fn effects(&self) -> impl Iterator<Item = (&String, &Record)> {
        self.sessions.iter()
    }

    /// The effect's record, made (with a new session id) when it has none.
    pub fn ensure(&mut self, effect: &str, now: u64) -> &mut Record {
        self.dirty = true;
        self.sessions.entry(effect.to_string()).or_insert_with(|| Record { session: new_session_id(), last_used: now, model: None, last_end: None, unseen: false, running: false, sentences: Vec::new() })
    }

    /// The effect has no current session any more (its file stays until retention).
    pub fn remove(&mut self, effect: &str) {
        self.dirty |= self.sessions.remove(effect).is_some();
    }

    /// Changes a record (and marks the index to be saved). `None` when the effect has none.
    pub fn edit<R>(&mut self, effect: &str, f: impl FnOnce(&mut Record) -> R) -> Option<R> {
        let r = self.sessions.get_mut(effect).map(f);
        self.dirty |= r.is_some();
        r
    }

    /// Keeps the describer's sentence for a call of the effect's session.
    pub fn note_sentence(&mut self, effect: &str, id: &str, text: &str) {
        self.edit(effect, |r| {
            if r.sentences.iter().any(|(i, _)| i == id) {
                return;
            }
            r.sentences.push((id.to_string(), text.to_string()));
            if r.sentences.len() > MAX_SENTENCES {
                r.sentences.remove(0);
            }
        });
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Writes the index when it changed: all of it or nothing, so a reader (or the next start) never sees half.
    pub fn save(&mut self) -> std::io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        crate::layout_file::save(&self.index_path(), &Index { version: INDEX_VERSION, sessions: self.sessions.clone() })?;
        self.dirty = false;
        Ok(())
    }

    /// The file `omp` stores session `id` in, when it exists.
    pub fn session_file(&self, id: &str) -> Option<PathBuf> {
        let suffix = format!("_{id}.jsonl");
        std::fs::read_dir(self.session_dir()).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(&suffix)))
    }

    /// Deletes the sessions last used more than the retention ago (their index entries and files), and the files in the
    /// session directory that are older than that and belong to no entry (the sessions an effect left behind).
    pub fn sweep(&mut self, now: u64) {
        let old: Vec<String> = self.sessions.iter().filter(|(_, r)| now.saturating_sub(r.last_used) > RETENTION_SECS).map(|(e, _)| e.clone()).collect();
        for effect in old {
            if let Some(r) = self.sessions.remove(&effect) {
                self.delete_files(&r.session);
                self.dirty = true;
            }
        }
        let live: Vec<&str> = self.sessions.values().map(|r| r.session.as_str()).collect();
        let Ok(rd) = std::fs::read_dir(self.session_dir()) else { return };
        for e in rd.flatten() {
            let path = e.path();
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if live.iter().any(|id| name.contains(id)) {
                continue;
            }
            let age = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| now.saturating_sub(d.as_secs()));
            if age.is_some_and(|a| a > RETENTION_SECS) {
                let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            }
        }
    }

    fn delete_files(&self, id: &str) {
        let Ok(rd) = std::fs::read_dir(self.session_dir()) else { return };
        for e in rd.flatten() {
            let path = e.path();
            if path.file_name().is_some_and(|n| n.to_string_lossy().contains(id)) {
                let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// The transcript

/// Why a stored session cannot be shown or continued.
#[derive(Clone, Debug, PartialEq)]
pub enum Unreadable {
    /// There is no session file under the id (it was deleted, or omp never wrote it).
    Missing,
    /// The file is not the omp session it should be.
    Corrupt(String),
}

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unreadable::Missing => f.write_str("The stored conversation of this effect is gone: its file was not found."),
            Unreadable::Corrupt(why) => write!(f, "The stored conversation of this effect cannot be read: {why}."),
        }
    }
}

/// The text of a message's content: a plain string, or the text blocks of a list.
fn content_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(blocks)) => blocks.iter().filter(|b| b.get("type").and_then(Value::as_str) == Some("text")).filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n\n"),
        _ => String::new(),
    }
}

/// The transcript in the file `text` (an omp session file, lines of JSON): the user's messages, the agent's replies and
/// its tool calls with their results. `session` is the id the header must carry. Lines that do not parse are skipped (a
/// kill can cut the last one); a file without its header is [`Unreadable::Corrupt`]. `interrupted`: the turn the file
/// ends with never finished.
pub fn transcript(text: &str, session: &str, sentences: &[(String, String)], interrupted: bool) -> Result<Vec<Item>, Unreadable> {
    let mut header = false;
    let mut items: Vec<Item> = Vec::new();
    let mut by_call: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(entry) = serde_json::from_str::<Value>(line) else { continue };
        match entry.get("type").and_then(Value::as_str) {
            Some("session") => {
                if entry.get("id").and_then(Value::as_str).is_some_and(|id| id != session) {
                    return Err(Unreadable::Corrupt("the file belongs to another session".into()));
                }
                header = true;
            }
            Some("message") => {
                let Some(m) = entry.get("message") else { continue };
                match m.get("role").and_then(Value::as_str) {
                    Some("user") if m.get("attribution").and_then(Value::as_str).is_none_or(|a| a == "user") => {
                        let (context, text, frame) = split_prompt(&content_text(m.get("content")));
                        items.push(Item::User { text, context, frame });
                    }
                    Some("assistant") => {
                        let text = content_text(m.get("content"));
                        if !text.trim().is_empty() {
                            items.push(Item::Assistant { id: entry.get("id").and_then(Value::as_str).unwrap_or("").to_string(), text, done: true });
                        }
                        for b in m.get("content").and_then(Value::as_array).into_iter().flatten().filter(|b| b.get("type").and_then(Value::as_str) == Some("toolCall")) {
                            let (Some(id), Some(name)) = (b.get("id").and_then(Value::as_str), b.get("name").and_then(Value::as_str)) else { continue };
                            let mut t = ToolItem::started(id, name, b.get("arguments").cloned().unwrap_or(Value::Null));
                            t.description = sentences.iter().find(|(i, _)| i == id).map(|(_, s)| s.clone());
                            by_call.insert(id.to_string(), items.len());
                            items.push(Item::Tool(t));
                        }
                        match m.get("stopReason").and_then(Value::as_str) {
                            Some("error") => items.push(Item::Error(m.get("errorMessage").and_then(Value::as_str).unwrap_or("The agent failed.").trim().to_string())),
                            Some("aborted") => items.push(Item::Notice("Stopped.".into())),
                            _ => {}
                        }
                    }
                    Some("toolResult") => {
                        let Some(&i) = m.get("toolCallId").and_then(Value::as_str).and_then(|id| by_call.get(id)) else { continue };
                        if let Item::Tool(t) = &mut items[i] {
                            t.status = if m.get("isError").and_then(Value::as_bool) == Some(true) { ToolStatus::Error } else { ToolStatus::Done };
                            t.result = Some(crate::chat::result_text(Some(m))).filter(|r| !r.is_empty());
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if !header {
        return Err(Unreadable::Corrupt("it is not an omp session file".into()));
    }
    for item in &mut items {
        if let Item::Tool(t) = item {
            if t.status == ToolStatus::Running {
                t.status = ToolStatus::Error;
                t.result = Some("Interrupted.".into());
            }
        }
    }
    if interrupted {
        items.push(Item::Notice("The last turn was interrupted: Studio was closed or stopped while the agent worked. What is shown is what was saved; the conversation goes on from there.".into()));
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Tmp;
    use serde_json::json;

    const DAY: u64 = 24 * 3600;

    fn rec(session: &str, last_used: u64) -> Record {
        Record { session: session.into(), last_used, model: Some("anthropic/claude-x".into()), last_end: Some(TurnEnd::Completed), unseen: false, running: false, sentences: vec![] }
    }

    #[test]
    fn a_new_session_id_is_a_lowercase_v4_uuid_and_never_repeats() {
        let ids: Vec<String> = (0..50).map(|_| new_session_id()).collect();
        for id in &ids {
            let p: Vec<&str> = id.split('-').collect();
            assert_eq!(p.iter().map(|s| s.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12], "{id}");
            assert!(id.chars().all(|c| c == '-' || c.is_ascii_digit() || ('a'..='f').contains(&c)), "{id}");
            assert!(p[2].starts_with('4') && matches!(p[3].chars().next(), Some('8' | '9' | 'a' | 'b')), "{id}");
        }
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len());
    }

    #[test]
    fn two_checkouts_keep_their_chats_apart_and_the_directory_is_not_under_target() {
        let (a, b) = (repo_key(Path::new("/work/pixelfx")), repo_key(Path::new("/other/pixelfx")));
        assert_ne!(a, b);
        assert!(a.starts_with("pixelfx-") && !a.contains('/'));
        assert_eq!(a, repo_key(Path::new("/work/pixelfx")));
        assert!(!data_dir(Path::new("/work/pixelfx")).to_string_lossy().contains("target"));
    }

    #[test]
    fn the_index_loads_back_and_a_torn_write_leaves_the_old_one_valid() {
        let tmp = Tmp::new("store-index");
        let mut s = Store::open(tmp.path(), 1000);
        s.ensure("fire/torch", 1000).running = true;
        let id = s.get("fire/torch").unwrap().session.clone();
        s.note_sentence("fire/torch", "call-1", "Reading the file");
        s.save().unwrap();
        // a write that died halfway leaves its temporary file, never the index
        std::fs::write(tmp.join("index.json.tmp"), "{\"version\":1,\"sessions\":{\"fire/torch\":{\"sess").unwrap();
        let again = Store::open(tmp.path(), 1000);
        assert!(again.notice.is_none());
        let r = again.get("fire/torch").unwrap();
        assert_eq!((r.session.as_str(), r.running, r.sentences.clone()), (id.as_str(), true, vec![("call-1".to_string(), "Reading the file".to_string())]));
        // and the next save goes through
        let mut s = again;
        s.edit("fire/torch", |r| r.running = false);
        s.save().unwrap();
        assert!(!Store::open(tmp.path(), 1000).get("fire/torch").unwrap().running);
    }

    #[test]
    fn an_index_that_cannot_be_read_is_set_aside_not_deleted() {
        let tmp = Tmp::new("store-broken");
        tmp.put("index.json", "{ not json");
        let s = Store::open(tmp.path(), 1000);
        assert!(s.get("a/b").is_none());
        assert!(s.notice.as_deref().is_some_and(|n| n.contains("index.json.broken")), "{:?}", s.notice);
        assert_eq!(tmp.read("index.json.broken"), "{ not json");
        assert!(!tmp.join("index.json").exists());
    }

    #[test]
    fn retention_deletes_only_sessions_unused_for_the_limit_with_their_files() {
        let tmp = Tmp::new("store-retention");
        let now = 100 * DAY;
        let mut s = Store::open(tmp.path(), now);
        *s.ensure("old/one", now) = rec("11111111-1111-4111-8111-111111111111", now - 31 * DAY);
        *s.ensure("edge/one", now) = rec("22222222-2222-4222-8222-222222222222", now - 30 * DAY);
        *s.ensure("new/one", now) = rec("33333333-3333-4333-8333-333333333333", now - DAY);
        s.save().unwrap();
        for id in ["11111111-1111-4111-8111-111111111111", "22222222-2222-4222-8222-222222222222", "33333333-3333-4333-8333-333333333333"] {
            tmp.put(&format!("sessions/2026-01-01T00-00-00-000Z_{id}.jsonl"), "{}\n");
            tmp.put(&format!("sessions/2026-01-01T00-00-00-000Z_{id}/artifact.log"), "x");
        }
        let s = Store::open(tmp.path(), now);
        assert!(s.get("old/one").is_none() && s.get("edge/one").is_some() && s.get("new/one").is_some());
        assert!(s.session_file("11111111-1111-4111-8111-111111111111").is_none());
        assert!(!tmp.join("sessions/2026-01-01T00-00-00-000Z_11111111-1111-4111-8111-111111111111").exists());
        assert!(s.session_file("22222222-2222-4222-8222-222222222222").is_some() && s.session_file("33333333-3333-4333-8333-333333333333").is_some());
        // the deletion is in the saved index too
        let mut s = s;
        s.save().unwrap();
        assert!(Store::open(tmp.path(), now).get("old/one").is_none());
    }

    #[test]
    fn a_session_file_an_effect_left_behind_goes_when_it_is_old_and_stays_when_it_is_recent() {
        let tmp = Tmp::new("store-orphans");
        let mut s = Store::open(tmp.path(), now());
        s.ensure("a/b", now());
        let orphan = tmp.put("sessions/x_44444444-4444-4444-8444-444444444444.jsonl", "{}\n");
        // new files are recent: a sweep a day later keeps it, one 31 days later removes it
        s.sweep(now() + DAY);
        assert!(orphan.exists());
        s.sweep(now() + 31 * DAY);
        assert!(!orphan.exists());
    }

    #[test]
    fn removing_a_session_leaves_its_file_and_the_other_effects_alone() {
        let tmp = Tmp::new("store-remove");
        let mut s = Store::open(tmp.path(), 1000);
        let first = s.ensure("a/b", 1000).session.clone();
        s.ensure("c/d", 1000);
        let file = tmp.put(&format!("sessions/x_{first}.jsonl"), "{}\n");
        s.remove("a/b");
        assert!(s.get("a/b").is_none() && s.get("c/d").is_some() && file.exists());
        assert_ne!(s.ensure("a/b", 2000).session, first, "a new session has a new id");
    }

    // ---- the transcript

    fn header(id: &str) -> String {
        json!({"type":"session","version":3,"id":id,"timestamp":"2026-12-13T17:24:04.696Z","cwd":"/tmp"}).to_string()
    }
    fn message(id: &str, m: Value) -> String {
        json!({"type":"message","id":id,"parentId":null,"message":m}).to_string()
    }
    fn user(text: &str) -> String {
        message("u", json!({"role":"user","content":[{"type":"text","text":text}],"attribution":"user"}))
    }

    #[test]
    fn the_stored_messages_become_the_transcript_with_the_context_line_and_the_frame_split_off() {
        let file = [
            json!({"type":"title","v":1,"title":""}).to_string(),
            header("s1"),
            json!({"type":"custom_message","customType":"eager-task-prelude","content":"<system-reminder>hidden</system-reminder>"}).to_string(),
            message("c", json!({"role":"custom","customType":"eager-task-prelude","content":"hidden"})),
            user("Studio context: effect fire/torch (a.rs); frame 3 of 8. A picture of frame 3 is attached.\n\nMake it bluer"),
            message("a1", json!({"role":"assistant","content":[{"type":"text","text":"On it."},{"type":"toolCall","id":"t1","name":"read","arguments":{"path":"a.rs","i":"Reading a.rs"}}],"stopReason":"toolUse"})),
            message("r1", json!({"role":"toolResult","toolCallId":"t1","toolName":"read","content":[{"type":"text","text":"fn main() {}"}],"isError":false})),
            message("a2", json!({"role":"assistant","content":[{"type":"text","text":"Done."}],"stopReason":"stop"})),
        ]
        .join("\n");
        let items = transcript(&file, "s1", &[("t1".into(), "Looked at a.rs".into())], false).unwrap();
        assert_eq!(items.len(), 4, "{items:?}");
        assert_eq!(items[0], Item::User { text: "Make it bluer".into(), context: Some("Studio context: effect fire/torch (a.rs); frame 3 of 8.".into()), frame: Some(3) });
        assert!(matches!(&items[1], Item::Assistant { text, done: true, .. } if text == "On it."));
        let Item::Tool(t) = &items[2] else { panic!("{items:?}") };
        assert_eq!((t.name.as_str(), t.status, t.result.as_deref(), t.headline().as_str(), t.args["path"].as_str()), ("read", ToolStatus::Done, Some("fn main() {}"), "Looked at a.rs", Some("a.rs")));
        assert!(matches!(&items[3], Item::Assistant { text, .. } if text == "Done."), "{items:?}");
    }

    #[test]
    fn a_tool_call_without_a_result_and_a_turn_that_never_ended_are_marked_interrupted() {
        let file = [header("s1"), user("go"), message("a1", json!({"role":"assistant","content":[{"type":"toolCall","id":"t1","name":"bash","arguments":{"command":"ls"}}],"stopReason":"toolUse"}))].join("\n");
        let items = transcript(&file, "s1", &[], true).unwrap();
        let Item::Tool(t) = &items[1] else { panic!("{items:?}") };
        assert_eq!((t.status, t.result.as_deref()), (ToolStatus::Error, Some("Interrupted.")));
        assert!(matches!(items.last(), Some(Item::Notice(n)) if n.contains("interrupted")));
        assert!(!transcript(&file, "s1", &[], false).unwrap().iter().any(|i| matches!(i, Item::Notice(_))));
    }

    #[test]
    fn a_failed_or_stopped_reply_shows_what_the_live_chat_showed() {
        let file = [
            header("s1"),
            user("a"),
            message("a1", json!({"role":"assistant","content":[],"stopReason":"error","errorMessage":"rate limited"})),
            user("b"),
            message("a2", json!({"role":"assistant","content":[{"type":"text","text":"half"}],"stopReason":"aborted"})),
        ]
        .join("\n");
        let items = transcript(&file, "s1", &[], false).unwrap();
        assert!(items.contains(&Item::Error("rate limited".into())) && items.contains(&Item::Notice("Stopped.".into())), "{items:?}");
    }

    #[test]
    fn a_cut_last_line_is_skipped_and_a_file_that_is_not_the_session_is_refused() {
        let torn = [header("s1"), user("hello"), "{\"type\":\"message\",\"message\":{\"role\":\"assi".to_string()].join("\n");
        assert_eq!(transcript(&torn, "s1", &[], false).unwrap().len(), 1);
        assert!(matches!(transcript("garbage\nmore garbage", "s1", &[], false), Err(Unreadable::Corrupt(_))));
        assert!(matches!(transcript("", "s1", &[], false), Err(Unreadable::Corrupt(_))));
        assert!(matches!(transcript(&header("other"), "s1", &[], false), Err(Unreadable::Corrupt(_))));
        assert!(Unreadable::Missing.to_string().contains("gone"));
    }

    #[test]
    fn only_the_authors_own_messages_are_shown_as_theirs() {
        let file = [header("s1"), message("x", json!({"role":"user","content":[{"type":"text","text":"<system-reminder>x</system-reminder>"}],"attribution":"agent"})), user("mine")].join("\n");
        let items = transcript(&file, "s1", &[], false).unwrap();
        assert_eq!(items, vec![Item::User { text: "mine".into(), context: None, frame: None }]);
    }

    #[test]
    fn the_sentences_kept_are_the_newest_and_a_call_is_noted_once() {
        let tmp = Tmp::new("store-sentences");
        let mut s = Store::open(tmp.path(), 1);
        s.ensure("a/b", 1);
        for i in 0..MAX_SENTENCES + 5 {
            s.note_sentence("a/b", &format!("t{i}"), "x");
        }
        s.note_sentence("a/b", "t10", "again");
        let r = s.get("a/b").unwrap();
        assert_eq!(r.sentences.len(), MAX_SENTENCES);
        assert_eq!(r.sentences[0].0, "t5");
        assert!(r.sentences.iter().all(|(_, t)| t == "x"));
        s.note_sentence("nobody", "t1", "x");
        assert!(s.get("nobody").is_none());
    }
}
