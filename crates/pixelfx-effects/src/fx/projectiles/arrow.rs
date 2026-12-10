use super::lib_::beat;
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Arrow",
        desc: "An arrow in flight: a steel broadhead catching the light, a wooden shaft, fletching fluttering in the wind, streaks of air peeling off its head and swirling off its feathers.",
        tags: &["projectile", "arrow", "bow", "medieval", "directional", "loop"],
        size: [112.0, 32.0],
        origin: [ORIGIN_X, 16.0],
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
            Control { key: "wood", label: "Shaft colours", group: "Shaft", help: "Wood ramp of the shaft.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Fletching colours", group: "Shaft", help: "Ramp of the feathers.", kind: ControlKind::Palette },
        ],
        layers_fn: Some(layers),
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 0.6;
const ORIGIN_X: f64 = 92.0;

// the arrow, nose right, tip at (0, 0): fletching (three poses for the flutter), shaft, binding, broadhead
const HEAD: &[&str] = &["..LL....", "..sLLL..", "bbsSSSSW", "..dDDD..", "..DD...."];
const FLETCH: [&[&str]; 3] = [
    &["AAa.........", ".aAAa.......", "..aaAAa.....", "nkkkkkkkkkkk", "..cCCc......", ".cCCc.......", "CCc........."],
    &[".AAa........", "..aAAa......", "..aaAAAa....", "nkkkkkkkkkkk", "..cCCCc.....", "..cCCc......", ".CCc........"],
    &["AAAa........", "aAAa........", ".aaAAa......", "nkkkkkkkkkkk", "..ccCc......", "cCCc........", "CCc........."],
];

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let pl = fit(&o.ramp("palette"), 4);
    let w = fit(&o.ramp("wood"), 4);
    let st = fit(&o.ramp("steel"), 4);
    let wind = o.color("wind");
    let s = o.num("seed");
    let fr = (t * 30.0 + 1e-6).floor();
    let ph = t / D;
    let left = -ORIGIN_X + 2.0;
    let len_: f64 = 36.0;
    let streak_len = o.num("streak_len");

    // streaks of air peeling off the head and the fletching, stretching back and thinning
    beat(t, D, o.num("streaks") as usize, s, |r: &Rng| r.range(0.14, 0.26), |age, life, r, _| {
        let k = age / life;
        let top = if r.chance(0.5) { -1.0 } else { 1.0 };
        let from = if r.chance(0.6) { -3.0 } else { -len_ + 6.0 };
        let x0 = from - age * r.range(160.0, 240.0);
        let len = r.range(8.0, 16.0) * (0.5 + k) * streak_len;
        let y = 0.5 + top * (r.range(3.0, 5.0) + k * r.range(1.0, 2.5));
        if x0 - len < left {
            return;
        }
        let c = if k < 0.4 { wind } else { mix(wind, hex("#2a2540"), (k - 0.4) * 1.2) };
        p.line(x0, y, x0 - len, y, |u: f64| if u < 0.25 && k < 0.4 { mix(wind, WHITE, 0.5) } else { c }, |u: f64| if u < 0.65 { 1.0 } else { (1.0 - u) / 0.35 });
    });
    // little eddies spinning off the feathers
    beat(t, D, o.num("eddies") as usize, s + 3.0, |r: &Rng| r.range(0.15, 0.25), |age, life, r, _| {
        let k = age / life;
        let cx = -len_ - 2.0 - age * r.range(100.0, 150.0);
        let cy = 0.5 + r.sign() * r.range(2.0, 4.0);
        let a = age * 30.0 + r.range(0.0, TAU);
        let rr = 1.2 + k * 1.5;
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
    if g < 0.25 && o.flag("glint") {
        sparkle(p, -5.0 + g * 16.0, -1.0, 1.0 + js::round(2.0 * js::sin((g / 0.25) * PI)), WHITE, st[3], 0.25);
    }
}

// the blade glint is the only light
fn layers(o: &Opts) -> &'static [Layer] {
    if o.flag("glint") {
        &[Layer::Base, Layer::Light]
    } else {
        &[Layer::Base]
    }
}
