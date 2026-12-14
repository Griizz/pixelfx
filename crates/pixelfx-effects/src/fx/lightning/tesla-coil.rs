//! The arcs (forking bolts re-struck every frame, inked with halo, body and core), their flicker and the
//! zaps that strike the floor in a spray of sparks follow Sprite Fusion's open-source lightning and energy orb
//! (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, CRACKLE_MARGIN, flight, flight_reach, puff, puff_margin, scorch, scorch_reach, spark, stroke, stroke_margin, zigzag, zigzag_fan, zigzag_reach, StrokeOpts, FLOOR0, SPARK_TRAIL};
use pixelfx::core::bounds::{ellipse_reach, glow_reach, halo_reach, reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Tesla coil",
        desc: "A copper coil under a steel torus throws branching arcs that lash out in volleys and now and then strike the floor in a spray of sparks, lighting the metal and the ground.",
        tags: &["lightning", "electric", "tesla", "machine", "prop", "loop"],
        canvas: reach!(extent),
        duration: 2.4,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOLT, sparks: PLASMA
        options: r##"{
            "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"],
            "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"],
            "copper": ["#2a120c", "#5a2814", "#8e4a1e", "#c4772f", "#eaa65a", "#ffd9a0"],
            "steel": ["#0f121c", "#1f2433", "#353d52", "#556078", "#7f8ba3", "#b8c3d6", "#f2f6ff"],
            "arc_len": 1,
            "volley": 3,
            "strike_reach": 1,
            "strike_sparks": 18,
            "tip_sparks": 3,
            "corona": 6,
            "brush": 2,
            "arcs_glow": 1,
            "torus_glow": 1,
            "strikes_glow": 1,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "arc_len", label: "Arc length", group: "Arcs", help: "How far the arcs lash out from the torus.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.05 } },
            Control { key: "volley", label: "Arcs per volley", group: "Arcs", help: "Arcs thrown in each big volley.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "tip_sparks", label: "Tip sparks", group: "Arcs", help: "Sparks spat off each arc's tip as it strikes.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control::glow("arcs_glow", "Arcs"),
            Control { key: "corona", label: "Corona points", group: "Torus", help: "Glowing points of corona on the torus.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "brush", label: "Brush discharges", group: "Torus", help: "Small crackles leaking from the torus.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control::glow("torus_glow", "Torus"),
            Control { key: "strike_reach", label: "Strike reach", group: "Floor strikes", help: "How far from the coil the floor strikes land.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "strike_sparks", label: "Strike sparks", group: "Floor strikes", help: "Sparks thrown up where a strike hits the floor.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("strikes_glow", "Floor strikes"),
            Control { key: "palette", label: "Arc colours", group: "Colour", help: "Colours of the lightning, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
            Control { key: "copper", label: "Copper colours", group: "Colour", help: "Colours of the coil winding, dark to light.", kind: ControlKind::Palette },
            Control { key: "steel", label: "Steel colours", group: "Colour", help: "Colours of the torus, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const FPS: f64 = 30.0;
const N: f64 = 72.0;
const P: f64 = N / FPS;
const TY: f64 = -57.0;
const RR: f64 = 12.0;
const TR: f64 = 3.6;
const SY: f64 = 0.45;
const CTOP: f64 = -50.0;
const CBOT: f64 = -12.0;
static IRON: LazyLock<Vec<u32>> = LazyLock::new(|| ramp(&["#120f18", "#1e1a27", "#2c2637", "#3f374d", "#5a5068"]));
// an arc's brightness over the frames it lives
const FL: [f64; 8] = [1.0, 0.7, 0.95, 0.55, 0.85, 0.45, 0.7, 0.35];
// the floor: a pad under the coil, and the glow over it (no drawn source, so it stays raw)
const PAD: [f64; 2] = [15.0, 1.6];
const FLOOR_GLOW: [f64; 2] = [-10.0, 58.0];
// the pixels each group can put inside one block of the halo's cells: the arcs; the torus with its corona and brush;
// a strike's bolt and ball (plus a spark's line each)
const ARCS_PX: f64 = 300.0;
const TORUS_PX: f64 = 700.0;
const STRIKE_PX: f64 = 300.0;
const SPARK_PX: f64 = 8.0;
// the arcs: length, where they leave the torus (angle off the side), the angle they start at and how far it turns,
// how they stray and fork
const ARC_L: [f64; 2] = [24.0, 52.0];
const ARC_A: [f64; 2] = [0.15, 1.1];
const ARC_TH0: [f64; 2] = [-1.15, 0.35];
const ARC_TURN: f64 = 0.6;
const ARC_JAG: f64 = 0.32;
const ARC_FORKS: f64 = 0.75;
// the strikes: how far out they land, their root on the torus, how they stray and fork, the ball where they land,
// and the light over the whole coil (y, radius, strength; no drawn source, so it stays raw)
const STRIKE_X: [f64; 2] = [38.0, 56.0];
const STRIKE_PHI: f64 = 0.4;
const ZAP_JAG: f64 = 0.22;
const ZAP_FORKS: f64 = 0.55;
const ZAP_BALL: f64 = 3.0;
const BIG_GLOW: [f64; 3] = [-50.0, 120.0, 0.25];
const SCORCH_R: f64 = 7.0;
// the puffs a strike leaves: x offsets, drift with the side, start y, rise, lift of the second, size
const PUFF_X: [f64; 2] = [-2.0, 3.0];
const PUFF_SHIFT: f64 = 5.0;
const PUFF_Y: f64 = -3.0;
const PUFF_RISE: f64 = 16.0;
const PUFF_LIFT: f64 = 2.0;
const PUFF_SIZE: f64 = 2.6;
// sparks thrown off a strike (spread of the angle round up, speed, life) and off an arc tip (spread round the arc,
// speed, life, how far along the arc the tip sits)
const STRIKE_SPREAD: f64 = 1.3;
const STRIKE_V: [f64; 2] = [50.0, 190.0];
const STRIKE_LIFE: [f64; 2] = [0.3, 0.65];
const TIP_SPREAD: f64 = 0.9;
const TIP_V: [f64; 2] = [50.0, 150.0];
const TIP_LIFE: [f64; 2] = [0.15, 0.35];
const TIP_AT: f64 = 0.75;
// the corona's distance off the torus; a brush discharge's length, jag and forks
const CORONA_D: [f64; 2] = [1.0, 3.0];
const BRUSH_L: [f64; 2] = [4.0, 10.0];
const BRUSH_JAG: f64 = 0.4;
const BRUSH_FORKS: f64 = 0.4;

// the floor, coil and torus, the arcs and strikes with their sparks
fn extent(o: &Opts) -> Extent {
    let (len_k, reach_k) = (o.num("arc_len"), o.num("strike_reach"));
    let (arcs_k, torus_k, strikes_k) = (o.num("arcs_glow"), o.num("torus_glow"), o.num("strikes_glow"));
    let mut e = glow_reach(0.0, FLOOR_GLOW[0], FLOOR_GLOW[1], (0.14 + 0.25) * arcs_k).union(ellipse_reach(0.0, 0.5, PAD[0], PAD[1]));
    let mut torus = ellipse_reach(0.0, TY, RR + TR, RR * SY + TR);
    e = e.union(Extent::new(14.0, -(CTOP - 2.0), 14.0, 1.0));
    let mut strikes = Extent::ZERO;
    let mut sparks_src = Extent::ZERO;
    // arcs leave the torus a little off either side and fan out; the tips sit in the same box
    let hub = RR + TR * 0.6;
    let (near, up) = (js::cos(ARC_A[1]) * hub, js::sin(ARC_A[1]) * RR * SY);
    let th = [ARC_TH0[0] - ARC_TURN, ARC_TH0[1] + ARC_TURN];
    let l = ARC_L[1] * len_k;
    let (right, left) = (zigzag_fan(th, l, ARC_JAG, true, 0.0), zigzag_fan([PI - th[1], PI - th[0]], l, ARC_JAG, true, 0.0));
    let mut arcs = Extent::ZERO;
    for (fan, xs) in [(right, [near, hub]), (left, [-hub, -near])] {
        for x0 in xs {
            for y0 in [TY - up, TY + up] {
                arcs = arcs.union(fan.translate(x0, y0));
            }
        }
    }
    let arcs = arcs.grow(stroke_margin(0.6, 0.0));
    if o.num("brush") >= 1.0 {
        let fan = zigzag_fan([-PI, PI], BRUSH_L[1], BRUSH_JAG, true, 0.0);
        for x0 in [-(RR + TR * 0.8), RR + TR * 0.8] {
            for y0 in [TY - (RR * SY + TR * 0.6), TY + (RR * SY + TR * 0.6)] {
                torus = torus.union(fan.translate(x0, y0).grow(CRACKLE_MARGIN));
            }
        }
    }
    if o.num("corona") >= 1.0 {
        torus = torus.union(ellipse_reach(0.0, TY, RR + TR + CORONA_D[1] + 1.0, RR * SY + TR + CORONA_D[1] * 0.7 + 1.0));
    }
    e = e.union(glow_reach(0.0, BIG_GLOW[0], BIG_GLOW[1], BIG_GLOW[2] * strikes_k));
    // the strikes land either side, `STRIKE_X` out (times the option)
    let xs = [STRIKE_X[0] * reach_k, STRIKE_X[1] * reach_k];
    let (sparks, tips) = (o.num("strike_sparks") >= 1.0, o.num("tip_sparks") >= 1.0);
    let up = -PI / 2.0;
    for side in [-1.0, 1.0] {
        let [x0, y0] = root(if side > 0.0 { STRIKE_PHI } else { PI - STRIKE_PHI }, -2.0);
        for x in xs {
            let sx = side * x;
            strikes = strikes.union(zigzag_reach(x0, y0, sx, 0.0, ZAP_JAG, true, 0.0).grow(stroke_margin(0.95, 0.0))).union(scorch_reach(sx, SCORCH_R)).union(reach(sx, -1.0, ZAP_BALL + 1.5));
        }
        if sparks {
            let from = Fly::at(0.0, -1.0, STRIKE_LIFE[1]);
            let from = if side > 0.0 { from.x(xs[0], xs[1]) } else { from.x(-xs[1], -xs[0]) };
            strikes = strikes.union(flight_reach(&from.polar([up - STRIKE_SPREAD, up + STRIKE_SPREAD], STRIKE_V), &FLOOR0).grow(SPARK_TRAIL));
        }
    }
    let hx = xs[1] + PUFF_X[1] + PUFF_SHIFT;
    e = e.union(Extent::new(hx, -(PUFF_Y - PUFF_RISE - PUFF_LIFT), hx, PUFF_Y).grow(puff_margin(PUFF_SIZE + 1.0)));
    if tips {
        let from = Fly::at(0.0, 0.0, TIP_LIFE[1]).x(-arcs.l, arcs.r).y(-arcs.t, arcs.b);
        for a in [[ARC_TH0[0] - TIP_SPREAD, ARC_TH0[1] + TIP_SPREAD], [PI - ARC_TH0[1] - TIP_SPREAD, PI - ARC_TH0[0] + TIP_SPREAD]] {
            sparks_src = sparks_src.union(flight_reach(&from.polar(a, TIP_V), &FLOOR0).grow(SPARK_TRAIL));
        }
    }
    let tips_px = SPARK_PX * o.num("tip_sparks");
    e = e.union(arcs).union(torus).union(strikes).union(sparks_src);
    e = e.union(halo_reach(arcs, ARCS_PX + tips_px, arcs_k)).union(halo_reach(torus, TORUS_PX, torus_k));
    e.union(halo_reach(strikes, STRIKE_PX + SPARK_PX * o.num("strike_sparks"), strikes_k)).union(halo_reach(sparks_src, tips_px.max(SPARK_PX), arcs_k))
}

struct Arc {
    f0: f64,
    len: f64,
    side: f64,
    phi: f64,
    front: bool,
    th0: f64,
    th1: f64,
    l: f64,
}
struct Strike {
    f0: f64,
    side: f64,
    x: f64,
    phi: f64,
}

// the loop's events, frame by frame
fn plan(seed: f64, per: f64, reach: f64) -> (Vec<Arc>, Vec<Strike>) {
    let r = rng!(seed, 1);
    let mut arcs = Vec::new();
    let mut strikes = Vec::new();
    for [v, n0] in [[2.0, 3.0], [20.0, 3.0], [30.0, 1.0], [38.0, 3.0], [56.0, 3.0], [66.0, 1.0]] {
        let n = if n0 == 3.0 { per } else { n0 };
        // the bound draws from r on every check, like the JS loop condition
        let mut j = 0.0;
        while j < n + r.int(0.0, 1.0) {
            let side = if r.chance(0.5) { 1.0 } else { -1.0 };
            let front = r.chance(0.55);
            let a = r.range(ARC_A[0], ARC_A[1]);
            let phi = if side > 0.0 {
                if front {
                    a
                } else {
                    -a
                }
            } else if front {
                PI - a
            } else {
                PI + a
            };
            let th0 = r.range(ARC_TH0[0], ARC_TH0[1]);
            let f0 = (v + j * r.int(2.0, 4.0)) % N;
            let len = r.int(3.0, 7.0);
            let th1 = th0 + r.range(-ARC_TURN, ARC_TURN);
            let l = r.range(ARC_L[0], ARC_L[1]);
            arcs.push(Arc { f0, len, side, phi, front, th0, th1, l });
            j += 1.0;
        }
    }
    for [f0, side] in [[14.0, 1.0], [47.0, -1.0]] {
        let x = side * r.range(STRIKE_X[0], STRIKE_X[1]) * reach;
        strikes.push(Strike { f0, side, x, phi: if side > 0.0 { STRIKE_PHI } else { PI - STRIKE_PHI } });
    }
    (arcs, strikes)
}
fn age_of(f: f64, f0: f64) -> f64 {
    (((f - f0) % N) + N) % N
}
/// JS default up = 0.
fn root(phi: f64, up: f64) -> [f64; 2] {
    [js::cos(phi) * (RR + TR * 0.6), TY + js::sin(phi) * RR * SY - up]
}

// the coil: an iron plinth, two thick primary turns, the secondary wound in copper wire, catching arc light
fn draw_coil(p: &mut Painter, cu: &[u32], lit: [f64; 2], c: &[u32]) {
    let iron = &*IRON;
    let n = cu.len() as f64;
    p.shade(-14.0, -8.0, 14.0, 0.0, |x, y, _o| {
        if x < -13.0 || x > 13.0 || y < -7.0 {
            return 0;
        }
        let edge: usize = if x < -12.0 {
            2
        } else if x > 12.0 {
            0
        } else {
            1
        };
        if y < -6.0 {
            iron[4]
        } else if y < -5.0 {
            iron[3]
        } else if y > -1.0 {
            iron[0]
        } else {
            iron[if edge + 1 > 2 { 2 } else { edge + if y < -3.0 { 1 } else { 0 } }]
        }
    });
    for rx in [-10.0, 10.0] {
        p.px(rx, -4.0, iron[4]);
        p.px(rx, -3.0, iron[0]);
    }
    let turn = |p: &mut Painter, y: f64, front: bool| {
        let mut a = 0.0;
        while a < TAU {
            if (js::sin(a) >= 0.0) == front {
                let x = js::cos(a) * 10.0;
                let yy = y + js::sin(a) * 2.2;
                let l = 0.5 - 0.4 * js::cos(a) + if front { 0.25 } else { -0.2 };
                p.px(x, yy, cu[clamp(js::round(l * (n - 1.0)), 0.0, n - 1.0) as usize]);
                p.px(x, yy + 1.0, cu[clamp(js::round(l * (n - 1.0)) - 2.0, 0.0, n - 1.0) as usize]);
            }
            a += 0.04;
        }
    };
    turn(p, -10.5, false);
    turn(p, -13.5, false);
    // the secondary
    p.shade(-6.0, CTOP, 6.0, CBOT, |x, y, _o| {
        if x < -5.0 || x > 5.0 {
            return 0;
        }
        let u = (x + 5.5) / 11.0;
        let nx = u * 2.0 - 1.0;
        let wire = (js::i32(y.floor()) & 1) == 0;
        let mut l = 0.62 - 0.55 * nx - 0.35 * nx * nx + if (nx + 0.35).abs() < 0.12 { 0.3 } else { 0.0 };
        if !wire {
            l -= 0.32;
        }
        let mut col = cu[clamp(js::round(l * (n - 1.0)), 0.0, n - 1.0) as usize];
        if wire && ((nx < -0.75 && lit[0] > 0.25) || (nx > 0.75 && lit[1] > 0.25)) {
            col = if nx < 0.0 {
                if lit[0] > 0.6 {
                    c[6]
                } else {
                    c[4]
                }
            } else if lit[1] > 0.6 {
                c[6]
            } else {
                c[4]
            };
        }
        col
    });
    p.line(-5.0, CTOP - 1.0, 5.0, CTOP - 1.0, iron[3], 1.0);
    p.line(-4.0, CTOP - 2.0, 4.0, CTOP - 2.0, iron[2], 1.0);
    turn(p, -10.5, true);
    turn(p, -13.5, true);
}

// the torus, solved once (JS Float32Arrays)
struct Torus {
    x0: f64,
    y0: f64,
    w: usize,
    h: usize,
    z: Vec<f32>,
    n: Vec<f32>,
    ca: f64,
    sa: f64,
}
static TORUS: LazyLock<Torus> = LazyLock::new(|| {
    let sa = SY;
    let ca = (1.0 - SY * SY).sqrt();
    let x0 = -(RR + TR).ceil() - 1.0;
    let y0 = (TY - RR * SY - TR).floor() - 2.0;
    let w = 2.0 * -x0 + 2.0;
    let h = (TY + RR * SY + TR).ceil() + 3.0 - y0;
    let (wu, hu) = (w as usize, h as usize);
    let mut z = vec![-1e9f32; wu * hu];
    let mut n = vec![0f32; wu * hu * 3];
    for i in 0..480 {
        let phi = (i as f64 / 480.0) * TAU;
        let cp = js::cos(phi);
        let sp = js::sin(phi);
        for j in 0..96 {
            let psi = (j as f64 / 96.0) * TAU;
            let cs = js::cos(psi);
            let ss = js::sin(psi);
            let rr = RR + TR * cs;
            let bx = rr * cp;
            let by = TR * ss;
            let bz = rr * sp;
            let px = bx.floor() - x0;
            let py = (TY - by * ca + bz * sa).floor() - y0;
            let d = bz * ca + by * sa;
            if px < 0.0 || py < 0.0 || px >= w || py >= h {
                continue;
            }
            let k = py as usize * wu + px as usize;
            if d > z[k] as f64 {
                z[k] = d as f32;
                n[k * 3] = (cs * cp) as f32;
                n[k * 3 + 1] = ss as f32;
                n[k * 3 + 2] = (cs * sp) as f32;
            }
        }
    }
    Torus { x0, y0, w: wu, h: hu, z, n, ca, sa }
});
fn norm(x: f64, y: f64, z: f64) -> [f64; 3] {
    let l = js::hypot_n(&[x, y, z]);
    [x / l, y / l, z / l]
}

// steel shaded by a key light from the upper left, a hard specular, dark inner faces, the arcs' light on the sides
fn draw_torus(p: &mut Painter, st: &[u32], c: &[u32], lit: [f64; 2]) {
    let tt = &*TORUS;
    let key = norm(-0.55, 0.75, 0.45);
    let m = st.len();
    let half = norm(key[0], key[1] + tt.sa, key[2] + tt.ca);
    let on = |x: usize, y: usize| x < tt.w && y < tt.h && (tt.z[y * tt.w + x] as f64) > -1e8;
    for y in 0..tt.h {
        for x in 0..tt.w {
            let k = y * tt.w + x;
            if (tt.z[k] as f64) < -1e8 {
                continue;
            }
            let nx = tt.n[k * 3] as f64;
            let ny = tt.n[k * 3 + 1] as f64;
            let nz = tt.n[k * 3 + 2] as f64;
            let fx = x as f64;
            let dif = js::max(0.0, nx * key[0] + ny * key[1] + nz * key[2]);
            let spec = js::pow(js::max(0.0, nx * half[0] + ny * half[1] + nz * half[2]), 28.0);
            let inner = if nx * (fx + tt.x0 + 0.5) + nz * 0.0 < 0.0 && (fx + tt.x0 + 0.5).abs() < RR { 0.75 } else { 1.0 };
            let mut col = if spec > 0.55 {
                st[m - 1]
            } else {
                st[clamp(((0.12 + 0.8 * dif * inner + spec) * (m as f64 - 1.01)).floor(), 0.0, m as f64 - 2.0) as usize]
            };
            for (s, l) in [(-1.0, lit[0]), (1.0, lit[1])] {
                let r = js::max(0.0, s * nx * 0.85 + ny * 0.25 + nz * 0.45) * js::min(1.0, l);
                if r > 0.88 {
                    col = c[6];
                } else if r > 0.62 {
                    col = mix(col, c[5], 0.6);
                } else if r > 0.38 {
                    col = mix(col, c[4], 0.3);
                }
            }
            if !on(x, y + 1) && ny < 0.3 {
                col = st[0];
            }
            p.px(fx + tt.x0, y as f64 + tt.y0, col);
        }
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let cu = fit(&o.ramp("copper"), 6);
    let st = fit(&o.ramp("steel"), 7);
    let s_ = o.ramp("sparks");
    let seed = o.num("seed");
    let f = (t * FPS + 1e-6).floor() % N;
    let (arcs, strikes) = plan(seed, o.num("volley"), o.num("strike_reach"));
    let len_k = o.num("arc_len");
    let mut lit = [0.0, 0.0];
    let live: Vec<&Arc> = arcs.iter().filter(|a| age_of(f, a.f0) < a.len).collect();
    for a in &live {
        lit[if a.side > 0.0 { 1 } else { 0 }] += FL[age_of(f, a.f0) as usize] * 0.6;
    }
    for s in &strikes {
        let a = age_of(f, s.f0);
        if a < 6.0 {
            lit[if s.side > 0.0 { 1 } else { 0 }] += 1.0;
        }
    }
    let act = js::min(1.0, (lit[0] + lit[1]) * 0.5);
    let ash = hex("#5b5566");
    let (arcs_glow, torus_glow, strikes_glow) = (o.num("arcs_glow"), o.num("torus_glow"), o.num("strikes_glow"));

    // the floor
    p.glow(0.0, FLOOR_GLOW[0], FLOOR_GLOW[1], c[3], (0.14 + 0.25 * act) * arcs_glow);
    p.on(Layer::Back);
    p.ellipse(0.0, 0.5, PAD[0], PAD[1], IRON[0], 1.0);
    for s in &strikes {
        let age = (((t - s.f0 / FPS) % P) + P) % P;
        p.glowing(strikes_glow, |p| scorch(p, s.x, 0.0, SCORCH_R, js::pow(clamp01(1.0 - age / 1.1), 1.3), 1.0 - clamp01((age - 1.4) / 0.6), None));
        for j in 0..2 {
            let fj = j as f64;
            let u = (age - 0.12 - fj * 0.18) / 1.2;
            if u > 0.0 && u < 1.0 {
                puff(p, s.x + (if j != 0 { PUFF_X[1] } else { PUFF_X[0] }) + u * PUFF_SHIFT * s.side, PUFF_Y - u * PUFF_RISE - fj * PUFF_LIFT, PUFF_SIZE + fj, u, mix(ash, c[2], 0.3));
            }
        }
    }

    p.on(Layer::Base);
    let draw_arc = |p: &mut Painter, a: &Arc| {
        let age = age_of(f, a.f0);
        let u = age / js::max(1.0, a.len - 1.0);
        let th = a.th0 + (a.th1 - a.th0) * ease::out_quad(u);
        let ang = if a.side > 0.0 { th } else { PI - th };
        let [x0, y0] = root(a.phi, 0.0);
        let l = a.l * len_k * if age == 0.0 { 0.75 } else { 1.0 };
        let r = rng!(seed, 21, a.f0, f);
        let bolt = zigzag(&r, x0, y0, x0 + js::cos(ang) * l, y0 + js::sin(ang) * l, ARC_JAG, ARC_FORKS, 1.0, 0.0);
        p.glowing(arcs_glow, |p| stroke(p, &bolt, FL[age as usize], &c, 0.6, &StrokeOpts::default()));
    };
    // arcs off the back of the torus go behind the coil
    for a in &live {
        if !a.front {
            draw_arc(p, a);
        }
    }
    draw_coil(p, &cu, lit, &c);
    p.glowing(torus_glow, |p| draw_torus(p, &st, &c, lit));
    // corona
    let rc = rng!(seed, 9, f);
    p.glowing(torus_glow, |p| {
    for _ in 0..o.num("corona") as usize {
        let phi = rc.range(0.0, TAU);
        let d = rc.range(CORONA_D[0], CORONA_D[1]);
        let x = js::cos(phi) * (RR + TR + d);
        let y = TY + js::sin(phi) * (RR * SY + TR + d * 0.7);
        p.px(x, y, if rc.chance(0.3) { c[5] } else { c[3] });
        if rc.chance(0.4) {
            p.px(x + js::cos(phi), y + js::sin(phi) * 0.6, c[2]);
        }
    }
    // brush discharge
    for _ in 0..o.num("brush") as usize {
        let phi = rc.range(0.0, TAU);
        let x0 = js::cos(phi) * (RR + TR * 0.8);
        let y0 = TY + js::sin(phi) * (RR * SY + TR * 0.6);
        let a = js::atan2(js::sin(phi) * 0.6 - 0.5, js::cos(phi)) + rc.range(-0.5, 0.5);
        let l = rc.range(BRUSH_L[0], BRUSH_L[1]);
        let bolt = zigzag(&rc, x0, y0, x0 + js::cos(a) * l, y0 + js::sin(a) * l, BRUSH_JAG, BRUSH_FORKS, 1.0, 0.0);
        let k = rc.range(0.35, 0.65);
        crackle(p, &bolt, k, &c, 1.0);
    }
    });
    for a in &live {
        if a.front {
            draw_arc(p, a);
        }
    }

    // zaps to the floor
    for s in &strikes {
        let age = age_of(f, s.f0);
        if age < 6.0 {
            let k = [1.0, 0.75, 1.0, 0.6, 0.85, 0.4][age as usize];
            let [x0, y0] = root(s.phi, -2.0);
            let r = rng!(seed, 41, s.f0, f);
            let bolt = zigzag(&r, x0, y0, s.x, 0.0, ZAP_JAG, ZAP_FORKS, 1.0, 0.0);
            p.glowing(strikes_glow, |p| {
                stroke(p, &bolt, k, &c, if age == 0.0 { 0.95 } else { 0.8 }, &StrokeOpts { hero: age == 0.0, ..StrokeOpts::default() });
                p.circle(s.x, -1.0, ZAP_BALL * k + 1.5, c[2], 1.0);
                p.circle(s.x, -1.0, ZAP_BALL * k + 0.5, c[5], 1.0);
                p.circle(s.x, -1.0, 2.0 * k, WHITE, 1.0);
            });
            if age < 2.0 {
                p.glow(0.0, BIG_GLOW[0], BIG_GLOW[1], c[3], BIG_GLOW[2] * k * strikes_glow);
            }
        }
        let stt = (((t - s.f0 / FPS) % P) + P) % P;
        for j in 0..o.num("strike_sparks") as usize {
            let r = rng!(seed, 51, s.f0, j);
            let life = r.range(STRIKE_LIFE[0], STRIKE_LIFE[1]);
            if stt >= life {
                continue;
            }
            let a = -PI / 2.0 + r.range(-STRIKE_SPREAD, STRIKE_SPREAD);
            let sp = r.range(STRIKE_V[0], STRIKE_V[1]);
            let [x, y, vx, vy] = flight(s.x, -1.0, js::cos(a) * sp, js::sin(a) * sp, stt, &FLOOR0);
            p.glowing(strikes_glow, |p| spark(p, x, y, vx, vy, 1.0 - stt / life, &s_));
        }
    }
    // sparks spat off the arc tips as they strike
    for a in &arcs {
        let age = (((t - a.f0 / FPS) % P) + P) % P;
        let ang = if a.side > 0.0 { a.th0 } else { PI - a.th0 };
        let [x0, y0] = root(a.phi, 0.0);
        for j in 0..o.num("tip_sparks") as usize {
            let r = rng!(seed, 61, a.f0, j);
            let life = r.range(TIP_LIFE[0], TIP_LIFE[1]);
            if age >= life {
                continue;
            }
            let tx = x0 + js::cos(ang) * a.l * len_k * TIP_AT;
            let ty = y0 + js::sin(ang) * a.l * len_k * TIP_AT;
            let b = ang + r.range(-TIP_SPREAD, TIP_SPREAD);
            let sp = r.range(TIP_V[0], TIP_V[1]);
            let [x, y, vx, vy] = flight(tx, ty, js::cos(b) * sp, js::sin(b) * sp, age, &FLOOR0);
            p.glowing(arcs_glow, |p| spark(p, x, y, vx, vy, 1.0 - age / life, &s_));
        }
    }
}
