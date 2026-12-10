//! The Studio side of the runner: spawn it, send commands, read its frames, enforce the render deadline, and respawn
//! it after it was killed or crashed. The effect code only ever runs in the runner process.

use crate::protocol::{read_message, Command, Done, Message, PlaneFrame, Ready, RenderRequest, RunnerError};
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Longest stderr text kept for the log.
const LOG_LIMIT: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum SupEvent {
    Ready(Ready),
    Plane(PlaneFrame),
    Done(Done),
    /// The effect panicked (the runner survived) or a command failed.
    Error(RunnerError),
    /// The render did not finish within `render_timeout`: the runner was killed. The next command starts a fresh one.
    TimedOut { id: u32 },
    /// The runner exited by itself (stack overflow, abort, out of memory): the exit status as text.
    Exited { status: String },
}

enum Msg {
    Message(Message),
    /// The stream ended or broke.
    End(String),
}

struct Conn {
    child: Child,
    stdin: ChildStdin,
    gen: u64,
}

pub struct Supervisor {
    exe: PathBuf,
    render_timeout: Duration,
    conn: Option<Conn>,
    gen: u64,
    tx: Sender<(u64, Msg)>,
    rx: Receiver<(u64, Msg)>,
    /// Replayed into a fresh runner.
    opts: Option<Value>,
    pending: Option<(u32, Instant)>,
    log: Arc<Mutex<String>>,
    ready: Option<Ready>,
}

impl Supervisor {
    /// Spawn the runner at `exe`. `render_timeout` is the longest a render may take.
    pub fn spawn(exe: &Path, render_timeout: Duration) -> std::io::Result<Supervisor> {
        let (tx, rx) = mpsc::channel();
        let mut s = Supervisor { exe: exe.to_path_buf(), render_timeout, conn: None, gen: 0, tx, rx, opts: None, pending: None, log: Arc::default(), ready: None };
        s.start()?;
        Ok(s)
    }

    fn start(&mut self) -> std::io::Result<()> {
        self.gen += 1;
        let gen = self.gen;
        let mut child = std::process::Command::new(&self.exe).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let stdin = child.stdin.take().expect("piped");
        let mut stdout = BufReader::new(child.stdout.take().expect("piped"));
        let stderr = child.stderr.take().expect("piped");
        let tx = self.tx.clone();
        std::thread::spawn(move || loop {
            match read_message(&mut stdout) {
                Ok(Some(m)) => {
                    if tx.send((gen, Msg::Message(m))).is_err() {
                        return;
                    }
                }
                Ok(None) => return drop(tx.send((gen, Msg::End("closed its output".into())))),
                Err(e) => return drop(tx.send((gen, Msg::End(e.to_string())))),
            }
        });
        let log = self.log.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut l = log.lock().unwrap();
                if l.len() < LOG_LIMIT {
                    l.push_str(&line);
                    l.push('\n');
                }
            }
        });
        self.conn = Some(Conn { child, stdin, gen });
        self.ready = None;
        // a fresh runner starts from the options the old one was told
        if let Some(o) = self.opts.clone() {
            self.write(&Command::Opts(o))?;
        }
        Ok(())
    }

    fn write(&mut self, cmd: &Command) -> std::io::Result<()> {
        let conn = self.conn.as_mut().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "no runner"))?;
        let r = writeln!(conn.stdin, "{}", cmd.to_line()).and_then(|()| conn.stdin.flush());
        if r.is_err() {
            self.drop_conn();
        }
        r
    }

    /// Kill the current runner, if any; events it still had queued are dropped.
    pub fn kill(&mut self) {
        self.drop_conn();
        self.pending = None;
    }

    fn drop_conn(&mut self) {
        if let Some(mut c) = self.conn.take() {
            let _ = c.child.kill();
            let _ = c.child.wait();
        }
        // anything the old runner sent is stale
        self.gen += 1;
    }

    /// Send a command; a runner that was killed or exited is respawned first.
    pub fn send(&mut self, cmd: Command) -> std::io::Result<()> {
        if self.conn.is_none() {
            self.start()?;
        }
        match &cmd {
            Command::Opts(o) => self.opts = Some(o.clone()),
            Command::Render(r) => self.pending = Some((r.id, Instant::now() + self.render_timeout)),
            Command::Quit => {}
        }
        self.write(&cmd)
    }

    pub fn opts(&mut self, json: Value) -> std::io::Result<()> {
        self.send(Command::Opts(json))
    }
    pub fn render(&mut self, req: RenderRequest) -> std::io::Result<()> {
        self.send(Command::Render(req))
    }

    /// The runner's last `ready` (None until it says so, and after a respawn until it does again).
    pub fn ready(&self) -> Option<&Ready> {
        self.ready.as_ref()
    }

    /// stderr of the runners so far.
    pub fn log(&self) -> String {
        self.log.lock().unwrap().clone()
    }

    pub fn is_running(&self) -> bool {
        self.conn.is_some()
    }

    /// The next event, waiting at most `wait`. Also enforces the render deadline: a render still pending past it
    /// kills the runner and yields `TimedOut`.
    pub fn poll(&mut self, wait: Duration) -> Option<SupEvent> {
        let until = Instant::now() + wait;
        loop {
            let now = Instant::now();
            if let Some((id, deadline)) = self.pending {
                if now >= deadline {
                    self.kill();
                    return Some(SupEvent::TimedOut { id });
                }
            }
            let mut limit = until.saturating_duration_since(now);
            if let Some((_, deadline)) = self.pending {
                limit = limit.min(deadline.saturating_duration_since(now));
            }
            match self.rx.recv_timeout(limit) {
                Ok((gen, msg)) => {
                    if gen != self.gen {
                        continue;
                    }
                    match msg {
                        Msg::Message(Message::Plane(p)) => return Some(SupEvent::Plane(p)),
                        Msg::Message(Message::Event(e)) => {
                            use crate::protocol::Event;
                            return Some(match e {
                                Event::Ready(r) => {
                                    self.ready = Some(r.clone());
                                    SupEvent::Ready(r)
                                }
                                Event::Done(d) => {
                                    self.finished(d.id);
                                    SupEvent::Done(d)
                                }
                                Event::Error(e) => {
                                    if let Some(id) = e.id {
                                        self.finished(id);
                                    }
                                    SupEvent::Error(e)
                                }
                            });
                        }
                        Msg::End(why) => {
                            let Some(mut c) = self.conn.take().filter(|c| c.gen == gen) else { continue };
                            let status = c.child.wait().map_or_else(|e| e.to_string(), |s| s.to_string());
                            self.pending = None;
                            self.gen += 1;
                            let _ = why;
                            return Some(SupEvent::Exited { status });
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if Instant::now() >= until && self.pending.is_none_or(|(_, d)| Instant::now() < d) {
                        return None;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    fn finished(&mut self, id: u32) {
        if self.pending.is_some_and(|(p, _)| p == id) {
            self.pending = None;
        }
    }

    /// Wait for the runner's `ready`.
    pub fn wait_ready(&mut self, within: Duration) -> Result<Ready, String> {
        let until = Instant::now() + within;
        loop {
            match self.poll(until.saturating_duration_since(Instant::now())) {
                Some(SupEvent::Ready(r)) => return Ok(r),
                Some(SupEvent::Error(e)) => return Err(e.message),
                Some(SupEvent::Exited { status }) => return Err(format!("the runner exited: {status}")),
                Some(_) => {}
                None => return Err("the runner did not say ready".into()),
            }
        }
    }

    /// Send a render and collect everything up to its end.
    pub fn render_blocking(&mut self, req: RenderRequest) -> std::io::Result<Outcome> {
        let id = req.id;
        self.render(req)?;
        let mut planes = Vec::new();
        loop {
            match self.poll(Duration::from_secs(3600)) {
                Some(SupEvent::Plane(p)) if p.id == id => planes.push(p),
                Some(SupEvent::Done(d)) if d.id == id => return Ok(Outcome::Done { done: d, planes }),
                Some(SupEvent::Error(e)) if e.id == Some(id) => return Ok(Outcome::Panic(e)),
                Some(SupEvent::TimedOut { id: t }) if t == id => return Ok(Outcome::TimedOut),
                Some(SupEvent::Exited { status }) => return Ok(Outcome::Crashed(status)),
                _ => {}
            }
        }
    }
}

/// How a blocking render ended.
#[derive(Debug)]
pub enum Outcome {
    Done { done: Done, planes: Vec<PlaneFrame> },
    /// The effect panicked; the runner is alive.
    Panic(RunnerError),
    TimedOut,
    Crashed(String),
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        if let Some(mut c) = self.conn.take() {
            let _ = writeln!(c.stdin, "{}", Command::Quit.to_line());
            let _ = c.stdin.flush();
            drop(c.stdin);
            // a runner that is not done in a moment is stuck in an effect
            let until = Instant::now() + Duration::from_millis(500);
            while c.child.try_wait().ok().flatten().is_none() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            let _ = c.child.kill();
            let _ = c.child.wait();
        }
    }
}
