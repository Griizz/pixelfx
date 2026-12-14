use super::lib_::beat;
use pixelfx::core::bounds::{halo_reach, reach, rect, sweep};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Arrow",
        desc: "An arrow in flight: a steel broadhead catching the light, a wooden shaft, fletching fluttering in the wind, streaks of air peeling off its head and swirling off its feathers.",
        tags: &["projectile", "arrow", "bow", "medieval", "directional", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#7a1f2c", "#b8323c", "#e8e2d6", "#ffffff"],
            "wood": ["#3a2414", "#6e4422", "#a8723c", "#d8a868"],
            "steel": ["#2e3648", "#5a6680", "#9aa6ba", "#dfe7f2"],
            "wind": "#b8c8e8",
            "streaks": 9,
            "streak_len": 1,
            "eddies": 6,
            "glint": true,
            "head_glow": 1,
            "seed": 3
        }"##,
        steps: &[("streak_len", Step::Num(0.1))],
        controls: &[
            Control { key: "streaks", label: "Air streaks", group: "Wind", help: "How many streaks of air peel off the head and feathers.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "streak_len", label: "Streak length", group: "Wind", help: "Stretches or shortens the streaks.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control { key: "eddies", label: "Eddies", group: "Wind", help: "Little whirls spinning off the feathers.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "wind", label: "Wind colour", group: "Wind", help: "Colour of the air streaks and eddies.", kind: ControlKind::Color },
            Control { key: "glint", label: "Blade glint", group: "Head", help: "A sparkle running down the broadhead.", kind: ControlKind::Flag },
            Control { key: "steel", label: "Head colours", group: "Head", help: "Steel ramp of the broadhead.", kind: ControlKind::Palette },
            Control::glow("head_glow", "Head"),
            Control { key: "wood", label: "Shaft colours", group: "Shaft", help: "Wood ramp of the shaft.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Fletching colours", group: "Shaft", help: "Ramp of the feathers.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 0.6;
// the old canvas reached this far behind the tip; what lies past it is not drawn
const ORIGIN_X: f64 = 92.0;

// what reaches: the shaft's length, the air streaks (where they leave, speed, life, length, row), the eddies (speed,
// life, row, radius) and the glint (where it runs, arm)
const SHAFT: f64 = 36.0;
const STREAK_AT: [f64; 2] = [-3.0, 6.0];
const STREAK_V: [f64; 2] = [160.0, 240.0];
const STREAK_LIFE: [f64; 2] = [0.14, 0.26];
const STREAK_LEN: [f64; 2] = [8.0, 16.0];
const STREAK_STRETCH: [f64; 2] = [0.5, 1.0];
const STREAK_Y: [f64; 2] = [3.0, 5.0];
const STREAK_Y_RISE: [f64; 2] = [1.0, 2.5];
const EDDY_V: [f64; 2] = [100.0, 150.0];
const EDDY_LIFE: [f64; 2] = [0.15, 0.25];
const EDDY_Y: [f64; 2] = [2.0, 4.0];
const EDDY_R: [f64; 2] = [1.2, 1.5];
const GLINT_RUN: [f64; 2] = [-5.0, 16.0];
const GLINT_ARM: [f64; 2] = [1.0, 2.0];
const GLINT_SPAN: f64 = 0.25;
// the most pixels of the glint inside one block of the halo's cells
const GLINT_PX: f64 = 17.0;

// the arrow, nose right, tip at (0, 0): fletching (three poses for the flutter), shaft, binding, broadhead
const HEAD: &[&str] = &["..LL....", "..sLLL..", "bbsSSSSW", "..dDDD..", "..DD...."];
const FLETCH: [&[&str]; 3] = [
    &["AAa.........", ".aAAa.......", "..aaAAa.....", "nkkkkkkkkkkk", "..cCCc......", ".cCCc.......", "CCc........."],
    &[".AAa........", "..aAAa......", "..aaAAAa....", "nkkkkkkkkkkk", "..cCCCc.....", "..cCCc......", ".CCc........"],
    &["AAAa........", "aAAa........", ".aaAAa......", "nkkkkkkkkkkk", "..ccCc......", "cCCc........", "CCc........."],
];

// the shaft, the feathers and the head, the air streaks (held to the old canvas's left edge) and eddies, the glint
fn extent(o: &Opts) -> Extent {
    let left = -ORIGIN_X + 2.0;
    let mut e = rect([-SHAFT + 11.0, -7.0], [0.0, 1.0]).union(rect([-SHAFT, -SHAFT + 12.0], [-3.0, 4.0])).union(rect([-7.0, 1.0], [-2.0, 3.0]));
    if o.num("streaks") > 0.0 {
        let row = STREAK_Y[1] + STREAK_Y_RISE[1];
        let far = -SHAFT + STREAK_AT[1] - STREAK_V[1] * STREAK_LIFE[1] - STREAK_LEN[1] * (STREAK_STRETCH[0] + STREAK_STRETCH[1]) * o.num("streak_len");
        e = e.union(rect([far.max(left), STREAK_AT[0]], [0.5 - row, 0.5 + row]).grow(1.0));
    }
    if o.num("eddies") > 0.0 {
        let r = EDDY_R[0] + EDDY_R[1];
        let row = EDDY_Y[1] + r;
        let at = -SHAFT - 2.0;
        e = e.union(rect([(at - EDDY_V[1] * EDDY_LIFE[1] - r).max(left + 4.0), at + r], [0.5 - row, 0.5 + row]).grow(1.0));
    }
    if o.flag("glint") {
        let n = GLINT_ARM[0] + GLINT_ARM[1];
        let glint = sweep(reach(0.0, -1.0, n + 1.0), [GLINT_RUN[0], GLINT_RUN[0] + GLINT_SPAN * GLINT_RUN[1]], [0.0, 0.0]);
        e = e.union(glint).union(halo_reach(glint, GLINT_PX, o.num("head_glow")));
    }
    e
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let pl = fit(&o.ramp("palette"), 4);
    let w = fit(&o.ramp("wood"), 4);
    let st = fit(&o.ramp("steel"), 4);
    let wind = o.color("wind");
    let s = o.num("seed");
    let fr = (t * 30.0 + 1e-6).floor();
    let ph = t / D;
    let left = -ORIGIN_X + 2.0;
    let len_: f64 = SHAFT;
    let streak_len = o.num("streak_len");

    // streaks of air peeling off the head and the fletching, stretching back and thinning
    beat(t, D, o.num("streaks") as usize, s, |r: &Rng| r.range(STREAK_LIFE[0], STREAK_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let top = if r.chance(0.5) { -1.0 } else { 1.0 };
        let from = if r.chance(0.6) { STREAK_AT[0] } else { -len_ + STREAK_AT[1] };
        let x0 = from - age * r.range(STREAK_V[0], STREAK_V[1]);
        let len = r.range(STREAK_LEN[0], STREAK_LEN[1]) * (STREAK_STRETCH[0] + k) * streak_len;
        let y = 0.5 + top * (r.range(STREAK_Y[0], STREAK_Y[1]) + k * r.range(STREAK_Y_RISE[0], STREAK_Y_RISE[1]));
        if x0 - len < left {
            return;
        }
        let c = if k < 0.4 { wind } else { mix(wind, hex("#2a2540"), (k - 0.4) * 1.2) };
        p.line(x0, y, x0 - len, y, |u: f64| if u < 0.25 && k < 0.4 { mix(wind, WHITE, 0.5) } else { c }, |u: f64| if u < 0.65 { 1.0 } else { (1.0 - u) / 0.35 });
    });
    // little eddies spinning off the feathers
    beat(t, D, o.num("eddies") as usize, s + 3.0, |r: &Rng| r.range(EDDY_LIFE[0], EDDY_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let cx = -len_ - 2.0 - age * r.range(EDDY_V[0], EDDY_V[1]);
        let cy = 0.5 + r.sign() * r.range(EDDY_Y[0], EDDY_Y[1]);
        let a = age * 30.0 + r.range(0.0, TAU);
        let rr = EDDY_R[0] + k * EDDY_R[1];
        if cx < left + 4.0 {
            return;
        }
        for i in 0..4 {
            let fi = i as f64;
            p.dot(cx + js::cos(a + fi * 0.5) * rr, cy + js::sin(a + fi * 0.5) * rr, wind, (1.0 - k) * (1.0 - fi * 0.2));
        }
    });

    // the shaft with a lit top line
    p.line(-len_ + 11.0, 0.0, -7.0, 0.0, w[2], 1.0);
    let mut x = -len_ + 14.0;
    while x < -8.0 {
        p.px(x, 0.0, w[3]);
        x += 6.0;
    }
    // the fletching flutters through its poses, faster than the frame rate can quite catch
    let pose = FLETCH[(rand!(fr, s) * 3.0).floor() as usize];
    p.sprite(pose, &[('a', pl[2]), ('A', pl[3]), ('c', pl[0]), ('C', pl[1]), ('k', w[1]), ('n', w[0])], -len_, -3.0, &SpriteOpts::default());
    // the binding and the broadhead: a lit upper bevel, a shaded lower one, a white point
    p.sprite(HEAD, &[('L', st[3]), ('s', st[2]), ('S', st[2]), ('d', st[0]), ('D', st[1]), ('b', w[0]), ('W', WHITE)], -7.0, -2.0, &SpriteOpts::default());
    // a glint runs down the blade now and then
    let g = (ph * 2.0) % 1.0;
    if g < GLINT_SPAN && o.flag("glint") {
        p.glowing(o.num("head_glow"), |p| sparkle(p, GLINT_RUN[0] + g * GLINT_RUN[1], -1.0, GLINT_ARM[0] + js::round(GLINT_ARM[1] * js::sin((g / GLINT_SPAN) * PI)), WHITE, st[3], 0.0));
    }
}

