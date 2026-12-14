use super::lib_::{draw_word, shake, shake_reach, skewed, spell, word_reach, Word, WordItem, WordStyle};
use pixelfx::core::bounds::{box_reach, ellipse_reach, halo_reach, mote, reach, rect, spark, twinkle, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Combo counter",
        desc: "x5 COMBO rockets in on streaming speed lines, smearing, and slams to a stop: a white flash, a ring, sparks; it pulses while a timer bar drains, then whooshes out.",
        tags: &["ui", "combo", "counter", "combat", "text", "one-shot"],
        canvas: reach!(extent),
        duration: 1.45,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#1a0516", "#3d0a33", "#701560", "#b0228f", "#f53cd1", "#ff86e6", "#ffd2f6", "#ffffff"],
            "count": 5,
            "label": "COMBO",
            "hold": 1.1,
            "shake": 3,
            "lines": 18,
            "rays": 10,
            "sparks": 26,
            "twinkle": 0.1,
            "whoosh": 10,
            "counter_glow": 1,
            "slam_glow": 1,
            "motion_glow": 1,
            "sparkle_glow": 1,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "count", label: "Combo count", group: "Counter", help: "The number shown.", kind: ControlKind::Count { min: 1, max: 99 } },
            Control::glow("counter_glow", "Counter"),
            Control { key: "hold", label: "Hold time", group: "Timing", help: "Seconds before the combo whooshes out.", kind: ControlKind::Num { min: 0.7, max: 1.1, step: 0.05 } },
            Control { key: "shake", label: "Slam shake", group: "Slam", help: "How hard the screen shakes when it lands.", kind: ControlKind::Num { min: 0.0, max: 6.0, step: 0.5 } },
            Control { key: "rays", label: "Slam spikes", group: "Slam", help: "Spikes of the white star behind the slam.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "sparks", label: "Slam sparks", group: "Slam", help: "Sparks thrown out when it lands.", kind: ControlKind::Count { min: 1, max: 50 } },
            Control::glow("slam_glow", "Slam"),
            Control { key: "lines", label: "Speed lines", group: "Motion", help: "Comic speed lines streaming behind it.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "whoosh", label: "Exit streaks", group: "Motion", help: "Streaks left behind as it whooshes out.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("motion_glow", "Motion"),
            Control { key: "twinkle", label: "Twinkle", group: "Sparkle", help: "Chance per frame of a sparkle popping off the count.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.02 } },
            Control::glow("sparkle_glow", "Sparkle"),
            Control { key: "palette", label: "Colours", group: "Colour", help: "Text and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const HIT: f64 = 0.1;
const BEAT: f64 = 0.5;
const BS: f64 = 4.0;
const LS: f64 = 2.0;
const BASE: f64 = 12.0;
// what reaches: the speed lines (y span, half width), the slam star (shortest spike, longest, slam stretch, x
// stretch) and ring (start, growth, x radius, y radius), the words (smear in, smear out, beat pulse, lean of the
// count and of the label), the timer bar (below the base, height), the slam sparks (spread, top speed, x, y, life,
// y squash, lift), the sparkles off the count (rise y, x speed, rise speed, life, size), the exit streaks, the
// glow of the count (extra light at the slam, on the beat) and the sparkle (x, y, arm)
const LINE: [f64; 2] = [60.0, 100.0];
const SPIKE: [f64; 4] = [14.0, 24.0, 1.3, 1.4];
const RING: [f64; 4] = [20.0, 34.0, 1.5, 0.75];
const SMEAR: [f64; 2] = [1.22, 1.12];
const PULSE: f64 = 0.12;
const SLANT: [f64; 2] = [1.0, 0.5];
const BAR: [f64; 2] = [5.0, 4.0];
const SPARKS: [f64; 7] = [1.2, 300.0, 20.0, 8.0, 0.3, 0.6, 20.0];
const TWINKLES: [f64; 5] = [30.0, 10.0, 20.0, 0.45, 1.6];
const WHOOSH: [f64; 7] = [-50.0, 30.0, -14.0, 10.0, 320.0, 10.0, 0.14];
const GLOW: [f64; 2] = [2.5, 1.25];
// the most pixels that sit within one block of the halo's cells: the words, the slam, a star, a mote
const COUNTER_PX: f64 = 600.0;
const SLAM_PX: f64 = 150.0;
const STAR_PX: f64 = 17.0;
const MOTE_PX: f64 = 3.0;
const SPARKLE: [f64; 3] = [-2.0, -14.0, 6.0];

// a burst of speed lines across the frame, re-thrown every frame like a comic panel; k fades them
fn speed_lines(p: &mut Painter, c: &[u32], t: f64, k: f64, dir: f64, n: usize) {
    if k <= 0.02 {
        return;
    }
    let f = (t * 30.0).floor();
    for i in 0..n {
        if rand!(f, i, 3) > k {
            continue;
        }
        let y = js::round((rand!(f, i, 1) - 0.5) * LINE[0]);
        let l = 16.0 + rand!(f, i, 2) * 50.0;
        let x = (rand!(f, i, 4) - 0.5) * 190.0;
        let x0 = js::max(-LINE[1], x - l / 2.0);
        let x1 = js::min(LINE[1], x + l / 2.0);
        let dv = move |u: f64| if dir > 0.0 { u } else { 1.0 - u };
        p.line(
            x0,
            y,
            x1,
            y,
            |u: f64| if dv(u) > 0.75 { WHITE } else if dv(u) > 0.35 { c[6] } else { c[4] },
            |u: f64| if dv(u) < 0.25 { 0.6 } else { 1.0 },
        );
    }
}

struct ComboCounter {
    c: Vec<u32>,
    r: Rng,
    shadow: u32,
    seed: f64,
    ps: Particles,
    counter_glow: f64,
    slam_glow: f64,
    sparkle_glow: f64,
    big: Word,
    lab: Word,
    w: f64,
    x0: f64,
    spikes: Vec<[f64; 2]>,
    t: f64,
    hit: bool,
    out: bool,
    hold: f64,
    shake: f64,
    lines: usize,
    sparks: usize,
    twinkle: f64,
    whoosh: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let shadow = scale(c[0], 0.5);
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    ps.glow[P::SPARK as usize] = o.num("slam_glow");
    ps.glow[P::STAR as usize] = o.num("sparkle_glow");
    ps.glow[P::MOTE as usize] = o.num("motion_glow");
    let big = spell(&format!("x{}", js::num_to_string(js::round(o.num("count")))), "big");
    let lab = spell(&o.text("label"), "big");
    let w = big.w * BS + 4.0 + lab.w * LS;
    let x0 = -w / 2.0;
    let nr = o.num("rays") as usize;
    let spikes = (0..nr).map(|i| [(i as f64 / nr as f64) * TAU + r.range(-0.15, 0.15), r.range(SPIKE[0], SPIKE[1])]).collect();
    Box::new(ComboCounter {
        c,
        r,
        shadow,
        seed: o.num("seed"),
        ps,
        counter_glow: o.num("counter_glow"),
        slam_glow: o.num("slam_glow"),
        sparkle_glow: o.num("sparkle_glow"),
        big,
        lab,
        w,
        x0,
        spikes,
        t: 0.0,
        hit: false,
        out: false,
        hold: o.num("hold"),
        shake: o.num("shake"),
        lines: o.num("lines") as usize,
        sparks: o.num("sparks") as usize,
        twinkle: o.num("twinkle"),
        whoosh: o.num("whoosh") as usize,
    })
}

// where the words sit: rocketing in from the left, overshooting, settling; whooshing out to the right
fn x_at(t: f64, out: f64) -> f64 {
    let t = js::max(0.0, t);
    if t < HIT {
        return -32.0 * js::pow(1.0 - t / HIT, 2.0);
    }
    if t < out {
        return 7.0 * js::exp(-(t - HIT) * 18.0) * js::sin((t - HIT) * 34.0);
    }
    let u = seg(t, out, out + 0.2);
    if u < 0.3 {
        -4.0 * ease::out_quad(u / 0.3)
    } else {
        -4.0 + 24.0 * ease::in_quad((u - 0.3) / 0.7)
    }
}

// the words over the whole run: each frame's smear, pulse and place (and the afterimages' places), at the biggest
// the count and label can be, shaken; then the bar, lines, slam, sparks and lights
fn extent(o: &Opts) -> Extent {
    let big = spell(&format!("x{}", js::num_to_string(js::round(o.num("count")))), "big");
    let lab = spell(&o.text("label"), "big");
    let (hold, w) = (o.num("hold"), big.w * BS + 4.0 + lab.w * LS);
    let x0 = -w / 2.0;
    let mut moved = ellipse_reach(0.0, 0.0, (RING[0] + RING[1]) * RING[2], (RING[0] + RING[1]) * RING[3]);
    let mut dt = 0.0;
    while dt <= 1.45 {
        let t = dt;
        dt += SIM_STEP;
        let pulse = js::exp(-js::pow((t - BEAT) / 0.05, 2.0));
        let stretch = if t < HIT { SMEAR[0] } else if t > hold + 0.06 { SMEAR[1] } else { 1.0 };
        let bs = BS * (1.0 + PULSE * pulse);
        for dx in [x_at(t, hold), x_at(t - 0.03, hold), x_at(t + 0.03, hold), x_at(t - 0.015, hold), x_at(t + 0.015, hold)] {
            let bx = x0 + dx - (big.w * BS * (stretch - 1.0)) / 2.0;
            let lx = x0 + dx + big.w * BS * stretch + 4.0;
            moved = moved.union(word_reach([bx, bx + big.w * BS * stretch], [BASE - 7.0 * bs, BASE], 2.0, SLANT[0] * big.h));
            moved = moved.union(word_reach([lx, lx + lab.w * LS * stretch], [BASE - 7.0 * LS, BASE], 2.0, SLANT[1] * lab.h));
            moved = moved.union(rect([x0 + dx - 1.0, x0 + dx + w + 1.0], [BASE + BAR[0] - 1.0, BASE + BAR[0] - 1.0 + BAR[1]]));
        }
    }
    let shake = shake_reach(o.num("shake"));
    let (cg, sg, mg, pg) = (o.num("counter_glow"), o.num("slam_glow"), o.num("motion_glow"), o.num("sparkle_glow"));
    let words = moved.plus(shake);
    let mut e = words.union(box_reach(-LINE[1], -LINE[0] / 2.0, LINE[1], LINE[0] / 2.0)).union(halo_reach(words, COUNTER_PX, cg));
    let (cx, l) = (x0 + big.w * BS / 2.0, SPIKE[1] * SPIKE[2]);
    let slam = if o.num("rays") > 0.0 { rect([cx - l * SPIKE[3], cx + l * SPIKE[3]], [-l, l]).grow(3.0) } else { Extent::ZERO };
    let slam = slam.union(ellipse_reach(0.0, 0.0, (RING[0] + RING[1]) * RING[2], (RING[0] + RING[1]) * RING[3])).plus(shake);
    e = e.union(slam).union(halo_reach(slam, SLAM_PX, sg));
    e = e.union(reach(x0 + w + SPARKLE[0], BASE + SPARKLE[1], SPARKLE[2] + 1.0));
    let sparks = Fly::at(0.0, 0.0, SPARKS[4]).x(-SPARKS[2], SPARKS[2]).y(-SPARKS[3], SPARKS[3]);
    for a in [[-SPARKS[0], SPARKS[0]], [PI - SPARKS[0], PI + SPARKS[0]]] {
        let s = skewed(sparks, a, [120.0, SPARKS[1]], 1.0, SPARKS[5], SPARKS[6], |f| spark(f, f64::INFINITY));
        e = e.union(s).union(halo_reach(s, 8.0, sg));
    }
    let tw = twinkle(&Fly::over([x0, x0 + big.w * BS], [BASE - TWINKLES[0], BASE], [-TWINKLES[1], TWINKLES[1]], [-TWINKLES[2], -5.0], TWINKLES[3]), TWINKLES[4]);
    let wh = mote(&Fly::over([WHOOSH[0], WHOOSH[1]], [WHOOSH[2], WHOOSH[3]], [220.0, WHOOSH[4]], [-WHOOSH[5], WHOOSH[5]], WHOOSH[6]), 1.0);
    e.union(tw).union(halo_reach(tw.union(reach(x0 + w + SPARKLE[0], BASE + SPARKLE[1], SPARKLE[2] + 1.0)), STAR_PX, pg)).union(wh).union(halo_reach(wh, MOTE_PX, mg))
}

impl ComboCounter {
    #[allow(clippy::too_many_arguments)]
    fn layout(&self, dx: f64, pulse: f64, stretch: f64, flash: f64, a: f64) -> Vec<WordItem> {
        let (big, lab, x0) = (&self.big, &self.lab, self.x0);
        let bs = BS * (1.0 + PULSE * pulse);
        let mut items = Vec::new();
        let bx = x0 + dx - (big.w * BS * (stretch - 1.0)) / 2.0;
        let by = BASE - 7.0 * bs;
        for l in &big.letters {
            if let Some(g) = l.g {
                items.push(WordItem { g, x: bx + l.x * BS * stretch, y: by, sx: BS * stretch, sy: bs, slant: SLANT[0], flash, a });
            }
        }
        let lx = x0 + dx + big.w * BS * stretch + 4.0;
        for l in &lab.letters {
            if let Some(g) = l.g {
                items.push(WordItem { g, x: lx + l.x * LS * stretch, y: BASE - 7.0 * LS, sx: LS * stretch, sy: LS, slant: SLANT[1], flash, a });
            }
        }
        items
    }
}

impl Sim for ComboCounter {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        let t = self.t;
        if !self.hit && t >= HIT {
            self.hit = true;
            for _ in 0..self.sparks {
                let an = r.range(-SPARKS[0], SPARKS[0]) + (if r.chance(0.3) { PI } else { 0.0 });
                let sp = r.range(120.0, SPARKS[1]);
                let x = r.range(-SPARKS[2], SPARKS[2]);
                let y = r.range(-SPARKS[3], SPARKS[3]);
                let life = r.range(0.12, SPARKS[4]);
                self.ps.spawn(P::SPARK, x, y, js::cos(an) * sp, js::sin(an) * sp * SPARKS[5] - SPARKS[6], life, WHITE, 1.0, 0.0, 0);
            }
        }
        // sparkles pop off the count on its beat
        if t > BEAT && t < self.hold && r.chance(self.twinkle) {
            let x = self.x0 + r.range(0.0, self.big.w * BS);
            let y = BASE - r.range(0.0, TWINKLES[0]);
            let vx = r.range(-TWINKLES[1], TWINKLES[1]);
            let vy = -r.range(5.0, TWINKLES[2]);
            let life = r.range(0.25, TWINKLES[3]);
            let col = r.pick(&[c[7], c[6]]);
            let size = if r.chance(0.3) { TWINKLES[4] } else { 0.6 };
            self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        if !self.out && t >= self.hold + 0.06 {
            self.out = true;
            for _ in 0..self.whoosh {
                let x = r.range(WHOOSH[0], WHOOSH[1]);
                let y = r.range(WHOOSH[2], WHOOSH[3]);
                let vx = r.range(220.0, WHOOSH[4]);
                let vy = r.range(-WHOOSH[5], WHOOSH[5]);
                let life = r.range(0.06, WHOOSH[6]);
                let col = r.pick(&[c[7], c[6]]);
                self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, 1.0, 0.0, 0);
            }
        }
        self.ps.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, x0, w) = (&self.c, self.t, self.x0, self.w);
        let (big_w, hold) = (self.big.w, self.hold);
        let [sx, sy] = shake(t, self.shake, HIT, 0.25, self.seed, 32.0);
        // speed lines stream behind it as it rockets in, and again as it leaves
        let k = if t < HIT {
            1.0
        } else if t < hold {
            js::max(0.0, 1.0 - (t - HIT) / 0.35) * 0.9
        } else {
            seg(t, hold + 0.04, hold + 0.12) * (1.0 - seg(t, hold + 0.18, hold + 0.3))
        };
        speed_lines(p, c, t, k, if t >= hold { -1.0 } else { 1.0 }, self.lines);
        // the slam: a spiky white star behind the count for two frames, then a ring rolling out
        let hk = t - HIT;
        if (0.0..0.07).contains(&hk) {
            let cx = x0 + (big_w * BS) / 2.0;
            let kk = if hk < 0.035 { 1.0 } else { SPIKE[2] };
            p.glowing(self.slam_glow, |p| {
                for &[an, l] in &self.spikes {
                    let ca = js::cos(an) * SPIKE[3];
                    let sa = js::sin(an);
                    if kk == 1.0 {
                        p.beam(cx, 0.0, cx + ca * l, sa * l, 3.0, |u: f64, _: f64| if u < 0.5 { WHITE } else { c[6] }, 1.0);
                    } else {
                        p.line(cx + ca * l * 0.5, sa * l * 0.5, cx + ca * l * kk, sa * l * kk, c[5], 1.0);
                    }
                }
            });
        }
        let rk = (t - HIT) / 0.32;
        if rk > 0.0 && rk < 1.0 {
            let r = RING[0] + RING[1] * ease::out_cubic(rk);
            p.glowing(self.slam_glow * (1.0 - rk), |p| p.ellipse(sx, sy, r * RING[2], r * RING[3], if rk < 0.3 { WHITE } else { c[5] }, |d: f64, _: f64| if d > 1.0 - 1.5 / (r * RING[3]) { 1.25 - rk } else { 0.0 }));
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
        // the words: smeared while they fly, white on the slam, a pulse on the beat, a drained timer underneath
        let x = x_at(t, hold);
        let moving = t < HIT || t > hold + 0.06;
        let stretch = if moving { if t < HIT { SMEAR[0] } else { SMEAR[1] } } else { 1.0 };
        let pulse = js::exp(-js::pow((t - BEAT) / 0.05, 2.0));
        let flash = if (HIT..HIT + 0.07).contains(&t) || pulse > 0.6 { 1.0 } else { 0.0 };
        let a = if t > hold { 1.0 - seg(t, hold + 0.08, hold + 0.2) } else if t < 0.035 { 0.5 } else { 1.0 };
        if moving && a > 0.0 {
            // two dimmer afterimages trailing the words
            for (lag, cc) in [(0.03, c[2]), (0.015, c[3])] {
                let items: Vec<WordItem> = self
                    .layout(x_at(t - (if t < HIT { lag } else { -lag }), hold) + sx, pulse, stretch, flash, a)
                    .into_iter()
                    .map(|it| WordItem { flash: 0.0, ..it })
                    .collect();
                draw_word(p, &items, &WordStyle { fill: vec![cc], edge: Some(cc), under: Some(cc), outline: 0, shadow: 0, ..WordStyle::default() });
            }
        }
        if a > 0.0 {
            let sh = seg(t, 0.62, 0.86);
            let items: Vec<WordItem> = self.layout(x + sx, pulse, stretch, flash, a).into_iter().map(|it| WordItem { y: it.y + sy, ..it }).collect();
            // brighter at the slam and on the beat
            let slam_flash = if (HIT..HIT + 0.15).contains(&t) { 1.0 - (t - HIT) / 0.15 } else { 0.0 };
            p.glowing(self.counter_glow * (a + GLOW[0] * slam_flash + GLOW[1] * pulse), |p| draw_word(
                p,
                &items,
                &WordStyle {
                    fill: vec![c[4], c[5], c[6], c[7]],
                    edge: Some(WHITE),
                    under: Some(c[3]),
                    outline: c[0],
                    ow: 2.0,
                    shadow: self.shadow,
                    shine: if sh > 0.0 && sh < 1.0 { Some(x0 - 10.0 + (w + 24.0) * sh) } else { None },
                    shine_y: Some(BASE - 28.0),
                    glint: Some(c[6]),
                },
            ));
            // the combo timer: a thin bar under the words, draining until it goes
            let bk = seg(t, HIT + 0.1, HIT + 0.2) * (if t > hold { 0.0 } else { 1.0 });
            if bk > 0.0 {
                let bw = w * bk;
                let left = 1.0 - seg(t, HIT + 0.2, hold);
                let bx = x0 + x + sx;
                let by = BASE + BAR[0] + sy;
                p.rect(bx - 1.0, by - 1.0, bw + 2.0, BAR[1], c[0], 1.0);
                p.rect(bx, by, bw, 2.0, c[1], 1.0);
                if left > 0.0 {
                    p.rect(bx, by, bw * left, 2.0, c[5], 1.0);
                    p.rect(bx, by, bw * left, 1.0, c[6], 1.0);
                    p.px(bx + bw * left - 1.0, by, WHITE);
                }
            }
        }
        let g = (t - 0.86) / 0.22;
        if g > 0.0 && g < 1.0 {
            p.glowing(self.sparkle_glow, |p| sparkle(p, x0 + w + SPARKLE[0], BASE + SPARKLE[1], SPARKLE[2] * js::sin(g * PI), c[7], c[5], 0.0));
        }
    }
}
