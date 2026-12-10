// Soft puffs drawn as a body, a denser core and a lit cap, and streaks with a hot head and a cool tail, follow
// the recipes in Sprite Fusion's open-source pixel art VFX (https://www.spritefusion.com/pixel-art-vfx),
// MIT License, Copyright (c) 2026 Hugo Duprez.

use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Frost breath",
        desc: "A cone of icy wind blowing right: frost puffs billow out, swell and sink, wind streaks race through, ice crystals tumble and glint off a white-hot mouth.",
        tags: &["ice", "breath", "frost", "cone", "wind", "directional", "loop"],
        size: [184.0, 104.0],
        origin: [12.0, 50.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "spread": 0.21, "power": 1, "back_puffs": 12, "front_puffs": 10, "flecks": 18, "streaks": 26, "crystals": 9, "mouth_glow": 0.7, "seed": 11 }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "power", label: "Breath power", group: "Breath", help: "How fast and how far the breath blows.", kind: ControlKind::Num { min: 0.6, max: 1.2, step: 0.05 } },
            Control { key: "spread", label: "Cone spread", group: "Breath", help: "How wide the cone opens, in radians.", kind: ControlKind::Num { min: 0.05, max: 0.25, step: 0.01 } },
            Control { key: "back_puffs", label: "Back puffs", group: "Puffs", help: "Soft frost puffs drawn behind the cone.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "front_puffs", label: "Front puffs", group: "Puffs", help: "Soft frost puffs drawn in front.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "flecks", label: "Frost flecks", group: "Ice", help: "Single flecks of frost carried by the wind.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "crystals", label: "Ice crystals", group: "Ice", help: "Ice crystals tumbling and glinting in the breath.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "streaks", label: "Wind streaks", group: "Wind", help: "Fast streaks racing through the cone.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "mouth_glow", label: "Mouth glow", group: "Wind", help: "Brightness of the glow at the mouth.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.02 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const SINK: f64 = 9.0;

#[allow(clippy::too_many_arguments)]
fn puff(p: &mut Painter, c: &[u32], x: f64, y: f64, r: f64, a: f64, k: f64, front: bool) {
    let body = if front { c[5] } else { c[4] };
    let cap = if front { c[7] } else { c[6] };
    let q0 = a * 0.6;
    p.disc(x, y, r, body, |d: f64, _: f64| q0 * (1.0 - d * d));
    let q1 = a * 0.5;
    p.disc(x + r * 0.06, y + r * 0.12, r * 0.68, mix(body, c[3], 0.3), |d: f64, _: f64| q1 * (1.0 - d * d));
    if k < 0.55 {
        let q2 = a * 0.7 * (1.0 - k / 0.55);
        p.disc(x - r * 0.25, y - r * 0.3, r * 0.5, cap, |d: f64, _: f64| q2 * (1.0 - d * d));
    }
    p.glow(x, y, r * 1.7, c[4], 0.1 * a);
}

fn gust(p: &mut Painter, c: &[u32], t: f64, o: &Opts) {
    let ph = t / D;
    let sp = js::tan(o.num("spread")) * 1.08;
    let s = o.num("seed");
    p.each(2.0, -46.0, 170.0, 46.0, |p, x, y, sx, sy| {
        let u = x / 170.0;
        let hw = 2.5 + x * sp;
        let yc = 7.0 * u * u;
        let v = (y - yc) / hw;
        if v * v >= 1.0 || u >= 1.0 {
            return;
        }
        let n = tile_fbm(x * 0.055 - ph * 10.0, (y - yc) * 0.15 + 7.0, 10.0, 0.0, s, 2.0);
        let edge = (1.0 - v * v) * (if u < 0.08 { u / 0.08 } else { 1.0 }) * js::pow(1.0 - u, 0.8);
        let d = clamp01(0.5 + n * 1.3 + (1.0 - v.abs()) * 0.35 * js::pow(1.0 - u, 1.5)) * edge;
        if d < 0.08 {
            return;
        }
        p.blend_px(sx, sy, if d > 0.72 { c[7] } else if d > 0.52 { c[6] } else if d > 0.32 { c[5] } else { c[4] }, js::min(0.78, d * 0.95) * clamp01((d - 0.08) / 0.3));
        if d > 0.3 {
            p.add(sx, sy, if d > 0.6 { c[6] } else { c[5] }, 0.2 * d);
        }
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let sp = o.num("spread");
    let power = o.num("power");
    p.on(Layer::Front);
    gust(p, &c, t, o);
    cycle(t, D, o.num("back_puffs") as usize, s, |g: &Rng| g.range(1.0, 1.25), |age, life, r, _| {
        let th = r.range(-sp, sp);
        let v = r.range(170.0, 230.0) * power;
        let y0 = r.range(-1.0, 1.0);
        let [x, y] = fly(3.0, y0, v * js::cos(th), v * js::sin(th), age, SINK, 1.4);
        let k = age / life;
        let rad = 2.0 + 12.0 * js::pow(k, 0.75);
        puff(p, &c, x, js::min(y, 40.0 - rad), rad, 0.75 * js::pow(1.0 - k, 1.2) * js::min(1.0, age / 0.08), k, false);
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let sp = o.num("spread");
    let power = o.num("power");
    let ph = t / D;
    p.glow_line(4.0, 0.0, 120.0, 6.0, 24.0, c[4], 0.26);
    p.glow_line(2.0, 0.0, 50.0, 1.0, 9.0, c[6], 0.3);
    p.glow(60.0, 4.0, 44.0, c[3], 0.16);
    p.on(Layer::Front);
    cycle(t, D, o.num("front_puffs") as usize, s + 1.0, |g: &Rng| g.range(0.7, 0.95), |age, life, r, _| {
        let th = r.range(-sp * 0.8, sp * 0.8);
        let v = r.range(190.0, 260.0) * power;
        let y0 = r.range(-1.0, 1.0);
        let [x, y] = fly(3.0, y0, v * js::cos(th), v * js::sin(th), age, SINK, 1.6);
        let k = age / life;
        let rad = 1.5 + 8.0 * js::pow(k, 0.7);
        puff(p, &c, x, js::min(y, 40.0 - rad), rad, 0.85 * js::pow(1.0 - k, 1.3) * js::min(1.0, age / 0.06), k, true);
    });
    p.on(Layer::Base);
    cycle(t, D, o.num("flecks") as usize, s + 2.0, |g: &Rng| g.range(0.8, 1.1), |age, life, r, _| {
        let th = r.range(-sp * 1.1, sp * 1.1);
        let v = r.range(120.0, 190.0);
        let [x, y] = fly(4.0, 0.0, v * js::cos(th), v * js::sin(th), age, SINK * 1.4, 1.5);
        let k = age / life;
        let sw = js::sin(age * 9.0 + r.range(0.0, TAU)) * 1.5;
        if k < 0.85 || (age * 30.0) % 2.0 < 1.0 {
            let col = if r.chance(0.5) { WHITE } else { c[6] };
            p.px(x, y + sw, col);
        }
    });
    cycle(t, D, o.num("streaks") as usize, s + 3.0, |g: &Rng| g.range(0.22, 0.36), |age, life, r, _| {
        let th = r.range(-sp * 0.9, sp * 0.9);
        let v = r.range(280.0, 380.0);
        let y0 = r.range(-2.0, 2.0);
        let [x, y] = fly(6.0, y0, v * js::cos(th), v * js::sin(th), age, 0.0, 0.9);
        let [vx, vy] = fly_v(v * js::cos(th), v * js::sin(th), age, 0.0, 0.9);
        let sv = js::hypot(vx, vy);
        let l = 4.0 + sv * 0.03;
        let ux = vx / sv;
        let uy = vy / sv;
        let k = age / life;
        p.line(
            x - ux * l,
            y - uy * l,
            x,
            y,
            |u: f64| if u > 0.8 { WHITE } else if u > 0.4 { c[6] } else { c[4] },
            |u: f64| (if u > 0.35 { 1.0 } else { u / 0.35 }) * (if k < 0.75 { 1.0 } else { (1.0 - k) / 0.25 }),
        );
        p.glow(x, y, 3.0, c[5], 0.3 * (1.0 - k));
    });
    cycle(t, D, o.num("crystals") as usize, s + 4.0, |g: &Rng| g.range(0.65, 0.9), |age, life, r, _| {
        let th = r.range(-sp, sp);
        let v = r.range(150.0, 230.0);
        let [x, y] = fly(5.0, 0.0, v * js::cos(th), v * js::sin(th), age, SINK, 1.1);
        let k = age / life;
        let a = r.range(0.0, TAU) + age * r.range(9.0, 15.0) * r.sign();
        let l = r.range(1.5, 2.6);
        let ca = js::cos(a);
        let sa = js::sin(a);
        if k > 0.85 && (age * 30.0) % 2.0 < 1.0 {
            return;
        }
        p.line(x - ca * l, y - sa * l, x + ca * l, y + sa * l, c[5], 1.0);
        p.px(x + ca * l, y + sa * l, WHITE);
        let gl = js::cos(a * 2.0);
        if gl > 0.92 {
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                p.px(x + dx, y + dy, c[6]);
            }
            p.px(x, y, WHITE);
            p.glow(x, y, 6.0, c[5], 0.5);
        } else {
            p.glow(x, y, 3.0, c[5], 0.2);
        }
    });
    for i in 0..3 {
        let i = i as f64;
        let l = 9.0 + 6.0 * loop_noise(ph, 1.2, s + i * 7.0);
        let dy = (i - 1.0) * 1.4;
        p.line(2.0, dy * 0.5, 2.0 + l, dy, |u: f64| if u < 0.5 { WHITE } else { c[6] }, |u: f64| if u < 0.6 { 1.0 } else { 1.0 - (u - 0.6) / 0.4 });
    }
    p.ellipse(2.5, 0.0, 4.6, 3.0, c[6], 1.0);
    p.ellipse(2.0, 0.0, 3.0, 1.8, WHITE, 1.0);
    let fl = 0.85 + 0.15 * js::sin(ph * TAU * 3.0);
    p.glow(2.0, 0.0, 24.0, c[5], o.num("mouth_glow") * fl);
    p.glow(2.0, 0.0, 9.0, WHITE, 0.5 * fl);
}
