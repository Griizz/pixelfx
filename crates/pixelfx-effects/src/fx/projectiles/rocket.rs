// The spark and fire-ball recipes are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{beat, cloud, pixel_shape, spark, wake, CloudOpts, CloudPuff, PixelShape};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Rocket",
        desc: "A steel rocket roars along: a flickering jet with shock diamonds and a white-hot nozzle, a thick billowing smoke trail lit by the flame, sparks shed behind.",
        tags: &["projectile", "rocket", "missile", "smoke", "fire", "directional", "loop"],
        size: [288.0, 76.0],
        origin: [ORIGIN_X, 42.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "metal": ["#0f0d16", "#25243a", "#3e4058", "#61667f", "#8e97b0", "#c4cce0", "#f2f6ff"],
            "paint": ["#3a0d14", "#7c1a22", "#bd2f2c", "#ec5a45", "#ff9b7e"],
            "smoke": ["#26222e", "#3d3846", "#5a5463", "#7e7887", "#a7a1ad", "#d0cad2", "#f1ecee"],
            "speed": 120,
            "flame": 22,
            "smoke_puffs": 66,
            "smoke_density": 1.3,
            "embers": 9,
            "tongues": 30,
            "sparks": 30,
            "seed": 5
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        steps: &[("smoke_density", Step::Num(0.1))],
        controls: &[
            Control { key: "speed", label: "Speed", group: "Rocket", help: "Flight speed; smoke and sparks are left further behind when it is fast.", kind: ControlKind::Num { min: 40.0, max: 300.0, step: 10.0 } },
            Control { key: "metal", label: "Body colours", group: "Rocket", help: "Steel ramp of the body and fins.", kind: ControlKind::Palette },
            Control { key: "paint", label: "Paint colours", group: "Rocket", help: "Ramp of the painted nose and band.", kind: ControlKind::Palette },
            Control { key: "flame", label: "Flame length", group: "Jet", help: "Mean length of the jet in pixels.", kind: ControlKind::Num { min: 10.0, max: 34.0, step: 1.0 } },
            Control { key: "tongues", label: "Flame tongues", group: "Jet", help: "Tongues of flame torn off the jet's tip.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "sparks", label: "Sparks", group: "Jet", help: "Sparks shed behind, streaking back and dropping.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "embers", label: "Embers", group: "Jet", help: "Embers carried off in the smoke.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "smoke_puffs", label: "Smoke puffs", group: "Smoke", help: "Puffs in the billowing trail.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "smoke_density", label: "Smoke density", group: "Smoke", help: "How thick and opaque the trail is.", kind: ControlKind::Num { min: 0.4, max: 2.2, step: 0.1 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flame and sparks, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 1.2;
const ORIGIN_X: f64 = 252.0;
const NOZZLE: f64 = -14.0; // the bell's exit: the jet starts here

// y -3..3 → the body, seam and paint characters
fn body(y: f64) -> char {
    ['4', '6', '5', '4', '3', '2', '1'][(y + 3.0) as usize]
}
fn seam(y: f64) -> char {
    ['3', '4', '4', '3', '2', '1', '1'][(y + 3.0) as usize]
}
fn paint(y: f64) -> char {
    ['d', 'e', 'e', 'd', 'c', 'b', 'a'][(y + 3.0) as usize]
}

// the rocket: a steel body lit from above with a specular line, a painted ogive nose and band, swept fins with
// lit leading edges, a dark bell with a glowing lip
static SHIP: LazyLock<PixelShape> = LazyLock::new(|| {
    pixel_shape(-15.0, -9.0, 30, 19, |set| {
        for yi in -3..=3 {
            for xi in -11..=5 {
                set(xi as f64, yi as f64, body(yi as f64));
            }
        }
        for yi in -3..=3 {
            let y = yi as f64;
            set(-3.0, y, seam(y));
            set(-9.0, y, paint(y));
            set(-8.0, y, paint(y));
        }
        for (xs, h) in [(6, 3), (7, 3), (8, 2), (9, 2), (10, 1), (11, 1), (12, 0), (13, 0)] {
            for yi in -h..=h {
                set(xs as f64, yi as f64, paint(yi as f64));
            }
        }
        set(7.0, -2.0, 'w');
        set(8.0, -2.0, 'w');
        set(9.0, -1.0, 'e');
        set(13.0, 0.0, 'e');
        // fins, the top one in the light, the bottom one in shadow; each leading edge catches a highlight
        for (i, [a, b]) in [[-13, -8], [-13, -9], [-13, -10], [-13, -11]].into_iter().enumerate() {
            let fi = i as f64;
            for x in a..=b {
                set(x as f64, -4.0 - fi, if x == b { '5' } else if i > 1 { '4' } else { '3' });
                set(x as f64, 4.0 + fi, if x == b { '3' } else if i > 1 { '1' } else { '2' });
            }
        }
        // the bell: a throat and a flared exit, its lip glowing
        for y in -2..=2 {
            set(-12.0, y as f64, if y < 0 { '3' } else { '2' });
        }
        for y in -3..=3 {
            set(-13.0, y as f64, if y < -1 { '2' } else { '1' });
        }
        set(-14.0, -3.0, 'h');
        set(-14.0, 3.0, 'h');
        for y in -2i32..=2 {
            set(-14.0, y as f64, if y.abs() < 2 { 'x' } else { 'h' });
        }
    })
});

// the jet: a cone of flame out of the bell in clean bands, white-hot at the nozzle, with a chain of shock
// diamonds down its middle; fr changes every frame so it flickers
fn jet(p: &mut Painter, f: &[u32], x0: f64, y0: f64, j: f64, wob: f64, fr: f64) {
    let dia: [f64; 4] = std::array::from_fn(|i| 3.6 + i as f64 * 4.3 + (rand!(fr, i, 41) - 0.5) * 0.7);
    p.shade(x0 - j - 2.0, y0 - 6.0, x0, y0 + 6.0, |x, y, _| {
        let u = x0 - x;
        if u < 0.0 {
            return 0;
        }
        let q = u / j;
        if q > 1.05 {
            return 0;
        }
        let ady = (y - y0).abs();
        let qq = js::min(q, 1.0);
        let w = (2.6 + 2.4 * js::pow(qq, 0.7)) * (1.0 - qq * qq) * wob;
        let m = w - ady + (rand!(x.floor() * 7.0 + y.floor() * 131.0, fr) - 0.5) * 0.9 * js::min(1.0, 0.25 + q * 2.0);
        if m < -0.5 {
            return 0;
        }
        if m < 0.5 {
            return f[if q < 0.45 { 3 } else { 2 }];
        }
        for (i, &di) in dia.iter().enumerate() {
            if di > j * 0.72 {
                break;
            }
            let fi = i as f64;
            let d = (u - di).abs() / (1.9 - fi * 0.15) + ady / (1.7 - fi * 0.25);
            if d < 1.0 {
                return if d < 0.55 && i < 3 { f[8] } else { f[7] };
            }
        }
        if u < 1.6 && ady < 1.6 {
            return f[8];
        }
        let lvl = (1.0 - ady / js::max(0.6, w)) * (1.0 - js::pow(qq, 1.5));
        if lvl > 0.62 {
            if u < 3.0 {
                f[7]
            } else {
                f[5]
            }
        } else if lvl > 0.38 {
            f[5]
        } else if lvl > 0.16 {
            f[4]
        } else {
            f[3]
        }
    });
}

fn bob(tt: f64) -> f64 {
    js::round(js::sin((tt / D) * TAU) * 0.62)
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let m = fit(&o.ramp("metal"), 7);
    let a_ = fit(&o.ramp("paint"), 5);
    let sm = fit(&o.ramp("smoke"), 7);
    let s = o.num("seed");
    let v = o.num("speed");
    let j0 = o.num("flame");
    let fr = (t * 30.0 + 1e-6).floor();
    let by = bob(t);
    let j = j0 * (0.84 + 0.32 * rand!(fr, s, 1));
    let wob = 0.92 + 0.16 * rand!(fr, s, 2);
    let fl = j / j0;
    let left = -ORIGIN_X + 2.0;
    let sp = [f[7], f[6], f[4], f[3]];

    // smoke: puffs leave the tail of the flame, stream back, swell and rise, lit by the fire while young
    let mut list = Vec::new();
    beat(t, D, o.num("smoke_puffs") as usize, s + 1.0, |r: &Rng| r.range(1.1, 1.45), |age, life, r, _| {
        let x0 = NOZZLE - j0 * r.range(0.62, 0.8);
        let y0 = bob(t - age) + r.range(-1.0, 1.0);
        let vx = -r.range(75.0, 105.0);
        let vy = r.range(-20.0, 20.0);
        let [x, y, _, _] = wake(x0, y0, vx, vy, age, v, 3.0, 0.0);
        let k = age / life;
        let rise = 0.5 * r.range(6.0, 16.0) * age * age;
        let sway = js::sin(age * 2.3 + r.range(0.0, TAU)) * age * 2.0;
        let rad = r.range(2.2, 3.0) + ((if r.chance(0.25) { r.range(14.0, 19.0) } else { r.range(8.0, 13.0) }) - 2.6) * (1.0 - js::exp(-2.2 * age));
        if x - rad < left + 1.0 {
            return;
        }
        let a = js::min(1.0, age * 16.0) * js::pow(1.0 - k, 1.25) * 0.68 * smooth(left, left + 40.0, x - rad);
        let b = clamp01(0.95 - k * 0.75 + r.range(-0.08, 0.08));
        let w = js::exp(-age * r.range(3.5, 6.0));
        list.push(CloudPuff { x, y: y - rise + sway, r: rad, a, b, w });
    });
    let wr = [mix(f[0], sm[0], 0.5), mix(f[1], sm[1], 0.45), mix(f[2], sm[2], 0.35), f[3], f[4], f[6], f[7]];
    cloud(p, &list, &sm, &wr, CloudOpts { dens: o.num("smoke_density"), lit: 1.5, ..Default::default() });
    // the smoke right behind the flame glows from inside
    p.glow(NOZZLE - j0 - 6.0, by, 26.0, f[4], 0.24 * fl);

    // embers carried off in the smoke, cooling and winking out
    beat(t, D, o.num("embers") as usize, s + 4.0, |r: &Rng| r.range(0.6, 1.1), |age, life, r, _| {
        let k = 1.0 - age / life;
        let vx = -r.range(40.0, 120.0);
        let vy = r.range(-40.0, 30.0);
        let [x, y, _, _] = wake(NOZZLE - j0 * 0.6, bob(t - age), vx, vy, age, v, 2.5, -8.0);
        if x < left + 2.0 || (k < 0.3 && rand!(fr, r.int(0.0, 999.0)) < 0.5) {
            return;
        }
        let c = if k > 0.6 { f[6] } else if k > 0.3 { f[4] } else { f[2] };
        p.px(x, y, c);
        p.glow(x, y, 3.0, c, 0.35 * k);
    });

    // tongues of flame torn off the tip of the jet, cooling and shrinking as they fall behind
    beat(t, D, o.num("tongues") as usize, s + 3.0, |r: &Rng| r.range(0.08, 0.16), |age, life, r, _| {
        let k = age / life;
        let x0 = NOZZLE - j0 * r.range(0.6, 0.9);
        let y0 = bob(t - age) + r.range(-1.5, 1.5);
        let vx = -r.range(10.0, 50.0);
        let vy = r.range(-12.0, 12.0);
        let [x, y, _, _] = wake(x0, y0, vx, vy, age, v, 4.0, -30.0);
        let idx = (7.0 - (js::pow(k, 0.7) * 4.0).floor()) as usize;
        let rad = r.range(1.2, 2.2) * (1.0 - k * 0.6);
        p.circle(x, y, rad, f[idx - 2], 1.0);
        p.circle(x + rad * 0.25, y - rad * 0.1, rad * 0.65, f[idx], 1.0);
        p.glow(x, y, rad * 2.4 + 2.0, f[idx], 0.2 * (1.0 - k));
    });

    // sparks shed behind, streaking back and dropping
    beat(t, D, o.num("sparks") as usize, s + 2.0, |r: &Rng| r.range(0.18, 0.45), |age, life, r, _| {
        let x0 = NOZZLE - r.range(2.0, j0 * 0.7);
        let y0 = bob(t - age) + r.range(-1.5, 1.5);
        let vx = -r.range(20.0, 190.0);
        let vy = r.range(-80.0, 50.0);
        let [x, y, vx, vy] = wake(x0, y0, vx, vy, age, v, 2.6, 160.0);
        if x > left + 10.0 {
            spark(p, x, y, vx, vy, 1.0 - age / life, &sp, 0.45, 0.022, 9.0);
        }
    });
    beat(t, D, 8, s + 6.0, |r: &Rng| r.range(0.5, 0.8), |age, life, r, _| {
        let x0 = NOZZLE - r.range(4.0, j0 * 0.8);
        let y0 = bob(t - age) + r.range(-1.0, 1.0);
        let vx = -r.range(10.0, 80.0);
        let vy = r.range(-60.0, 10.0);
        let [x, y, vx, vy] = wake(x0, y0, vx, vy, age, v, 1.8, 170.0);
        if x > left + 10.0 {
            spark(p, x, y, vx, vy, 1.0 - age / life, &sp, 0.5, 0.022, 9.0);
        }
    });

    jet(p, &f, NOZZLE, by + 0.5, j, wob, fr + s * 31.0);
    let pal = [
        ('o', hex("#100d17")),
        ('1', m[1]),
        ('2', m[2]),
        ('3', m[3]),
        ('4', m[4]),
        ('5', m[5]),
        ('6', m[6]),
        ('a', a_[0]),
        ('b', a_[1]),
        ('c', a_[2]),
        ('d', a_[3]),
        ('e', a_[4]),
        ('w', WHITE),
        ('h', f[5]),
        ('x', f[8]),
    ];
    p.sprite(&SHIP.rows(), &pal, SHIP.x0, SHIP.y0 + by, &SpriteOpts::default());

    // light: a warm pool round the tail that breathes with the jet, the flame's own glow, a white-hot nozzle
    p.glow(NOZZLE - 10.0, by, 60.0, f[4], 0.28 * fl);
    p.glow_line(NOZZLE - 3.0, by + 0.5, NOZZLE - j * 0.9, by + 0.5, 11.0, f[4], 0.2);
    p.glow(NOZZLE - 1.0, by + 0.5, 8.0, f[7], 0.45);
    p.glow(NOZZLE + 3.0, by + 5.0, 12.0, f[4], 0.22 * fl); // the flame lights the tail from below
}
