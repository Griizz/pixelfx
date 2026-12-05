//! Shared by the spawn and death effects (port of `spawn/_lib.js`): the actor's own body as a list of pixels
//! to break up, burn, freeze or copy, and the cells just outside it for outlines.

#![allow(dead_code)]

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
