// Tongues built from nested layers, each narrower and shorter than the last, are adapted from Sprite Fusion's
// open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
// Here the layers run the other way: a pale skin outside, violet within, a black heart at the core.
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shadow flames",
        desc: "Inside-out fire on the floor: a black heart wrapped in violet flame with pale skin and tips, shedding embers and dark smoke.",
        tags: &["shadow", "fire", "flame", "ground", "dark", "magic", "loop"],
        size: [104.0, 112.0],
        origin: [52.0, 102.0],
        duration: 2.4,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "height": 1, "width": 1, "licks": 34, "embers": 30, "smoke": 14, "glow": 1, "seed": 12 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        controls: &[
            Control { key: "height", label: "Flame height", group: "Flames", help: "How tall the tongues of flame burn.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "width", label: "Flame width", group: "Flames", help: "How wide the tongues of flame burn.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "glow", label: "Glow", group: "Flames", help: "Strength of the violet light round the fire.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "licks", label: "Flame licks", group: "Sparks", help: "Licks of pale flame breaking off the tips.", kind: ControlKind::Count { min: 0, max: 70 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers drifting up from the fire.", kind: ControlKind::Count { min: 0, max: 70 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Dark smoke climbing off the tips.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// Front holds only the smoke; with none it goes unused
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("smoke") > 0.0 {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Back, Layer::Base, Layer::Light]
    }
}

const D: f64 = 2.4;
const GX: i64 = 22;
const GY: i64 = 60;
// tongues: offset, base height, width, seed; the middle tallest
const TONGUES: [[f64; 4]; 5] = [[-11.0, 20.0, 4.2, 1.0], [11.0, 22.0, 4.4, 2.0], [-6.0, 31.0, 5.4, 3.0], [6.0, 29.0, 5.2, 4.0], [0.0, 40.0, 6.6, 5.0]];
// layers from the outside in: width share, height share, which tone (3 is the black heart)
const LAYERS: [(f64, f64, i8); 4] = [(1.0, 1.0, 0), (0.8, 0.88, 1), (0.54, 0.68, 2), (0.32, 0.48, 3)];

// noise that comes back to where it started each loop. JS default speed = 5.
fn lnoise(t: f64, v: f64, seed: f64, speed: f64) -> f64 {
    noise2(js::cos((TAU * t) / D) * speed + v, js::sin((TAU * t) / D) * speed, seed)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    // the scorched floor: a dark burn, violet light pooled on it
    let (c0, c1) = (c[0], c[1]);
    p.ellipse(0.0, 0.5, 22.0, 3.2, |d: f64, _: f64| if d < 0.6 { c0 } else { c1 }, |d: f64, _: f64| if d < 0.85 { 1.0 } else { (1.0 - d) * 6.0 });
    p.glow(0.0, -2.0, 46.0, c[4], 0.3 * o.num("glow"));
    // dark smoke climbing off the tips, a lit rim on its underside
    p.on(Layer::Front);
    cycle(t, D, o.num("smoke") as usize, s + 1.0, |r: &Rng| r.range(1.2, 1.9), |age, l, r, _| {
        let u = age / l;
        let x = r.range(-6.0, 6.0) + js::sin(u * 4.0 + r.range(0.0, 6.0)) * 5.0 * u;
        let y = -30.0 - u * r.range(36.0, 52.0);
        let rad = 3.0 + u * 6.0;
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
    // draw it: the pale skin whitening to its tips, the black heart pure black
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
            p.px(x + 0.5, y + 0.5, col);
        }
    }
    // licks of pale flame breaking off the tips
    cycle(t, D, o.num("licks") as usize, s, |r: &Rng| r.range(0.25, 0.5), |age, l, r, _| {
        let u = age / l;
        let k = r.int(0.0, 4.0);
        let [dx, h0, _, _] = TONGUES[k as usize];
        let x = dx + r.range(-4.0, 4.0) + u * r.range(-5.0, 5.0);
        let y = -h0 * r.range(0.45, 0.85) - u * r.range(10.0, 20.0);
        let rad = r.range(1.0, 2.2) * (1.0 - u) + 0.3;
        p.circle(x, y, rad + 0.6, if u < 0.5 { c[6] } else { c[4] }, 1.0);
        if rad > 1.0 {
            p.circle(x, y + 0.4, rad * 0.5, if u < 0.3 { c[2] } else { c[4] }, 1.0);
        }
    });
    // embers drifting up, flickering, cooling to violet
    cycle(t, D, o.num("embers") as usize, s + 2.0, |r: &Rng| r.range(1.0, 1.8), |age, l, r, _| {
        let u = age / l;
        let x = r.range(-12.0, 12.0) + js::sin(u * 6.0 + r.range(0.0, 6.0)) * 5.0 * u;
        let y = -10.0 - u * r.range(40.0, 70.0);
        if u > 0.7 && js::sin(age * 40.0 + x) < 0.0 {
            return;
        }
        p.px(x, y, if u < 0.3 { WHITE } else if u < 0.6 { c[7] } else { c[6] });
        p.glow(x, y, 3.0, c[6], 0.35 * (1.0 - u));
    });
    // light: a violet bloom round it, but none on the black heart
    let fl = 0.85 + 0.15 * lnoise(t, 0.0, 77.0, 6.0);
    p.glow(0.0, -16.0, 52.0, c[4], 0.5 * fl * o.num("glow"));
    p.glow(0.0, -12.0, 26.0, c[6], 0.34 * fl * o.num("glow"));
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
