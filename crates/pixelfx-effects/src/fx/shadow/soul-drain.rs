use super::lib_::ring_fast;
use pixelfx::core::bounds::{halo_reach, rect};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Soul drain",
        desc: "Pale souls are torn loose on the right and dragged down a funnel of streaks into a black crystal vessel, which flares violet as each one lands.",
        tags: &["shadow", "soul", "drain", "necromancy", "funnel", "directional", "magic", "loop"],
        canvas: reach!(extent),
        duration: 3.2,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "soul": ["#2c3f66", "#7d9fd0", "#cfe6ff", "#ffffff"], "souls": 4, "lines": 11, "travel": 1.45, "tail": 14, "streaks": 22, "haze": 10, "motes": 6, "vessel": 1, "souls_glow": 1, "funnel_glow": 1, "vessel_glow": 1, "seed": 8 }"##,
        controls: &[
            Control { key: "souls", label: "Souls", group: "Souls", help: "Souls dragged into the vessel each loop.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "travel", label: "Travel time", group: "Souls", help: "Seconds a soul takes to reach the vessel.", kind: ControlKind::Num { min: 0.8, max: 2.2, step: 0.05 } },
            Control { key: "tail", label: "Tail length", group: "Souls", help: "Length of each soul's wavering tail.", kind: ControlKind::Count { min: 4, max: 24 } },
            Control { key: "haze", label: "Haze motes", group: "Souls", help: "Pale motes where the souls are torn loose.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("souls_glow", "Souls"),
            Control { key: "lines", label: "Funnel lines", group: "Funnel", help: "Streamlines bunching into the vessel.", kind: ControlKind::Count { min: 4, max: 16 } },
            Control { key: "streaks", label: "Racing streaks", group: "Funnel", help: "Streaks racing down the funnel.", kind: ControlKind::Count { min: 0, max: 44 } },
            Control::glow("funnel_glow", "Funnel"),
            Control { key: "vessel", label: "Vessel size", group: "Vessel", help: "Size of the black crystal.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "motes", label: "Orbiting motes", group: "Vessel", help: "Motes circling the vessel.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("vessel_glow", "Vessel"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours of the vessel and funnel, dark to bright.", kind: ControlKind::Palette },
            Control { key: "soul", label: "Soul colours", group: "Colour", help: "Colours of the souls, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const VY: f64 = -50.0;
const D: f64 = 3.2;

// the streamlines start in this box (x base and span, y base and span), bend by up to BEND, and end at the vessel
const START_X: (f64, f64) = (96.0, 64.0);
const START_Y: (f64, f64) = (-88.0, 72.0);
const BEND: f64 = 50.0;
// the vessel's half-width, height above and below its middle, and how far it bobs; a landing flares it to MAX_FLARE
const VESSEL: (f64, f64, f64) = (9.0, 14.0, 12.0);
const BOB: f64 = 1.5;
const MAX_FLARE: f64 = 1.4;
// how much more a landing's flare lights the vessel
const FLARE_GLOW: f64 = 0.5;
// the lit pixels that can sit within one block of the halo's cells: a soul's tail and head, the rings where souls are
// torn loose, a haze mote, the vessel, a funnel line
const SOUL_PX: f64 = 110.0;
const SRC_PX: f64 = 70.0;
const HAZE_PX: f64 = 2.0;
const VESSEL_PX: f64 = 250.0;
const FUNNEL_PX: f64 = 40.0;
// a landing's ring (radius, growth); the ring where a soul is torn loose (radius, growth)
const LAND: (f64, f64) = (6.0, 18.0);
const SRC: (f64, f64) = (3.0, 9.0);
// the motes' orbit (x radius, y radius, height) round the vessel
const ORBIT: (f64, f64, f64) = (15.0, 5.0, 2.0);
// the haze motes: x range, y range, how far they rise, and the longest life
const HAZE: (f64, f64, f64, f64, f64, f64) = (100.0, 150.0, -80.0, -20.0, 18.0, 1.3);

// every streamline's curve, the vessel, the souls' rings, tails and heads, the haze and the motes, and the light they throw
fn extent(o: &Opts) -> Extent {
    let vs = o.num("vessel");
    let (sg, fg, vg) = (o.num("souls_glow"), o.num("funnel_glow"), o.num("vessel_glow"));
    let (fl, tail) = (Flow::from(o), o.num("tail"));
    let mut curve = Extent::ZERO;
    let mut start = Extent::ZERO;
    for l in lines(fl.lines) {
        start = start.union(Extent::point(l.sx, l.sy));
        for k in 0..=100 {
            let [x, y] = along(&l, k as f64 / 100.0);
            curve = curve.union(Extent::point(x, y));
        }
    }
    let curve = curve.grow(1.0);
    // the souls: heads, and tails wavering by up to tail * 0.16 across
    let tails = curve.plus(rect([0.0; 2], [-tail * 0.16, tail * 0.16]));
    let souls = tails.union(halo_reach(tails, SOUL_PX * js::max(1.0, o.num("souls") * o.num("travel") * 0.6 / D), sg));
    let rings = start.grow(SRC.0 + SRC.1 + 1.0);
    let sources = rings.union(halo_reach(rings, SRC_PX, sg));
    let y = rect([0.0; 2], [VY - BOB, VY + BOB]);
    let vessel = y.plus(rect([-VESSEL.0 * vs, VESSEL.0 * vs], [-VESSEL.1 * vs, VESSEL.2 * vs])).grow(2.0);
    let lands = y.grow(LAND.0 + LAND.1 + 1.5);
    let motes = y.plus(rect([-ORBIT.0, ORBIT.0], [-ORBIT.1 - ORBIT.2, ORBIT.1 - ORBIT.2])).grow(1.0);
    let glows = halo_reach(vessel.union(lands).union(motes), VESSEL_PX, vg * (1.0 + FLARE_GLOW * MAX_FLARE));
    let funnel = halo_reach(curve, FUNNEL_PX * fl.lines as f64, fg);
    let haze = rect([HAZE.0, HAZE.1], [HAZE.2 - HAZE.5 * HAZE.4, HAZE.3]).grow(1.0);
    let haze = haze.union(halo_reach(haze, HAZE_PX, sg));
    curve.union(souls).union(sources).union(vessel).union(lands).union(motes).union(glows).union(funnel).union(haze)
}

/// how the souls flow: soul count, funnel lines, seconds to land
#[derive(Clone, Copy)]
struct Flow {
    souls: usize,
    lines: usize,
    travel: f64,
}
impl Flow {
    fn from(o: &Opts) -> Flow {
        Flow { souls: o.num("souls") as usize, lines: o.num("lines") as usize, travel: o.num("travel") }
    }
}
fn wrap_d(x: f64) -> f64 {
    ((x % D) + D) % D
}
#[derive(Clone, Copy)]
struct Line {
    sx: f64,
    sy: f64,
    c1x: f64,
    c1y: f64,
    c2x: f64,
    c2y: f64,
}
fn line(i: usize) -> Line {
    let sx = START_X.0 + rand!(i, 1) * START_X.1;
    let sy = START_Y.0 + rand!(i, 2) * START_Y.1;
    let bend = (rand!(i, 3) - 0.5) * BEND;
    Line { sx, sy, c1x: sx * 0.55, c1y: sy + bend, c2x: 22.0 + rand!(i, 4) * 14.0, c2y: VY + (sy - VY) * 0.25 }
}
fn lines(n: usize) -> Vec<Line> {
    (0..n).map(line).collect()
}
// a point along streamline i at u (0 at its start, 1 at the vessel), cubic bezier
fn along(l: &Line, u: f64) -> [f64; 2] {
    let v = 1.0 - u;
    let a = v * v * v;
    let b = 3.0 * v * v * u;
    let c = 3.0 * v * u * u;
    let d = u * u * u;
    [a * l.sx + b * l.c1x + c * l.c2x, a * l.sy + b * l.c1y + c * l.c2y + d * (VY - l.sy) + d * l.sy]
}
struct Soul {
    born: f64,
    line: usize,
}
fn soul(j: usize, fl: Flow) -> Soul {
    Soul { born: (j as f64 + 0.15 + rand!(j, 7) * 0.5) * (D / fl.souls as f64), line: (rand!(j, 8) * fl.lines as f64).floor() as usize }
}
fn landings(t: f64, fl: Flow) -> f64 {
    let mut f = 0.0;
    for j in 0..fl.souls {
        let since = wrap_d(t - soul(j, fl).born - fl.travel);
        f += js::exp(-since / 0.14) * (if since < 1.0 { 1.0 } else { 0.0 });
    }
    js::min(MAX_FLARE, f)
}

// the vessel: a black crystal, two facets lit violet from inside, a hard ridge, a heart of stolen light
fn vessel(p: &mut Painter, c: &[u32], t: f64, f: f64, vs: f64, glow: f64) -> f64 {
    let y0 = VY + js::sin((TAU * t) / D) * BOB;
    let w = VESSEL.0 * vs;
    let up = VESSEL.1 * vs;
    let dn = VESSEL.2 * vs;
    let tone = |x: f64, y: f64| -> u32 {
        let dy = y - y0;
        let half = if dy < 0.0 { w * (1.0 + dy / up) } else { w * (1.0 - dy / dn) };
        if half <= 0.0 || x.abs() > half + 0.6 {
            return 0;
        }
        if x.abs() > half - 0.4 {
            return if f > 0.5 { c[6] } else { c[1] };
        }
        let ridge = (x + dy * 0.12).abs() < 0.6;
        let heart = x.abs() + (dy - 1.0).abs() < 2.6 + f * 1.5;
        if heart {
            return if f > 0.4 { WHITE } else { c[6] };
        }
        if ridge {
            return if f > 0.3 { c[7] } else { c[5] };
        }
        if x < 0.0 {
            return if dy < 0.0 {
                if f > 0.2 {
                    c[5]
                } else {
                    c[4]
                }
            } else {
                c[3]
            };
        }
        if dy < 0.0 {
            c[2]
        } else {
            c[1]
        }
    };
    // the lit facets, ridge and heart throw light (a landing's flare more), the black body none
    let black = |col: u32| col == c[1] || col == c[2];
    let bx = (-w - 1.0, y0 - up - 1.0, w + 1.0, y0 + dn + 1.0);
    p.glowing(glow * (1.0 + FLARE_GLOW * f), |p| p.shade(bx.0, bx.1, bx.2, bx.3, |x, y, _| {
        let col = tone(x, y);
        if black(col) { 0 } else { col }
    }));
    p.shade(bx.0, bx.1, bx.2, bx.3, |x, y, _| {
        let col = tone(x, y);
        if black(col) { col } else { 0 }
    });
    y0
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ln = lines(o.num("lines") as usize);
    p.on(Layer::Base);
    // the funnel: streamlines bunching into the vessel, dashes running down them, brighter as they close in
    p.glowing(o.num("funnel_glow"), |p| {
        for (i, l) in ln.iter().enumerate() {
            let ph = wrap_d(t + i as f64 * 0.37) / D;
            let mut prev: Option<(f64, f64)> = None;
            let mut u = 0.0;
            while u <= 1.0001 {
                let [x, y] = along(l, u);
                let dash = (((u * 5.0 - ph * 10.0 + i as f64 * 0.3) % 1.0) + 1.0) % 1.0;
                if let Some((px, py)) = prev {
                    p.line(px, py, x, y, if u > 0.6 { c[3] } else { c[2] }, 0.4 + 0.6 * u);
                }
                if dash < 0.18 {
                    p.px(x, y, if u > 0.7 { c[7] } else if u > 0.35 { c[6] } else { c[5] });
                }
                prev = Some((x, y));
                u += 0.01;
            }
        }
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = fit(&o.ramp("soul"), 4);
    let seed = o.num("seed");
    let fl = Flow::from(o);
    let f = landings(t, fl);
    let ln = lines(fl.lines);
    let (sg, fg, vg) = (o.num("souls_glow"), o.num("funnel_glow"), o.num("vessel_glow"));
    let (tail, motes) = (o.num("tail") as usize, o.num("motes") as usize);
    // where the souls are torn from: a faint pale haze out on the right
    p.glowing(sg, |p| {
        cycle(t, D, o.num("haze") as usize, seed, |r: &Rng| r.range(0.8, HAZE.5), |age, lf, r, _| {
            let x = r.range(HAZE.0, HAZE.1);
            let y = r.range(HAZE.2, HAZE.3) - age * HAZE.4;
            let u = age / lf;
            p.dot(x, y, s[2], (1.0 - u) * 0.8);
        });
    });
    // streaks racing down the funnel, faster as they close on the vessel, white at the head
    p.glowing(fg, |p| {
        cycle(t, D, o.num("streaks") as usize, seed + 1.0, |r: &Rng| r.range(0.4, 0.7), |age, lf, r, _| {
            let l = &ln[(r.next() * fl.lines as f64).floor() as usize];
            let u0 = r.range(0.15, 0.5);
            let q = u0 + (1.0 - u0) * js::pow(age / lf, 2.2);
            let q2 = u0 + (1.0 - u0) * js::pow(js::max(0.0, age - 0.06) / lf, 2.2);
            let [x, y] = along(l, q);
            let [tx, ty] = along(l, q2);
            let (c6, c4) = (c[6], c[4]);
            p.line(tx, ty, x, y, |v: f64| if v > 0.7 { WHITE } else if v > 0.35 { c6 } else { c4 }, 1.0);
        });
    });
    let y0 = vessel(p, &c, t, f, o.num("vessel"), vg);
    // motes circling the vessel, in front and behind it
    for k in 0..motes {
        let a = (TAU * (2.0 * t)) / D + (k as f64 * TAU) / motes as f64;
        let ex = js::cos(a) * ORBIT.0;
        let ey = js::sin(a) * ORBIT.1 - ORBIT.2;
        let z = js::sin(a);
        p.glowing(if z > 0.0 { vg } else { 0.0 }, |p| p.px(ex, y0 + ey, if z > 0.0 { c[7] } else { c[4] }));
    }
    // the souls
    p.glowing(sg, |p| {
        for j in 0..fl.souls {
            let so = soul(j, fl);
            let age = wrap_d(t - so.born);
            if age > fl.travel {
                continue;
            }
            let l = &ln[so.line];
            let u = js::pow(age / fl.travel, 1.8);
            let [x, y] = along(l, u);
            if age < 0.18 {
                let k = 1.0 - age / 0.18;
                ring_fast(p, l.sx, l.sy, SRC.0 + SRC.1 * (1.0 - k), 1.0, if k > 0.5 { s[2] } else { s[1] }, 1.0);
            }
            // the tail: a wavering wisp, pale near the head, thinning to violet
            let mut k = tail;
            while k >= 1 {
                let kf = k as f64;
                let uu = js::pow(js::max(0.0, age - kf * 0.03) / fl.travel, 1.8);
                let [tx, ty] = along(l, uu);
                let w = js::sin(t * 12.0 + kf * 0.8 + j as f64) * kf * 0.16;
                let r = js::max(0.5, 2.6 - kf * 0.17);
                p.disc(tx, ty + w, r, if k < 4 { s[2] } else if k < 9 { s[1] } else { c[5] }, 0.75 * (1.0 - kf / (tail as f64 + 1.0)));
                k -= 1;
            }
            // the head
            let near = smooth(0.82, 1.0, u);
            let hr = 3.4 - near * 1.6;
            p.circle(x, y, hr + 0.8, s[1], 1.0);
            p.circle(x, y, hr, s[2], 1.0);
            p.px(x - 1.0, y - 2.0, s[3]);
            p.px(x - 2.0, y - 1.0, s[3]);
            if near < 0.5 {
                p.px(x - 1.5, y, s[0]);
                p.px(x + 1.5, y, s[0]);
                p.px(x, y + 1.6, s[0]);
                p.px(x, y + 2.4, s[0]);
            }
        }
    });
    // each landing: a flash in the heart, a ring off the crystal, a glint
    p.glowing(vg, |p| {
        for j in 0..fl.souls {
            let since = wrap_d(t - soul(j, fl).born - fl.travel);
            if since < 0.3 {
                let k = since / 0.3;
                ring_fast(p, 0.0, y0, LAND.0 + LAND.1 * ease::out_cubic(k), js::max(1.0, 2.0 * (1.0 - k)), if k < 0.4 { c[7] } else if k < 0.7 { c[5] } else { c[3] }, 1.0);
            }
        }
    });
}
