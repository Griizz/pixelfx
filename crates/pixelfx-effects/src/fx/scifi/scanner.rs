use super::lib_::{since, Ghosts, GhostsOpts};
use pixelfx::core::bounds::{halo_reach, mote, rect, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;
use std::sync::Arc;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Scanner",
        desc: "Brackets snap onto the hero, a scan line sweeps head to toe leaving a cooling outline, and a readout counts up to OK before it all lets go.",
        tags: &["scifi", "scan", "target", "hud", "tech", "status", "ui", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#03140a", "#06301a", "#0c5a2c", "#16893e", "#2cc256", "#7cf08c", "#d0ffd4", "#ffffff"],
            "arm": 7,
            "snap": 14,
            "afterglow": 5,
            "cooling": 1,
            "bits": 0.6,
            "cells": 10,
            "brackets_glow": 1,
            "scan_line_glow": 1,
            "readout_glow": 1,
            "seed": 22
        }"##,
        steps: &[("cooling", Step::Num(0.05)), ("bits", Step::Num(0.05))],
        controls: &[
            Control { key: "arm", label: "Bracket size", group: "Brackets", help: "Length of the corner brackets' arms.", kind: ControlKind::Count { min: 3, max: 14 } },
            Control { key: "snap", label: "Snap distance", group: "Brackets", help: "How far out the brackets start before snapping on.", kind: ControlKind::Num { min: 4.0, max: 30.0, step: 1.0 } },
            Control::glow("brackets_glow", "Brackets"),
            Control { key: "afterglow", label: "Scan afterglow", group: "Scan line", help: "Rows of light trailing above the scan line.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "cooling", label: "Outline cooling", group: "Scan line", help: "How slowly the outline cools down the ramp behind the line.", kind: ControlKind::Num { min: 0.5, max: 2.5, step: 0.05 } },
            Control { key: "bits", label: "Data bits", group: "Scan line", help: "Chance that a data bit flicks off a body edge as the line crosses.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("scan_line_glow", "Scan line"),
            Control { key: "cells", label: "Bar cells", group: "Readout", help: "Cells in the readout's progress bar.", kind: ControlKind::Count { min: 4, max: 14 } },
            Control::glow("readout_glow", "Readout"),
            Control { key: "palette", label: "Scan colours", group: "Colour", help: "Ramp of the scanner's light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let stiff = pose! { turn: 0.9, crouch: -1, fx: -7, fy: -14, bx: 8, by: -14, ffx: -3, fbx: 4 };
    let ok = pose! { turn: 0.9, fx: -9, fy: -37, bx: 8, by: -15, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, pose! {}),
            key_how(0.3, stiff.clone(), "snap"),
            key(1.75, stiff),
            key_how(1.85, ok.clone(), "snap"),
            key(2.5, ok),
            key(2.8, pose! {}),
            key(3.2, pose! {}),
        ]),
        ..Act::DEFAULT
    }
}

const D: f64 = 3.2;
const LOCK: f64 = 0.3;
const SCAN0: f64 = 0.42;
const SCAN1: f64 = 1.6;
const DONE: f64 = 1.75;
const LET: f64 = 2.5;
// the brackets' box round the body (left, right, top, bottom), how far out they start at most once locked on, the
// lock's flash (start, growth), the scan line's overhang, the readout's offset from the corner, its text (characters,
// advance, scale) and bar (offset, cell step, cell width, drop, height) and the bits (speed, vy, life, size) within
// their box
const BOX: [f64; 4] = [4.0, 3.0, 4.0, 3.0];
const OUT: f64 = 12.0;
const FLASH: [f64; 2] = [3.0, 10.0];
const SCAN_PAD: f64 = 2.0;
const READOUT: [f64; 2] = [6.0, 2.0];
const TEXT: [f64; 3] = [4.0, 4.0, 2.0];
const BAR: [f64; 5] = [2.0, 3.0, 2.0, 13.0, 3.0];
// the pixels that can sit within one block of the halo's cells: the brackets, the scan line and the outline, the readout, a bit
const BRACKET_PX: f64 = 40.0;
const SCAN_PX: f64 = 60.0;
const READ_PX: f64 = 60.0;
const BIT_PX: f64 = 4.0;
const SPARKLE: f64 = 2.0;
const BITS: ([f64; 2], f64, f64, f64) = ([30.0, 50.0], 10.0, 0.35, 0.6);
const BITS_BOX: [f64; 4] = [-40.0, -58.0, 68.0, 9.0];

// the brackets at their widest (with the readout's leader), the lock's flash, the outline, the scan line, the readout
// and the bits flicked off the body, and what throws light of them
fn extent(o: &Opts) -> Extent {
    let a = o.actor().expect("scanner needs an actor");
    let (bg, sg, rg, l, snap) = (o.num("brackets_glow"), o.num("scan_line_glow"), o.num("readout_glow"), o.num("arm"), o.num("snap"));
    let (bx0, bx1, by0, by1) = (a.x - BOX[0], a.x + a.w + BOX[1], a.y - BOX[2], BOX[3]);
    let sh = snap.max(OUT);
    let brackets = rect([(bx0 - sh).min(bx1 - l), (bx1 + sh + READOUT[0]).max(bx0 + l)], [(by0 - sh).min(by1 - l), (by1 + sh).max(by0 + l)]).grow(1.0);
    let mut e = brackets.union(halo_reach(brackets, BRACKET_PX, bg));
    e = e.union(rect([bx0, bx1], [by0, by1]).grow(FLASH[0] + FLASH[1] + 1.0));
    let outline = rect([a.x - 1.0, a.x + a.w + 1.0], [a.y - 1.0, a.y + a.h + 1.0]).grow(1.0);
    let scan = rect([bx0 - SCAN_PAD, bx1 + SCAN_PAD + 1.0], [a.y - 4.0, 2.0]).union(rect([a.x - 2.0, a.x + a.w + 2.0], [a.y - 3.0, 1.0]).grow(SPARKLE + 1.5));
    e = e.union(outline).union(scan).union(halo_reach(outline.union(scan), SCAN_PX, sg));
    let (px, py) = (bx1 + OUT + READOUT[0], by0 - OUT + READOUT[1]);
    let across = (TEXT[0] * TEXT[1] * TEXT[2]).max(BAR[0] + (o.num("cells") - 1.0) * BAR[1] + BAR[2]);
    let readout = rect([bx1, px + 2.0 + across + 1.0], [py - 1.0, py + BAR[3] + BAR[4] + 1.0]);
    e = e.union(readout).union(halo_reach(readout, READ_PX, rg));
    if o.num("bits") > 0.0 {
        let f = Fly::over([a.x - 1.0, a.x + a.w + 1.0], [a.y, 0.0], [-(BITS.0[0] + BITS.0[1]), BITS.0[0] + BITS.0[1]], [-BITS.1, BITS.1], BITS.2);
        let bits = mote(&f, BITS.3).intersect(Extent::new(-BITS_BOX[0], -BITS_BOX[1], BITS_BOX[2], BITS_BOX[3]).grow(2.0));
        e = e.union(bits).union(halo_reach(bits, BIT_PX, sg));
    }
    e
}

// the body: its outline pixels by row, and each row's extent (JS caches it per actor)
struct Body {
    edge: Vec<[f64; 2]>,
    rows: HashMap<i64, [f64; 2]>,
}
fn body(a: &Actor) -> Body {
    let m = &*a.mask;
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && x < m.w as i64 && y < m.h as i64 && m.data[y as usize * m.w + x as usize] != 0;
    let mut edge = Vec::new();
    let mut rows: HashMap<i64, [f64; 2]> = HashMap::new();
    for y in -1..=m.h as i64 {
        for x in -1..=m.w as i64 {
            let (xf, yf) = (a.x + x as f64, a.y + y as f64);
            if on(x, y) {
                let r = rows.get(&(yf as i64)).copied().unwrap_or([xf, xf]);
                rows.insert(yf as i64, [js::min(r[0], xf), js::max(r[1], xf)]);
            } else if on(x - 1, y) || on(x + 1, y) || on(x, y - 1) || on(x, y + 1) {
                edge.push([xf, yf]);
            }
        }
    }
    Body { edge, rows }
}

fn scan_y(t: f64, a: &Actor) -> f64 {
    lerp(a.y - 3.0, 1.0, ease::in_out_sine(clamp01((t - SCAN0) / (SCAN1 - SCAN0))))
}
fn scan_t(y: f64, a: &Actor) -> f64 {
    SCAN0 + ((SCAN1 - SCAN0) * js::acos(1.0 - 2.0 * clamp01((y + 0.5 - (a.y - 3.0)) / (4.0 - a.y)))) / PI
}

// an L-shaped bracket: two arms from a corner, a hot pixel at the corner
#[allow(clippy::too_many_arguments)]
fn bracket(p: &mut Painter, x: f64, y: f64, sx: f64, sy: f64, l: f64, c: u32, hot: u32, a: f64) {
    p.line(x, y, x + sx * l, y, c, a);
    p.line(x, y, x, y + sy * l, c, a);
    p.line(x + sx, y + sy, x + sx * 3.0, y + sy, c, a * 0.6);
    p.dot(x, y, hot, a);
}

// data bits flicked off the body's edges as the line crosses them (JS caches them per actor, seed and palette)
fn ghosts(seed: f64, a: &Actor, rows: &HashMap<i64, [f64; 2]>, c: &[u32], bits: f64, glow: f64) -> Ghosts {
    let mut g = Ghosts::new(D, GhostsOpts { ground: Some(Arc::new(|_| 0.0)), box_: Some(BITS_BOX), ..Default::default() });
    g.ps.glow[P::MOTE as usize] = glow;
    let mut y = a.y;
    while y < 0.0 {
        if let Some(r) = rows.get(&(y as i64)) {
            for (x, s) in [(r[0] - 1.0, -1.0), (r[1] + 1.0, 1.0)] {
                if rand!(seed, y, s) < bits {
                    g.add(
                        scan_t(y, a),
                        P::MOTE,
                        x,
                        y,
                        s * (BITS.0[0] + BITS.0[1] * rand!(y, s, 3)),
                        -BITS.1 + 2.0 * BITS.1 * rand!(y, s, 4),
                        0.2 + 0.15 * rand!(y, s, 5),
                        if rand!(y, s, 6) < 0.4 { WHITE } else { c[5] },
                        BITS.3,
                        0,
                    );
                }
            }
        }
        y += 3.0;
    }
    g
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    // one scope for the whole pass: every light source is shined together
    p.glowing(1.0, |p| draw_lit(p, t, o));
}

fn draw_lit(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let a = o.actor().expect("scanner needs an actor");
    let Body { edge, rows } = body(a);
    let seed = o.num("seed");
    // the box the brackets lock to, and how far out they are: closing in with a snap, letting go at the end
    let (bx0, bx1, by0, by1) = (a.x - BOX[0], a.x + a.w + BOX[1], a.y - BOX[2], BOX[3]);
    let lock = ease::out_back_s(clamp01(t / LOCK), 2.2);
    let out = ease::in_cubic(clamp01((t - LET) / 0.45));
    let spread = (1.0 - lock) * o.num("snap") + out * OUT;
    let gone = t > LET + 0.45 || (t > LET + 0.25 && ((t - LET) * 20.0).floor() % 2.0 == 1.0);
    let vis = if gone { 0.0 } else { 1.0 };
    let flash = (t > LOCK && t < LOCK + 0.07) || (t > DONE && t < DONE + 0.05) || (t > DONE + 0.12 && t < DONE + 0.17);
    let bc = if flash { WHITE } else { c[5] };
    let l = o.num("arm");
    let (bg, sg, rg, bits, cool, cells) = (o.num("brackets_glow"), o.num("scan_line_glow"), o.num("readout_glow"), o.num("bits"), o.num("cooling"), o.num("cells"));
    if vis > 0.0 {
        for [x, y, sx, sy] in [
            [bx0 - spread, by0 - spread, 1.0, 1.0],
            [bx1 + spread, by0 - spread, -1.0, 1.0],
            [bx0 - spread, by1 + spread, 1.0, -1.0],
            [bx1 + spread, by1 + spread, -1.0, -1.0],
        ] {
            p.glowing(bg, |p| bracket(p, x, y, sx, sy, l, bc, WHITE, vis));
        }
    }
    // on lock: a box flashes out from the brackets
    let lk = (t - LOCK) / 0.3;
    if (0.0..1.0).contains(&lk) {
        let e = FLASH[0] + FLASH[1] * ease::out_cubic(lk);
        let cc = if lk < 0.25 { WHITE } else if lk < 0.5 { c[6] } else if lk < 0.75 { c[5] } else { c[3] };
        p.glowing(bg, |p| {
            p.line(bx0 - e, by0 - e, bx1 + e, by0 - e, cc, 1.0);
            p.line(bx0 - e, by1 + e, bx1 + e, by1 + e, cc, 1.0);
            p.line(bx0 - e, by0 - e, bx0 - e, by1 + e, cc, 1.0);
            p.line(bx1 + e, by0 - e, bx1 + e, by1 + e, cc, 1.0);
        });
    }
    // the outline, lit row by row as the line passes and cooling behind it
    let pulse = if since(t, DONE, D) < 0.3 { 1.0 - since(t, DONE, D) / 0.3 } else { 0.0 };
    let off_y = lerp(a.y - 2.0, 2.0, clamp01((t - LET) / 0.4));
    if t > SCAN0 {
        for &[x, y] in &edge {
            let age = t - scan_t(y, a);
            if age < 0.0 || (t > LET && y < off_y) {
                continue;
            }
            let cc = if pulse > 0.4 || age < 0.07 * cool {
                WHITE
            } else if age < 0.25 * cool {
                c[6]
            } else if age < 0.6 * cool {
                c[5]
            } else if t > LET - 0.3 {
                c[3]
            } else {
                c[4]
            };
            p.glowing(sg, |p| p.px(x, y, cc));
        }
    }
    // the scan line and the slice of light just above it
    if t > SCAN0 && t < SCAN1 {
        let y = scan_y(t, a).floor();
        for k in 1..=o.num("afterglow") as usize {
            let k = k as f64;
            if let Some(r) = rows.get(&((y - k) as i64)) {
                let mut x = r[0];
                while x <= r[1] {
                    if a.mask.data[((y - k - a.y) * a.w + x - a.x) as usize] != 0 {
                        p.glowing(sg, |p| p.blend(x + 0.5, y - k + 0.5, if k < 2.0 { c[6] } else { c[5] }, 0.55 - k * 0.09));
                    }
                    x += 1.0;
                }
            }
        }
        let mut x = bx0 - SCAN_PAD;
        while x <= bx1 + 2.0 {
            let inside = rows.get(&(y as i64)).is_some_and(|r| x >= r[0] && x <= r[1]);
            p.glowing(sg, |p| {
                p.px(x, y, if inside { WHITE } else { c[6] });
                p.blend(x + 0.5, y - 0.5, c[5], 0.35);
            });
            x += 1.0;
        }
        if let Some(r) = rows.get(&(y as i64)) {
            for x in [r[0] - 0.5, r[1] + 1.5] {
                p.glowing(sg, |p| sparkle(p, x, y + 0.5, SPARKLE, c[6], c[5], 0.0));
            }
        }
    }
    // the readout: a leader from the top-right bracket to a panel, a count, a bar filling, then OK
    let lead = clamp01((t - LOCK) / 0.1);
    if vis > 0.0 && lead > 0.0 {
        let px = bx1 + spread + READOUT[0];
        let py = by0 - spread + READOUT[1];
        let k = clamp01((t - SCAN0) / (SCAN1 - SCAN0));
        let ok = t > DONE;
        p.glowing(rg, |p| p.line(bx1 + spread, by0 - spread, lerp(bx1 + spread, px - 1.0, lead), lerp(by0 - spread, py + 4.0, lead), c[3], 1.0));
        if lead < 1.0 {
            p.glowing(1.0, |p| ghosts(seed, a, &rows, &c, bits, sg).at(t).draw(p, None));
            return;
        }
        p.glowing(rg, |p| p.line(px - 1.0, py + 4.0, px + 1.0, py + 4.0, c[3], 1.0));
        let del = clamp01((t - LET) / 0.25);
        let full = if ok { "OK".to_string() } else { format!("{}%", js::num_to_string((k * 100.0).floor())) };
        let n = full.chars().count();
        let label: String = full.chars().take((n as f64 * (1.0 - del)).ceil() as usize).collect();
        let blink_ok = ok && ((t - DONE) * 8.0).floor() % 2.0 == 0.0 && t < DONE + 0.5;
        if !label.is_empty() {
            p.glowing(rg, |p| p.text(&label, px + BAR[0], py, if blink_ok { WHITE } else { c[6] }, &TextOpts { font: "mini", scale: TEXT[2], shadow: Some(c[1]), ..TextOpts::default() }));
        }
        // the bar: ten cells filling as it goes, emptying from the right as it lets go
        for i in 0..cells as usize {
            let i = i as f64;
            if i >= cells * (1.0 - del) {
                break;
            }
            let on = (i + 1.0) / cells <= k + 1e-6 || ok;
            p.glowing(rg, |p| p.rect(px + BAR[0] + i * BAR[1], py + BAR[3], BAR[2], BAR[4], if on { if ok { c[6] } else { c[5] } } else { c[2] }, 1.0));
        }
    }
    p.glowing(1.0, |p| ghosts(seed, a, &rows, &c, bits, sg).at(t).draw(p, None));
}
