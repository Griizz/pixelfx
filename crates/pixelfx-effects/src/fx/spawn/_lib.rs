//! Shared by the spawn and death effects (port of `spawn/_lib.js`): the actor's own body as a list of pixels
//! to break up, burn, freeze or copy, and the cells just outside it for outlines.

#![allow(dead_code)]

use pixelfx::core::bounds::{drift, glow_radius, smoke, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

/// One pixel of the body: local (x, y), mask cell (mx, my), its color, whether it's on the rim. `key` and
/// `gone` are the per-pixel state the effects attach to it in JS (`b.key`, `b.gone`).
#[derive(Clone, Debug)]
pub struct BodyPx {
    pub x: f64,
    pub y: f64,
    pub mx: f64,
    pub my: f64,
    pub c: u32,
    pub edge: bool,
    pub key: f64,
    pub gone: bool,
}

/// The actor's body: `{ list, w, h, x, y, on(mx, my), cell(mx, my) }` (cell gives an index into list).
pub struct Body {
    pub list: Vec<BodyPx>,
    pub w: f64,
    pub h: f64,
    pub x: f64,
    pub y: f64,
    mask: std::sync::Arc<Mask>,
    cells: Vec<Option<usize>>,
}

impl Body {
    pub fn on(&self, mx: f64, my: f64) -> bool {
        let m = &*self.mask;
        mx >= 0.0 && my >= 0.0 && mx < m.w as f64 && my < m.h as f64 && m.data[my as usize * m.w + mx as usize] != 0
    }
    /// The index in `list` of the pixel at (mx, my), None when off the body.
    pub fn cell(&self, mx: f64, my: f64) -> Option<usize> {
        if self.on(mx, my) {
            self.cells[my as usize * self.mask.w + mx as usize]
        } else {
            None
        }
    }
}

/// The actor's body, local space with the feet at (0, 0). An actor without pixels is shaded from the ramp C.
pub fn body_of(actor: &Actor, cc: &[u32]) -> Body {
    let m = &*actor.mask;
    let px = actor.pixels.as_deref();
    let mut b = Body { list: Vec::new(), w: m.w as f64, h: m.h as f64, x: actor.x, y: actor.y, mask: actor.mask.clone(), cells: vec![None; m.w * m.h] };
    for my in 0..m.h {
        for mx in 0..m.w {
            let (fx, fy) = (mx as f64, my as f64);
            if !b.on(fx, fy) {
                continue;
            }
            let own = px.map_or(0, |p| p[my * m.w + mx]);
            let n = cc.len() as f64;
            let c = if own != 0 {
                own
            } else {
                cc[js::max(1.0, js::min(n - 2.0, js::round((n - 2.0) * (0.85 - (fy / m.h as f64) * 0.5)))) as usize]
            };
            let edge = !b.on(fx - 1.0, fy) || !b.on(fx + 1.0, fy) || !b.on(fx, fy - 1.0) || !b.on(fx, fy + 1.0);
            b.cells[my * m.w + mx] = Some(b.list.len());
            b.list.push(BodyPx { x: actor.x + fx, y: actor.y + fy, mx: fx, my: fy, c, edge, key: 0.0, gone: false });
        }
    }
    b
}

/// A cell just outside the body.
#[derive(Clone, Copy, Debug)]
pub struct RimPx {
    pub x: f64,
    pub y: f64,
    pub mx: f64,
    pub my: f64,
}

/// Cells just outside the body (4-neighbours of its rim), local space.
pub fn rim_of(body: &Body) -> Vec<RimPx> {
    let mut out = Vec::new();
    let mut my = -1.0;
    while my <= body.h {
        let mut mx = -1.0;
        while mx <= body.w {
            if !body.on(mx, my) && (body.on(mx - 1.0, my) || body.on(mx + 1.0, my) || body.on(mx, my - 1.0) || body.on(mx, my + 1.0)) {
                out.push(RimPx { x: body.x + mx, y: body.y + my, mx, my });
            }
            mx += 1.0;
        }
        my += 1.0;
    }
    out
}

/// The most `ease::out_back_s(t, s)` overshoots 1: its peak value.
pub fn back_peak(s: f64) -> f64 {
    let w = -2.0 * s / (3.0 * (s + 1.0));
    1.0 + (s + 1.0) * w * w * w + s * w * w
}

/// The least `ease::in_back_s(t, s)` dips below 0 (a negative number).
pub fn back_dip(s: f64) -> f64 {
    let t = 2.0 * s / (3.0 * (s + 1.0));
    (s + 1.0) * t * t * t - s * t * t
}

// a flame puff: its glow, and the smoke it cools into (an engine `P::FIRE`)
const PUFF_GLOW: (f64, f64, f64) = (2.4, 2.0, 0.18);
const FIRE_PULL: [f64; 3] = [-95.0, 5.0, 3.2];
const FIRE_SWAY: f64 = 30.0;
const FIRE_SMOKE: (f64, f64, f64, f64) = (0.6, 6.0, 0.7, 1.4);

/// Where flames launched as `f` (of `size`) reach: their sway, rise and drag, their disc and glow, and the smoke they
/// may cool into where they end.
pub fn flames(f: Fly, size: f64) -> Extent {
    let at = drift(&f, [-FIRE_SWAY, FIRE_SWAY], [FIRE_PULL[0]; 2], FIRE_PULL[1], FIRE_PULL[2]);
    let fire = at.grow(js::max(size * 1.8, glow_radius(size * PUFF_GLOW.0 + PUFF_GLOW.1, PUFF_GLOW.2)) + 0.5);
    let vx = js::max(js::max(f.vx[0].abs(), f.vx[1].abs()), FIRE_SWAY / FIRE_PULL[1]) * FIRE_SMOKE.0;
    let slow = -FIRE_PULL[0] / FIRE_PULL[2];
    let vy = [js::min(f.vy[0], -slow) * FIRE_SMOKE.0 - FIRE_SMOKE.1, js::max(f.vy[1], -slow) * FIRE_SMOKE.0 - FIRE_SMOKE.1];
    let s = Fly::over([-at.l, at.r], [-at.t, at.b], [-vx, vx], vy, FIRE_SMOKE.3);
    fire.union(smoke(&s, size * FIRE_SMOKE.2, false))
}
