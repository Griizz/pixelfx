// The stream's build (a white core banded out to darker edges, surges running along it, light down its length, a
// flare where it leaves the source) follows Sprite Fusion's open-source energy beam
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::bead;
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Water jet",
        desc: "A pressurised stream blasts right: a tight glassy rod with surges running down it that swells, roughens, bends under its weight and breaks into chunks, spray and mist.",
        tags: &["water", "jet", "stream", "hose", "spray", "directional", "loop"],
        size: [188.0, 80.0],
        origin: [14.0, 32.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "length": 118,
            "thickness": 1,
            "droop": 1,
            "turbulence": 1,
            "beads": 6,
            "spray": 70,
            "mist": 12,
            "glow": 1,
            "seed": 3
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        steps: &[("thickness", Step::Num(0.05)), ("droop", Step::Num(0.05)), ("turbulence", Step::Num(0.05)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "length", label: "Length", group: "Stream", help: "How far the stream reaches before it breaks apart.", kind: ControlKind::Num { min: 50.0, max: 140.0, step: 1.0 } },
            Control { key: "thickness", label: "Thickness", group: "Stream", help: "How thick the stream is.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "droop", label: "Droop", group: "Stream", help: "How far the stream bends down under its weight.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "turbulence", label: "Roughness", group: "Stream", help: "How ragged the edges of the stream get.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "beads", label: "Beads", group: "Spray", help: "Beads strung out where the stream pinches apart.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "spray", label: "Spray", group: "Spray", help: "Drops shed from the stream and torn off its end.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "mist", label: "Mist", group: "Spray", help: "Mist blooming off the end.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glow", label: "Glow", group: "Water", help: "Strength of the light down the core.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Water colours", group: "Water", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 1.0;
const G: f64 = 520.0;
const SPEED: f64 = 260.0;

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let l = o.num("length");
    let (th, dr, turb, gl) = (o.num("thickness"), o.num("droop"), o.num("turbulence"), o.num("glow"));
    // the stream's centre line drops as it goes, and how thick it is there
    let drop = |x: f64| js::pow(x / l, 2.0) * 9.0 * dr;
    let thick = |x: f64| (2.6 + 5.4 * js::pow(x / l, 1.1)) * th;
    let s = o.num("seed");
    let tt = ph * TAU;
    // the stream, column by column
    let lvls = [WHITE, c[6], c[5], c[4]];
    let mut xx = 0.0;
    while xx <= l + 3.0 {
        let x = xx + 0.5;
        let u = x / l;
        if u > 1.0 {
            break;
        }
        let yc = drop(x);
        let rough = smooth(0.25, 1.0, u);
        let sd = ((((x - ph * SPEED * 2.0) % 130.0) + 130.0) % 130.0) - 65.0;
        let w0 = thick(x) + js::exp(-(sd * sd) / 90.0) * 1.4 * (1.0 - u * 0.5);
        let up = w0 + tile_noise(x * 0.18 - ph * 30.0, 9.0, 30.0, 0.0, s + 1.0) * 2.2 * rough * turb;
        let dn = w0 + tile_noise(x * 0.18 - ph * 30.0, 3.0, 30.0, 0.0, s + 1.0) * 2.2 * rough * turb;
        let mut yy = (yc - up).floor();
        let ye = (yc + dn).ceil();
        while yy <= ye {
            let y = yy + 0.5;
            let q = (y - yc) / js::max(0.8, if y < yc { up } else { dn });
            let aq = q.abs();
            yy += 1.0;
            if aq > 1.0 {
                continue;
            }
            if u > 0.55 && tile_noise(x * 0.12 - ph * 25.0, (y - yc) * 0.25, 25.0, 0.0, s + 2.0) < -0.9 + 1.6 * smooth(0.55, 1.0, u) {
                continue;
            }
            let streak = tile_noise(x * 0.06 - ph * 40.0, (y - yc + 20.0).floor() * 1.7, 40.0, 0.0, s);
            let mut lvl: usize = if aq < 0.2 {
                0
            } else if aq < 0.48 {
                1
            } else if aq < 0.78 {
                2
            } else {
                3
            };
            if streak > 0.35 {
                lvl = lvl.saturating_sub(1);
            }
            if q > 0.4 {
                lvl = (lvl + 1).min(3);
            }
            p.px(xx, yy - 1.0, lvls[lvl]);
            if lvl == 0 {
                p.light(x, y, c[5], 0.12);
            }
        }
        xx += 1.0;
    }
    // the nozzle flare: a white burst where it leaves, ringed with light
    let fl = 0.85 + 0.15 * js::sin(tt * 6.0);
    p.circle(0.0, 0.0, 4.4 * fl, c[5], 1.0);
    p.circle(0.0, 0.0, 3.4 * fl, c[6], 1.0);
    p.circle(0.0, 0.0, 2.2 * fl, WHITE, 1.0);
    let mut a = 0.0;
    while a < TAU {
        p.dot(js::cos(a + tt * 2.0) * 5.2 * fl, js::sin(a + tt * 2.0) * 5.2 * fl, c[5], 0.6);
        a += 0.35;
    }
    p.glow(0.0, 0.0, 24.0, c[5], 0.6 * fl * gl);
    p.glow(0.0, 0.0, 8.0, WHITE, 0.4 * fl * gl);
    // where it pinches apart: beads strung out along the end of the stream, racing on
    for k in 0..o.num("beads") as usize {
        let fk = k as f64;
        let x = l * 0.82 + ((fk * 13.0 + ph * SPEED) % 78.0);
        let y = drop(js::min(x, l)) + (if x > l { js::pow((x - l) / 60.0, 2.0) * 10.0 } else { 0.0 }) + js::sin(fk * 2.1) * 1.5;
        if x < l + 34.0 {
            bead(p, x, y, SPEED, 40.0, if k % 3 == 0 { 3.0 } else { 2.0 }, &c, 1.0);
        }
    }
    // spray: a widening cone of drops shed from the stream and torn off its end, arcing down
    cycle(t, D, o.num("spray") as usize, s + 3.0, |g: &Rng| g.range(0.2, 0.42), |age, life, r, _| {
        let f = r.next().sqrt();
        let x0 = l * (0.3 + 0.7 * f);
        let y0 = drop(x0) + r.range(-1.0, 1.0) * thick(x0);
        let vx = r.range(150.0, 270.0) * (0.55 + 0.45 * f);
        let vy = r.range(-1.0, 1.0) * 110.0 * f + r.range(-10.0, 20.0);
        let x = x0 + vx * age;
        let y = y0 + vy * age + 0.5 * G * age * age;
        let k = age / life;
        if x > l + 50.0 || y > 40.0 || y < -28.0 || (k > 0.75 && r.next() < (k - 0.75) * 4.0) {
            return;
        }
        if r.next() < 0.45 {
            p.px(x, y, if k < 0.5 { WHITE } else { c[6] });
        } else {
            let sz = if r.next() < 0.2 { 2.0 } else { 1.0 };
            bead(p, x, y, vx, vy + G * age, sz, &c, 1.0);
        }
    });
    // mist blooming off the end
    p.on(Layer::Front);
    cycle(t, D, o.num("mist") as usize, s + 4.0, |g: &Rng| g.range(0.7, 1.0), |age, life, r, _| {
        let k = age / life;
        let x = l * r.range(0.7, 1.0) + age * r.range(20.0, 45.0);
        let y = drop(js::min(x, l)) + r.range(-5.0, 5.0) + age * r.range(4.0, 14.0);
        let rad = r.range(3.0, 5.0) + k * r.range(5.0, 9.0);
        let a = r.range(0.1, 0.18) * js::min(1.0, k / 0.15) * js::pow(1.0 - k, 1.5);
        p.disc(x, y, rad, c[6], move |d: f64, _: f64| a * (1.0 - d * d));
    });
    // light: down the core, brightest near the nozzle
    let mut x = 0.0;
    while x < l {
        p.glow(x, drop(x), 14.0 + x * 0.1, c[4], 0.26 * (1.0 - (x / l) * 0.5) * gl);
        x += 10.0;
    }
    p.glow(l * 0.9, drop(l * 0.9), 26.0, c[5], 0.22 * gl);
}

fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("mist") > 0.0 {
        &[Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Base, Layer::Light]
    }
}
