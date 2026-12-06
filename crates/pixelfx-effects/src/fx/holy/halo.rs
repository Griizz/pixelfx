use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Halo",
        desc: "A ring of gold light floats over the head with a glint running round it; fine dust sifts down from it and the head catches its light.",
        tags: &["holy", "halo", "saint", "buff", "glow", "character", "loop"],
        size: [56.0, 80.0],
        origin: [28.0, 70.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: GOLD
        options: r##"{ "palette": ["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"], "seed": 5 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let pray = pose! { turn: 1.1, fx: -1, fy: -26, bx: 2, by: -26, armsFront: true, hy: 1, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, pray.clone()),
            key(0.5, pose! { ..pray, crouch: 1 }),
            key(1.0, pose! { ..pray, crouch: 1, hy: 2 }),
            key(1.5, pose! { ..pray, crouch: 1 }),
            key(2.0, pray),
        ]),
        ..Act::DEFAULT
    }
}

const D: f64 = 2.0;
const HY: f64 = -46.0;
const RX: f64 = 9.5;
const RY: f64 = 2.6;
// how far apart two angles are (0..π)
fn apart(a: f64, b: f64) -> f64 {
    ((((a - b + PI) % TAU) + TAU) % TAU - PI).abs()
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = (t / D) * TAU;
    let seed = o.num("seed");
    let y0 = HY + if js::sin(ph) > 0.55 { -1.0 } else { 0.0 };
    let gl = PI / 2.0 + ph;
    // the hair under it catches the light
    if let Some(a) = o.actor() {
        let m = &*a.mask;
        let px = a.pixels.as_deref().unwrap_or(&[]);
        for i in 0..m.w {
            for j in 0..m.h.min(9) {
                let col = px[j * m.w + i];
                if col == 0 || luma(col) < 0.15 {
                    continue;
                }
                let x = a.x + i as f64;
                let y = a.y + j as f64;
                p.px(x, y, mix(col, c[6], 0.45));
                let c2 = px.get((j + 1) * m.w + i).copied().unwrap_or(0);
                if c2 != 0 && luma(c2) >= 0.15 {
                    p.px(x, y + 1.0, mix(c2, c[5], 0.18));
                }
                for d in 0..=4 {
                    let d = d as f64;
                    p.light(x, y + d, c[4], 0.3 * (1.0 - d / 5.0));
                }
                break;
            }
        }
    }
    // the ring
    let n = 92.0;
    let mut j = 0.0;
    while j < n {
        let g = (j / n) * TAU;
        let x = js::cos(g) * RX;
        let y = y0 + js::sin(g) * RY;
        let near = js::sin(g) >= 0.0;
        let shimmer = js::sin(g * 3.0 - ph * 2.0) > 0.7;
        let hot = apart(g, gl) < 0.3;
        if near {
            p.on(Layer::Base);
            p.px(x, y, if hot || shimmer { WHITE } else { c[6] });
            p.px(x, y + 1.0, if hot { c[6] } else { c[4] });
        } else {
            p.on(Layer::Back);
            p.dot(x, y, if hot { WHITE } else if shimmer { c[6] } else { c[5] }, 0.9);
        }
        j += 1.0;
    }
    p.glow(0.0, y0, 20.0, c[4], 0.4);
    p.glow(0.0, y0 + 1.0, 9.0, WHITE, 0.16);
    p.on(Layer::Base);
    let gx = js::cos(gl) * RX;
    let gy = y0 + js::sin(gl) * RY;
    if js::sin(gl) > -0.2 {
        sparkle(p, gx, gy + 0.5, 1.5 + 2.5 * js::max(0.0, js::sin(gl)), WHITE, c[6], 0.45);
    } else {
        p.glow(gx, gy, 5.0, c[6], 0.3);
    }
    // light falls from it onto the head
    p.glow_line(0.0, y0 + 2.0, 0.0, y0 + 9.0, 9.0, c[4], 0.16);
    // little stars wink on and off about the ring
    cycle(t, D, 6, seed + 3.0, |g: &Rng| g.range(0.3, 0.5), |age, life, r, _| {
        let g = r.range(0.0, TAU);
        let d = r.range(1.1, 1.5);
        let k = js::sin((age / life) * PI);
        let y = y0 + js::sin(g) * RY * d - r.range(1.0, 4.0);
        sparkle(p, js::cos(g) * RX * d, y, 1.0 + 2.0 * k, WHITE, c[6], 0.4 * k);
    });
    // dust sifting down off the ring
    p.on(Layer::Front);
    cycle(t, D, 16, seed, |g: &Rng| g.range(0.8, 1.5), |age, life, r, _| {
        let g = r.range(0.0, TAU);
        let u = age / life;
        let x = js::cos(g) * RX * r.range(0.8, 1.0) + js::sin(u * 5.0 + g) * 1.2;
        let y = y0 + js::sin(g) * RY + 1.0 + u * r.range(7.0, 14.0);
        let tw = 0.6 + 0.4 * js::sin(age * 18.0 + g * 7.0);
        let k = js::sin(u * PI) * tw;
        p.dot(x, y, if tw > 0.85 { WHITE } else { c[6] }, js::min(1.0, k * 1.5));
        p.light(x, y, c[5], 0.5 * k);
    });
}
