//! Explosions baked to sprite sheets on demand: the first blast of a radius and colour starts a
//! bake on a worker thread, and until it is done blasts are painted live. A bake is three sheets,
//! drawn in three passes over all blasts so that they overlap as live ones do: ground (scorch and
//! smoke), front (fire, sparks, ring, flash), and light, which is added on top.

use std::collections::{HashMap, HashSet};
use std::sync::{mpsc, Arc};

use super::explosion::{ramp, Explosion, DURATION};
use super::painter::{Frame, Strip};
use super::{Layer, Live};

/// Frames per second the sheets are baked at.
pub const FPS: f64 = 30.0;
/// Different-looking bakes per radius and colour; a blast plays one of them.
pub const SEEDS: u8 = 4;

/// One trimmed frame: its top-left corner from the blast's center, its size, and RGBA bytes.
pub struct Cel {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub rgba: Vec<u8>,
}

/// In frame order; `None` for a frame that draws nothing.
pub type Sheet = Vec<Option<Cel>>;

pub struct Baked {
    pub ground: Sheet,
    pub front: Sheet,
    /// Opaque where there is light; to be drawn with additive blending.
    pub light: Sheet,
    pub bytes: usize,
    /// How long the bake took.
    pub ms: f64,
}

/// Radius in whole effect px, colour, and which of the `SEEDS`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub radius: u16,
    pub color: u32,
    pub seed: u8,
}

fn trim(px: &[u32], side: i32, half: i32, lit: impl Fn(u32) -> Option<u32>) -> Option<Cel> {
    let (mut x0, mut y0, mut x1, mut y1) = (side, side, -1, -1);
    for (i, &p) in px.iter().enumerate() {
        if lit(p).is_some() {
            let (x, y) = (i as i32 % side, i as i32 / side);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    if x1 < x0 {
        return None;
    }
    let mut rgba = Vec::with_capacity(((x1 - x0 + 1) * (y1 - y0 + 1) * 4) as usize);
    for y in y0..=y1 {
        for &p in &px[(y * side + x0) as usize..=(y * side + x1) as usize] {
            rgba.extend_from_slice(&lit(p).unwrap_or(0).to_le_bytes());
        }
    }
    Some(Cel { x: x0 - half, y: y0 - half, w: x1 - x0 + 1, h: y1 - y0 + 1, rgba })
}

pub fn bake(key: Key) -> Baked {
    let t0 = std::time::Instant::now();
    let radius = key.radius as f64;
    let half = (3.0 * radius).ceil() as i32 + 8;
    let side = 2 * half;
    let mut live = Live::new_at(Explosion::new(ramp(key.color), radius, key.seed as u32 + 1), half as f64, half as f64);
    let mut frame = Frame::new(side, side);
    let frames = (DURATION * FPS) as usize;
    let (mut ground, mut front, mut light) = (Vec::new(), Vec::new(), Vec::new());
    let paint = |frame: &mut Frame, live: &Live, layer| {
        let mut strips = frame.strips(1);
        live.draw(&mut strips[0], layer);
        let drawn: Vec<_> = strips.iter().map(Strip::drawn).collect();
        frame.done(drawn);
    };
    let color = |c: u32| (c != 0).then_some(c);
    for i in 0..frames {
        if i > 0 {
            live.update(1.0 / FPS);
        }
        frame.clear();
        paint(&mut frame, &live, Layer::Back);
        ground.push(trim(&frame.color, side, half, color));
        frame.color.fill(0);
        paint(&mut frame, &live, Layer::Front);
        front.push(trim(&frame.color, side, half, color));
        light.push(trim(&frame.light, side, half, |l| (l & 0xff_ffff != 0).then_some(l | 0xff00_0000)));
    }
    let size = |s: &Sheet| s.iter().flatten().map(|c| c.rgba.len()).sum::<usize>();
    let bytes = size(&ground) + size(&front) + size(&light);
    Baked { ground, front, light, bytes, ms: t0.elapsed().as_secs_f64() * 1e3 }
}

/// Sheets by key; asks for missing ones on worker threads.
pub struct Cache {
    ready: HashMap<Key, Arc<Baked>>,
    pending: HashSet<Key>,
    tx: mpsc::Sender<(Key, Baked)>,
    rx: mpsc::Receiver<(Key, Baked)>,
    pub bytes: usize,
}

impl Cache {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { ready: HashMap::new(), pending: HashSet::new(), tx, rx, bytes: 0 }
    }

    pub fn len(&self) -> usize {
        self.ready.len()
    }

    /// Takes in the bakes finished since the last call; once a frame.
    pub fn poll(&mut self) {
        for (key, baked) in self.rx.try_iter() {
            self.bytes += baked.bytes;
            self.pending.remove(&key);
            self.ready.insert(key, Arc::new(baked));
        }
    }

    /// The sheets for `key`, or `None` while they are being baked: paint the blast live then.
    pub fn get(&mut self, key: Key) -> Option<Arc<Baked>> {
        if let Some(b) = self.ready.get(&key) {
            return Some(b.clone());
        }
        if self.pending.insert(key) {
            let tx = self.tx.clone();
            rayon::spawn(move || {
                let _ = tx.send((key, bake(key)));
            });
        }
        None
    }
}
