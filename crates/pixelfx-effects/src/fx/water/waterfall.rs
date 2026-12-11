// The pool's caustic light (two warped sine nets, light where they cross zero) is adapted from Sprite Fusion's
// open-source bubbles (https://www.spritefusion.com/pixel-art-vfx/bubbles), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, bead_reach, billow, rg, ring, ring_reach, rock, RingOpts};
use pixelfx::core::bounds::{box_reach, glow_reach, reach, rect, sweep};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Waterfall",
        desc: "A river pours from a notch in a rock outcrop: a white curl, a deep sheet that splits into strands, churning foam, spray, drifting mist and rings on a dark pool.",
        tags: &["water", "waterfall", "cascade", "foam", "mist", "ambient", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "height": 92,
            "width": 13,
            "ledge": true,
            "strands": 16,
            "churn": 30,
            "beads": 18,
            "haze": 34,
            "mist": 5,
            "rings": 3,
            "glow": 1,
            "seed": 5
        }"##,
        steps: &[("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Fall height", group: "Fall", help: "How far the water drops.", kind: ControlKind::Num { min: 40.0, max: 100.0, step: 1.0 } },
            Control { key: "width", label: "Fall width", group: "Fall", help: "Half the width of the sheet of water.", kind: ControlKind::Num { min: 6.0, max: 26.0, step: 1.0 } },
            Control { key: "ledge", label: "Rock ledge", group: "Fall", help: "Show the rock outcrop the river pours from.", kind: ControlKind::Flag },
            Control { key: "strands", label: "Loose strands", group: "Fall", help: "Strands peeling off the edges and falling free.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "churn", label: "Foam billows", group: "Foam", help: "Billows of foam rolling out of the churn at the foot.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "beads", label: "Thrown spray", group: "Spray", help: "Beads of spray thrown clear into the pool.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "haze", label: "Fine spray", group: "Spray", help: "Fine spray hanging in the air off the foot.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "mist", label: "Mist", group: "Spray", help: "Puffs of mist drifting along the pool.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "rings", label: "Pool rings", group: "Pool", help: "Rings spreading across the pool.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light down the sheet and on the water.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Water colours", group: "Light", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.0;
const SY: f64 = 0.2;
const G: f64 = 760.0;
const POOL: [f64; 2] = [56.0, 11.0];
const DIRS: [[f64; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
const POOL_Y: f64 = 2.0;
/// the sheet spreads by `SPREAD` as it falls; its edges wobble (base, growth), and it is drawn in lanes `LANES` past `width`
const SPREAD: f64 = 3.2;
const WOB: [f64; 2] = [0.4, 1.8];
const LANES: f64 = 8.0;
// the strands: where they leave the sheet (from the lip, of its height), how far out of it, how fast they drift out,
// their life, how far above the foot they stop and how long they are (base, growth)
const STRAND_AT: [f64; 2] = [14.0, 0.7];
const STRAND_OUT: f64 = 1.5;
const STRAND_DRIFT: [f64; 2] = [6.0, 16.0];
const STRAND_LIFE: f64 = 0.4;
const STRAND_END: f64 = 6.0;
const STRAND_LEN: [f64; 2] = [2.0, 6.0];
// the outcrop past `width` (left, right, above, below the lip) and its shadow (left, right, below), the river past it
// (sides, above)
const OUTCROP: [f64; 4] = [29.0, 21.0, 15.0, 10.0];
const SHADOW: [f64; 3] = [26.0, 18.0, 20.0];
const RIVER: [f64; 2] = [3.0, 6.0];
// lights (radius, strength): along the curl and round it, a glint's; down the sheet (and where it starts and stops
// above the foot), over the foot (y, radius, base, swing) and on the water (y, radius, strength)
const CURL_LIGHT: (f64, f64) = (6.0, 0.18);
const CURL_GLOW: (f64, f64) = (34.0, 0.2);
const CURL_GLINT: (f64, f64) = (6.0, 0.4);
const GLINT_LIGHT: (f64, f64) = (5.0, 0.35);
const LINE_LIGHT: (f64, f64) = (26.0, 0.12);
const LINE_FROM: f64 = 6.0;
const LINE_TO: f64 = 8.0;
const HEART: (f64, f64, f64, f64) = (-5.0, 40.0, 0.32, 0.05);
const FLOOR: (f64, f64, f64) = (4.0, 50.0, 0.14);
// the foam: how far past `width` it spreads, the box it is shaded in (above, below); the churn (spread of `width`,
// how far it rolls out and up, how high it starts, its size)
const FOAM_PAD: f64 = 10.0;
const FOAM_BOX: [f64; 2] = [13.0, 3.0];
const CHURN_SPREAD: f64 = 0.9;
const CHURN_SP: [f64; 2] = [2.0, 8.0];
const CHURN_UP: [f64; 2] = [2.0, 8.0];
const CHURN_Y: [f64; 2] = [2.0, 5.0];
const CHURN_R: [f64; 2] = [1.4, 3.0];
// the thrown beads: where they start across (past `width`) and how high, their speed across and up, how far along
// the pool they land; the ring they make (start, growth) and how long it lasts
const BEAD_X: [f64; 2] = [2.0, 4.0];
const BEAD_FROM: f64 = 5.0;
const BEAD_VX: [f64; 2] = [12.0, 60.0];
const BEAD_VY: [f64; 2] = [70.0, 150.0];
const BEAD_Z: [f64; 2] = [-3.0, 9.0];
const SPLASH: [f64; 2] = [1.0, 12.0];
const SPLASH_LIFE: f64 = 0.35;
// the mist: where it starts, how far it drifts, starts and rises, its size (base, growth), alpha and life; its glow
// (of its size, strength)
const MIST_X: [f64; 2] = [3.0, 12.0];
const MIST_DRIFT: [f64; 2] = [24.0, 48.0];
const MIST_Y: [f64; 2] = [2.0, 7.0];
const MIST_RISE: [f64; 2] = [3.0, 12.0];
const MIST_R: [f64; 2] = [4.0, 6.0];
const MIST_GROW: [f64; 2] = [5.0, 9.0];
const MIST_A: [f64; 2] = [0.2, 0.3];
const MIST_LIFE: [f64; 2] = [1.8, 2.8];
const MIST_GLOW: (f64, f64) = (1.2, 0.35);
// the rings (past `width`: base, growth; and their y), the glints (low: how far above the foot, how far they drift
// down; across, past `width`; high: from the lip, from the foot, across (of the sheet), how far they rise)
const RING: [f64; 2] = [6.0, 38.0];
const RING_Y: f64 = 1.0;
const GLINT_LOW: [f64; 2] = [4.0, 16.0];
const GLINT_LOW_DRIFT: f64 = 6.0;
const GLINT_PAD: f64 = 10.0;
const GLINT_HIGH: [f64; 2] = [12.0, 16.0];
const GLINT_SPREAD: f64 = 0.8;
const GLINT_RISE: f64 = 10.0;
// the fine spray (across: from the middle past `width`, how far it drifts; its y and rise; life; sway)
const HAZE_AT: [f64; 2] = [0.0, 6.0];
const HAZE_DRIFT: [f64; 2] = [6.0, 22.0];
const HAZE_Y: [f64; 2] = [3.0, 10.0];
const HAZE_RISE: [f64; 2] = [10.0, 34.0];
const HAZE_LIFE: [f64; 2] = [0.9, 1.6];
const HAZE_SWAY: f64 = 1.2;

// the pool, the sheet (widest at the foot), the river, the curl and its lights, the foam and churn, the outcrop, the
// strands, the thrown beads and where they land, the mist, spray and glints, and the lights
fn extent(o: &Opts) -> Extent {
    let (h, w, gl) = (o.num("height"), o.num("width"), o.num("glow"));
    let (rings, strands, beads, haze) = (o.num("rings"), o.num("strands"), o.num("beads"), o.num("haze"));
    let [rx, ry] = POOL;
    let mut e = rect([-rx, rx], [POOL_Y - ry - 1.0, POOL_Y + ry]);
    let half = w + SPREAD + WOB[0] + WOB[1];
    e = e.union(rect([-half, half], [-h + 2.0, 0.0]).grow(1.0));
    e = e.union(box_reach(-w - RIVER[0], -h - RIVER[1], w + RIVER[0], -h));
    e = e.union(rect([-w, w], [-h - 1.0, -h + 1.0]).grow(1.0));
    e = e.union(sweep(glow_reach(0.0, 0.0, CURL_LIGHT.0, CURL_LIGHT.1), [-w, w], [-h, -h]));
    e = e.union(glow_reach(0.0, -h, CURL_GLOW.0, CURL_GLOW.1));
    // the foam, and the churn rolling out of it
    let foam = w + FOAM_PAD;
    e = e.union(box_reach(-foam, -FOAM_BOX[0], foam, FOAM_BOX[1]));
    let roll = CHURN_SPREAD * w + CHURN_SP[1];
    e = e.union(rect([-roll, roll], [-CHURN_Y[1] - CHURN_UP[1], -CHURN_Y[0]]).plus(reach(0.0, 0.0, CHURN_R[1])));
    if o.flag("ledge") {
        e = e.union(rect([-w - OUTCROP[0], w + OUTCROP[1] + 1.0], [-h - OUTCROP[2], -h + OUTCROP[3] + 1.0]));
        e = e.union(box_reach(-w - SHADOW[0], -h, w + SHADOW[1], -h + SHADOW[2]));
    }
    if strands > 0.0 {
        let out = w + SPREAD + STRAND_OUT + STRAND_LIFE * STRAND_DRIFT[1];
        e = e.union(rect([-out, out], [-h + STRAND_AT[0] - STRAND_LEN[0] - STRAND_LEN[1], -STRAND_END]).grow(1.0));
    }
    // the beads fly from `BEAD_FROM` up the page to land (at the longest, from the fastest launch, on the farthest
    // row) with a ring
    if beads > 0.0 {
        let land = BEAD_Z[1] * SY;
        let tl = (BEAD_VY[1] + (BEAD_VY[1] * BEAD_VY[1] + 2.0 * G * (land + BEAD_FROM)).sqrt()) / G;
        let across = w + BEAD_X[1] + BEAD_VX[1] * tl;
        let apex = BEAD_FROM + BEAD_VY[1] * BEAD_VY[1] / (2.0 * G);
        let fast = js::hypot(BEAD_VX[1], BEAD_VY[1] + G * tl);
        e = e.union(rect([-across, across], [-apex, land]).plus(bead_reach(0.0, 0.0, fast)));
        e = e.union(sweep(ring_reach(0.0, 0.0, SPLASH[0] + SPLASH[1] * SPLASH_LIFE, SY, 0.0, 0.0), [-across, across], [BEAD_Z[0] * SY, land]));
    }
    if rings > 0.0 {
        e = e.union(ring_reach(0.0, RING_Y, w + RING[0] + RING[1], SY, 0.0, 1.0));
    }
    // the mist (always two puffs behind), to the size it swells to
    let drift = MIST_X[1] + MIST_DRIFT[1];
    e = e.union(rect([-drift, drift], [-MIST_Y[1] - MIST_RISE[1], -MIST_Y[0]]).grow(MIST_R[1] + MIST_GROW[1] + 0.5));
    if haze > 0.0 {
        let across = w + HAZE_AT[1] + HAZE_DRIFT[1] + HAZE_SWAY;
        e = e.union(rect([-across, across], [-HAZE_Y[1] - HAZE_RISE[1], -HAZE_Y[0]]).grow(1.0));
    }
    // the glints, low by the foot and high on the sheet, each with a light and arms of 2
    let glint = glow_reach(0.0, 0.0, GLINT_LIGHT.0, GLINT_LIGHT.1);
    let pad = w + GLINT_PAD;
    e = e.union(rect([-pad, pad], [-GLINT_LOW[1] - GLINT_LOW_DRIFT, -GLINT_LOW[0]]).plus(glint));
    let spread = GLINT_SPREAD * (w + SPREAD);
    e = e.union(rect([-spread, spread], [-h + GLINT_HIGH[0], -GLINT_HIGH[1] + GLINT_RISE]).plus(glint));
    // the lights
    e = e.union(sweep(glow_reach(0.0, 0.0, LINE_LIGHT.0, LINE_LIGHT.1 * gl), [0.0; 2], [-h + LINE_FROM, -LINE_TO]));
    e = e.union(glow_reach(0.0, HEART.0, HEART.1, (HEART.2 + HEART.3) * gl));
    e.union(glow_reach(0.0, FLOOR.0, FLOOR.1, FLOOR.2 * gl))
}

// half the sheet's width at depth d below the lip: it spreads a little as it falls
fn half_w(w: f64, d: f64, h: f64) -> f64 {
    w + SPREAD * js::pow(clamp01(d / h), 1.6)
}

// the falling sheet, in 1 px lanes
#[allow(clippy::too_many_arguments)]
fn sheet(p: &mut Painter, c: &[u32], ph: f64, h: f64, w: f64, s: f64, strands: usize) {
    let mut y = -h + 2.0;
    while y <= -1.0 {
        let d = y + 0.5 + h;
        let v = d / h;
        let sq = (d + 3.0).sqrt();
        let hw0 = half_w(w, d, h);
        let split = smooth(0.56, 0.95, v);
        let glass = 1.0 - smooth(4.0, 24.0, d);
        let wl = tile_noise(2.0, sq * 1.4 - ph * 12.0, 0.0, 12.0, s + 2.0) * (WOB[0] + WOB[1] * v);
        let wr = tile_noise(11.0, sq * 1.4 - ph * 12.0, 0.0, 12.0, s + 2.0) * (WOB[0] + WOB[1] * v);
        let fan = if split > 0.0 { tile_noise(3.0, sq * 0.8 - ph * 4.0, 0.0, 4.0, s + 61.0) * 1.6 } else { 0.0 };
        let sd = sq * 1.5 - ph * 20.0;
        let sb = sq * 0.45 - ph * 6.0;
        let mut xx = -w - LANES;
        while xx <= w + LANES {
            let xi = xx;
            xx += 1.0;
            let x = xi + 0.5;
            let hw = hw0 + (if x < 0.0 { wl } else { wr });
            let ax = x.abs();
            if ax > hw {
                continue;
            }
            let e = ax / hw;
            let mut edge = false;
            if split > 0.0 {
                let f = ((((x / (1.0 + 0.22 * split) + fan + 64.0) / 5.4) % 1.0) + 1.0) % 1.0;
                if f > 1.0 - 0.46 * split {
                    continue;
                }
                edge = f < 0.2;
            }
            let dash = tile_noise(xi * 1.618 + 0.31, sd, 0.0, 20.0, s);
            if rand!(xi, s + 60.0) < 0.48 && e < 0.86 && !edge {
                let col = if dash > 0.45 {
                    c[4]
                } else if glass > 0.5 {
                    c[3]
                } else {
                    c[2]
                };
                p.blend(x, y + 0.5, col, if dash > 0.45 { 0.7 } else { 0.42 + 0.15 * v });
                continue;
            }
            let broad = tile_noise(((x + 40.0) / 3.0).floor() * 2.7, sb, 0.0, 6.0, s + 1.0);
            let mut b = -0.34 + 0.46 * v + 0.3 * broad - glass * 0.5 + 0.35 * smooth(0.7, 1.0, e) * (if x < 0.0 { 1.0 } else { 0.3 }) - (if x > 0.0 { 0.12 * e } else { 0.0 }) + (if edge { 0.3 } else { 0.0 });
            if dash > 0.2 - 0.22 * v {
                b += 0.36 + 0.7 * (dash - 0.2);
            }
            if b > -0.2 {
                p.px(
                    xi,
                    y,
                    if b > 0.62 {
                        WHITE
                    } else if b > 0.34 {
                        c[6]
                    } else if b > 0.08 {
                        c[5]
                    } else {
                        c[4]
                    },
                );
            } else {
                p.blend(x, y + 0.5, c[3], 0.8);
            }
        }
        y += 1.0;
    }
    // strands peel off the edges and fall free
    let (c4, c6) = (c[4], c[6]);
    cycle(ph * D, D, strands, s + 30.0, STRAND_LIFE, |age, life, r, _| {
        let side = r.sign();
        let d0 = r.range(STRAND_AT[0], h * STRAND_AT[1]);
        let d = d0 + 50.0 * age + 260.0 * age * age;
        let k = age / life;
        if d > h - STRAND_END {
            return;
        }
        let x = side * (half_w(w, d, h) + STRAND_OUT + age * rg(r, STRAND_DRIFT));
        let y = -h + d;
        let len = STRAND_LEN[0] + STRAND_LEN[1] * k;
        p.line(x, y - len, x, y, move |u: f64| if u > 0.7 { c6 } else { c4 }, 1.0 - k * 0.5);
    });
}

// which boulder is frontmost at each pixel of the outcrop, and how much light its face catches there
#[allow(clippy::too_many_arguments)]
fn rock_map(lumps: &[[f64; 4]], x0: f64, y0: f64, w: usize, hgt: usize, lx: f64, ly: f64, lz: f64, s: f64) -> (Vec<i8>, Vec<f32>) {
    let mut id = vec![-1i8; w * hgt];
    let mut lit = vec![0f32; w * hgt];
    for j in 0..hgt {
        for i in 0..w {
            let x = x0 + i as f64 + 0.5;
            let y = y0 + j as f64 + 0.5;
            let mut best: i8 = -1;
            let mut z = -1e9;
            let mut l = 0.0;
            for (k, &[cx, cy, rx, ry]) in lumps.iter().enumerate() {
                let nx = (x - cx) / rx;
                let ny = (y - cy) / ry;
                let r2 = nx * nx + ny * ny;
                if r2 >= 1.0 {
                    continue;
                }
                let nz = (1.0 - r2).sqrt();
                let depth = nz * ry
                    + (if k == 5 {
                        -6.0
                    } else if k == 2 {
                        -3.0
                    } else if k > 2 {
                        -1.0
                    } else {
                        0.0
                    });
                if depth > z {
                    z = depth;
                    best = k as i8;
                    l = nx * lx + ny * ly + nz * lz;
                }
            }
            id[j * w + i] = best;
            lit[j * w + i] = (l + 0.2 * tile_noise(x * 0.32, y * 0.32, 0.0, 0.0, s + 70.0)) as f32;
        }
    }
    (id, lit)
}

#[allow(clippy::too_many_arguments)]
fn outcrop(p: &mut Painter, c: &[u32], ph: f64, h: f64, w: f64, s: f64) {
    let st = rock();
    let (lx, ly, lz) = (-0.55, -0.72, 0.42);
    let lumps = [[-w - 11.0, -h - 4.0, 13.0, 10.0], [w + 8.0, -h - 2.0, 9.0, 7.5], [0.0, -h + 3.5, w + 3.0, 4.2], [-w - 21.0, -h + 4.0, 7.0, 5.5], [w + 15.0, -h + 4.5, 5.0, 4.0], [-2.0, -h - 5.0, w + 7.0, 6.5]];
    let x0 = -w - OUTCROP[0];
    let x1 = w + OUTCROP[1];
    let y0 = -h - OUTCROP[2];
    let y1 = -h + OUTCROP[3];
    let ww = (x1 - x0 + 1.0) as usize;
    let hgt = (y1 - y0 + 1.0) as usize;
    // JS caches this per W|H|seed; it is a pure function of them
    let (id, lit) = rock_map(&lumps, x0, y0, ww, hgt, lx, ly, lz, s);
    // a soft shadow under it on whatever is behind
    let st0 = st[0];
    p.each(-w - SHADOW[0], -h, w + SHADOW[1], -h + SHADOW[2], |p, x, y, sx, sy| {
        let k = 1.0 - js::hypot((x + 4.0) / (w + 22.0), (y + h) / 20.0);
        if k > 0.0 {
            p.blend_px(sx, sy, st0, 0.4 * js::min(1.0, k * 3.0));
        }
    });
    let at = |i: f64, j: f64| -> i8 {
        if i < 0.0 || j < 0.0 || i >= ww as f64 || j >= hgt as f64 {
            -1
        } else {
            id[j as usize * ww + i as usize]
        }
    };
    for j in 0..hgt {
        for i in 0..ww {
            let (fi, fj) = (i as f64, j as f64);
            let k = id[j * ww + i];
            let x = x0 + fi;
            let y = y0 + fj;
            // the river runs over the sill: nothing of the sill shows through it
            if (k == 2 || k == 5 || k < 0) && y >= -h - 5.0 && y < -h + 1.0 && (x + 0.5).abs() < w + 1.5 {
                continue;
            }
            if k < 0 {
                if at(fi - 1.0, fj) >= 0 || at(fi + 1.0, fj) >= 0 || at(fi, fj - 1.0) >= 0 || at(fi, fj + 1.0) >= 0 {
                    p.px(x, y, st[0]);
                }
                continue;
            }
            // a crease where one boulder sits in front of another
            let r = at(fi + 1.0, fj);
            let b = at(fi, fj + 1.0);
            if (r >= 0 && r != k && r < k) || (b >= 0 && b != k) {
                p.px(x, y, st[1]);
                continue;
            }
            let l = lit[j * ww + i] as f64;
            let wet = (x + 0.5).abs() < w + 6.0 && y > -h - 9.0;
            let mut col = if l > 0.9 {
                st[5]
            } else if l > 0.64 {
                st[4]
            } else if l > 0.3 {
                st[3]
            } else if l > -0.05 {
                st[2]
            } else {
                st[1]
            };
            if k == 5 {
                col = if l > 0.7 {
                    st[3]
                } else if l > 0.2 {
                    st[2]
                } else {
                    st[1]
                };
            }
            if at(fi, fj - 1.0) < 0 && l > 0.25 {
                col = st[5];
            }
            if wet {
                // wet stone: a step darker, a cool gloss running down it where the light catches
                col = if l > 0.9 {
                    st[4]
                } else if l > 0.64 {
                    st[3]
                } else if l > 0.3 {
                    st[2]
                } else {
                    st[1]
                };
                if l > 0.3 && tile_noise(x * 0.9, y * 0.6 - ph * 8.0, 0.0, 8.0, s + 71.0) > 0.42 {
                    col = if l > 0.6 { c[6] } else { c[4] };
                }
            }
            p.px(x, y, col);
        }
    }
    // cracks: dark lines with a lit lip above them
    for q in 0..3 {
        let lm = lumps[q % 2];
        let cx = (lm[0] + (if q == 2 { -0.5 } else { 0.15 }) * lm[2]).floor();
        let cy = (lm[1] + lm[3] * (if q == 2 { 0.1 } else { -0.25 })).floor();
        let len = 3.0 + (rand!(q, s + 74.0) * 4.0).floor();
        let dx = if rand!(q, s + 75.0) < 0.5 { 1.0 } else { -1.0 };
        let mut n = 0.0;
        while n <= len {
            let x = cx + js::round(n * 0.6) * dx;
            let y = cy + n;
            let i = x - x0;
            let j = y - y0;
            if at(i, j) < 0 || at(i, j) > 1 || at(i, j + 1.0) < 0 {
                break;
            }
            p.px(x, y, if n == len { st[1] } else { st[0] });
            if n == 0.0 {
                p.px(x - dx, y - 1.0, st[4]);
            }
            n += 1.0;
        }
    }
    // trickles run down the wet faces either side of the notch
    for sx in [-w - 3.0, w + 3.0] {
        let mut y = -h - 2.0;
        while y < -h + 7.0 {
            let g = ((y * 0.35 - ph * 6.0) % 1.0 + 1.0) % 1.0;
            let i = sx.floor() - x0;
            let j = y.floor() - y0;
            if at(i, j) >= 0 {
                p.px(sx, y, if g < 0.3 { c[6] } else { c[3] });
            }
            y += 1.0;
        }
    }
}

// the river sliding out of the notch between the boulders, seen from just above: flow lines sliding to the edge
fn river(p: &mut Painter, c: &[u32], ph: f64, h: f64, w: f64, s: f64) {
    let top = -h - RIVER[1];
    p.shade(-w - RIVER[0], top, w + RIVER[0], -h, |x, y, out| {
        let back = top + 1.5 + tile_noise(x * 0.3, 4.0, 0.0, 0.0, s + 62.0) * 1.5;
        let v = (y - back) / (-h - back);
        let hw = w + 2.0 - (1.0 - v) * 3.0;
        if y < back || x.abs() > hw {
            return 0;
        }
        let n = tile_noise(x * 0.32, (y - top) * 0.7 - ph * 8.0, 0.0, 8.0, s + 3.0);
        out.c = if n > 0.66 {
            c[6]
        } else if n > 0.4 {
            c[5]
        } else if v < 0.5 {
            c[3]
        } else {
            c[4]
        };
        0
    });
}

// the curl over the edge: glassy blue as it rolls, a hard white line along the bend; its light on the stone
fn curl(p: &mut Painter, c: &[u32], ph: f64, h: f64, w: f64, s: f64) {
    let mut x = -w;
    while x <= w {
        let g = tile_noise(x * 0.45, ph * 4.0, 0.0, 4.0, s + 4.0);
        p.px(x, -h - 1.0, c[4]);
        p.px(x, -h, WHITE);
        p.px(x, -h + 1.0, if g > 0.2 { c[6] } else { c[5] });
        x += 1.0;
    }
    p.glow_line(-w, -h, w, -h, CURL_LIGHT.0, c[6], CURL_LIGHT.1);
    p.glow(0.0, -h, CURL_GLOW.0, c[5], CURL_GLOW.1);
    // glints run along it
    cycle(ph * D, D, 4, s + 5.0, 0.36, |age, life, r, _| {
        let k = js::sin((PI * age) / life);
        let x = r.range(-w, w);
        if k > 0.5 {
            for [dx, dy] in DIRS {
                p.px(x + dx, -h + dy, c[6]);
            }
        }
        p.glow(x, -h, CURL_GLINT.0, c[5], CURL_GLINT.1 * k);
    });
}

// the pool: dark see-through water, a lit far rim, caustic light swimming in it, the falls' reflection
fn pool(p: &mut Painter, c: &[u32], ph: f64, w: f64, s: f64) {
    let [rx, ry] = POOL;
    let cy = POOL_Y;
    let tt = ph * TAU;
    let mut cols = Vec::new();
    let mut xx = -rx;
    while xx < rx {
        let x = xx + 0.5;
        cols.push([js::sin(x * 0.11 - tt * 2.0), js::sin(tt + x * 0.05) * 1.4 + x * 0.13]);
        xx += 1.0;
    }
    let mut yy = (cy - ry).floor();
    while yy < cy + ry {
        let y = yy + 0.5;
        let dy = (y - cy) / ry;
        let sy = js::sin(y * 0.5 + tt);
        let mut xx = -rx;
        while xx < rx {
            let x = xx + 0.5;
            let dx = x / rx;
            let d = dx * dx + dy * dy;
            if d <= 1.0 {
                p.blend(x, y, if d < 0.12 { c[2] } else { c[1] }, 0.62 * js::min(1.0, (1.0 - d) * 4.0));
                // caustics: two warped sine nets, light where either crosses zero
                let [cx1, cx2] = cols[(xx + rx) as usize];
                let u = x * 0.2 + 1.8 * sy;
                let ww = y * 0.55 + 1.8 * cx1;
                let f = (js::max(0.0, 1.0 - (js::sin(u) + js::sin(ww)).abs() * 2.6) + 0.6 * js::max(0.0, 1.0 - js::sin(cx2 + y * 0.3).abs() * 3.0)) * (1.0 - d);
                if f > 0.5 {
                    p.light(x, y, c[5], 0.18 * f);
                }
            }
            xx += 1.0;
        }
        yy += 1.0;
    }
    // a few glints sit on the far shore
    for i in 0..7 {
        let fi = i as f64;
        let a = PI * (1.12 + 0.76 * ((fi + 0.5) / 7.0));
        let x = js::cos(a) * rx * 0.96;
        let y = cy + js::sin(a) * ry * 0.96;
        let g = js::sin(ph * TAU * 2.0 + fi * 2.4);
        if g > 0.2 {
            p.px(x, y, if g > 0.8 { c[6] } else { c[4] });
        }
    }
    // the falls mirrored in the water, broken by the chop
    p.shade(-w - 3.0, 3.0, w + 3.0, 10.0, |x, y, out| {
        let n = tile_noise(x * 0.9, (y - 3.0) * 0.35 + ph * 6.0, 0.0, 6.0, s + 6.0);
        let k = 1.0 - (y - 3.0) / 7.0;
        if x.abs() > w + 2.0 - (y - 3.0) * 0.4 || n < 0.25 + (1.0 - k) * 0.4 {
            return 0;
        }
        out.c = if n > 0.6 && k > 0.6 { c[6] } else { c[5] };
        0
    });
}

// the foot: a churning white band, billows rolling out of it, spray thrown clear landing with rings
#[allow(clippy::too_many_arguments)]
fn foam(p: &mut Painter, c: &[u32], t: f64, ph: f64, w: f64, s: f64, churn: usize, beads: usize) {
    let rr = w + FOAM_PAD;
    p.shade(-rr, -FOAM_BOX[0], rr, FOAM_BOX[1], |x, y, out| {
        let ax = x.abs();
        let lump = tile_noise(x * 0.22, ph * 6.0, 0.0, 6.0, s + 7.0) * 3.0 + tile_noise(x * 0.55 + 9.0, ph * 12.0, 0.0, 12.0, s + 8.0) * 1.5;
        let top = -8.0 + lump + js::pow(ax / rr, 2.0) * 7.0;
        if ax > rr - js::max(0.0, -y - 1.0) * 0.6 || y < top {
            return 0;
        }
        // the churn in lumps: each boil lit on top, shadowed under, darker where it meets the pool
        let n = tile_noise(x * 0.5, (y - top) * 0.5 - ph * 10.0, 0.0, 10.0, s + 9.0);
        let boil = tile_noise(x * 0.42 + 3.0, y * 0.42 - ph * 8.0, 0.0, 8.0, s + 12.0);
        let u = y - top;
        out.c = if y > 1.0 {
            if n > 0.0 {
                c[5]
            } else {
                c[4]
            }
        } else if u < 1.2 {
            WHITE
        } else if boil < -0.3 {
            if u > 4.0 {
                c[4]
            } else {
                c[5]
            }
        } else if boil < -0.05 {
            c[6]
        } else if n > -0.2 {
            WHITE
        } else {
            c[6]
        };
        0
    });
    cycle(t, D, churn, s + 10.0, 0.7, |age, life, r, _| {
        let k = age / life;
        let side = r.sign();
        let x0 = r.range(-w, w) * CHURN_SPREAD;
        let sp = rg(r, CHURN_SP);
        let up = rg(r, CHURN_UP);
        let x = x0 + side * ease::out_cubic(k) * sp;
        let y = -rg(r, CHURN_Y) - ease::out_cubic(k) * up;
        let rad = rg(r, CHURN_R) * js::pow(js::sin(PI * k), 0.7);
        if rad > 0.6 {
            billow(p, x, y, rad, c, 1.0);
        }
    });
    // spray: beads thrown clear of the churn, landing in the pool with a ring
    cycle(t, D, beads, s + 11.0, 1.0, |age, _, r, _| {
        let side = r.sign();
        let x0 = side * r.range(BEAD_X[0], w + BEAD_X[1]);
        let vx = side * rg(r, BEAD_VX);
        let vy = -rg(r, BEAD_VY);
        let z = rg(r, BEAD_Z);
        let sz = if r.next() < 0.3 { 2.0 } else { 1.0 };
        let land = z * SY;
        let tl = (-vy + (vy * vy + 2.0 * G * (land + BEAD_FROM)).sqrt()) / G;
        if age < tl {
            bead(p, x0 + vx * age, -BEAD_FROM + vy * age + 0.5 * G * age * age, vx, vy + G * age, sz, c, 1.0);
        } else if age < tl + SPLASH_LIFE {
            ring(p, x0 + vx * tl, land, SPLASH[0] + (age - tl) * SPLASH[1], SY, 1.0 - (age - tl) / SPLASH_LIFE, c, &RingOpts { n: 1.0, ..RingOpts::DEFAULT });
        }
    });
}

// mist: soft puffs rolled out of the churn that drift sideways along the pool, swell and thin, with a cool light
fn mist(p: &mut Painter, c: &[u32], t: f64, s: f64, n: usize, seed: f64) {
    cycle(t, D, n, s + seed, |g: &Rng| g.range(MIST_LIFE[0], MIST_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let side = r.sign();
        let drift = ease::out_cubic(k);
        let x = side * (rg(r, MIST_X) + drift * rg(r, MIST_DRIFT));
        let y = -rg(r, MIST_Y) - k * rg(r, MIST_RISE);
        let rad = rg(r, MIST_R) + k * rg(r, MIST_GROW);
        let a = rg(r, MIST_A) * js::min(1.0, k / 0.12) * js::pow(1.0 - k, 1.7);
        p.disc(x, y, rad, c[6], move |d: f64, _: f64| a * (1.0 - d * d));
        if a > 0.05 {
            p.glow(x, y, rad * MIST_GLOW.0, c[4], MIST_GLOW.1 * a);
        }
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let w = o.num("width");
    let s = o.num("seed");
    let (nr, nm) = (o.num("rings") as usize, o.num("mist") as usize);
    pool(p, &c, ph, w, s);
    for i in 0..nr {
        let f = (ph + i as f64 / nr as f64) % 1.0;
        ring(p, 0.0, RING_Y, w + RING[0] + f * RING[1], SY, 0.95 * js::pow(1.0 - f, 1.5), &c, &RingOpts { n: 1.0, half: -1.0, seed: i as f64 + 1.0, ..RingOpts::DEFAULT });
    }
    p.on(Layer::Front);
    mist(p, &c, t, s, nm + 2, 20.0);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let h = o.num("height");
    let w = o.num("width");
    let s = o.num("seed");
    let (nr, nm, gl) = (o.num("rings") as usize, o.num("mist") as usize, o.num("glow"));
    let tt = ph * TAU;
    for i in 0..nr {
        let f = (ph + i as f64 / nr as f64) % 1.0;
        ring(
            p,
            0.0,
            RING_Y,
            w + RING[0] + f * RING[1],
            SY,
            0.95 * js::pow(1.0 - f, 1.5),
            &c,
            &RingOpts { n: 1.0, half: 1.0, seed: i as f64 + 1.0, glint: if f < 0.4 { 1.0 - f * 2.5 } else { 0.0 }, ..RingOpts::DEFAULT },
        );
    }
    river(p, &c, ph, h, w, s);
    if o.flag("ledge") {
        outcrop(p, &c, ph, h, w, s);
    }
    sheet(p, &c, ph, h, w, s, o.num("strands") as usize);
    curl(p, &c, ph, h, w, s);
    foam(p, &c, t, ph, w, s, o.num("churn") as usize, o.num("beads") as usize);
    p.on(Layer::Front);
    mist(p, &c, t, s, nm, 21.0);
    p.on(Layer::Base);
    // glints wink on the falling water and in the spray
    cycle(t, D, 12, s + 50.0, |g: &Rng| g.range(0.2, 0.4), |age, life, r, _| {
        let k = js::sin((PI * age) / life);
        let low = r.next() < 0.45;
        let d = if low { h - rg(r, GLINT_LOW) } else { r.range(GLINT_HIGH[0], h - GLINT_HIGH[1]) };
        let x = if low { r.range(-w - GLINT_PAD, w + GLINT_PAD) } else { r.range(-GLINT_SPREAD, GLINT_SPREAD) * half_w(w, d, h) };
        let y = -h + d - (age / life) * (if low { GLINT_LOW_DRIFT } else { -GLINT_RISE });
        p.px(x, y, WHITE);
        if k > 0.55 {
            for [dx, dy] in DIRS {
                p.px(x + dx, y + dy, c[6]);
            }
        }
        if k > 0.85 && r.next() < 0.5 {
            for [dx, dy] in [[2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]] {
                p.px(x + dx, y + dy, c[5]);
            }
        }
        p.glow(x, y, GLINT_LIGHT.0, c[5], GLINT_LIGHT.1 * k);
    });
    // fine spray hangs in the air off the foot, drifting up and out
    p.on(Layer::Front);
    cycle(t, D, o.num("haze") as usize, s + 51.0, |g: &Rng| g.range(HAZE_LIFE[0], HAZE_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let side = r.sign();
        let x = side * (r.range(HAZE_AT[0], w + HAZE_AT[1]) + k * rg(r, HAZE_DRIFT)) + js::sin(age * 5.0 + r.range(0.0, TAU)) * HAZE_SWAY;
        let y = -rg(r, HAZE_Y) - k * rg(r, HAZE_RISE);
        if k > 0.7 && r.next() < (k - 0.7) * 3.3 {
            return;
        }
        p.px(x, y, if k < 0.4 && r.next() < 0.5 { WHITE } else { c[6] });
    });
    // light: down the sheet, a pool of it where the water lands, on the water around
    p.glow_line(0.0, -h + LINE_FROM, 0.0, -LINE_TO, LINE_LIGHT.0, c[4], LINE_LIGHT.1 * gl);
    p.glow(0.0, HEART.0, HEART.1, c[5], (HEART.2 + HEART.3 * js::sin(tt * 2.0)) * gl);
    p.glow(0.0, FLOOR.0, FLOOR.1, c[3], FLOOR.2 * gl);
}
