use super::lib_::{actor_box, oval, shape_of, sparkle_reach};
use pixelfx::core::bounds::{ellipse_reach, glow_reach, halo_reach, reach};
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Divine shield",
        desc: "A bubble of gold light round the character: a bright rim and a thin gold film, meridians turning like a slow globe, a sheen sweeping across and sparkles winking on it.",
        tags: &["holy", "shield", "bubble", "barrier", "buff", "character", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: GOLD
        options: r##"{ "palette": ["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"], "radius": 29, "meridians": 4, "film": 1, "bubble_glow": 1, "sparkles": 9, "motes": 12, "sparkles_glow": 1, "seed": 8 }"##,
        controls: &[
            Control { key: "radius", label: "Bubble radius", group: "Bubble", help: "Size of the bubble round the character.", kind: ControlKind::Num { min: 24.0, max: 38.0, step: 1.0 } },
            Control { key: "meridians", label: "Meridians", group: "Bubble", help: "Lines of longitude turning on the bubble, twice this many in all.", kind: ControlKind::Count { min: 2, max: 8 } },
            Control { key: "film", label: "Film", group: "Bubble", help: "How opaque the thin gold film is.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control::glow("bubble_glow", "Bubble"),
            Control { key: "sparkles", label: "Sparkles", group: "Sparkles", help: "Sparkles winking on the skin of the bubble.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "motes", label: "Motes", group: "Sparkles", help: "Motes rising inside the bubble.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("sparkles_glow", "Sparkles"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let brace = pose! { turn: 0.7, crouch: 3, lean: 1, fx: 5, fy: -33, bx: 10, by: -20, ffx: 4, fbx: -2 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, brace.clone()),
            key(0.6, pose! { ..brace, crouch: 4 }),
            key(1.2, pose! { ..brace, fy: -35, crouch: 3 }),
            key(1.8, pose! { ..brace, crouch: 4 }),
            key(2.4, brace),
        ]),
        ..Act::DEFAULT
    }
}

const D: f64 = 2.4;
const CY: f64 = -22.0;
const TILT: f64 = 0.34;
const FLOOR_SY: f64 = 0.26;
// the light the bubble throws round itself, its radius times `BACK_GLOW`, and on the character, `BODY_LIGHT`; the north
// pole's sparkle (arm `POLE_ARM.0 + round(POLE_ARM.1 + POLE_ARM.2 sin)`), the skin's (`SKIN_LAT`, arm `SKIN_ARM.0 +
// SKIN_ARM.1 k`); the pixels that can sit within one block of the halo's cells: the rim, the lattice, the seal, a sparkle or a mote
const BACK_GLOW: f64 = 1.1;
const BODY_LIGHT: f64 = 0.3;
const RIM_PX: f64 = 200.0;
const SEAL_PX: f64 = 60.0;
const SPARKLE_PX: f64 = 12.0;
const MOTE_PX: f64 = 3.0;
const POLE_ARM: [f64; 3] = [2.0, 1.5, 1.5];
const SKIN_LAT: [f64; 2] = [-1.2, 1.3];
const SKIN_ARM: [f64; 2] = [1.0, 2.5];

// the bubble and the light round it, the sparkles on its skin and at its pole, the seal on the floor, and the outline of
// the character it lights; the radius moves them
fn extent(o: &Opts) -> Extent {
    let r = o.num("radius");
    let rf = (r * r - CY * CY).sqrt();
    let skin = sparkle_reach(0.0, 0.0, SKIN_ARM[0] + SKIN_ARM[1]).r - 0.5;
    let (bg, sg) = (o.num("bubble_glow"), o.num("sparkles_glow"));
    let lit = |src: Extent, px: f64, k: f64| src.union(halo_reach(src, px, k));
    let rim = reach(0.0, CY, r + 1.0);
    // the sparkles on the skin stand out of it by their arms
    let mut e = lit(rim, RIM_PX, bg).union(glow_reach(0.0, CY, r * BACK_GLOW, 0.14 * bg)).union(lit(reach(0.0, CY, r + skin), SPARKLE_PX, sg));
    e = e.union(lit(sparkle_reach(0.0, CY - r * js::cos(TILT), POLE_ARM[0] + POLE_ARM[1] + POLE_ARM[1]), SPARKLE_PX, bg));
    e = e.union(lit(ellipse_reach(0.0, 0.0, rf, rf * FLOOR_SY), SEAL_PX, bg));
    e = e.union(lit(reach(0.0, CY, r), MOTE_PX, sg));
    if let Some(a) = o.actor() {
        e = e.union(actor_box(a));
    }
    e
}

// a point of the sphere (lat, lon) seen from a little above: screen x, y and depth z (> 0 faces us)
fn on_sphere(r: f64, lat: f64, lon: f64) -> [f64; 3] {
    let x = r * js::cos(lat) * js::sin(lon);
    let y = r * js::sin(lat);
    let z = r * js::cos(lat) * js::cos(lon);
    [x, CY - (y * js::cos(TILT) - z * js::sin(TILT)), y * js::sin(TILT) + z * js::cos(TILT)]
}

// the sheen: a diagonal band crossing the bubble once a loop, then a rest
fn sheen(t: f64, tt: f64) -> f64 {
    -1.7 + 3.4 * clamp01(((t / tt) % 1.0) / 0.55)
}

fn lattice(p: &mut Painter, t: f64, o: &Opts, back: bool) {
    let c = fit(&o.ramp("palette"), 8);
    let r = o.num("radius");
    let n = o.num("meridians");
    let phi = (t / D) * (PI / n);
    let sw = sheen(t, D);
    // a JS Map: insertion order, set on an existing key keeps its place
    let mut index: HashMap<i64, usize> = HashMap::new();
    let mut seen: Vec<[f64; 4]> = Vec::new();
    let mut dot = |[x, y, z]: [f64; 3]| {
        if (z < 0.0) != back {
            return;
        }
        let key = (x.floor() * 1000.0 + y.floor()) as i64;
        let f = z.abs() / r;
        let q = (x - (y - CY)) / (r * 1.414);
        let hot = if (q - sw).abs() < 0.12 { 1.0 } else { 0.0 };
        match index.get(&key) {
            Some(&i) => {
                let v = seen[i];
                if f < v[2] {
                    seen[i] = [x, y, f, if hot != 0.0 { hot } else { v[3] }];
                }
            }
            None => {
                index.insert(key, seen.len());
                seen.push([x, y, f, hot]);
            }
        }
    };
    // meridians, turning
    for k in 0..(2.0 * n) as usize {
        let lon = phi + (k as f64 * PI) / n;
        let mut lat = -PI / 2.0;
        while lat <= PI / 2.0 {
            dot(on_sphere(r, lat, lon));
            lat += 0.7 / r;
        }
    }
    // the equator
    let mut lon = 0.0;
    while lon < TAU {
        dot(on_sphere(r, 0.0, lon));
        lon += 0.7 / r;
    }
    for [x, y, f, hot] in seen {
        if back {
            p.blend(x, y, c[4], 0.32);
        } else if hot != 0.0 {
            p.px(x, y, WHITE);
        } else if f < 0.4 {
            p.px(x, y, c[6]);
        } else {
            p.blend(x, y, if f < 0.7 { c[6] } else { c[5] }, if f < 0.7 { 0.8 } else { 0.55 });
        }
    }
}

fn film(p: &mut Painter, t: f64, o: &Opts, back: bool) {
    let c = fit(&o.ramp("palette"), 8);
    let r = o.num("radius");
    let film = o.num("film");
    let sw = sheen(t, D);
    p.each(-r - 1.0, CY - r - 1.0, r + 1.0, CY + r + 1.0, |p, x, y, sx, sy| {
        let d = js::hypot(x, y - CY) / r;
        if d >= 1.0 {
            return;
        }
        let q = (x - (y - CY)) / (r * 1.414);
        let hot = js::max(0.0, 1.0 - (q - sw).abs() / 0.22);
        let a = ((if back { 0.07 } else { 0.03 }) + 0.26 * js::pow(d, 6.0) + 0.2 * hot * (if back { 0.3 } else { 1.0 })) * film;
        p.blend_px(sx, sy, if hot > 0.5 && !back { c[6] } else { c[5] }, a);
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let r = o.num("radius");
    let rf = (r * r - CY * CY).sqrt();
    p.glowing(0.0, |p| film(p, t, o, true));
    p.glowing(0.0, |p| lattice(p, t, o, true));
    // where it meets the floor: the far half of a bright seal
    p.glowing(o.num("bubble_glow"), |p| oval(p, 0.0, 0.0, rf, rf * FLOOR_SY, c[5], 0.8, Some(&|g: f64| js::sin(g) < 0.0)));
    // the bubble's own light round it has no pixel of its own to come from
    p.glow(0.0, CY, r * BACK_GLOW, c[4], 0.14 * o.num("bubble_glow"));
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let r = o.num("radius");
    let mer = o.num("meridians");
    let seed = o.num("seed");
    let rf = (r * r - CY * CY).sqrt();
    // the bubble lights the character from all round
    if let Some(a) = o.actor() {
        for [x, y] in shape_of(a).out {
            p.light(x, y, c[5], BODY_LIGHT * o.num("bubble_glow"));
        }
    }
    let (bg, sg) = (o.num("bubble_glow"), o.num("sparkles_glow"));
    p.glowing(0.0, |p| film(p, t, o, false));
    p.glowing(bg, |p| lattice(p, t, o, false));
    // the rim
    let sw = sheen(t, D);
    let n = (r * TAU * 1.4).ceil();
    let mut j = 0.0;
    while j < n {
        let g = (j / n) * TAU;
        let x = js::cos(g) * r;
        let y = CY + js::sin(g) * r;
        let q = (x - (y - CY)) / (r * 1.414);
        let lit = js::cos(g + 2.36);
        let hot = (q - sw).abs() < 0.15;
        p.glowing(bg, |p| {
            p.dot(x, y, if hot || lit > 0.75 { WHITE } else if lit > -0.2 { c[6] } else { c[5] }, 1.0);
            p.dot(js::cos(g) * (r - 1.0), CY + js::sin(g) * (r - 1.0), c[4], 0.35 + 0.3 * lit);
        });
        j += 1.0;
    }
    // where the meridians cross the equator the lattice catches the light
    let phi = (t / D) * (PI / mer);
    for k in 0..(2.0 * mer) as usize {
        let [x, y, z] = on_sphere(r, 0.0, phi + (k as f64 * PI) / mer);
        if z < r * 0.15 {
            continue;
        }
        p.glowing(bg, |p| {
            p.px(x, y, WHITE);
            if z > r * 0.45 {
                for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                    p.blend(x + dx, y + dy, c[6], 0.7);
                }
            }
        });
    }
    let [px0, py0, _] = on_sphere(r, PI / 2.0, 0.0);
    p.glowing(bg, |p| sparkle(p, px0, py0, POLE_ARM[0] + js::round(POLE_ARM[1] + POLE_ARM[2] * js::sin((t / D) * TAU * 2.0)), WHITE, c[6], 0.0));
    // two glints chase each other round the rim
    for off in [0.0, PI] {
        let g = (t / D) * TAU + off + 0.8;
        p.glowing(bg, |p| sparkle(p, js::cos(g) * r, CY + js::sin(g) * r, 2.0, WHITE, c[6], 0.0));
    }
    // a bubble's shine
    let mut g = 3.55;
    while g < 4.2 {
        p.px(js::cos(g) * r * 0.74, CY + js::sin(g) * r * 0.74, if g > 3.7 && g < 4.05 { WHITE } else { c[6] });
        g += 0.04;
    }
    p.px(js::cos(3.4) * r * 0.62, CY + js::sin(3.4) * r * 0.62, WHITE);
    let mut g = 0.45;
    while g < 0.8 {
        p.dot(js::cos(g) * r * 0.8, CY + js::sin(g) * r * 0.8, c[5], 0.6);
        g += 0.05;
    }
    // the near half of the floor seal and a pool of light
    p.on(Layer::Back);
    p.glowing(bg, |p| oval(p, 0.0, 0.0, rf, rf * FLOOR_SY, |g: f64| if js::sin(g) > 0.6 { WHITE } else { c[6] }, 1.0, Some(&|g: f64| js::sin(g) >= 0.0)));
    // sparkles winking on its skin as it turns, motes rising inside
    p.on(Layer::Base);
    cycle(t, D, o.num("sparkles") as usize, seed, |g: &Rng| g.range(0.35, 0.6), |age, life, rr, _| {
        let lat = rr.range(SKIN_LAT[0], SKIN_LAT[1]);
        let lon = rr.range(0.0, TAU) + phi;
        let [x, y, z] = on_sphere(r, lat, lon);
        let k = js::sin((age / life) * PI);
        if z < 0.0 {
            return;
        }
        let arm = SKIN_ARM[0] + SKIN_ARM[1] * k * rr.range(0.6, 1.0);
        p.glowing(sg * k, |p| sparkle(p, x, y, arm, WHITE, c[6], 0.0));
    });
    cycle(t, D, o.num("motes") as usize, seed + 1.0, |g: &Rng| g.range(1.2, 2.2), |age, life, rr, _| {
        let x0 = rr.range(-0.7, 0.7) * r;
        let u = age / life;
        let x = x0 + js::sin(u * 6.0 + rr.range(0.0, 6.0)) * 2.0;
        let y = CY + r * 0.75 - u * r * 1.4;
        if js::hypot(x, y - CY) > r - 2.0 {
            return;
        }
        p.glowing(sg, |p| p.dot(x, y, if u < 0.5 { c[6] } else { c[5] }, js::sin(u * PI)));
    });
}
