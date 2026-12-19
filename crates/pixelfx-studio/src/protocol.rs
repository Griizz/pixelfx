//! The runner protocol, shared by Studio and the generated runner (`#[path]`-included there), so it uses only `std`
//! and `serde_json`.
//!
//! stdin of the runner: one JSON object per line (`Command`). stdout: frames, `u32` little-endian payload length,
//! `u8` kind, payload. Kind 0 is a JSON `Event`; kind 1 is one pixel plane: a 17 byte header (render id `u32`, frame
//! index `u32`, plane `u8`, width `u32`, height `u32`, all little-endian) and `width * height * 4` RGBA bytes.
//! stderr is free text.
#![allow(dead_code)]

use serde_json::{json, Value};
use std::io::{self, Read, Write};

pub const KIND_EVENT: u8 = 0;
pub const KIND_PLANE: u8 = 1;
const PLANE_HEADER: usize = 17;
/// A frame longer than this is a corrupt stream, not a plane (a 8192 x 8192 RGBA plane is 256 MB).
const MAX_FRAME: usize = 1 << 29;

/// What a plane holds: the composite over a backdrop, one layer of the effect, or how strongly a colour layer's pixels
/// emit light (`Emit*`, grey: white is the strongest; transparent where nothing emits).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Plane {
    Composite = 0,
    Back = 1,
    Base = 2,
    Front = 3,
    Light = 4,
    EmitBack = 5,
    EmitBase = 6,
    EmitFront = 7,
}

impl Plane {
    pub const ALL: [Plane; 8] = [Plane::Composite, Plane::Back, Plane::Base, Plane::Front, Plane::Light, Plane::EmitBack, Plane::EmitBase, Plane::EmitFront];
    pub fn name(self) -> &'static str {
        match self {
            Plane::Composite => "composite",
            Plane::Back => "back",
            Plane::Base => "base",
            Plane::Front => "front",
            Plane::Light => "light",
            Plane::EmitBack => "emit-back",
            Plane::EmitBase => "emit-base",
            Plane::EmitFront => "emit-front",
        }
    }
    /// The layer (`back`, `base`, `front`, `light`) a plane shows something of: `None` for the composite.
    pub fn layer_name(self) -> Option<&'static str> {
        match self {
            Plane::Composite => None,
            Plane::EmitBack => Some("back"),
            Plane::EmitBase => Some("base"),
            Plane::EmitFront => Some("front"),
            other => Some(other.name()),
        }
    }
    pub fn from_name(s: &str) -> Option<Plane> {
        Plane::ALL.into_iter().find(|p| p.name() == s)
    }
    pub fn from_id(i: u8) -> Option<Plane> {
        Plane::ALL.get(usize::from(i)).copied()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderRequest {
    pub id: u32,
    /// None: the effect's own `meta.fps`.
    pub fps: Option<f64>,
    pub seed: Option<f64>,
    /// A `scene::BACKDROPS` name or `none`, for the composite plane.
    pub bg: String,
    /// The frames to send and, for a draw-only effect, the order to paint them in. Empty: all, in order. A sim
    /// paints every frame in order whatever this says, and sends the listed ones.
    pub order: Vec<usize>,
    pub planes: Vec<Plane>,
    /// Pixels added around the canvas (`RenderOpts::margin`): what the effect draws outside its canvas lands there. The
    /// planes are `canvas + 2 * margin` large. 0: the canvas alone.
    pub margin: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// The user's option values, as `RenderOpts::options` (a JSON object; the effect's defaults fill the rest).
    Opts(Value),
    Render(RenderRequest),
    Quit,
}

impl Command {
    pub fn to_line(&self) -> String {
        let v = match self {
            Command::Opts(json) => json!({ "cmd": "opts", "json": json }),
            Command::Render(r) => {
                let mut o = json!({
                    "cmd": "render", "id": r.id, "bg": r.bg, "order": r.order,
                    "planes": r.planes.iter().map(|p| p.name()).collect::<Vec<_>>(),
                });
                if r.margin > 0 {
                    o["margin"] = json!(r.margin);
                }
                if let Some(f) = r.fps {
                    o["fps"] = json!(f);
                }
                if let Some(s) = r.seed {
                    o["seed"] = json!(s);
                }
                o
            }
            Command::Quit => json!({ "cmd": "quit" }),
        };
        v.to_string()
    }

    pub fn parse(line: &str) -> Result<Command, String> {
        let v: Value = serde_json::from_str(line).map_err(|e| format!("bad command: {e}"))?;
        let num = |k: &str| v.get(k).and_then(Value::as_f64);
        match v.get("cmd").and_then(Value::as_str) {
            Some("opts") => Ok(Command::Opts(v.get("json").cloned().filter(Value::is_object).ok_or("opts: `json` must be an object")?)),
            Some("render") => {
                let order = match v.get("order") {
                    None => Vec::new(),
                    Some(a) => a.as_array().ok_or("render: order must be an array")?.iter().map(|x| x.as_u64().map(|n| n as usize).ok_or("render: bad frame index")).collect::<Result<_, _>>()?,
                };
                let planes = match v.get("planes") {
                    None => vec![Plane::Composite],
                    Some(a) => a
                        .as_array()
                        .ok_or("render: planes must be an array")?
                        .iter()
                        .map(|x| x.as_str().and_then(Plane::from_name).ok_or("render: unknown plane"))
                        .collect::<Result<_, _>>()?,
                };
                Ok(Command::Render(RenderRequest {
                    id: v.get("id").and_then(Value::as_u64).ok_or("render: no id")? as u32,
                    fps: num("fps"),
                    seed: num("seed"),
                    bg: v.get("bg").and_then(Value::as_str).unwrap_or("none").to_string(),
                    order,
                    planes,
                    margin: v.get("margin").and_then(Value::as_u64).unwrap_or(0) as usize,
                }))
            }
            Some("quit") => Ok(Command::Quit),
            other => Err(format!("unknown command {other:?}")),
        }
    }
}

/// What the runner says about the effect when it starts, with default options and no tuning.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    pub name: String,
    pub size: [f64; 2],
    pub origin: [f64; 2],
    pub fps: f64,
    pub duration: f64,
    pub loop_: bool,
    pub frames: usize,
    pub sim: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Done {
    pub id: u32,
    pub ms: f64,
    /// The layers that held pixels in the frames this render painted, as `back`, `base`, `front`, `light`.
    pub layers: Vec<String>,
    /// Frames the effect has with these options (`Bake::frames`).
    pub frames: usize,
    /// A newer command arrived and the render stopped early.
    pub superseded: bool,
    /// The effect's reach for the options of this render, before its fit (`l`, `t`, `r`, `b`, from the origin): `None`
    /// for an effect with a fixed canvas.
    pub reach: Option<[f64; 4]>,
    /// The fit the effect is built with (`[width, height]`): `None` for a fixed canvas.
    pub fit: Option<[f64; 2]>,
    /// The effect's origin in the canvas of this render, margin not included.
    pub origin: [f64; 2],
    /// The box (`x`, `y`, `w`, `h`, in plane pixels, margin included) around everything the frames sent drew, over all
    /// layers: `None` when nothing showed.
    pub drawn: Option<[u32; 4]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunnerError {
    pub id: Option<u32>,
    pub message: String,
    /// `src/fx/fire/torch.rs:12:5` of a panic; its lines are the original file's.
    pub location: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Ready(Ready),
    Done(Done),
    Error(RunnerError),
}

impl Event {
    pub fn to_json(&self) -> Value {
        match self {
            Event::Ready(r) => json!({
                "event": "ready", "name": r.name, "size": r.size, "origin": r.origin, "fps": r.fps, "duration": r.duration,
                "loop": r.loop_, "frames": r.frames, "sim": r.sim,
            }),
            Event::Done(d) => json!({
                "event": "done", "id": d.id, "ms": d.ms, "layers": d.layers, "frames": d.frames, "superseded": d.superseded,
                "reach": d.reach, "fit": d.fit, "origin": d.origin, "drawn": d.drawn,
            }),
            Event::Error(e) => json!({ "event": "error", "id": e.id, "message": e.message, "location": e.location }),
        }
    }

    pub fn from_json(v: &Value) -> Result<Event, String> {
        let f = |k: &str| v.get(k).and_then(Value::as_f64).ok_or_else(|| format!("event: no {k}"));
        let pair = |k: &str| -> Result<[f64; 2], String> {
            let a = v.get(k).and_then(Value::as_array).ok_or_else(|| format!("event: no {k}"))?;
            Ok([a.first().and_then(Value::as_f64).unwrap_or(0.0), a.get(1).and_then(Value::as_f64).unwrap_or(0.0)])
        };
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        // an array of `N` numbers, or None when absent or null
        let nums = |k: &str, n: usize| -> Option<Vec<f64>> {
            let a = v.get(k)?.as_array()?;
            (a.len() == n).then(|| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
        };
        match v.get("event").and_then(Value::as_str) {
            Some("ready") => Ok(Event::Ready(Ready {
                name: s("name").unwrap_or_default(),
                size: pair("size")?,
                origin: pair("origin")?,
                fps: f("fps")?,
                duration: f("duration")?,
                loop_: v.get("loop").and_then(Value::as_bool).unwrap_or(false),
                frames: f("frames")? as usize,
                sim: v.get("sim").and_then(Value::as_bool).unwrap_or(false),
            })),
            Some("done") => Ok(Event::Done(Done {
                id: f("id")? as u32,
                ms: f("ms")?,
                layers: v.get("layers").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
                frames: f("frames")? as usize,
                superseded: v.get("superseded").and_then(Value::as_bool).unwrap_or(false),
                reach: nums("reach", 4).map(|a| [a[0], a[1], a[2], a[3]]),
                fit: nums("fit", 2).map(|a| [a[0], a[1]]),
                origin: nums("origin", 2).map_or([0.0; 2], |a| [a[0], a[1]]),
                drawn: nums("drawn", 4).map(|a| [a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32]),
            })),
            Some("error") => Ok(Event::Error(RunnerError { id: v.get("id").and_then(Value::as_u64).map(|n| n as u32), message: s("message").unwrap_or_default(), location: s("location") })),
            other => Err(format!("unknown event {other:?}")),
        }
    }
}

/// One pixel plane of one frame of one render.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaneFrame {
    pub id: u32,
    pub frame: u32,
    pub plane: Plane,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Event(Event),
    Plane(PlaneFrame),
}

fn write_header(w: &mut impl Write, len: usize, kind: u8) -> io::Result<()> {
    w.write_all(&(len as u32).to_le_bytes())?;
    w.write_all(&[kind])
}

pub fn write_event(w: &mut impl Write, e: &Event) -> io::Result<()> {
    let body = e.to_json().to_string();
    write_header(w, body.len(), KIND_EVENT)?;
    w.write_all(body.as_bytes())?;
    w.flush()
}

/// Writes the plane without copying its pixels.
pub fn write_plane(w: &mut impl Write, id: u32, frame: u32, plane: Plane, width: u32, height: u32, rgba: &[u8]) -> io::Result<()> {
    debug_assert_eq!(rgba.len(), width as usize * height as usize * 4);
    write_header(w, PLANE_HEADER + rgba.len(), KIND_PLANE)?;
    w.write_all(&id.to_le_bytes())?;
    w.write_all(&frame.to_le_bytes())?;
    w.write_all(&[plane as u8])?;
    w.write_all(&width.to_le_bytes())?;
    w.write_all(&height.to_le_bytes())?;
    w.write_all(rgba)?;
    w.flush()
}

fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// The next frame; None at a clean end of the stream. A stream that ends inside a frame is an error.
pub fn read_message(r: &mut impl Read) -> io::Result<Option<Message>> {
    let mut head = [0u8; 5];
    let mut got = 0;
    while got < head.len() {
        match r.read(&mut head[got..])? {
            0 if got == 0 => return Ok(None),
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            n => got += n,
        }
    }
    let len = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
    if len > MAX_FRAME {
        return Err(bad(format!("frame of {len} bytes")));
    }
    match head[4] {
        KIND_EVENT => {
            let mut payload = vec![0u8; len];
            r.read_exact(&mut payload)?;
            let v: Value = serde_json::from_slice(&payload).map_err(|e| bad(format!("bad event: {e}")))?;
            Event::from_json(&v).map(|e| Some(Message::Event(e))).map_err(bad)
        }
        KIND_PLANE => {
            if len < PLANE_HEADER {
                return Err(bad("short plane header"));
            }
            let mut hd = [0u8; PLANE_HEADER];
            r.read_exact(&mut hd)?;
            let u = |i: usize| u32::from_le_bytes([hd[i], hd[i + 1], hd[i + 2], hd[i + 3]]);
            let (w, h) = (u(9), u(13));
            let plane = Plane::from_id(hd[8]).ok_or_else(|| bad("unknown plane"))?;
            if len - PLANE_HEADER != w as usize * h as usize * 4 {
                return Err(bad("plane size does not match its pixels"));
            }
            let mut rgba = vec![0u8; len - PLANE_HEADER];
            r.read_exact(&mut rgba)?;
            Ok(Some(Message::Plane(PlaneFrame { id: u(0), frame: u(4), plane, w, h, rgba })))
        }
        k => Err(bad(format!("unknown frame kind {k}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_round_trip() {
        let cmds = [
            Command::Opts(json!({ "seed": 3, "palette": ["#fff"] })),
            Command::Render(RenderRequest { id: 9, fps: Some(24.0), seed: None, bg: "dark".into(), order: vec![3, 0, 1], planes: vec![Plane::Composite, Plane::Light], margin: 0 }),
            Command::Render(RenderRequest { id: 1, fps: None, seed: Some(5.0), bg: "none".into(), order: vec![], planes: vec![], margin: 0 }),
            Command::Render(RenderRequest { id: 2, fps: None, seed: None, bg: "none".into(), order: vec![], planes: vec![Plane::Base], margin: 40 }),
            Command::Quit,
        ];
        for c in cmds {
            assert_eq!(Command::parse(&c.to_line()).unwrap(), c);
        }
        // a request from before the margin existed has none
        let Command::Render(old) = Command::parse(r#"{"cmd":"render","id":4}"#).unwrap() else { panic!() };
        assert_eq!(old.margin, 0);
        assert!(!Command::Render(old).to_line().contains("margin"));
        assert!(Command::parse("{").is_err());
        assert!(Command::parse(r#"{"cmd":"nope"}"#).is_err());
        assert!(Command::parse(r#"{"cmd":"render","id":1,"planes":["sideways"]}"#).is_err());
    }

    #[test]
    fn frames_round_trip_and_truncation_is_an_error() {
        let ready = Event::Ready(Ready { name: "x".into(), size: [8.0, 4.0], origin: [1.0, 2.0], fps: 30.0, duration: 0.5, loop_: true, frames: 16, sim: false });
        let done = Event::Done(Done {
            id: 2,
            ms: 1.5,
            layers: vec!["base".into(), "front".into()],
            frames: 16,
            superseded: true,
            reach: Some([10.5, 4.0, -2.0, 30.0]),
            fit: Some([1.2, 1.0]),
            origin: [19.0, 12.0],
            drawn: Some([3, 4, 20, 9]),
        });
        // a fixed canvas has no reach, and an empty render drew nothing
        let fixed = Event::Done(Done { id: 3, origin: [16.0, 12.0], ..Done::default() });
        let err = Event::Error(RunnerError { id: None, message: "boom".into(), location: Some("src/fx/fire/torch.rs:3:1".into()) });
        let mut buf = Vec::new();
        write_event(&mut buf, &ready).unwrap();
        write_plane(&mut buf, 2, 5, Plane::Base, 2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        write_event(&mut buf, &done).unwrap();
        write_event(&mut buf, &fixed).unwrap();
        write_event(&mut buf, &err).unwrap();
        let mut r = &buf[..];
        assert_eq!(read_message(&mut r).unwrap(), Some(Message::Event(ready)));
        assert_eq!(read_message(&mut r).unwrap(), Some(Message::Plane(PlaneFrame { id: 2, frame: 5, plane: Plane::Base, w: 2, h: 1, rgba: vec![1, 2, 3, 4, 5, 6, 7, 8] })));
        assert_eq!(read_message(&mut r).unwrap(), Some(Message::Event(done)));
        assert_eq!(read_message(&mut r).unwrap(), Some(Message::Event(fixed)));
        assert_eq!(read_message(&mut r).unwrap(), Some(Message::Event(err)));
        assert_eq!(read_message(&mut r).unwrap(), None);
        let mut cut = &buf[..buf.len() - 3];
        let mut last = Ok(None);
        for _ in 0..5 {
            last = read_message(&mut cut);
        }
        assert!(last.is_err());
    }
}
