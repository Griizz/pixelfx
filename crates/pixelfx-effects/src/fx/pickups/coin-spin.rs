// The hover, floor shadow and glints follow Sprite Fusion's open-source pickup
// (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, blob_shadow_reach, coin3d, coin3d_reach, glint, glint_reach, Coin3dOpts, Offscreen};
use pixelfx::core::bounds::{glow_radius, reach, sweep};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.6;
// what reaches: the warm glow and the extra it swells by, the flash glow, the face glint's arm and strength, the
// twinkles' distance from the coin (base, spread), their squash, rise, arm and strength, the shadow's half-width
const GLOW: f64 = 20.0;
const FACING_K: f64 = 0.12;
const FLASH_GLOW: f64 = 12.0;
const FLASH_K: f64 = 0.35;
const GLINT_ARM: [f64; 2] = [1.0, 3.2];
const GLINT_K: f64 = 0.5;
const TWINKLE_D: [f64; 2] = [10.0, 5.0];
const TWINKLE_SQUASH: f64 = 0.85;
const TWINKLE_RISE: f64 = 8.0;
const TWINKLE_LIFE: f64 = 0.35;
const TWINKLE_ARM: f64 = 2.0;
const TWINKLE_K: f64 = 0.35;
const SHADOW_RX: [f64; 3] = [2.5, 4.5, 1.5];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Coin spin",
        desc: "A thick gold coin turning on its edge: an embossed star face, a reeded rim showing as it goes edge-on, a flash sweeping the face, bobbing over its shadow.",
        tags: &["pickup", "coin", "gold", "money", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1e1206", "#4a2c08", "#86520c", "#c48412", "#f0b424", "#ffe066", "#fff6c4", "#ffffff"],
            "spins": 1,
            "radius": 7,
            "thick": 3,
            "hover": 17,
            "bob": 2,
            "glow": 0.3,
            "twinkles": 5,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "radius", label: "Coin size", group: "Coin", help: "Radius of the coin, in pixels.", kind: ControlKind::Num { min: 4.0, max: 9.0, step: 0.5 } },
            Control { key: "thick", label: "Thickness", group: "Coin", help: "How thick the coin's edge is.", kind: ControlKind::Num { min: 1.0, max: 5.0, step: 0.5 } },
            Control { key: "spins", label: "Spins per loop", group: "Motion", help: "How many times the coin turns per cycle.", kind: ControlKind::Count { min: 1, max: 3 } },
            Control { key: "hover", label: "Hover height", group: "Motion", help: "How high the coin floats, in pixels.", kind: ControlKind::Num { min: 10.0, max: 22.0, step: 1.0 } },
            Control { key: "bob", label: "Bob", group: "Motion", help: "How far the coin bobs up and down.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.5 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the warm light round the coin.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "twinkles", label: "Twinkles", group: "Light", help: "Twinkles winking round the coin.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "palette", label: "Gold colours", group: "Colour", help: "Gold ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// the coin hovers between `hover - bob` and `hover + bob` up; round it go its box, its glows and glint, the twinkles
// (up to `TWINKLE_D` out, squashed, and `TWINKLE_RISE` per second for their life higher) and, on the floor, the shadow
fn geometry(o: &Opts) -> Geometry {
    let (hover, bob) = (o.num("hover"), o.num("bob"));
    let mut e = coin3d_reach(o.num("radius"), o.num("thick"))
        .union(reach(0.0, 0.0, glow_radius(GLOW, o.num("glow") + FACING_K)))
        .union(reach(-1.0, -1.0, glow_radius(FLASH_GLOW, FLASH_K)))
        .union(sweep(glint_reach(GLINT_ARM[0] + GLINT_ARM[1], GLINT_K), [-4.0, -4.0], [-4.0, -4.0]));
    if o.num("twinkles") > 0.0 {
        let d = TWINKLE_D[0] + TWINKLE_D[1];
        e = e.union(sweep(glint_reach(TWINKLE_ARM, TWINKLE_K), [-d, d], [-d * TWINKLE_SQUASH - TWINKLE_RISE * TWINKLE_LIFE, d * TWINKLE_SQUASH]));
    }
    let rx = SHADOW_RX[0] + (SHADOW_RX[1] * SHADOW_RX[1] + SHADOW_RX[2] * SHADOW_RX[2]).sqrt();
    sweep(e, [0.0, 0.0], [-(hover + bob), -(hover - bob)]).union(blob_shadow_reach([0.0, 0.0], rx, 0.0)).slack().geometry()
}


pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let (hover, bob) = (o.num("hover"), o.num("bob"));
    let ph = t / D;
    let th = ph * TAU * o.num("spins");
    let y = -hover - bob * js::sin(ph * TAU);
    // the shadow narrows as the coin turns edge-on and thins as it rises
    blob_shadow(p, 0.0, SHADOW_RX[0] + SHADOW_RX[1] * js::cos(th).abs() + SHADOW_RX[2] * js::sin(th).abs(), 0.85 - (-y - hover + bob) * 0.06, 0.0);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let ph = t / D;
    let th = ph * TAU * o.num("spins");
    let y = -o.num("hover") - o.num("bob") * js::sin(ph * TAU);
    // warm light round it, swelling when the face catches the light
    let facing = js::cos(th).abs();
    p.glow(0.0, y, GLOW, c[4], o.num("glow") + FACING_K * facing);
    let mut l = Offscreen::new(32, 32);
    let flash = coin3d(&mut l, p, 0.0, y, o.num("radius"), o.num("thick"), th, &c, &Coin3dOpts::default());
    p.glow(-1.0, y - 1.0, FLASH_GLOW, c[6], FLASH_K * flash);
    // a star glint where the flash leaves the rim
    if flash > 0.3 {
        glint(p, -4.0, y - 4.0, GLINT_ARM[0] + GLINT_ARM[1] * flash, c[6], GLINT_K * flash, scale(c[6], 0.8));
    }
    // little twinkles round it, one after another
    let nt = o.num("twinkles") as usize;
    for i in 0..nt {
        let fi = i as f64;
        let life = TWINKLE_LIFE;
        let age = (((t - (fi / nt as f64) * D - rand!(i, seed, 3) * 0.08) % D) + D) % D;
        if age > life {
            continue;
        }
        let a = rand!(i, seed, 1) * TAU + fi * 2.1;
        let d = TWINKLE_D[0] + rand!(i, seed, 2) * TWINKLE_D[1];
        let k = js::sin((age / life) * PI);
        let col = if i % 2 != 0 { c[6] } else { WHITE };
        glint(p, js::cos(a) * d, y + js::sin(a) * d * TWINKLE_SQUASH - age * TWINKLE_RISE, js::round(TWINKLE_ARM * k), col, TWINKLE_K * k, scale(col, 0.8));
    }
}
