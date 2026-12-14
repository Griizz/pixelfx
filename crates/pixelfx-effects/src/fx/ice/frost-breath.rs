// Soft puffs drawn as a body, a denser core and a lit cap, and streaks with a hot head and a cool tail, follow
// the recipes in Sprite Fusion's open-source pixel art VFX (https://www.spritefusion.com/pixel-art-vfx),
// MIT License, Copyright (c) 2026 Hugo Duprez.

use pixelfx::core::bounds::{box_reach, flight, halo_reach, reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Frost breath",
        desc: "A cone of icy wind blowing right: frost puffs billow out, swell and sink, wind streaks race through, ice crystals tumble and glint off a white-hot mouth.",
        tags: &["ice", "breath", "frost", "cone", "wind", "directional", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "spread": 0.21, "power": 1, "back_puffs": 12, "front_puffs": 10, "flecks": 18, "streaks": 26, "crystals": 9, "breath_glow": 1, "puffs_glow": 1, "ice_glow": 1, "wind_glow": 1, "seed": 11 }"##,
        controls: &[
            Control { key: "power", label: "Breath power", group: "Breath", help: "How fast and how far the breath blows.", kind: ControlKind::Num { min: 0.6, max: 1.2, step: 0.05 } },
            Control { key: "spread", label: "Cone spread", group: "Breath", help: "How wide the cone opens, in radians.", kind: ControlKind::Num { min: 0.05, max: 0.25, step: 0.01 } },
            Control::glow("breath_glow", "Breath"),
            Control { key: "back_puffs", label: "Back puffs", group: "Puffs", help: "Soft frost puffs drawn behind the cone.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "front_puffs", label: "Front puffs", group: "Puffs", help: "Soft frost puffs drawn in front.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("puffs_glow", "Puffs"),
            Control { key: "flecks", label: "Frost flecks", group: "Ice", help: "Single flecks of frost carried by the wind.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "crystals", label: "Ice crystals", group: "Ice", help: "Ice crystals tumbling and glinting in the breath.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("ice_glow", "Ice"),
            Control { key: "streaks", label: "Wind streaks", group: "Wind", help: "Fast streaks racing through the cone.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control::glow("wind_glow", "Wind"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const SINK: f64 = 9.0;
// the wind: a cone's shade runs from `GUST_X.0` to `GUST_X.1` and up to `GUST_H` off the axis; it opens `GUST_OPEN` of
// the spread's tan from `GUST_HW` and bows down by `GUST_BOW`
const GUST_X: [f64; 2] = [2.0, 170.0];
const GUST_H: f64 = 46.0;
const GUST_HW: f64 = 2.5;
const GUST_OPEN: f64 = 1.08;
const GUST_BOW: f64 = 7.0;
// back puffs: life, speed, start height off the axis, drag, radius (start, growth), the floor their lowest edge sits on
const BACK_LIFE: [f64; 2] = [1.0, 1.25];
const BACK_V: [f64; 2] = [170.0, 230.0];
const BACK_Y: f64 = 1.0;
const BACK_DRAG: f64 = 1.4;
const BACK_R: (f64, f64) = (2.0, 12.0);
const PUFF_FLOOR: f64 = 40.0;
// the pixels of each light source that can sit within one block of the halo's cells: the cone's lit pixels, the puffs,
// a crystal's glint, the mouth and the streaks
const BREATH_PX: f64 = 300.0;
const PUFFS_PX: f64 = 80.0;
const ICE_PX: f64 = 10.0;
const WIND_PX: f64 = 120.0;
// front puffs: the same, at `FRONT_FAN` of the spread
const FRONT_LIFE: [f64; 2] = [0.7, 0.95];
const FRONT_FAN: f64 = 0.8;
const FRONT_V: [f64; 2] = [190.0, 260.0];
const FRONT_DRAG: f64 = 1.6;
const FRONT_R: (f64, f64) = (1.5, 8.0);
// flecks: life, fan, speed, where they start, gravity (of `SINK`), drag, sway
const FLECK_LIFE: [f64; 2] = [0.8, 1.1];
const FLECK_FAN: f64 = 1.1;
const FLECK_V: [f64; 2] = [120.0, 190.0];
const FLECK_X: f64 = 4.0;
const FLECK_G: f64 = 1.4;
const FLECK_DRAG: f64 = 1.5;
const FLECK_SWAY: f64 = 1.5;
// streaks: life, fan, speed, start (x, y off the axis), drag, length (least, per speed)
const STREAK_LIFE: [f64; 2] = [0.22, 0.36];
const STREAK_FAN: f64 = 0.9;
const STREAK_V: [f64; 2] = [280.0, 380.0];
const STREAK_X: f64 = 6.0;
const STREAK_Y: f64 = 2.0;
const STREAK_DRAG: f64 = 0.9;
const STREAK_LEN: (f64, f64) = (4.0, 0.03);
// crystals: life, speed, start, drag, half length
const CRYSTAL_LIFE: [f64; 2] = [0.65, 0.9];
const CRYSTAL_V: [f64; 2] = [150.0, 230.0];
const CRYSTAL_X: f64 = 5.0;
const CRYSTAL_DRAG: f64 = 1.1;
const CRYSTAL_L: [f64; 2] = [1.5, 2.6];
// the mouth: tongues of `TONGUE.0` and up to `TONGUE.1` more (noise is at most 1)
const TONGUE: (f64, f64) = (9.0, 6.0);

// the wind, the puffs, flecks, streaks and crystals the breath carries (the puffs sink onto `PUFF_FLOOR`), the mouth
// and the light they throw; the spread and the power move them
fn extent(o: &Opts) -> Extent {
    let (sp, power) = (o.num("spread"), o.num("power"));
    let hw = GUST_HW + GUST_X[1] * js::tan(sp) * GUST_OPEN;
    let gust = box_reach(GUST_X[0], -js::min(GUST_H, hw), GUST_X[1], js::min(GUST_H, GUST_BOW + hw));
    let mut e = gust;
    let puffs = |f: Fly, drag: f64, r: (f64, f64)| {
        let rad = r.0 + r.1;
        let b = flight(&f, SINK, drag).grow(rad + 0.5);
        Extent::new(b.l, b.t, b.r, js::min(b.b, PUFF_FLOOR + 0.5))
    };
    let back = puffs(Fly::at(3.0, 0.0, BACK_LIFE[1]).y(-BACK_Y, BACK_Y).polar([-sp, sp], [BACK_V[0] * power, BACK_V[1] * power]), BACK_DRAG, BACK_R);
    let front = puffs(Fly::at(3.0, 0.0, FRONT_LIFE[1]).y(-BACK_Y, BACK_Y).polar([-sp * FRONT_FAN, sp * FRONT_FAN], [FRONT_V[0] * power, FRONT_V[1] * power]), FRONT_DRAG, FRONT_R);
    e = e.union(back).union(front);
    let flecks = Fly::at(FLECK_X, 0.0, FLECK_LIFE[1]).polar([-sp * FLECK_FAN, sp * FLECK_FAN], FLECK_V);
    e = e.union(flight(&flecks, SINK * FLECK_G, FLECK_DRAG).grow(FLECK_SWAY + 1.0));
    let streaks = Fly::at(STREAK_X, 0.0, STREAK_LIFE[1]).y(-STREAK_Y, STREAK_Y).polar([-sp * STREAK_FAN, sp * STREAK_FAN], STREAK_V);
    let streaks = flight(&streaks, 0.0, STREAK_DRAG).grow(STREAK_LEN.0 + STREAK_V[1] * STREAK_LEN.1 + 1.0);
    let crystals = Fly::at(CRYSTAL_X, 0.0, CRYSTAL_LIFE[1]).polar([-sp, sp], CRYSTAL_V);
    let crystals = flight(&crystals, SINK, CRYSTAL_DRAG).grow(CRYSTAL_L[1] + 1.0);
    let mouth = box_reach(2.0, -1.4, 2.0 + TONGUE.0 + TONGUE.1, 1.4).union(reach(2.5, 0.0, 4.6));
    e = e.union(streaks).union(crystals).union(mouth);
    e = e.union(halo_reach(gust, BREATH_PX, o.num("breath_glow")));
    e = e.union(halo_reach(back.union(front), PUFFS_PX, o.num("puffs_glow")));
    e = e.union(halo_reach(crystals, ICE_PX, o.num("ice_glow")));
    e.union(halo_reach(streaks.union(mouth), WIND_PX, o.num("wind_glow")))
}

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
}

fn gust(p: &mut Painter, c: &[u32], t: f64, o: &Opts) {
    let ph = t / D;
    let sp = js::tan(o.num("spread")) * GUST_OPEN;
    let s = o.num("seed");
    p.each(GUST_X[0], -GUST_H, GUST_X[1], GUST_H, |p, x, y, sx, sy| {
        let u = x / GUST_X[1];
        let hw = GUST_HW + x * sp;
        let yc = GUST_BOW * u * u;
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
        // the denser wind lights what is round it
        p.glowing(if d > 0.3 { 1.0 } else { 0.0 }, |p| p.blend_px(sx, sy, if d > 0.72 { c[7] } else if d > 0.52 { c[6] } else if d > 0.32 { c[5] } else { c[4] }, js::min(0.78, d * 0.95) * clamp01((d - 0.08) / 0.3)));
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let sp = o.num("spread");
    let power = o.num("power");
    p.on(Layer::Front);
    p.glowing(o.num("breath_glow"), |p| gust(p, &c, t, o));
    let puffs_glow = o.num("puffs_glow");
    cycle(t, D, o.num("back_puffs") as usize, s, |g: &Rng| g.range(BACK_LIFE[0], BACK_LIFE[1]), |age, life, r, _| {
        let th = r.range(-sp, sp);
        let v = r.range(BACK_V[0], BACK_V[1]) * power;
        let y0 = r.range(-BACK_Y, BACK_Y);
        let [x, y] = fly(3.0, y0, v * js::cos(th), v * js::sin(th), age, SINK, BACK_DRAG);
        let k = age / life;
        let rad = BACK_R.0 + BACK_R.1 * js::pow(k, 0.75);
        p.glowing(puffs_glow, |p| puff(p, &c, x, js::min(y, PUFF_FLOOR - rad), rad, 0.75 * js::pow(1.0 - k, 1.2) * js::min(1.0, age / 0.08), k, false));
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let sp = o.num("spread");
    let power = o.num("power");
    let ph = t / D;
    let (puffs_glow, ice_glow, wind_glow) = (o.num("puffs_glow"), o.num("ice_glow"), o.num("wind_glow"));
    p.on(Layer::Front);
    cycle(t, D, o.num("front_puffs") as usize, s + 1.0, |g: &Rng| g.range(FRONT_LIFE[0], FRONT_LIFE[1]), |age, life, r, _| {
        let th = r.range(-sp * FRONT_FAN, sp * FRONT_FAN);
        let v = r.range(FRONT_V[0], FRONT_V[1]) * power;
        let y0 = r.range(-BACK_Y, BACK_Y);
        let [x, y] = fly(3.0, y0, v * js::cos(th), v * js::sin(th), age, SINK, FRONT_DRAG);
        let k = age / life;
        let rad = FRONT_R.0 + FRONT_R.1 * js::pow(k, 0.7);
        p.glowing(puffs_glow, |p| puff(p, &c, x, js::min(y, PUFF_FLOOR - rad), rad, 0.85 * js::pow(1.0 - k, 1.3) * js::min(1.0, age / 0.06), k, true));
    });
    p.on(Layer::Base);
    cycle(t, D, o.num("flecks") as usize, s + 2.0, |g: &Rng| g.range(FLECK_LIFE[0], FLECK_LIFE[1]), |age, life, r, _| {
        let th = r.range(-sp * FLECK_FAN, sp * FLECK_FAN);
        let v = r.range(FLECK_V[0], FLECK_V[1]);
        let [x, y] = fly(FLECK_X, 0.0, v * js::cos(th), v * js::sin(th), age, SINK * FLECK_G, FLECK_DRAG);
        let k = age / life;
        let sw = js::sin(age * 9.0 + r.range(0.0, TAU)) * FLECK_SWAY;
        if k < 0.85 || (age * 30.0) % 2.0 < 1.0 {
            let col = if r.chance(0.5) { WHITE } else { c[6] };
            p.px(x, y + sw, col);
        }
    });
    cycle(t, D, o.num("streaks") as usize, s + 3.0, |g: &Rng| g.range(STREAK_LIFE[0], STREAK_LIFE[1]), |age, life, r, _| {
        let th = r.range(-sp * STREAK_FAN, sp * STREAK_FAN);
        let v = r.range(STREAK_V[0], STREAK_V[1]);
        let y0 = r.range(-STREAK_Y, STREAK_Y);
        let [x, y] = fly(STREAK_X, y0, v * js::cos(th), v * js::sin(th), age, 0.0, STREAK_DRAG);
        let [vx, vy] = fly_v(v * js::cos(th), v * js::sin(th), age, 0.0, STREAK_DRAG);
        let sv = js::hypot(vx, vy);
        let l = STREAK_LEN.0 + sv * STREAK_LEN.1;
        let ux = vx / sv;
        let uy = vy / sv;
        let k = age / life;
        p.glowing(wind_glow, |p| {
            p.line(
                x - ux * l,
                y - uy * l,
                x,
                y,
                |u: f64| if u > 0.8 { WHITE } else if u > 0.4 { c[6] } else { c[4] },
                |u: f64| (if u > 0.35 { 1.0 } else { u / 0.35 }) * (if k < 0.75 { 1.0 } else { (1.0 - k) / 0.25 }),
            );
        });
    });
    cycle(t, D, o.num("crystals") as usize, s + 4.0, |g: &Rng| g.range(CRYSTAL_LIFE[0], CRYSTAL_LIFE[1]), |age, life, r, _| {
        let th = r.range(-sp, sp);
        let v = r.range(CRYSTAL_V[0], CRYSTAL_V[1]);
        let [x, y] = fly(CRYSTAL_X, 0.0, v * js::cos(th), v * js::sin(th), age, SINK, CRYSTAL_DRAG);
        let k = age / life;
        let a = r.range(0.0, TAU) + age * r.range(9.0, 15.0) * r.sign();
        let l = r.range(CRYSTAL_L[0], CRYSTAL_L[1]);
        let ca = js::cos(a);
        let sa = js::sin(a);
        if k > 0.85 && (age * 30.0) % 2.0 < 1.0 {
            return;
        }
        p.glowing(ice_glow, |p| {
            p.line(x - ca * l, y - sa * l, x + ca * l, y + sa * l, c[5], 1.0);
            p.px(x + ca * l, y + sa * l, WHITE);
            // a glint lights more than a crystal turning
            let gl = js::cos(a * 2.0);
            if gl > 0.92 {
                for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                    p.px(x + dx, y + dy, c[6]);
                }
                p.px(x, y, WHITE);
            }
        });
    });
    // the mouth flickers
    let fl = 0.85 + 0.15 * js::sin(ph * TAU * 3.0);
    p.glowing(wind_glow * fl, |p| {
        for i in 0..3 {
            let i = i as f64;
            let l = TONGUE.0 + TONGUE.1 * loop_noise(ph, 1.2, s + i * 7.0);
            let dy = (i - 1.0) * 1.4;
            p.line(2.0, dy * 0.5, 2.0 + l, dy, |u: f64| if u < 0.5 { WHITE } else { c[6] }, |u: f64| if u < 0.6 { 1.0 } else { 1.0 - (u - 0.6) / 0.4 });
        }
        p.ellipse(2.5, 0.0, 4.6, 3.0, c[6], 1.0);
        p.ellipse(2.0, 0.0, 3.0, 1.8, WHITE, 1.0);
    });
}
