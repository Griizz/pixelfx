use super::lib_::{ring_fast, unlight};
use pixelfx::core::bounds::{box_reach, glow_reach, halo_reach, ray_reach, reach, rect};
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Void orb",
        desc: "A black orb hangs in the air, a pale rim crawling round it; a dark vortex winds into it, motes and streaks are pulled in, and light bends round its edge.",
        tags: &["shadow", "void", "orb", "vortex", "dark", "magic", "loop"],
        canvas: reach!(extent),
        duration: 3.2,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "arms": 3, "twist": 7, "spin": 2, "pulse": 1, "orb_glow": 1, "vortex_glow": 1, "lensing_glow": 1, "pulled_in_glow": 1, "stars": 7, "dust": 14, "motes": 30, "streaks": 9, "seed": 5 }"##,
        controls: &[
            Control { key: "arms", label: "Vortex arms", group: "Vortex", help: "Spiral arms winding into the orb.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "twist", label: "Vortex twist", group: "Vortex", help: "How tightly the arms wind.", kind: ControlKind::Num { min: 3.0, max: 12.0, step: 0.5 } },
            Control { key: "spin", label: "Spin per loop", group: "Vortex", help: "Turns the vortex makes each loop.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control::glow("vortex_glow", "Vortex"),
            Control { key: "pulse", label: "Gulp strength", group: "Orb", help: "How hard the orb flares as it gulps.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("orb_glow", "Orb"),
            Control { key: "stars", label: "Lensed stars", group: "Lensing", help: "Background lights bent round the orb's edge.", kind: ControlKind::Count { min: 0, max: 7 } },
            Control::glow("lensing_glow", "Lensing"),
            Control { key: "dust", label: "Dust", group: "Pulled in", help: "Dust drawn up off the floor into the orb.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "motes", label: "Motes", group: "Pulled in", help: "Motes swirling in along the arms.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "streaks", label: "Streaks", group: "Pulled in", help: "Long dotted streaks shot in from afar.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("pulled_in_glow", "Pulled in"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const Y: f64 = -62.0;
const R: f64 = 12.0;
const VR: f64 = 48.0;
const GAP: f64 = R + 9.0;
const E: f64 = R + 4.5;
const D: f64 = 3.2;
// two gulps a loop: the rim flares, the vortex brightens, a ring is drawn in
const GULPS: [f64; 2] = [0.2, 0.68];
// the glow on the floor under it: (y, radius, strength, more per gulp)
const BASE_GLOW: (f64, f64, f64, f64) = (-1.0, 52.0, 0.22, 0.1);
// the gulp ring: how far past the orb it starts
const RING: f64 = 2.0;
// the lit pixels that can sit within one block of the halo's cells: the vortex's, the orb's rim and ring, the lensed
// ring and images
const VORTEX_PX: f64 = 350.0;
const ORB_PX: f64 = 150.0;
const LENS_PX: f64 = 150.0;
// dust, a mote (its line), a streak (its dots) that are up at once, as pixels
const DUST_PX: f64 = 1.0;
const MOTE_PX: f64 = 6.0;
const STREAK_PX: f64 = 12.0;
// dust: how far from the middle it rises, where its path bends (a share of the start's x, a drop of 18 and up to 12 more),
// the angle it meets the orb at (least, most), the disc it kicks up (radius, growth, age it lasts to, y)
const DUST_X: f64 = 44.0;
const DUST_MID: (f64, f64, f64) = (0.2, 18.0, 12.0);
const DUST_ENTRY: (f64, f64) = (0.3, 1.0);
const DUST_DISC: (f64, f64, f64, f64) = (2.0, 6.0, 0.5, -1.5);
// motes: where they start from the orb (least, most)
const MOTE_R0: (f64, f64) = (30.0, 64.0);
// streaks: where they start (least, most), their length (at the start, more as they close in), the sine of the angle past
// which they are turned up (they never come from under the floor)
const STREAK_R0: (f64, f64) = (56.0, 74.0);
const STREAK_LEN: (f64, f64) = (2.0, 10.0);
const STREAK_SIN: f64 = 0.45;

// the glow on the floor, the vortex's grid, the lensed images, the dust, motes and streaks, the gulp's ring, and the
// light they throw
fn extent(o: &Opts) -> Extent {
    let (og, vg, lg, pg) = (o.num("orb_glow"), o.num("vortex_glow"), o.num("lensing_glow"), o.num("pulled_in_glow"));
    let centre = Extent::point(0.0, Y);
    let base = glow_reach(0.0, BASE_GLOW.0, BASE_GLOW.1, (BASE_GLOW.2 + BASE_GLOW.3 * GULPS.len() as f64 * o.num("pulse")) * og);
    // the vortex fills its table: cells from -VR to VR
    let vortex = rect([-VR, VR], [Y - VR, Y + VR]);
    let vortex = vortex.union(halo_reach(vortex, VORTEX_PX, vg));
    // lensing: the ring, and each source's far image, which sits at most where the source is farthest from the orb
    let far = SOURCES.iter().take(o.num("stars") as usize).map(|s| js::hypot(s.cx.abs() + s.rho, s.cy.abs() + s.rho * s.sy)).fold(0.0, f64::max);
    let image = (far + (far * far + 4.0 * E * E).sqrt()) / 2.0;
    let lensing = centre.grow(E.max(image) + 2.0);
    let lensing = lensing.union(halo_reach(lensing, LENS_PX, lg));
    // dust: a curve through points on the floor, over the orb's near side and up to the orb's rim
    let rim_y = [Y + R * js::cos(DUST_ENTRY.1), Y + R * js::cos(DUST_ENTRY.0)];
    let path = rect([-DUST_X, DUST_X], [(-DUST_MID.1 - DUST_MID.2).min(rim_y[0]), -1.0]);
    let dust = path.grow(1.0).union(reach(0.0, DUST_DISC.3, DUST_DISC.0 + DUST_DISC.2 * DUST_DISC.1).plus(rect([-DUST_X, DUST_X], [0.0; 2])));
    // motes spiral in from a ring; streaks come from the side and above, never from under the floor
    let motes = centre.grow(MOTE_R0.1 + 1.0);
    let s = js::asin(STREAK_SIN);
    let streaks = ray_reach(0.0, Y, [-(PI + s), s], STREAK_R0.1 + STREAK_LEN.0, 1.0);
    // half of the dust, motes and streaks that are up at once sit in one block
    let up = |n: f64, life: f64, px: f64| n * life / D * px;
    let pulled = (up(o.num("dust"), 2.0, DUST_PX) + up(o.num("motes"), 1.45, MOTE_PX) + up(o.num("streaks"), 0.42, STREAK_PX)) * 0.5;
    let pulled_in = halo_reach(dust.union(motes).union(streaks), pulled, pg);
    let ring = centre.grow(R + RING + (VR - R) + 1.0);
    let orb = box_reach(-R - 1.0, Y - R - 1.0, R + 1.0, Y + R + 1.0);
    let orb = ring.union(orb).union(halo_reach(ring, ORB_PX, og * (1.0 + 0.3 * o.num("pulse"))));
    base.union(vortex).union(lensing).union(dust).union(motes).union(streaks).union(pulled_in).union(orb)
}
fn wrap1(x: f64) -> f64 {
    x - x.floor()
}
fn gulp(t: f64) -> f64 {
    GULPS.iter().fold(0.0, |s, &g| s + js::exp(-js::pow(((wrap1(t / D - g + 0.5) - 0.5) * D) / 0.07, 2.0)))
}

struct Source {
    cx: f64,
    cy: f64,
    rho: f64,
    n: f64,
    ph: f64,
    s: f64,
    sy: f64,
}
const SOURCES: [Source; 7] = [
    Source { cx: 0.0, cy: 0.0, rho: 6.0, n: 1.0, ph: 0.0, s: 2.6, sy: 0.75 },
    Source { cx: 1.0, cy: -1.0, rho: 8.0, n: -1.0, ph: 2.2, s: 2.0, sy: 0.6 },
    Source { cx: 18.0, cy: -6.0, rho: 24.0, n: 1.0, ph: 0.4, s: 2.4, sy: 0.7 },
    Source { cx: -26.0, cy: 10.0, rho: 30.0, n: 1.0, ph: 2.6, s: 2.0, sy: 0.55 },
    Source { cx: 8.0, cy: 22.0, rho: 20.0, n: 2.0, ph: 4.1, s: 1.6, sy: 0.8 },
    Source { cx: -12.0, cy: -26.0, rho: 34.0, n: 1.0, ph: 5.3, s: 1.8, sy: 0.6 },
    Source { cx: 34.0, cy: 18.0, rho: 16.0, n: 2.0, ph: 1.2, s: 1.4, sy: 0.9 },
];

// tables round the orb, built once (JS Float32Arrays): radius, angle, log radius, turbulence
struct Tab {
    n: usize,
    r: Vec<f32>,
    th: Vec<f32>,
    ln: Vec<f32>,
    nz: Vec<f32>,
}
static TAB: LazyLock<Tab> = LazyLock::new(|| {
    let n = (VR * 2.0) as usize;
    let nn = n * n;
    let mut r = vec![0f32; nn];
    let mut th = vec![0f32; nn];
    let mut ln = vec![0f32; nn];
    let mut nz = vec![0f32; nn];
    for j in 0..n {
        for i in 0..n {
            let x = i as f64 - VR + 0.5;
            let y = j as f64 - VR + 0.5;
            let k = j * n + i;
            let a = js::atan2(y, x);
            let d = js::hypot(x, y);
            let l = js::log(js::max(1.0, d));
            r[k] = d as f32;
            th[k] = a as f32;
            ln[k] = l as f32;
            nz[k] = fbm(js::cos(a) * 2.5 + l * 2.4, js::sin(a) * 2.5 + l * 2.4, 17.0, 3.0) as f32;
        }
    }
    Tab { n, r, th, ln, nz }
});

// the vortex: dashes and edges of light and a dark veil that throws none (call it inside a `glowing`)
fn vortex(p: &mut Painter, c: &[u32], t: f64, g: f64, arms: f64, twist: f64, wind: f64) {
    let tb = &*TAB;
    let n = tb.n;
    let wf = (TAU * 12.0) / D;
    for j in 0..n {
        for i in 0..n {
            let k = j * n + i;
            let r = tb.r[k] as f64;
            if r < GAP || r > VR {
                continue;
            }
            let (th, ln, nz) = (tb.th[k] as f64, tb.ln[k] as f64, tb.nz[k] as f64);
            let env = smooth(VR, VR * 0.42, r) * smooth(GAP, GAP + 4.0, r);
            let ph = arms * th + twist * ln + wind * t + nz * 2.6;
            let cs = js::cos(ph);
            let a = (0.5 + 0.5 * cs) * env * (1.0 + 0.4 * g);
            if a < 0.16 {
                continue;
            }
            let x = i as f64 - VR + 0.5;
            let y = Y + j as f64 - VR + 0.5;
            let hot = 1.0 - smooth(GAP, GAP + 16.0, r);
            let fil = js::cos(12.0 * th + 28.0 * ln + wf * t + nz * 1.6);
            // streams break into dashes that run inward with them
            let dash = js::cos(9.0 * ln * 2.2 + 2.2 * th + wf * 0.75 * t);
            if fil > 0.86 && a > 0.3 && dash > -0.55 {
                let col = if hot > 0.6 {
                    c[7]
                } else if (hot > 0.25 || fil > 0.97) && dash > 0.0 {
                    c[6]
                } else {
                    c[5]
                };
                p.px(x, y, col);
                continue;
            }
            // the arm's leading edge, where it turns into the light
            if a > 0.36 && a < 0.46 && js::sin(ph) > 0.0 {
                p.px(x, y, if hot > 0.4 { c[6] } else { c[4] });
                continue;
            }
            // the veil: translucent dark dust, denser in the arm's heart
            p.glowing(0.0, |p| p.blend(x, y, if a > 0.6 { c[3] } else { c[2] }, js::min(0.75, (a - 0.16) * 1.4)));
        }
    }
}

// what the orb's gravity does to light from behind it
fn lensing(p: &mut Painter, c: &[u32], t: f64, g: f64, stars: usize) {
    // the Einstein ring itself, faint, brightening as it gulps
    let st = 0.7 / E;
    let mut a = 0.0;
    while a < TAU {
        let f = 0.5 + 0.5 * js::cos(5.0 * a - (TAU * 2.0 * t) / D) + 0.5 * g;
        p.px(js::cos(a) * E, Y + js::sin(a) * E, if f > 0.85 { c[5] } else if f > 0.45 { c[4] } else { c[3] });
        a += st;
    }
    for s in SOURCES.iter().take(stars) {
        let q = (TAU * s.n * t) / D + s.ph;
        let sx = s.cx + s.rho * js::cos(q);
        let sy = s.cy + s.rho * js::sin(q) * s.sy;
        let b = js::max(0.3, js::hypot(sx, sy));
        let al = js::atan2(sy, sx);
        let root = (b * b + 4.0 * E * E).sqrt();
        let images = [[(b + root) / 2.0, al, 1.0], [(root - b) / 2.0, al + PI, 0.55]];
        for [r, a0, w] in images {
            if r < R + 1.5 {
                continue;
            }
            let mag = (r / b) * w;
            let hw = js::min(PI, (s.s * 1.6) / (2.0 * b));
            let step = 0.6 / r;
            let mut a = a0 - hw;
            while a <= a0 + hw + 1e-6 {
                let u = if hw > 0.0 { (a - a0).abs() / hw } else { 0.0 };
                let x = js::cos(a) * r;
                let y = Y + js::sin(a) * r;
                p.dot(x, y, if u < 0.3 && mag > 0.8 { WHITE } else if u < 0.65 { c[7] } else { c[5] }, js::min(1.0, mag * 1.4) * (1.15 - u));
                if mag > 1.2 && u < 0.6 {
                    p.dot(x + js::cos(a), y + js::sin(a), c[6], 0.8);
                }
                a += step;
            }
        }
    }
}

// the orb: void black, a dull glint and a crescent of reflected light inside, and a pale rim crawling round; the rim
// and glint throw light (`glow`, more as it gulps), the black none
fn orb(p: &mut Painter, c: &[u32], t: f64, g: f64, glow: f64) {
    let tone = |x: f64, y: f64| -> u32 {
        let dx = x;
        let dy = y - Y;
        let d = (dx * dx + dy * dy).sqrt();
        if d > R + 0.5 {
            return 0;
        }
        let a = js::atan2(dy, dx);
        if d > R - 0.6 {
            let f = 0.5 * js::cos(3.0 * a - (TAU * 2.0 * t) / D) + 0.3 * js::cos(7.0 * a + (TAU * 3.0 * t) / D + 1.0) + 0.25 * js::cos(13.0 * a - (TAU * 5.0 * t) / D + 2.0) + g;
            return if f > 0.5 {
                WHITE
            } else if f > 0.05 {
                c[6]
            } else if f > -0.4 {
                c[5]
            } else {
                c[4]
            };
        }
        if R - d < 1.4 && js::cos(a - 0.8) > 0.6 {
            return c[2];
        }
        if js::pow(dx + R * 0.42, 2.0) + js::pow(dy + R * 0.45, 2.0) < 1.6 {
            return c[3];
        }
        c[0]
    };
    let bx = (-R - 1.0, Y - R - 1.0, R + 1.0, Y + R + 1.0);
    p.glowing(glow * (1.0 + 0.3 * g), |p| {
        p.shade(bx.0, bx.1, bx.2, bx.3, |x, y, _| {
            let col = tone(x, y);
            if col == c[0] { 0 } else { col }
        })
    });
    p.shade(bx.0, bx.1, bx.2, bx.3, |x, y, _| {
        let col = tone(x, y);
        if col == c[0] { col } else { 0 }
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let g = gulp(t) * o.num("pulse");
    p.on(Layer::Base);
    // the light the orb pools on the floor has no drawn source of its own
    p.glow(0.0, BASE_GLOW.0, BASE_GLOW.1, c[4], (BASE_GLOW.2 + BASE_GLOW.3 * g) * o.num("orb_glow"));
    p.glowing(o.num("vortex_glow"), |p| vortex(p, &c, t, g, o.num("arms"), o.num("twist"), (TAU * o.num("spin")) / D));
    p.glowing(o.num("lensing_glow"), |p| lensing(p, &c, t, g, o.num("stars") as usize));
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let g = gulp(t) * o.num("pulse");
    let s = o.num("seed");
    let pg = o.num("pulled_in_glow");
    // dust drawn up off the floor, curving into the orb
    p.glowing(pg, |p| {
        cycle(t, D, o.num("dust") as usize, s + 2.0, |r: &Rng| r.range(1.6, 2.4), |age, l, r, _| {
            let x0 = r.range(-DUST_X, DUST_X);
            let u = js::pow(age / l, 1.7);
            let sg = js::sign(x0);
            let side = if sg != 0.0 && !sg.is_nan() { sg } else { 1.0 };
            let ea = PI / 2.0 + side * r.range(DUST_ENTRY.0, DUST_ENTRY.1);
            let ex = js::cos(ea) * R;
            let ey = Y + js::sin(ea) * R;
            let mx = x0 * DUST_MID.0;
            let my = -DUST_MID.1 - r.range(0.0, DUST_MID.2);
            let x = (1.0 - u) * (1.0 - u) * x0 + 2.0 * (1.0 - u) * u * mx + u * u * ex;
            let y = -((1.0 - u) * (1.0 - u)) + 2.0 * (1.0 - u) * u * my + u * u * ey;
            if age < DUST_DISC.2 {
                p.glowing(0.0, |p| p.disc(x0, DUST_DISC.3, DUST_DISC.0 + age * DUST_DISC.1, c[3], 0.4 * (1.0 - age / DUST_DISC.2)));
            }
            p.dot(x, y, if u > 0.6 { c[7] } else if u > 0.25 { c[6] } else { c[5] }, js::min(1.0, age * 4.0));
        });
        // motes swirl in along the arms, faster as they fall, and spark on the rim where they're swallowed
        cycle(t, D, o.num("motes") as usize, s, |r: &Rng| r.range(1.1, 1.8), |age, l, r, _| {
            let mut th0 = r.range(0.0, TAU);
            if js::sin(th0) > 0.75 {
                th0 = -th0;
            }
            let r0 = r.range(MOTE_R0.0, MOTE_R0.1);
            let sw = r.range(1.4, 2.6);
            let col = r.pick(&[WHITE, c[7], c[6], c[6], c[5]]);
            let pos = |aa: f64| -> [f64; 3] {
                let u = clamp01(aa / l);
                let k = js::pow(u, 1.8);
                let rr = R + 1.0 + (r0 - R - 1.0) * (1.0 - k);
                let th = th0 - sw * (k + 0.5 * u);
                [js::cos(th) * rr, Y + js::sin(th) * rr, rr]
            };
            let [x, y, rr] = pos(age);
            let [tx, ty, _] = pos(age - 0.05);
            let a = js::min(1.0, age * 5.0);
            if rr < R + 3.0 {
                p.px(x, y, WHITE);
                return;
            }
            p.line(tx, ty, (tx + x) / 2.0, (ty + y) / 2.0, c[4], a * 0.8);
            p.line((tx + x) / 2.0, (ty + y) / 2.0, x, y, col, a);
        });
        // streaks: long dotted lines shot in from further out, white at the head (never from under the floor)
        cycle(t, D, o.num("streaks") as usize, s + 1.0, 0.42, |age, l, r, _| {
            let mut th = r.range(0.0, TAU);
            if js::sin(th) > STREAK_SIN {
                th = -th;
            }
            let r0 = r.range(STREAK_R0.0, STREAK_R0.1);
            let u = age / l;
            let k = (js::exp(3.0 * u) - 1.0) / (js::exp(3.0) - 1.0);
            let rr = r0 - (r0 - R - 1.0) * k;
            let len = STREAK_LEN.0 + STREAK_LEN.1 * k;
            let ca = js::cos(th);
            let sa = js::sin(th);
            let mut d = 0.0;
            while d <= len {
                p.dot(ca * (rr + d), Y + sa * (rr + d), if d < 1.0 { WHITE } else if d < len * 0.5 { c[6] } else { c[4] }, if d < len * 0.5 { 1.0 } else { 1.2 - d / len });
                d += 0.5;
            }
        });
    });
    // a gulp draws a faint ring in after it
    let og = o.num("orb_glow");
    p.glowing(og, |p| {
        for gp in GULPS {
            let u = wrap1(t / D - gp) / (0.4 / D);
            if u >= 1.0 {
                continue;
            }
            let rr = R + RING + (VR - R) * (1.0 - ease::in_quad(u));
            ring_fast(p, 0.0, Y, rr, 1.0, c[4], 0.35 * (1.0 - u));
        }
    });
    orb(p, &c, t, g, og);
    unlight(p, -R, Y - R, R, Y + R, |x, y| x * x + js::pow(y - Y, 2.0) < js::pow(R - 0.6, 2.0), 0.0);
}
