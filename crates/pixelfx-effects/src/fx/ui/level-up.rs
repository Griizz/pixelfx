// The pillar's strands of light and the rings climbing it adapt Sprite Fusion's open-source holy light
// (https://www.spritefusion.com/pixel-art-vfx/holy-light), and the streaks rushing in its power-up
// (https://www.spritefusion.com/pixel-art-vfx/power-up), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, draw_word, halo_actor, light_actor, skewed, spell, tint_actor, word_reach, WordItem, WordStyle};
use pixelfx::core::bounds::{ellipse_reach, ember, halo_reach, mote, reach, rect, spark, twinkle, Fly};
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
            "pillar_glow": 1,
            "release_glow": 1,
            "sparkles_glow": 1,
            "title_glow": 1,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "width", label: "Pillar width", group: "Pillar", help: "Half-width of the pillar of light, in pixels.", kind: ControlKind::Num { min: 6.0, max: 16.0, step: 1.0 } },
            Control { key: "height", label: "Pillar height", group: "Pillar", help: "How high the pillar shoots, in pixels.", kind: ControlKind::Num { min: 60.0, max: 110.0, step: 5.0 } },
            Control { key: "ring_gap", label: "Ring spacing", group: "Pillar", help: "Seconds between rings climbing the pillar.", kind: ControlKind::Num { min: 0.08, max: 0.4, step: 0.02 } },
            Control::glow("pillar_glow", "Pillar"),
            Control { key: "gather", label: "Gathering streaks", group: "Release", help: "Streaks per second rushing in before the burst.", kind: ControlKind::Num { min: 0.0, max: 800.0, step: 20.0 } },
            Control { key: "lines", label: "Speed lines", group: "Release", help: "Lines flung out from the hero on release.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "sparks", label: "Burst sparks", group: "Release", help: "Sparks shot up with the pillar.", kind: ControlKind::Count { min: 1, max: 50 } },
            Control { key: "stars", label: "Burst stars", group: "Release", help: "Stars lifting off in the burst.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control::glow("release_glow", "Release"),
            Control { key: "sats", label: "Title sparkles", group: "Sparkles", help: "Sparkles popping round the title.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "twinkle", label: "Twinkles", group: "Sparkles", help: "Chance per frame of a twinkle while the title holds.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.01 } },
            Control::glow("sparkles_glow", "Sparkles"),
            Control::glow("title_glow", "Title"),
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
// what reaches: the pillar (overshoot, noise), the plate (size, spread, thickness), the ring squash, the gather ring (start, growth), the halo
// rings (y, rise, width factor, pad, shrink, squash), the title's letters (size, fall stretch, squash, hop stretch,
// pop, hop lift; drop from; mid height), the rays (ellipse, push, lengths), the gathering streaks, the burst's
// speed lines, sparks and stars, the streaks beside the pillar, the embers, the hero's motes, the twinkles,
// a landing letter's stars and the burst of a popping one, the feet's sparkle, the release flare, the glint and
// the sparkles round the title
const PILLAR: [f64; 2] = [0.4, 0.9];
const PLATE: [f64; 3] = [9.0, 9.0, 2.2];
const RING_Y: f64 = 0.2;
const GATHER_RING: [f64; 3] = [4.0, 52.0, 1.5];
const HALO: [f64; 6] = [-2.0, 72.0, 1.45, 4.0, 0.4, 0.3];
const LET: [f64; 6] = [2.0, 2.3, 0.22, 0.15, 0.3, 3.0];
const LET_DROP: f64 = 18.0;
const LET_MID: f64 = 7.0;
const RAYS: [f64; 7] = [52.0, 12.0, 2.0, 15.0, 7.0, 7.0, 4.0];
const RUSH: [f64; 8] = [70.0, 0.1, 64.0, 0.85, 20.0, 9.0, 44.0, 9.0];
const GATHER_STARS: [f64; 5] = [30.0, 3.0, 30.0, 0.5, 0.6];
const LINES: [f64; 8] = [460.0, 6.0, -18.0, 8.0, 0.8, 0.2, 104.0, 78.0];
const SPARKS: [f64; 5] = [1.3, 290.0, 5.0, 0.8, -2.0];
const STARS: [f64; 6] = [10.0, 36.0, 30.0, 60.0, 1.3, 2.6];
const STREAKS: [f64; 5] = [60.0, 260.0, 1.6, 0.32, 96.0];
const EMBERS: [f64; 6] = [20.0, 30.0, 15.0, 55.0, 1.6, 2.0];
const HERO: [f64; 4] = [8.0, 34.0, 1.1, 1.5];
const TWINKLES: [f64; 9] = [58.0, 16.0, 20.0, 44.0, 6.0, 6.0, 14.0, 0.8, 2.4];
const LAND: [f64; 4] = [40.0, 25.0, 0.45, 1.2];
const LET_BURST: [f64; 6] = [55.0, 4.0, 3.0, 0.6, 2.0, 15.0];
const FEET: [f64; 3] = [-2.0, 4.0, 0.4];
const FLARE: [f64; 2] = [-4.0, 28.0];
// the title glows this much more as its letters land
const TITLE_FLASH: f64 = 1.36;
const GLINT: [f64; 3] = [-2.0, 1.0, 7.0];
const SATS: [f64; 4] = [60.0, 18.0, 14.0, 6.0];
// the most pixels that sit within one block of the halo's cells: the pillar, a ring or the plate, the title, the
// gathering streaks, the flare, a sparkle, and a particle of each kind
const PILLAR_PX: f64 = 900.0;
const RING_PX: f64 = 100.0;
const TITLE_PX: f64 = 300.0;
const RUSH_PX: f64 = 60.0;
const FLARE_PX: f64 = 150.0;
const SPARKLE_PX: f64 = 40.0;
const SPARK_PX: f64 = 8.0;
const STAR_PX: f64 = 17.0;
const MOTE_PX: f64 = 3.0;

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
    pillar_ps: Particles,
    title_ps: Particles,
    sparkles_ps: Particles,
    pillar_glow: f64,
    release_glow: f64,
    title_glow: f64,
    sparkles_glow: f64,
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

// the pillar, plate and rings; the title by its text; the rays (which are fixed); the gathering streaks, speed
// lines and every particle group at their widest, each with its light; the flare; the hero's box
fn extent(o: &Opts) -> Extent {
    let (w0, height) = (o.num("width"), o.num("height"));
    let word = spell(&o.text("text"), "big");
    let (x0, right) = (-word.w, -word.w + word.w * LET[0]);
    let wmax = w0 * (1.0 + PILLAR[0]);
    let half = wmax + PILLAR[1] + 1.0;
    let (pg, rg, sg, tg) = (o.num("pillar_glow"), o.num("release_glow"), o.num("sparkles_glow"), o.num("title_glow"));
    // what is lit adds the light of its `px` emitting pixels at strength `k`
    let lit = |e: Extent, src: Extent, px: f64, k: f64| e.union(src).union(halo_reach(src, px, k));
    let mut e = Extent::ZERO;
    e = lit(e, rect([-half, half], [-height, 0.0]).grow(1.0), PILLAR_PX, pg);
    let plate = PLATE[0] + PLATE[1] + 1.0;
    e = lit(e, rect([-plate, plate], [-PLATE[2], PLATE[2]]).grow(1.0), RING_PX, pg);
    let ring = |r: f64| ellipse_reach(0.0, 0.0, r, r * RING_Y);
    let mut rings = ring(GATHER_RING[0] + GATHER_RING[1]);
    for (_, r1, _) in HALF_RINGS {
        rings = rings.union(ring(5.0 + r1));
    }
    let mut h0 = REL + 0.03;
    while h0 < RET - 0.1 {
        for j in 0..=64 {
            let k = j as f64 / 64.0;
            let r = (width_at(h0 + k * 0.6, w0) * HALO[2] + HALO[3]) * (1.0 - HALO[4] * k);
            rings = rings.union(ellipse_reach(0.0, HALO[0] - HALO[1] * ease::out_quad(k), r, r * HALO[5]));
        }
        h0 += o.num("ring_gap");
    }
    e = lit(e, rings, RING_PX, pg);
    // the title: every letter at its biggest, dropped from its highest, hopped and squashed; the sparkles
    let letter = word.letters.iter().map(|l| l.w).fold(0.0, f64::max);
    let (mw, sy) = (letter * LET[4], LET[1].max(LET[0] * (1.0 + LET[3])).max(LET[0] * (1.0 + LET[4])));
    let lo = BASE - LET_DROP - 7.0 * sy - LET[5];
    let arm = |a: f64| 4.0 + 2.0 * a.round();
    let title = word_reach([x0 - mw, right + mw], [lo, BASE], 1.0, 0.0)
        .union(rect([x0, right], [BASE - LET_MID; 2]).plus(reach(0.0, 0.0, arm(6.0))))
        .union(reach(right + GLINT[0], TY + GLINT[1], arm(GLINT[2])));
    e = lit(e, title, TITLE_PX, tg);
    e = lit(e, rect([-SATS[0], SATS[0]], [TY + LET_MID - SATS[1], TY + LET_MID + SATS[1]]).plus(reach(0.0, 0.0, arm(SATS[3]))), SPARKLE_PX, sg);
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
    e = lit(e, rect([-RUSH[0], RUSH[0]], [-drop, -1.0]).grow(RUSH[5] + 1.0), RUSH_PX, rg);
    let up = [-RUSH[6], -1.0];
    e = lit(e, rect([-RUSH[7], RUSH[7]], up).grow(RUSH[5] + 1.0), RUSH_PX, rg);
    e = lit(e, twinkle(&Fly::over([-GATHER_STARS[0], GATHER_STARS[0]], [-GATHER_STARS[1], 0.0], [0.0; 2], [-GATHER_STARS[2], -10.0], GATHER_STARS[3]), GATHER_STARS[4]), STAR_PX, rg);
    e = lit(e, mote(&Fly::over([-(LINES[1] + LINES[7]), LINES[1] + LINES[7]], [-LINES[6], 0.0], [-LINES[0], LINES[0]], [-LINES[0], LINES[0]], 0.0), 1.0), MOTE_PX, rg);
    let mid = -PI / 2.0;
    e = lit(e, spark(&Fly::over([-SPARKS[2], SPARKS[2]], [SPARKS[4]; 2], [0.0; 2], [0.0; 2], SPARKS[3]).polar([mid - SPARKS[0], mid + SPARKS[0]], [120.0, SPARKS[1]]), 0.0), SPARK_PX, rg);
    e = lit(e, twinkle(&Fly::over([-STARS[0], STARS[0]], [-STARS[1], -4.0], [-STARS[2], STARS[2]], [-STARS[3], -15.0], STARS[4]), STARS[5]), STAR_PX, rg);
    let beside = wmax * STREAKS[2];
    e = lit(e, mote(&Fly::over([-beside, beside], [-STREAKS[4], -4.0], [0.0; 2], [-STREAKS[1]; 2], 0.0), 1.0), MOTE_PX, pg);
    e = lit(e, ember(&Fly::over([-EMBERS[0], EMBERS[0]], [-EMBERS[1], -1.0], [-EMBERS[2], EMBERS[2]], [-EMBERS[3], -20.0], EMBERS[4]), EMBERS[5]), SPARK_PX, pg);
    if let Some(a) = o.actor() {
        e = e.union(actor_box(a));
        e = lit(e, twinkle(&Fly::over([a.x, a.x + a.w], [a.y, a.y + a.h], [-HERO[0], HERO[0]], [-HERO[1], -14.0], HERO[2]), HERO[3]), STAR_PX, pg);
    }
    e = lit(e, twinkle(&Fly::over([-TWINKLES[0], TWINKLES[0]], [TY + LET_MID - TWINKLES[1], TY + LET_MID + TWINKLES[1]], [-TWINKLES[5], TWINKLES[5]], [-TWINKLES[6], -4.0], TWINKLES[7]), TWINKLES[8]), STAR_PX, sg);
    e = lit(e, twinkle(&Fly::over([-TWINKLES[2], TWINKLES[2]], [-TWINKLES[3], -TWINKLES[4]], [-TWINKLES[5], TWINKLES[5]], [-TWINKLES[6], -4.0], TWINKLES[7]), TWINKLES[8]), STAR_PX, sg);
    let pop = Fly::over([x0, right], [BASE - 3.0, BASE], [-LAND[0], LAND[0]], [-LAND[1], -5.0], LAND[2]);
    e = lit(e, twinkle(&pop, LAND[3]), STAR_PX, tg);
    let burst = Fly::over([x0 - LET_BURST[2], right + LET_BURST[2]], [BASE - LET_MID - LET_BURST[1]; 2], [0.0; 2], [0.0; 2], LET_BURST[3]).y(0.0, 2.0 * LET_BURST[1]);
    e = lit(e, skewed(burst, [0.0, TAU], [20.0, LET_BURST[0]], 1.0, 1.0, LET_BURST[5], |f| twinkle(f, LET_BURST[4])), STAR_PX, tg);
    let beat = 1.0 + FEET[2];
    e = lit(e, reach(0.0, FEET[0], 4.0 + 2.0 * ((1.0 + FEET[1]) * beat).round() + 0.5), SPARKLE_PX, rg);
    lit(e, reach(0.0, FLARE[0], FLARE[1] + 1.0), FLARE_PX, rg)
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
    let particles = |glow: f64| {
        let mut ps = Particles::new(ParticlesOpts {
            rng: Some(r.clone()),
            ground: Some(Box::new(|_| 0.0)),
            sparks: Some(vec![c[7], c[6], c[5], c[3]]),
            ..Default::default()
        });
        for kind in [P::SPARK, P::STAR, P::MOTE, P::EMBER] {
            ps.glow[kind as usize] = glow;
        }
        ps
    };
    // one set of particles for each group that throws them
    let (ps, pillar_ps, title_ps, sparkles_ps) = (particles(o.num("release_glow")), particles(o.num("pillar_glow")), particles(o.num("title_glow")), particles(o.num("sparkles_glow")));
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
        pillar_ps,
        title_ps,
        sparkles_ps,
        pillar_glow: o.num("pillar_glow"),
        release_glow: o.num("release_glow"),
        title_glow: o.num("title_glow"),
        sparkles_glow: o.num("sparkles_glow"),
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
        for m in &self.rush {
            if m.back != back {
                continue;
            }
            let sp = js::hypot(m.vx, m.vy);
            let ux = m.vx / sp;
            let uy = m.vy / sp;
            let l = m.len;
            p.glowing(self.release_glow, |p| {
                p.line(m.x - ux * l, m.y - uy * l, m.x - ux * l * 0.4, m.y - uy * l * 0.4, m.c, 1.0);
                p.line(m.x - ux * l * 0.35, m.y - uy * l * 0.35, m.x, m.y, WHITE, 1.0);
            });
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
        let (rs, pl, tl, sk) = (&mut self.ps, &mut self.pillar_ps, &mut self.title_ps, &mut self.sparkles_ps);
        if t < REL && r.chance(0.12) {
            let x = r.range(-GATHER_STARS[0], GATHER_STARS[0]);
            let y = -r.range(0.0, GATHER_STARS[1]);
            let vy = -r.range(10.0, GATHER_STARS[2]);
            let life = r.range(0.3, GATHER_STARS[3]);
            spawn(rs, t, P::STAR, x, y, 0.0, vy, life, c[6], GATHER_STARS[4], 0.0, 0);
        }
        if !self.released && t >= REL {
            self.released = true;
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
                spawn(rs, t, P::MOTE, js::cos(an) * LINES[1], y0, js::cos(an) * sp, vy, life, col, 1.0, 0.0, if an > 0.3 && an < PI - 0.3 { PF::BACK } else { 0 });
            }
            for _ in 0..self.sparks {
                let an = -PI / 2.0 + r.range(-SPARKS[0], SPARKS[0]);
                let sp = r.range(120.0, SPARKS[1]);
                let x = r.range(-SPARKS[2], SPARKS[2]);
                let life = r.range(0.35, SPARKS[3]);
                spawn(rs, t, P::SPARK, x, SPARKS[4], js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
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
                spawn(rs, t, P::STAR, x, y, vx, vy, life, col, size, 0.0, flag);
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
            spawn(pl, t, P::MOTE, x, y, 0.0, vy, life, col, size, 0.0, flag);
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
            spawn(pl, t, P::EMBER, x, y, vx, vy, life, c[5], size, 0.0, flag);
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
                    spawn(pl, t, P::STAR, a.x + i + 0.5, a.y + j + 0.5, vx, vy, life, col, size, 0.0, flag);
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
            spawn(sk, t, P::STAR, x, y, vx, vy, life, col, size, 0.0, flag);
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
                            for s in [-1.0, 1.0] {
                                let y = BASE - r.range(0.0, 3.0);
                                let vx = s * r.range(15.0, LAND[0]);
                                let vy = -r.range(5.0, LAND[1]);
                                let life = r.range(0.25, LAND[2]);
                                let size = r.range(0.5, LAND[3]);
                                spawn(tl, t, P::STAR, l.cx + s * l.w, y, vx, vy, life, c[6], size, 0.0, 0);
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
                    spawn(tl, t, P::STAR, x, y, js::cos(an) * sp, js::sin(an) * sp - LET_BURST[5], life, col, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.pillar_ps.update(dt);
        self.title_ps.update(dt);
        self.sparkles_ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        p.on(Layer::Base);
        rays(p, c, t, ease::out_expo(seg(t, LANDED, LANDED + 0.2)) * (1.0 - ease::in_quad(seg(t, EXIT - 0.15, EXIT + 0.1))), 0.0, TY + 7.0);
        p.on(Layer::Back);
        p.glowing(self.pillar_glow, |p| {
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
        });
        p.on(Layer::Base);
        // the pillar glows less as it lifts away
        let fade = 1.0 - smooth(RET, GONE, t);
        p.glowing(self.pillar_glow * (0.25 + 0.75 * fade), |p| column(p, c, t, self.height, self.width));
        p.on(Layer::Back);
        let plate_k = if t < REL { 0.55 * seg(t, 0.05, REL) } else { 1.0 - smooth(RET - 0.1, GONE + 0.2, t) };
        p.glowing(self.pillar_glow * plate_k, |p| plate(p, c, t, plate_k));
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Back));
            self.pillar_ps.draw(p, Some(Pass::Back));
            self.title_ps.draw(p, Some(Pass::Back));
            self.sparkles_ps.draw(p, Some(Pass::Back));
        });
        self.draw_rush(p, true);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // near halves of the rings, in front of the hero
        p.glowing(self.pillar_glow, |p| {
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
        });
        // the hero: warming as it gathers, flashed white on the release, then lit gold with a glowing edge
        let a = self.a.as_ref();
        let lit = smooth(REL - 0.02, REL + 0.04, t) * (1.0 - smooth(RET, 2.5, t));
        tint_actor(p, a, if t < REL { 0.0 } else if t < REL + 0.06 { 1.0 } else { js::exp(-(t - REL - 0.06) / 0.07) }, &[c[4], c[5], c[6]]);
        // the pillar's light falls on the hero: lit from nothing in the air, so it stays a light
        light_actor(p, a, c[5], (0.1 * seg(t, 0.05, REL) * (1.0 - lit) + 0.06 * lit) * self.pillar_glow, 0.6 * lit, t);
        p.glowing(self.pillar_glow, |p| halo_actor(p, a, c[5], 0.85 * lit * (1.0 - smooth(RET, GONE + 0.3, t)) + 0.3 * lit, t));
        // the spark gathering at the feet, then the flare of the release
        if t < REL {
            let k = seg(t, 0.05, REL);
            let beat = 1.0 + FEET[2] * js::exp(-js::pow(t - REL * 0.6, 2.0) / 0.001);
            p.glowing(self.release_glow * (0.3 + 0.7 * k), |p| sparkle(p, 0.0, FEET[0], (1.0 + FEET[1] * k * k) * beat, c[6], c[5], 0.0));
        } else if t < REL + 0.22 {
            let a = (t - REL) / 0.22;
            p.glowing(self.release_glow * (1.0 - a), |p| flare(p, 0.0, FLARE[0], FLARE[1] * js::pow(1.0 - a, 1.5), 1.0 - a, c));
        }
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Front));
            self.pillar_ps.draw(p, Some(Pass::Front));
            self.title_ps.draw(p, Some(Pass::Front));
            self.sparkles_ps.draw(p, Some(Pass::Front));
        });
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
        // it glows once it holds, and more as its letters land
        let hold = smooth(0.9, 1.2, t) * (1.0 - smooth(EXIT, EXIT + 0.4, t));
        let landing = if done > 0.0 && done < 1.0 { 1.0 - done } else { 0.0 };
        p.glowing(self.title_glow * (0.5 + 0.5 * hold) * (1.0 + TITLE_FLASH * landing), |p| {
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
            )
        });
        p.glowing(self.title_glow, |p| {
            // each letter twinkles out where it popped
            for l in &self.lets {
                let u = (t - l.pop - 0.07) / 0.16;
                if u > 0.0 && u < 1.0 {
                    sparkle(p, l.cx, BASE - LET_MID, 6.0 * (1.0 - u) * (1.0 - u), c[6], c[5], 0.0);
                }
            }
            // the glint where the shine leaves the word
            let g = (t - SHINE - 0.3) / 0.26;
            if g > 0.0 && g < 1.0 {
                sparkle(p, right + GLINT[0], TY + GLINT[1], GLINT[2] * js::sin(g * PI), c[6], c[5], 0.0);
            }
        });
        // sparkles popping round the title
        p.glowing(self.sparkles_glow, |p| {
            for s in &self.sats {
                let u = (t - s.t0) / s.dur;
                if u > 0.0 && u < 1.0 {
                    sparkle(p, s.x, s.y, s.l * js::pow(js::sin(u * PI), 0.7), c[6], c[5], 0.0);
                }
            }
        });
    }
}
