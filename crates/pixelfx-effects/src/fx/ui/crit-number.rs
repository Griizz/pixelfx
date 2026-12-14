use super::lib_::{capped_sparks, draw_word, shake, shake_reach, skewed, spark_cap, spell, word_reach, Word, WordItem, WordStyle};
use pixelfx::core::bounds::{box_reach, ellipse_reach, ember, halo_reach, reach, rect, shard, twinkle, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Crit number",
        desc: "CRIT 128! slams in huge and white over a jagged starburst with a hard shake and speed lines, cools to fire, holds with a shine, then pops into sparks.",
        tags: &["ui", "critical", "damage", "number", "combat", "text", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#2a0710", "#5e0f16", "#a3191c", "#e0401c", "#ff7b22", "#ffb93b", "#ffe68a", "#ffffff"],
            "text": "128!",
            "label": "CRIT",
            "tips": 13,
            "burst_size": 31,
            "shake": 1,
            "lines": 18,
            "sparks": 30,
            "shards": 10,
            "crackle": 0.07,
            "embers": 0.16,
            "stars": 14,
            "starburst_glow": 1,
            "slam_glow": 1,
            "pop_glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "tips", label: "Starburst spikes", group: "Starburst", help: "Jagged spikes of the burst behind the number.", kind: ControlKind::Count { min: 6, max: 20 } },
            Control { key: "burst_size", label: "Starburst size", group: "Starburst", help: "Radius of the burst in pixels.", kind: ControlKind::Num { min: 20.0, max: 36.0, step: 1.0 } },
            Control { key: "crackle", label: "Crackle", group: "Starburst", help: "Chance per frame of a spark spitting from the burst.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.01 } },
            Control { key: "embers", label: "Embers", group: "Starburst", help: "Chance per frame of an ember lifting off the burst.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control::glow("starburst_glow", "Starburst"),
            Control { key: "shake", label: "Slam shake", group: "Slam", help: "How hard the slam shakes the number.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "lines", label: "Speed lines", group: "Slam", help: "Lines thrown out around the burst.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Slam sparks", group: "Slam", help: "Sparks thrown out by the slam.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "shards", label: "Slam shards", group: "Slam", help: "Shards flung out by the slam.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("slam_glow", "Slam"),
            Control { key: "stars", label: "Pop stars", group: "Pop", help: "Stars thrown out when the number pops.", kind: ControlKind::Count { min: 0, max: 28 } },
            Control::glow("pop_glow", "Pop"),
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Number and burst ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 1.5;
const FOLD: f64 = 0.92;
const TAGOUT: f64 = 0.98;
const POP: f64 = 1.06;
const SX: f64 = 1.3;
const NS: f64 = 4.0;
const NY: f64 = 5.0;
// what reaches: the burst's box (`BURST_BOX[0] r + BURST_BOX[1]`), its size on the slam and its breathing; the speed
// lines (start radius, length, swell, tail, x/y squash, time) and the ring (radius, swell, time); the slam shake
// (burst and number, label); the number's spring (swing, decay, rate), glyph rows, left pad, rise, pop swell and
// outline; the label (appears, scales, pop, rows, shift, gap, lift, plate, lean, slant); the glint and the shine;
const BURST_BOX: [f64; 2] = [1.15, 2.0];
const BURST_GROW: f64 = 1.25;
const BREATHE: f64 = 0.04;
const LINE_R: [f64; 2] = [31.0, 34.0];
const LINE_LEN: [f64; 2] = [8.0, 15.0];
const LINE_SWELL: f64 = 0.5;
const LINE_TAIL: f64 = 2.0;
const LINE_SQUASH: [f64; 2] = [1.2, 0.92];
const LINES_DUR: f64 = 0.24;
const RING: [f64; 2] = [30.0, 22.0];
const RING_DUR: f64 = 0.26;
const SHAKE_AMP: [f64; 2] = [4.0, 2.0];
const SPRING: [f64; 3] = [3.0, 26.0, 38.0];
const NUM_ROWS: f64 = 7.0;
const NUM_LEFT: f64 = 3.0;
const NUM_RISE: f64 = 3.0;
const NUM_POP: f64 = 0.25;
const NUM_OUTLINE: f64 = 2.0;
const NUM_SLANT: f64 = 1.0;
const LABEL_AT: f64 = 0.06;
const LABEL_SCALE: [f64; 3] = [3.0, 1.8, 2.0];
const LABEL_POP: f64 = 0.15;
const LABEL_ROWS: f64 = 5.0;
const LABEL_SHIFT: f64 = 8.0;
const LABEL_GAP: f64 = 3.0;
const LABEL_LIFT: f64 = 2.0;
const LABEL_PLATE: [f64; 4] = [4.0, 3.0, 8.0, 5.0];
const LABEL_LEAN: f64 = 3.0;
const LABEL_SLANT: f64 = 0.5;
const LABEL_PAD: f64 = 1.0;
const GLINT: [f64; 3] = [6.0, 2.0, 1.0];
const SHINE: [f64; 2] = [0.6, 2.0];
// the burst glows 0.2 more and less as it holds; the slam flash is this many times the hold
const HOLD_PULSE: f64 = 0.2;
const FLASH_K: f64 = 5.7;
// the most pixels that sit within one block of the halo's cells: the burst, the number and label, a pop's ring and stars
const BURST_PX: f64 = 2000.0;
const SLAM_PX: f64 = 600.0;
const POP_PX: f64 = 60.0;
const SPARK_PX: f64 = 8.0;
// the slam's sparks and shards, the crackle, the embers, the pop's stars and sparks, the stamp's stars and the tag's:
// start (box), speed, a stretch on x, the lift on y, life; `*_CAP` is the px a spark's drag may carry it
const SPARK_STRETCH: f64 = 1.15;
const SLAM_SPARK: [[f64; 2]; 3] = [[8.0, 6.0], [140.0, 300.0], [0.12, 0.32]];
const SLAM_LIFT: f64 = 40.0;
const SLAM_CAP: f64 = 40.0;
const SHARD: [[f64; 2]; 4] = [[10.0, 7.0], [90.0, 170.0], [0.3, 0.5], [2.0, 3.5]];
const SHARD_LIFT: f64 = 60.0;
const SHARD_G: f64 = 0.35;
const SHARD_DRAG: f64 = 1.6;
const STAMP_STARS: [[f64; 2]; 4] = [[-4.0, 16.0], [-20.0, 4.0], [-40.0, 40.0], [-30.0, 10.0]];
const STAMP_STAR: [f64; 2] = [0.4, 1.4];
const TAG_STARS: [[f64; 2]; 4] = [[-10.0, 16.0], [-14.0, 5.0], [-50.0, 50.0], [10.0, 60.0]];
const TAG_STAR: [f64; 2] = [0.4, 1.6];
const CRACKLE: [[f64; 2]; 2] = [[30.0, 30.0], [70.0, 150.0]];
const CRACKLE_LIFT: f64 = 30.0;
const CRACKLE_CAP: f64 = 14.0;
const CRACKLE_LIFE: f64 = 0.26;
const EMBER_AT: [[f64; 2]; 3] = [[14.0, 28.0], [-10.0, 10.0], [15.0, 40.0]];
const EMBER_LIFE: f64 = 0.9;
const EMBER_SIZE: f64 = 2.0;
const POP_STARS: [[f64; 2]; 2] = [[10.0, 7.0], [60.0, 130.0]];
const POP_STAR_LIFT: f64 = 10.0;
const POP_STAR: [f64; 2] = [0.42, 2.2];
const POP_SPARK: [[f64; 2]; 2] = [[6.0, 4.0], [120.0, 240.0]];
const POP_SPARK_LIFT: f64 = 30.0;
const POP_SPARK_CAP: f64 = 40.0;
const POP_SPARK_LIFE: f64 = 0.3;

// the burst's radius and how far it has folded away: it grows on the slam, breathes while it holds and folds back
fn burst_at(t: f64, size: f64) -> (f64, f64) {
    let grow = if t < 0.04 { BURST_GROW } else { 1.0 + 0.1 * js::exp(-(t - 0.04) * 14.0) };
    let fold = 1.0 - ease::in_back_s(seg(t, FOLD - 0.12, FOLD), 2.4);
    let breathe = 1.0 + BREATHE * js::sin(t * 16.0);
    (size * grow * fold * breathe, fold)
}

#[derive(Clone, Copy)]
struct Tip {
    len: f64,
    dip: f64,
}

// the jagged starburst: a spiky polygon with a dark rim, a bright inner contour, bands that cool from the
// white-hot middle out, and spokes of light running to every tip. heat 1 is white all through. (JS default a = 1)
#[allow(clippy::too_many_arguments)]
fn starburst(p: &mut Painter, c: &[u32], cx: f64, cy: f64, r: f64, rot: f64, tips: &[Tip], heat: f64, boil: f64, a: f64) {
    if r < 2.0 || a <= 0.0 {
        return;
    }
    let n = tips.len();
    let nf = n as f64;
    let mut v: Vec<[f64; 3]> = Vec::new();
    for i in 0..n * 2 {
        let an = rot + (i as f64 * PI) / nf;
        let rr = r * (if i % 2 != 0 { 0.6 + tips[i >> 1].dip } else { tips[i >> 1].len * (1.0 + 0.14 * (rand!(boil, i) - 0.5)) });
        v.push([js::cos(an) * rr, js::sin(an) * rr, an]);
    }
    let step = PI / nf;
    let edge = |dx: f64, dy: f64| -> f64 {
        // where the ray from the middle through (dx, dy) leaves the polygon
        let mut a = js::atan2(dy, dx) - rot;
        a -= (a / TAU).floor() * TAU;
        let i = js::min(v.len() as f64 - 1.0, (a / step).floor()) as usize;
        let [x0, y0, _] = v[i];
        let [x1, y1, _] = v[(i + 1) % v.len()];
        let ex = x1 - x0;
        let ey = y1 - y0;
        let den = dx * ey - dy * ex;
        if den.abs() < 1e-9 {
            js::hypot(x0, y0)
        } else {
            (x0 * ey - y0 * ex) / den
        }
    };
    let m = r * BURST_BOX[0] + BURST_BOX[1];
    p.shade(cx - m * SX, cy - m, cx + m * SX, cy + m, |x, y, o| {
        let dx = (x - cx) / SX;
        let dy = y - cy;
        let d = js::hypot(dx, dy);
        if d < 0.01 {
            return WHITE;
        }
        let l = edge(dx / d, dy / d);
        let gap = (l - d) * (1.0 + 0.3 * (dx / d).abs());
        let q = d / l;
        if gap < 0.0 {
            return 0;
        }
        o.a = a;
        if heat > 0.85 {
            return if gap < 1.0 { c[6] } else { WHITE };
        }
        // a dark edge, a glowing rim inside it, then a middle that deepens to dark red for the number to stand on
        if gap < 1.0 {
            return c[1];
        }
        if gap < 2.2 {
            return if heat > 0.3 { WHITE } else { c[6] };
        }
        if gap < 3.4 {
            return if heat > 0.3 { c[6] } else { c[5] };
        }
        if (6.0..7.0).contains(&gap) {
            return if heat > 0.5 { WHITE } else { c[4] };
        }
        // spokes: a line of light from the middle out to each tip
        let an = js::atan2(dy, dx) - rot;
        let sp = ((((an / TAU) * nf + 0.5) % 1.0) - 0.5).abs() * (TAU / nf) * d;
        if sp < 0.6 && q > 0.25 {
            return if heat > 0.5 { WHITE } else if q > 0.6 { c[5] } else { c[4] };
        }
        let i = js::round((if q > 0.72 { 3.0 } else if q > 0.45 { 4.0 } else { 5.0 }) - heat * 5.0);
        if i <= 0.0 {
            WHITE
        } else {
            [WHITE, c[6], c[5], c[4], c[3], c[2]][i as usize]
        }
    });
}

// the CRIT tag: a leaning dark plate with a lit top edge
#[allow(clippy::too_many_arguments)]
fn tag(p: &mut Painter, c: &[u32], x: f64, y: f64, w: f64, h: f64, lean: f64) {
    p.shade(x - 1.0, y - 1.0, x + w + lean + 1.0, y + h + 1.0, |px, py, _o| {
        let lx = px - x - lean * ((y + h - py) / h);
        if py < y || py > y + h || lx < 0.0 || lx > w {
            return 0;
        }
        if lx < 1.0 || lx > w - 1.0 || py < y + 1.0 || py > y + h - 1.0 {
            return c[0];
        }
        if py < y + 2.0 {
            c[4]
        } else if py < y + h * 0.55 {
            c[3]
        } else {
            c[2]
        }
    });
}

struct Line {
    a: f64,
    r: f64,
    len: f64,
}

// speed lines thrown out round the burst
fn speed_lines(p: &mut Painter, c: &[u32], t: f64, lines: &[Line]) {
    let k = t / LINES_DUR;
    if k <= 0.0 || k >= 1.0 {
        return;
    }
    for l in lines {
        let r0 = l.r * (1.0 + LINE_SWELL * ease::out_expo(k));
        let r1 = r0 + l.len * (1.0 - k) + LINE_TAIL;
        let ca = js::cos(l.a) * LINE_SQUASH[0];
        let sa = js::sin(l.a) * LINE_SQUASH[1];
        p.line(ca * r0, sa * r0, ca * r1, sa * r1, |u: f64| if u > 0.5 || k < 0.3 { WHITE } else { c[6] }, 1.0);
    }
}

#[derive(Clone, Copy)]
struct Knobs {
    sparks: usize,
    shards: usize,
    stars: usize,
    embers: f64,
    crackle: f64,
    shake: f64,
    size: f64,
}

struct CritNumber {
    c: Vec<u32>,
    r: Rng,
    shadow: u32,
    seed: f64,
    ps: Particles,
    burst_ps: Particles,
    pop_ps: Particles,
    starburst_glow: f64,
    slam_glow: f64,
    pop_glow: f64,
    bits: Bits,
    num: Word,
    lab: Word,
    tips: Vec<Tip>,
    lines: Vec<Line>,
    t: f64,
    slammed: bool,
    stamped: bool,
    popped: bool,
    tag_gone: bool,
    k: Knobs,
}

const END: f64 = DUR - 0.05;
// the number's size: huge for the first frame, then a stiff spring down to 3 px a pixel
fn size_at(t: f64) -> f64 {
    NS + SPRING[0] * js::exp(-t * SPRING[1]) * js::cos(t * SPRING[2])
}

// bodies launched from a box `start` (±) in any direction at `speed`, stretched `stretch` on x and lifted `lift` on y
fn stretched(start: [f64; 2], speed: [f64; 2], stretch: f64, lift: f64, life: f64, scan: impl Fn(&Fly) -> Extent) -> Extent {
    skewed(Fly::at(0.0, 0.0, life).x(-start[0], start[0]).y(-start[1], start[1]), [0.0, TAU], speed, stretch, 1.0, lift, scan)
}

// sparks that `spark_cap` cuts to `cap` px of drag, from a box `start` (±) in any direction
fn capped(start: [f64; 2], v: [f64; 2], stretch: f64, lift: f64, cap: f64, life: f64) -> Extent {
    capped_sparks(Fly::at(0.0, 0.0, life).x(-start[0], start[0]).y(-start[1], start[1]), [0.0, TAU], v, stretch, 1.0, lift, cap, f64::INFINITY)
}

// the burst, speed lines and slam ring sampled over the show; the number and label at each sample, a word's
// width and height following the spring and the text; every light; and the particles of each group that is on
fn extent(o: &Opts) -> Extent {
    const SAMPLES: usize = 1024;
    let (shake_k, size) = (o.num("shake"), o.num("burst_size"));
    let num = spell(&o.text("text"), "big");
    let lab = spell(&o.text("label"), "mini");
    let slam = shake_reach(SHAKE_AMP[0] * shake_k);
    let moved = slam.plus(shake_reach(SHAKE_AMP[1] * shake_k));
    let (bg, sg, pg) = (o.num("starburst_glow"), o.num("slam_glow"), o.num("pop_glow"));
    let (mut e, mut burst, mut hit, mut pop) = (Extent::ZERO, Extent::ZERO, Extent::ZERO, Extent::ZERO);
    for i in 0..=SAMPLES {
        let t = DUR * i as f64 / SAMPLES as f64;
        let (r, fold) = burst_at(t, size);
        if fold > 0.02 && r >= 2.0 {
            let m = r * BURST_BOX[0] + BURST_BOX[1];
            burst = burst.union(box_reach(-m * SX, -m, m * SX, m).plus(slam));
        }
        let k = t / LINES_DUR;
        if o.num("lines") > 0.0 && k > 0.0 && k < 1.0 {
            let r1 = LINE_R[1] * (1.0 + LINE_SWELL * ease::out_expo(k)) + LINE_LEN[1] * (1.0 - k) + LINE_TAIL;
            e = e.union(Extent::ZERO.grow(0.5).plus(Extent::new(r1 * LINE_SQUASH[0], r1 * LINE_SQUASH[1], r1 * LINE_SQUASH[0], r1 * LINE_SQUASH[1])));
        }
        let rk = t / RING_DUR;
        if rk > 0.0 && rk < 1.0 {
            let rr = RING[0] + RING[1] * ease::out_cubic(rk);
            hit = hit.union(ellipse_reach(0.0, 0.0, rr * SX, rr));
        }
        // the number: its width and height follow the spring, then the squash and the pop
        if (t - POP) / 0.05 >= 1.0 {
            continue;
        }
        let s = if t < POP - 0.07 { size_at(t) } else { NS * (1.0 + NUM_POP) };
        let (w, h) = (num.w * s, NUM_ROWS * s);
        let (x0, y0) = (-w / 2.0 - NUM_LEFT, NY - h / 2.0 - NUM_RISE * smooth(0.15, FOLD, t));
        hit = hit.union(word_reach([x0, x0 + w], [y0, y0 + h], NUM_OUTLINE, NUM_SLANT * num.h).plus(slam));
        if seg(t, 0.36, 0.6) > 0.0 && seg(t, 0.36, 0.6) < 1.0 {
            hit = hit.union(rect([x0, x0 + w + SHINE[0] * h], [y0, y0 + h]).grow(SHINE[1] + 0.5).plus(slam));
        }
        let g = (t - 0.6) / 0.24;
        if g > 0.0 && g < 1.0 {
            let (gx, gy) = (x0 + w - GLINT[1], y0 + GLINT[2]);
            hit = hit.union(reach(gx, gy, GLINT[0]).plus(slam));
        }
        // the label
        let lk = t - LABEL_AT;
        if lk > 0.0 && t < TAGOUT {
            let lo = seg(t, TAGOUT - 0.05, TAGOUT);
            let ls = if lk < 0.035 { LABEL_SCALE[0] } else if lk < 0.07 { LABEL_SCALE[1] } else { LABEL_SCALE[2] * (1.0 + LABEL_POP * lo) };
            let (lw, lh) = (lab.w * ls, LABEL_ROWS * ls);
            let (lxo, lyo) = (-LABEL_SHIFT - lw / 2.0, y0 - LABEL_GAP - lh - LABEL_LIFT * lo);
            let plate = box_reach(lxo - LABEL_PLATE[0], lyo - LABEL_PLATE[1], lxo - LABEL_PLATE[0] + lw + LABEL_PLATE[2] + LABEL_LEAN, lyo - LABEL_PLATE[1] + lh + LABEL_PLATE[3]);
            hit = hit.union(plate.union(word_reach([lxo + LABEL_PAD, lxo + LABEL_PAD + lw], [lyo, lyo + lh], 1.0, LABEL_SLANT * lab.h)).plus(moved));
        }
    }
    if o.num("sparks") > 0.0 {
        let s = capped(SLAM_SPARK[0], SLAM_SPARK[1], SPARK_STRETCH, SLAM_LIFT, SLAM_CAP, SLAM_SPARK[2][1]);
        e = e.union(s).union(halo_reach(s, SPARK_PX, sg));
    }
    if o.num("shards") > 0.0 {
        let s = stretched(SHARD[0], SHARD[1], SPARK_STRETCH, SHARD_LIFT, SHARD[2][1], |f| shard(f, SHARD_G, SHARD_DRAG, Bit::default().bounce, SHARD[3][1]));
        e = e.union(s).union(halo_reach(s, SPARK_PX, sg));
    }
    if o.num("crackle") > 0.0 {
        let s = capped([CRACKLE[0][0] * SX, CRACKLE[0][1]], CRACKLE[1], 1.0, CRACKLE_LIFT, CRACKLE_CAP, CRACKLE_LIFE);
        e = e.union(s).union(halo_reach(s, SPARK_PX, bg));
    }
    if o.num("embers") > 0.0 {
        let at = Fly::over([-EMBER_AT[0][1] * SX, EMBER_AT[0][1] * SX], [-EMBER_AT[0][1], EMBER_AT[0][1]], EMBER_AT[1], [-EMBER_AT[2][1], -EMBER_AT[2][0]], EMBER_LIFE);
        let s = ember(&at, EMBER_SIZE);
        e = e.union(s).union(halo_reach(s, SPARK_PX, bg));
    }
    if o.num("stars") > 0.0 {
        pop = pop.union(stretched([POP_STARS[0][0] * SX, POP_STARS[0][1]], POP_STARS[1], SX, POP_STAR_LIFT, POP_STAR[0], |f| twinkle(f, POP_STAR[1])));
        pop = pop.union(capped(POP_SPARK[0], POP_SPARK[1], 1.0, POP_SPARK_LIFT, POP_SPARK_CAP, POP_SPARK_LIFE));
    }
    // the stamp's stars and the tag's: from a box round (x, y), flung at `vx` and `vy`
    let dust = |s: [[f64; 2]; 4], vy: [f64; 2], life: f64, size: f64| {
        twinkle(&Fly::over([s[0][0] - s[0][1], s[0][0] + s[0][1]], [s[1][0] - s[1][1], s[1][0] + s[1][1]], s[2], vy, life), size)
    };
    let tags = dust(STAMP_STARS, STAMP_STARS[3], STAMP_STAR[0], STAMP_STAR[1]).union(dust(TAG_STARS, [-TAG_STARS[3][1], -TAG_STARS[3][0]], TAG_STAR[0], TAG_STAR[1]));
    // the ring where the number was
    pop = pop.union(ellipse_reach(0.0, 0.0, 28.0 * SX, 28.0));
    hit = hit.union(tags);
    e.union(burst).union(halo_reach(burst, BURST_PX, bg)).union(hit).union(halo_reach(hit, SLAM_PX, sg)).union(pop).union(halo_reach(pop, POP_PX, pg))
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let shadow = scale(c[0], 0.5);
    let particles = |glow: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
        for kind in [P::SPARK, P::STAR, P::EMBER] {
            ps.glow[kind as usize] = glow;
        }
        ps
    };
    // one set of particles for each group that throws them
    let (ps, burst_ps, pop_ps) = (particles(o.num("slam_glow")), particles(o.num("starburst_glow")), particles(o.num("pop_glow")));
    let num = spell(&o.text("text"), "big");
    let lab = spell(&o.text("label"), "mini");
    let tips = (0..o.num("tips") as usize)
        .map(|_| {
            let len = r.range(0.86, 1.12);
            Tip { len, dip: r.range(-0.06, 0.06) }
        })
        .collect();
    let nl = o.num("lines") as usize;
    let lines = (0..nl)
        .map(|i| {
            let a = (i as f64 / nl as f64) * TAU + r.range(-0.1, 0.1);
            let rr = r.range(LINE_R[0], LINE_R[1]);
            Line { a, r: rr, len: r.range(LINE_LEN[0], LINE_LEN[1]) }
        })
        .collect();
    Box::new(CritNumber {
        c,
        r,
        shadow,
        seed: o.num("seed"),
        ps,
        burst_ps,
        pop_ps,
        starburst_glow: o.num("starburst_glow"),
        slam_glow: o.num("slam_glow"),
        pop_glow: o.num("pop_glow"),
        bits: Bits::new(BitsOpts::default()),
        num,
        lab,
        tips,
        lines,
        t: 0.0,
        slammed: false,
        stamped: false,
        popped: false,
        tag_gone: false,
        k: Knobs {
            sparks: o.num("sparks") as usize,
            shards: o.num("shards") as usize,
            stars: o.num("stars") as usize,
            embers: o.num("embers"),
            crackle: o.num("crackle"),
            shake: o.num("shake"),
            size: o.num("burst_size"),
        },
    })
}

impl Sim for CritNumber {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        let t = self.t;
        if !self.slammed {
            self.slammed = true;
            for _ in 0..self.k.sparks {
                let an = r.range(0.0, TAU);
                let sp = r.range(SLAM_SPARK[1][0], SLAM_SPARK[1][1]);
                let life = js::min(r.range(SLAM_SPARK[2][0], SLAM_SPARK[2][1]), spark_cap(sp * SPARK_STRETCH, SLAM_CAP));
                self.ps.spawn(P::SPARK, js::cos(an) * SLAM_SPARK[0][0], js::sin(an) * SLAM_SPARK[0][1], js::cos(an) * sp * SPARK_STRETCH, js::sin(an) * sp - SLAM_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.k.shards {
                let an = r.range(0.0, TAU);
                let sp = r.range(SHARD[1][0], SHARD[1][1]);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: js::cos(an) * SHARD[0][0],
                    y: js::sin(an) * SHARD[0][1],
                    vx: js::cos(an) * sp * SPARK_STRETCH,
                    vy: js::sin(an) * sp - SHARD_LIFT,
                    g: SHARD_G,
                    drag: SHARD_DRAG,
                    life: js::min(r.range(SHARD[2][0], SHARD[2][1]), END - t),
                    a: r.range(0.0, TAU),
                    va: r.range(-24.0, 24.0),
                    s: r.range(SHARD[3][0], SHARD[3][1]),
                    c: r.pick(&[c[7], c[6], c[5]]),
                    ..Bit::default()
                });
            }
        }
        // the label stamps down a beat later
        if !self.stamped && t >= 0.09 {
            self.stamped = true;
            for _ in 0..6 {
                let x = STAMP_STARS[0][0] + r.range(-STAMP_STARS[0][1], STAMP_STARS[0][1]);
                let y = STAMP_STARS[1][0] + r.range(-STAMP_STARS[1][1], STAMP_STARS[1][1]);
                let vx = r.range(STAMP_STARS[2][0], STAMP_STARS[2][1]);
                let vy = r.range(STAMP_STARS[3][0], STAMP_STARS[3][1]);
                let life = r.range(0.2, STAMP_STAR[0]);
                let size = r.range(0.5, STAMP_STAR[1]);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, c[6], size, 0.0, 0);
            }
        }
        // the tag bursts into sparkles as it goes
        if !self.tag_gone && t >= TAGOUT {
            self.tag_gone = true;
            for i in 0..6 {
                let x = TAG_STARS[0][0] + r.range(-TAG_STARS[0][1], TAG_STARS[0][1]);
                let y = TAG_STARS[1][0] + r.range(-TAG_STARS[1][1], TAG_STARS[1][1]);
                let vx = r.range(TAG_STARS[2][0], TAG_STARS[2][1]);
                let vy = -r.range(TAG_STARS[3][0], TAG_STARS[3][1]);
                let life = r.range(0.25, TAG_STAR[0]);
                let col = r.pick(&[c[7], c[6]]);
                let size = if i != 0 { 0.6 } else { TAG_STAR[1] };
                self.ps.spawn(P::STAR, x, y, vx, vy, js::min(life, END - t), col, size, 0.0, 0);
            }
        }
        // the burst crackles: sparks spit from its tips
        if t > 0.3 && t < FOLD - 0.1 && r.chance(self.k.crackle) {
            let an = r.range(0.0, TAU);
            let sp = r.range(CRACKLE[1][0], CRACKLE[1][1]);
            let life = js::min(r.range(0.12, CRACKLE_LIFE), spark_cap(sp, CRACKLE_CAP));
            self.burst_ps.spawn(P::SPARK, js::cos(an) * CRACKLE[0][0] * SX, js::sin(an) * CRACKLE[0][1], js::cos(an) * sp, js::sin(an) * sp - CRACKLE_LIFT, life, WHITE, 1.0, 0.0, 0);
        }
        // embers lift off the burst while it holds
        if t > 0.12 && t < FOLD && r.chance(self.k.embers) {
            let an = r.range(0.0, TAU);
            let rr = r.range(EMBER_AT[0][0], EMBER_AT[0][1]);
            let vx = r.range(EMBER_AT[1][0], EMBER_AT[1][1]);
            let vy = -r.range(EMBER_AT[2][0], EMBER_AT[2][1]);
            let life = js::min(r.range(0.5, EMBER_LIFE), END - t);
            let size = r.range(1.0, EMBER_SIZE);
            self.burst_ps.spawn(P::EMBER, js::cos(an) * rr * SX, js::sin(an) * rr, vx, vy, life, c[5], size, 0.0, 0);
        }
        if !self.popped && t >= POP + 0.05 {
            self.popped = true;
            for i in 0..self.k.stars {
                let an = (i as f64 / self.k.stars as f64) * TAU + r.range(-0.15, 0.15);
                let sp = r.range(POP_STARS[1][0], POP_STARS[1][1]);
                let life = js::min(r.range(0.3, POP_STAR[0]), END - t);
                let col = r.pick(&[c[7], c[6], c[5]]);
                let size = if i % 3 != 0 { 0.6 } else { r.range(1.3, POP_STAR[1]) };
                self.pop_ps.spawn(P::STAR, js::cos(an) * POP_STARS[0][0] * SX, js::sin(an) * POP_STARS[0][1], js::cos(an) * sp * SX, js::sin(an) * sp - POP_STAR_LIFT, life, col, size, 0.0, 0);
            }
            for _ in 0..8 {
                let an = r.range(0.0, TAU);
                let sp = r.range(POP_SPARK[1][0], POP_SPARK[1][1]);
                let life = js::min_n(&[r.range(0.15, POP_SPARK_LIFE), END - t, spark_cap(sp, POP_SPARK_CAP)]);
                self.pop_ps.spawn(P::SPARK, js::cos(an) * POP_SPARK[0][0], js::sin(an) * POP_SPARK[0][1], js::cos(an) * sp, js::sin(an) * sp - POP_SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.burst_ps.update(dt);
        self.pop_ps.update(dt);
        self.bits.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let [sx, sy] = shake(t, SHAKE_AMP[0] * self.k.shake, 0.0, 0.32, self.seed, 32.0);
        let [lx, ly] = shake(t, SHAKE_AMP[1] * self.k.shake, 0.09, 0.15, self.seed + 3.0, 32.0);
        // the burst: white on the slam, cooling; it breathes while it holds, then folds away
        let (rb, fold) = burst_at(t, self.k.size);
        let heat = if t < 0.035 { 1.0 } else { clamp01(1.0 - (t - 0.035) / 0.12) };
        // it boils: the spikes re-roll a little every few frames
        if fold > 0.02 {
            // it glows hotter as it holds, with a pulse, and flares on the slam
            let hold = smooth(0.0, 0.1, t) * (1.0 - smooth(FOLD - 0.1, POP + 0.1, t));
            let flash = if t < 0.12 { 1.0 - t / 0.12 } else { 0.0 };
            p.glowing(self.starburst_glow * (hold * (1.0 + HOLD_PULSE * js::sin(t * 16.0)) + FLASH_K * flash), |p| {
                starburst(p, c, sx, sy, rb, -PI / 2.0 + 0.25 * t, &self.tips, heat, if t < 0.2 { 0.0 } else { (t * 10.0).floor() }, 1.0)
            });
        }
        speed_lines(p, c, t, &self.lines);
        // the ring the slam throws out
        let rk = t / RING_DUR;
        let rr = RING[0] + RING[1] * ease::out_cubic(rk);
        if rk > 0.0 && rk < 1.0 {
            p.glowing(self.slam_glow * (1.0 - rk), |p| p.ellipse(0.0, 0.0, rr * SX, rr, if rk < 0.35 { WHITE } else { c[6] }, |d: f64, _: f64| if d > 1.0 - 1.6 / rr { 1.2 - rk } else { 0.0 }));
        }
        p.glowing(self.slam_glow, |p| self.bits.draw(p));
        p.glowing(1.0, |p| {
            self.burst_ps.draw(p, None);
            self.ps.draw(p, None);
        });
        // the number: slams in huge and white, settles with a spring; a shine runs over it; it pops at the end
        let s = size_at(t);
        let (mut sx_n, mut sy_n) = (s, s);
        let mut flash = if t < 0.035 { 1.0 } else if t < 0.07 { 0.5 } else { 0.0 };
        let pu = (t - POP) / 0.05;
        if pu >= 1.0 {
            // gone: a ring where it was
            let k = (t - POP - 0.05) / 0.22;
            if k > 0.0 && k < 1.0 {
                let e = 6.0 + 22.0 * ease::out_cubic(k);
                p.glowing(self.pop_glow * (1.0 - k), |p| p.ellipse(0.0, 0.0, e * SX, e, if k < 0.4 { WHITE } else { c[6] }, |d: f64, _: f64| if d > 1.0 - 1.5 / (6.0 + 22.0 * ease::out_cubic(k)) { 1.3 - k } else { 0.0 }));
            }
        } else {
            let sq = seg(t, POP - 0.07, POP);
            if sq > 0.0 && pu <= 0.0 {
                sx_n = NS * (1.0 + 0.14 * sq);
                sy_n = NS * (1.0 - 0.12 * sq);
            }
            if pu > 0.0 {
                sx_n = NS * (1.0 + NUM_POP * pu);
                sy_n = sx_n;
                flash = 1.0;
            }
            let w = self.num.w * sx_n;
            let h = NUM_ROWS * sy_n;
            let x0 = sx - w / 2.0 - NUM_LEFT;
            let y0 = sy + NY - h / 2.0 - NUM_RISE * smooth(0.15, FOLD, t);
            let items: Vec<WordItem> =
                self.num.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * sx_n, y: y0, sx: sx_n, sy: sy_n, a: 1.0, flash, slant: NUM_SLANT })).collect();
            let sh = seg(t, 0.36, 0.6);
            let shine = if sh > 0.0 && sh < 1.0 { Some(x0 - 10.0 + (w + 26.0) * ease::in_out_sine(sh)) } else { None };
            // the slam flares the number's light for its first frames
            let slam_k = self.slam_glow * (1.0 + FLASH_K * if t < 0.12 { 1.0 - t / 0.12 } else { 0.0 });
            p.glowing(slam_k, |p| draw_word(
                p,
                &items,
                &WordStyle {
                    fill: vec![c[5], c[6], c[6], c[7]],
                    edge: Some(WHITE),
                    under: Some(c[4]),
                    outline: c[0],
                    ow: NUM_OUTLINE,
                    shadow: self.shadow,
                    shine,
                    shine_y: Some(y0),
                    glint: Some(c[5]),
                },
            ));
            // the label stamps down on top, a size too big for a frame
            let lk = t - LABEL_AT;
            let lo = seg(t, TAGOUT - 0.05, TAGOUT);
            if lk > 0.0 && t < TAGOUT {
                let ls = if lk < 0.035 { LABEL_SCALE[0] } else if lk < 0.07 { LABEL_SCALE[1] } else { LABEL_SCALE[2] * (1.0 + LABEL_POP * lo) };
                let lw = self.lab.w * ls;
                let lh = LABEL_ROWS * ls;
                let lxo = sx + lx - LABEL_SHIFT - lw / 2.0;
                let lyo = y0 - LABEL_GAP - lh + ly - LABEL_LIFT * lo;
                if lo > 0.5 {
                    tag(p, &[WHITE, 0, WHITE, WHITE, WHITE], lxo - LABEL_PLATE[0], lyo - LABEL_PLATE[1], lw + LABEL_PLATE[2], lh + LABEL_PLATE[3], LABEL_LEAN);
                } else {
                    tag(p, c, lxo - LABEL_PLATE[0], lyo - LABEL_PLATE[1], lw + LABEL_PLATE[2], lh + LABEL_PLATE[3], LABEL_LEAN);
                }
                let lfl = if lk < 0.035 { 1.0 } else { 0.0 };
                let lit: Vec<WordItem> =
                    self.lab.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: lxo + LABEL_PAD + l.x * ls, y: lyo, sx: ls, sy: ls, a: 1.0, flash: lfl, slant: LABEL_SLANT })).collect();
                p.glowing(self.slam_glow, |p| draw_word(p, &lit, &WordStyle { fill: vec![c[6], c[7], c[7]], edge: Some(WHITE), under: Some(c[5]), outline: 0, shadow: c[1], ..WordStyle::default() }));
            }
            // a glint on the number's corner after the shine
            let g = (t - 0.6) / 0.24;
            if g > 0.0 && g < 1.0 {
                p.glowing(self.slam_glow, |p| sparkle(p, x0 + w - GLINT[1], y0 + GLINT[2], GLINT[0] * js::sin(g * PI), c[6], c[5], 0.0));
            }
        }
    }
}
