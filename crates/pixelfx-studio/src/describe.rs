//! One short sentence for each tool call of the agent ("Reading the torch effect's source."), written by a small model.
//!
//! The describer is a second `omp --mode rpc` process: no session, no tools, a one-line system prompt, the newest
//! Haiku model `omp` offers. It starts when the first tool call needs a sentence and stops with the chat. Requests wait
//! in a queue served by the describer's own thread, so a turn never waits for a sentence; the calls that queued up
//! while one was being written go out together as numbered lines. A sentence that does not arrive (no Haiku model, no
//! login, an `omp` that fails or answers too slowly) leaves the row with its placeholder, and one line goes to stderr.

use crate::chat::{message_text, role};
use crate::rpc::{Client, Event, Model, PromptStatus, RpcError, SpawnConfig};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How long one request may take, from sending the prompt to the answer.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// The arguments of a call go into the request as JSON cut to this many bytes; the result never does.
pub const MAX_ARGS_BYTES: usize = 1536;
/// A sentence is cut to this many characters.
pub const MAX_SENTENCE_CHARS: usize = 90;
/// Calls described in one request at most.
pub const MAX_BATCH: usize = 8;
/// A new describer session starts after this many requests, so the cost of a request stays flat.
pub const FRESH_EVERY: usize = 10;
/// Failures in a row after which the describer gives up.
const GIVE_UP: usize = 3;

pub const SYSTEM_PROMPT: &str = "You write one-line captions for the tool calls of a coding assistant. You have no tools and never act: you only reply with captions.";

/// A tool call to describe.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// Whose call it is (the effect of the chat); comes back with the sentence.
    pub scope: String,
    pub id: String,
    pub name: String,
    pub args: Value,
}

/// What the describer reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Described {
    /// The model it chose (`provider/id`).
    Model(String),
    Sentence { scope: String, id: String, text: String },
}

pub type Sink = Arc<dyn Fn(Described) + Send + Sync>;

/// How to start the describer's `omp`.
#[derive(Clone)]
pub struct Describe {
    pub config: SpawnConfig,
    pub timeout: Duration,
}

impl Describe {
    pub fn new(config: SpawnConfig) -> Self {
        Self { config, timeout: TIMEOUT }
    }

    /// `omp` as the describer needs it: nothing loaded that could act or cost tokens.
    pub fn omp(cwd: impl Into<std::path::PathBuf>) -> Self {
        let mut c = SpawnConfig::omp(cwd, None).arg("--no-session").arg("--no-tools").arg("--no-skills").arg("--no-rules").arg("--no-context-files").arg("--no-extensions").arg("--no-lsp").arg("--no-title").arg("--thinking").arg("off").arg("--system-prompt").arg(SYSTEM_PROMPT);
        c.request_timeout = Duration::from_secs(15);
        Self::new(c)
    }
}

// ---------------------------------------------------------------------------------------------------------
// The words

/// The newest Haiku among `models`: the highest version in the id (a date is not a version), then the Anthropic
/// provider, then the shorter id.
pub fn pick_model(models: &[Model]) -> Option<&Model> {
    fn version(id: &str) -> Vec<u32> {
        id.split(['-', '.', '_', ':']).filter_map(|t| t.parse::<u32>().ok()).filter(|n| *n < 1000).collect()
    }
    models.iter().filter(|m| m.id.to_ascii_lowercase().contains("haiku")).max_by_key(|m| (version(&m.id), m.provider == "anthropic", std::cmp::Reverse(m.id.len())))
}

/// The compact JSON of a call's arguments, cut at [`MAX_ARGS_BYTES`].
pub fn args_json(args: &Value) -> String {
    let mut s = if args.is_null() { String::new() } else { args.to_string() };
    if s.len() > MAX_ARGS_BYTES {
        let mut end = MAX_ARGS_BYTES;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
        s.push_str("...(cut)");
    }
    s
}

/// The prompt for `batch`: the rules, then a numbered line per call.
pub fn build_prompt(batch: &[Request]) -> String {
    let mut p = String::from("Write a caption for each tool call below, for a person watching the assistant work. A caption is one sentence of at most 10 words, in the present tense, in plain English words, without tool names, quotes or markdown. Reply with one line per call, numbered like the calls: \"1. Reading the torch effect's source.\" Nothing else.\n\n");
    for (n, r) in batch.iter().enumerate() {
        p.push_str(&format!("{}. {} {}\n", n + 1, r.name, args_json(&r.args)));
    }
    p
}

/// One short plain line out of a model's answer: its first non-empty line, without list marks, quotes or markdown,
/// cut at [`MAX_SENTENCE_CHARS`] at a word end.
pub fn sanitize(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let plain: String = line.chars().filter(|c| !matches!(c, '`' | '*' | '"' | '“' | '”' | '#')).collect();
    let plain = plain.trim_start_matches(['-', '•', '>', ' ']).split_whitespace().collect::<Vec<_>>().join(" ");
    let plain = plain.trim_matches('\'').trim().to_string();
    if plain.is_empty() {
        return None;
    }
    if plain.chars().count() <= MAX_SENTENCE_CHARS {
        return Some(plain);
    }
    let cut: String = plain.chars().take(MAX_SENTENCE_CHARS - 1).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > MAX_SENTENCE_CHARS / 2 => &cut[..i],
        _ => &cut,
    };
    Some(format!("{}…", cut.trim_end_matches(|c: char| c.is_ascii_punctuation() || c == ' ')))
}

/// The sentence of each of `n` numbered answer lines (`None` where it is missing). A single call may be answered
/// without its number.
pub fn parse_answer(text: &str, n: usize) -> Vec<Option<String>> {
    let mut out = vec![None; n];
    for line in text.lines() {
        let line = line.trim_start();
        let digits = line.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            continue;
        }
        let (num, rest) = line.split_at(digits);
        let Some(rest) = rest.strip_prefix(['.', ')', ':']).or_else(|| rest.strip_prefix(" -")) else { continue };
        if let Some(i) = num.parse::<usize>().ok().filter(|i| (1..=n).contains(i)) {
            if out[i - 1].is_none() {
                out[i - 1] = sanitize(rest);
            }
        }
    }
    if n == 1 && out[0].is_none() {
        out[0] = sanitize(text);
    }
    out
}

// ---------------------------------------------------------------------------------------------------------
// The process

enum Msg {
    Job(Request),
    Stop,
}

struct Inner {
    tx: Option<Sender<Msg>>,
    done: Option<Receiver<()>>,
    closed: bool,
}

/// The describer: [`request`](Self::request) a sentence, receive it through the sink.
pub struct Describer {
    cfg: Describe,
    sink: Sink,
    stop: Arc<AtomicBool>,
    inner: Mutex<Inner>,
}

impl Describer {
    pub fn new(cfg: Describe, sink: Sink) -> Self {
        Self { cfg, sink, stop: Arc::new(AtomicBool::new(false)), inner: Mutex::new(Inner { tx: None, done: None, closed: false }) }
    }

    /// Queues a call (starting the process on the first). Never waits.
    pub fn request(&self, r: Request) {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if g.closed {
            return;
        }
        if g.tx.is_none() {
            let (tx, rx) = mpsc::channel();
            let (done_tx, done_rx) = mpsc::channel();
            let (cfg, sink, stop) = (self.cfg.clone(), Arc::clone(&self.sink), Arc::clone(&self.stop));
            let spawned = thread::Builder::new().name("omp-describe".into()).spawn(move || {
                work(&cfg, &sink, &rx, &stop);
                let _ = done_tx.send(());
            });
            if let Err(e) = spawned {
                eprintln!("pixelfx-studio: describer: could not start its thread: {e}");
                g.closed = true;
                return;
            }
            (g.tx, g.done) = (Some(tx), Some(done_rx));
        }
        if let Some(tx) = &g.tx {
            let _ = tx.send(Msg::Job(r));
        }
    }

    /// Stops it: a request in flight is given up, and its `omp` gets up to `grace` to end.
    pub fn close(&self, grace: Duration) {
        let done = {
            let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            g.closed = true;
            self.stop.store(true, Ordering::SeqCst);
            if let Some(tx) = g.tx.take() {
                let _ = tx.send(Msg::Stop);
            }
            g.done.take()
        };
        if let Some(done) = done {
            let _ = done.recv_timeout(grace);
        }
    }
}

impl Drop for Describer {
    fn drop(&mut self) {
        self.close(Duration::from_secs(1));
    }
}

/// Why a request did not get its sentences.
enum Trouble {
    /// It will not work this session: say so once and stop trying.
    Disabled(String),
    /// This request failed.
    Failed(String),
}

struct Conn {
    client: Client,
    events: Receiver<Event>,
    model: Model,
    prompts: usize,
}

impl Conn {
    fn open(cfg: &Describe, sink: &Sink) -> Result<Conn, Trouble> {
        let (client, events) = Client::spawn(cfg.config.clone()).map_err(|e| match e {
            RpcError::ExitedBeforeReady { .. } => Trouble::Disabled(format!("omp cannot start without a login: {e}")),
            e if e.is_missing_binary() => Trouble::Disabled("omp is not installed".into()),
            e => Trouble::Failed(e.to_string()),
        })?;
        let fail = |client: &Client, t: Trouble| {
            client.close(Duration::from_secs(1));
            t
        };
        let models = client.get_available_models().map_err(|e| fail(&client, Trouble::Failed(e.to_string())))?;
        let Some(model) = pick_model(&models).cloned() else { return Err(fail(&client, Trouble::Disabled("omp offers no Haiku model".into()))) };
        let conn = Conn { client, events, model, prompts: 0 };
        conn.select().map_err(|e| fail(&conn.client, Trouble::Failed(e)))?;
        sink(Described::Model(format!("{}/{}", conn.model.provider, conn.model.id)));
        Ok(conn)
    }

    /// The model, with the lowest thinking level (a model without one is taken as it is).
    fn select(&self) -> Result<(), String> {
        let (p, id) = (&self.model.provider, &self.model.id);
        self.client.set_model(p, id, Some("off")).or_else(|_| self.client.set_model(p, id, None)).map(drop).map_err(|e| e.to_string())
    }

    /// Asks for the sentences of `batch` and waits for the answer.
    fn describe(&mut self, batch: &[Request], timeout: Duration, stop: &AtomicBool) -> Result<Vec<Option<String>>, String> {
        if self.prompts >= FRESH_EVERY {
            self.client.new_session().map_err(|e| e.to_string())?;
            self.select()?;
            self.prompts = 0;
        }
        self.prompts += 1;
        let ack = self.client.prompt(&build_prompt(batch), &[], None).map_err(|e| e.to_string())?;
        if ack.completed_locally() {
            return Err("omp answered without calling the model".into());
        }
        let deadline = Instant::now() + timeout;
        let mut answer = String::new();
        loop {
            if stop.load(Ordering::SeqCst) {
                return Err("stopped".into());
            }
            let left = deadline.checked_duration_since(Instant::now()).ok_or_else(|| format!("no answer within {} s", timeout.as_secs_f32()))?;
            match self.events.recv_timeout(left.min(Duration::from_millis(100))) {
                Ok(Event::MessageEnd(m)) if role(&m) == Some("assistant") => answer = message_text(&m.message),
                Ok(Event::PromptResult(r)) if r.status == PromptStatus::Completed => break,
                Ok(Event::PromptResult(r)) => return Err(r.error.map_or_else(|| "the model call failed".into(), |e| e.message)),
                Ok(Event::Closed) | Err(RecvTimeoutError::Disconnected) => return Err("omp ended".into()),
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            }
        }
        Ok(parse_answer(&answer, batch.len()))
    }

    fn close(self) {
        self.client.close(Duration::from_secs(1));
    }
}

/// The calls waiting after `first`, up to [`MAX_BATCH`] in all. A `Stop` ends the batch and is reported.
fn take_batch(first: Request, rx: &Receiver<Msg>) -> (Vec<Request>, bool) {
    let mut batch = vec![first];
    while batch.len() < MAX_BATCH {
        match rx.try_recv() {
            Ok(Msg::Job(r)) => batch.push(r),
            Ok(Msg::Stop) => return (batch, true),
            Err(_) => break,
        }
    }
    (batch, false)
}

fn work(cfg: &Describe, sink: &Sink, rx: &Receiver<Msg>, stop: &AtomicBool) {
    let mut conn: Option<Conn> = None;
    let mut failures = 0;
    let mut disabled = false;
    let mut last_logged = String::new();
    let mut log = |why: &str| {
        // the same trouble twice in a row is one line
        if last_logged != why {
            eprintln!("pixelfx-studio: describer: {why}");
            last_logged = why.to_string();
        }
    };
    while let Ok(Msg::Job(first)) = rx.recv() {
        if disabled || stop.load(Ordering::SeqCst) {
            continue;
        }
        // the process starts after the first call is in hand, so the calls that follow it join its request
        if conn.is_none() {
            match Conn::open(cfg, sink) {
                Ok(c) => conn = Some(c),
                Err(Trouble::Disabled(why)) => {
                    log(&format!("{why}; the tool rows keep their placeholders"));
                    disabled = true;
                    continue;
                }
                Err(Trouble::Failed(why)) => {
                    failures += 1;
                    log(&why);
                    disabled = failures >= GIVE_UP;
                    continue;
                }
            }
        }
        let (batch, stopped) = take_batch(first, rx);
        let c = conn.as_mut().expect("opened above");
        match c.describe(&batch, cfg.timeout, stop) {
            Ok(sentences) => {
                failures = 0;
                for (r, text) in batch.iter().zip(sentences) {
                    if let Some(text) = text.filter(|_| !stop.load(Ordering::SeqCst)) {
                        sink(Described::Sentence { scope: r.scope.clone(), id: r.id.clone(), text });
                    }
                }
            }
            Err(why) => {
                failures += 1;
                log(&why);
                disabled = failures >= GIVE_UP;
                // a process that did not answer is started again for the next request
                if let Some(c) = conn.take() {
                    c.close();
                }
            }
        }
        if stopped {
            break;
        }
    }
    if let Some(c) = conn {
        c.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(provider: &str, id: &str) -> Model {
        Model { provider: provider.into(), id: id.into(), ..Model::default() }
    }

    fn req(n: usize) -> Request {
        Request { scope: "fire/torch".into(), id: format!("t{n}"), name: "read".into(), args: json!({"path": format!("f{n}")}) }
    }

    #[test]
    fn the_newest_haiku_is_chosen_by_version_not_by_date_or_order() {
        let models = [model("anthropic", "claude-3-5-haiku-20241022"), model("anthropic", "claude-sonnet-4-5"), model("anthropic", "claude-haiku-4-5-20251001"), model("anthropic", "claude-haiku-4-5"), model("anthropic", "claude-3-haiku-20240307")];
        assert_eq!(pick_model(&models).map(|m| m.id.as_str()), Some("claude-haiku-4-5"), "version 4.5 over 3.5 and 3, the plain id over the dated one");
        let reversed: Vec<Model> = models.iter().rev().cloned().collect();
        assert_eq!(pick_model(&reversed).map(|m| m.id.as_str()), Some("claude-haiku-4-5"));
        assert_eq!(pick_model(&[model("anthropic", "claude-3-5-haiku-20241022"), model("anthropic", "claude-3-haiku-20240307")]).map(|m| m.id.as_str()), Some("claude-3-5-haiku-20241022"));
        assert!(pick_model(&[model("anthropic", "claude-sonnet-4-5"), model("openai", "gpt-5")]).is_none());
        assert_eq!(pick_model(&[model("openrouter", "anthropic/claude-haiku-4-5"), model("anthropic", "claude-haiku-4-5")]).map(|m| m.provider.as_str()), Some("anthropic"), "the same version: the Anthropic provider");
    }

    #[test]
    fn arguments_over_the_cap_are_cut_in_the_request_and_the_result_is_not_part_of_it() {
        let big = "x".repeat(10_000);
        let batch = [Request { scope: "fire/torch".into(), id: "t1".into(), name: "write".into(), args: json!({"path": "a.rs", "content": big}) }];
        let prompt = build_prompt(&batch);
        assert!(prompt.len() < MAX_ARGS_BYTES + 800, "the request stays small: {} bytes", prompt.len());
        assert!(prompt.contains("write {\"content\":\"xxx") && prompt.ends_with("...(cut)\n") && !prompt.contains(&"x".repeat(MAX_ARGS_BYTES)));
        let multibyte = args_json(&json!({"t": "é".repeat(2000)}));
        assert!(multibyte.len() <= MAX_ARGS_BYTES + 8, "a cut inside a multi-byte character backs up");
        assert_eq!(args_json(&json!({"a": 1})), "{\"a\":1}");
        assert_eq!(args_json(&Value::Null), "");
    }

    #[test]
    fn several_calls_are_numbered_lines_and_the_answer_is_read_back_by_number() {
        let prompt = build_prompt(&[req(1), req(2)]);
        assert!(prompt.contains("\n1. read {\"path\":\"f1\"}\n2. read {\"path\":\"f2\"}\n"), "{prompt}");
        let answer = "1. Reading the first file.\n3) Writing a file.\nsome chatter\n2: Looking at the second one.";
        assert_eq!(parse_answer(answer, 3), [Some("Reading the first file.".into()), Some("Looking at the second one.".into()), Some("Writing a file.".into())]);
        assert_eq!(parse_answer("1. Only one of two.", 2), [Some("Only one of two.".into()), None]);
        assert_eq!(parse_answer("Reading the file.", 1), [Some("Reading the file.".into())], "one call may be answered without its number");
        assert_eq!(parse_answer("Reading the file.", 2), [None, None]);
    }

    #[test]
    fn an_answer_becomes_one_short_plain_line() {
        assert_eq!(sanitize("\n\n  **\"Setting puffs to 12.\"**  \nand a second line"), Some("Setting puffs to 12.".into()));
        assert_eq!(sanitize("- `Reading` the   torch\tsource."), Some("Reading the torch source.".into()));
        assert_eq!(sanitize(" \n \n"), None);
        assert_eq!(sanitize("\"\""), None);
        let long = sanitize(&"Reading the torch effect's source file and thinking about it for a very long time indeed. ".repeat(3)).unwrap();
        assert!(long.chars().count() <= MAX_SENTENCE_CHARS && long.ends_with('…') && !long.contains("\n") && !long.contains("  "), "{long}");
        assert!(!long.trim_end_matches('…').ends_with(' '));
    }

    #[test]
    fn calls_that_queued_up_go_out_together_up_to_the_cap_and_a_stop_ends_the_batch() {
        let (tx, rx) = mpsc::channel();
        for n in 2..=12 {
            tx.send(Msg::Job(req(n))).unwrap();
        }
        let (batch, stopped) = take_batch(req(1), &rx);
        assert_eq!((batch.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), stopped), (vec!["t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8"], false));
        let (tx, rx) = mpsc::channel();
        tx.send(Msg::Job(req(2))).unwrap();
        tx.send(Msg::Stop).unwrap();
        tx.send(Msg::Job(req(3))).unwrap();
        let (batch, stopped) = take_batch(req(1), &rx);
        assert_eq!((batch.len(), stopped), (2, true));
    }
}
