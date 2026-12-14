use super::lib_::{shadow, shift, Cells, Grid};
use pixelfx::core::bounds::{halo_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Eyeball",
        desc: "A bloodshot eyeball floats in its fleshy lids: its glowing iris snaps from one look to the next, it blinks, and its nerve sways behind it as it bobs.",
        tags: &["critter", "eyeball", "eye", "monster", "spooky", "float", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#2a1420", "#6a3040", "#b07078", "#dcbcb4", "#f4e9de", "#ffffff"],
            "flesh": ["#1e0c16", "#4a1a2c", "#7c2c40", "#b04a58", "#e07a80"],
            "iris": ["#0c2a14", "#1f6a2a", "#3fae3a", "#9be05a", "#e8ffb0"],
            "hover": 48,
            "bob": 3,
            "irisSize": 6.4,
            "pupil": 2,
            "veins": 7,
            "motes": 8,
            "iris_glow": 1,
            "motes_glow": 1,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "hover", label: "Hover height", group: "Body", help: "How high it floats above the floor.", kind: ControlKind::Num { min: 10.0, max: 76.0, step: 1.0 } },
            Control { key: "bob", label: "Bobbing", group: "Body", help: "How far it bobs up and down.", kind: ControlKind::Num { min: 0.0, max: 8.0, step: 0.5 } },
            Control { key: "veins", label: "Veins", group: "Body", help: "Bloodshot threads creeping in from the rim.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "irisSize", label: "Iris size", group: "Iris", help: "Radius of the iris.", kind: ControlKind::Num { min: 4.0, max: 9.0, step: 0.2 } },
            Control { key: "pupil", label: "Pupil size", group: "Iris", help: "Radius of the pupil.", kind: ControlKind::Num { min: 1.0, max: 4.0, step: 0.1 } },
            Control::glow("iris_glow", "Iris"),
            Control { key: "motes", label: "Orbiting motes", group: "Motes", help: "Green motes wheeling round the eye.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("motes_glow", "Motes"),
            Control { key: "palette", label: "Eyeball palette", group: "Colour", help: "Eyeball colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "flesh", label: "Flesh palette", group: "Colour", help: "Eyelid and nerve colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "iris", label: "Iris palette", group: "Colour", help: "Iris and glow colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 3.2;
const R: f64 = 13.0;
const EYE_CELLS: Cells = Cells::new(-18.0, -18.0, 36, 38);
const NERVE_CELLS: Cells = Cells::new(-20.0, -70.0, 40, 64);
// the eye sways SWAY_X side to side; the nerve hangs NERVE_LEN from NERVE_DROP above the eye's bottom, swinging
// NERVE_SWAY, NERVE_R thick at the root
const SWAY_X: f64 = 1.5;
const NERVE_LEN: f64 = 20.0;
const NERVE_DROP: f64 = 2.0;
const NERVE_SWAY: f64 = 2.6;
const NERVE_R: f64 = 2.0;
// the motes orbit up to MOTE_ORBIT across and MOTE_RISE up and down of the eye, and put up to MOTE_PX pixels each in one
// block of the halo's cells; the glows on the floor under it span +-BACK_SPAN
const MOTE_ORBIT: f64 = 25.0;
const MOTE_RISE: f64 = 8.5;
const MOTE_PX: f64 = 8.0;
const BACK_GLOW: f64 = 18.0;
const BACK_SPAN: f64 = 26.0;

// the eye, the light of its iris and the circling motes, and the nerve along the bob; the glows on the floor under it
fn extent(o: &Opts) -> Extent {
    let (hover, bob) = (o.num("hover"), o.num("bob"));
    let y = [-hover - bob, -hover + bob];
    let x = [-SWAY_X, SWAY_X];
    let iris = o.num("irisSize");
    let eye = sweep(EYE_CELLS.extent(), x, y);
    let eye = eye.union(halo_reach(eye, PI * iris * iris, o.num("iris_glow")));
    let motes = sweep(rect([MOTE_ORBIT, MOTE_ORBIT], [MOTE_RISE, MOTE_RISE]).grow(1.0), x, y);
    let eye = eye.union(motes).union(halo_reach(motes, MOTE_PX * o.num("motes"), o.num("motes_glow")));
    let sw = NERVE_SWAY + SWAY_X + 1.0;
    let nerve = rect([-sw, sw], [y[0] + R - NERVE_DROP, y[1] + R - NERVE_DROP + NERVE_LEN]).grow(NERVE_R + 2.0).intersect(NERVE_CELLS.extent());
    let back = rect([-BACK_SPAN - SWAY_X, BACK_SPAN + SWAY_X], [-1.0, -1.0]).grow(BACK_GLOW + 0.5);
    eye.union(nerve).union(back)
}
// where it looks: snaps between targets with a little overshoot, holds, snaps on
const LOOKS: [[f64; 3]; 6] = [[0.0, 0.0, 0.0], [0.55, 4.2, -1.2], [1.15, -4.4, 0.8], [1.95, 1.2, 3.4], [2.5, -2.0, -3.4], [3.0, 0.0, 0.0]];
fn look(t: f64) -> [f64; 2] {
    let n = LOOKS.len();
    let mut i = n - 1;
    while i > 0 && t < LOOKS[i][0] {
        i -= 1;
    }
    let [t0, x1, y1] = LOOKS[i];
    let [_, x0, y0] = LOOKS[(i + n - 1) % n];
    let u = ease::out_back_s(clamp01((t - t0) / 0.08), 2.2);
    [lerp(x0, x1, u), lerp(y0, y1, u)]
}
// the lids: open at rest, a quick blink before it looks down
fn lid(t: f64) -> f64 {
    if t > 1.74 && t < 1.92 {
        js::sin(PI * ((t - 1.74) / 0.18))
    } else {
        0.0
    }
}
struct At {
    x: f64,
    y: f64,
}
fn at(t: f64, hover: f64, bob: f64) -> At {
    let a = (t / D) * TAU;
    At { x: SWAY_X * js::sin(a), y: -hover - bob * js::sin(2.0 * a + 0.4) }
}

// veins: branching red threads creeping in from the rim, fixed to the eyeball's surface
fn veins(seed: f64, n: usize) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    let r = rng!(seed, 77);
    for i in 0..n {
        let mut a = (i as f64 / n as f64) * TAU + r.range(-0.3, 0.3);
        let mut d = R - 0.5;
        let mut pts = vec![[js::cos(a) * d, js::sin(a) * d]];
        for _ in 0..4 {
            a += r.range(-0.35, 0.35);
            d -= r.range(1.2, 2.1);
            pts.push([js::cos(a) * d, js::sin(a) * d]);
        }
        out.push(pts);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn eye(g: &mut Grid, c: &[u32], fl: &[u32], ir_c: &[u32], t: f64, seed: f64, ir: f64, pupil: f64, nv: usize) {
    let vein = hex("#c42a3a");
    g.clear();
    let [lx, ly] = look(t);
    let l = lid(t);
    let v = veins(seed, nv);
    let lit = |x: f64, y: f64, k: f64| js::hypot(-4.0 + (x + 4.0) / k, -4.5 + (y + 4.5) / k) <= R;
    // the sclera: a wet sphere lit from the top-left, pinker in its shadow
    g.shade(-R, -R, R, R, |x, y, _| {
        let d = js::hypot(x, y);
        if d > R {
            return 0;
        }
        if !(js::hypot(x + 2.0, y + 2.2) <= R) {
            return c[2];
        }
        if lit(x, y, 0.5) {
            c[5]
        } else if lit(x, y, 0.8) {
            c[4]
        } else {
            c[3]
        }
    });
    // veins ride the eyeball as it turns
    for pts in &v {
        let sh: Vec<[f64; 2]> = pts.iter().map(|&[x, y]| [x + lx * 0.35 * (1.0 - js::hypot(x, y) / R), y + ly * 0.35 * (1.0 - js::hypot(x, y) / R)]).collect();
        for k in 1..sh.len() {
            g.line(sh[k - 1][0], sh[k - 1][1], sh[k][0], sh[k][1], if k < 2 { vein } else { mix(vein, c[3], 0.45) }, 1.0);
        }
    }
    // the iris, foreshortened as it turns away, a dark ring, a green that brightens toward the pupil
    let fx = 1.0 - 0.32 * js::pow(lx.abs() / R, 1.4) * 3.0;
    let fy = 1.0 - 0.32 * js::pow(ly.abs() / R, 1.4) * 3.0;
    let pr = pupil + 0.4 * js::sin((t / D) * TAU * 2.0);
    g.shade(lx - ir - 1.0, ly - ir - 1.0, lx + ir + 1.0, ly + ir + 1.0, |x, y, o| {
        let dx = (x - lx) / (ir * fx);
        let dy = (y - ly) / (ir * fy);
        let d = js::hypot(dx, dy);
        if d > 1.0 || js::hypot(x, y) > R - 0.5 {
            return 0;
        }
        let pd = js::hypot((x - lx) / fx, (y - ly) / fy);
        if pd < pr {
            return c[0];
        }
        o.t = 1.0;
        if d > 0.86 {
            return ir_c[0];
        }
        let ang = js::atan2(dy, dx);
        let streak = js::sin(ang * 9.0 + d * 4.0) > 0.5;
        if d < 0.5 {
            return if streak { ir_c[4] } else { ir_c[3] };
        }
        if d < 0.7 {
            return if streak { ir_c[3] } else { ir_c[2] };
        }
        if streak {
            ir_c[2]
        } else {
            ir_c[1]
        }
    });
    // a fixed glint from the light, whichever way it looks
    if l < 0.5 {
        g.set(-4.0, -5.0, c[5], 1.0, 0.0);
        g.set(-3.0, -5.0, c[5], 1.0, 0.0);
        g.set(-4.0, -4.0, c[5], 1.0, 0.0);
        g.set(1.0, -2.0, c[5], 1.0, 0.0);
    }
    // the lids: fleshy shells over the top and bottom, the upper one sweeping down to blink
    let up = lerp(-R + 3.0, R * 0.42, l);
    let dn = lerp(R - 2.2, R * 0.42, l);
    let flit = |x: f64, y: f64, k: f64| js::hypot(-4.0 + (x + 4.0) / k, -5.0 + (y + 5.0) / k) <= R + 0.6;
    g.shade(-R - 1.0, -R - 1.0, R + 1.0, R + 1.0, |x, y, _| {
        let d = js::hypot(x, y);
        if d > R + 0.6 {
            return 0;
        }
        let ue = up + 1.8 * js::pow(x / R, 2.0);
        let de = dn - 1.4 * js::pow(x / R, 2.0);
        let tone = if !(js::hypot(x + 2.0, y + 2.2) <= R + 0.6) {
            fl[1]
        } else if flit(x, y, 0.55) {
            fl[4]
        } else if flit(x, y, 0.85) {
            fl[3]
        } else {
            fl[2]
        };
        if y < ue {
            return if y > ue - 1.2 { fl[0] } else { tone };
        }
        if y > de {
            return if y < de + 1.1 {
                fl[0]
            } else if tone == fl[4] {
                fl[3]
            } else {
                tone
            };
        }
        0
    });
    g.outline(c[0], 1.0);
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let hover = o.num("hover");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 6);
    let fl = fit(&o.ramp("flesh"), 5);
    let ic = fit(&o.ramp("iris"), 5);
    let (bob, ig, mg, mn) = (o.num("bob"), o.num("iris_glow"), o.num("motes_glow"), o.num("motes") as usize);
    let s = at(t, hover, bob);
    // the optic nerve hangs from the back, trailing the bob a beat behind: one tube, lit down its left side
    let mut ng = NERVE_CELLS.grid();
    let mut sv = 0.0;
    while sv <= NERVE_LEN {
        let b = at(t - sv * 0.035, hover, bob);
        let sw = NERVE_SWAY * js::pow(sv / NERVE_LEN, 1.3) * js::sin((t / D) * TAU * 2.0 - sv * 0.16);
        let r = lerp(NERVE_R, 0.6, sv / NERVE_LEN);
        let cx = b.x + 1.0 + sw;
        let cy = b.y + R - NERVE_DROP + sv;
        ng.shade(cx - r - 1.0, cy - 1.0, cx + r + 1.0, cy + 1.0, |x, y, _| {
            let v = (x - cx) / js::max(0.6, r);
            if v.abs() > 1.0 || (y - cy).abs() > 0.5 {
                return 0;
            }
            if v < -0.35 {
                fl[4]
            } else if v < 0.4 {
                fl[3]
            } else {
                fl[2]
            }
        });
        sv += 0.5;
    }
    ng.outline(fl[0], 1.0);
    ng.draw(p, 1.0, 0.0, 0.0);
    let mut g = EYE_CELLS.grid();
    eye(&mut g, &c, &fl, &ic, t, seed, o.num("irisSize"), o.num("pupil"), o.num("veins") as usize);
    // the iris glows, flaring as it snaps to a new look: an eerie halo round the whole eye
    let snaps: Vec<f64> = LOOKS.iter().map(|&[t0, _, _]| js::max(0.0, 1.0 - (wrap(t - t0 + D / 2.0, D) - D / 2.0).abs() / 0.2)).collect();
    let snap = js::max_n(&snaps);
    g.draw_lit(p, 1.0, s.x, s.y, ig * (0.7 + 0.3 * snap), |tag| tag == 1);
    // motes of green light wheel round it on a tilted orbit, trailing short streaks
    p.glowing(mg, |p| {
    for i in 0..mn {
        let sp = (if i % 2 != 0 { 1.0 } else { -1.0 }) * (if i % 3 != 0 { 1.0 } else { 2.0 });
        let a0 = (i as f64 * TAU) / mn as f64;
        let rr = 19.0 + (i % 3) as f64 * 2.0;
        let mut prev: Option<[f64; 2]> = None;
        for k in (0..=5).rev() {
            let fk = k as f64;
            let a = (t / D) * TAU * sp + a0 - sp * fk * 0.035;
            let z = js::sin(a);
            let x = s.x + js::cos(a) * rr;
            let y = s.y + z * 5.0 - js::cos(a) * 3.0;
            if z < 0.0 && js::hypot(x - s.x, y - s.y) < R + 1.0 {
                prev = None;
                continue;
            }
            if let Some(pv) = prev {
                if k > 0 {
                    p.line(pv[0], pv[1], x, y, ic[2], 0.4 + (5.0 - fk) * 0.12);
                }
            }
            if k == 0 {
                p.px(x, y, if z > 0.0 { ic[4] } else { ic[3] });
            }
            prev = Some([x, y]);
        }
    }
    });
}

pub fn draw_back(p: &mut Painter, time: f64, o: &Opts) {
    let t = shift(time, D, o.num("seed"));
    let ic = fit(&o.ramp("iris"), 5);
    let s = at(t, o.num("hover"), o.num("bob"));
    shadow(p, s.x, 0.0, 10.0, 1.5, hex("#0d0a12"), 0.5);
    let mut x = -BACK_SPAN;
    while x <= BACK_SPAN {
        p.glow(s.x + x, -1.0, BACK_GLOW, ic[2], 0.15 * o.num("iris_glow") * (1.0 - f64::abs(x) / 34.0));
        x += 6.0;
    }
}
