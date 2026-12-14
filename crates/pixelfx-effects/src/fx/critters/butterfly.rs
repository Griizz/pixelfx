use super::lib_::{shift, Cells, Grid};
use pixelfx::core::bounds::{halo_reach, rect, sweep, trace};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Butterfly",
        desc: "An iridescent butterfly wanders a loop in bursts of quick wingbeats and slower, lazy glides, its veined, spotted wings shedding a twinkling trail of glowing dust.",
        tags: &["critter", "butterfly", "insect", "flying", "magic", "glow", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#0b0f24", "#16224f", "#1f3f8a", "#2f74c8", "#4fb4f0", "#a0e6ff", "#ffffff"],
            "spots": ["#3a1a08", "#c8641a", "#ffb43c", "#fff0b0"],
            "sweep": 30,
            "bob": 12,
            "beat": 6.3,
            "dust": 56,
            "wings_glow": 1,
            "dust_glow": 1,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "sweep", label: "Flight width", group: "Flight", help: "How far it wanders sideways round the loop.", kind: ControlKind::Num { min: 0.0, max: 40.0, step: 1.0 } },
            Control { key: "bob", label: "Flight height", group: "Flight", help: "How far it wanders up and down.", kind: ControlKind::Num { min: 0.0, max: 18.0, step: 0.5 } },
            Control { key: "beat", label: "Wingbeat rate", group: "Flight", help: "Wingbeats per second in its bursts; it beats at under half that while it glides.", kind: ControlKind::Num { min: 3.0, max: 10.0, step: 0.1 } },
            Control { key: "dust", label: "Wing dust", group: "Dust", help: "Glowing dust shaken off the wings.", kind: ControlKind::Count { min: 1, max: 120 } },
            Control::glow("dust_glow", "Dust"),
            Control::glow("wings_glow", "Wings"),
            Control { key: "palette", label: "Wing palette", group: "Colour", help: "Wing colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "spots", label: "Spot colours", group: "Colour", help: "Colours of the spots and dust.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 3.2;
const CELLS: Cells = Cells::new(-22.0, -20.0, 44, 40);
// the path: a second, faster sway of PATH_SWAY, and the lift of each burst
const PATH_SWAY: f64 = 6.0;
const BURST_LIFT: f64 = 3.0;
// the wings' pixels that can sit in one block of the halo's cells, and the share of the dust alive at once
const WINGS_PX: f64 = 450.0;
const DUST_ALIVE: f64 = 0.45;
// the dust: x spread and sway, y spread, the fall (px/s, px/s²) over its life, the life
const DUST_X: f64 = 9.0;
const DUST_SWAY: f64 = 1.5;
const DUST_Y: [f64; 2] = [-4.0, 8.0];
const DUST_FALL: [f64; 2] = [7.0, 3.0];
const DUST_LIFE: [f64; 2] = [1.0, 1.8];
// the right wings, unfolded, in px from the wing root (y forward is negative)
const FORE: [[f64; 2]; 9] = [[0.0, -1.0], [3.0, -6.0], [8.0, -11.0], [13.0, -12.5], [16.5, -10.5], [16.5, -6.0], [13.0, -1.5], [7.0, 1.0], [2.0, 1.5]];
const HIND: [[f64; 2]; 8] = [[0.0, 1.0], [6.0, 1.5], [11.0, 4.0], [12.5, 8.5], [10.5, 12.5], [6.5, 13.5], [3.0, 11.0], [0.5, 6.0]];

// flight: bursts of quick wingbeats (rising) and lazy glides (sinking), wandering round a loop
const BURSTS: [[f64; 2]; 2] = [[0.0, 0.95], [1.5, 2.55]];
fn flapping(t: f64) -> bool {
    for [a, b] in BURSTS {
        if t >= a && t < b {
            return true;
        }
    }
    false
}
// the wing's fold, 1 flat open .. 0 edge-on: quick deep beats while flapping, slower shallow
// beats while gliding; each stretch holds whole beats, so the wings are open at every switch
const GLIDE_RATE: f64 = 0.45;
const GLIDE_DEPTH: f64 = 0.6;
fn fold(t: f64, beat: f64) -> f64 {
    let t = wrap(t, D);
    let mut a = 0.0;
    for [s, e] in BURSTS.into_iter().chain([[D, D]]) {
        // the glide before this burst, then the burst
        for (lo, hi, rate, depth) in [(a, s, beat * GLIDE_RATE, GLIDE_DEPTH), (s, e, beat, 0.86)] {
            if t >= lo && t < hi {
                let n = js::max(1.0, js::round((hi - lo) * rate));
                let ph = ((t - lo) / (hi - lo)) * n;
                return 1.0 - depth * (0.5 - 0.5 * js::cos(ph * TAU));
            }
        }
        a = e;
    }
    1.0
}
struct At {
    x: f64,
    y: f64,
}
fn at(t: f64, sw: f64, bob: f64) -> At {
    let t = wrap(t, D);
    let a = (t / D) * TAU;
    // a lift while it beats, a sink while it glides, so the path bobs in steps
    let mut lift = 0.0;
    for [s, e] in BURSTS {
        lift += -BURST_LIFT * js::sin(PI * clamp01((t - s) / (e - s)));
    }
    At { x: sw * js::sin(a) + PATH_SWAY * js::sin(3.0 * a), y: bob * js::sin(2.0 * a + 0.4) + lift }
}

// the body along the path, the dust it sheds from every point of it, and the light both throw
fn extent(o: &Opts) -> Extent {
    let (sw, bob) = (o.num("sweep"), o.num("bob"));
    let (x, y) = trace(D, |t| {
        let a = at(t, sw, bob);
        [a.x, a.y]
    });
    let body = sweep(CELLS.extent(), [js::round(x[0]), js::round(x[1])], [js::round(y[0]), js::round(y[1])]);
    let life = DUST_LIFE[1];
    let dust = rect([x[0] - DUST_X - DUST_SWAY, x[1] + DUST_X + DUST_SWAY], [y[0] + DUST_Y[0], y[1] + DUST_Y[1] + DUST_FALL[0] * life + DUST_FALL[1] * life * life]);
    let dust = dust.grow(0.5);
    body.union(halo_reach(body, WINGS_PX, o.num("wings_glow"))).union(dust).union(halo_reach(dust, o.num("dust") * DUST_ALIVE, o.num("dust_glow")))
}

fn in_poly(pts: &[[f64; 2]], x: f64, y: f64) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let [xi, yi] = pts[i];
        let [xj, yj] = pts[j];
        if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}
fn edge_dist(pts: &[[f64; 2]], x: f64, y: f64) -> f64 {
    let mut m = f64::INFINITY;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let [ax, ay] = pts[j];
        let [bx, by] = pts[i];
        let dx = bx - ax;
        let dy = by - ay;
        let l2r = dx * dx + dy * dy;
        let l2 = if l2r != 0.0 && !l2r.is_nan() { l2r } else { 1.0 };
        let u = clamp01(((x - ax) * dx + (y - ay) * dy) / l2);
        let px = ax + dx * u - x;
        let py = ay + dy * u - y;
        m = js::min(m, js::hypot(px, py));
        j = i;
    }
    m
}

const FSPOTS: [[f64; 2]; 4] = [[13.2, -10.2], [15.2, -8.4], [14.6, -5.6], [11.6, -11.4]];
fn wing_color(c: &[u32], sp: &[u32], hind: bool, u: f64, v: f64) -> u32 {
    let pts: &[[f64; 2]] = if hind { &HIND } else { &FORE };
    let e = edge_dist(pts, u, v);
    let r = js::hypot(u, v);
    let ang = js::atan2(v, u);
    if e < 1.0 {
        return c[0];
    }
    if !hind {
        if u + v * -0.45 > 14.2 || (r > 12.5 && v < -4.0) {
            for [sx, sy] in FSPOTS {
                if js::hypot(u - sx, v - sy) < 0.9 {
                    return c[6];
                }
            }
            return c[0];
        }
    } else {
        if e < 2.0 && r > 8.0 {
            return if js::sin(ang * 10.0) > 0.5 { c[5] } else { c[1] };
        }
        let d = js::hypot(u - 7.6, v - 9.4);
        if d < 0.7 {
            return c[6];
        }
        if d < 1.4 {
            return c[0];
        }
        if d < 2.2 {
            return sp[2];
        }
    }
    let vas: [f64; 3] = if hind { [0.5, 1.0, 1.45] } else { [-1.2, -0.75, -0.3] };
    for va in vas {
        if (ang - va).abs() * r < 0.45 && r > 3.5 {
            return c[1];
        }
    }
    if r < 3.0 {
        return c[2];
    }
    if r < 6.0 {
        return c[3];
    }
    if !hind && e < 2.4 && v < -3.0 {
        return c[5];
    }
    c[4]
}

fn butterfly(g: &mut Grid, c: &[u32], sp: &[u32], w: f64) {
    g.clear();
    for s in [-1.0, 1.0] {
        for hind in [true, false] {
            let pts: &[[f64; 2]] = if hind { &HIND } else { &FORE };
            g.shade(-20.0, -15.0, 20.0, 16.0, |x, y, _| {
                if js::sign(x + 0.001) != s {
                    return 0;
                }
                let u = (x.abs() - 1.0) / w;
                let v = y;
                if u < 0.0 || !in_poly(pts, u, v) {
                    return 0;
                }
                let mut col = wing_color(c, sp, hind, u, v);
                // folding up, the far side of each wing turns away from the light
                if w < 0.5 && col != c[0] {
                    col = mix(col, c[1], (0.5 - w) * 1.6);
                }
                col
            });
        }
    }
    // the body: a fuzzy thorax, a tapering abdomen, a round head, curled antennae with bright tips
    g.ellipse(0.0, 0.5, 1.6, 2.6, |nx: f64, ny: f64| if nx + ny < -0.4 { c[3] } else { c[1] }, 1.0);
    for y in 3..10 {
        let fy = y as f64;
        g.set(-1.0, fy, if y < 6 { c[2] } else { c[1] }, 1.0, 0.0);
        if y < 8 {
            g.set(0.0, fy, c[1], 1.0, 0.0);
        }
    }
    g.set(-1.0, -3.0, c[3], 1.0, 0.0);
    g.set(0.0, -3.0, c[2], 1.0, 0.0);
    g.set(-1.0, -4.0, c[2], 1.0, 0.0);
    g.set(0.0, -4.0, c[1], 1.0, 0.0);
    for s in [-1.0, 1.0] {
        let tip = [s * 4.0 - (if s > 0.0 { 0.0 } else { 1.0 }), -9.5];
        g.line(if s > 0.0 { 0.0 } else { -1.0 }, -5.0, tip[0], tip[1], c[2], 1.0);
        g.set(tip[0], tip[1], c[6], 1.0, 0.0);
    }
    g.outline(c[0], 1.0);
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let sp = fit(&o.ramp("spots"), 4);
    let (sw, bob, gl) = (o.num("sweep"), o.num("bob"), o.num("wings_glow"));
    let dg = o.num("dust_glow");
    let s = at(t, sw, bob);
    let w = fold(t, o.num("beat"));
    p.on(Layer::Front);
    // a trail of glowing dust shaken off the wings, drifting down and twinkling out
    cycle(t, D, o.num("dust") as usize, seed * 7.0 + 1.0, |r: &Rng| r.range(DUST_LIFE[0], DUST_LIFE[1]), |age, l, r, i| {
        let born = wrap(t - age, D);
        let b = at(born, sw, bob);
        let k = age / l;
        if !flapping(born) && r.chance(0.45) {
            return;
        }
        let fi = i as f64;
        let x = b.x + r.range(-DUST_X, DUST_X) + js::sin(age * 3.0 + fi) * DUST_SWAY;
        let y = b.y + r.range(DUST_Y[0], DUST_Y[1]) + DUST_FALL[0] * age + DUST_FALL[1] * age * age;
        let tw = 0.5 + 0.5 * js::sin(age * 11.0 + fi * 2.1);
        let a = js::min(1.0, k * 8.0) * (1.0 - k);
        let col = if tw > 0.7 {
            c[6]
        } else if r.chance(0.3) {
            sp[2]
        } else {
            c[5]
        };
        p.glowing(dg * tw, |p| {
            p.dot(x, y, col, a * 1.2);
            if i % 9 == 0 && tw > 0.85 && k < 0.5 {
                sparkle(p, x, y, 2.0, c[6], c[5], 0.0);
            }
        });
    });
    p.on(Layer::Base);
    let mut g = CELLS.grid();
    butterfly(&mut g, &c, &sp, w);
    // the wings shine, brighter when they open
    p.glowing(gl * (0.55 + 0.45 * w), |p| g.draw(p, 1.0, s.x, s.y));
}
