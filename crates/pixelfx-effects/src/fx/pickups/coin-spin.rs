// The hover, floor shadow and glints follow Sprite Fusion's open-source pickup
// (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, coin3d, glint, Coin3dOpts, Offscreen};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.6;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Coin spin",
        desc: "A thick gold coin turning on its edge: an embossed star face, a reeded rim showing as it goes edge-on, a flash sweeping the face, bobbing over its shadow.",
        tags: &["pickup", "coin", "gold", "money", "loop"],
        size: [56.0, 56.0],
        origin: [28.0, 48.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#1e1206", "#4a2c08", "#86520c", "#c48412", "#f0b424", "#ffe066", "#fff6c4", "#ffffff"], "seed": 3 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const R: f64 = 7.0;
const TH: f64 = 3.0;
const HOVER: f64 = 17.0;

pub fn draw_back(p: &mut Painter, t: f64, _o: &Opts) {
    let ph = t / D;
    let th = ph * TAU;
    let y = -HOVER - 2.0 * js::sin(ph * TAU);
    // the shadow narrows as the coin turns edge-on and thins as it rises
    blob_shadow(p, 0.0, 2.5 + 4.5 * js::cos(th).abs() + 1.5 * js::sin(th).abs(), 0.85 - (-y - HOVER + 2.0) * 0.06, 0.0);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let ph = t / D;
    let th = ph * TAU;
    let y = -HOVER - 2.0 * js::sin(ph * TAU);
    // warm light round it, swelling when the face catches the light
    let facing = js::cos(th).abs();
    p.glow(0.0, y, 20.0, c[4], 0.3 + 0.12 * facing);
    let mut l = Offscreen::new(32, 32);
    let flash = coin3d(&mut l, p, 0.0, y, R, TH, th, &c, &Coin3dOpts::default());
    p.glow(-1.0, y - 1.0, 12.0, c[6], 0.35 * flash);
    // a star glint where the flash leaves the rim
    if flash > 0.3 {
        glint(p, -4.0, y - 4.0, 1.0 + 3.2 * flash, c[6], 0.5 * flash, scale(c[6], 0.8));
    }
    // little twinkles round it, one after another
    for i in 0..5 {
        let fi = i as f64;
        let life = 0.35;
        let age = (((t - (fi / 5.0) * D - rand!(i, seed, 3) * 0.08) % D) + D) % D;
        if age > life {
            continue;
        }
        let a = rand!(i, seed, 1) * TAU + fi * 2.1;
        let d = 10.0 + rand!(i, seed, 2) * 5.0;
        let k = js::sin((age / life) * PI);
        let col = if i % 2 != 0 { c[6] } else { WHITE };
        glint(p, js::cos(a) * d, y + js::sin(a) * d * 0.85 - age * 8.0, js::round(2.0 * k), col, 0.35 * k, scale(col, 0.8));
    }
}
