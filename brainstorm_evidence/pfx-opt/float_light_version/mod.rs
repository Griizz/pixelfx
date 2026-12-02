//! Pixel art effects drawn in code, on a core ported from pixelfx (https://github.com/patch-gg/pixelfx,
//! MIT License, Copyright (c) 2026 Patch): each frame an effect paints pixels into a color and a
//! light buffer, which are composited into a texture.

mod color;
mod explosion;
mod math;
mod painter;


use explosion::{Explosion, DURATION};
use painter::{Frame, Painter};

/// Which part of the effects is drawn: what lies on the ground under all of them, or the rest.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Layer {
    Back,
    Front,
}

/// A live explosion with its origin at (`x`, `y`) in a frame, as pixelfx's `createFx`.
pub struct Live {
    fx: Explosion,
    x: f64,
    y: f64,
    t: f64,
}

impl Live {
    pub fn new_at(fx: Explosion, x: f64, y: f64) -> Self {
        Self { fx, x, y, t: 0.0 }
    }

    /// Steps it at 120 Hz or finer whatever the frame rate, so it looks the same everywhere.
    fn update(&mut self, dt: f64) {
        self.t += dt;
        let n = (dt * 120.0 - 1e-9).ceil().max(1.0);
        for _ in 0..n as u32 {
            self.fx.update(dt / n);
        }
    }

    fn draw(&self, frame: &mut Frame, layer: Layer) {
        self.fx.draw(&mut Painter::new(frame, self.x, self.y), layer);
    }

    fn done(&self) -> bool {
        self.t >= DURATION
    }
}

/// Bench harness: what `BlastLayer` does, without Godot.
pub struct Scene {
    frame: Frame,
    live: Vec<Live>,
    pub bytes: Vec<u8>,
}

impl Scene {
    pub fn new(w: i32, h: i32) -> Self {
        Self { frame: Frame::new(w, h), live: Vec::new(), bytes: vec![0; (w * h * 4) as usize] }
    }
    pub fn spawn(&mut self, x: f64, y: f64, radius: f64, color: u32, seed: u32) {
        self.live.push(Live::new_at(Explosion::new(explosion::ramp(color), radius, seed), x, y));
    }
    pub fn live(&self) -> usize { self.live.len() }
    /// Returns (update, paint, composite) seconds.
    pub fn step(&mut self, dt: f64) -> (f64, f64, f64) {
        let t0 = std::time::Instant::now();
        for fx in &mut self.live { fx.update(dt); }
        self.live.retain(|fx| !fx.done());
        let t1 = std::time::Instant::now();
        self.frame.clear();
        for layer in [Layer::Back, Layer::Front] {
            for fx in &self.live { fx.draw(&mut self.frame, layer); }
        }
        let t2 = std::time::Instant::now();
        self.frame.composite(&mut self.bytes);
        let t3 = std::time::Instant::now();
        ((t1 - t0).as_secs_f64(), (t2 - t1).as_secs_f64(), (t3 - t2).as_secs_f64())
    }
}
pub fn prof() -> [f64; 7] { explosion::PROF.with(|c| c.replace([0.0; 7])) }
