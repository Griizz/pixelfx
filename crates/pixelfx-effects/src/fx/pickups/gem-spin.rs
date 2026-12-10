// The hover, floor shadow and twinkle glints follow Sprite Fusion's open-source pickup and sparkle
// (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, brilliant, draw_gem, glint, BrilliantOpts, Gem, GemOpts, Offscreen};
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Gem spin",
        desc: "A brilliant-cut ruby turning on its axis: real facets catch the light in turn, flashes roll over the crown, refracted light slides across the floor, sparkles wink round it.",
        tags: &["pickup", "gem", "jewel", "treasure", "ruby", "loop"],
        size: [64.0, 64.0],
        origin: [32.0, 56.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#16040e", "#3e0a1e", "#760e2e", "#b8163c", "#ec3250", "#ff7482", "#ffc4c8", "#ffffff"],
            "hover": 19,
            "bob": 1.8,
            "tilt": 0.22,
            "halo": 0.34,
            "refract": 3,
            "sparkles": 8,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "hover", label: "Hover height", group: "Motion", help: "How high the gem floats, in pixels.", kind: ControlKind::Num { min: 12.0, max: 24.0, step: 1.0 } },
            Control { key: "bob", label: "Bob", group: "Motion", help: "How far the gem bobs up and down.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.2 } },
            Control { key: "tilt", label: "Tilt", group: "Gem", help: "How far the gem tips toward the viewer.", kind: ControlKind::Num { min: 0.0, max: 0.45, step: 0.01 } },
            Control { key: "halo", label: "Halo", group: "Light", help: "Strength of the ring of light round the gem.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "refract", label: "Floor lights", group: "Light", help: "Patches of refracted light sliding over the floor.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "sparkles", label: "Sparkles", group: "Light", help: "Sparkles winking round the gem.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Gem colours", group: "Colour", help: "Ruby ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

static GEM: LazyLock<Gem> =
    LazyLock::new(|| brilliant(&BrilliantOpts { r: 7.5, crown: 3.2, table: 0.5, pavilion: 9.5, girdle: 0.9, ..BrilliantOpts::default() }));

// where the gem is: hovering, one slow bob a loop, turning four facets a loop
fn pose(t: f64, tt: f64, o: &Opts) -> (f64, f64) {
    (-o.num("hover") - o.num("bob") * js::sin((t / tt) * TAU), (t / tt) * PI)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let (y, spin) = pose(t, D, o);
    let lift = (-y - o.num("hover") + 2.0) / 4.0;
    blob_shadow(p, 0.0, 8.0 - lift * 1.5, 0.75 - lift * 0.2, 0.0);
    // light refracted through the stone, sliding over the floor as it turns
    let nr = o.num("refract") as usize;
    for k in 0..nr {
        let a = spin * 4.0 + (k as f64 * TAU) / nr as f64;
        let x = js::sin(a) * 9.0;
        let k2 = 0.5 + 0.5 * js::cos(a);
        if k2 < 0.15 {
            continue;
        }
        p.dot(x, 0.0, if k2 > 0.7 { c[6] } else { c[5] }, k2 * 1.2);
        p.dot(x + 1.0, 0.0, c[4], k2 * 0.8);
        p.dot(x - 1.0, 0.0, c[4], k2 * 0.6);
        p.glow(x + 0.5, 0.0, 6.0, c[5], 0.3 * k2);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let (y, spin) = pose(t, D, o);
    // its light: a wide soft halo and a hot heart
    p.glow_ring(0.0, y - 1.0, 5.0, 15.0, c[4], o.num("halo"));
    p.glow(0.0, y, 26.0, c[3], 0.14);
    let mut l = Offscreen::new(32, 32);
    draw_gem(&mut l, p, &GEM, 0.0, y, spin, &c, &GemOpts { tilt: o.num("tilt"), ..GemOpts::default() });
    // a star flares where a facet swings square to the light, twice a loop
    let f = ((spin * 4.0) / TAU) % 1.0;
    let fk = js::max(0.0, 1.0 - (f - 0.5).abs() / 0.08);
    if fk > 0.0 {
        glint(p, -3.0, y - 3.0, 3.4 * ease::out_quad(fk), c[6], 0.45 * fk, scale(c[6], 0.8));
    }
    // sparkles wink on and off round it, one after another
    let ns = o.num("sparkles") as usize;
    for i in 0..ns {
        let fi = i as f64;
        let life = 0.4;
        let age = (((t - (fi / ns as f64) * D - rand!(i, seed, 3) * 0.1) % D) + D) % D;
        if age > life {
            continue;
        }
        let a = rand!(i, seed, 1) * TAU + fi * 2.4;
        let d = 10.0 + rand!(i, seed, 2) * 7.0;
        let k = js::sin((age / life) * PI);
        let col = if i % 3 != 0 { c[6] } else { WHITE };
        glint(p, js::cos(a) * d, y + js::sin(a) * d * 0.8 - age * 6.0, js::round(2.4 * k * (0.6 + 0.4 * rand!(i, 9))), col, 0.4 * k, scale(col, 0.8));
    }
}
