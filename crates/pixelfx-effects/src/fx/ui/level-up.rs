// The pillar's strands of light and the rings climbing it adapt Sprite Fusion's open-source holy light
// (https://www.spritefusion.com/pixel-art-vfx/holy-light), and the streaks rushing in its power-up
// (https://www.spritefusion.com/pixel-art-vfx/power-up), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, draw_word, halo_actor, light_actor, skewed, spell, tint_actor, word_reach, WordItem, WordStyle};
use pixelfx::core::bounds::{ellipse_reach, ember, glow_radius, glow_reach, mote, reach, rect, spark, twinkle, Fly};
use pixelfx::core::font::Glyph;
use pixelfx::core::*;
use std::sync::LazyLock;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Level up",
        desc: "Gold gathers at the feet and bursts up as a pillar of light round the hero; rings climb it, LEVEL UP! drops in letter by letter, a shine sweeps it, sparkles twinkle.",
        tags: &["ui", "level", "reward", "text", "light", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a1405", "#5c3008", "#9a5a0e", "#d48e18", "#f5b92c", "#ffde5e", "#fff4bc", "#ffffff"],
            "text": "LEVEL UP!",
            "width": 12,
            "height": 100,
            "ring_gap": 0.16,
            "gather": 420,
            "lines": 22,
            "sparks": 26,
            "stars": 16,
            "sats": 8,
            "twinkle": 0.13,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "width", label: "Pillar width", group: "Pillar", help: "Half-width of the pillar of light, in pixels.", kind: ControlKind::Num { min: 6.0, max: 16.0, step: 1.0 } },
            Control { key: "height", label: "Pillar height", group: "Pillar", help: "How high the pillar shoots, in pixels.", kind: ControlKind::Num { min: 60.0, max: 110.0, step: 5.0 } },
            Control { key: "ring_gap", label: "Ring spacing", group: "Pillar", help: "Seconds between rings climbing the pillar.", kind: ControlKind::Num { min: 0.08, max: 0.4, step: 0.02 } },
            Control { key: "gather", label: "Gathering streaks", group: "Release", help: "Streaks per second rushing in before the burst.", kind: ControlKind::Num { min: 0.0, max: 800.0, step: 20.0 } },
            Control { key: "lines", label: "Speed lines", group: "Release", help: "Lines flung out from the hero on release.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "sparks", label: "Burst sparks", group: "Release", help: "Sparks shot up with the pillar.", kind: ControlKind::Count { min: 1, max: 50 } },
            Control { key: "stars", label: "Burst stars", group: "Release", help: "Stars lifting off in the burst.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control { key: "sats", label: "Title sparkles", group: "Sparkles", help: "Sparkles popping round the title.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "twinkle", label: "Twinkles", group: "Sparkles", help: "Chance per frame of a twinkle while the title holds.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.01 } },
            Control { key: "palette", label: "Gold colours", group: "Colour", help: "Light, title and sparkle ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let coil = pose! { turn: 0.9, crouch: 7, lean: 2, fx: -6, fy: -13, bx: 7, by: -13, ffx: -5, fbx: 6 };
    let leap = pose! { turn: 1.1, y: -16, crouch: -1, fx: -6, fy: -45, bx: 7, by: -44, ffx: -2, ffy: -8, fbx: 5, fby: -3, toeB: true };
    let pump = pose! { turn: 0.9, crouch: 0, fx: -6, fy: -45, bx: 9, by: -15, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        follow: Some(0.0),
        poses: Some(vec![
            key(-0.3, READY.clone()),
            key(0.28, coil.clone()),
            key_how(0.3, leap.clone(), "snap"),
            key(0.46, pose! { ..leap, y: -19 }),
            key_how(0.72, pose! { ..leap, y: 0, ffy: -4, fby: -4 }, "in"),
            key_how(0.74, pose! { ..coil, crouch: 5 }, "snap"),
            key_how(0.95, pump.clone(), "out"),
            key(1.2, pose! { ..pump, crouch: 1, fy: -43 }),
            key(1.45, pump.clone()),
            key(2.3, pose! { ..pump, fy: -41 }),
            key(2.8, READY.clone()),
            key(3.2, READY.clone()),
        ]),
        hits: vec![Hit { t: 0.28, stop: Some(0.05), shake: Some(0.14), amp: Some(2.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.3, x: 0.0, n: Some(7.0), dir: None, c: None }, Dust { t: 0.74, x: 0.0, n: Some(6.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

const DUR: f64 = 3.2;
// release, pillar lifts off, pillar gone, pillar height, text top, first letter, stagger, shine, letters pop
const REL: f64 = 0.28;
const RET: f64 = 1.02;
const GONE: f64 = 1.34;
const TY: f64 = -68.0;
const DROP: f64 = 0.5;
const STAG: f64 = 0.05;
const LANDED: f64 = 1.06;
const SHINE: f64 = 1.24;
const EXIT: f64 = 2.3;
const BASE: f64 = TY + 14.0;
// what reaches: the pillar (overshoot, noise, glow width per half and pad; glow strength; core glow), the plate
// (size, spread, thickness, glow size and strength and y), the ring squash, the gather ring (start, growth), the halo
// rings (y, rise, width factor, pad, shrink, squash), the title's letters (size, fall stretch, squash, hop stretch,
// pop, hop lift; drop from; mid height), the rays (ellipse, push, lengths), the gathering streaks, the burst's
// lights, speed lines, sparks and stars, the streaks beside the pillar, the embers, the hero's motes, the twinkles,
// a landing letter's light and stars and the burst of a popping one, the feet's sparkle, the release flare, the
// shine's glow, the title's glow, the glint and the sparkles round the title
const PILLAR: [f64; 4] = [0.4, 0.9, 1.6, 6.0];
const GLOW_K: [f64; 2] = [0.2, 0.06];
const PILLAR_CORE: [f64; 2] = [5.0, 0.18];
const PLATE: [f64; 6] = [9.0, 9.0, 2.2, 2.2, 0.35, -1.0];
const RING_Y: f64 = 0.2;
const GATHER_RING: [f64; 3] = [4.0, 52.0, 1.5];
const HALO: [f64; 6] = [-2.0, 72.0, 1.45, 4.0, 0.4, 0.3];
const LET: [f64; 6] = [2.0, 2.3, 0.22, 0.15, 0.3, 3.0];
const LET_DROP: f64 = 18.0;
const LET_MID: f64 = 7.0;
const RAYS: [f64; 7] = [52.0, 12.0, 2.0, 15.0, 7.0, 7.0, 4.0];
const RUSH: [f64; 8] = [70.0, 0.1, 64.0, 0.85, 20.0, 9.0, 44.0, 9.0];
const RUSH_GLOW: [f64; 2] = [4.0, 0.25];
const GATHER_STARS: [f64; 5] = [30.0, 3.0, 30.0, 0.5, 0.6];
const BURST_LIGHTS: [[f64; 3]; 2] = [[-24.0, 90.0, 0.6], [-8.0, 40.0, 0.6]];
const LINES: [f64; 8] = [460.0, 6.0, -18.0, 8.0, 0.8, 0.2, 104.0, 78.0];
const SPARKS: [f64; 5] = [1.3, 290.0, 5.0, 0.8, -2.0];
const STARS: [f64; 6] = [10.0, 36.0, 30.0, 60.0, 1.3, 2.6];
const STREAKS: [f64; 5] = [60.0, 260.0, 1.6, 0.32, 96.0];
const EMBERS: [f64; 6] = [20.0, 30.0, 15.0, 55.0, 1.6, 2.0];
const HERO: [f64; 4] = [8.0, 34.0, 1.1, 1.5];
const TWINKLES: [f64; 9] = [58.0, 16.0, 20.0, 44.0, 6.0, 6.0, 14.0, 0.8, 2.4];
const LAND: [f64; 6] = [18.0, 0.55, 40.0, 25.0, 0.45, 1.2];
const LET_BURST: [f64; 6] = [55.0, 4.0, 3.0, 0.6, 2.0, 15.0];
const FEET: [f64; 3] = [-2.0, 4.0, 0.4];
const FLARE: [f64; 5] = [-4.0, 28.0, -16.0, 48.0, 0.3];
const SHINE_GLOW: [f64; 3] = [8.4, 9.0, 0.3];
const TITLE_GLOW: [f64; 3] = [50.0, 0.22, 0.3];
const GLINT: [f64; 3] = [-2.0, 1.0, 7.0];
const SATS: [f64; 4] = [60.0, 18.0, 14.0, 6.0];

// strands of light streaming up the pillar in dashes: where across it, how fast, dash period and length
struct Strand {
    x: f64,
    sp: f64,
    per: f64,
    duty: f64,
    ph: f64,
    lvl: usize,
    end: f64,
}
static STRANDS: LazyLock<Vec<Strand>> = LazyLock::new(|| {
    (0..9)
        .map(|i| Strand {
            x: (i as f64 / 8.0 - 0.5) * 1.5 + (rand!(i, 1) - 0.5) * 0.16,
            sp: 170.0 + rand!(i, 2) * 170.0,
            per: 10.0 + rand!(i, 3) * 16.0,
            duty: 0.3 + rand!(i, 4) * 0.35,
            ph: rand!(i, 5),
            lvl: if rand!(i, 6) < 0.35 { 1 } else { 2 },
            end: 0.5 + rand!(i, 7) * 0.42,
        })
        .collect()
});

// half-width of the pillar at time t
fn width_at(t: f64, w0: f64) -> f64 {
    if t < REL {
        0.0
    } else {
        w0 * (1.0 + PILLAR[0] * js::exp(-(t - REL) * 10.0)) * (1.0 - 0.82 * smooth(RET - 0.12, RET + 0.16, t))
    }
}

// the pillar: shoots up from the feet (one white-hot frame), then stands as light, not paint
fn column(p: &mut Painter, c: &[u32], t: f64, height: f64, w0: f64) {
    let a = t - REL;
    if a < 0.0 || t > GONE {
        return;
    }
    let top = -height * ease::out_expo(clamp01(a / 0.12));
    let bot = -height * ease::in_cubic(seg(t, RET, GONE));
    let w = width_at(t, w0);
    let k = 1.0 - smooth(RET, GONE, t);
    p.glow_line(0.0, top, 0.0, js::min(bot, -34.0), w * PILLAR[2] + PILLAR[3], c[5], GLOW_K[0] * k + GLOW_K[1]);
    p.glow_line(0.0, top, 0.0, js::min(bot, -40.0), PILLAR_CORE[0], WHITE, PILLAR_CORE[1] * k);
    if a < 0.04 {
        let mut y = top.floor();
        while y < bot {
            let wr = w * 0.55 * (1.0 - 0.3 * (-y / height));
            let mut x = (-wr).floor();
            while x <= wr.ceil() {
                p.dot(x, y, if (x + 0.5).abs() < wr - 1.5 { WHITE } else { c[6] }, clamp01((y + height) / 20.0) * 1.5);
                x += 1.0;
            }
            y += 1.0;
        }
        return;
    }
    let mut y = top.ceil();
    while y < bot.ceil() {
        let h = -y / height;
        let fade = clamp01((y + height) / 16.0) * (if t < RET { 1.0 } else { clamp01((bot - y) / 10.0) });
        let head = y - top < 3.0 && a < 0.16;
        let wr = w * (1.0 - 0.3 * h) + PILLAR[1] * noise2(y * 0.2, t * 12.0, 3.0);
        for s in [-1.0, 1.0] {
            let run = fract(y * 0.06 + t * 3.4 + (if s > 0.0 { 0.5 } else { 0.0 })) < 0.78;
            let xw = s * wr;
            p.dot(xw, y, if head { WHITE } else if run { c[6] } else { c[5] }, fade * 1.4);
            p.dot(xw + s, y, c[4], fade * (if run { 0.5 } else { 0.25 }));
            if run {
                p.dot(xw - s, y, c[5], fade * 1.2);
            }
        }
        p.dot(0.0, y, WHITE, fade * 1.6);
        p.dot(-1.0, y, if noise2(y * 0.3, t * 14.0, 5.0) > -0.2 { WHITE } else { c[6] }, fade * 1.3);
        if noise2(y * 0.25, t * 9.0, 8.0) > 0.25 {
            p.dot(1.0, y, c[6], fade * 1.2);
        }
        for st in STRANDS.iter() {
            if h > st.end {
                continue;
            }
            let ph = fract((y + t * st.sp) / st.per + st.ph);
            if ph > st.duty {
                continue;
            }
            let u = ph / st.duty;
            p.px(st.x * wr, y, if head || u < 0.2 { WHITE } else if u < 0.65 { c[7 - st.lvl] } else { c[6 - st.lvl] });
        }
        y += 1.0;
    }
}

// the plate of light the pillar stands on
fn plate(p: &mut Painter, c: &[u32], t: f64, k: f64) {
    if k <= 0.02 {
        return;
    }
    let rx = PLATE[0] + PLATE[1] * k + js::sin(t * 9.0);
    let ry = PLATE[2];
    p.shade(-rx, -ry, rx, ry, |x, y, o| {
        let dx = x / rx;
        let dy = y / ry;
        let d = (dx * dx + dy * dy).sqrt();
        if d > 1.0 {
            return 0;
        }
        let u = d / js::max(0.05, k);
        o.c = if u < 0.3 { WHITE } else if u < 0.55 { c[6] } else if u < 0.8 { c[5] } else { c[4] };
        o.a = if d < 0.6 * k { 1.0 } else { k * (1.0 - d) * 2.2 };
        0
    });
    p.glow(0.0, PLATE[5], rx * PLATE[3], c[4], PLATE[4] * k);
}

// a burst of rays above and below the title
fn rays(p: &mut Painter, c: &[u32], t: f64, k: f64, cx: f64, cy: f64) {
    if k <= 0.02 {
        return;
    }
    for i in 0..20 {
        let an = (i as f64 / 20.0) * TAU + 0.08;
        let ca = js::cos(an);
        let sa = js::sin(an);
        let long = i % 2 == 0;
        if sa.abs() < 0.4 {
            continue;
        }
        let r0 = 1.0 / (js::pow(ca / RAYS[0], 2.0) + js::pow(sa / RAYS[1], 2.0)).sqrt() + RAYS[2] * k;
        let len = (if long { RAYS[3] + RAYS[4] * rand!(i, 9) } else { RAYS[5] + RAYS[6] * rand!(i, 8) }) * k;
        if len < 1.0 {
            continue;
        }
        let sh = 0.75 + 0.25 * js::sin(t * 7.0 + i as f64 * 2.1);
        let x0 = cx + ca * r0;
        let y0 = cy + sa * r0;
        p.line(
            x0,
            y0,
            x0 + ca * len,
            y0 + sa * len,
            |u: f64| if u < 0.3 { c[7] } else if u < 0.6 { c[6] } else { c[5] },
            |u: f64| sh * (if u < 0.55 { 1.3 } else { (1.3 * (1.0 - u)) / 0.45 }),
        );
    }
}

struct Let {
    g: &'static Glyph,
    w: f64,
    cx: f64,
    born: f64,
    pop: f64,
    off: f64,
    v: f64,
    sq: f64,
    flash: f64,
    on: bool,
    landed: bool,
    rest: bool,
    burst: bool,
}

struct Sat {
    x: f64,
    y: f64,
    t0: f64,
    dur: f64,
    l: f64,
}

struct Rush {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    len: f64,
    c: u32,
    back: bool,
}

struct LevelUp {
    c: Vec<u32>,
    r: Rng,
    a: Option<Actor>,
    shadow: u32,
    ps: Particles,
    lights: Lights,
    x0: f64,
    right: f64,
    lets: Vec<Let>,
    sats: Vec<Sat>,
    halos: Vec<f64>,
    t: f64,
    released: bool,
    next_halo: f64,
    gather: f64,
    rush: Vec<Rush>,
    width: f64,
    height: f64,
    ring_gap: f64,
    gather_rate: f64,
    lines: usize,
    sparks: usize,
    stars: usize,
    twinkle: f64,
}

// the pillar and its glow, plate and rings; the title by its text; the rays (which are fixed); the gathering
// streaks, speed lines and every particle group at their widest; every light and flare; the hero's box
fn extent(o: &Opts) -> Extent {
    let (w0, height) = (o.num("width"), o.num("height"));
    let word = spell(&o.text("text"), "big");
    let (x0, right) = (-word.w, -word.w + word.w * LET[0]);
    let wmax = w0 * (1.0 + PILLAR[0]);
    let half = wmax + PILLAR[1] + 1.0;
    let glow = glow_radius(wmax * PILLAR[2] + PILLAR[3], GLOW_K[0] + GLOW_K[1]);
    let mut e = rect([-half, half], [-height, 0.0]).grow(1.0).union(rect([0.0; 2], [-height, -34.0]).plus(reach(0.0, 0.0, glow)));
    let plate = PLATE[0] + PLATE[1] + 1.0;
    e = e.union(rect([-plate, plate], [-PLATE[2], PLATE[2]]).grow(1.0)).union(glow_reach(0.0, PLATE[5], plate * PLATE[3], PLATE[4]));
    let ring = |r: f64| ellipse_reach(0.0, 0.0, r, r * RING_Y);
    e = e.union(ring(GATHER_RING[0] + GATHER_RING[1]));
    for (_, r1, _) in HALF_RINGS {
        e = e.union(ring(5.0 + r1));
    }
    let mut h0 = REL + 0.03;
    while h0 < RET - 0.1 {
        for j in 0..=64 {
            let k = j as f64 / 64.0;
            let r = (width_at(h0 + k * 0.6, w0) * HALO[2] + HALO[3]) * (1.0 - HALO[4] * k);
            e = e.union(ellipse_reach(0.0, HALO[0] - HALO[1] * ease::out_quad(k), r, r * HALO[5]));
        }
        h0 += o.num("ring_gap");
    }
    // the title: every letter at its biggest, dropped from its highest, hopped and squashed; the shine's glow and the sparkles
    let letter = word.letters.iter().map(|l| l.w).fold(0.0, f64::max);
    let (mw, sy) = (letter * LET[4], LET[1].max(LET[0] * (1.0 + LET[3])).max(LET[0] * (1.0 + LET[4])));
    let lo = BASE - LET_DROP - 7.0 * sy - LET[5];
    e = e.union(word_reach([x0 - mw, right + mw], [lo, BASE], 1.0, 0.0));
    e = e.union(rect([x0, right + SHINE_GLOW[0]], [TY, BASE]).plus(reach(0.0, 0.0, glow_radius(SHINE_GLOW[1], SHINE_GLOW[2]))));
    e = e.union(glow_reach(0.0, TY + LET_MID, TITLE_GLOW[0], TITLE_GLOW[1] + TITLE_GLOW[2]));
    let arm = |a: f64, k: f64| glow_radius(4.0 + 2.0 * a.round(), k);
    e = e.union(rect([x0, right], [BASE - LET_MID; 2]).plus(reach(0.0, 0.0, arm(6.0, 0.5))));
    e = e.union(reach(right + GLINT[0], TY + GLINT[1], arm(GLINT[2], 0.6)));
    e = e.union(rect([-SATS[0], SATS[0]], [TY + LET_MID - SATS[1], TY + LET_MID + SATS[1]]).plus(reach(0.0, 0.0, arm(SATS[3], 0.5))));
    // the rays: twenty fixed lines at full length
    for i in 0..20 {
        let an = (i as f64 / 20.0) * TAU + 0.08;
        let (ca, sa) = (js::cos(an), js::sin(an));
        if sa.abs() < 0.4 {
            continue;
        }
        let r0 = 1.0 / (js::pow(ca / RAYS[0], 2.0) + js::pow(sa / RAYS[1], 2.0)).sqrt() + RAYS[2];
        let len = if i % 2 == 0 { RAYS[3] + RAYS[4] * rand!(i, 9) } else { RAYS[5] + RAYS[6] * rand!(i, 8) };
        for d in [r0, r0 + len] {
            e = e.union(Extent::point(ca * d, TY + LET_MID + sa * d).grow(2.0));
        }
    }
    // the gathering streaks: from the floor, round the body and up the hero, a tail of up to RUSH[5] behind
    let drop = RUSH[4] + RUSH[2] * RUSH[3];
    e = e.union(rect([-RUSH[0], RUSH[0]], [-drop, -1.0]).grow(RUSH[5] + 1.0 + glow_radius(RUSH_GLOW[0], RUSH_GLOW[1])));
    let up = [-RUSH[6], -1.0];
    e = e.union(rect([-RUSH[7], RUSH[7]], up).grow(RUSH[5] + 1.0));
    e = e.union(twinkle(&Fly::over([-GATHER_STARS[0], GATHER_STARS[0]], [-GATHER_STARS[1], 0.0], [0.0; 2], [-GATHER_STARS[2], -10.0], GATHER_STARS[3]), GATHER_STARS[4]));
    for [ly, lr, lk] in BURST_LIGHTS {
        e = e.union(glow_reach(0.0, ly, lr, lk));
    }
    e = e.union(mote(&Fly::over([-(LINES[1] + LINES[7]), LINES[1] + LINES[7]], [-LINES[6], 0.0], [-LINES[0], LINES[0]], [-LINES[0], LINES[0]], 0.0), 1.0));
    let mid = -PI / 2.0;
    e = e.union(spark(&Fly::over([-SPARKS[2], SPARKS[2]], [SPARKS[4]; 2], [0.0; 2], [0.0; 2], SPARKS[3]).polar([mid - SPARKS[0], mid + SPARKS[0]], [120.0, SPARKS[1]]), 0.0));
    e = e.union(twinkle(&Fly::over([-STARS[0], STARS[0]], [-STARS[1], -4.0], [-STARS[2], STARS[2]], [-STARS[3], -15.0], STARS[4]), STARS[5]));
    let beside = wmax * STREAKS[2];
    e = e.union(mote(&Fly::over([-beside, beside], [-STREAKS[4], -4.0], [0.0; 2], [-STREAKS[1]; 2], 0.0), 1.0));
    e = e.union(ember(&Fly::over([-EMBERS[0], EMBERS[0]], [-EMBERS[1], -1.0], [-EMBERS[2], EMBERS[2]], [-EMBERS[3], -20.0], EMBERS[4]), EMBERS[5]));
    if let Some(a) = o.actor() {
        let b = actor_box(a);
        e = e.union(b).union(twinkle(&Fly::over([a.x, a.x + a.w], [a.y, a.y + a.h], [-HERO[0], HERO[0]], [-HERO[1], -14.0], HERO[2]), HERO[3]));
    }
    e = e.union(twinkle(&Fly::over([-TWINKLES[0], TWINKLES[0]], [TY + LET_MID - TWINKLES[1], TY + LET_MID + TWINKLES[1]], [-TWINKLES[5], TWINKLES[5]], [-TWINKLES[6], -4.0], TWINKLES[7]), TWINKLES[8]));
    e = e.union(twinkle(&Fly::over([-TWINKLES[2], TWINKLES[2]], [-TWINKLES[3], -TWINKLES[4]], [-TWINKLES[5], TWINKLES[5]], [-TWINKLES[6], -4.0], TWINKLES[7]), TWINKLES[8]));
    e = e.union(rect([x0, right], [BASE - LET_MID; 2]).plus(reach(0.0, 0.0, glow_radius(LAND[0], LAND[1]))));
    let pop = Fly::over([x0, right], [BASE - 3.0, BASE], [-LAND[2], LAND[2]], [-LAND[3], -5.0], LAND[4]);
    e = e.union(twinkle(&pop, LAND[5]));
    let burst = Fly::over([x0 - LET_BURST[2], right + LET_BURST[2]], [BASE - LET_MID - LET_BURST[1]; 2], [0.0; 2], [0.0; 2], LET_BURST[3]).y(0.0, 2.0 * LET_BURST[1]);
    e = e.union(skewed(burst, [0.0, TAU], [20.0, LET_BURST[0]], 1.0, 1.0, LET_BURST[5], |f| twinkle(f, LET_BURST[4])));
    let beat = 1.0 + FEET[2];
    e = e.union(reach(0.0, FEET[0], 4.0 + 2.0 * ((1.0 + FEET[1]) * beat).round() + 0.5));
    e.union(reach(0.0, FLARE[0], FLARE[1] + 1.0)).union(glow_reach(0.0, FLARE[2], FLARE[3], FLARE[4]))
}

// every particle is gone by the end
#[allow(clippy::too_many_arguments)]
fn spawn(ps: &mut Particles, t: f64, k: u8, x: f64, y: f64, vx: f64, vy: f64, life: f64, col: u32, size: f64, delay: f64, flag: u32) {
    ps.spawn(k, x, y, vx, vy, js::min(life, DUR - 0.05 - t), col, size, delay, flag);
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let shadow = scale(c[0], 0.5);
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![c[7], c[6], c[5], c[3]]),
        ..Default::default()
    });
    let word = spell(&o.text("text"), "big");
    let x0 = -word.w;
    let lets = word
        .letters
        .iter()
        .filter_map(|l| l.g.map(|g| (g, l)))
        .enumerate()
        .map(|(i, (g, l))| Let {
            g,
            w: l.w,
            cx: x0 + (l.x + l.w / 2.0) * LET[0],
            born: DROP + i as f64 * STAG,
            pop: EXIT + i as f64 * 0.04,
            off: -LET_DROP,
            v: 60.0,
            sq: 0.0,
            flash: 0.0,
            on: false,
            landed: false,
            rest: false,
            burst: false,
        })
        .collect();
    let right = x0 + word.w * LET[0];
    // sparkles that pop round the title one after another
    let sats = (0..o.num("sats") as usize)
        .map(|i| {
            let s = if i % 2 != 0 { 1.0 } else { -1.0 };
            let x = s * r.range(20.0, SATS[0]);
            let y = TY + 7.0 + (if x.abs() < 50.0 { r.sign() * r.range(11.0, SATS[1]) } else { r.range(-SATS[2], SATS[2]) });
            let t0 = SHINE - 0.1 + i as f64 * 0.13 + r.range(0.0, 0.05);
            let dur = r.range(0.32, 0.5);
            Sat { x, y, t0, dur, l: r.range(3.0, SATS[3]) }
        })
        .collect();
    Box::new(LevelUp {
        c,
        r,
        a: o.actor().cloned(),
        shadow,
        ps,
        lights: Lights::new(),
        x0,
        right,
        lets,
        sats,
        halos: Vec::new(),
        t: 0.0,
        released: false,
        next_halo: REL + 0.03,
        gather: 0.0,
        rush: Vec::new(),
        width: o.num("width"),
        height: o.num("height"),
        ring_gap: o.num("ring_gap"),
        gather_rate: o.num("gather"),
        lines: o.num("lines") as usize,
        sparks: o.num("sparks") as usize,
        stars: o.num("stars") as usize,
        twinkle: o.num("twinkle"),
    })
}

impl LevelUp {
    // a gathering streak: a gold tail and a white head, running straight in
    fn draw_rush(&self, p: &mut Painter, back: bool) {
        let c = &self.c;
        for m in &self.rush {
            if m.back != back {
                continue;
            }
            let sp = js::hypot(m.vx, m.vy);
            let ux = m.vx / sp;
            let uy = m.vy / sp;
            let l = m.len;
            p.line(m.x - ux * l, m.y - uy * l, m.x - ux * l * 0.4, m.y - uy * l * 0.4, m.c, 1.0);
            p.line(m.x - ux * l * 0.35, m.y - uy * l * 0.35, m.x, m.y, WHITE, 1.0);
            p.glow(m.x, m.y, RUSH_GLOW[0], c[5], RUSH_GLOW[1]);
        }
    }
}

const HALF_RINGS: [(f64, f64, f64); 2] = [(0.0, 72.0, 4.0), (0.08, 46.0, 2.5)];

impl Sim for LevelUp {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        let t = self.t;
        // the gathering: streaks pour in along the floor to the feet and in from all round to the body, and in the
        // last beat run up the hero from the feet; the late ones are swallowed by the burst
        self.gather += if t < REL { dt * self.gather_rate } else { 0.0 };
        while self.gather >= 1.0 {
            self.gather -= 1.0;
            let kind = r.next();
            let sp = r.range(140.0, 250.0) * (1.0 + t * 2.0);
            let (x, y, tx, ty);
            if kind < 0.42 {
                let an = r.range(0.0, TAU);
                let d = r.range(22.0, RUSH[0]);
                x = js::cos(an) * d;
                y = -1.0 - js::sin(an).abs() * d * RUSH[1];
                tx = js::cos(an) * 3.0;
                ty = -1.0;
            } else if kind < 0.84 {
                let an = r.range(0.0, TAU);
                let d = r.range(34.0, RUSH[2]);
                x = js::cos(an) * d;
                y = js::min(-3.0, -RUSH[4] + js::sin(an) * d * RUSH[3]);
                tx = js::cos(an) * 11.0;
                ty = -RUSH[4] + js::sin(an) * 14.0;
            } else {
                if t < REL * 0.4 {
                    continue;
                }
                x = r.range(-RUSH[7], RUSH[7]);
                y = -1.0;
                tx = x * 0.7;
                ty = -r.range(26.0, RUSH[6]);
            }
            let dx = tx - x;
            let dy = ty - y;
            let hl = js::hypot(dx, dy);
            let l = if hl == 0.0 || hl.is_nan() { 1.0 } else { hl };
            let life = js::min(l / sp, REL + 0.06 - t);
            let len = r.range(5.0, RUSH[5]);
            let col = if r.chance(0.45) { c[6] } else { c[5] };
            let back = kind > 0.84 && r.chance(0.5);
            self.rush.push(Rush { x, y, vx: (dx / l) * sp, vy: (dy / l) * sp, life, len, c: col, back });
        }
        let mut i = self.rush.len();
        while i > 0 {
            i -= 1;
            let m = &mut self.rush[i];
            m.life -= dt;
            if m.life <= 0.0 {
                self.rush.remove(i);
            } else {
                m.x += m.vx * dt;
                m.y += m.vy * dt;
            }
        }
        let ps = &mut self.ps;
        if t < REL && r.chance(0.12) {
            let x = r.range(-GATHER_STARS[0], GATHER_STARS[0]);
            let y = -r.range(0.0, GATHER_STARS[1]);
            let vy = -r.range(10.0, GATHER_STARS[2]);
            let life = r.range(0.3, GATHER_STARS[3]);
            spawn(ps, t, P::STAR, x, y, 0.0, vy, life, c[6], GATHER_STARS[4], 0.0, 0);
        }
        if !self.released && t >= REL {
            self.released = true;
            self.lights.add(0.0, BURST_LIGHTS[0][0], BURST_LIGHTS[0][1], c[5], BURST_LIGHTS[0][2], 0.7);
            self.lights.add(0.0, BURST_LIGHTS[1][0], BURST_LIGHTS[1][1], WHITE, BURST_LIGHTS[1][2], 0.12);
            // speed lines flung out from the hero
            for i in 0..self.lines {
                let an = (i as f64 / self.lines as f64) * TAU + r.range(-0.12, 0.12);
                let sp = r.range(260.0, LINES[0]);
                let y0 = LINES[2] + js::sin(an) * LINES[3];
                let vy = js::sin(an) * sp * LINES[4];
                let life = js::min_n(&[
                    r.range(0.1, LINES[5]),
                    if vy > 0.0 {
                        -y0 / vy
                    } else if vy < 0.0 {
                        (y0 + LINES[6]) / -vy
                    } else {
                        1.0
                    },
                    LINES[7] / (js::cos(an) * sp).abs(),
                ]);
                let col = if r.chance(0.4) { c[7] } else { c[6] };
                spawn(ps, t, P::MOTE, js::cos(an) * LINES[1], y0, js::cos(an) * sp, vy, life, col, 1.0, 0.0, if an > 0.3 && an < PI - 0.3 { PF::BACK } else { 0 });
            }
            for _ in 0..self.sparks {
                let an = -PI / 2.0 + r.range(-SPARKS[0], SPARKS[0]);
                let sp = r.range(120.0, SPARKS[1]);
                let x = r.range(-SPARKS[2], SPARKS[2]);
                let life = r.range(0.35, SPARKS[3]);
                spawn(ps, t, P::SPARK, x, SPARKS[4], js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.stars {
                let x = r.range(-STARS[0], STARS[0]);
                let y = r.range(-STARS[1], -4.0);
                let vx = r.range(-STARS[2], STARS[2]);
                let vy = -r.range(15.0, STARS[3]);
                let life = r.range(0.6, STARS[4]);
                let col = r.pick(&[c[7], c[6], c[5]]);
                let size = if r.chance(0.35) { r.range(1.5, STARS[5]) } else { r.range(0.4, 0.9) };
                let flag = if r.chance(0.4) { PF::BACK } else { 0 };
                spawn(ps, t, P::STAR, x, y, vx, vy, life, col, size, 0.0, flag);
            }
        }
        let w = width_at(t, self.width);
        if t >= self.next_halo && t < RET - 0.1 {
            self.halos.push(t);
            self.next_halo += self.ring_gap;
        }
        // streaks race up beside the pillar
        if t > REL && t < RET + 0.1 && r.chance(0.5) {
            let s = r.sign();
            let y = r.range(-4.0, -STREAKS[0]);
            let vy = -r.range(140.0, STREAKS[1]);
            let x = s * r.range(0.75, STREAKS[2]) * w;
            let life = js::min(r.range(0.16, STREAKS[3]), (y + STREAKS[4]) / -vy);
            let col = if r.chance(0.5) { c[7] } else { c[6] };
            let size = r.range(0.6, 1.0);
            let flag = if r.chance(0.5) { PF::BACK } else { 0 };
            spawn(ps, t, P::MOTE, x, y, 0.0, vy, life, col, size, 0.0, flag);
        }
        // motes rise from the floor while the light lasts
        if t > REL && t < 2.4 && r.chance(0.14 * (1.0 - seg(t, 1.6, 2.4))) {
            let x = r.range(-EMBERS[0], EMBERS[0]);
            let y = -r.range(1.0, EMBERS[1]);
            let vx = r.range(-EMBERS[2], EMBERS[2]);
            let vy = -r.range(20.0, EMBERS[3]);
            let life = r.range(0.8, EMBERS[4]);
            let size = r.range(1.0, EMBERS[5]);
            let flag = if r.chance(0.4) { PF::BACK } else { 0 };
            spawn(ps, t, P::EMBER, x, y, vx, vy, life, c[5], size, 0.0, flag);
        }
        // gold motes lift off the hero while the light lasts
        if let Some(a) = &self.a {
            if t > REL + 0.1 && t < 2.2 && r.chance(0.09) {
                let m = &*a.mask;
                for _ in 0..12 {
                    let i = r.int(0.0, m.w as f64 - 1.0);
                    let j = r.int(0.0, m.h as f64 - 1.0);
                    if m.data[j as usize * m.w + i as usize] == 0 {
                        continue;
                    }
                    let vx = r.range(-HERO[0], HERO[0]);
                    let vy = -r.range(14.0, HERO[1]);
                    let life = r.range(0.6, HERO[2]);
                    let col = r.pick(&[c[7], c[6], c[5]]);
                    let size = if r.chance(0.2) { HERO[3] } else { 0.6 };
                    let flag = if r.chance(0.5) { PF::BACK } else { 0 };
                    spawn(ps, t, P::STAR, a.x + i + 0.5, a.y + j + 0.5, vx, vy, life, col, size, 0.0, flag);
                    break;
                }
            }
        }
        // twinkles round the title and the hero while it holds
        if t > 1.0 && t < 2.5 && r.chance(self.twinkle) {
            let up = r.chance(0.6);
            let x = if up { r.range(-TWINKLES[0], TWINKLES[0]) } else { r.range(-TWINKLES[2], TWINKLES[2]) };
            let y = if up { TY + 7.0 + r.range(-TWINKLES[1], TWINKLES[1]) } else { r.range(-TWINKLES[3], -TWINKLES[4]) };
            let vx = r.range(-TWINKLES[5], TWINKLES[5]);
            let vy = -r.range(4.0, TWINKLES[6]);
            let life = r.range(0.4, TWINKLES[7]);
            let col = r.pick(&[c[7], c[6], c[6], c[5]]);
            let size = if r.chance(0.3) { r.range(1.5, TWINKLES[8]) } else { 0.6 };
            let flag = if r.chance(0.3) { PF::BACK } else { 0 };
            spawn(ps, t, P::STAR, x, y, vx, vy, life, col, size, 0.0, flag);
        }
        // the letters drop in, bounce and settle; then pop away one by one
        for l in self.lets.iter_mut() {
            if t < l.born {
                continue;
            }
            l.on = true;
            if !l.rest {
                l.v += 1700.0 * dt;
                l.off += l.v * dt;
                if l.off >= 0.0 && l.v > 0.0 {
                    l.off = 0.0;
                    if l.v > 110.0 {
                        l.sq = 1.0;
                        if !l.landed {
                            l.landed = true;
                            l.flash = 1.0;
                            self.lights.add(l.cx, BASE - LET_MID, LAND[0], c[5], LAND[1], 0.25);
                            for s in [-1.0, 1.0] {
                                let y = BASE - r.range(0.0, 3.0);
                                let vx = s * r.range(15.0, LAND[2]);
                                let vy = -r.range(5.0, LAND[3]);
                                let life = r.range(0.25, LAND[4]);
                                let size = r.range(0.5, LAND[5]);
                                spawn(ps, t, P::STAR, l.cx + s * l.w, y, vx, vy, life, c[6], size, 0.0, 0);
                            }
                        }
                        l.v = -l.v * 0.3;
                    } else {
                        l.v = 0.0;
                        l.rest = true;
                    }
                }
            }
            l.sq = js::max(0.0, l.sq - dt / 0.1);
            l.flash = js::max(0.0, l.flash - dt / 0.12);
            if !l.burst && t >= l.pop + 0.06 {
                l.burst = true;
                for i in 0..3 {
                    let an = r.range(0.0, TAU);
                    let sp = r.range(20.0, LET_BURST[0]);
                    let x = l.cx + r.range(-LET_BURST[2], LET_BURST[2]);
                    let y = BASE - LET_MID + r.range(-LET_BURST[1], LET_BURST[1]);
                    let life = r.range(0.3, LET_BURST[3]);
                    let col = r.pick(&[c[7], c[6]]);
                    let size = if i != 0 { 0.6 } else { r.range(1.2, LET_BURST[4]) };
                    spawn(ps, t, P::STAR, x, y, js::cos(an) * sp, js::sin(an) * sp - LET_BURST[5], life, col, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        p.on(Layer::Base);
        rays(p, c, t, ease::out_expo(seg(t, LANDED, LANDED + 0.2)) * (1.0 - ease::in_quad(seg(t, EXIT - 0.15, EXIT + 0.1))), 0.0, TY + 7.0);
        p.on(Layer::Back);
        if t < REL {
            let k = seg(t, 0.02, REL);
            band(p, 0.0, 0.0, GATHER_RING[0] + GATHER_RING[1] * (1.0 - ease::in_quad(k)), RING_Y, GATHER_RING[2], k * 1.1, c, |g| js::sin(g) < 0.0, false);
        }
        for (d, r1, th) in HALF_RINGS {
            let k = (t - REL - d) / 0.55;
            if k > 0.0 && k < 1.0 {
                band(p, 0.0, 0.0, 5.0 + r1 * ease::out_cubic(k), RING_Y, js::max(1.0, th * (1.0 - k)), 1.15 - k, c, |g| js::sin(g) < 0.0, k < 0.15);
            }
        }
        for &h0 in &self.halos {
            let k = (t - h0) / 0.6;
            if k > 0.0 && k < 1.0 {
                band(p, 0.0, HALO[0] - HALO[1] * ease::out_quad(k), (width_at(t, self.width) * HALO[2] + HALO[3]) * (1.0 - HALO[4] * k), HALO[5], 1.5, (1.0 - k) * 1.4, c, |g| js::sin(g) < 0.0, k < 0.12);
            }
        }
        p.on(Layer::Base);
        column(p, c, t, self.height, self.width);
        p.on(Layer::Back);
        plate(p, c, t, if t < REL { 0.55 * seg(t, 0.05, REL) } else { 1.0 - smooth(RET - 0.1, GONE + 0.2, t) });
        self.ps.draw(p, Some(Pass::Back));
        self.draw_rush(p, true);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // near halves of the rings, in front of the hero
        if t < REL {
            let k = seg(t, 0.02, REL);
            band(p, 0.0, 0.0, GATHER_RING[0] + GATHER_RING[1] * (1.0 - ease::in_quad(k)), RING_Y, GATHER_RING[2], k * 1.1, c, |g| js::sin(g) >= 0.0, false);
        }
        for (d, r1, th) in HALF_RINGS {
            let k = (t - REL - d) / 0.55;
            if k > 0.0 && k < 1.0 {
                band(p, 0.0, 0.0, 5.0 + r1 * ease::out_cubic(k), RING_Y, js::max(1.0, th * (1.0 - k)), 1.15 - k, c, |g| js::sin(g) >= 0.0, k < 0.15);
            }
        }
        for &h0 in &self.halos {
            let k = (t - h0) / 0.6;
            if k > 0.0 && k < 1.0 {
                band(p, 0.0, HALO[0] - HALO[1] * ease::out_quad(k), (width_at(t, self.width) * HALO[2] + HALO[3]) * (1.0 - HALO[4] * k), HALO[5], 1.5, (1.0 - k) * 1.4, c, |g| js::sin(g) >= 0.0, k < 0.12);
            }
        }
        // the hero: warming as it gathers, flashed white on the release, then lit gold with a glowing edge
        let a = self.a.as_ref();
        let lit = smooth(REL - 0.02, REL + 0.04, t) * (1.0 - smooth(RET, 2.5, t));
        tint_actor(p, a, if t < REL { 0.0 } else if t < REL + 0.06 { 1.0 } else { js::exp(-(t - REL - 0.06) / 0.07) }, &[c[4], c[5], c[6]]);
        light_actor(p, a, c[5], 0.1 * seg(t, 0.05, REL) * (1.0 - lit) + 0.06 * lit, 0.6 * lit, t);
        halo_actor(p, a, c[5], 0.85 * lit * (1.0 - smooth(RET, GONE + 0.3, t)) + 0.3 * lit, t);
        // the spark gathering at the feet, then the flare of the release
        if t < REL {
            let k = seg(t, 0.05, REL);
            let beat = 1.0 + FEET[2] * js::exp(-js::pow(t - REL * 0.6, 2.0) / 0.001);
            sparkle(p, 0.0, FEET[0], (1.0 + FEET[1] * k * k) * beat, c[6], c[5], 0.3 + 0.4 * k);
        } else if t < REL + 0.22 {
            let a = (t - REL) / 0.22;
            flare(p, 0.0, FLARE[0], FLARE[1] * js::pow(1.0 - a, 1.5), 1.0 - a, c);
            p.glow(0.0, FLARE[2], FLARE[3], WHITE, FLARE[4] * (1.0 - a));
        }
        self.ps.draw(p, Some(Pass::Front));
        self.draw_rush(p, false);
        // the title
        let (x0, right) = (self.x0, self.right);
        let mut items = Vec::new();
        let done = (t - LANDED) / 0.12;
        for l in &self.lets {
            if !l.on {
                continue;
            }
            let (mut sx, mut sy, mut flash) = (LET[0], LET[0], l.flash);
            if !l.landed && l.v > 150.0 {
                sx = 1.8;
                sy = LET[1];
            }
            if l.sq > 0.0 {
                sx = LET[0] * (1.0 + LET[2] * l.sq);
                sy = LET[0] * (1.0 - LET[2] * l.sq);
            }
            let pu = (t - l.pop) / 0.07;
            let hop = seg(t, l.pop - 0.1, l.pop);
            if pu >= 1.0 {
                continue;
            }
            if hop > 0.0 && pu <= 0.0 {
                sx = LET[0] * (1.0 - 0.1 * hop);
                sy = LET[0] * (1.0 + LET[3] * hop);
            }
            if pu > 0.0 {
                sx = LET[0] * (1.0 + LET[4] * pu);
                sy = sx;
                flash = 1.0;
            }
            flash = js::max(flash, if done > 0.0 && done < 1.0 { 1.0 - done } else { 0.0 });
            let h = 7.0 * sy;
            let w = l.w * sx;
            items.push(WordItem { g: l.g, x: l.cx - w / 2.0, y: BASE + l.off - h - LET[5] * ease::out_quad(hop), sx, sy, a: clamp01((t - l.born) / 0.05), flash, slant: 0.0 });
        }
        let sh = seg(t, SHINE, SHINE + 0.34);
        let shine = if sh > 0.0 && sh < 1.0 { Some(x0 - 14.0 + (right - x0 + 30.0) * ease::in_out_sine(sh)) } else { None };
        draw_word(
            p,
            &items,
            &WordStyle {
                fill: vec![c[3], c[4], c[5], c[6]],
                edge: Some(WHITE),
                under: Some(c[2]),
                outline: c[0],
                shadow: self.shadow,
                shine,
                shine_y: Some(TY),
                glint: Some(c[6]),
                ..WordStyle::default()
            },
        );
        if let Some(shine) = shine {
            if shine > x0 && shine < right {
                p.glow_line(shine, TY, shine + SHINE_GLOW[0], BASE, SHINE_GLOW[1], c[6], SHINE_GLOW[2]);
            }
        }
        let hold = smooth(0.9, 1.2, t) * (1.0 - smooth(EXIT, EXIT + 0.4, t));
        if hold > 0.0 {
            p.glow(0.0, TY + 7.0, TITLE_GLOW[0], c[5], TITLE_GLOW[1] * hold + (if done > 0.0 && done < 1.0 { TITLE_GLOW[2] * (1.0 - done) } else { 0.0 }));
        }
        // each letter twinkles out where it popped
        for l in &self.lets {
            let u = (t - l.pop - 0.07) / 0.16;
            if u > 0.0 && u < 1.0 {
                sparkle(p, l.cx, BASE - LET_MID, 6.0 * (1.0 - u) * (1.0 - u), c[6], c[5], 0.5);
            }
        }
        // the glint where the shine leaves the word, and sparkles popping round it
        let g = (t - SHINE - 0.3) / 0.26;
        if g > 0.0 && g < 1.0 {
            sparkle(p, right + GLINT[0], TY + GLINT[1], GLINT[2] * js::sin(g * PI), c[6], c[5], 0.6);
        }
        for s in &self.sats {
            let u = (t - s.t0) / s.dur;
            if u > 0.0 && u < 1.0 {
                sparkle(p, s.x, s.y, s.l * js::pow(js::sin(u * PI), 0.7), c[6], c[5], 0.5);
            }
        }
        self.lights.draw(p);
    }
}
