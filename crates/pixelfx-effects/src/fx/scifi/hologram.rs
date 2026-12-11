use pixelfx::core::bounds::{box_reach, ellipse_reach, glow_radius, glow_reach, rect, sweep};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 4.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Hologram",
        desc: "A floor projector throws a cone of light holding a turning wireframe model: scanlines roll through it, a data ring circles it, and it flickers, tears and jitters.",
        tags: &["scifi", "hologram", "projector", "wireframe", "display", "glitch", "ground", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#050c1e", "#0a1f48", "#123b80", "#1d64b8", "#2e98e8", "#6cd0ff", "#c8f0ff", "#ffffff"],
            "metal": ["#0e0d14", "#1e1c27", "#312e3e", "#4b4759", "#6f6a82", "#9d98b0"],
            "split": "#ff4fd8",
            "size": 16,
            "tilt": 0.32,
            "spin": 1,
            "scans": 2,
            "bits": 18,
            "glitch": 1,
            "tears": 2,
            "glow": 1,
            "seed": 21
        }"##,
        steps: &[("tilt", Step::Num(0.01)), ("glitch", Step::Num(0.05)), ("glow", Step::Num(0.05))],
        controls: &[
            Control { key: "size", label: "Model size", group: "Model", help: "Radius of the turning model and its cone.", kind: ControlKind::Num { min: 10.0, max: 22.0, step: 1.0 } },
            Control { key: "tilt", label: "Model tilt", group: "Model", help: "How far the model leans toward the viewer.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.01 } },
            Control { key: "spin", label: "Turns per loop", group: "Model", help: "How many times the model turns in one loop.", kind: ControlKind::Count { min: 0, max: 4 } },
            Control { key: "scans", label: "Scan sweeps", group: "Projection", help: "Scan bars climbing through the model each loop.", kind: ControlKind::Count { min: 1, max: 5 } },
            Control { key: "bits", label: "Data bits", group: "Projection", help: "Bits of data rising through the cone.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "glow", label: "Glow", group: "Projection", help: "Strength of the light around the model.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "glitch", label: "Glitch strength", group: "Glitches", help: "How hard the hologram jolts during a glitch; 0 turns glitches off.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "tears", label: "Torn bands", group: "Glitches", help: "Bands of rows knocked sideways in a glitch.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "palette", label: "Light colours", group: "Colour", help: "Ramp of the hologram light.", kind: ControlKind::Palette },
            Control { key: "metal", label: "Projector steel", group: "Colour", help: "Ramp of the projector's steel.", kind: ControlKind::Palette },
            Control { key: "split", label: "Split colour", group: "Colour", help: "Colour fringing on torn rows.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const OY: f64 = -50.0;
const LENS: f64 = -6.0;
// when it glitches: [start, length, how hard]
const GLITCHES: [[f64; 3]; 3] = [[0.92, 0.12, 1.0], [2.55, 0.2, 1.4], [3.42, 0.06, 0.7]];

// the model's crystal (apex height, waist height, waist radius), how far it bobs and jolts, the sideways knock of a
// torn row, the projector's box, its lens (radii), the cone (height of the model's foot below its centre in radii,
// width at the lens), the stage ring (beyond the model's radius, its tilt), the data ring (beyond, tilt, drop below the
// centre), the scan (how far above and below the centre it starts, how far it shows) and the lights
const APEX: f64 = 1.45;
const WAIST: [f64; 2] = [0.12, 0.9];
const BOB: f64 = 1.5;
const JOLT: f64 = 2.0;
const TEAR_W: f64 = 10.0;
const PROJECTOR: [f64; 4] = [-16.0, -8.0, 16.0, 2.0];
const LENS_R: [f64; 2] = [5.5, 1.6];
const CONE_H: f64 = 1.3;
const CONE_W: f64 = 4.0;
const STAGE: [f64; 2] = [4.0, 3.0];
const DATA_RING: [f64; 3] = [9.0, 4.0, 3.0];
const SCAN_SPAN: f64 = 1.5;
const SCAN_SHOW: f64 = 1.4;
const LENS_GLOW: [f64; 2] = [12.0, 0.6];
const STAGE_GLOW: [f64; 2] = [4.0, 0.2];
const VERT_GLOW: [f64; 2] = [4.0, 0.3];
const MODEL_GLOW: [f64; 2] = [2.2, 0.36];
const HEAD_GLOW: [f64; 3] = [0.6, 1.0, 0.15];
const SCAN_GLOW: [f64; 2] = [5.0, 0.3];
const FLOOR_GLOW: [f64; 2] = [22.0, 0.2];

// the projector with its lens and light, the cone up to the stage ring (the model bobs, so its top does), the model
// at the tilt it is drawn at, its data ring, the scan's light and the model's lights, each swept over the bob and the
// jolt of a glitch and widened by a torn row's knock
fn extent(o: &Opts) -> Extent {
    let (rad, gw, tilt) = (o.num("size"), o.num("glow"), o.num("tilt"));
    let hard = GLITCHES.iter().fold(0.0, |m, g| js::max(m, g[2])) * o.num("glitch");
    let jolt = if hard > 0.0 { JOLT * hard } else { 0.0 };
    let tear = if hard > 0.0 && o.num("tears") > 0.0 { js::round(TEAR_W / 2.0 * hard) + 2.0 } else { 0.0 };
    let around = |e: Extent| sweep(e, [-jolt, jolt], [OY - BOB, OY + BOB]);
    let high = js::max(APEX * js::cos(tilt), WAIST[0] * js::cos(tilt) + WAIST[1] * js::sin(tilt));
    let model = rect([-WAIST[1] * rad - tear, WAIST[1] * rad + tear], [-high * rad, high * rad]).grow(1.0 + glow_radius(VERT_GLOW[0], VERT_GLOW[1]) + 0.5);
    let ring = rect([-(rad + DATA_RING[0]) - tear, rad + DATA_RING[0] + tear], [DATA_RING[2] - DATA_RING[1], DATA_RING[2] + DATA_RING[1]]).grow(1.0);
    let scan = rect([-rad, rad], [-SCAN_SHOW * rad, SCAN_SHOW * rad]).grow(glow_radius(SCAN_GLOW[0], SCAN_GLOW[1] * gw) + 1.0);
    let glows = glow_reach(0.0, 0.0, MODEL_GLOW[0] * rad, MODEL_GLOW[1] * gw).union(glow_reach(0.0, -HEAD_GLOW[0] * rad, HEAD_GLOW[1] * rad, HEAD_GLOW[2] * gw));
    let wide = rad + CONE_W + 1.0 + tear;
    let stage = rect([-(rad + STAGE[0]) - tear, rad + STAGE[0] + tear], [CONE_H * rad - STAGE[1], CONE_H * rad + STAGE[1]]).grow(1.0 + glow_radius(STAGE_GLOW[0], STAGE_GLOW[1]) + 0.5);
    let mut e = around(model.union(ring).union(scan).union(glows).union(stage).union(rect([-wide, wide], [CONE_H * rad, 0.0])));
    e = e.union(box_reach(PROJECTOR[0], PROJECTOR[1], PROJECTOR[2], PROJECTOR[3]));
    e = e.union(ellipse_reach(0.0, LENS + 0.5, LENS_R[0], LENS_R[1])).union(glow_reach(0.0, LENS, LENS_GLOW[0], LENS_GLOW[1]));
    e.union(glow_reach(0.0, -2.0, FLOOR_GLOW[0], FLOOR_GLOW[1] * gw))
}

// the model: a tall six-sided crystal, a point at each end and a ring of six round its waist
fn verts() -> Vec<[f64; 3]> {
    let mut v = vec![[0.0, APEX, 0.0], [0.0, -APEX, 0.0]];
    for i in 0..6 {
        let a = (i as f64 / 6.0) * TAU;
        v.push([js::cos(a) * WAIST[1], WAIST[0], js::sin(a) * WAIST[1]]);
    }
    v
}
fn faces() -> Vec<[usize; 3]> {
    let mut f = Vec::new();
    for i in 0..6 {
        f.push([0, 2 + i, 2 + ((i + 1) % 6)]);
        f.push([1, 2 + ((i + 1) % 6), 2 + i]);
    }
    f
}
fn edges() -> Vec<[usize; 2]> {
    let mut e = Vec::new();
    for i in 0..6 {
        e.push([0, 2 + i]);
        e.push([1, 2 + i]);
        e.push([2 + i, 2 + ((i + 1) % 6)]);
    }
    e
}

// every pixel of the hologram goes through here: interlaced, torn, split
struct Put {
    flick: bool,
    tears: Vec<[f64; 3]>,
    split: u32,
}
impl Put {
    fn tear_at(&self, y: f64) -> f64 {
        for t in &self.tears {
            if y >= t[0] && y < t[0] + t[1] {
                return t[2];
            }
        }
        0.0
    }
    /// `put(x, y, c, a = 1)`
    fn put(&self, p: &mut Painter, x: f64, y: f64, c: u32, a: f64) {
        let yy = y.floor();
        if self.flick && (js::i32(yy) & 1) != 0 {
            return;
        }
        let dx = self.tear_at(yy);
        if dx != 0.0 && !dx.is_nan() {
            p.dot(x + dx, y, self.split, a * 0.8);
            p.dot(x + dx + js::sign(dx), y, c, a);
            return;
        }
        p.dot(x, y, c, a);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let h = fit(&o.ramp("metal"), 6);
    let s = o.num("seed");
    let (rad, gw) = (o.num("size"), o.num("glow"));
    let ph = t / D;
    let frame = (t * 30.0).floor();
    let gl = GLITCHES.iter().fold(0.0, |m, &[g0, len, k]| if t >= g0 && t < g0 + len { js::max(m, k) } else { m }) * o.num("glitch");
    let flick = gl > 0.0 && rand!(s, frame) < 0.5;
    // where it sits: a slow bob, a jolt when it glitches
    let cx = if gl != 0.0 { (if rand!(s, frame, 2) < 0.5 { -JOLT } else { JOLT }) * gl } else { 0.0 };
    let cy = OY + BOB * js::sin(TAU * ph * 2.0);
    // the tears this frame: bands of rows knocked sideways
    let mut tears = Vec::new();
    if gl != 0.0 {
        for i in 0..o.num("tears") as usize {
            let i = i as f64;
            tears.push([(cy - rad + rand!(s, frame, i) * rad * 2.0).floor(), 2.0 + (rand!(s, frame, i, 1) * 4.0).floor(), js::round((rand!(s, frame, i, 2) - 0.5) * TEAR_W * gl)]);
        }
    }
    let pu = Put { flick, tears, split: o.color("split") };

    // the projector: a steel drum on the floor with a lens on top and lights round it
    p.shade(PROJECTOR[0], PROJECTOR[1], PROJECTOR[2], PROJECTOR[3], |x, y, out| {
        let top = js::pow(x / 15.0, 2.0) + js::pow((y + 5.0) / 3.0, 2.0) <= 1.0;
        let side = x.abs() <= 15.0 && y > -5.0 && y <= 0.0;
        if !top && !side {
            return 0;
        }
        if top {
            out.c = if js::pow(x / 15.0, 2.0) + js::pow((y + 5.0) / 3.0, 2.0) > 0.8 {
                h[0]
            } else if y < -6.0 {
                h[5]
            } else {
                h[3]
            };
        } else {
            out.c = if x.abs() > 14.0 || y == 0.0 {
                h[0]
            } else if y == -4.0 {
                h[4]
            } else if x < -6.0 {
                h[3]
            } else if x > 6.0 {
                h[1]
            } else {
                h[2]
            };
        }
        0
    });
    p.ellipse(0.0, LENS + 0.5, LENS_R[0], LENS_R[1], |d: f64, _: f64| if d < 0.4 { WHITE } else if d < 0.8 { c[6] } else { c[4] }, 1.0);
    for i in 0..4 {
        let fi = i as f64;
        let k = 0.5 + 0.5 * js::cos(TAU * (2.0 * ph - fi / 4.0));
        p.px(-9.0 + fi * 6.0, -2.0, if k > 0.7 { c[6] } else { c[3] });
    }
    // the cone of light up to the model: thin, fading as it rises, scanlines climbing it
    let top = cy + rad * CONE_H;
    let mut y = top.ceil();
    while y < LENS {
        let v = (y - LENS) / (top - LENS);
        let w = lerp(CONE_W, rad + CONE_W, v);
        let line_on = (((y + t * 24.0) % 5.0) + 5.0) % 5.0 < 1.0;
        let mut x = (-w).floor();
        while x <= w.ceil() {
            let q = (x + 0.5).abs() / w;
            if q <= 1.0 {
                if q > 1.0 - 1.0 / w {
                    pu.put(p, x, y, if v < 0.5 { c[5] } else { c[4] }, 1.0);
                } else {
                    p.blend(x + 0.5, y + 0.5, if line_on { c[5] } else { c[4] }, (0.05 + 0.12 * (1.0 - v)) * (1.0 - 0.6 * q * q) + if line_on { 0.06 } else { 0.0 });
                }
            }
            x += 1.0;
        }
        y += 1.0;
    }
    p.glow(0.0, LENS, LENS_GLOW[0], c[5], LENS_GLOW[1]);
    // the stage the model stands on: a thin ring where the cone ends
    for i in 0..56 {
        let a = (i as f64 / 56.0) * TAU - ph * TAU;
        let x = js::cos(a) * (rad + STAGE[0]);
        let y = top + js::sin(a) * STAGE[1];
        if i % 7 < 5 {
            pu.put(p, x, y, if js::sin(a) > 0.0 { c[6] } else { c[4] }, if js::sin(a) > 0.0 { 1.0 } else { 0.7 });
        }
    }
    p.glow_line(-rad - STAGE[0], top, rad + STAGE[0], top, STAGE_GLOW[0], c[4], STAGE_GLOW[1]);
    // data bits rising through the cone
    cycle(t, D, o.num("bits") as usize, s + 1.0, |r: &Rng| r.range(0.8, 1.4), |age, life, r, _| {
        let k = age / life;
        let y = lerp(LENS - 2.0, top, k);
        let w = lerp(4.0, rad + 2.0, k);
        let x = r.range(-0.8, 0.8) * w;
        let col = if r.chance(0.3) { WHITE } else { c[5] };
        pu.put(p, x, y, col, js::min(1.0, (1.0 - k) * 2.0));
    });

    // the model: turning once a loop, tilted toward us
    let spin = TAU * o.num("spin") * ph;
    let tilt = o.num("tilt");
    let p3: Vec<[f64; 3]> = verts()
        .iter()
        .map(|&[x, y, z]| {
            let x1 = x * js::cos(spin) + z * js::sin(spin);
            let z1 = -x * js::sin(spin) + z * js::cos(spin);
            let y2 = y * js::cos(tilt) - z1 * js::sin(tilt);
            let z2 = y * js::sin(tilt) + z1 * js::cos(tilt);
            [cx + x1 * rad, cy - y2 * rad, z2]
        })
        .collect();
    // a scan bar climbing through it, twice a loop
    let scan_y = lerp(cy + rad * SCAN_SPAN, cy - rad * SCAN_SPAN, ((ph * o.num("scans")) % 1.0) / 0.8);
    // the faces that face us, filled with scanlines
    for fc in faces() {
        let (a, b, cc) = (p3[fc[0]], p3[fc[1]], p3[fc[2]]);
        let nz = (b[0] - a[0]) * (cc[1] - a[1]) - (b[1] - a[1]) * (cc[0] - a[0]);
        if nz >= 0.0 {
            continue;
        }
        let shade = clamp01(0.3 + 0.7 * ((a[2] + b[2] + cc[2]) / 3.0 + 0.5));
        p.poly(
            &[[a[0], a[1]], [b[0], b[1]], [cc[0], cc[1]]],
            |_x: f64, y: f64| if (y - scan_y).abs() < 2.0 { c[6] } else if shade > 0.6 { c[4] } else { c[3] },
            |_x: f64, y: f64| {
                let yy = y.floor();
                if (yy % 3.0 == 0.0 && !(flick && (js::i32(yy) & 1) != 0)) || (y - scan_y).abs() < 1.5 {
                    1.0
                } else {
                    0.0
                }
            },
        );
    }
    // the edges: the far ones dim, the near ones bright, hot where the scan bar crosses them
    let mut es: Vec<([f64; 3], [f64; 3], f64)> = edges().iter().map(|&[i, j]| (p3[i], p3[j], (p3[i][2] + p3[j][2]) / 2.0)).collect();
    es.sort_by(|a, b| (a.2 - b.2).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
    for (a, b, z) in es {
        let l = js::hypot(b[0] - a[0], b[1] - a[1]);
        let mut d = 0.0;
        while d <= l {
            let x = lerp(a[0], b[0], d / l);
            let y = lerp(a[1], b[1], d / l);
            let hot = (y - scan_y).abs() < 1.5;
            if z < -0.15 {
                pu.put(p, x, y, if hot { c[5] } else { c[3] }, 0.7);
            } else {
                pu.put(p, x, y, if hot { WHITE } else if z > 0.4 { c[6] } else { c[5] }, 1.0);
            }
            d += 0.5;
        }
    }
    for &[x, y, z] in &p3 {
        if z < -0.15 {
            continue;
        }
        pu.put(p, x, y, WHITE, 1.0);
        p.glow(x, y, VERT_GLOW[0], c[5], VERT_GLOW[1]);
    }
    // a dashed data ring round its waist, its far half behind
    for i in 0..64 {
        let a = (i as f64 / 64.0) * TAU + ph * TAU * 2.0;
        let x = cx + js::cos(a) * (rad + DATA_RING[0]);
        let y = cy + DATA_RING[2] + js::sin(a) * DATA_RING[1];
        if (i / 3) % 3 == 2 {
            continue;
        }
        pu.put(p, x, y, if js::sin(a) > 0.0 { if i % 9 == 0 { WHITE } else { c[5] } } else { c[3] }, if js::sin(a) > 0.0 { 1.0 } else { 0.6 });
    }
    // light: the model glows, the scan bar glows, a flicker drops the light too
    let lk = if flick { 0.5 } else { 1.0 };
    p.glow(cx, cy, rad * MODEL_GLOW[0], c[4], MODEL_GLOW[1] * lk * gw);
    p.glow(cx, cy - rad * HEAD_GLOW[0], rad * HEAD_GLOW[1], c[5], HEAD_GLOW[2] * lk * gw);
    if (scan_y - cy).abs() < rad * SCAN_SHOW {
        p.glow_line(cx - rad, scan_y, cx + rad, scan_y, SCAN_GLOW[0], c[5], SCAN_GLOW[1] * lk * gw);
    }
    p.glow(0.0, -2.0, FLOOR_GLOW[0], c[4], FLOOR_GLOW[1] * gw);
}
