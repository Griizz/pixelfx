//! `PIXELFX_STUDIO_SCRIPT=<file>`: a list of what a person would do in the editor panels, run by the app itself through
//! the same calls the widgets make. It exists to exercise a live window without OS-level input (which would land in
//! whatever window has the focus). One command per line; blank lines and `#` lines are skipped.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Open the effect by id and wait for its build.
    Open(String),
    /// Set an option for the preview (`option n 20`, `option tint "#ff0000"`).
    Option(String, Value),
    /// Move a control to a value, as its widget does (`control density 0.5`): fitted to what the control takes.
    Control(String, Value),
    /// Swap a palette control's ramp for a named one (`palette palette fire`; `default` is the file's own).
    Palette(String, String),
    /// Write every pending change into the file: Ctrl+S, the Save button.
    Save,
    /// Drop every pending change: the Discard button.
    Discard,
    /// "Reset" of a control (or option).
    Reset(String),
    /// "Reset all".
    ResetAll,
    /// Set a `Meta` number (`meta duration 1.5`).
    Meta(String, f64),
    /// Show or hide the fit box over the preview (`box on`, `box off`).
    Box(bool),
    /// Set the pending fit of the canvas, as dragging the box does (`fit 1.2 1.0`).
    Fit(f64, f64),
    /// Revert a history entry by number.
    Revert(u32),
    /// Revert the newest history entry.
    RevertLast,
    /// Replace the source buffer with the text of a file (pending until `save`).
    Source(String),
    /// Ask the agent to write a new effect, as the "New effect" dialog does (`new weapons/guns/smg loop ref fire/torch -- a
    /// muzzle flash`): the folder is every segment of the id but the last, `ref` takes an effect of the project or of the
    /// library, and the description after `--` is required. The script waits until the agent's turn ends.
    New { id: String, looping: bool, refs: Vec<String>, description: String },
    /// Make a folder in the effects tree (`folder weapons/guns`).
    Folder(String),
    /// Wait this many milliseconds.
    Sleep(u64),
    /// Start `omp` if needed and send the rest of the line to the agent as the author's message.
    Chat(String),
    /// Hold the script until the agent's turn ends, or this many seconds pass.
    ChatWait(u64),
    /// Press Stop.
    ChatAbort,
    /// Fold a category of the effects list (`fold fire`).
    Fold(String),
    /// Unfold it.
    Unfold(String),
    /// Print the editor's state to stderr.
    Status,
    Quit,
}

/// A script `new` waiting for its agent turn to end. The tick runs `sync_sessions` (which books a turn that ended: its
/// history entry and the index rerun) before the script, but a turn can end between the two: the wait is over only
/// when the turn was seen ended on two script steps in a row, so one `sync_sessions` has run since it ended.
pub struct NewWait {
    pub id: String,
    idle_seen: bool,
}

impl NewWait {
    pub fn new(id: &str) -> Self {
        NewWait { id: id.to_string(), idle_seen: false }
    }

    /// Whether the wait is over, given whether the turn is running now.
    pub fn over(&mut self, turn_active: bool) -> bool {
        if turn_active {
            self.idle_seen = false;
            return false;
        }
        std::mem::replace(&mut self.idle_seen, true)
    }
}

/// One line; `Ok(None)` for a blank or comment line.
pub fn parse(line: &str) -> Result<Option<Cmd>, String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let (word, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(w, r)| (w, r.trim()));
    let num = |s: &str| s.trim().parse::<f64>().map_err(|_| format!("`{s}` is not a number in `{line}`"));
    let two = || rest.split_once(char::is_whitespace).map(|(a, b)| (a.trim(), b.trim())).ok_or_else(|| format!("`{word}` needs two arguments: `{line}`"));
    let cmd = match word {
        "open" => Cmd::Open(rest.to_string()),
        "control" => {
            let (k, v) = two()?;
            Cmd::Control(k.to_string(), serde_json::from_str(v).map_err(|e| format!("`{v}` is not JSON ({e}) in `{line}`"))?)
        }
        "palette" => {
            let (k, n) = two()?;
            Cmd::Palette(k.to_string(), n.to_string())
        }
        "reset" => Cmd::Reset(rest.to_string()),
        "reset-all" => Cmd::ResetAll,
        "option" => {
            let (k, v) = two()?;
            Cmd::Option(k.to_string(), serde_json::from_str(v).map_err(|e| format!("`{v}` is not JSON ({e}) in `{line}`"))?)
        }
        "save" => Cmd::Save,
        "discard" => Cmd::Discard,
        "meta" => {
            let (k, v) = two()?;
            Cmd::Meta(k.to_string(), num(v)?)
        }
        "box" => match rest {
            "on" => Cmd::Box(true),
            "off" => Cmd::Box(false),
            _ => return Err(format!("`box` takes `on` or `off`: `{line}`")),
        },
        "fit" => {
            let (w, h) = two()?;
            Cmd::Fit(num(w)?, num(h)?)
        }
        "new" => {
            let spaced = format!(" {rest} ");
            let (head, description) = spaced.split_once(" -- ").ok_or_else(|| format!("`new` needs `-- <description>`: `{line}`"))?;
            let description = description.trim();
            if description.is_empty() {
                return Err(format!("`new` needs a description after `--`: `{line}`"));
            }
            let mut parts = head.split_whitespace();
            let id = parts.next().ok_or_else(|| format!("`new` needs `folder/name`: `{line}`"))?;
            let (mut looping, mut refs) = (false, Vec::new());
            while let Some(word) = parts.next() {
                match word {
                    "loop" => looping = true,
                    "ref" => refs.push(parts.next().ok_or_else(|| format!("`ref` needs an effect id: `{line}`"))?.to_string()),
                    other => return Err(format!("`new` takes `loop` and `ref <id>` after the id, not `{other}`: `{line}`")),
                }
            }
            Cmd::New { id: id.to_string(), looping, refs, description: description.to_string() }
        }
        "folder" if rest.is_empty() || rest.contains(char::is_whitespace) => return Err(format!("`folder` takes one path: `{line}`")),
        "folder" => Cmd::Folder(rest.to_string()),
        "revert" if rest == "last" => Cmd::RevertLast,
        "revert" => Cmd::Revert(rest.parse().map_err(|_| format!("`{rest}` is not an entry number in `{line}`"))?),
        "source" => Cmd::Source(rest.to_string()),
        "sleep" => Cmd::Sleep(rest.parse().map_err(|_| format!("`{rest}` is not milliseconds in `{line}`"))?),
        "chat" if rest.is_empty() => return Err(format!("`chat` needs a message: `{line}`")),
        "chat" => Cmd::Chat(rest.to_string()),
        "chat-wait" => Cmd::ChatWait(rest.parse().map_err(|_| format!("`{rest}` is not seconds in `{line}`"))?),
        "chat-abort" => Cmd::ChatAbort,
        "fold" | "unfold" if rest.is_empty() || rest.contains(char::is_whitespace) => return Err(format!("`{word}` takes one category: `{line}`")),
        "fold" => Cmd::Fold(rest.to_string()),
        "unfold" => Cmd::Unfold(rest.to_string()),
        "status" => Cmd::Status,
        "quit" => Cmd::Quit,
        other => return Err(format!("unknown command `{other}`")),
    };
    Ok(Some(cmd))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_new_waits_until_the_turn_has_ended_for_a_whole_step() {
        let mut w = NewWait::new("fire/torch");
        assert!(!w.over(true));
        assert!(!w.over(false), "the turn may have ended after the session was last synced");
        assert!(!w.over(true), "a turn that went on again resets the wait");
        assert!(!w.over(false));
        assert!(w.over(false));
    }

    use super::*;
    use serde_json::json;

    #[test]
    fn every_command_parses() {
        let p = |l: &str| parse(l).unwrap().unwrap();
        assert_eq!(p("open fire/torch"), Cmd::Open("fire/torch".into()));
        assert_eq!(p("control density 0.45"), Cmd::Control("density".into(), json!(0.45)));
        assert_eq!(p("  control  tint   \"#ff0000\" "), Cmd::Control("tint".into(), json!("#ff0000")));
        assert_eq!(p("palette ramp fire"), Cmd::Palette("ramp".into(), "fire".into()));
        assert_eq!((p("save"), p("discard"), p("reset-all"), p("reset n")), (Cmd::Save, Cmd::Discard, Cmd::ResetAll, Cmd::Reset("n".into())));
        assert_eq!(p("option tint \"#ff0000\""), Cmd::Option("tint".into(), json!("#ff0000")));
        assert_eq!(p("option n 20"), Cmd::Option("n".into(), json!(20)));
        assert_eq!(p("meta duration 1.5"), Cmd::Meta("duration".into(), 1.5));
        assert_eq!((p("box on"), p("box off"), p("fit 1.2 1.0"), p("fit  2   0.85")), (Cmd::Box(true), Cmd::Box(false), Cmd::Fit(1.2, 1.0), Cmd::Fit(2.0, 0.85)));
        assert_eq!((p("revert 2"), p("revert last")), (Cmd::Revert(2), Cmd::RevertLast));
        assert_eq!(
            p("new impacts/test-ping -- a ping"),
            Cmd::New { id: "impacts/test-ping".into(), looping: false, refs: vec![], description: "a ping".into() }
        );
        assert_eq!(
            p("new  weapons/guns/smg  loop ref fire/torch ref weapons/sword -- a muzzle -- flash"),
            Cmd::New { id: "weapons/guns/smg".into(), looping: true, refs: vec!["fire/torch".into(), "weapons/sword".into()], description: "a muzzle -- flash".into() }
        );
        assert_eq!(p("folder weapons/guns"), Cmd::Folder("weapons/guns".into()));
        assert_eq!(p("sleep 250"), Cmd::Sleep(250));
        assert_eq!((p("chat  Make it bluer, please. "), p("chat-wait 90"), p("chat-abort")), (Cmd::Chat("Make it bluer, please.".into()), Cmd::ChatWait(90), Cmd::ChatAbort));
        assert_eq!((p("fold fire"), p("unfold fire")), (Cmd::Fold("fire".into()), Cmd::Unfold("fire".into())));
        assert_eq!((p("status"), p("quit")), (Cmd::Status, Cmd::Quit));
        assert!(parse("defaults").unwrap_err().contains("unknown command") && parse("default n").unwrap_err().contains("unknown command"), "the auto-write defaults are gone: `save` writes");
    }

    #[test]
    fn blank_lines_and_comments_are_skipped_and_mistakes_are_named() {
        assert_eq!(parse("  "), Ok(None));
        assert_eq!(parse("# note"), Ok(None));
        assert!(parse("control n").unwrap_err().contains("two arguments"));
        assert!(parse("control n {").unwrap_err().contains("not JSON"));
        assert!(parse("option a {").unwrap_err().contains("not JSON"));
        assert!(parse("box").unwrap_err().contains("on` or `off"));
        assert!(parse("box maybe").unwrap_err().contains("on` or `off"));
        assert!(parse("fit 1.2").unwrap_err().contains("two arguments"));
        assert!(parse("fit wide 1").unwrap_err().contains("not a number"));
        assert!(parse("chat").unwrap_err().contains("needs a message"));
        assert!(parse("fold").unwrap_err().contains("one category") && parse("unfold a b").unwrap_err().contains("one category"));
        assert!(parse("chat-wait soon").unwrap_err().contains("not seconds"));
        assert!(parse("new").unwrap_err().contains("needs `-- <description>`"));
        assert!(parse("new a/b").unwrap_err().contains("needs `-- <description>`"));
        assert!(parse("new a/b --").unwrap_err().contains("needs a description"));
        assert!(parse("new -- d").unwrap_err().contains("needs `folder/name`"));
        assert!(parse("new a/b looping -- d").unwrap_err().contains("takes `loop` and `ref <id>`"));
        assert!(parse("new a/b ref -- d").unwrap_err().contains("`ref` needs an effect id"));
        assert!(parse("folder a b").unwrap_err().contains("one path"));
        assert!(parse("jump").unwrap_err().contains("unknown command"));
    }
}
