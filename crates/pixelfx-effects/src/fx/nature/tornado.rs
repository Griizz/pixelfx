use super::lib_::{draw_leaf, draw_rock, leaf_reach, rock_r, stone_shape};
use pixelfx::core::bounds::{glow_reach, halo_reach, rect};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Tornado",
        desc: "A snaking funnel of spinning wind bands under a flared, churning top that flickers with lightning; leaves and debris whirl round it front and back, dust boils at its foot.",
        tags: &["nature", "wind", "tornado", "storm", "hazard", "ground", "loop"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#141221", "#231f33", "#36314a", "#4d4762", "#68617d", "#8a839e", "#b3adc4", "#e2def0"],
            "dust": ["#2a2018", "#4e3e2e", "#76624a", "#a08a6a", "#cbb894"],
            "leaves": ["#4a200c", "#a8541c", "#e8962e", "#ffd27a", "#123818", "#2f7a2a", "#6cb83a", "#c8f070"],
            "height": 112,
            "width": 1,
            "sway": 1,
            "bands": 58,
            "debris": 24,
            "dust_n": 40,
            "lightning": 1,
            "funnel_glow": 1,
            "seed": 4
        }"##,
        steps: &[("width", Step::Num(0.05)), ("sway", Step::Num(0.05)), ("lightning", Step::Num(0.05))],
        controls: &[
            Control { key: "height", label: "Height", group: "Funnel", help: "How tall the funnel stands.", kind: ControlKind::Num { min: 60.0, max: 140.0, step: 1.0 } },
            Control { key: "width", label: "Width", group: "Funnel", help: "How wide the funnel is, flare included.", kind: ControlKind::Num { min: 0.5, max: 1.1, step: 0.05 } },
            Control { key: "sway", label: "Snaking", group: "Funnel", help: "How far the funnel snakes from side to side.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control { key: "bands", label: "Wind bands", group: "Funnel", help: "Streaks of wind wrapped round the funnel.", kind: ControlKind::Count { min: 10, max: 100 } },
            Control { key: "palette", label: "Wind colours", group: "Funnel", help: "Ramp of the wind, dark to bright.", kind: ControlKind::Palette },
            Control { key: "lightning", label: "Lightning", group: "Funnel", help: "How strongly the crown flickers with lightning.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("funnel_glow", "Funnel"),
            Control { key: "debris", label: "Debris", group: "Debris", help: "Leaves, twigs and pebbles whirling round it.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "leaves", label: "Leaf colours", group: "Debris", help: "Autumn and green leaf ramps, four colours each.", kind: ControlKind::Palette },
            Control { key: "dust_n", label: "Dust", group: "Dust", help: "Dust boiling round the foot.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "dust", label: "Dust colours", group: "Dust", help: "Ramp of the dust at the foot.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const SY: f64 = 0.28;

// the funnel's size and shape
// the funnel's axis (the main wave: amplitude, wave number, base, gain; the second: amplitude, offset, wave number)
// and its radius (base, body and curve, flare: size, where it starts, curve)
const AX_MAIN: [f64; 4] = [8.5, 2.6, 0.2, 0.8];
const AX_SIDE: [f64; 3] = [3.0, 1.3, 4.5];
const RAD_BASE: f64 = 3.0;
const RAD_BODY: [f64; 2] = [20.0, 1.5];
const RAD_FLARE: [f64; 3] = [17.0, 0.78, 2.0];
// the wind bands: how far past the funnel they run, how high they stop
const BAND_RAD: [f64; 2] = [1.0, 1.1];
const BAND_TOP: f64 = 0.97;
// the crown: how far above the funnel, its two soft blobs (width, height, drop; then sideways, drop, width, height),
// its strokes (radius, thickness, lift, how much shorter ones sink)
const CROWN_Y: f64 = -3.0;
const CROWN_A: [f64; 3] = [0.85, 6.0, 1.0];
const CROWN_B: [f64; 4] = [-4.0, -3.0, 0.6, 3.5];
const CROWN_RR: [f64; 2] = [0.4, 1.15];
const CROWN_TH: [f64; 2] = [3.2, 6.0];
const CROWN_LIFT: [f64; 2] = [-4.0, 3.0];
const CROWN_SINK: f64 = 5.0;
// the lightning's bolt, from and to either side of the crown, how jagged and how deep
const BOLT_FROM: [f64; 2] = [-18.0, -6.0];
const BOLT_TO: [f64; 2] = [16.0, 2.0];
const BOLT_JAG: f64 = 0.3;
const BOLT_DEPTH: f64 = 3.0;
// the pale column along the funnel (from and to, as a share of its height; radius, strength) and the pool at its foot
// (height, radius, strength): light with no pixels of its own, at the funnel's glow
const COLUMN: [f64; 4] = [0.1, 0.9, 26.0, 0.08];
const POOL: [f64; 3] = [-2.0, 30.0, 0.12];
// the pixels that can sit within one block of the halo's cells: a band's head, the lit crown and the bolt
const HEAD_PX: f64 = 0.15;
const CROWN_PX: f64 = 600.0;
// the debris: where it starts and ends up the funnel, how far out it can be flung (as it spirals in, from the funnel
// as it flares: base, fling, padding) and how far up it is flung, and the leaves, twigs and stones
const DEB_U: [f64; 2] = [0.03, 0.98];
const DEB_POW: f64 = 0.85;
const DEB_CAP: f64 = 68.0;
const DEB_OUT: [f64; 2] = [1.12, 1.1];
const DEB_PAD: [f64; 2] = [2.0, 7.0];
const DEB_FAR: [f64; 2] = [26.0, 44.0];
const DEB_FLING: f64 = 8.0;
const LEAF_LEN: [f64; 2] = [6.0, 9.0];
const TWIG: f64 = 2.5;
const ROCK: [f64; 2] = [1.6, 2.6];
// the skirt: how far out the dust starts, how far it spreads, how far it lifts, how big it is (and how it grows),
// how flat it is; the hopping grit (sideways speed, rise, gravity, sway), the scuffs swept round the floor
const SKIRT_R: [f64; 3] = [4.0, 14.0, 28.0];
const SKIRT_RISE: [f64; 2] = [4.0, 16.0];
const SKIRT_S: [f64; 2] = [3.0, 6.0];
const SKIRT_K: [f64; 2] = [0.6, 0.8];
const SKIRT_Y: f64 = -1.5;
const SKIRT_FLAT: f64 = 0.3;
const GRIT_VX: [f64; 2] = [25.0, 55.0];
const GRIT_VY: [f64; 2] = [40.0, 80.0];
const GRIT_G: f64 = 260.0;
const GRIT_SWAY: f64 = 2.0;
const GRIT_LIFE: f64 = 0.6;
const SCUFF_R: [f64; 2] = [12.0, 28.0];
const SCUFF_FLAT: f64 = 0.18;

// where the funnel's axis is at height u, in the phase of its snaking
fn axis(ph: f64, u: f64, sway: f64) -> f64 {
    (AX_MAIN[0] * js::sin(ph - AX_MAIN[1] * u) * (AX_MAIN[2] + AX_MAIN[3] * u) + AX_SIDE[0] * js::sin(2.0 * ph + AX_SIDE[1] - AX_SIDE[2] * u) * u) * sway
}
// how wide the funnel is at height u
fn radius(u: f64, fat: f64) -> f64 {
    (RAD_BASE + RAD_BODY[0] * js::pow(u, RAD_BODY[1]) + RAD_FLARE[0] * js::pow(smooth(RAD_FLARE[1], 1.0, u), RAD_FLARE[2])) * fat
}
// how far the axis strays either way, over the whole loop, at heights from `lo` to `hi`
fn axis_range(sway: f64, lo: f64, hi: f64) -> [f64; 2] {
    let (mut a, mut b) = (0.0f64, 0.0f64);
    for i in 0..720 {
        let ph = TAU * i as f64 / 720.0;
        for j in 0..=20 {
            let x = axis(ph, lo + (hi - lo) * j as f64 / 20.0, sway);
            a = a.min(x);
            b = b.max(x);
        }
    }
    [a, b]
}

// the funnel, bands, crown and debris round it wherever its axis goes, the dust at its foot, its light
fn extent(o: &Opts) -> Extent {
    let (fh, fat, sway) = (o.num("height"), o.num("width"), o.num("sway"));
    let (all, foot, top) = (axis_range(sway, 0.0, 1.0), axis_range(sway, 0.0, 0.0), axis_range(sway, 1.0, 1.0));
    let wide = |a: [f64; 2], r: f64| [a[0] - r, a[1] + r];
    let r1 = radius(1.0, fat);
    let y0 = -fh + CROWN_Y;
    let mut e = rect(wide(all, r1), [-fh.ceil() + 2.0, 0.0]).grow(1.0);
    let gl = o.num("funnel_glow");
    // wind bands, a white head on each
    if o.num("bands") > 0.0 {
        let (mut rb, mut up, mut down) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..=100 {
            let u = BAND_TOP * i as f64 / 100.0;
            let r = radius(u, fat) * BAND_RAD[1];
            rb = rb.max(r);
            up = up.min(-u * fh - r * SY);
            down = down.max(-u * fh + r * SY);
        }
        let seen = rect(wide(all, rb), [up, down]).grow(1.0);
        e = e.union(seen).union(halo_reach(seen, HEAD_PX * o.num("bands"), gl));
    }
    // the crown
    let rr = r1 * CROWN_RR[1];
    let lift = [CROWN_LIFT[0] - (1.0 - CROWN_RR[0] / CROWN_RR[1]) * CROWN_SINK, CROWN_LIFT[1]];
    let tt = js::max(1.0, js::round(CROWN_TH[1])) / 2.0;
    e = e.union(rect(wide(top, rr), [y0 + lift[0] - rr * SY - tt, y0 + lift[1] + rr * SY + tt]).grow(1.0));
    e = e.union(rect(wide(top, r1 * CROWN_A[0]), [y0 + CROWN_A[2] - CROWN_A[1], y0 + CROWN_A[2] + CROWN_A[1]]).grow(1.0));
    let b = wide([top[0] + CROWN_B[0], top[1] + CROWN_B[0]], r1 * CROWN_B[2]);
    e = e.union(rect(b, [y0 + CROWN_B[1] - CROWN_B[3], y0 + CROWN_B[1] + CROWN_B[3]]).grow(1.0));
    // debris, spiralling up and flung off the top
    if o.num("debris") > 0.0 {
        let (mut far, mut up) = (0.0f64, 0.0f64);
        for i in 0..=100 {
            let q = i as f64 / 100.0;
            let u = lerp(DEB_U[0], DEB_U[1], js::pow(q, DEB_POW));
            let fling = smooth(RAD_FLARE[1], 1.0, q);
            let out = js::min(DEB_CAP, radius(u, fat) * (DEB_OUT[0] + fling * DEB_OUT[1]) + DEB_PAD[1]);
            let reach = out.max(DEB_FAR[1]);
            far = far.max(reach);
            up = up.min(-u * fh - reach * SY - fling * DEB_FLING);
        }
        let bit = leaf_reach(LEAF_LEN[1]).max(TWIG + 1.5).max(rock_r(ROCK[1]));
        e = e.union(rect(wide(all, far), [up, -1.0]).grow(bit));
    }
    // the skirt's dust, the grit, the scuffs
    if o.num("dust_n") > 0.0 {
        let (mut r, mut up, mut down) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..=100 {
            let k = i as f64 / 100.0;
            let rk = SKIRT_R[0] + k * SKIRT_R[2];
            let s = SKIRT_S[1] * (SKIRT_K[0] + SKIRT_K[1] * k);
            r = r.max(rk + s);
            up = up.min(SKIRT_Y - k * SKIRT_RISE[1] - rk * SKIRT_FLAT - s);
            down = down.max(SKIRT_Y - k * SKIRT_RISE[0] + rk * SKIRT_FLAT + s * 1.2);
        }
        e = e.union(rect(wide(foot, r), [up, down]));
    }
    let hop = SKIRT_R[0] + GRIT_VX[1] * GRIT_LIFE;
    e = e.union(rect(wide(foot, hop), [-GRIT_SWAY - GRIT_VY[1] * GRIT_VY[1] / (4.0 * GRIT_G), 0.0]).grow(0.5));
    e = e.union(rect(wide(foot, SCUFF_R[1]), [0.5 - SCUFF_R[1] * SCUFF_FLAT, 0.5 + SCUFF_R[1] * SCUFF_FLAT]).grow(0.5));
    // light: the pale column, the pool at its foot, the crown's lightning
    e = e.union(rect(all, [-fh * COLUMN[1], -fh * COLUMN[0]]).plus(glow_reach(0.0, 0.0, COLUMN[2], COLUMN[3] * gl)));
    e = e.union(rect(foot, [POOL[0]; 2]).plus(glow_reach(0.0, 0.0, POOL[1], POOL[2] * gl)));
    let lightning = o.num("lightning");
    if lightning > 0.0 {
        let len = js::hypot(BOLT_TO[0] - BOLT_FROM[0], BOLT_TO[1] - BOLT_FROM[1]);
        let dev = (0..BOLT_DEPTH as usize).map(|d| BOLT_JAG * len * js::pow(0.5 + BOLT_JAG, d as f64)).sum::<f64>();
        let bolt = rect([top[0] + BOLT_FROM[0] - dev, top[1] + BOLT_TO[0] + dev], [-fh + BOLT_FROM[1] - dev, -fh + BOLT_TO[1] + dev]).grow(1.0);
        // the crown it lights, and the bolt
        let lit = bolt.union(rect(wide(top, rr), [y0 + lift[0] - rr * SY - tt, y0 + lift[1] + rr * SY + tt]).grow(1.0));
        e = e.union(bolt).union(halo_reach(lit, CROWN_PX, gl * lightning.min(1.0)));
    }
    e
}
// the funnel at time t: its axis snakes (a wave running up it), its radius flares at the top
#[derive(Clone, Copy)]
struct Geo {
    fh: f64,
    ph: f64,
    fat: f64,
    sway: f64,
    bands: usize,
    bits: usize,
    dust: usize,
    lightning: f64,
    glow: f64,
}
impl Geo {
    fn ax(&self, u: f64) -> f64 {
        axis(self.ph, u, self.sway)
    }
    fn rad(&self, u: f64) -> f64 {
        radius(u, self.fat)
    }
}
fn geo(o: &Opts, t: f64) -> Geo {
    Geo {
        fh: o.num("height"),
        ph: (TAU * t) / DUR,
        fat: o.num("width"),
        sway: o.num("sway"),
        bands: o.num("bands") as usize,
        bits: o.num("debris") as usize,
        dust: o.num("dust_n") as usize,
        lightning: o.num("lightning"),
        glow: o.num("funnel_glow"),
    }
}

// the body: a translucent column
fn body(p: &mut Painter, c: &[u32], dst: &[u32], g: Geo, t: f64, seed: f64) {
    let fh = g.fh;
    let mut y = -fh.ceil() + 2.0;
    while y <= 0.0 {
        let u = -y / fh;
        let cx = g.ax(u);
        let r = g.rad(u);
        let k = 2.0 + if rand!(y, seed) < 0.35 { 1.0 } else { 0.0 };
        let rot = (TAU * k * t) / DUR;
        let fade = js::min(1.0, u * 8.0 + 0.25) * (1.0 - smooth(0.9, 1.02, u));
        let mut x = (cx - r).floor();
        let x1 = (cx + r).ceil();
        while x <= x1 {
            let cc = (x + 0.5 - cx) / r;
            if cc.abs() > 1.0 {
                x += 1.0;
                continue;
            }
            let n = tile_noise(((js::acos(cc) + rot) * 6.0) / TAU, y * 0.34, 6.0, 0.0, seed);
            let v = -cc * 0.55 + 0.15 + n * 0.55;
            let mut col = if v > 0.6 {
                c[6]
            } else if v > 0.28 {
                c[5]
            } else if v > -0.05 {
                c[4]
            } else if v > -0.4 {
                c[3]
            } else {
                c[2]
            };
            if u < 0.3 {
                col = mix(col, dst[if v > 0.3 { 3 } else if v > -0.2 { 2 } else { 1 }], 0.7 * (1.0 - u / 0.3));
            }
            p.blend(x, y, col, (0.14 + 0.36 * (1.0 - cc * cc).sqrt()) * fade);
            x += 1.0;
        }
        y += 1.0;
    }
}

// wind bands: 1 px streaks wrapped round the funnel
fn bands(p: &mut Painter, c: &[u32], g: Geo, t: f64, seed: f64, back: bool) {
    let fh = g.fh;
    for j in 0..g.bands {
        let r = rng!(seed, j);
        let u = (j as f64 + r.range(0.1, 0.9)) / g.bands as f64;
        let k_ = r.int(2.0, 4.0);
        let span = r.range(0.7, 2.1);
        let lvl = r.next();
        let cx = g.ax(u);
        let rad = g.rad(u) * r.range(BAND_RAD[0], BAND_RAD[1]);
        let y0 = -u * fh;
        let head = r.range(0.0, TAU) + (TAU * k_ * t) / DUR;
        if u > BAND_TOP {
            continue;
        }
        let mut s = 0.0;
        while s <= span {
            let th = head - s;
            let sn = js::sin(th);
            if (sn > 0.0) != back {
                let k = s / span;
                let x = cx + rad * js::cos(th);
                let y = y0 + rad * SY * sn;
                let lit = js::cos(th) < 0.2;
                let mut i: i64 = if lvl < 0.18 {
                    2
                } else if k < 0.15 && lvl > 0.55 {
                    7
                } else if k < 0.45 {
                    if lit {
                        6
                    } else {
                        5
                    }
                } else if lit {
                    5
                } else {
                    4
                };
                if back {
                    i = std::cmp::max(1, i - 2);
                }
                // only a band's white head throws light
                p.glowing(0.0, |p| {
                    if k < 0.5 {
                        p.dot(x, y, c[i as usize], 1.0);
                    } else {
                        p.blend(x, y, c[i as usize], 2.0 * (1.0 - k));
                    }
                });
            }
            s += 0.5 / js::max(2.0, rad);
        }
        if !back && lvl > 0.6 && js::sin(head) > 0.0 {
            let hx = cx + rad * js::cos(head);
            let hy = y0 + rad * SY * js::sin(head);
            p.dot(hx, hy, WHITE, 1.0);
        }
    }
}

// a soft flattened puff: rx wide, ry tall, blended
#[allow(clippy::too_many_arguments)]
fn blob(p: &mut Painter, cx: f64, cy: f64, rx: f64, ry: f64, c: u32, a: f64) {
    let mut y = (cy - ry).floor();
    while y <= (cy + ry).ceil() {
        let mut x = (cx - rx).floor();
        while x <= (cx + rx).ceil() {
            let dx = (x + 0.5 - cx) / rx;
            let dy = (y + 0.5 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                p.blend(x, y, c, a);
            }
            x += 1.0;
        }
        y += 1.0;
    }
}

// the flared top
#[allow(clippy::too_many_arguments)]
fn crown(p: &mut Painter, c: &[u32], g: Geo, t: f64, seed: f64, back: bool, flash: f64) {
    let fh = g.fh;
    let cx = g.ax(1.0);
    let r = g.rad(1.0);
    let l = |col: u32| mix(col, c[7], flash * 0.6);
    let y0 = -fh + CROWN_Y;
    if back {
        blob(p, cx, y0 + CROWN_A[2], r * CROWN_A[0], CROWN_A[1], c[1], 0.6);
        blob(p, cx + CROWN_B[0], y0 + CROWN_B[1], r * CROWN_B[2], CROWN_B[3], l(c[3]), 0.45);
    }
    for j in 0..16 {
        let rg = rng!(seed, j);
        let rr = r * rg.range(CROWN_RR[0], CROWN_RR[1]);
        let k_ = rg.int(1.0, 2.0);
        let span = rg.range(1.4, 2.8);
        let head = rg.range(0.0, TAU) + (TAU * k_ * t) / DUR;
        let th0 = rg.range(CROWN_TH[0], CROWN_TH[1]);
        let lift = rg.range(CROWN_LIFT[0], CROWN_LIFT[1]) - (1.0 - rr / (r * CROWN_RR[1])) * CROWN_SINK;
        let mut s2 = 0.0;
        while s2 <= span {
            let th = head - s2;
            let sn = js::sin(th);
            if (sn > 0.0) != back {
                let k = s2 / span;
                let th2 = th0 * js::sin(PI * js::pow(1.0 - k, 0.7));
                let x = cx + rr * js::cos(th);
                let y = y0 + lift + rr * SY * sn;
                let tt = js::max(1.0, js::round(th2));
                let d = if back { 1 } else { 0 };
                let lit = js::cos(th) < 0.3;
                let mut i = 0.0;
                while i < tt {
                    let col = if i == 0.0 {
                        l(c[(if lit { 6 } else { 5 }) - d])
                    } else if i == tt - 1.0 && tt > 2.0 {
                        c[1]
                    } else {
                        l(c[(if i == 1.0 { 4 } else { 3 }) - d])
                    };
                    p.blend(x, y - tt / 2.0 + i, col, (0.55 + 0.35 * (1.0 - k)) * (if back { 0.75 } else { 1.0 }));
                    i += 1.0;
                }
            }
            s2 += 0.6 / rr;
        }
    }
}

// leaves, twigs and pebbles spiralling up round it and flung off the top
#[allow(clippy::too_many_arguments)]
fn debris(p: &mut Painter, l: &[u32], g: Geo, t: f64, seed: f64, back: bool, s: &[u32]) {
    let fh = g.fh;
    cycle(t, DUR, g.bits, seed, |q: &Rng| q.range(1.3, 1.95), |age, life, r, _| {
        let k = age / life;
        let sk = r.range(0.15, 0.3);
        let q = clamp01((k - sk) / (1.0 - sk));
        let u = lerp(DEB_U[0], DEB_U[1], js::pow(q, DEB_POW));
        let th = r.range(0.0, TAU) + r.range(2.0, 3.2) * TAU * k;
        let sn = js::sin(th);
        if (sn > 0.0) == back {
            return;
        }
        let fling = smooth(RAD_FLARE[1], 1.0, q);
        let inward = 1.0 - smooth(0.0, sk, k);
        let far = r.range(DEB_FAR[0], DEB_FAR[1]);
        let rr = lerp(js::min(DEB_CAP, g.rad(u) * (DEB_OUT[0] + fling * DEB_OUT[1]) + r.range(DEB_PAD[0], DEB_PAD[1])), far, inward);
        let x = g.ax(u) + rr * js::cos(th);
        let y = js::min(-1.0, -u * fh + rr * SY * sn - fling * DEB_FLING);
        let a = js::min(1.0, k * 8.0) * (1.0 - smooth(0.85, 1.0, k));
        let kind = r.next();
        let spin = r.range(-14.0, 14.0) * age;
        let dk = if back { 1 } else { 0 };
        if kind < 0.62 {
            let o = if r.next() < 0.5 { 0 } else { 4 };
            let pal = [l[o], l[o + 1], l[o + 2 - dk], l[o + 3 - dk]];
            let len = r.range(LEAF_LEN[0], LEAF_LEN[1]);
            let wid = r.range(1.8, 2.6);
            let fl = age * r.range(5.0, 10.0);
            draw_leaf(p, x, y, len, wid, spin, fl, &pal, a);
        } else if kind < 0.8 {
            let ca = js::cos(spin) * TWIG;
            let sa = js::sin(spin) * TWIG;
            p.line(x - ca, y - sa, x + ca, y + sa, if back { l[0] } else { l[1] }, a);
            p.dot(x + ca, y + sa, l[2], a);
        } else {
            let sz = r.range(ROCK[0], ROCK[1]);
            let pts = stone_shape(r, Some(5.0));
            draw_rock(p, x, y, sz, spin, &pts, s, a, false);
        }
    });
}

// at its foot: dust boiling round and out, grit hopping, scuffs swept round the floor
fn skirt(p: &mut Painter, d: &[u32], g: Geo, t: f64, seed: f64, back: bool) {
    let cx0 = g.ax(0.0);
    cycle(t, DUR, g.dust, seed, |q: &Rng| q.range(0.7, 1.3), |age, life, r, _| {
        let k = age / life;
        let th = r.range(0.0, TAU) + r.range(5.0, 9.0) * age;
        let sn = js::sin(th);
        if (sn > 0.0) == back {
            return;
        }
        let rr = SKIRT_R[0] + k * r.range(SKIRT_R[1], SKIRT_R[2]);
        let x = cx0 + rr * js::cos(th);
        let y = SKIRT_Y - k * r.range(SKIRT_RISE[0], SKIRT_RISE[1]) + rr * SKIRT_FLAT * sn;
        let s = r.range(SKIRT_S[0], SKIRT_S[1]) * (SKIRT_K[0] + SKIRT_K[1] * k);
        let a = js::min(1.0, k * 6.0) * (1.0 - k) * 0.6;
        p.disc(x, y + s * 0.2, s, d[if back { 1 } else { 2 }], a);
        p.disc(x - s * 0.2, y - s * 0.3, s * 0.55, d[if back { 2 } else { 3 }], a * 0.8);
    });
    if back {
        return;
    }
    cycle(t, DUR, 16, seed + 7.0, |q: &Rng| q.range(0.35, 0.6), |age, life, r, _| {
        let th = r.range(0.0, TAU);
        let v = r.range(GRIT_VX[0], GRIT_VX[1]);
        let x = cx0 + js::cos(th) * (SKIRT_R[0] + v * age);
        let y = js::sin(th) * GRIT_SWAY - r.range(GRIT_VY[0], GRIT_VY[1]) * age + GRIT_G * age * age;
        if y < 0.5 {
            p.dot(x, js::min(0.0, y), if r.next() < 0.5 { d[3] } else { d[4] }, 1.0 - age / life);
        }
    });
    for j in 0..7 {
        let r = rng!(seed + 3.0, j);
        let rr = r.range(SCUFF_R[0], SCUFF_R[1]);
        let th0 = r.range(0.0, TAU) + (TAU * 3.0 * t) / DUR;
        let span = r.range(0.5, 1.1);
        let mut s = 0.0;
        while s < span {
            let th = th0 - s;
            p.dot(cx0 + rr * js::cos(th), 0.5 + rr * SCUFF_FLAT * js::sin(th), d[if s < span * 0.4 { 3 } else { 2 }], 1.0 - s / span);
            s += 0.6 / rr;
        }
    }
}

// once a loop the crown lights up from inside
fn flash_at(t: f64) -> f64 {
    let q = t / DUR;
    js::max(0.0, 1.0 - (q - 0.62).abs() / 0.025) + 0.6 * js::max(0.0, 1.0 - (q - 0.69).abs() / 0.015)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let d = fit(&o.ramp("dust"), 5);
    let g = geo(o, t);
    let f = flash_at(t) * g.lightning;
    let seed = o.num("seed");
    skirt(p, &d, g, t, seed * 5.0 + 1.0, true);
    p.glowing(g.glow * f.min(1.0), |p| crown(p, &c, g, t, seed * 7.0 + 2.0, true, f));
    p.glowing(g.glow, |p| bands(p, &c, g, t, seed * 3.0 + 5.0, true));
    debris(p, &fit(&o.ramp("leaves"), 8), g, t, seed * 11.0 + 3.0, true, &c);
    p.on(Layer::Base);
    body(p, &c, &d, g, t, seed);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let d = fit(&o.ramp("dust"), 5);
    let g = geo(o, t);
    let f = flash_at(t) * g.lightning;
    let cx = g.ax(1.0);
    let seed = o.num("seed");
    p.glowing(g.glow, |p| bands(p, &c, g, t, seed * 3.0 + 5.0, false));
    p.glowing(g.glow * f.min(1.0), |p| crown(p, &c, g, t, seed * 7.0 + 2.0, false, f));
    p.on(Layer::Front);
    skirt(p, &d, g, t, seed * 5.0 + 1.0, false);
    p.on(Layer::Base);
    debris(p, &fit(&o.ramp("leaves"), 8), g, t, seed * 11.0 + 3.0, false, &c);
    // light: a soft pale column, a cold pool at its foot, the crown's lightning
    p.glow_line(g.ax(COLUMN[0]), -g.fh * COLUMN[0], cx, -g.fh * COLUMN[1], COLUMN[2], c[5], COLUMN[3] * g.glow);
    p.glow(g.ax(0.0), POOL[0], POOL[1], d[3], POOL[2] * g.glow);
    if f > 0.05 {
        let r = rng!(seed, 99, (t / DUR * 7.0).floor());
        let path = bolt(&r, cx + BOLT_FROM[0], -g.fh + BOLT_FROM[1], cx + BOLT_TO[0], -g.fh + BOLT_TO[1], BOLT_JAG, BOLT_DEPTH);
        p.glowing(g.glow, |p| p.polyline(&path, if f > 0.6 { WHITE } else { c[7] }, js::min(1.0, f * 1.5)));
    }
}
