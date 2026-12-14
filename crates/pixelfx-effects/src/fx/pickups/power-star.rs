// The rays and the white-hearted glints follow Sprite Fusion's open-source sparkle
// (https://www.spritefusion.com/pixel-art-vfx/sparkle), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, blob_shadow_reach, fan, glint, glint_reach, Offscreen};
use pixelfx::core::bounds::{box_reach, halo_reach, reach, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.6;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Power star",
        desc: "A fat bevelled star rocks side to side and swells on each beat, rays of light turning slowly behind it, sparks spinning off its points.",
        tags: &["pickup", "star", "power-up", "invincible", "bonus", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#2a1604", "#5e3208", "#a05c0c", "#e09414", "#ffc626", "#ffe866", "#fff8c4", "#ffffff"],
            "outer": 11.5,
            "inner": 5.2,
            "hover": 25,
            "swell": 0.13,
            "rays": 10,
            "ray_len": 1,
            "sparks": 5,
            "spark_speed": 1,
            "specks": 18,
            "twinkles": 4,
            "star_glow": 1,
            "rays_glow": 1,
            "sparks_glow": 1,
            "seed": 9
        }"##,
        controls: &[
            Control { key: "outer", label: "Star size", group: "Star", help: "Outer radius of the star's points, in pixels.", kind: ControlKind::Num { min: 8.0, max: 14.0, step: 0.5 } },
            Control { key: "inner", label: "Arm thickness", group: "Star", help: "Inner radius between the points: larger is fatter.", kind: ControlKind::Num { min: 3.0, max: 8.0, step: 0.2 } },
            Control { key: "hover", label: "Hover height", group: "Star", help: "How high the star floats, in pixels.", kind: ControlKind::Num { min: 16.0, max: 28.0, step: 1.0 } },
            Control { key: "swell", label: "Beat swell", group: "Star", help: "How much the star swells on each beat.", kind: ControlKind::Num { min: 0.0, max: 0.25, step: 0.01 } },
            Control::glow("star_glow", "Star"),
            Control { key: "rays", label: "Rays", group: "Rays", help: "Rays of light turning behind the star.", kind: ControlKind::Count { min: 4, max: 16 } },
            Control { key: "ray_len", label: "Ray length", group: "Rays", help: "How far the rays reach.", kind: ControlKind::Num { min: 0.5, max: 1.1, step: 0.05 } },
            Control::glow("rays_glow", "Rays"),
            Control { key: "sparks", label: "Beat sparks", group: "Sparks", help: "Sparks spun off on each beat.", kind: ControlKind::Count { min: 1, max: 10 } },
            Control { key: "spark_speed", label: "Spark speed", group: "Sparks", help: "How hard the sparks are thrown.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.1 } },
            Control { key: "specks", label: "Specks", group: "Sparks", help: "Specks of light winking round the star.", kind: ControlKind::Count { min: 0, max: 36 } },
            Control { key: "twinkles", label: "Twinkles", group: "Sparks", help: "Small stars popping one after another.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "palette", label: "Gold colours", group: "Colour", help: "Gold ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const BEATS: [f64; 2] = [0.25, 0.75];
// what reaches: the beat's peak (`swell` below), how far the star bobs, the shadow's half-width and the beat's share
// of it, the rays (long and short length, swell with the beat), the beat sparks (speed base and spread, sideways
// speed, gravity, drag, life, arm), the specks (distance base and spread, squash), the twinkles (the same, arm, life)
// and the glint on the top arm (offset, rocking, arm); and the pixels one block of the halo's cells holds: the star,
// the rays' fine lines, a beat spark, a twinkle
const STAR_PX: f64 = 150.0;
const RAYS_PX: f64 = 30.0;
const SPARK_PX: f64 = 9.0;
const TWINKLE_PX: f64 = 13.0;
const BEAT_MAX: f64 = 1.0;
const BOB: f64 = 1.5;
const SHADOW_RX: [f64; 2] = [9.0, 2.0];
const RAY_LEN: [f64; 2] = [34.0, 22.0];
const RAY_SWELL: f64 = 0.18;
const SPARK_SPEED: [f64; 2] = [70.0, 30.0];
const SPARK_TAN: f64 = 35.0;
const SPARK_G: f64 = 60.0;
const SPARK_DRAG: f64 = 4.0;
const SPARK_LIFE: f64 = 0.45;
const SPARK_ARM: f64 = 2.0;
const SPECK_D: [f64; 2] = [13.0, 20.0];
const SPECK_SQUASH: f64 = 0.85;
const TWINKLE_D: [f64; 2] = [15.0, 12.0];
const TWINKLE_SQUASH: f64 = 0.85;
const TWINKLE_ARM: f64 = 2.5;
const TWINKLE_LIFE: f64 = 0.3;
const TOP_GLINT: [f64; 3] = [-2.0, -6.0, 3.0];
const ROCK: f64 = 0.22;

fn la() -> f64 {
    js::atan2(-0.8, -0.6)
}

// a beat: it swells fast and settles slowly
fn swell(ph: f64) -> f64 {
    let mut s = 0.0;
    for b in BEATS {
        let u = (((ph - b) % 1.0) + 1.0) % 1.0;
        s += js::exp(-u * 14.0) * (if 1.0 - u * 2.5 > 0.0 { 1.0 } else { 0.0 });
    }
    s
}

// the star bobs by `BOB` about `hover`, grows by `swell` on a beat (`BEAT_MAX`) and rocks by `ROCK`; round it go the
// star (its radius, the outline and cell slop), the rays behind it (each in a box of its
// length + 2), the sparks (from each point, out and round by their speed in all directions for their life), the
// specks and twinkles (above the floor, the specks only where they are drawn) and the glint on the top arm; on the
// floor goes the shadow
fn extent(o: &Opts) -> Extent {
    let (hover, ro) = (o.num("hover"), o.num("outer"));
    let sc = 1.0 + o.num("swell") * BEAT_MAX;
    let above = Extent::new(1e9, 1e9, 1e9, -1.0);
    let (dx, dy) = (SPECK_D[0] + SPECK_D[1], TWINKLE_D[0] + TWINKLE_D[1]);
    let ys = [-(hover + BOB), -(hover - BOB)];
    let star = sweep(reach(0.0, 0.0, (ro + 0.5) * sc + 2.0).union(sweep(glint_reach(TOP_GLINT[2]), [TOP_GLINT[0] - 4.0 * ROCK, TOP_GLINT[0] + 4.0 * ROCK], [TOP_GLINT[1], TOP_GLINT[1]])), [0.0, 0.0], ys);
    let len = RAY_LEN[0] * o.num("ray_len") * (1.0 + RAY_SWELL * BEAT_MAX) + 2.0;
    let rays = sweep(box_reach(-len, -len, len, len), [0.0, 0.0], ys);
    let beat = fan([0.0, 0.0], [0.0, 0.0], [0.0, TAU], [0.0, js::hypot((SPARK_SPEED[0] + SPARK_SPEED[1]) * o.num("spark_speed"), SPARK_TAN)], 0.0, SPARK_G, SPARK_DRAG, SPARK_LIFE);
    let mut sparks = sweep(beat.plus(reach(0.0, 0.0, ro * sc)).plus(glint_reach(SPARK_ARM)), [0.0, 0.0], ys);
    let mut specks = 0.0;
    let mut twinkles = 0.0;
    if o.num("specks") > 0.0 {
        sparks = sparks.union(sweep(Extent::ZERO.grow(1.0), [-dx, dx], [ys[0] - dx * SPECK_SQUASH, ys[1] + dx * SPECK_SQUASH]).intersect(above));
        specks = o.num("specks") * 0.32 / 2.0;
    }
    if o.num("twinkles") > 0.0 {
        sparks = sparks.union(sweep(glint_reach(TWINKLE_ARM), [-dy, dy], [ys[0] - dy * TWINKLE_SQUASH, ys[1] + dy * TWINKLE_SQUASH]));
        twinkles = TWINKLE_PX * (o.num("twinkles") * TWINKLE_LIFE / D).ceil();
    }
    star.union(rays)
        .union(sparks)
        .union(blob_shadow_reach([0.0, 0.0], SHADOW_RX[0] + SHADOW_RX[1] * BEAT_MAX, 0.0))
        .union(halo_reach(star, STAR_PX, o.num("star_glow")))
        .union(halo_reach(rays, RAYS_PX, o.num("rays_glow")))
        .union(halo_reach(sparks, SPARK_PX * o.num("sparks") / 2.0 + twinkles + specks, o.num("sparks_glow")))
}

// the star: five arms, each with a ridge down its middle, the two halves catching the light differently
fn star(p: &mut Painter, c: &[u32], cx: f64, cy: f64, rot: f64, sc: f64, [ro, ri]: [f64; 2]) {
    let la = la();
    let mut l = Offscreen::new(44, 44);
    l.begin(cx.floor() - 21.0, cy.floor() - 21.0);
    l.fill(cx.floor() - 21.0, cy.floor() - 21.0, cx.floor() + 20.0, cy.floor() + 20.0, |px, py| {
        let dx = (px - cx) / sc;
        let dy = (py - cy) / sc;
        let r = js::hypot(dx, dy);
        if r > ro + 0.5 {
            return 0;
        }
        let mut a = js::atan2(dy, dx) - rot + PI / 2.0;
        a = ((a % TAU) + TAU) % TAU;
        let k = (a / (PI / 5.0)).floor();
        let half = k % 2.0;
        let tip = ((k / 2.0).floor() + half) * ((2.0 * PI) / 5.0);
        let hs = if half != 0.0 { -1.0 } else { 1.0 };
        // inside the edge from this arm's tip to the inner corner beside it
        let ta = tip - PI / 2.0 + rot;
        let ia = ta + hs * (PI / 5.0);
        let tx = js::cos(ta) * ro;
        let ty = js::sin(ta) * ro;
        let ix = js::cos(ia) * ri;
        let iy = js::sin(ia) * ri;
        let ex = ix - tx;
        let ey = iy - ty;
        let side = (dx - tx) * ey - (dy - ty) * ex;
        let cside = -tx * ey + ty * ex;
        if side * cside < 0.0 {
            return 0;
        }
        // the facet slopes down from the ridge towards the inner corner: light it by that direction
        let n = ta + hs * (PI / 2.0);
        let lt = js::cos(n - la);
        let ridge = js::sin(js::atan2(dy, dx) - ta).abs() * r < 0.6;
        if r < 1.2 {
            return WHITE;
        }
        let to_light = js::cos(ta - la);
        if ridge {
            return if to_light > 0.3 {
                WHITE
            } else if to_light > -0.4 {
                c[6]
            } else {
                c[5]
            };
        }
        c[if lt > 0.6 {
            6
        } else if lt > 0.15 {
            5
        } else if lt > -0.35 {
            4
        } else if lt > -0.75 {
            3
        } else {
            2
        }]
    });
    l.outline(hex("#1a0e04"), false).draw(p, 0.0, 0.0, 1.0, None);
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let y = -o.num("hover") - BOB * js::sin(ph * TAU * 2.0);
    let sw = swell(ph);
    blob_shadow(p, 0.0, SHADOW_RX[0] + SHADOW_RX[1] * sw, 0.7, 0.0);
    p.on(Layer::Base);
    // rays turning behind it: long and short by turns, one ray's width a loop, swelling with the beat
    let (rays, ro, rl) = (o.num("rays") as usize, o.num("outer"), o.num("ray_len"));
    let spin = ph * ((TAU / rays as f64) * 2.0);
    // the rays are light with no pixels of their own: their glow scales them, and their fine lines emit
    let rays_glow = o.num("rays_glow");
    for i in 0..rays {
        let a = spin + (i as f64 * TAU) / rays as f64;
        let len = (if i % 2 != 0 { RAY_LEN[1] } else { RAY_LEN[0] }) * rl * (1.0 + RAY_SWELL * sw);
        let ca = js::cos(a);
        let sa = js::sin(a);
        let w = if i % 2 != 0 { 0.06 } else { 0.09 };
        p.shade(-len - 2.0, y - len - 2.0, len + 2.0, y + len + 2.0, |x, yy, out| {
            let rx = x;
            let ry = yy - y;
            let d = rx * ca + ry * sa;
            if !(8.0..=len).contains(&d) {
                return 0;
            }
            let q = (rx * sa - ry * ca).abs();
            let hw = 0.5 + d * w;
            if q > hw + 1.5 {
                return 0;
            }
            out.l = if q < hw * 0.5 { c[6] } else { c[5] };
            out.k = rays_glow * (0.32 + 0.22 * sw) * (if q < hw { 1.0 } else { 1.0 - (q - hw) / 1.5 }) * js::pow(1.0 - d / len, 1.2) * js::min(1.0, (d - 8.0) / 4.0);
            0
        });
        // a fine bright line down each long ray (clipped at the floor)
        if i % 2 == 0 {
            let d0 = ro + 3.0;
            let d1 = js::min(len * 0.88, if sa > 0.05 { (-2.0 - y) / sa } else { f64::INFINITY });
            if d1 > d0 {
                p.glowing(rays_glow, |p| {
                    p.line(
                        ca * d0,
                        y + sa * d0,
                        ca * d1,
                        y + sa * d1,
                        |u: f64| if u < 0.35 { c[6] } else { c[5] },
                        |u: f64| (if u < 0.5 { 1.0 } else { 1.6 - u * 1.4 }) * (0.75 + 0.35 * sw),
                    )
                });
            }
        }
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let ph = t / D;
    let y = -o.num("hover") - BOB * js::sin(ph * TAU * 2.0);
    let ro = o.num("outer");
    let sw = swell(ph);
    let rot = ROCK * js::sin(ph * TAU);
    let sc = 1.0 + o.num("swell") * sw;
    p.glowing(o.num("star_glow"), |p| star(p, &c, 0.0, y, rot, sc, [ro, o.num("inner")]));
    // on each beat a spark spins off every point
    p.on(Layer::Front);
    let (ns, sspeed) = (o.num("sparks") as usize, o.num("spark_speed"));
    p.glowing(o.num("sparks_glow"), |p| for b in BEATS {
        let age = ((((ph - b) % 1.0) + 1.0) % 1.0) * D;
        if age > SPARK_LIFE {
            continue;
        }
        for i in 0..ns {
            let a = rot + (i as f64 * TAU) / ns as f64 - PI / 2.0;
            let sp = (SPARK_SPEED[0] + rand!(i, b * 10.0, 3) * SPARK_SPEED[1]) * sspeed;
            let tan = SPARK_TAN;
            let vx = js::cos(a) * sp - js::sin(a) * tan;
            let vy = js::sin(a) * sp + js::cos(a) * tan;
            let [x, yy] = fly(js::cos(a) * ro * sc, y + js::sin(a) * ro * sc, vx, vy, age, SPARK_G, SPARK_DRAG);
            let k = 1.0 - age / SPARK_LIFE;
            let col = if k > 0.5 { WHITE } else { c[6] };
            glint(p, x, yy, js::round(SPARK_ARM * k), col, scale(col, 0.8));
        }
    });
    // specks of light winking round it, and small stars popping one after another
    p.on(Layer::Base);
    let f = (ph * 24.0).floor();
    p.glowing(o.num("sparks_glow"), |p| for i in 0..o.num("specks") as usize {
        let fi = i as f64;
        if rand!(f + fi * 3.0, i, seed) > 0.32 {
            continue;
        }
        let a = rand!(i, 1, seed) * TAU;
        let d = SPECK_D[0] + rand!(i, 2, seed) * SPECK_D[1];
        let sy = y + js::sin(a) * d * SPECK_SQUASH;
        if sy < -2.0 {
            p.px(js::cos(a) * d, sy, if rand!(f, i, 5) < 0.5 { WHITE } else { c[6] });
        }
    });
    let nt = o.num("twinkles") as usize;
    p.glowing(o.num("sparks_glow"), |p| for i in 0..nt {
        let fi = i as f64;
        let life = TWINKLE_LIFE;
        let age = (((t - ((fi + 0.3) / nt as f64) * D) % D) + D) % D;
        if age > life {
            continue;
        }
        let a = rand!(i, 7, seed) * TAU;
        let d = TWINKLE_D[0] + rand!(i, 8, seed) * TWINKLE_D[1];
        let k = js::sin((age / life) * PI);
        let col = if i % 2 != 0 { c[6] } else { WHITE };
        glint(p, js::cos(a) * d, y + js::sin(a) * d * TWINKLE_SQUASH, js::round(TWINKLE_ARM * k), col, scale(col, 0.8));
    });
    // a glint on the top arm now and then
    let g = ((ph + 0.1) % 0.5) / 0.5;
    if g < 0.14 {
        p.glowing(o.num("star_glow"), |p| glint(p, TOP_GLINT[0] + rot * 4.0, y + TOP_GLINT[1], TOP_GLINT[2] * js::sin((g / 0.14) * PI), WHITE, scale(WHITE, 0.8)));
    }
}
