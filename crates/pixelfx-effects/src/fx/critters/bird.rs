use super::lib_::{shift, Cells, Grid};
use pixelfx::core::bounds::{reach, rect, sweep};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Bird",
        desc: "A songbird flies in place: bursts of wingbeats that lift its body on each downstroke, a glide on spread wings, its tail fanning, a loose feather drifting away.",
        tags: &["critter", "bird", "flying", "animal", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#0a0e1e", "#18244a", "#24407a", "#3466aa", "#5a94d4", "#9cc8f0", "#eaf6ff"],
            "breast": ["#4a1a0e", "#a8441c", "#e8783a", "#ffb070"],
            "flaps": 4,
            "glide": 1.5,
            "bob": 1,
            "fan": 1,
            "feather": true,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "flaps", label: "Wingbeats", group: "Flight", help: "Wingbeats in each burst before the glide.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "glide", label: "Flapping time", group: "Flight", help: "Seconds of flapping before it glides on spread wings.", kind: ControlKind::Num { min: 0.6, max: 2.1, step: 0.05 } },
            Control { key: "bob", label: "Body lift", group: "Flight", help: "How far the body lifts on each downstroke.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "fan", label: "Tail fan", group: "Body", help: "How far the tail feathers fan.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "feather", label: "Loose feather", group: "Body", help: "A feather drifts off and rocks down.", kind: ControlKind::Flag },
            Control { key: "palette", label: "Plumage palette", group: "Colour", help: "Back and wing colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "breast", label: "Breast palette", group: "Colour", help: "Breast colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 2.4;
const CELLS: Cells = Cells::new(-26.0, -26.0, 52, 46);
// the body rises LIFT_STEP a bob for each of up to LIFT_STEPS downstrokes in a row, sinks LIFT_GLIDE in the glide
const LIFT_STEP: f64 = 0.45;
const LIFT_STEPS: usize = 6;
const LIFT_GLIDE: f64 = 2.2;
const LIFT_BASE: f64 = 1.2;
// the tail's feathers: root, length, half-width, how far they fan (`TAIL_SWING.0 + .1 sin`, times the fan) and turn
const TAIL_X: f64 = -7.0;
const TAIL_Y: f64 = -1.0;
const TAIL_LEN: f64 = 9.0;
const TAIL_HALF: f64 = 1.2;
const TAIL_SWING: [f64; 2] = [0.25, 0.35];
const TAIL_TURN: f64 = 0.1;
// the body's box, the beak's tip, the loose feather's drift (start, speed, sway per axis) and life, the moon glow
const BODY_BOX: [f64; 4] = [-10.0, -9.0, 12.0, 6.0];
const BEAK_X: f64 = 14.5;
const FEATHER_X: [f64; 3] = [-6.0, 14.0, 3.0];
const FEATHER_Y: [f64; 3] = [4.0, 9.0, 1.5];
const FEATHER_LIFE: f64 = 1.8;
const FEATHER_HALF: f64 = 2.6;
const MOON: [f64; 3] = [2.0, -6.0, 16.0];
type Pts = [[f64; 2]; 8];
// the near wing's key poses, points from the shoulder: leading edge to the tip, then the trailing feathers back
const UP: Pts = [[0.0, 0.0], [-1.0, -8.0], [-5.0, -15.0], [-8.0, -13.5], [-10.5, -10.5], [-11.0, -7.0], [-9.0, -3.0], [-6.0, 1.0]];
const MID: Pts = [[0.0, 0.0], [-3.0, -2.5], [-9.0, -2.5], [-10.5, -0.5], [-10.0, 1.2], [-8.5, 2.0], [-7.0, 2.2], [-5.0, 2.0]];
const DOWN: Pts = [[0.0, 0.0], [-1.0, 6.0], [-3.5, 12.0], [-6.0, 11.0], [-7.5, 8.5], [-8.0, 6.0], [-7.0, 3.0], [-5.0, 2.0]];
const FOLD: Pts = [[0.0, 0.0], [-3.0, -4.0], [-10.0, -5.5], [-11.0, -4.0], [-10.0, -2.5], [-8.5, -1.0], [-7.0, 0.5], [-5.0, 1.5]];
const GLIDE_P: Pts = [[0.0, 0.0], [-2.0, -5.0], [-7.0, -10.0], [-10.0, -9.0], [-12.0, -6.5], [-11.5, -3.5], [-9.0, -1.0], [-6.0, 1.0]];
fn mix_pose(a: &Pts, b: &Pts, u: f64) -> Pts {
    std::array::from_fn(|i| [lerp(a[i][0], b[i][0], u), lerp(a[i][1], b[i][1], u)])
}
// flapping until GLIDE, then a glide on spread wings
struct Wing {
    pts: Pts,
    down: bool,
    u: f64,
}
fn wing(t: f64, flaps: f64, glide: f64) -> Wing {
    let t = wrap(t, D);
    if t < glide {
        let u = ((t / glide) * flaps) % 1.0;
        // a quick downstroke through the stretched-out middle, a slower upstroke folded close
        if u < 0.4 {
            let k = ease::in_out_sine(u / 0.4);
            return Wing { pts: if k < 0.5 { mix_pose(&UP, &MID, k * 2.0) } else { mix_pose(&MID, &DOWN, k * 2.0 - 1.0) }, down: true, u };
        }
        let k = ease::in_out_sine((u - 0.4) / 0.6);
        return Wing { pts: if k < 0.5 { mix_pose(&DOWN, &FOLD, k * 2.0) } else { mix_pose(&FOLD, &UP, k * 2.0 - 1.0) }, down: false, u };
    }
    let g = (t - glide) / (D - glide);
    let into = smooth(0.0, 0.15, g);
    let out = smooth(0.85, 1.0, g);
    Wing { pts: mix_pose(&mix_pose(&UP, &GLIDE_P, into), &UP, out), down: false, u: 0.0 }
}
// the body rises as the wings push down, and sinks a touch through the glide
fn lift(t: f64, flaps: f64, glide: f64, bob: f64) -> f64 {
    let t = wrap(t, D);
    let mut y = 0.0;
    for k in 0..LIFT_STEPS {
        if wing(t - k as f64 * 0.02, flaps, glide).down {
            y -= LIFT_STEP * bob;
        }
    }
    if t >= glide {
        y += LIFT_GLIDE * js::sin(PI * ((t - glide) / (D - glide)));
    }
    y + LIFT_BASE
}

// what the near and far wing, the tail, body and beak cover in the grid (outline included), where the body can sit,
// the loose feather and the moon glow
fn geometry(o: &Opts) -> Geometry {
    let bob = o.num("bob");
    let (mut wx, mut wy) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    for pose in [&UP, &MID, &DOWN, &FOLD, &GLIDE_P] {
        for &[x, y] in pose {
            for (f1, fk) in [(0.0, 1.0), (1.0, 0.85)] {
                let (px, py) = (SH[0] + x - f1, SH[1] + y * fk - f1);
                wx = [wx[0].min(px), wx[1].max(px)];
                wy = [wy[0].min(py), wy[1].max(py)];
            }
        }
    }
    let fan = o.num("fan") * (TAIL_SWING[0] + TAIL_SWING[1]);
    let turn = fan * 0.5 + TAIL_TURN;
    let tail_y = TAIL_LEN * js::sin(turn) + TAIL_HALF;
    let parts = rect(wx, wy)
        .union(rect([TAIL_X - TAIL_LEN, TAIL_X], [TAIL_Y - tail_y, TAIL_Y + tail_y]))
        .union(rect([BODY_BOX[0], BEAK_X], [BODY_BOX[1], BODY_BOX[3]]))
        .grow(1.5)
        .intersect(CELLS.extent());
    let ly = [LIFT_BASE - LIFT_STEPS as f64 * LIFT_STEP * bob, LIFT_BASE + LIFT_GLIDE];
    let mut e = sweep(parts, [0.0; 2], [js::round(ly[0]), js::round(ly[1])]).union(sweep(reach(MOON[0], MOON[1], MOON[2]), [0.0; 2], ly));
    if o.flag("feather") {
        let fx = [FEATHER_X[0] - FEATHER_X[1] * FEATHER_LIFE - FEATHER_X[2], FEATHER_X[0] + FEATHER_X[2]];
        let fy = [FEATHER_Y[0] - FEATHER_Y[2] * FEATHER_LIFE, FEATHER_Y[0] + (FEATHER_Y[1] + FEATHER_Y[2]) * FEATHER_LIFE];
        e = e.union(rect(fx, fy).grow(FEATHER_HALF + 1.0));
    }
    e.slack().geometry()
}

const SH: [f64; 2] = [1.0, -2.0];
fn wing_pts(w: &Wing, far: bool) -> Vec<[f64; 2]> {
    let f1 = if far { 1.0 } else { 0.0 };
    let fk = if far { 0.85 } else { 1.0 };
    w.pts.iter().map(|&[x, y]| [SH[0] + x - f1, SH[1] + y * fk - f1]).collect()
}

fn in_body(x: f64, y: f64) -> bool {
    js::pow((x + 1.0) / 8.5, 2.0) + js::pow(y / 5.2, 2.0) <= 1.0 || js::pow(x - 6.5, 2.0) + js::pow(y + 3.0, 2.0) <= js::pow(4.6, 2.0)
}

fn bird(g: &mut Grid, c: &[u32], br: &[u32], t: f64, w: &Wing, fan: f64) {
    let beak = hex("#f0b030");
    let beakd = hex("#a86a18");
    g.clear();
    // the far wing, behind the body and in shadow
    g.poly(&wing_pts(w, true), c[1], 1.0);
    // the tail: three feathers fanning as it brakes and lifts
    let tf = (TAIL_SWING[0] + TAIL_SWING[1] * js::sin((t / D) * TAU * 2.0)) * fan;
    for i in 0..3 {
        let fi = i as f64;
        let a = PI + (fi - 1.0) * tf * 0.5 + TAIL_TURN;
        let l = TAIL_LEN - (fi - 1.0).abs();
        g.poly(
            &[[TAIL_X, -2.4], [TAIL_X + js::cos(a) * l, TAIL_Y + js::sin(a) * l - TAIL_HALF], [TAIL_X + js::cos(a) * l, TAIL_Y + js::sin(a) * l + TAIL_HALF], [TAIL_X, 0.6]],
            if i == 0 { c[3] } else { c[2] },
            1.0,
        );
    }
    // body and head: a blue back lit from above, a rust breast, a pale belly
    g.shade(BODY_BOX[0], BODY_BOX[1], BODY_BOX[2], BODY_BOX[3], |x, y, _| {
        if !in_body(x, y) {
            return 0;
        }
        let top = !in_body(x, y - 2.2);
        let under = !in_body(x + 0.5, y + 1.6);
        if y > -0.5 && x > -2.5 {
            return if under {
                br[1]
            } else if x > 3.0 && y < 2.0 {
                br[3]
            } else {
                br[2]
            };
        }
        if y > 1.5 {
            return if under { c[4] } else { c[5] };
        }
        if top {
            if x > 2.0 {
                c[5]
            } else {
                c[4]
            }
        } else if y < -3.5 && x > 3.0 {
            c[4]
        } else {
            c[3]
        }
    });
    // beak, eye with a glint, a dark cap stripe
    g.poly(&[[10.5, -4.5], [BEAK_X, -3.0], [10.5, -2.0]], |_: f64, y: f64| if y < -3.0 { beak } else { beakd }, 1.0);
    g.set(8.0, -4.0, c[0], 1.0, 0.0);
    g.set(8.0, -5.0, c[6], 1.0, 0.0);
    g.set(9.0, -4.0, c[0], 1.0, 0.0);
    g.line(5.0, -7.0, 9.0, -6.5, c[2], 1.0);
    // the near wing: lit along its leading edge, the flight feathers splayed at the tips
    let wp = wing_pts(w, false);
    let edge = |x: f64, y: f64| {
        let mut m = f64::INFINITY;
        for i in 1..3 {
            let [ax, ay] = wp[i - 1];
            let [bx, by] = wp[i];
            let dx = bx - ax;
            let dy = by - ay;
            let l2r = dx * dx + dy * dy;
            let l2 = if l2r != 0.0 && !l2r.is_nan() { l2r } else { 1.0 };
            let u = clamp01(((x - ax) * dx + (y - ay) * dy) / l2);
            m = js::min(m, js::hypot(ax + dx * u - x, ay + dy * u - y));
        }
        m
    };
    g.poly(
        &wp,
        |x: f64, y: f64| {
            let d = edge(x, y);
            if d < 1.2 {
                c[5]
            } else if d < 3.0 {
                c[4]
            } else {
                c[3]
            }
        },
        1.0,
    );
    // the flight feathers: dark lines splaying from the wrist to the trailing edge
    for i in 3..7 {
        g.line(wp[1][0], wp[1][1], lerp(wp[1][0], wp[i][0], 0.92), lerp(wp[1][1], wp[i][1], 0.92), c[2], 1.0);
    }
    g.outline(c[0], 1.0);
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let t = shift(time, D, o.num("seed"));
    let c = fit(&o.ramp("palette"), 7);
    let br = fit(&o.ramp("breast"), 4);
    let (flaps, glide, bob) = (o.num("flaps"), o.num("glide"), o.num("bob"));
    let w = wing(t, flaps, glide);
    let y = lift(t, flaps, glide, bob);
    let mut g = CELLS.grid();
    // on the downstroke, a see-through echo of the wing a moment before smears the beat
    if w.down && w.u > 0.1 {
        let s = t - 0.05;
        let ws = wing(s, flaps, glide);
        g.clear();
        g.poly(&wing_pts(&ws, false), c[6], 1.0);
        g.a.fill(0.42);
        g.draw(p, 1.0, 0.0, js::round(lift(s, flaps, glide, bob)));
    }
    bird(&mut g, &c, &br, t, &w, o.num("fan"));
    g.draw(p, 1.0, 0.0, js::round(y));
    // a loose feather drifts off and rocks down out of sight
    let fa = wrap(t - 0.45, D);
    if o.flag("feather") && fa < FEATHER_LIFE {
        let fx = FEATHER_X[0] - FEATHER_X[1] * fa - FEATHER_X[2] * js::sin(fa * 5.0);
        let fy = FEATHER_Y[0] + FEATHER_Y[1] * fa + FEATHER_Y[2] * js::cos(fa * 5.0) * fa;
        let rock = js::sin(fa * 5.0) * 0.8;
        let a = js::min(1.0, (FEATHER_LIFE - fa) * 2.0);
        for i in -2..=2 {
            let fi = i as f64;
            p.dot(fx + fi * js::cos(rock), fy + fi * js::sin(rock) * 0.8, if i < 0 { c[5] } else { c[4] }, a);
        }
        p.dot(fx + FEATHER_HALF * js::cos(rock), fy + FEATHER_HALF * js::sin(rock) * 0.8, c[3], a);
    }
    // a little moonlight on its back
    p.glow(MOON[0], y + MOON[1], MOON[2], c[5], 0.12);
}
