use super::lib_::{actor_box, shape_of, sparkle_reach, Shape};
use pixelfx::core::bounds::halo_reach;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Blessing",
        desc: "A soft cone of light rests on the character from above; sparkles drift down through it, twinkling, and wink out where they land on the head and shoulders.",
        tags: &["holy", "blessing", "buff", "light", "sparkle", "character", "loop"],
        canvas: reach!(extent),
        duration: 3.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: GOLD
        options: r##"{ "palette": ["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"], "width": 20, "brightness": 1, "sparkles": 20, "sparkle_size": 1, "fall_speed": 1, "motes": 16, "cone_glow": 1, "sparkles_glow": 1, "seed": 7 }"##,
        controls: &[
            Control { key: "width", label: "Cone width", group: "Cone", help: "Width of the cone of light where it meets the floor.", kind: ControlKind::Num { min: 8.0, max: 32.0, step: 1.0 } },
            Control { key: "brightness", label: "Cone brightness", group: "Cone", help: "How strongly the cone shines.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control::glow("cone_glow", "Cone"),
            Control { key: "sparkles", label: "Sparkles", group: "Sparkles", help: "Sparkles drifting down through the light.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "sparkle_size", label: "Sparkle size", group: "Sparkles", help: "How big the sparkles are.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "fall_speed", label: "Fall speed", group: "Sparkles", help: "How fast the sparkles fall.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "motes", label: "Motes", group: "Sparkles", help: "Fine motes hanging in the light.", kind: ControlKind::Count { min: 0, max: 40 } },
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
    let open = pose! { turn: 1.15, fx: -13, fy: -31, bx: 14, by: -31, hy: -1, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, open.clone()),
            key(0.75, pose! { ..open, fy: -33, by: -33 }),
            key(1.5, pose! { ..open, crouch: -1, fy: -35, by: -35 }),
            key(2.25, pose! { ..open, fy: -33, by: -33 }),
            key(3.0, open),
        ]),
        ..Act::DEFAULT
    }
}

const TOP: f64 = -108.0;
const T: f64 = 3.0;
fn half_w(y: f64, w: f64) -> f64 {
    lerp(5.0, w, (y - TOP) / -TOP)
}
// the cone is drawn `CONE_X` to each side; the pool on the floor is `POOL_X` wide and `POOL_ROWS` + 1 deep; the
// pixels that can sit within one block of the halo's cells: the bright cone, the pool and the head's lit row, a
// sparkle or a mote
const CONE_X: f64 = 24.0;
const POOL_X: f64 = 24.0;
const POOL_ROWS: i32 = 3;
const CONE_PX: f64 = 150.0;
const POOL_PX: f64 = 60.0;
const HEAD_PX: f64 = 20.0;
const SPARKLE_PX: f64 = 12.0;
const MOTE_PX: f64 = 3.0;
// only where the cone is this bright does it throw light
const CONE_LIT: f64 = 0.4;
// sparkles fall from `FALL_TOP` below the cone's tip at `FALL_V`, swaying `FALL_SWAY`, `FALL_SIZE` big, at `FALL_Q` of
// the cone's half-width; the loop in `landings` steps `LAND_STEP` and stops once below `LAND_Y`; they wink out as
// a sparkle of `LAND_ARM`
const FALL_TOP: f64 = TOP + 6.0;
const FALL_V: [f64; 2] = [22.0, 34.0];
const FALL_SWAY: [f64; 2] = [1.0, 3.0];
const FALL_SIZE: [f64; 2] = [0.8, 2.4];
const FALL_Q: f64 = 0.9;
const LAND_STEP: f64 = 0.02;
const LAND_Y: f64 = -1.0;
const LAND_ARM: (f64, f64) = (3.0, 1.0);
// motes hang `MOTE_TOP` under the tip, spread over `MOTE_SPAN` and drift `MOTE_DROP` down, `MOTE_SWAY` across
const MOTE_TOP: f64 = TOP + 10.0;
const MOTE_SPAN: f64 = 90.0;
const MOTE_DROP: [f64; 2] = [6.0, 14.0];
const MOTE_LIFE: [f64; 2] = [1.2, 2.4];
const MOTE_SWAY: f64 = 1.5;
// the rays in the cone, each shimmering a whole number of times a loop so it closes
const RAYS: [[f64; 4]; 4] = [[-0.62, 0.16, 1.0, 0.3], [-0.2, 0.2, 2.0, 1.7], [0.22, 0.14, 1.0, 4.1], [0.6, 0.18, 2.0, 2.6]];

// the cone, the pool, the sparkles falling through it (down to where they land) and the motes, the head and the
// character's outline, and what throws light of them; the cone's width, the sparkle size and fall speed move them
fn extent(o: &Opts) -> Extent {
    let (w, speed, big) = (o.num("width"), o.num("fall_speed"), o.num("sparkle_size"));
    let (cg, sg) = (o.num("cone_glow"), o.num("sparkles_glow"));
    let lit = |src: Extent, px: f64, k: f64| src.union(halo_reach(src, px, k));
    let mut e = lit(Extent::new(CONE_X, -TOP, CONE_X, 1.0), CONE_PX, cg).union(lit(Extent::new(POOL_X, 0.0, POOL_X + 1.0, POOL_ROWS as f64 + 1.0), POOL_PX, cg));
    let spark = sparkle_reach(0.0, 0.0, js::max(FALL_SIZE[1] * big, LAND_ARM.0 + LAND_ARM.1)).r - 0.5;
    let y_end = LAND_Y + LAND_STEP * FALL_V[1] * speed;
    let x = FALL_Q * half_w(y_end, w) + FALL_SWAY[1] + spark + 0.5;
    e = e.union(lit(Extent::new(x, -FALL_TOP + spark + 0.5, x, y_end + spark + 0.5), SPARKLE_PX, sg));
    let (m_end, m_x) = (MOTE_TOP + MOTE_SPAN + MOTE_DROP[1], half_w(MOTE_TOP + MOTE_SPAN + MOTE_DROP[1], w) + MOTE_SWAY + 0.5);
    e = e.union(lit(Extent::new(m_x, -MOTE_TOP + 0.5, m_x, m_end + 0.5), MOTE_PX, sg));
    if let Some(a) = o.actor() {
        e = e.union(actor_box(a)).union(lit(actor_box(a), HEAD_PX, cg));
    }
    e
}
fn ray(q: f64, t: f64) -> f64 {
    let mut i = 0.3 * js::max(0.0, 1.0 - q * q);
    for [o, w, k, ph] in RAYS {
        i += js::exp(-js::pow((q - o) / w, 2.0)) * (0.55 + 0.45 * js::sin((t / T) * TAU * k + ph)) * 0.6;
    }
    i * smooth(1.25, 0.75, q.abs())
}

struct Landing {
    q: f64,
    v: f64,
    sway: f64,
    ph: f64,
    size: f64,
    land: f64,
}
// where each falling sparkle meets the character or the floor (JS caches it per seed and character)
fn landings(seed: f64, s: &Shape, o: &Opts) -> Vec<Landing> {
    let (w, speed, big) = (o.num("width"), o.num("fall_speed"), o.num("sparkle_size"));
    (0..o.num("sparkles") as usize)
        .map(|i| {
            let r = rng!(seed, i);
            let q = r.range(-FALL_Q, FALL_Q);
            let v = r.range(FALL_V[0], FALL_V[1]) * speed;
            let sway = r.range(FALL_SWAY[0], FALL_SWAY[1]);
            let ph = r.range(0.0, TAU);
            let size = r.range(FALL_SIZE[0], FALL_SIZE[1]) * big;
            let mut land = f64::INFINITY;
            let mut a = 0.0;
            while a < 6.0 {
                let y = FALL_TOP + v * a;
                let x = q * half_w(y, w) + js::sin(a * 2.2 + ph) * sway;
                if y >= LAND_Y || s.at(x, y) {
                    land = a;
                    break;
                }
                a += LAND_STEP;
            }
            Landing { q, v, sway, ph, size, land }
        })
        .collect()
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let (w, bright, cg) = (o.num("width"), o.num("brightness"), o.num("cone_glow"));
    p.on(Layer::Base);
    // the cone: soft light with a faint gold haze in it
    p.glowing(cg, |p| {
        p.each(-CONE_X, TOP, CONE_X, 0.5, |p, x, y, sx, sy| {
            let i = ray(x / half_w(y, w), t) * (0.6 + 0.4 * smooth(TOP, 0.0, y));
            if i < 0.02 {
                return;
            }
            p.glowing(if i > CONE_LIT { 1.0 } else { 0.0 }, |p| {
                p.blend_px(sx, sy, c[6], i * 0.13 * bright);
                p.add(sx, sy, c[4], i * 0.22 * bright);
            });
        });
    });
    // two of the rays show as fine lines, light running slowly down them
    p.glowing(cg, |p| {
        for [o2, _, k, ph] in [RAYS[1], RAYS[2]] {
            let mut y = TOP;
            while y < -1.0 {
                let pulse = 0.5 + 0.5 * js::sin(y * 0.11 - (t / T) * TAU * 3.0 + ph);
                p.dot(
                    o2 * half_w(y, w),
                    y,
                    if pulse > 0.85 { WHITE } else { c[6] },
                    (0.1 + 0.45 * pulse) * (0.5 + 0.5 * js::sin((t / T) * TAU * k + ph)) * smooth(TOP, TOP + 20.0, y),
                );
                y += 1.0;
            }
        }
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let cone = o.num("width");
    let a = o.actor();
    let s = a.map(shape_of);
    p.on(Layer::Base);
    // light catching the top of the head and the shoulders
    if let Some(a) = a {
        let m = &*a.mask;
        let px = a.pixels.as_deref().unwrap_or(&[]);
        p.glowing(o.num("cone_glow"), |p| {
            for i in 0..m.w {
                for j in 0..m.h {
                    let col = px[j * m.w + i];
                    if col == 0 || luma(col) < 0.15 {
                        continue;
                    }
                    p.px(a.x + i as f64, a.y + j as f64, mix(col, c[6], 0.35));
                    break;
                }
            }
        });
    }
    // the floor catches it: a lit line and a pool fading out into the stone
    p.on(Layer::Back);
    p.glowing(o.num("cone_glow"), |p| {
    for y in 0..=POOL_ROWS {
        let y = y as f64;
        let mut x = -POOL_X;
        while x <= POOL_X {
            let u = js::hypot(x / POOL_X, y / (POOL_ROWS as f64 + 1.0));
            if u < 1.0 {
                let col = if u < 0.3 {
                    if y != 0.0 {
                        c[5]
                    } else {
                        WHITE
                    }
                } else if u < 0.6 {
                    c[5]
                } else if u < 0.85 {
                    c[4]
                } else {
                    c[3]
                };
                p.dot(x, y, col, if y == 0.0 { (1.0 - u).sqrt() } else { (1.0 - u) * 0.7 });
            }
            x += 1.0;
        }
    }
    });
    let (seed, sg) = (o.num("seed"), o.num("sparkles_glow"));
    // sparkles drift down, twinkling, winking out where they land
    p.on(Layer::Base);
    if let Some(s) = &s {
        let l = landings(seed, s, o);
        p.glowing(sg, |p| cycle(t, T, l.len(), seed, |_: &Rng| 3.0, |age, _life, _r, i| {
            let s = &l[i];
            let y = FALL_TOP + s.v * age;
            let x = s.q * half_w(y, cone) + js::sin(age * 2.2 + s.ph) * s.sway;
            let fade = js::min(1.0, age / 0.3);
            if age > s.land {
                let w = (age - s.land) / 0.14;
                if w < 1.0 {
                    let ly = FALL_TOP + s.v * s.land;
                    let lx = s.q * half_w(ly, cone) + js::sin(s.land * 2.2 + s.ph) * s.sway;
                    sparkle(p, lx, ly, LAND_ARM.0 * (1.0 - w) + LAND_ARM.1, WHITE, c[6], 0.0);
                }
                return;
            }
            let tw = 0.6 + 0.4 * js::sin(age * (7.0 + (i % 4) as f64) + s.ph);
            if s.size > 1.2 {
                p.glowing(fade, |p| sparkle(p, x, y, s.size * tw * fade, if tw > 0.85 { WHITE } else { c[6] }, c[5], 0.0));
            } else {
                p.dot(x, y, if tw > 0.8 { WHITE } else { c[6] }, fade);
            }
        }));
    }
    // fine motes hanging in the light
    p.on(Layer::Front);
    p.glowing(sg, |p| cycle(t, T, o.num("motes") as usize, seed + 9.0, |g: &Rng| g.range(MOTE_LIFE[0], MOTE_LIFE[1]), |age, life, r, _| {
        let u = age / life;
        let y = MOTE_TOP + r.range(0.0, MOTE_SPAN) + u * r.range(MOTE_DROP[0], MOTE_DROP[1]);
        let q = r.range(-1.0, 1.0);
        let x = q * half_w(y, cone) + js::sin(age * 1.7 + q * 5.0) * MOTE_SWAY;
        let k = js::sin(u * PI) * ray(q, t);
        if k > 0.12 {
            p.dot(x, y, if k > 0.45 { WHITE } else { c[6] }, js::min(1.0, k * 2.2));
        }
    }));
}
