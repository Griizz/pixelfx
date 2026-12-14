use super::lib_::{draw_word, shake, shake_reach, skewed, spell, word_reach, Letter, WordItem, WordStyle};
use pixelfx::core::bounds::{ellipse_reach, halo_reach, rect, sweep, twinkle, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Quest complete",
        desc: "A stitched ribbon unrolls from the middle, QUEST COMPLETE types on letter by letter, a gold seal stamps down and ticks, stars pop; then it all rolls away.",
        tags: &["ui", "quest", "banner", "reward", "text", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#2a1405", "#5c3008", "#9a5a0e", "#d48e18", "#f5b92c", "#ffde5e", "#fff4bc", "#ffffff"],
            "ribbon": ["#1e0608", "#45101a", "#7a1a26", "#ad2632", "#d8433f", "#f27a5e", "#ffb79a"],
            "text": "QUEST COMPLETE",
            "step": 0.036,
            "shake": 2,
            "stamp_stars": 12,
            "motes": 0.08,
            "sats": 7,
            "pop_stars": 8,
            "text_glow": 1,
            "seal_glow": 1,
            "sparkles_glow": 1,
            "seed": 8
        }"##,
        controls: &[
            Control { key: "step", label: "Typing delay", group: "Text", help: "Seconds between letters as the words type on.", kind: ControlKind::Num { min: 0.02, max: 0.06, step: 0.002 } },
            Control::glow("text_glow", "Text"),
            Control { key: "shake", label: "Stamp shake", group: "Seal", help: "How hard the seal's stamp shakes the banner.", kind: ControlKind::Num { min: 0.0, max: 5.0, step: 0.5 } },
            Control { key: "stamp_stars", label: "Stamp stars", group: "Seal", help: "Stars thrown out when the seal stamps.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "pop_stars", label: "Exit stars", group: "Seal", help: "Stars thrown out when the seal pops away.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("seal_glow", "Seal"),
            Control { key: "motes", label: "Gold motes", group: "Sparkles", help: "Chance per frame of a mote drifting off the banner.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.02 } },
            Control { key: "sats", label: "Banner sparkles", group: "Sparkles", help: "Sparkles popping around the banner.", kind: ControlKind::Count { min: 2, max: 9 } },
            Control::glow("sparkles_glow", "Sparkles"),
            Control { key: "palette", label: "Gold colours", group: "Colour", help: "Text, seal and sparkle ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "ribbon", label: "Ribbon colours", group: "Colour", help: "Banner ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 2.6;
const L: f64 = 66.0;
const BH: f64 = 8.0;
const OPEN: f64 = 0.32;
const TYPE: f64 = 0.2;
const STAMP: f64 = 0.95;
const SX: f64 = 64.0;
const SY: f64 = 4.0;
const POPSEAL: f64 = 2.0;
const ROLL: f64 = 2.08;
// what reaches: the tails (reach, drop, inset), the seal (radius, scallop, drop size, drop distance, squash, pop) with
// its shadow and ring, the typed letters' pop size, the sparkles, the stamp's stars (ring, top speed, slow side,
// y squash, life, size), the motes and the exit stars
const TAILS: [f64; 3] = [16.0, 6.0, 8.0];
const SEAL: [f64; 6] = [11.0, 0.09, 0.8, 14.0, 0.2, 0.3];
const SHADOW: [f64; 3] = [12.0, 10.0, 2.0];
// the seal glows this much more as it stamps and pops
const SEAL_FLASH: f64 = 1.33;
// the most pixels that sit within one block of the halo's cells: the typed words, the seal, a sparkle, a star
const TEXT_PX: f64 = 250.0;
const SEAL_PX: f64 = 500.0;
const SPARKLE_PX: f64 = 40.0;
const STAR_PX: f64 = 17.0;
const RING: [f64; 3] = [12.0, 13.0, 1.15];
const TEXT_POP: f64 = 2.6;
const SATS: [f64; 4] = [140.0, 6.0, 22.0, 6.0];
const STAMP_STARS: [f64; 6] = [11.0, 80.0, 0.6, 0.7, 0.45, 1.8];
const MOTES: [f64; 3] = [5.0, 20.0, 0.8];
const POP_STARS: [f64; 4] = [6.0, 90.0, 0.4, 1.5];

// the ribbon: two notched tails behind, dark folds, then the band with a lit top, stitching and rolled ends
fn ribbon(p: &mut Painter, rb: &[u32], g: &[u32], l: f64, tails: f64, _t: f64) {
    if l < 1.0 {
        return;
    }
    if tails > 0.02 {
        for s in [-1.0, 1.0] {
            let drop = TAILS[1] * tails;
            let x0 = s * (l - TAILS[2]);
            let x1 = s * (l + TAILS[0] * tails);
            p.shade(js::min(x0, x1) - 1.0, -BH + drop - 1.0, js::max(x0, x1) + 1.0, BH + drop + 1.0, |x, y, _o| {
                let u = (x - x0) / (x1 - x0);
                let v = y - drop;
                if u < 0.0 || u > 1.0 || v.abs() > BH {
                    return 0;
                }
                // a V notch cut into the far end
                if u > 1.0 - (0.3 * (BH - v.abs())) / BH {
                    return 0;
                }
                let e = js::min(BH - v.abs(), (1.0 - u) * (x1 - x0) * s);
                if e < 1.0 || u < 0.02 {
                    return rb[0];
                }
                if v < -BH + 2.0 {
                    rb[3]
                } else if v < 0.0 {
                    rb[2]
                } else {
                    rb[1]
                }
            });
            // the fold where the tail tucks under the band
            p.tri(s * (l - TAILS[2]), BH, s * (l - 1.0), BH, s * (l - TAILS[2]), BH + drop, rb[0], 1.0);
        }
    }
    p.shade(-l - 1.0, -BH - 1.0, l + 1.0, BH + 1.0, |x, y, _o| {
        let ax = x.abs();
        let v = y;
        if ax > l || v.abs() > BH {
            return 0;
        }
        let e = js::min(l - ax, BH - v.abs());
        if e < 1.0 {
            return rb[0];
        }
        if v < -BH + 2.0 {
            return rb[5];
        }
        if v > BH - 2.0 {
            return rb[1];
        }
        // gold stitching just inside the top and bottom edges
        if ((v + BH - 2.5).abs() < 0.5 || (v - BH + 3.5).abs() < 0.5) && (x + 0.5).floor() % 3.0 != 0.0 && ax < l - 3.0 {
            return g[3];
        }
        if v < -1.0 {
            rb[4]
        } else {
            rb[3]
        }
    });
    // while it unrolls, the rolled-up ends ride its edges
    if tails < 0.02 {
        for s in [-1.0, 1.0] {
            let x = js::round(s * l);
            p.rect(x - 2.0, -BH - 2.0, 4.0, BH * 2.0 + 4.0, rb[0], 1.0);
            p.rect(x - 1.0, -BH - 1.0, 1.0, BH * 2.0 + 2.0, rb[4], 1.0);
            p.rect(x, -BH - 1.0, 1.0, BH * 2.0 + 2.0, rb[2], 1.0);
            p.px(x - 1.0, -BH - 1.0, rb[6]);
        }
    }
}

// a gold seal: a scalloped rim, a lit face with an inner ring, and a check mark drawn on in progress k
#[allow(clippy::too_many_arguments)]
fn seal(p: &mut Painter, g: &[u32], x: f64, y: f64, r: f64, sx: f64, sy: f64, white: bool, k: f64) {
    let m = r * 1.25 + 2.0;
    p.shade(x - m * sx, y - m * sy, x + m * sx, y + m * sy, |px, py, _o| {
        let dx = (px - x) / sx;
        let dy = (py - y) / sy;
        let d = js::hypot(dx, dy);
        let an = js::atan2(dy, dx);
        let edge = r * (1.0 + SEAL[1] * js::cos(an * 14.0));
        if d > edge {
            return 0;
        }
        if white {
            return if edge - d < 1.0 { g[5] } else { WHITE };
        }
        if edge - d < 1.0 {
            return g[0];
        }
        let l = -(dx * 0.6 + dy * 0.8) / r;
        if edge - d < 3.0 {
            return if l > 0.3 { g[6] } else if l > -0.3 { g[5] } else { g[3] };
        }
        if (d - r * 0.66).abs() < 0.5 {
            return if l > 0.0 { g[3] } else { g[2] };
        }
        if l > 0.45 {
            g[7]
        } else if l > 0.1 {
            g[6]
        } else if l > -0.35 {
            g[5]
        } else {
            g[4]
        }
    });
    if white || k <= 0.0 {
        return;
    }
    // the check: a short stroke down, a long one up, white with a dark edge
    let pts: Vec<[f64; 2]> = [[-5.0, 0.0], [-1.5, 3.5], [5.5, -4.5]].iter().map(|&[a, b]| [x + a * sx, y + b * sy]).collect();
    let len1 = js::hypot(pts[1][0] - pts[0][0], pts[1][1] - pts[0][1]);
    let len2 = js::hypot(pts[2][0] - pts[1][0], pts[2][1] - pts[1][1]);
    let done = k * (len1 + len2);
    let segs = [(pts[0], pts[1], js::min(1.0, done / len1)), (pts[1], pts[2], clamp01((done - len1) / len2))];
    for (w, c) in [(4.2, g[0]), (2.4, WHITE)] {
        for &(a, b, u) in &segs {
            if u > 0.0 {
                p.beam(a[0], a[1], a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, w, c, 1.0);
            }
        }
    }
}

struct Sat {
    x: f64,
    y: f64,
    t0: f64,
    dur: f64,
    l: f64,
}

struct QuestComplete {
    g: Vec<u32>,
    rb: Vec<u32>,
    r: Rng,
    seed: f64,
    ps: Particles,
    mote_ps: Particles,
    text_glow: f64,
    seal_glow: f64,
    sparkles_glow: f64,
    glyphs: Vec<Letter>,
    tx: f64,
    sats: Vec<Sat>,
    t: f64,
    stamped: bool,
    popped: bool,
    step: f64,
    shake: f64,
    stamp_stars: usize,
    motes: f64,
    pop_stars: usize,
}

const TS: f64 = 2.0;
const TY: f64 = -5.0;
const END: f64 = DUR - 0.05;

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let g = fit(&o.ramp("palette"), 8);
    let rb = fit(&o.ramp("ribbon"), 7);
    let r = Rng::new(o.num("seed"));
    let particles = |glow: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![g[7], g[6], g[5], g[3]]), ..Default::default() });
        ps.glow[P::STAR as usize] = glow;
        ps
    };
    // the seal's stars and the banner's motes are different groups
    let (ps, mote_ps) = (particles(o.num("seal_glow")), particles(o.num("sparkles_glow")));
    let word = spell(&o.text("text"), "mini");
    let tw = word.w * TS;
    let tx = -tw / 2.0 - 4.0;
    let glyphs = word.letters.iter().filter(|l| l.g.is_some()).copied().collect();
    let ns = o.num("sats") as usize;
    let sats = (0..ns)
        .map(|i| {
            let fi = i as f64;
            let x = (fi / (ns as f64 - 1.0) - 0.5) * SATS[0] + r.range(-SATS[1], SATS[1]);
            let y = (if i % 2 != 0 { 1.0 } else { -1.0 }) * r.range(15.0, SATS[2]);
            let t0 = STAMP + 0.12 + fi * 0.12 + r.range(0.0, 0.04);
            let dur = r.range(0.3, 0.45);
            Sat { x, y, t0, dur, l: r.range(3.0, SATS[3]) }
        })
        .collect();
    Box::new(QuestComplete {
        g,
        rb,
        r,
        seed: o.num("seed"),
        ps,
        mote_ps,
        text_glow: o.num("text_glow"),
        seal_glow: o.num("seal_glow"),
        sparkles_glow: o.num("sparkles_glow"),
        glyphs,
        tx,
        sats,
        t: 0.0,
        stamped: false,
        popped: false,
        step: o.num("step"),
        shake: o.num("shake"),
        stamp_stars: o.num("stamp_stars") as usize,
        motes: o.num("motes"),
        pop_stars: o.num("pop_stars") as usize,
    })
}

// the ribbon at its longest with the tails at their overshoot; the typed words by their text; the seal at its biggest
// on its drop, shaken, with its ring; the sparkles round the banner; the stamp's and exit stars
fn extent(o: &Opts) -> Extent {
    let word = spell(&o.text("text"), "mini");
    let shake = shake_reach(o.num("shake"));
    let tmax = (0..=256).map(|i| ease::out_back_s(i as f64 / 256.0, 2.0)).fold(0.0, f64::max);
    let (tail, drop) = (L + TAILS[0] * tmax, TAILS[1] * tmax);
    let mut e = rect([-tail, tail], [-BH, BH + drop]).union(rect([-(L + 2.0), L + 2.0], [-BH - 2.0, BH + 2.0])).grow(1.0);
    // the letters, popped to TEXT_POP and clipped by the ribbon
    let widest = word.letters.iter().filter_map(|l| l.g.map(|_| l.w)).fold(0.0, f64::max);
    let m = (TEXT_POP - TS) * widest / 2.0;
    let tx = -word.w * TS / 2.0 - 4.0;
    let lift = (TEXT_POP - TS) * word.h / 2.0;
    let text = word_reach([(tx - m).max(-(L - 3.0) - widest - m), (tx + word.w * TS + m).min(L - 3.0 + m)], [TY - lift, TY - lift + word.h * TEXT_POP], 1.0, 0.0);
    let (tg, sg, pg) = (o.num("text_glow"), o.num("seal_glow"), o.num("sparkles_glow"));
    let text = text.plus(shake);
    e = e.union(text).union(halo_reach(text, TEXT_PX, tg));
    let smax = 1.0 + SEAL[2];
    let seal = ellipse_reach(0.0, 0.0, SEAL[0] * (1.0 + SEAL[1]) * smax, SEAL[0] * (1.0 + SEAL[1]) * smax);
    let seal = sweep(seal, [SX; 2], [SY - SEAL[3], SY]).plus(shake).union(ellipse_reach(SX, SY, (RING[0] + RING[1]) * RING[2], RING[0] + RING[1]));
    e = e.union(seal).union(halo_reach(seal, SEAL_PX, sg));
    e = e.union(ellipse_reach(SX, SY + SHADOW[0], SHADOW[1], SHADOW[2]));
    let spread = SATS[0] / 2.0 + SATS[1];
    let sats = rect([-spread, spread], [-SATS[2], SATS[2]]).grow(4.0 + 2.0 * SATS[3]);
    e = e.union(sats).union(halo_reach(sats, SPARKLE_PX, pg));
    if o.num("stamp_stars") > 0.0 {
        let f = Fly::at(SX, SY, STAMP_STARS[4]).x(-STAMP_STARS[0], STAMP_STARS[0]).y(-STAMP_STARS[0], STAMP_STARS[0]);
        let (left, right) = (skewed(f, [PI / 2.0, 3.0 * PI / 2.0], [40.0, STAMP_STARS[1]], 1.0, STAMP_STARS[3], 0.0, |f| twinkle(f, STAMP_STARS[5])), skewed(f, [-PI / 2.0, PI / 2.0], [40.0 * STAMP_STARS[2], STAMP_STARS[1] * STAMP_STARS[2]], 1.0, STAMP_STARS[3], 0.0, |f| twinkle(f, STAMP_STARS[5])));
        let stars = left.union(right);
        e = e.union(stars).union(halo_reach(stars, STAR_PX, sg));
    }
    if o.num("motes") > 0.0 {
        let motes = twinkle(&Fly::over([-L, L], [-BH, BH], [-MOTES[0], MOTES[0]], [-MOTES[1], -8.0], MOTES[2]), 0.6);
        e = e.union(motes).union(halo_reach(motes, STAR_PX, pg));
    }
    if o.num("pop_stars") > 0.0 {
        let f = Fly::at(SX, SY, POP_STARS[2]).x(-POP_STARS[0], POP_STARS[0]).y(-POP_STARS[0], POP_STARS[0]);
        let stars = skewed(f, [0.0, TAU], [40.0, POP_STARS[1]], 1.0, 1.0, 0.0, |f| twinkle(f, POP_STARS[3]));
        e = e.union(stars).union(halo_reach(stars, STAR_PX, sg));
    }
    e
}

impl Sim for QuestComplete {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (g, r) = (&self.g, &self.r);
        self.t += dt;
        let t = self.t;
        if !self.stamped && t >= STAMP {
            self.stamped = true;
            for i in 0..self.stamp_stars {
                let an = (i as f64 / self.stamp_stars as f64) * TAU + r.range(-0.2, 0.2);
                let sp = r.range(40.0, STAMP_STARS[1]) * (if js::cos(an) > 0.0 { STAMP_STARS[2] } else { 1.0 });
                let life = r.range(0.25, STAMP_STARS[4]);
                let col = r.pick(&[g[7], g[6], g[5]]);
                let size = if i % 3 != 0 { 0.6 } else { r.range(1.2, STAMP_STARS[5]) };
                self.ps.spawn(P::STAR, SX + js::cos(an) * STAMP_STARS[0], SY + js::sin(an) * STAMP_STARS[0], js::cos(an) * sp, js::sin(an) * sp * STAMP_STARS[3], life, col, size, 0.0, 0);
            }
        }
        // gold motes drift up off the banner while it holds
        if t > STAMP && t < POPSEAL && r.chance(self.motes) {
            let x = r.range(-L, L);
            let y = r.range(-BH, BH);
            let vx = r.range(-MOTES[0], MOTES[0]);
            let vy = -r.range(8.0, MOTES[1]);
            let life = js::min(r.range(0.4, MOTES[2]), END - t);
            let col = r.pick(&[g[6], g[5]]);
            self.mote_ps.spawn(P::STAR, x, y, vx, vy, life, col, 0.6, 0.0, 0);
        }
        if !self.popped && t >= POPSEAL + 0.05 {
            self.popped = true;
            for i in 0..self.pop_stars {
                let an = r.range(0.0, TAU);
                let sp = r.range(40.0, POP_STARS[1]);
                let life = js::min(r.range(0.25, POP_STARS[2]), END - t);
                let col = r.pick(&[g[7], g[6]]);
                self.ps.spawn(P::STAR, SX + js::cos(an) * POP_STARS[0], SY + js::sin(an) * POP_STARS[0], js::cos(an) * sp, js::sin(an) * sp, life, col, if i % 2 != 0 { 0.6 } else { POP_STARS[3] }, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.mote_ps.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (g, rb, t) = (&self.g, &self.rb, self.t);
        let [jx, jy] = shake(t, self.shake, STAMP, 0.18, self.seed, 32.0);
        // the ribbon unrolls from the middle, and rolls back up at the end
        let l = L * (if t < ROLL { ease::out_cubic(seg(t, 0.0, OPEN)) } else { 1.0 - ease::in_cubic(seg(t, ROLL, ROLL + 0.26)) });
        let tails = seg(t, OPEN - 0.02, OPEN + 0.12) * (if t < ROLL { 1.0 } else { 0.0 });
        let sh = seg(t, 1.2, 1.5);
        let shine = if sh > 0.0 && sh < 1.0 { Some(-L - 10.0 + (2.0 * L + 20.0) * sh) } else { None };
        ribbon(p, rb, g, l, ease::out_back_s(tails, 2.0), t);
        if let Some(shine) = shine {
            let mut y = -BH + 1.0;
            while y < BH {
                let x = shine + (y + BH) * 0.6;
                if x.abs() < l - 2.0 {
                    p.px(x, y, rb[6]);
                    p.px(x + 1.0, y, rb[5]);
                }
                y += 1.0;
            }
        }
        // the words type on, each letter popping in white, clipped by the ribbon as it rolls away
        let mut items = Vec::new();
        for (i, lt) in self.glyphs.iter().enumerate() {
            let u = t - (TYPE + i as f64 * self.step);
            let x = self.tx + lt.x * TS + jx;
            if u < 0.0 || (x + lt.w).abs() > l - 3.0 {
                continue;
            }
            let s = if u < 0.035 { TEXT_POP } else { TS };
            items.push(WordItem {
                g: lt.g.unwrap(),
                x: x - ((s - TS) * lt.w) / 2.0,
                y: TY + jy - ((s - TS) * 5.0) / 2.0,
                sx: s,
                sy: s,
                a: 1.0,
                flash: if u < 0.07 { 1.0 } else { 0.0 },
                slant: 0.0,
            });
        }
        // the words glow once the banner is open, until it rolls up
        let open = seg(t, 0.2, 0.5) * (1.0 - seg(t, ROLL, ROLL + 0.2));
        p.glowing(self.text_glow * open, |p| draw_word(p, &items, &WordStyle { fill: vec![g[4], g[5], g[6], g[7]], edge: Some(WHITE), under: Some(g[3]), outline: rb[0], shadow: rb[1], ..WordStyle::default() }));
        // the seal: drops in big and faint, stamps with a squash and a flash, ticks, pops at the end
        let dk = seg(t, STAMP - 0.12, STAMP);
        let pk = t - POPSEAL;
        if dk > 0.0 && pk < 0.08 {
            let fall = 1.0 - ease::in_quad(dk);
            let sq = js::exp(-(t - STAMP) * 30.0) * (if t >= STAMP { 1.0 } else { 0.0 });
            let s = 1.0 + SEAL[2] * fall;
            let mut sx = s * (1.0 + SEAL[4] * sq);
            let mut sy = s * (1.0 - SEAL[4] * sq);
            if pk > 0.0 {
                sx = 1.0 + SEAL[5] * (pk / 0.08);
                sy = sx;
            }
            let white = (STAMP..STAMP + 0.05).contains(&t) || pk > 0.0;
            if dk < 1.0 {
                p.ellipse(SX, SY + SHADOW[0], SHADOW[1] * (1.0 - 0.3 * fall), SHADOW[2], rb[0], 0.5 * dk);
            }
            p.glowing(self.seal_glow * (1.0 + if white { SEAL_FLASH } else { 0.0 }), |p| seal(p, g, SX + jx, SY - SEAL[3] * fall + jy, SEAL[0], sx, sy, white, seg(t, STAMP + 0.08, STAMP + 0.24)));
        }
        let rk = (t - STAMP) / 0.3;
        let rr = RING[0] + RING[1] * ease::out_cubic(rk);
        if rk > 0.0 && rk < 1.0 {
            p.glowing(self.seal_glow * (1.0 - rk), |p| p.ellipse(SX, SY, rr * RING[2], rr, if rk < 0.3 { WHITE } else { g[5] }, |d: f64, _: f64| if d > 1.0 - 1.4 / rr { 1.2 - rk } else { 0.0 }));
        }
        // stars pop round the banner one after another
        for s in &self.sats {
            let u = (t - s.t0) / s.dur;
            if u > 0.0 && u < 1.0 {
                p.glowing(self.sparkles_glow, |p| sparkle(p, s.x, s.y, s.l * js::pow(js::sin(u * PI), 0.7), g[6], g[5], 0.0));
            }
        }
        p.glowing(1.0, |p| {
            self.ps.draw(p, None);
            self.mote_ps.draw(p, None);
        });
    }
}
