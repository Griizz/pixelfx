// The hover, floor shadow and twinkle glints follow Sprite Fusion's open-source pickup and sparkle
// (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, blob_shadow_reach, brilliant, draw_gem, gem_reach, glint, glint_reach, BrilliantOpts, Gem, GemOpts, Offscreen};
use pixelfx::core::bounds::{glow_radius, reach, sweep};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

const D: f64 = 2.4;
// what reaches: the halo (radius, width, strength cap) and heart glow, the facet star's arm and strength, the
// sparkles' distance from the gem (base, spread), squash, life, rise, arm and strength, the floor shadow's
// half-width and how the bob narrows it, the refracted lights' span, glow and strength
const HALO: [f64; 2] = [5.0, 15.0];
const HEART_GLOW: f64 = 26.0;
const HEART_K: f64 = 0.14;
const STAR_ARM: f64 = 3.4;
const STAR_K: f64 = 0.45;
const SPARKLE_D: [f64; 2] = [10.0, 7.0];
const SPARKLE_SQUASH: f64 = 0.8;
const SPARKLE_LIFE: f64 = 0.4;
const SPARKLE_RISE: f64 = 6.0;
const SPARKLE_ARM: f64 = 2.4;
const SPARKLE_K: f64 = 0.4;
const SHADOW_RX: f64 = 8.0;
const LIFT: [f64; 2] = [2.0, 4.0];
const LIFT_NARROWS: f64 = 1.5;
const REFRACT_SPAN: f64 = 9.0;
const REFRACT_GLOW: f64 = 6.0;
const REFRACT_K: f64 = 0.3;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Gem spin",
        desc: "A brilliant-cut ruby turning on its axis: real facets catch the light in turn, flashes roll over the crown, refracted light slides across the floor, sparkles wink round it.",
        tags: &["pickup", "gem", "jewel", "treasure", "ruby", "loop"],
        geometry,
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
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// the gem hovers between `hover - bob` and `hover + bob` up; round it go its box, halo and heart glow, the facet star
// and the sparkles (up to `SPARKLE_D` out, squashed, rising `SPARKLE_RISE` a second for their life), and on the floor
// the shadow (widest when it bobs up: `lift` below 0) and the refracted lights
fn geometry(o: &Opts) -> Geometry {
    let (hover, bob) = (o.num("hover"), o.num("bob"));
    let mut e = gem_reach(&GEM)
        .union(reach(0.0, -1.0, HALO[0] + glow_radius(HALO[1], o.num("halo"))))
        .union(reach(0.0, 0.0, glow_radius(HEART_GLOW, HEART_K)))
        .union(sweep(glint_reach(STAR_ARM, STAR_K), [-3.0, -3.0], [-3.0, -3.0]));
    if o.num("sparkles") > 0.0 {
        let d = SPARKLE_D[0] + SPARKLE_D[1];
        e = e.union(sweep(glint_reach(SPARKLE_ARM, SPARKLE_K), [-d, d], [-d * SPARKLE_SQUASH - SPARKLE_RISE * SPARKLE_LIFE, d * SPARKLE_SQUASH]));
    }
    let mut e = sweep(e, [0.0, 0.0], [-(hover + bob), -(hover - bob)]);
    let rx = SHADOW_RX + LIFT_NARROWS * ((bob - LIFT[0]) / LIFT[1]).max(0.0);
    e = e.union(blob_shadow_reach([0.0, 0.0], rx, 0.0));
    let lights = sweep(reach(0.0, 0.0, glow_radius(REFRACT_GLOW, REFRACT_K)), [-REFRACT_SPAN - 0.5, REFRACT_SPAN + 0.5], [0.0, 0.0]);
    e.union(lights).slack().geometry()
}

static GEM: LazyLock<Gem> =
    LazyLock::new(|| brilliant(&BrilliantOpts { r: 7.5, crown: 3.2, table: 0.5, pavilion: 9.5, girdle: 0.9, ..BrilliantOpts::default() }));

// where the gem is: hovering, one slow bob a loop, turning four facets a loop
fn pose(t: f64, tt: f64, o: &Opts) -> (f64, f64) {
    (-o.num("hover") - o.num("bob") * js::sin((t / tt) * TAU), (t / tt) * PI)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let (y, spin) = pose(t, D, o);
    let lift = (-y - o.num("hover") + LIFT[0]) / LIFT[1];
    blob_shadow(p, 0.0, SHADOW_RX - lift * LIFT_NARROWS, 0.75 - lift * 0.2, 0.0);
    // light refracted through the stone, sliding over the floor as it turns
    let nr = o.num("refract") as usize;
    for k in 0..nr {
        let a = spin * 4.0 + (k as f64 * TAU) / nr as f64;
        let x = js::sin(a) * REFRACT_SPAN;
        let k2 = 0.5 + 0.5 * js::cos(a);
        if k2 < 0.15 {
            continue;
        }
        p.dot(x, 0.0, if k2 > 0.7 { c[6] } else { c[5] }, k2 * 1.2);
        p.dot(x + 1.0, 0.0, c[4], k2 * 0.8);
        p.dot(x - 1.0, 0.0, c[4], k2 * 0.6);
        p.glow(x + 0.5, 0.0, REFRACT_GLOW, c[5], REFRACT_K * k2);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let (y, spin) = pose(t, D, o);
    // its light: a wide soft halo and a hot heart
    p.glow_ring(0.0, y - 1.0, HALO[0], HALO[1], c[4], o.num("halo"));
    p.glow(0.0, y, HEART_GLOW, c[3], HEART_K);
    let mut l = Offscreen::new(32, 32);
    draw_gem(&mut l, p, &GEM, 0.0, y, spin, &c, &GemOpts { tilt: o.num("tilt"), ..GemOpts::default() });
    // a star flares where a facet swings square to the light, twice a loop
    let f = ((spin * 4.0) / TAU) % 1.0;
    let fk = js::max(0.0, 1.0 - (f - 0.5).abs() / 0.08);
    if fk > 0.0 {
        glint(p, -3.0, y - 3.0, STAR_ARM * ease::out_quad(fk), c[6], STAR_K * fk, scale(c[6], 0.8));
    }
    // sparkles wink on and off round it, one after another
    let ns = o.num("sparkles") as usize;
    for i in 0..ns {
        let fi = i as f64;
        let life = SPARKLE_LIFE;
        let age = (((t - (fi / ns as f64) * D - rand!(i, seed, 3) * 0.1) % D) + D) % D;
        if age > life {
            continue;
        }
        let a = rand!(i, seed, 1) * TAU + fi * 2.4;
        let d = SPARKLE_D[0] + rand!(i, seed, 2) * SPARKLE_D[1];
        let k = js::sin((age / life) * PI);
        let col = if i % 3 != 0 { c[6] } else { WHITE };
        glint(p, js::cos(a) * d, y + js::sin(a) * d * SPARKLE_SQUASH - age * SPARKLE_RISE, js::round(SPARKLE_ARM * k * (0.6 + 0.4 * rand!(i, 9))), col, SPARKLE_K * k, scale(col, 0.8));
    }
}
