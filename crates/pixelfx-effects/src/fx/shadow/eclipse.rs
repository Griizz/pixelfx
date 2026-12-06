use super::lib_::{halo, unlight};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Eclipse",
        desc: "A black moon over the sun: a breathing pearl corona with long streamers, a thin white rim, and one diamond bead blazing on its edge.",
        tags: &["shadow", "eclipse", "moon", "sun", "corona", "sky", "magic", "loop"],
        size: [160.0, 144.0],
        origin: [80.0, 72.0],
        duration: 4.0,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "pearl": ["#5a4f8a", "#a99be0", "#e6defa", "#fffaf2"], "seed": 3 }"##,
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// the moon's radius, the loop, where the bead blazes on the rim
const R: f64 = 19.0;
const D: f64 = 4.0;
const BEAD: f64 = -0.72;
fn breathe(t: f64, k: f64, ph: f64) -> f64 {
    js::sin((TAU * k * t) / D + ph)
}
struct Stream {
    a: f64,
    len: f64,
    curl: f64,
    k: f64,
    ph: f64,
}
// streamers: crowded toward the equator (left and right), longer there, each curving off as it goes out
fn streams() -> Vec<Stream> {
    (0..30)
        .map(|i| {
            let side = if i % 2 != 0 { 0.0 } else { PI };
            let spread = (rand!(i, 1) - 0.5) * (if rand!(i, 2) < 0.7 { 1.3 } else { 3.1 });
            let a = side + spread;
            let eq = js::cos(a).abs();
            Stream {
                a,
                len: (10.0 + rand!(i, 3) * 28.0) * (0.45 + 0.75 * eq),
                curl: (rand!(i, 4) - 0.5) * 0.00018,
                k: 1.0 + (i % 3) as f64,
                ph: rand!(i, 5) * TAU,
            }
        })
        .collect()
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let q = fit(&o.ramp("pearl"), 4);
    let s = o.num("seed");
    p.on(Layer::Base);
    // stars twinkling in the dark sky round it
    cycle(t, D, 26, s, |r: &Rng| r.range(1.2, 2.6), |age, l, r, _| {
        let x = r.range(-78.0, 78.0);
        let y = r.range(-70.0, 70.0);
        if js::hypot(x, y) < R + 22.0 {
            return;
        }
        let k = js::sin((PI * age) / l);
        p.dot(x, y, if k > 0.7 { WHITE } else { q[1] }, k * 1.2);
        if k > 0.85 && r.next() < 0.4 {
            p.dot(x - 1.0, y, q[0], 0.8);
            p.dot(x + 1.0, y, q[0], 0.8);
        }
    });
    // the outer corona's light: a wide pearly bloom, breathing
    let b = 1.0 + 0.08 * breathe(t, 1.0, 0.0);
    p.glow(0.0, 0.0, 72.0 * b, c[4], 0.38);
    p.glow(0.0, 0.0, 46.0 * b, q[1], 0.34);
    // streamers: fine rays of pearl, white at the root, thinning to violet, curling as they go out
    for s in streams() {
        let l = s.len * (1.0 + 0.18 * breathe(t, s.k, s.ph));
        let mut d = 4.0;
        while d <= l {
            let u = d / l;
            let a = s.a + s.curl * d * d;
            let r = R + 1.0 + d;
            let x = js::cos(a) * r;
            let y = js::sin(a) * r;
            p.dot(x, y, if u < 0.3 { q[2] } else if u < 0.65 { q[1] } else { c[5] }, if u < 0.75 { 1.0 } else { (1.0 - u) * 4.0 });
            d += 0.5;
        }
        p.glow_line(js::cos(s.a) * (R + 4.0), js::sin(s.a) * (R + 4.0), js::cos(s.a) * (R + l * 0.6), js::sin(s.a) * (R + l * 0.6), 3.0, q[1], 0.12);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let q = fit(&o.ramp("pearl"), 4);
    let b = 1.0 + 0.08 * breathe(t, 1.0, 0.0);
    // the inner corona: a bright collar hugging the moon, finely streaked, fading out through pearl to violet
    let w = R + 10.0;
    p.shade(-w, -w, w, w, |x, y, out| {
        let r = (x * x + y * y).sqrt();
        if r < R - 0.5 || r > R + 9.0 * b {
            return 0;
        }
        let a = js::atan2(y, x);
        let e = (r - R) / (9.0 * b);
        let streak = 0.55 + 0.3 * js::cos(a * 23.0 + js::sin(a * 5.0) * 2.0) + 0.15 * js::cos(a * 41.0 - (TAU * t) / D);
        let i = js::pow(1.0 - e, 2.2) * streak * (0.75 + 0.4 * js::cos(a).abs());
        if r < R + 0.9 {
            return q[3];
        }
        if i < 0.1 {
            return 0;
        }
        if i > 0.45 && ((js::i32(x.floor()) + js::i32(y.floor())) & 1) == 0 {
            out.k = 0.2 * i;
        }
        if i > 0.72 {
            q[2]
        } else if i > 0.42 {
            q[1]
        } else if i > 0.22 {
            c[5]
        } else {
            c[4]
        }
    });
    // the moon: black, a whisper of earthshine on its left limb
    p.shade(-R, -R, R, R, |x, y, _| {
        let r = (x * x + y * y).sqrt();
        if r >= R - 0.5 {
            return 0;
        }
        if r > R - 2.2 && x < -R * 0.45 {
            c[1]
        } else {
            c[0]
        }
    });
    // the diamond bead: a blazing point on the rim, rays flaring out and breathing
    let bx = js::cos(BEAD) * (R + 0.4);
    let by = js::sin(BEAD) * (R + 0.4);
    let k = 0.75 + 0.25 * breathe(t, 2.0, 1.0);
    for i in 0..8 {
        let a = (i as f64 * PI) / 4.0 + 0.12;
        let len = (if i % 2 != 0 { 7.0 } else { 22.0 }) * k * (if i == 1 || i == 5 { 1.6 } else { 1.0 });
        let mut d = 1.0;
        while d <= len {
            let u = d / len;
            let x = bx + js::cos(a) * d;
            let y = by + js::sin(a) * d;
            if x * x + y * y < js::pow(R - 0.5, 2.0) {
                break;
            }
            p.dot(x, y, if u < 0.35 { WHITE } else if u < 0.7 { q[2] } else { q[1] }, if u < 0.5 { 1.0 } else { (1.0 - u) * 2.2 });
            d += 0.5;
        }
    }
    p.circle(bx, by, 3.0 * k, q[2], 1.0);
    p.circle(bx, by, 2.2 * k, q[3], 1.0);
    p.circle(bx, by, 1.4, WHITE, 1.0);
    p.glow(bx, by, 46.0 * k, q[2], 0.8 * k);
    p.glow(bx, by, 14.0, WHITE, 0.8);
    halo(p, 0.0, 0.0, R - 0.5, R + 16.0, q[2], 0.35 * b);
    unlight(p, -R, -R, R, R, |x, y| x * x + y * y < js::pow(R - 0.6, 2.0), 0.0);
}
