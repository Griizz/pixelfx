//! Moves: several effects played as one (port of `chain.js`). A cue says which effect, when, where and for
//! how long; a projectile is just an effect whose x is a function of time.

use super::act::{Hit, Key};
use super::fx::{create_fx, Effect, FxInstance, Opts, Sim};
use super::js::Json;
use super::painter::{Pass, Painter};
use super::rig::{Pose, PV};

/// A cue's x or y: a number, or a function of the move's time.
pub enum CueNum {
    N(f64),
    F(Box<dyn Fn(f64) -> f64 + Send>),
}
impl CueNum {
    fn at(&self, t: f64) -> f64 {
        match self {
            CueNum::N(v) => *v,
            CueNum::F(f) => f(t),
        }
    }
}

/// `{ fx, t, until, x, y, flip, ...options }`. Build with `Cue::new(&fx::EFFECT).t(..).x(..).opt("k", v)`.
pub struct Cue {
    pub fx: &'static Effect,
    pub t: Option<f64>,
    pub until: Option<f64>,
    pub x: Option<CueNum>,
    pub y: Option<CueNum>,
    pub flip: bool,
    /// the rest: that effect's own options, in order
    pub opts: Vec<(String, Json)>,
}
impl Cue {
    pub fn new(fx: &'static Effect) -> Cue {
        Cue { fx, t: None, until: None, x: None, y: None, flip: false, opts: Vec::new() }
    }
    pub fn t(mut self, t: f64) -> Cue {
        self.t = Some(t);
        self
    }
    pub fn until(mut self, t: f64) -> Cue {
        self.until = Some(t);
        self
    }
    pub fn x(mut self, x: f64) -> Cue {
        self.x = Some(CueNum::N(x));
        self
    }
    pub fn y(mut self, y: f64) -> Cue {
        self.y = Some(CueNum::N(y));
        self
    }
    /// x as a function of the move's time.
    pub fn x_fn(mut self, f: impl Fn(f64) -> f64 + Send + 'static) -> Cue {
        self.x = Some(CueNum::F(Box::new(f)));
        self
    }
    pub fn y_fn(mut self, f: impl Fn(f64) -> f64 + Send + 'static) -> Cue {
        self.y = Some(CueNum::F(Box::new(f)));
        self
    }
    pub fn flip(mut self, flip: bool) -> Cue {
        self.flip = flip;
        self
    }
    /// One of the effect's own options.
    pub fn opt(mut self, k: &str, v: impl Into<Json>) -> Cue {
        self.opts.push((k.to_string(), v.into()));
        self
    }
}

struct Live {
    fx: &'static Effect,
    t: f64,
    until: f64,
    x: CueNum,
    y: CueNum,
    flip: bool,
    opts: Opts,
    inst: Option<FxInstance>,
    over: bool,
}

struct Chain {
    list: Vec<Live>,
    t: f64,
}

impl Chain {
    fn each(&mut self, p: &mut Painter, pass: Pass) {
        let (tx, ty, sign) = (p.tx, p.ty, p.fx);
        let t = self.t;
        for c in self.list.iter_mut() {
            if c.over {
                continue;
            }
            let Some(inst) = c.inst.as_mut() else { continue };
            inst.options.set("x", tx + sign * c.x.at(t));
            inst.options.set("y", ty + c.y.at(t));
            inst.options.set("flip", (sign < 0.0) != c.flip);
            // each one places its own painter; ours is left as it was
            inst.draw(p.frame, Some(pass));
        }
    }
}

impl Sim for Chain {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        for c in self.list.iter_mut() {
            if c.over || t < c.t {
                continue;
            }
            match c.inst.as_mut() {
                None => c.inst = Some(create_fx(c.fx, &c.opts)),
                Some(i) => i.update(dt),
            }
            let inst = c.inst.as_ref().unwrap();
            if t >= c.until || (inst.done() && !c.fx.meta.loop_) {
                c.over = true;
            }
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.each(p, Pass::Front);
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.each(p, Pass::Back);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
}

/// `chain(cues)(o)`: the simulation for a list of cues. An effect writes
/// `fn create(o: &Opts) -> Box<dyn Sim> { chain(vec![...], o) }`.
pub fn chain(cues: Vec<Cue>, o: &Opts) -> Box<dyn Sim> {
    let seed0 = o.num_or("seed", 1.0);
    let list = cues
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let mut opts = Opts::new();
            for (k, v) in c.opts {
                opts.json.set(k, v);
            }
            opts.set("seed", seed0 + i as f64);
            Live {
                fx: c.fx,
                t: c.t.unwrap_or(0.0),
                until: c.until.unwrap_or(f64::INFINITY),
                x: c.x.unwrap_or(CueNum::N(0.0)),
                y: c.y.unwrap_or(CueNum::N(0.0)),
                flip: c.flip,
                opts,
                inst: None,
                over: false,
            }
        })
        .collect();
    Box::new(Chain { list, t: 0.0 })
}

/// Reuse an act's keys in a longer move: later by dt, moved along by dx, with `over` laid over each pose.
pub fn shift_keys(keys: &[Key], dt: f64, dx: f64, over: &Pose) -> Vec<Key> {
    keys.iter()
        .map(|k| {
            let x = k.pose.num_or("x", 0.0) + dx;
            let mut p = k.pose.merged(over);
            p.set("x", PV::Num(x));
            Key { t: k.t + dt, pose: p, how: k.how }
        })
        .collect()
}
/// The same for hits.
pub fn shift_hits(hits: &[Hit], dt: f64) -> Vec<Hit> {
    hits.iter().map(|h| Hit { t: h.t + dt, ..*h }).collect()
}
