use super::lib_::{actor_box, sparkle_reach};
use pixelfx::core::bounds::{ellipse_reach, halo_reach};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Halo",
        desc: "A ring of gold light floats over the head with a glint running round it; fine dust sifts down from it and the head catches its light.",
        tags: &["holy", "halo", "saint", "buff", "glow", "character", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: GOLD
        options: r##"{ "palette": ["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"], "radius": 9.5, "tilt": 2.6, "ring_glow": 1, "glint_laps": 1, "stars": 6, "dust": 16, "dust_glow": 1, "seed": 5 }"##,
        controls: &[
            Control { key: "radius", label: "Halo radius", group: "Ring", help: "Half-width of the ring over the head.", kind: ControlKind::Num { min: 5.0, max: 16.0, step: 0.5 } },
            Control { key: "tilt", label: "Ring tilt", group: "Ring", help: "How much of the ring's far side shows (flat to open).", kind: ControlKind::Num { min: 0.5, max: 5.0, step: 0.1 } },
            Control { key: "glint_laps", label: "Glint laps", group: "Ring", help: "Laps the glint runs round the ring each loop.", kind: ControlKind::Count { min: 1, max: 3 } },
            Control::glow("ring_glow", "Ring"),
            Control { key: "stars", label: "Stars", group: "Dust", help: "Little stars winking about the ring.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "dust", label: "Dust", group: "Dust", help: "Fine dust sifting down off the ring.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("dust_glow", "Dust"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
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
// the ring bobs up `BOB` at the top of each beat; `RING_N` dots round it; the glints and stars about it; the pixels
// that can sit within one block of the halo's cells: the ring and the hair under it, a star or a grain of dust
const BOB: f64 = 1.0;
const RING_N: f64 = 92.0;
const RING_PX: f64 = 120.0;
const HAIR_PX: f64 = 24.0;
const STAR_PX: f64 = 12.0;
const DUST_PX: f64 = 8.0;
const GLINT_ARM: (f64, f64) = (1.5, 2.5);
const STAR_D: [f64; 2] = [1.1, 1.5];
const STAR_LIFT: [f64; 2] = [1.0, 4.0];
const STAR_ARM: (f64, f64) = (1.0, 2.0);
// dust sifts down `DUST_FALL` off the ring, swaying `DUST_SWAY`
const DUST_X: [f64; 2] = [0.8, 1.0];
const DUST_FALL: [f64; 2] = [7.0, 14.0];
const DUST_SWAY: f64 = 1.2;

// the ring (two cells thick on its near side), the glint and stars about it, the dust under it and the character's
// head it lights, and what throws light of them; the radius and tilt move them
fn extent(o: &Opts) -> Extent {
    let (rx, ry) = (o.num("radius"), o.num("tilt"));
    let (rg, dg) = (o.num("ring_glow"), o.num("dust_glow"));
    let lit = |src: Extent, px: f64, k: f64| src.union(halo_reach(src, px, k));
    let ring = ellipse_reach(0.0, HY - BOB, rx, ry).union(ellipse_reach(0.0, HY + 1.0, rx, ry));
    let mut e = lit(ring, RING_PX, rg);
    e = e.union(lit(ellipse_reach(0.0, HY - BOB, rx, ry + 0.5).grow(sparkle_reach(0.0, 0.0, GLINT_ARM.0 + GLINT_ARM.1).r - 0.5), STAR_PX, rg));
    let star = sparkle_reach(0.0, 0.0, STAR_ARM.0 + STAR_ARM.1).r - 0.5;
    e = e.union(lit(ellipse_reach(0.0, HY - BOB - STAR_LIFT[1], rx * STAR_D[1], ry * STAR_D[1]).grow(star), STAR_PX, dg));
    e = e.union(lit(ellipse_reach(0.0, HY - STAR_LIFT[0], rx * STAR_D[1], ry * STAR_D[1]).grow(star), STAR_PX, dg));
    e = e.union(lit(ellipse_reach(0.0, HY + 1.0 + DUST_FALL[1], rx * DUST_X[1] + DUST_SWAY, ry), DUST_PX, dg));
    if let Some(a) = o.actor() {
        e = e.union(actor_box(a)).union(lit(actor_box(a), HAIR_PX, rg));
    }
    e
}

// how far apart two angles are (0..π)
fn apart(a: f64, b: f64) -> f64 {
    ((((a - b + PI) % TAU) + TAU) % TAU - PI).abs()
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = (t / D) * TAU;
    let seed = o.num("seed");
    let (rx, ry) = (o.num("radius"), o.num("tilt"));
    let (rg, dg) = (o.num("ring_glow"), o.num("dust_glow"));
    let y0 = HY + if js::sin(ph) > 0.55 { -BOB } else { 0.0 };
    let gl = PI / 2.0 + ph * o.num("glint_laps");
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
                p.glowing(rg, |p| {
                    p.px(x, y, mix(col, c[6], 0.45));
                    let c2 = px.get((j + 1) * m.w + i).copied().unwrap_or(0);
                    if c2 != 0 && luma(c2) >= 0.15 {
                        p.px(x, y + 1.0, mix(c2, c[5], 0.18));
                    }
                });
                break;
            }
        }
    }
    // the ring
    let n = RING_N;
    let mut j = 0.0;
    while j < n {
        let g = (j / n) * TAU;
        let x = js::cos(g) * rx;
        let y = y0 + js::sin(g) * ry;
        let near = js::sin(g) >= 0.0;
        let shimmer = js::sin(g * 3.0 - ph * 2.0) > 0.7;
        let hot = apart(g, gl) < 0.3;
        if near {
            p.on(Layer::Base);
            p.glowing(rg, |p| {
                p.px(x, y, if hot || shimmer { WHITE } else { c[6] });
                p.px(x, y + 1.0, if hot { c[6] } else { c[4] });
            });
        } else {
            p.on(Layer::Back);
            p.glowing(rg, |p| p.dot(x, y, if hot { WHITE } else if shimmer { c[6] } else { c[5] }, 0.9));
        }
        j += 1.0;
    }
    p.on(Layer::Base);
    let gx = js::cos(gl) * rx;
    let gy = y0 + js::sin(gl) * ry;
    if js::sin(gl) > -0.2 {
        p.glowing(rg, |p| sparkle(p, gx, gy + 0.5, GLINT_ARM.0 + GLINT_ARM.1 * js::max(0.0, js::sin(gl)), WHITE, c[6], 0.0));
    }
    // little stars wink on and off about the ring
    cycle(t, D, o.num("stars") as usize, seed + 3.0, |g: &Rng| g.range(0.3, 0.5), |age, life, r, _| {
        let g = r.range(0.0, TAU);
        let d = r.range(STAR_D[0], STAR_D[1]);
        let k = js::sin((age / life) * PI);
        let y = y0 + js::sin(g) * ry * d - r.range(STAR_LIFT[0], STAR_LIFT[1]);
        p.glowing(dg * k, |p| sparkle(p, js::cos(g) * rx * d, y, STAR_ARM.0 + STAR_ARM.1 * k, WHITE, c[6], 0.0));
    });
    // dust sifting down off the ring
    p.on(Layer::Front);
    cycle(t, D, o.num("dust") as usize, seed, |g: &Rng| g.range(0.8, 1.5), |age, life, r, _| {
        let g = r.range(0.0, TAU);
        let u = age / life;
        let x = js::cos(g) * rx * r.range(DUST_X[0], DUST_X[1]) + js::sin(u * 5.0 + g) * DUST_SWAY;
        let y = y0 + js::sin(g) * ry + 1.0 + u * r.range(DUST_FALL[0], DUST_FALL[1]);
        let tw = 0.6 + 0.4 * js::sin(age * 18.0 + g * 7.0);
        let k = js::sin(u * PI) * tw;
        p.glowing(dg, |p| p.dot(x, y, if tw > 0.85 { WHITE } else { c[6] }, js::min(1.0, k * 1.5)));
    });
}
