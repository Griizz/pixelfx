// Tongues built from nested layers, each narrower and shorter than the last, are adapted from Sprite Fusion's
// open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
// Here the layers run the other way: a pale skin outside, violet within, a black heart at the core.
use pixelfx::core::bounds::{ellipse_reach, glow_reach, halo_reach, rect};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shadow flames",
        desc: "Inside-out fire on the floor: a black heart wrapped in violet flame with pale skin and tips, shedding embers and dark smoke.",
        tags: &["shadow", "fire", "flame", "ground", "dark", "magic", "loop"],
        canvas: reach!(extent),
        duration: 2.4,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "height": 1, "width": 1, "licks": 34, "embers": 30, "smoke": 14, "flames_glow": 1, "sparks_glow": 1, "seed": 12 }"##,
        controls: &[
            Control { key: "height", label: "Flame height", group: "Flames", help: "How tall the tongues of flame burn.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "width", label: "Flame width", group: "Flames", help: "How wide the tongues of flame burn.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control::glow("flames_glow", "Flames"),
            Control { key: "licks", label: "Flame licks", group: "Sparks", help: "Licks of pale flame breaking off the tips.", kind: ControlKind::Count { min: 0, max: 70 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers drifting up from the fire.", kind: ControlKind::Count { min: 0, max: 70 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Dark smoke climbing off the tips.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.4;
const GX: i64 = 22;
const GY: i64 = 60;
// tongues: offset, base height, width, seed; the middle tallest
const TONGUES: [[f64; 4]; 5] = [[-11.0, 20.0, 4.2, 1.0], [11.0, 22.0, 4.4, 2.0], [-6.0, 31.0, 5.4, 3.0], [6.0, 29.0, 5.2, 4.0], [0.0, 40.0, 6.6, 5.0]];
// layers from the outside in: width share, height share, which tone (3 is the black heart)
const LAYERS: [(f64, f64, i8); 4] = [(1.0, 1.0, 0), (0.8, 0.88, 1), (0.54, 0.68, 2), (0.32, 0.48, 3)];
// the scorched floor (y, rx, ry) and the glow pooled on it (y, radius, strength)
const FLOOR: (f64, f64, f64) = (0.5, 22.0, 3.2);
const FLOOR_GLOW: (f64, f64, f64) = (-2.0, 46.0, 0.3);
// smoke: how far it starts from the middle, the sway, where it starts, how far it climbs, its radius (young, old)
const SMOKE_X: f64 = 6.0;
const SMOKE_SWAY: f64 = 5.0;
const SMOKE_BASE: f64 = -30.0;
const SMOKE_RISE: (f64, f64) = (36.0, 52.0);
const SMOKE_RAD: (f64, f64) = (3.0, 6.0);
// licks: spread round a tongue, drift, the share of the tongue's height they start at, how far they rise, radius
const LICK_X: f64 = 4.0;
const LICK_DRIFT: f64 = 5.0;
const LICK_UP: (f64, f64) = (0.45, 0.85);
const LICK_RISE: (f64, f64) = (10.0, 20.0);
const LICK_RAD: (f64, f64) = (1.0, 2.2);
// embers: spread, sway, where they start, how far they climb
const EMBER_X: f64 = 12.0;
const EMBER_SWAY: f64 = 5.0;
const EMBER_BASE: f64 = -10.0;
const EMBER_RISE: (f64, f64) = (40.0, 70.0);
// the lit pixels that can sit within one block of the halo's cells: the tongues' skin and violet, a lick, an ember
const TONGUE_PX: f64 = 1000.0;
const LICK_PX: f64 = 8.0;
const EMBER_PX: f64 = 1.0;

// the floor, its glow, the tongues' grid, and what drifts off them: smoke, licks, embers
fn extent(o: &Opts) -> Extent {
    let (fg, sg) = (o.num("flames_glow"), o.num("sparks_glow"));
    let floor = ellipse_reach(0.0, FLOOR.0, FLOOR.1, FLOOR.2).union(glow_reach(0.0, FLOOR_GLOW.0, FLOOR_GLOW.1, FLOOR_GLOW.2 * fg));
    // the grid holds every pixel of the tongues: they are cut to it
    let grid = rect([-GX as f64, GX as f64], [-GY as f64, 0.0]);
    let smoke_x = SMOKE_X + SMOKE_SWAY;
    let smoke = rect([-smoke_x, smoke_x], [SMOKE_BASE - SMOKE_RISE.1, SMOKE_BASE]).grow(SMOKE_RAD.0 + SMOKE_RAD.1 + 0.5);
    let tallest = TONGUES.iter().fold(0.0f64, |m, t| m.max(t[1]));
    let reach_x = TONGUES.iter().fold(0.0f64, |m, t| m.max(t[0].abs())) + LICK_X + LICK_DRIFT;
    let lick_rad = LICK_RAD.1 + 0.3 + 0.6;
    let licks = rect([-reach_x, reach_x], [-tallest * LICK_UP.1 - LICK_RISE.1, 0.0]).grow(lick_rad + 0.5);
    // half of the licks and the embers that are up at once sit in one block
    let lick_px = o.num("licks") * 0.2 * LICK_PX;
    let ember_px = o.num("embers") * 0.6 * EMBER_PX;
    let ember_x = EMBER_X + EMBER_SWAY;
    let embers = rect([-ember_x, ember_x], [EMBER_BASE - EMBER_RISE.1, EMBER_BASE]);
    let tongues = halo_reach(grid, TONGUE_PX, fg);
    let sparks = halo_reach(licks.union(embers), (lick_px + ember_px) * 0.5, sg);
    floor.union(grid).union(smoke).union(licks).union(tongues).union(sparks)
}

// noise that comes back to where it started each loop. JS default speed = 5.
fn lnoise(t: f64, v: f64, seed: f64, speed: f64) -> f64 {
    noise2(js::cos((TAU * t) / D) * speed + v, js::sin((TAU * t) / D) * speed, seed)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    // the scorched floor: a dark burn, violet light pooled on it
    let (c0, c1) = (c[0], c[1]);
    p.ellipse(0.0, FLOOR.0, FLOOR.1, FLOOR.2, |d: f64, _: f64| if d < 0.6 { c0 } else { c1 }, |d: f64, _: f64| if d < 0.85 { 1.0 } else { (1.0 - d) * 6.0 });
    p.glow(0.0, FLOOR_GLOW.0, FLOOR_GLOW.1, c[4], FLOOR_GLOW.2 * o.num("flames_glow"));
    // dark smoke climbing off the tips, a lit rim on its underside
    p.on(Layer::Front);
    cycle(t, D, o.num("smoke") as usize, s + 1.0, |r: &Rng| r.range(1.2, 1.9), |age, l, r, _| {
        let u = age / l;
        let x = r.range(-SMOKE_X, SMOKE_X) + js::sin(u * 4.0 + r.range(0.0, 6.0)) * SMOKE_SWAY * u;
        let y = SMOKE_BASE - u * r.range(SMOKE_RISE.0, SMOKE_RISE.1);
        let rad = SMOKE_RAD.0 + u * SMOKE_RAD.1;
        let a = js::min(1.0, u * 6.0) * (1.0 - u) * 0.7;
        p.disc(x, y, rad, mix(mix(c[3], c[2], 0.5), c[1], u), a);
        p.disc(x - rad * 0.2, y - rad * 0.3, rad * 0.5, c[3], a * 0.4);
        p.disc(x, y + rad * 0.45, rad * 0.55, c[5], a * 0.45 * (1.0 - u));
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let (hk, wk) = (o.num("height"), o.num("width"));
    let tone = [c[6], c[4], c[2], c[0]];
    let gw = (GX * 2) as usize;
    // rasterize the tongues, outermost first, into a grid of tones
    let mut grid = vec![-1i8; gw * GY as usize];
    let mut set = |x: f64, y: f64, v: i8| {
        let i = js::round(x) + GX as f64;
        let j = js::round(y) + GY as f64;
        if i >= 0.0 && j >= 0.0 && i < (GX * 2) as f64 && j < GY as f64 {
            grid[j as usize * gw + i as usize] = v;
        }
    };
    let mut order: Vec<usize> = (0..TONGUES.len()).collect();
    order.sort_by(|&a, &b| (TONGUES[b][0].abs() - TONGUES[a][0].abs()).partial_cmp(&0.0).unwrap());
    for i in order {
        let [dx, h0, w, n] = TONGUES[i];
        let w = w * wk;
        let h = h0 * hk * (0.78 + 0.22 * lnoise(t, n * 3.0, n, 4.0));
        let sway = lnoise(t, n * 7.0, n + 9.0, 3.0) * 3.0;
        for (lw, lh, tn) in LAYERS {
            let hl = h * lh;
            let mut r = 0.0;
            while r <= hl {
                let u = r / js::max(1.0, hl);
                let half = w * lw * js::pow(1.0 - u, 0.85) * js::min(1.0, (r + 1.5) / 3.5) + lnoise(t, r * 0.45 + n, n + 20.0, 6.0) * 1.1 + lnoise(t, r * 1.3 + n * 5.0, n + 50.0, 9.0) * 0.6;
                let cx = dx + sway * u * u * lh + lnoise(t, r * 0.2 + n * 2.0, n + 30.0, 5.0) * u * 1.4;
                if half < 0.3 {
                    r += 1.0;
                    continue;
                }
                let mut x = js::round(cx - half);
                let x1 = js::round(cx + half);
                while x <= x1 {
                    // the skin breaks up near the top: pixels flicker out of it
                    if !(tn == 0 && u > 0.45 && lnoise(t, x * 0.9 + r * 0.7 + n, n + 60.0, 8.0) > 0.35) {
                        set(x, -r, tn);
                    }
                    x += 1.0;
                }
                r += 1.0;
            }
        }
    }
    // draw it: the pale skin whitening to its tips, the black heart pure black and throwing no light
    p.glowing(o.num("flames_glow"), |p| {
        for j in 0..GY {
            for i in 0..GX * 2 {
                let v = grid[j as usize * gw + i as usize];
                if v < 0 {
                    continue;
                }
                let x = (i - GX) as f64;
                let y = (j - GY) as f64;
                let mut col = tone[v as usize];
                let above = if j >= 1 { grid[(j - 1) as usize * gw + i as usize] } else { -1 };
                if v == 0 && y < -24.0 && above < 0 {
                    col = if y < -32.0 { WHITE } else { c[7] };
                }
                if v == 3 {
                    p.glowing(0.0, |p| p.px(x + 0.5, y + 0.5, col));
                } else {
                    p.px(x + 0.5, y + 0.5, col);
                }
            }
        }
    });
    // licks of pale flame breaking off the tips, and embers drifting up, flickering, cooling to violet
    p.glowing(o.num("sparks_glow"), |p| {
        cycle(t, D, o.num("licks") as usize, s, |r: &Rng| r.range(0.25, 0.5), |age, l, r, _| {
            let u = age / l;
            let k = r.int(0.0, 4.0);
            let [dx, h0, _, _] = TONGUES[k as usize];
            let x = dx + r.range(-LICK_X, LICK_X) + u * r.range(-LICK_DRIFT, LICK_DRIFT);
            let y = -h0 * r.range(LICK_UP.0, LICK_UP.1) - u * r.range(LICK_RISE.0, LICK_RISE.1);
            let rad = r.range(LICK_RAD.0, LICK_RAD.1) * (1.0 - u) + 0.3;
            p.circle(x, y, rad + 0.6, if u < 0.5 { c[6] } else { c[4] }, 1.0);
            if rad > 1.0 {
                p.circle(x, y + 0.4, rad * 0.5, if u < 0.3 { c[2] } else { c[4] }, 1.0);
            }
        });
        cycle(t, D, o.num("embers") as usize, s + 2.0, |r: &Rng| r.range(1.0, 1.8), |age, l, r, _| {
            let u = age / l;
            let x = r.range(-EMBER_X, EMBER_X) + js::sin(u * 6.0 + r.range(0.0, 6.0)) * EMBER_SWAY * u;
            let y = EMBER_BASE - u * r.range(EMBER_RISE.0, EMBER_RISE.1);
            if u > 0.7 && js::sin(age * 40.0 + x) < 0.0 {
                return;
            }
            p.px(x, y, if u < 0.3 { WHITE } else if u < 0.6 { c[7] } else { c[6] });
        });
    });
    // no light on the black heart
    for j in 0..GY {
        for i in 0..GX * 2 {
            if grid[j as usize * gw + i as usize] == 3 {
                let lx = (i - GX) as f64 + 0.5;
                let ly = (j - GY) as f64 + 0.5;
                let sx = p.cell_x(lx, ly) - p.ox;
                let sy = p.cell_y(lx, ly) - p.oy;
                if sx >= 0.0 && sy >= 0.0 && sx < p.w && sy < p.h {
                    p.frame.light[(sy * p.w + sx) as usize] = 0;
                }
            }
        }
    }
}
