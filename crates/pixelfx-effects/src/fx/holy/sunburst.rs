use super::lib_::sparkle_reach;
use pixelfx::core::bounds::{halo_reach, ray_reach, reach};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Sunburst",
        desc: "A white-hot core in a gold corona; long and short rays turn slowly round it, breathing, with glints running out along them that wink at the tips.",
        tags: &["holy", "sun", "radiant", "rays", "light", "glow", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        // palette: GOLD
        options: r##"{ "palette": ["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"], "rays": 8, "long_len": 36, "short_len": 21, "ray_width": 1, "core": 1, "core_glow": 1, "threads": 1, "rays_glow": 1, "twinkles": 10, "sparkle_glow": 1, "seed": 3 }"##,
        controls: &[
            Control { key: "rays", label: "Ray pairs", group: "Rays", help: "Pairs of long and short rays round the core.", kind: ControlKind::Count { min: 3, max: 14 } },
            Control { key: "long_len", label: "Long ray length", group: "Rays", help: "How far the long rays reach.", kind: ControlKind::Num { min: 20.0, max: 50.0, step: 1.0 } },
            Control { key: "short_len", label: "Short ray length", group: "Rays", help: "How far the short rays reach.", kind: ControlKind::Num { min: 8.0, max: 35.0, step: 1.0 } },
            Control { key: "ray_width", label: "Ray width", group: "Rays", help: "How thick the rays are at the base.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control { key: "threads", label: "Fine threads", group: "Rays", help: "Length of the fine threads between the rays (0 hides them).", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control::glow("rays_glow", "Rays"),
            Control { key: "core", label: "Core size", group: "Core", help: "Size of the white-hot core and its corona.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control::glow("core_glow", "Core"),
            Control { key: "twinkles", label: "Twinkles", group: "Sparkle", help: "Twinkles that wink round the sun.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("sparkle_glow", "Sparkle"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 4.0;
const CORE: f64 = 4.5;
const RING: f64 = 7.5;
const R0: f64 = 9.0;
// the fine threads (`THREAD.0` + `THREAD.1` sin) and the long and short rays' base widths; the glint that winks at a
// long ray's tip (`TIP_ARM.0` + `TIP_ARM.1` sin); the twinkles `TWINKLE_D` out; the pixels that can sit within one block
// of the halo's cells: the rays, the core, a twinkle
const THREAD: [f64; 2] = [14.0, 6.0];
const RAY_W: [f64; 2] = [4.0, 2.6];
const TIP_ARM: [f64; 2] = [1.0, 3.0];
const TWINKLE_D: [f64; 2] = [16.0, 44.0];
const TWINKLE_ARM: [f64; 2] = [1.0, 2.4];
const RAYS_PX: f64 = 150.0;
const CORE_PX: f64 = 180.0;
const TWINKLE_PX: f64 = 12.0;

// the rays (to the longer of the two, a glint at the long ones' tips), the threads, the core and the twinkles, all
// round the origin, and what throws light of them; the ray lengths, width, threads and core size move them
fn extent(o: &Opts) -> Extent {
    let (long, short, wk, th, ck) = (o.num("long_len"), o.num("short_len"), o.num("ray_width"), o.num("threads"), o.num("core"));
    let tip = sparkle_reach(0.0, 0.0, TIP_ARM[0] + TIP_ARM[1]).r - 0.5;
    let twinkle = sparkle_reach(0.0, 0.0, TWINKLE_ARM[0] + TWINKLE_ARM[1]).r - 0.5;
    let (rg, cg, sg) = (o.num("rays_glow"), o.num("core_glow"), o.num("sparkle_glow"));
    let lit = |src: Extent, px: f64, k: f64| src.union(halo_reach(src, px, k));
    let rays = ray_reach(0.0, 0.0, [-PI, PI], R0 + js::max(long, short), js::max(RAY_W[0], RAY_W[1]) * wk / 2.0 + 0.25).union(reach(0.0, 0.0, R0 + long + tip));
    lit(rays, RAYS_PX, rg)
        .union(reach(0.0, 0.0, R0 + th * (THREAD[0] + THREAD[1])))
        .union(lit(reach(0.0, 0.0, RING * ck), CORE_PX, cg))
        .union(lit(reach(0.0, 0.0, TWINKLE_D[1] + twinkle), TWINKLE_PX, sg))
}
fn frac(x: f64) -> f64 {
    x - x.floor()
}

// one tapered ray from radius R0 out to R0 + L at angle a
fn ray(p: &mut Painter, c: &[u32], a: f64, l: f64, w0: f64, k: f64) {
    let ca = js::cos(a);
    let sa = js::sin(a);
    let x1 = ca * (R0 + l);
    let y1 = sa * (R0 + l);
    let pad = w0 + 1.0;
    p.shade(js::min(0.0, x1) - pad, js::min(0.0, y1) - pad, js::max(0.0, x1) + pad, js::max(0.0, y1) + pad, |x, y, out| {
        let along = x * ca + y * sa - R0;
        let u = along / l;
        if u < 0.0 || u > 1.0 {
            return 0;
        }
        let across = (-x * sa + y * ca).abs();
        let w = (w0 / 2.0) * (1.0 - u * 0.85) + 0.25;
        if across > w {
            return 0;
        }
        let spine = across < 0.5;
        let rim = across > w - 0.6 && w > 0.9;
        out.c = if spine {
            if u < 0.4 {
                WHITE
            } else if u < 0.75 {
                c[6]
            } else {
                c[5]
            }
        } else if rim && u > 0.15 {
            c[3]
        } else if u < 0.3 {
            c[6]
        } else if u < 0.62 {
            c[5]
        } else {
            c[4]
        };
        out.a = if u < 0.72 { k } else { k * (1.0 - (u - 0.72) / 0.28) * 1.2 };
        0
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let n = o.num("rays") * 2.0;
    let (long_len, short_len, wk, ck, th) = (o.num("long_len"), o.num("short_len"), o.num("ray_width"), o.num("core"), o.num("threads"));
    let (core, ring) = (CORE * ck, RING * ck);
    let rot = (t / D) * ((2.0 * TAU) / n);
    let (rg, cg, sg) = (o.num("rays_glow"), o.num("core_glow"), o.num("sparkle_glow"));
    // fine threads of light between the rays
    let mut i = 0.0;
    while i < n {
        let a = rot + ((i + 0.5) * TAU) / n;
        let l = (THREAD[0] + THREAD[1] * js::sin(a * 3.0 + (t / D) * TAU)) * th;
        p.line(
            js::cos(a) * (R0 + 1.0),
            js::sin(a) * (R0 + 1.0),
            js::cos(a) * (R0 + l),
            js::sin(a) * (R0 + l),
            |u: f64| if u < 0.3 { c[6] } else { c[5] },
            |u: f64| 0.7 - u * 0.8,
        );
        i += 1.0;
    }
    // the rays, long and short by turns
    let mut i = 0.0;
    p.glowing(rg, |p| {
    while i < n {
        let a = rot + (i * TAU) / n;
        let long = i % 2.0 == 0.0;
        let breathe = 0.86 + 0.14 * js::sin(a * 3.0 - (t / D) * TAU * 2.0);
        let l = (if long { long_len } else { short_len }) * breathe;
        ray(p, &c, a, l, if long { RAY_W[0] * wk } else { RAY_W[1] * wk }, 1.0);
        if long {
            let g = frac((t / D) * 2.0 + (a * 3.0) / TAU);
            let r = R0 + g * l;
            if g < 0.9 {
                p.glowing(1.0 - g, |p| p.px(js::cos(a) * r, js::sin(a) * r, WHITE));
            } else {
                sparkle(p, js::cos(a) * (R0 + l), js::sin(a) * (R0 + l), TIP_ARM[0] + TIP_ARM[1] * js::sin(((g - 0.9) / 0.1) * PI), WHITE, c[6], 0.0);
            }
        }
        i += 1.0;
    }
    });
    // the corona and the core
    p.glowing(cg, |p| p.shade(-ring - 2.0, -ring - 2.0, ring + 2.0, ring + 2.0, |x, y, _out| {
        let d = js::hypot(x, y);
        if d > ring {
            return 0;
        }
        let flick = 0.5 + 0.5 * js::sin(js::atan2(y, x) * 5.0 + (t / D) * TAU * 3.0);
        if d < core {
            WHITE
        } else if d < core + 1.5 {
            if flick > 0.6 {
                WHITE
            } else {
                c[6]
            }
        } else if flick > 0.5 {
            c[5]
        } else {
            c[4]
        }
    }));
    // twinkles round it
    p.glowing(sg, |p| cycle(t, D, o.num("twinkles") as usize, o.num("seed"), |g: &Rng| g.range(0.35, 0.7), |age, life, r, _| {
        let a = r.range(0.0, TAU);
        let d = r.range(TWINKLE_D[0], TWINKLE_D[1]);
        let k = js::sin((age / life) * PI);
        let arm = TWINKLE_ARM[0] + TWINKLE_ARM[1] * k * r.range(0.5, 1.0);
        p.glowing(k, |p| sparkle(p, js::cos(a) * d, js::sin(a) * d, arm, WHITE, c[5], 0.0));
    }));
}
