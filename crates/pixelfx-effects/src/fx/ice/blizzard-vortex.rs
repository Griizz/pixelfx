// Particles and bands that pass behind and in front of a centre (dim far half drawn back, bright near half
// drawn front) follow the recipe in Sprite Fusion's open-source black hole
// (https://www.spritefusion.com/pixel-art-vfx/black-hole), MIT License, Copyright (c) 2026 Hugo Duprez.

use pixelfx::core::bounds::halo_reach;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Blizzard vortex",
        desc: "A swirling snow tornado: wind bands spin up a leaning funnel, flakes and ice crystals orbit in front and behind, snow boils at its foot and cold light fills its throat.",
        tags: &["ice", "snow", "blizzard", "tornado", "vortex", "wind", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "height": 80, "width": 28, "tilt": 0.24, "streaks": 58, "flakes": 76, "foot": 12, "puffs": 10, "funnel_glow": 1, "wind_glow": 1, "snow_glow": 1, "seed": 17 }"##,
        controls: &[
            Control { key: "height", label: "Funnel height", group: "Funnel", help: "How tall the snow tornado stands.", kind: ControlKind::Num { min: 40.0, max: 84.0, step: 1.0 } },
            Control { key: "width", label: "Funnel width", group: "Funnel", help: "How wide the funnel opens at the top.", kind: ControlKind::Num { min: 14.0, max: 30.0, step: 1.0 } },
            Control { key: "tilt", label: "Viewing angle", group: "Funnel", help: "How much of the orbits is seen from above.", kind: ControlKind::Num { min: 0.1, max: 0.4, step: 0.01 } },
            Control::glow("funnel_glow", "Funnel"),
            Control { key: "streaks", label: "Wind streaks", group: "Wind", help: "Streaks of wind spinning round the funnel.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "flakes", label: "Flakes and crystals", group: "Wind", help: "Flakes and ice crystals orbiting the funnel.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control::glow("wind_glow", "Wind"),
            Control { key: "foot", label: "Foot snow", group: "Snow", help: "Puffs of snow boiling at the foot.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "puffs", label: "Top puffs", group: "Snow", help: "Puffs of snow thrown off the top.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("snow_glow", "Snow"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// the funnel: `ROOT_R` wide at the foot, opening by the width option; its axis sways by `SWAY` (two waves) and leans
// back by `LEAN`; the shade runs `BODY_X` to each side and `BODY_TOP` above the top, from `BODY_UP` over it
const ROOT_R: f64 = 4.0;
const SWAY: [f64; 2] = [5.0, 1.5];
const LEAN: f64 = 2.0;
const BODY_X: f64 = 44.0;
const BODY_UP: f64 = 6.0;
const BODY_TOP: f64 = 4.0;
// wind streaks: life, where they start (`STREAK_H0` up), how fast they climb, the trail's length range and step (each
// step drops `TRAIL` and turns `STREAK_STEP`), and how far the rim flares out near the top: from `FLARE.0` of the
// height, by `FLARE.1` a cell, at most `FLARE.2`
const STREAK_LIFE: [f64; 2] = [0.5, 0.9];
const STREAK_H0: f64 = 2.0;
const STREAK_RISE: f64 = 16.0;
const STREAK_L: [f64; 2] = [0.7, 1.5];
const STREAK_STEP: f64 = 0.07;
const TRAIL: f64 = 0.25;
const FLARE: (f64, f64, f64) = (0.84, 0.03, 0.3);
// flakes and crystals: life, where they start (of the height), how fast they climb, how far out they ride (of the
// radius: from, to), the same flare, how far past the top they stay (`ORBIT_OVER`), the cross of a big one, and how
// far the tail trails down
const ORBIT_LIFE: [f64; 2] = [0.9, 1.6];
const ORBIT_H0: f64 = 0.6;
const ORBIT_RISE: [f64; 2] = [14.0, 30.0];
const ORBIT_OUT: [f64; 2] = [0.05, 0.3];
const ORBIT_FLARE: (f64, f64, f64) = (0.82, 0.04, 0.35);
const ORBIT_OVER: f64 = 8.0;
const ORBIT_CROSS: f64 = 1.0;
const ORBIT_TAIL: f64 = 2.0;
// foot snow: life, start radius and how fast it spreads, rise, how flat the ring is seen, radius (start, growth)
const FOOT_LIFE: [f64; 2] = [0.8, 1.2];
const FOOT_R: f64 = 9.0;
const FOOT_SPREAD: [f64; 2] = [8.0, 16.0];
const FOOT_RISE: [f64; 2] = [4.0, 10.0];
const FOOT_FLAT: f64 = 0.2;
const FOOT_RAD: (f64, f64) = (2.0, 4.0);
// top puffs: life, how far they spread (of the funnel's radius: start, per second), at most `PUFF_CAP`, rise, radius
// (start, growth)
const PUFF_LIFE: [f64; 2] = [0.9, 1.3];
const PUFF_SPREAD: (f64, f64) = (0.6, 0.9);
const PUFF_CAP: f64 = 36.0;
const PUFF_RISE: f64 = 4.0;
const PUFF_RAD: (f64, f64) = (3.0, 6.0);
// the snow bank at the foot, `SAND_X` to each side
const SAND_X: i32 = 30;
// the pixels of each light source that can sit within one block of the halo's cells: the funnel's rim and swirl and
// the bank, a few big orbiters' crosses, the puffs
const FUNNEL_PX: f64 = 400.0;
const WIND_PX: f64 = 25.0;
const SNOW_PX: f64 = 60.0;

fn radius(h: f64, hh: f64, wd: f64) -> f64 {
    ROOT_R + wd * js::pow(clamp01(h / hh), 1.35)
}
fn axis(h: f64, hh: f64, ph: f64) -> f64 {
    (SWAY[0] * js::sin(TAU * ph + h * 0.05) + SWAY[1] * js::sin(TAU * ph * 2.0 - h * 0.11)) * (h / hh) - LEAN * (h / hh)
}

/// Calls `f` at every whole cell of height from `lo` to `hi`, and at `hi`.
fn sweep(lo: f64, hi: f64, mut f: impl FnMut(f64)) {
    let mut h = lo;
    while h < hi {
        f(h);
        h += 1.0;
    }
    f(hi);
}

// the funnel's shade and light, the streaks and orbiters riding it (swept up its height, widest ring and highest
// point of each), the snow at its foot and the puffs off its top; height, width and the viewing angle move them
fn extent(o: &Opts) -> Extent {
    let hh = o.num("height");
    let (wd, tilt) = (o.num("width"), o.num("tilt"));
    let sway = SWAY[0] + SWAY[1] + LEAN;
    let mut e = Extent::new(SAND_X as f64 + 1.0, 3.0, SAND_X as f64 + 1.0, 2.0);
    sweep(0.0, hh + BODY_TOP, |h| {
        let w = js::min(BODY_X, sway + radius(h, hh, wd)) + 1.0;
        e = e.union(Extent::new(w, h + 1.0, w, 1.0));
    });
    let funnel = e;
    sweep(STREAK_H0 - (STREAK_L[1] / STREAK_STEP).ceil() * TRAIL, hh + BODY_TOP, |h| {
        let rr = radius(js::min(h, hh), hh, wd) * (1.0 + js::min(FLARE.2, js::max(0.0, h - hh * FLARE.0) * FLARE.1));
        e = e.union(Extent::new(sway + rr + 1.0, h + rr * tilt + 1.0, sway + rr + 1.0, -h + rr * tilt + 1.0));
    });
    let mut wind = Extent::ZERO;
    sweep(0.0, hh + ORBIT_OVER, |h| {
        let out = 1.0 + ORBIT_OUT[1] + js::min(ORBIT_FLARE.2, js::max(0.0, h - hh * ORBIT_FLARE.0) * ORBIT_FLARE.1);
        let rr = radius(js::min(h, hh), hh, wd) * out;
        let w = sway + rr + ORBIT_CROSS + 0.5;
        wind = wind.union(Extent::new(w, h + rr * tilt + ORBIT_CROSS + 0.5, w, -h + ORBIT_TAIL + rr * tilt + ORBIT_CROSS + 0.5));
    });
    e = e.union(wind);
    let rr = FOOT_R + FOOT_LIFE[1] * FOOT_SPREAD[1];
    let rad = FOOT_RAD.0 + FOOT_RAD.1 + 0.5;
    e = e.union(Extent::new(rr + rad, 2.0 + FOOT_LIFE[1] * FOOT_RISE[1] + rr * FOOT_FLAT + rad, rr + rad, -2.0 + rr * FOOT_FLAT + rad));
    let rc = js::min(radius(hh, hh, wd) * (PUFF_SPREAD.0 + PUFF_LIFE[1] * PUFF_SPREAD.1), PUFF_CAP);
    let rad = (PUFF_RAD.0 + PUFF_RAD.1) * 0.8 + 0.5;
    let puffs = Extent::new(sway + rc + rad, hh + 2.0 + PUFF_LIFE[1] * PUFF_RISE + rc * tilt + rad, sway + rc + rad, -hh - 2.0 + rc * tilt + rad);
    e = e.union(puffs);
    e = e.union(halo_reach(funnel, FUNNEL_PX, o.num("funnel_glow")));
    e = e.union(halo_reach(wind, WIND_PX, o.num("wind_glow")));
    e.union(halo_reach(puffs, SNOW_PX, o.num("snow_glow")))
}

fn streaks(p: &mut Painter, c: &[u32], t: f64, o: &Opts, front: bool) {
    let hh = o.num("height");
    let (wd, tilt) = (o.num("width"), o.num("tilt"));
    let ph = t / D;
    cycle(t, D, o.num("streaks") as usize, o.num("seed") + 9.0, |g: &Rng| g.range(STREAK_LIFE[0], STREAK_LIFE[1]), |age, life, r, _| {
        let h0 = r.range(STREAK_H0, hh);
        let w = r.range(8.0, 12.0) * (1.45 - h0 / hh);
        let th = r.range(0.0, TAU) + age * w;
        let k = age / life;
        let fade = js::min(1.0, age / 0.08) * (if k > 0.7 { (1.0 - k) / 0.3 } else { 1.0 });
        let l = r.range(STREAK_L[0], STREAK_L[1]);
        let m = (l / STREAK_STEP).ceil();
        let mut j = 0.0;
        while j <= m {
            let a = th - j * STREAK_STEP;
            let s = js::sin(a);
            if (s >= 0.0) != front {
                j += 1.0;
                continue;
            }
            let h = js::min(hh + BODY_TOP, h0 + age * STREAK_RISE - j * TRAIL);
            let rr = radius(js::min(h, hh), hh, wd) * (1.0 + js::min(FLARE.2, js::max(0.0, h - hh * FLARE.0) * FLARE.1));
            let u = j / m;
            let x = axis(js::min(h, hh), hh, ph) + js::cos(a) * rr;
            let y = -h + s * rr * tilt;
            let col = if front {
                if u < 0.15 { WHITE } else if u < 0.5 { c[6] } else { c[5] }
            } else if u < 0.3 {
                c[5]
            } else if u < 0.6 {
                c[4]
            } else {
                c[3]
            };
            p.dot(x, y, col, fade * (if u < 0.6 { 1.0 } else { 1.5 - u * 1.2 }) * (if front { 1.0 } else { 0.85 }));
            j += 1.0;
        }
    });
}

fn body(p: &mut Painter, c: &[u32], ph: f64, hh: f64, wd: f64) {
    p.each(-BODY_X, -hh - BODY_UP, BODY_X, 2.0, |p, x, y, sx, sy| {
        let h = -y;
        if h < 0.0 || h > hh + BODY_TOP {
            return;
        }
        let rr = radius(h, hh, wd);
        let dx = x - axis(h, hh, ph);
        let u = dx / rr;
        if u * u >= 1.0 {
            return;
        }
        let k = h / hh;
        let rim = js::pow(u.abs(), 3.0);
        let swirl = js::sin(js::asin(u) * 3.0 - TAU * ph * 2.0 + h * 0.2) * 0.5 + 0.5;
        let a = (0.07 + 0.24 * rim + 0.12 * swirl) * clamp01((1.0 - u.abs()) / 0.18) * (if k > 0.7 { js::max(0.0, (1.0 - k) / 0.3) } else { 1.0 }) * (if h < 4.0 { h / 4.0 } else { 1.0 });
        if a < 0.03 {
            return;
        }
        // only the rim and the swirl's crests light what is round them
        let lit = rim > 0.3 || swirl > 0.75;
        p.glowing(if lit { 1.0 } else { 0.0 }, |p| p.blend_px(sx, sy, if rim > 0.5 { c[6] } else if swirl > 0.6 { c[5] } else { c[4] }, a));
    });
}

fn orbiters(p: &mut Painter, c: &[u32], t: f64, o: &Opts, front: bool) {
    let hh = o.num("height");
    let (wd, tilt) = (o.num("width"), o.num("tilt"));
    let ph = t / D;
    cycle(t, D, o.num("flakes") as usize, o.num("seed"), |g: &Rng| g.range(ORBIT_LIFE[0], ORBIT_LIFE[1]), |age, life, r, i| {
        let h0 = r.range(0.0, hh * ORBIT_H0);
        let h = h0 + age * r.range(ORBIT_RISE[0], ORBIT_RISE[1]);
        let k = age / life;
        if h > hh + ORBIT_OVER {
            return;
        }
        let w = r.range(7.0, 11.0) * (1.5 - h / hh);
        let th = r.range(0.0, TAU) + age * w;
        let out = 1.0 + r.range(ORBIT_OUT[0], ORBIT_OUT[1]) + js::min(ORBIT_FLARE.2, js::max(0.0, h - hh * ORBIT_FLARE.0) * ORBIT_FLARE.1);
        let rr = radius(js::min(h, hh), hh, wd) * out;
        let s = js::sin(th);
        if (s >= 0.0) != front {
            return;
        }
        let x = axis(js::min(h, hh), hh, ph) + js::cos(th) * rr;
        let y = -h + s * rr * tilt;
        let big = i % 5 == 0;
        let fade = js::min(1.0, age / 0.1) * (if k > 0.8 { (1.0 - k) / 0.2 } else { 1.0 });
        if fade <= 0.0 {
            return;
        }
        let th2 = th - 0.25;
        let x2 = axis(js::min(h, hh), hh, ph) + js::cos(th2) * rr;
        let y2 = -h + ORBIT_TAIL + js::sin(th2) * rr * tilt;
        if front {
            p.line(x2, y2, x, y, |u: f64| if u > 0.6 { c[6] } else { c[4] }, |u: f64| u * fade);
            // Kept as written: `r.chance` advances the shared RNG only when `!big`.
            #[allow(clippy::if_same_then_else)]
            let col = if big { WHITE } else if r.chance(0.5) { WHITE } else { c[6] };
            p.glowing(if big { o.num("wind_glow") } else { 0.0 }, |p| p.dot(x, y, col, fade));
            if big {
                p.glowing(o.num("wind_glow"), |p| {
                    for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                        p.dot(x + dx, y + dy, c[6], fade);
                    }
                });
            }
        } else {
            p.line(x2, y2, x, y, c[3], |u: f64| u * fade * 0.8);
            p.dot(x, y, if big { c[5] } else { c[4] }, fade);
        }
    });
}

fn foot(p: &mut Painter, c: &[u32], t: f64, o: &Opts, front: bool) {
    let ph = t / D;
    cycle(t, D, o.num("foot") as usize, o.num("seed") + 5.0, |g: &Rng| g.range(FOOT_LIFE[0], FOOT_LIFE[1]), |age, life, r, _| {
        let th = r.range(0.0, TAU) + age * r.range(4.0, 6.0);
        let rr = FOOT_R + age * r.range(FOOT_SPREAD[0], FOOT_SPREAD[1]);
        let s = js::sin(th);
        let k = age / life;
        if (s >= 0.0) != front {
            return;
        }
        let x = axis(0.0, 1.0, ph) + js::cos(th) * rr;
        let y = -2.0 - age * r.range(FOOT_RISE[0], FOOT_RISE[1]) + s * rr * FOOT_FLAT;
        let rad = FOOT_RAD.0 + FOOT_RAD.1 * k;
        let a = 0.5 * js::pow(1.0 - k, 1.2) * js::min(1.0, age / 0.1);
        p.disc(x, y, rad, if front { c[6] } else { c[5] }, |d: f64, _: f64| a * (1.0 - d * d));
        p.disc(x - rad * 0.25, y - rad * 0.3, rad * 0.5, WHITE, |d: f64, _: f64| a * 0.5 * (1.0 - d * d) * (1.0 - k));
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    p.on(Layer::Back);
    p.glowing(o.num("funnel_glow"), |p| {
        for x in -SAND_X..=SAND_X {
            let x = x as f64;
            let d = x.abs() / SAND_X as f64;
            let hgt = js::round((1.0 - d * d) * (1.5 + rand!(x, 3) * 1.5));
            let mut j = 0.0;
            while j < hgt {
                p.px(x, -j, if j == hgt - 1.0 { WHITE } else { c[5] });
                j += 1.0;
            }
            p.dot(x, 0.0, c[6], 1.0 - d * 0.5);
            p.dot(x, 1.0, c[4], 0.8 - d * 0.6);
        }
    });
    p.on(Layer::Base);
    foot(p, &c, t, o, false);
    streaks(p, &c, t, o, false);
    orbiters(p, &c, t, o, false);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let hh = o.num("height");
    let (wd, tilt) = (o.num("width"), o.num("tilt"));
    let ph = t / D;
    p.on(Layer::Base);
    p.glowing(o.num("funnel_glow"), |p| body(p, &c, ph, hh, wd));
    streaks(p, &c, t, o, true);
    orbiters(p, &c, t, o, true);
    p.on(Layer::Front);
    foot(p, &c, t, o, true);
    cycle(t, D, o.num("puffs") as usize, o.num("seed") + 3.0, |g: &Rng| g.range(PUFF_LIFE[0], PUFF_LIFE[1]), |age, life, r, _| {
        let th = r.range(0.0, TAU);
        let rr = radius(hh, hh, wd) * (PUFF_SPREAD.0 + age * PUFF_SPREAD.1);
        let k = age / life;
        let rad = PUFF_RAD.0 + PUFF_RAD.1 * k;
        let rc = js::min(rr, PUFF_CAP);
        let x = axis(hh, hh, ph) + js::cos(th) * rc;
        let y = -hh - 2.0 - age * PUFF_RISE + js::sin(th) * rc * tilt;
        let a = 0.24 * (1.0 - k) * js::min(1.0, age / 0.15);
        p.glowing(o.num("snow_glow"), |p| p.disc(x, y, rad * 0.8, c[6], |d: f64, _: f64| a * (1.0 - d * d)));
    });
}
