use super::lib_::{draw_word, shake, spell, Word, WordItem, WordStyle};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Combo counter",
        desc: "x5 COMBO rockets in on streaming speed lines, smearing, and slams to a stop: a white flash, a ring, sparks; it pulses while a timer bar drains, then whooshes out.",
        tags: &["ui", "combo", "counter", "combat", "text", "one-shot"],
        size: [208.0, 100.0],
        origin: [104.0, 50.0],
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
            "seed": 6
        }"##,
        controls: &[
            Control { key: "count", label: "Combo count", group: "Counter", help: "The number shown.", kind: ControlKind::Count { min: 1, max: 99 } },
            Control { key: "hold", label: "Hold time", group: "Timing", help: "Seconds before the combo whooshes out.", kind: ControlKind::Num { min: 0.7, max: 1.1, step: 0.05 } },
            Control { key: "shake", label: "Slam shake", group: "Slam", help: "How hard the screen shakes when it lands.", kind: ControlKind::Num { min: 0.0, max: 6.0, step: 0.5 } },
            Control { key: "rays", label: "Slam spikes", group: "Slam", help: "Spikes of the white star behind the slam.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "sparks", label: "Slam sparks", group: "Slam", help: "Sparks thrown out when it lands.", kind: ControlKind::Count { min: 1, max: 50 } },
            Control { key: "lines", label: "Speed lines", group: "Motion", help: "Comic speed lines streaming behind it.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "whoosh", label: "Exit streaks", group: "Motion", help: "Streaks left behind as it whooshes out.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "twinkle", label: "Twinkle", group: "Sparkle", help: "Chance per frame of a sparkle popping off the count.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.02 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Text and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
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
        let y = js::round((rand!(f, i, 1) - 0.5) * 60.0);
        let l = 16.0 + rand!(f, i, 2) * 50.0;
        let x = (rand!(f, i, 4) - 0.5) * 190.0;
        let x0 = js::max(-100.0, x - l / 2.0);
        let x1 = js::min(100.0, x + l / 2.0);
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
    lights: Lights,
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
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    let lights = Lights::new();
    let big = spell(&format!("x{}", js::num_to_string(js::round(o.num("count")))), "big");
    let lab = spell(&o.text("label"), "big");
    let w = big.w * BS + 4.0 + lab.w * LS;
    let x0 = -w / 2.0;
    let nr = o.num("rays") as usize;
    let spikes = (0..nr).map(|i| [(i as f64 / nr as f64) * TAU + r.range(-0.15, 0.15), r.range(14.0, 24.0)]).collect();
    Box::new(ComboCounter {
        c,
        r,
        shadow,
        seed: o.num("seed"),
        ps,
        lights,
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

impl ComboCounter {
    #[allow(clippy::too_many_arguments)]
    fn layout(&self, dx: f64, pulse: f64, stretch: f64, flash: f64, a: f64) -> Vec<WordItem> {
        let (big, lab, x0) = (&self.big, &self.lab, self.x0);
        let bs = BS * (1.0 + 0.12 * pulse);
        let mut items = Vec::new();
        let bx = x0 + dx - (big.w * BS * (stretch - 1.0)) / 2.0;
        let by = BASE - 7.0 * bs;
        for l in &big.letters {
            if let Some(g) = l.g {
                items.push(WordItem { g, x: bx + l.x * BS * stretch, y: by, sx: BS * stretch, sy: bs, slant: 1.0, flash, a });
            }
        }
        let lx = x0 + dx + big.w * BS * stretch + 4.0;
        for l in &lab.letters {
            if let Some(g) = l.g {
                items.push(WordItem { g, x: lx + l.x * LS * stretch, y: BASE - 7.0 * LS, sx: LS * stretch, sy: LS, slant: 0.5, flash, a });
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
            self.lights.add(0.0, 0.0, 70.0, c[5], 0.7, 0.4);
            self.lights.add(-20.0, 0.0, 34.0, WHITE, 0.8, 0.1);
            for _ in 0..self.sparks {
                let an = r.range(-1.2, 1.2) + (if r.chance(0.3) { PI } else { 0.0 });
                let sp = r.range(120.0, 300.0);
                let x = r.range(-20.0, 20.0);
                let y = r.range(-8.0, 8.0);
                let life = r.range(0.12, 0.3);
                self.ps.spawn(P::SPARK, x, y, js::cos(an) * sp, js::sin(an) * sp * 0.6 - 20.0, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // sparkles pop off the count on its beat
        if t > BEAT && t < self.hold && r.chance(self.twinkle) {
            let x = self.x0 + r.range(0.0, self.big.w * BS);
            let y = BASE - r.range(0.0, 30.0);
            let vx = r.range(-10.0, 10.0);
            let vy = -r.range(5.0, 20.0);
            let life = r.range(0.25, 0.45);
            let col = r.pick(&[c[7], c[6]]);
            let size = if r.chance(0.3) { 1.6 } else { 0.6 };
            self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        if !self.out && t >= self.hold + 0.06 {
            self.out = true;
            for _ in 0..self.whoosh {
                let x = r.range(-50.0, 30.0);
                let y = r.range(-14.0, 10.0);
                let vx = r.range(220.0, 320.0);
                let vy = r.range(-10.0, 10.0);
                let life = r.range(0.06, 0.14);
                let col = r.pick(&[c[7], c[6]]);
                self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, 1.0, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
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
            let kk = if hk < 0.035 { 1.0 } else { 1.3 };
            for &[an, l] in &self.spikes {
                let ca = js::cos(an) * 1.4;
                let sa = js::sin(an);
                if kk == 1.0 {
                    p.beam(cx, 0.0, cx + ca * l, sa * l, 3.0, |u: f64, _: f64| if u < 0.5 { WHITE } else { c[6] }, 1.0);
                } else {
                    p.line(cx + ca * l * 0.5, sa * l * 0.5, cx + ca * l * kk, sa * l * kk, c[5], 1.0);
                }
            }
        }
        let rk = (t - HIT) / 0.32;
        if rk > 0.0 && rk < 1.0 {
            let r = 20.0 + 34.0 * ease::out_cubic(rk);
            p.ellipse(sx, sy, r * 1.5, r * 0.75, if rk < 0.3 { WHITE } else { c[5] }, |d: f64, _: f64| if d > 1.0 - 1.5 / (r * 0.75) { 1.25 - rk } else { 0.0 });
        }
        self.ps.draw(p, None);
        // the words: smeared while they fly, white on the slam, a pulse on the beat, a drained timer underneath
        let x = x_at(t, hold);
        let moving = t < HIT || t > hold + 0.06;
        let stretch = if moving { if t < HIT { 1.22 } else { 1.12 } } else { 1.0 };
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
            draw_word(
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
            );
            // the combo timer: a thin bar under the words, draining until it goes
            let bk = seg(t, HIT + 0.1, HIT + 0.2) * (if t > hold { 0.0 } else { 1.0 });
            if bk > 0.0 {
                let bw = w * bk;
                let left = 1.0 - seg(t, HIT + 0.2, hold);
                let bx = x0 + x + sx;
                let by = BASE + 5.0 + sy;
                p.rect(bx - 1.0, by - 1.0, bw + 2.0, 4.0, c[0], 1.0);
                p.rect(bx, by, bw, 2.0, c[1], 1.0);
                if left > 0.0 {
                    p.rect(bx, by, bw * left, 2.0, c[5], 1.0);
                    p.rect(bx, by, bw * left, 1.0, c[6], 1.0);
                    p.px(bx + bw * left - 1.0, by, WHITE);
                }
            }
        }
        p.glow(sx - 20.0, 0.0, 60.0, c[4], 0.2 * a + (if (HIT..HIT + 0.15).contains(&t) { 0.5 * (1.0 - (t - HIT) / 0.15) } else { 0.0 }) + 0.25 * pulse);
        let g = (t - 0.86) / 0.22;
        if g > 0.0 && g < 1.0 {
            sparkle(p, x0 + w - 2.0, BASE - 14.0, 6.0 * js::sin(g * PI), c[7], c[5], 0.5);
        }
        self.lights.draw(p);
    }
}
