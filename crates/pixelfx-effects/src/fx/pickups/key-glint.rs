// The hover, floor shadow and star glints follow Sprite Fusion's open-source pickup and sparkle
// (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, blob_shadow_reach, fan, glint, glint_reach, Offscreen};
use pixelfx::core::bounds::{glow_radius, reach, sweep, times, trig_range};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Key glint",
        desc: "An ornate silver key hovering and rocking; a glint runs from its bow down the shaft to the teeth and bursts off the tip as falling sparks.",
        tags: &["pickup", "key", "unlock", "item", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0e1018", "#222838", "#3c4660", "#5e6d8e", "#8c9cbc", "#bccae2", "#e6eeff", "#ffffff"],
            "hover": 19,
            "bob": 1.6,
            "rock": 0.11,
            "glow": 0.3,
            "twinkles": 4,
            "sparks": 9,
            "spark_speed": 1,
            "seed": 7
        }"##,
        controls: &[
            Control { key: "hover", label: "Hover height", group: "Motion", help: "How high the key floats, in pixels.", kind: ControlKind::Num { min: 12.0, max: 24.0, step: 1.0 } },
            Control { key: "bob", label: "Bob", group: "Motion", help: "How far the key bobs up and down.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.2 } },
            Control { key: "rock", label: "Rock", group: "Motion", help: "How far the key rocks back and forth.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.01 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the cool light round the key.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "twinkles", label: "Twinkles", group: "Light", help: "Idle twinkles winking round the key.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "sparks", label: "Tip sparks", group: "Sparks", help: "Sparks bursting off the tip as the glint leaves.", kind: ControlKind::Count { min: 1, max: 18 } },
            Control { key: "spark_speed", label: "Spark speed", group: "Sparks", help: "How hard the sparks are thrown.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.1 } },
            Control { key: "palette", label: "Silver colours", group: "Colour", help: "Silver ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const MID: f64 = 8.0;
const TIP: f64 = 17.5;
const G0: f64 = 0.18; // the glint's run, as loop phase
const G1: f64 = 0.5;
// what reaches: the bow's outer radius, the glow round it and along it (radius, strength), the shadow's half-width,
// the idle twinkles (distance base and spread, squash, life, rise, arm, strength), the glint's light on the key
// (radius, strength), the star at the tip (arm, strength) and how long it lasts, the tip sparks (speed base and
// spread, spread of the launch angle, lift, gravity, drag, line, glow and its strength)
const TILT: f64 = 0.42;
const BOW_OUT: f64 = 4.6;
const GLOW: f64 = 24.0;
const GLOW_LINE: [f64; 2] = [7.0, 0.16];
const SHADOW_RX: f64 = 10.0;
const TWINKLE_D: [f64; 2] = [9.0, 6.0];
const TWINKLE_SQUASH: f64 = 0.8;
const TWINKLE_LIFE: f64 = 0.4;
const TWINKLE_RISE: f64 = 6.0;
const TWINKLE_ARM: f64 = 1.8;
const TWINKLE_K: f64 = 0.35;
const RIDE: [f64; 2] = [10.0, 0.45];
const STAR: [f64; 2] = [4.5, 0.6];
const STAR_LIFE: f64 = 0.3;
const SPARK_SPEED: [f64; 2] = [25.0, 45.0];
const SPARK_FAN: f64 = 2.2;
const SPARK_LIFT: f64 = 25.0;
const SPARK_G: f64 = 380.0;
const SPARK_DRAG: f64 = 2.5;
const SPARK_LINE: f64 = 4.0;
const SPARK_GLOW: [f64; 2] = [3.0, 0.4];

// where the key hangs: bobbing and rocking, bow up to the left, teeth down to the right
fn pose(ph: f64, o: &Opts) -> (f64, f64) {
    (-o.num("hover") - o.num("bob") * js::sin(ph * TAU), TILT + o.num("rock") * js::sin(ph * TAU + 0.9))
}
fn to_world(u: f64, v: f64, cx: f64, cy: f64, a: f64) -> [f64; 2] {
    [cx + (u - MID) * js::cos(a) - v * js::sin(a), cy + (u - MID) * js::sin(a) + v * js::cos(a)]
}

// the key in its own frame: u along the shaft (bow at 0, tip at 17.5), v across it
fn part(u: f64, v: f64) -> u8 {
    let rb = js::hypot(u, v);
    if (2.1..=BOW_OUT).contains(&rb) {
        return 1; // the bow's ring
    }
    if (4.3..=6.0).contains(&u) && v.abs() <= 1.9 {
        return 2; // the collar
    }
    if (6.0..=TIP).contains(&u) && v.abs() <= 1.0 {
        return 3; // the shaft
    }
    if (12.6..=TIP - 0.3).contains(&u) && v > 1.0 && v <= 4.6 && !(u > 14.3 && u < 15.4 && v > 2.7) {
        return 4; // the bit
    }
    0
}

// the key hovers between `hover - bob` and `hover + bob` up and rocks by `rock` about `TILT`; its parts stay within
// `MID + BOW_OUT` of its centre (the bow's far side; the tip is `TIP - MID` out, the bit `BOW_OUT` off it), round it
// goes the outline and cell slop (2), its glows, twinkles and the tip's star, and from the tip the sparks fly (the
// ones that reach the floor are not drawn, so their heads stay above it); on the floor the shadow
fn geometry(o: &Opts) -> Geometry {
    let (hover, bob, rock) = (o.num("hover"), o.num("bob"), o.num("rock"));
    let (tip, bow) = (TIP - MID, MID);
    let far = js::max(tip, bow);
    let mut e = reach(0.0, 0.0, MID + BOW_OUT + 2.0)
        .union(reach(0.0, 0.0, glow_radius(GLOW, o.num("glow"))))
        .union(reach(0.0, 0.0, far + glow_radius(GLOW_LINE[0], GLOW_LINE[1])))
        .union(reach(0.0, 0.0, far + glow_radius(RIDE[0], RIDE[1])))
        .union(glint_reach(STAR[0], STAR[1]).grow(tip));
    if o.num("twinkles") > 0.0 {
        let d = TWINKLE_D[0] + TWINKLE_D[1];
        e = e.union(sweep(glint_reach(TWINKLE_ARM, TWINKLE_K), [-d, d], [-d * TWINKLE_SQUASH - TWINKLE_RISE * TWINKLE_LIFE, d * TWINKLE_SQUASH]));
    }
    let a = [TILT - rock, TILT + rock];
    let ys = [-(hover + bob), -(hover - bob)];
    e = sweep(e, [0.0, 0.0], ys);
    // the tip and the heads of the sparks it throws, which reach the floor and are not drawn
    let (c, s) = trig_range(a);
    let sspeed = o.num("spark_speed");
    let v = [SPARK_SPEED[0] * sspeed, (SPARK_SPEED[0] + SPARK_SPEED[1]) * sspeed];
    let heads = fan(times(c, [tip, tip]), [ys[0] + tip * s[0], ys[1] + tip * s[1]], [a[0] - SPARK_FAN / 2.0, a[1] + SPARK_FAN / 2.0], v, -SPARK_LIFT, SPARK_G, SPARK_DRAG, STAR_LIFE);
    let heads = heads.intersect(Extent::new(1e9, 1e9, 1e9, -0.5));
    let spark = reach(0.0, 0.0, js::max(SPARK_LINE, glow_radius(SPARK_GLOW[0], SPARK_GLOW[1])));
    e.union(heads.plus(spark)).union(blob_shadow_reach([0.0, 0.0], SHADOW_RX, 0.0)).slack().geometry()
}

fn key(p: &mut Painter, c: &[u32], cx: f64, cy: f64, a: f64, gu: f64) {
    let ca = js::cos(a);
    let sa = js::sin(a);
    let mut l = Offscreen::new(48, 40);
    l.begin(cx.floor() - 24.0, cy.floor() - 20.0);
    l.fill(cx.floor() - 24.0, cy.floor() - 20.0, cx.floor() + 23.0, cy.floor() + 19.0, |px, py| {
        let dx = px - cx;
        let dy = py - cy;
        let u = dx * ca + dy * sa + MID;
        let v = -dx * sa + dy * ca;
        let k = part(u, v);
        if k == 0 {
            return 0;
        }
        // light from the top left of the screen: work out which way this bit of metal faces
        let ny = if k == 1 {
            let rb = js::hypot(u, v);
            let out = if rb > 3.4 { 1.0 } else { -1.0 };
            let wx = (u / rb) * out;
            let wy = (v / rb) * out;
            -(((wx * ca - wy * sa) * -0.6) + (wx * sa + wy * ca) * -0.8)
        } else if v < -0.35 {
            0.8
        } else if v > 0.35 && k != 4 {
            -0.6
        } else if k == 4 {
            if v > 3.6 {
                -0.5
            } else {
                0.1
            }
        } else {
            0.2
        };
        let mut ci = if ny > 0.55 {
            6
        } else if ny > 0.15 {
            4
        } else if ny > -0.3 {
            3
        } else {
            2
        };
        if k == 2 {
            ci = (ci + 1).min(7);
        }
        // the glint: a slanted band of white running down the key
        let g = (u + v * 0.45 - gu).abs();
        if g < 0.8 {
            return WHITE;
        }
        if g < 2.0 {
            ci = (ci + 2).min(7);
        }
        c[ci]
    });
    l.outline(c[0], false).draw(p, 0.0, 0.0, 1.0, None);
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let (y, _) = pose(t / D, o);
    blob_shadow(p, 0.0, SHADOW_RX, 0.8 - (-y - o.num("hover") + o.num("bob")) * 0.06, 0.0);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let ph = t / D;
    let (y, a) = pose(ph, o);
    let (twinkles, sparks, sspeed) = (o.num("twinkles") as usize, o.num("sparks") as usize, o.num("spark_speed"));
    let q = (ph - G0) / (G1 - G0);
    let gu = if q > 0.0 && q < 1.0 { -5.0 + (TIP + 7.0) * ease::in_out_sine(q) } else { -100.0 };
    // cool light round it and all along it
    let [bx, by] = to_world(0.0, 0.0, 0.0, y, a);
    let [ex, ey] = to_world(TIP, 0.0, 0.0, y, a);
    p.glow(0.0, y, GLOW, c[4], o.num("glow"));
    p.glow_line(bx, by, ex, ey, GLOW_LINE[0], c[5], GLOW_LINE[1]);
    key(p, &c, 0.0, y, a, gu);
    // a few idle twinkles round it, one after another
    for i in 0..twinkles {
        let fi = i as f64;
        let life = TWINKLE_LIFE;
        let age = (((t - ((fi + 0.6) / twinkles as f64) * D) % D) + D) % D;
        if age > life {
            continue;
        }
        let an = rand!(i, seed, 8) * TAU;
        let d = TWINKLE_D[0] + rand!(i, seed, 9) * TWINKLE_D[1];
        let k = js::sin((age / life) * PI);
        let col = if i % 2 != 0 { c[6] } else { WHITE };
        glint(p, js::cos(an) * d, y + js::sin(an) * d * TWINKLE_SQUASH - age * TWINKLE_RISE, js::round(TWINKLE_ARM * k), col, TWINKLE_K * k, scale(col, 0.8));
    }
    // light rides with the glint
    if gu > -6.0 {
        let [gx, gy] = to_world(clamp(gu, 0.0, TIP), 0.0, 0.0, y, a);
        p.glow(gx, gy, RIDE[0], c[6], RIDE[1] * js::sin(q * PI));
    }
    // as it leaves the tip: a star, and sparks that arc away and fall
    let [tx, ty] = to_world(TIP, 0.0, 0.0, y, a);
    let at = (ph - G1 + 0.02) * D;
    if at > 0.0 && at < STAR_LIFE {
        glint(p, tx, ty, STAR[0] * (1.0 - at / STAR_LIFE), c[6], STAR[1] * (1.0 - at / STAR_LIFE), scale(c[6], 0.8));
    }
    p.on(Layer::Front);
    for i in 0..sparks {
        let life = 0.32 + rand!(i, seed, 4) * 0.3;
        let age = at - rand!(i, seed, 5) * 0.05;
        if age < 0.0 || age > life {
            continue;
        }
        let sp = (SPARK_SPEED[0] + rand!(i, seed, 1) * SPARK_SPEED[1]) * sspeed;
        let an = a + (rand!(i, seed, 2) - 0.5) * SPARK_FAN;
        let [x, yy] = fly(tx, ty, js::cos(an) * sp, js::sin(an) * sp - SPARK_LIFT, age, SPARK_G, SPARK_DRAG);
        let [vx, vy] = fly_v(js::cos(an) * sp, js::sin(an) * sp - SPARK_LIFT, age, SPARK_G, SPARK_DRAG);
        if yy > -0.5 {
            continue; // it has reached the floor
        }
        let h = js::hypot(vx, vy);
        let s = if h == 0.0 || h.is_nan() { 1.0 } else { h };
        let l2 = js::min(SPARK_LINE, 1.0 + s * 0.03);
        let k = 1.0 - age / life;
        p.line(x - (vx / s) * l2, yy - (vy / s) * l2, x, yy, |u: f64| if u > 0.6 { WHITE } else { c[5] }, k * 1.6);
        p.glow(x, yy, SPARK_GLOW[0], c[5], SPARK_GLOW[1] * k);
    }
}
