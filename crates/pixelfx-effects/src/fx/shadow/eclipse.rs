use super::lib_::{halo, lit, unlight};
use pixelfx::core::bounds::{box_reach, glow_reach, reach, rect};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Eclipse",
        desc: "A black moon over the sun: a breathing pearl corona with long streamers, a thin white rim, and one diamond bead blazing on its edge.",
        tags: &["shadow", "eclipse", "moon", "sun", "corona", "sky", "magic", "loop"],
        canvas: reach!(extent),
        duration: 4.0,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "pearl": ["#5a4f8a", "#a99be0", "#e6defa", "#fffaf2"], "moon": 19, "streamers": 30, "length": 1, "glow": 1, "breath": 0.08, "flare": 1, "stars": 26, "seed": 3 }"##,
        controls: &[
            Control { key: "moon", label: "Moon size", group: "Moon", help: "Radius of the black moon.", kind: ControlKind::Num { min: 10.0, max: 28.0, step: 0.5 } },
            Control { key: "flare", label: "Bead flare", group: "Moon", help: "Length of the rays flaring from the diamond bead.", kind: ControlKind::Num { min: 0.4, max: 1.6, step: 0.05 } },
            Control { key: "streamers", label: "Streamers", group: "Corona", help: "Long streamers of pearl round the moon.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "length", label: "Streamer length", group: "Corona", help: "How far the streamers reach.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "glow", label: "Corona glow", group: "Corona", help: "Strength of the pearly bloom round the moon.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "breath", label: "Breathing", group: "Corona", help: "How much the corona swells and shrinks.", kind: ControlKind::Num { min: 0.0, max: 0.2, step: 0.01 } },
            Control { key: "stars", label: "Stars", group: "Sky", help: "Stars twinkling in the dark sky.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "pearl", label: "Pearl colours", group: "Colour", help: "Colours of the corona, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// the loop, where the bead blazes on the rim
const D: f64 = 4.0;
const BEAD: f64 = -0.72;
// the sky's stars: how far from the middle they sit (x, y)
const STARS: (f64, f64) = (78.0, 70.0);
// the outer corona's blooms: (radius, strength); the share a streamer swells by; where it starts off the rim; the glow
// along it (radius, strength)
const CORONA: [(f64, f64); 2] = [(72.0, 0.38), (46.0, 0.34)];
const STREAM_SWELL: f64 = 0.18;
const STREAM_ROOT: f64 = 4.0;
const STREAM_GLOW: (f64, f64) = (3.0, 0.12);
// how far past the moon the collar's shader box reaches
const COLLAR_BOX: f64 = 10.0;
// the bead's rays (long, short, the two longer ones' boost, as shares of the flare), its glows (radius, strength), the
// halo's width
const RAYS: (f64, f64, f64) = (22.0, 7.0, 1.6);
const BEAD_GLOW: [(f64, f64); 2] = [(46.0, 0.8), (14.0, 0.8)];
const HALO: f64 = 16.0;

// the corona, the stars, the streamers (they follow the option's count and length alone, not the seed), the collar,
// the moon and the bead's rays and glow
fn extent(o: &Opts) -> Extent {
    let (rm, glow, breath, flare) = (o.num("moon"), o.num("glow"), o.num("breath"), o.num("flare"));
    let b = 1.0 + breath;
    let corona = CORONA.iter().map(|&(r, k)| glow_reach(0.0, 0.0, r * b, k * glow)).fold(Extent::ZERO, Extent::union);
    let stars = rect([-STARS.0, STARS.0], [-STARS.1, STARS.1]).grow(2.0);
    // each streamer's dots: out along its angle, turned by its curl
    let mut streamers = Extent::ZERO;
    for s in streams(o.num("streamers") as usize, o.num("length")) {
        let l = s.len * (1.0 + STREAM_SWELL);
        let mut d = STREAM_ROOT;
        while d <= l {
            let a = s.a + s.curl * d * d;
            let r = rm + 1.0 + d;
            streamers = streamers.union(Extent::point(js::cos(a) * r, js::sin(a) * r).grow(1.0));
            d += 0.5;
        }
        let (ex, ey) = (js::cos(s.a) * (rm + l * 0.6), js::sin(s.a) * (rm + l * 0.6));
        streamers = streamers.union(lit(Extent::point(ex, ey), STREAM_GLOW.0, STREAM_GLOW.1)).union(lit(Extent::point(js::cos(s.a) * (rm + STREAM_ROOT), js::sin(s.a) * (rm + STREAM_ROOT)), STREAM_GLOW.0, STREAM_GLOW.1));
    }
    let w = rm + COLLAR_BOX;
    let collar = box_reach(-w, -w, w, w);
    let bead = Extent::point(js::cos(BEAD) * (rm + 0.4), js::sin(BEAD) * (rm + 0.4));
    let rays = bead.grow(RAYS.0 * flare + 1.0);
    let glows = BEAD_GLOW.iter().map(|&(r, k)| lit(bead, r, k)).fold(Extent::ZERO, Extent::union);
    corona.union(stars).union(streamers).union(collar).union(rays).union(glows).union(reach(0.0, 0.0, rm + HALO))
}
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
fn streams(n: usize, len_k: f64) -> Vec<Stream> {
    (0..n)
        .map(|i| {
            let side = if i % 2 != 0 { 0.0 } else { PI };
            let spread = (rand!(i, 1) - 0.5) * (if rand!(i, 2) < 0.7 { 1.3 } else { 3.1 });
            let a = side + spread;
            let eq = js::cos(a).abs();
            Stream {
                a,
                len: (10.0 + rand!(i, 3) * 28.0) * (0.45 + 0.75 * eq) * len_k,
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
    let (rm, glow, breath) = (o.num("moon"), o.num("glow"), o.num("breath"));
    p.on(Layer::Base);
    // stars twinkling in the dark sky round it
    cycle(t, D, o.num("stars") as usize, s, |r: &Rng| r.range(1.2, 2.6), |age, l, r, _| {
        let x = r.range(-STARS.0, STARS.0);
        let y = r.range(-STARS.1, STARS.1);
        if js::hypot(x, y) < rm + 22.0 {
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
    let b = 1.0 + breath * breathe(t, 1.0, 0.0);
    p.glow(0.0, 0.0, CORONA[0].0 * b, c[4], CORONA[0].1 * glow);
    p.glow(0.0, 0.0, CORONA[1].0 * b, q[1], CORONA[1].1 * glow);
    // streamers: fine rays of pearl, white at the root, thinning to violet, curling as they go out
    for s in streams(o.num("streamers") as usize, o.num("length")) {
        let l = s.len * (1.0 + STREAM_SWELL * breathe(t, s.k, s.ph));
        let mut d = STREAM_ROOT;
        while d <= l {
            let u = d / l;
            let a = s.a + s.curl * d * d;
            let r = rm + 1.0 + d;
            let x = js::cos(a) * r;
            let y = js::sin(a) * r;
            p.dot(x, y, if u < 0.3 { q[2] } else if u < 0.65 { q[1] } else { c[5] }, if u < 0.75 { 1.0 } else { (1.0 - u) * 4.0 });
            d += 0.5;
        }
        p.glow_line(js::cos(s.a) * (rm + STREAM_ROOT), js::sin(s.a) * (rm + STREAM_ROOT), js::cos(s.a) * (rm + l * 0.6), js::sin(s.a) * (rm + l * 0.6), STREAM_GLOW.0, q[1], STREAM_GLOW.1);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let q = fit(&o.ramp("pearl"), 4);
    let (rm, breath, flare) = (o.num("moon"), o.num("breath"), o.num("flare"));
    let b = 1.0 + breath * breathe(t, 1.0, 0.0);
    // the inner corona: a bright collar hugging the moon, finely streaked, fading out through pearl to violet
    let w = rm + COLLAR_BOX;
    p.shade(-w, -w, w, w, |x, y, out| {
        let r = (x * x + y * y).sqrt();
        if r < rm - 0.5 || r > rm + 9.0 * b {
            return 0;
        }
        let a = js::atan2(y, x);
        let e = (r - rm) / (9.0 * b);
        let streak = 0.55 + 0.3 * js::cos(a * 23.0 + js::sin(a * 5.0) * 2.0) + 0.15 * js::cos(a * 41.0 - (TAU * t) / D);
        let i = js::pow(1.0 - e, 2.2) * streak * (0.75 + 0.4 * js::cos(a).abs());
        if r < rm + 0.9 {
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
    p.shade(-rm, -rm, rm, rm, |x, y, _| {
        let r = (x * x + y * y).sqrt();
        if r >= rm - 0.5 {
            return 0;
        }
        if r > rm - 2.2 && x < -rm * 0.45 {
            c[1]
        } else {
            c[0]
        }
    });
    // the diamond bead: a blazing point on the rim, rays flaring out and breathing
    let bx = js::cos(BEAD) * (rm + 0.4);
    let by = js::sin(BEAD) * (rm + 0.4);
    let k = 0.75 + 0.25 * breathe(t, 2.0, 1.0);
    for i in 0..8 {
        let a = (i as f64 * PI) / 4.0 + 0.12;
        let len = (if i % 2 != 0 { RAYS.1 } else { RAYS.0 }) * k * flare * (if i == 1 || i == 5 { RAYS.2 } else { 1.0 });
        let mut d = 1.0;
        while d <= len {
            let u = d / len;
            let x = bx + js::cos(a) * d;
            let y = by + js::sin(a) * d;
            if x * x + y * y < js::pow(rm - 0.5, 2.0) {
                break;
            }
            p.dot(x, y, if u < 0.35 { WHITE } else if u < 0.7 { q[2] } else { q[1] }, if u < 0.5 { 1.0 } else { (1.0 - u) * 2.2 });
            d += 0.5;
        }
    }
    p.circle(bx, by, 3.0 * k, q[2], 1.0);
    p.circle(bx, by, 2.2 * k, q[3], 1.0);
    p.circle(bx, by, 1.4, WHITE, 1.0);
    p.glow(bx, by, BEAD_GLOW[0].0 * k, q[2], BEAD_GLOW[0].1 * k);
    p.glow(bx, by, BEAD_GLOW[1].0, WHITE, BEAD_GLOW[1].1);
    halo(p, 0.0, 0.0, rm - 0.5, rm + HALO, q[2], 0.35 * b);
    unlight(p, -rm, -rm, rm, rm, |x, y| x * x + y * y < js::pow(rm - 0.6, 2.0), 0.0);
}
