use super::lib_::{draw_word, shake, spell, Word, WordItem, WordStyle};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Countdown",
        desc: "3, 2, 1 slam into a timer ring that drains like a burning fuse, throwing sparks; then GO! bursts out as the ring blows into a shockwave with rays.",
        tags: &["ui", "countdown", "start", "timer", "text", "one-shot"],
        size: [152.0, 136.0],
        origin: [76.0, 68.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#0a1030", "#142a66", "#1f4fae", "#2f86e6", "#5cc4ff", "#a8e8ff", "#e6fbff", "#ffffff"],
            "go": ["#0b2410", "#16501c", "#22882a", "#3cc23a", "#7ee84c", "#c4ff8a", "#f0ffd6", "#ffffff"],
            "from": 3,
            "word": "GO!",
            "step": 0.62,
            "shake": 1,
            "sparks": 14,
            "fuse": 0.7,
            "go_sparks": 36,
            "stars": 18,
            "rays": 18,
            "ray_len": 1,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "from", label: "Count from", group: "Countdown", help: "The number the countdown starts at.", kind: ControlKind::Count { min: 1, max: 3 } },
            Control { key: "step", label: "Beat length", group: "Countdown", help: "Seconds each number stays up.", kind: ControlKind::Num { min: 0.35, max: 0.62, step: 0.01 } },
            Control { key: "shake", label: "Slam shake", group: "Countdown", help: "How hard each number shakes the ring.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "sparks", label: "Slam sparks", group: "Sparks", help: "Sparks thrown out by each number.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "fuse", label: "Fuse sparks", group: "Sparks", help: "Chance per frame of a spark off the burning head of the timer.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "go_sparks", label: "GO sparks", group: "GO!", help: "Sparks thrown out when the ring blows.", kind: ControlKind::Count { min: 0, max: 70 } },
            Control { key: "stars", label: "GO stars", group: "GO!", help: "Stars thrown out with the GO word.", kind: ControlKind::Count { min: 0, max: 36 } },
            Control { key: "rays", label: "Rays", group: "GO!", help: "Rays shooting out around the word.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "ray_len", label: "Ray length", group: "GO!", help: "How long the rays are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "palette", label: "Timer colours", group: "Colour", help: "Numbers and timer ring ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "go", label: "GO colours", group: "Colour", help: "The GO word and shockwave ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 3.1;
const R: f64 = 30.0;
const TOP: f64 = -PI / 2.0;

// the timer: a dark socket, ticks round it, and the lit arc from the burning head round to the top
#[allow(clippy::too_many_arguments)]
fn timer(p: &mut Painter, c: &[u32], x: f64, y: f64, f: f64, flash: bool, t: f64) -> f64 {
    p.ring(x, y, R + 4.0, 8.0, |v: f64, _: f64| if v < 0.13 || v > 0.87 { c[0] } else { c[1] }, 1.0);
    // a fine dotted dial inside the track, turning
    for j in 0..40 {
        let an = (j as f64 / 40.0) * TAU + t * 0.6;
        p.dot(x + js::cos(an) * (R - 6.0), y + js::sin(an) * (R - 6.0), if j % 5 != 0 { c[2] } else { c[4] }, 1.0);
    }
    let head = TOP + TAU * (1.0 - f);
    for i in 0..12 {
        let an = TOP + (i as f64 * TAU) / 12.0;
        let lit = an >= head - 1e-6 || f >= 0.999;
        let near = (an - head).abs() < 0.2 && f < 0.999;
        let ca = js::cos(an);
        let sa = js::sin(an);
        p.line(x + ca * (R + 6.0), y + sa * (R + 6.0), x + ca * (R + 8.0), y + sa * (R + 8.0), if flash || near { WHITE } else if lit { c[5] } else { c[2] }, 1.0);
    }
    if f <= 0.002 {
        return head;
    }
    p.arc(
        x,
        y,
        R + 2.0,
        5.0,
        head,
        TOP + TAU,
        |u: f64, v: f64| {
            let d = u * TAU * f;
            if flash || d < 0.1 {
                return WHITE;
            }
            if d < 0.32 {
                return if v > 0.5 { WHITE } else { c[6] };
            }
            if v > 0.75 {
                c[6]
            } else if v > 0.4 {
                c[5]
            } else if v > 0.15 {
                c[4]
            } else {
                c[3]
            }
        },
        1.0,
    );
    // light runs round the lit arc, hottest at the head
    let mut an = head + 0.25;
    while an < TOP + TAU {
        p.glow(x + js::cos(an) * (R - 0.5), y + js::sin(an) * (R - 0.5), 9.0, c[4], 0.12);
        an += 0.55;
    }
    let hx = x + js::cos(head) * (R - 0.5);
    let hy = y + js::sin(head) * (R - 0.5);
    p.glow(hx, hy, 14.0, c[5], 0.5);
    if !flash {
        sparkle(p, hx, hy, 2.0 + 1.5 * (0.5 + 0.5 * js::sin(t * 40.0)), c[6], c[5], 0.4);
    }
    head
}

struct Ray {
    a: f64,
    l: f64,
}

struct Countdown {
    c: Vec<u32>,
    g: Vec<u32>,
    rg: Rng,
    seed: f64,
    ps: Particles,
    gs: Particles,
    lights: Lights,
    go: f64,
    out: f64,
    digits: Vec<Word>,
    word: Word,
    rays: Vec<Ray>,
    t: f64,
    beat: f64,
    went: bool,
    popped: bool,
    step: f64,
    shake: f64,
    ray_len: f64,
    sparks: usize,
    go_sparks: usize,
    stars: usize,
    fuse: f64,
}

const END: f64 = DUR - 0.05;
fn size_at(u: f64, base: f64, big: f64) -> f64 {
    base + big * js::exp(-u * 26.0) * js::cos(u * 38.0)
}
fn reach(v: f64, d: f64) -> f64 {
    if v <= d * 2.2 {
        9.0
    } else {
        -js::log(1.0 - (d * 2.2) / v) / 2.2
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("go"), 8);
    let rg = Rng::new(o.num("seed"));
    let n = clamp(js::round(o.num("from")), 1.0, 3.0);
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    let gs = Particles::new(ParticlesOpts { rng: Some(rg.clone()), sparks: Some(vec![g[7], g[6], g[5], g[3]]), ..Default::default() });
    let step = o.num("step");
    let go = n * step;
    let digits = (0..n as usize).map(|i| spell(&js::num_to_string(n - i as f64), "big")).collect();
    let word = spell(&o.text("word"), "big");
    let nr = o.num("rays") as usize;
    let rays = (0..nr)
        .map(|i| {
            let a = (i as f64 / nr as f64) * TAU + rg.range(-0.06, 0.06);
            let l = if i % 2 != 0 { rg.range(10.0, 16.0) } else { rg.range(22.0, 30.0) };
            Ray { a, l }
        })
        .collect();
    Box::new(Countdown {
        c,
        g,
        rg,
        seed: o.num("seed"),
        ps,
        gs,
        lights: Lights::new(),
        go,
        out: go + 0.78,
        digits,
        word,
        rays,
        t: 0.0,
        beat: -1.0,
        went: false,
        popped: false,
        step,
        shake: o.num("shake"),
        ray_len: o.num("ray_len"),
        sparks: o.num("sparks") as usize,
        go_sparks: o.num("go_sparks") as usize,
        stars: o.num("stars") as usize,
        fuse: o.num("fuse"),
    })
}

impl Sim for Countdown {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, g, r) = (&self.c, &self.g, &self.rg);
        let (go, out) = (self.go, self.out);
        self.t += dt;
        let t = self.t;
        let i = (t / self.step).floor();
        // each number slams in: the ring refills white and throws a ring of sparks
        if t < go && i != self.beat {
            self.beat = i;
            self.lights.add(0.0, 0.0, 54.0, c[5], 0.6, 0.35);
            for j in 0..self.sparks {
                let an = (j as f64 / self.sparks as f64) * TAU + r.range(-0.1, 0.1);
                let sp = r.range(90.0, 200.0);
                let life = js::min(r.range(0.12, 0.3), reach(sp, 26.0));
                self.ps.spawn(P::SPARK, js::cos(an) * (R + 2.0), js::sin(an) * (R + 2.0), js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // the burning head of the arc spits sparks as it runs
        if t < go {
            let k = (t % self.step) / self.step;
            let f = 1.0 - seg(k, 0.06, 0.97);
            let head = TOP + TAU * (1.0 - f);
            if f > 0.01 && f < 0.99 && r.chance(self.fuse) {
                let hx = js::cos(head) * R;
                let hy = js::sin(head) * R;
                let tx = -js::sin(head);
                let ty = js::cos(head);
                let o_ = r.range(-0.4, 1.0);
                let sp = r.range(60.0, 150.0);
                let life = r.range(0.12, 0.28);
                self.ps.spawn(P::SPARK, hx, hy, (-tx * 0.8 + js::cos(head) * o_) * sp, (-ty * 0.8 + js::sin(head) * o_) * sp - 20.0, life, WHITE, 1.0, 0.0, 0);
                // and leaves cinders drifting off the burnt-out track behind it
                if r.chance(0.15) {
                    let vx = js::cos(head) * r.range(5.0, 20.0);
                    let vy = js::sin(head) * r.range(5.0, 20.0);
                    let life = r.range(0.4, 0.8);
                    self.ps.spawn(P::EMBER, hx, hy, vx, vy, life, c[5], 1.0, 0.0, 0);
                }
            }
        }
        // GO!: the ring blows out, sparks and stars everywhere
        if !self.went && t >= go {
            self.went = true;
            self.lights.add(0.0, 0.0, 70.0, WHITE, 0.9, 0.18);
            self.lights.add(0.0, 0.0, 64.0, g[5], 0.7, 0.8);
            for _ in 0..self.go_sparks {
                let an = r.range(0.0, TAU);
                let sp = r.range(120.0, 300.0);
                let life = js::min(r.range(0.18, 0.36), reach(sp, 24.0));
                self.gs.spawn(P::SPARK, js::cos(an) * R, js::sin(an) * R, js::cos(an) * sp, js::sin(an) * sp - 40.0, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.stars {
                let an = r.range(0.0, TAU);
                let sp = r.range(30.0, 80.0);
                let rr = r.range(10.0, 28.0);
                let life = r.range(0.5, 1.0);
                let col = r.pick(&[g[7], g[6], g[5]]);
                let size = if r.chance(0.4) { r.range(1.5, 2.5) } else { 0.6 };
                self.gs.spawn(P::STAR, js::cos(an) * rr, js::sin(an) * rr, js::cos(an) * sp, js::sin(an) * sp - 10.0, life, col, size, 0.0, 0);
            }
        }
        // it twinkles while it holds
        if t > go + 0.2 && t < out - 0.1 && r.chance(0.12) {
            let an = r.range(0.0, TAU);
            let rr = r.range(30.0, 46.0);
            let vy = -r.range(4.0, 12.0);
            let life = r.range(0.3, 0.6);
            let col = r.pick(&[g[7], g[6]]);
            let size = if r.chance(0.3) { 1.6 } else { 0.6 };
            self.gs.spawn(P::STAR, js::cos(an) * rr, js::sin(an) * rr * 0.8, 0.0, vy, life, col, size, 0.0, 0);
        }
        if !self.popped && t >= out + 0.05 {
            self.popped = true;
            self.lights.add(0.0, 0.0, 40.0, g[6], 0.6, 0.25);
            for j in 0..14 {
                let an = (j as f64 / 14.0) * TAU + r.range(-0.15, 0.15);
                let sp = r.range(60.0, 130.0);
                let life = js::min(r.range(0.3, 0.45), END - t);
                let col = r.pick(&[g[7], g[6], g[5]]);
                let size = if j % 3 != 0 { 0.6 } else { r.range(1.3, 2.0) };
                self.gs.spawn(P::STAR, js::cos(an) * 12.0, js::sin(an) * 8.0, js::cos(an) * sp, js::sin(an) * sp * 0.8 - 10.0, life, col, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.gs.update(dt);
        self.lights.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, t) = (&self.c, &self.g, self.t);
        let (go, out) = (self.go, self.out);
        if t < go {
            let step = self.step;
            let i = (t / step).floor();
            let u = t - i * step;
            let k = u / step;
            let [sx, sy] = shake(t, 3.0 * self.shake, i * step, 0.22, self.seed + i, 32.0);
            let f = 1.0 - seg(k, 0.06, 0.97);
            let flash = u < 0.07;
            // a shock ring off each slam
            let rk = u / 0.3;
            if rk < 1.0 {
                p.ring(sx, sy, R + 6.0 + 22.0 * ease::out_cubic(rk), 1.5 * (1.0 - rk) + 1.0, if rk < 0.3 { WHITE } else { c[5] }, 1.3 * (1.0 - rk));
            }
            timer(p, c, sx, sy, f, flash, t);
            // the slam's white-hot frame fills the ring
            if u < 0.035 {
                p.circle(sx, sy, R - 3.0, WHITE, 1.0);
            } else if u < 0.07 {
                p.ring(sx, sy, R - 3.0, 3.0, c[6], 1.0);
            }
            // the number: huge and white for a frame, then a stiff spring down to size
            let s = size_at(u, 5.0, 2.0);
            let d = &self.digits[i as usize];
            let w = d.w * s;
            let h = 7.0 * s;
            let x0 = sx - w / 2.0;
            let y0 = sy - h / 2.0;
            let fl = if u < 0.035 { 1.0 } else if u < 0.07 { 0.4 } else { 0.0 };
            let items: Vec<WordItem> = d.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * s, y: y0, sx: s, sy: s, a: 1.0, flash: fl, slant: 0.0 })).collect();
            draw_word(
                p,
                &items,
                &WordStyle { fill: vec![c[4], c[5], c[6], c[7]], edge: Some(WHITE), under: Some(c[3]), outline: c[0], ow: 2.0, shadow: scale(c[0], 0.5), ..WordStyle::default() },
            );
            p.glow(sx, sy, 30.0, c[4], 0.22 + (if u < 0.12 { 0.6 * (1.0 - u / 0.12) } else { 0.0 }));
            p.glow(sx, sy, R + 8.0, c[3], 0.2 * (1.0 - k) + 0.08);
        } else {
            let u = t - go;
            let [sx, sy] = shake(t, 4.0 * self.shake, go, 0.3, self.seed + 9.0, 32.0);
            // the ring blows out into a shockwave
            let bk = u / 0.4;
            if bk < 1.0 {
                let r = R + 4.0 + 30.0 * ease::out_cubic(bk);
                let w = js::max(1.0, 7.0 * (1.0 - bk));
                p.ring(0.0, 0.0, r, w, |v: f64, _: f64| if bk < 0.2 || v > 0.6 { WHITE } else { g[6] }, 1.4 * (1.0 - bk));
                p.glow_ring(0.0, 0.0, r - w / 2.0, 8.0, g[5], 0.5 * (1.0 - bk));
            }
            let ik = (u - 0.05) / 0.3;
            if ik > 0.0 && ik < 1.0 {
                p.ring(0.0, 0.0, R + 22.0 * ease::out_cubic(ik), 1.0, g[5], 1.2 * (1.0 - ik));
            }
            // rays: shoot out from just outside the word, turn slowly, draw back in
            let rk = ease::out_expo(clamp01(u / 0.18)) * (1.0 - ease::in_quad(seg(t, out - 0.25, out + 0.05)));
            for ry in &self.rays {
                if rk <= 0.02 {
                    break;
                }
                let an = ry.a + u * 0.35;
                let ca = js::cos(an);
                let sa = js::sin(an);
                let r0 = 1.0 / (js::pow(ca / 40.0, 2.0) + js::pow(sa / 23.0, 2.0)).sqrt() + 3.0 * rk;
                let r1 = r0 + ry.l * 0.7 * rk * self.ray_len;
                p.line(
                    ca * r0,
                    sa * r0,
                    ca * r1,
                    sa * r1,
                    |q: f64| if q < 0.3 { WHITE } else if q < 0.65 { g[6] } else { g[5] },
                    |q: f64| if q < 0.6 { 1.3 } else { (1.3 * (1.0 - q)) / 0.4 },
                );
            }
            // GO!: slams in bigger than the numbers, throbs while it holds, then pops
            let pu = (t - out) / 0.06;
            if pu < 1.0 {
                let mut s = size_at(u, 5.0, 3.5);
                let mut flash = if u < 0.035 { 1.0 } else if u < 0.07 { 0.4 } else { 0.0 };
                let throb = js::max(0.0, js::sin((u - 0.25) * 9.0)) * smooth(0.25, 0.35, u);
                if pu > 0.0 {
                    s = 5.0 * (1.0 + 0.25 * pu);
                    flash = 1.0;
                }
                let w = self.word.w * s;
                let h = 7.0 * s;
                let x0 = sx - w / 2.0;
                let y0 = sy - h / 2.0;
                let items: Vec<WordItem> = self.word.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * s, y: y0, sx: s, sy: s, a: 1.0, flash, slant: 1.0 })).collect();
                let sh = seg(u, 0.32, 0.56);
                let shine = if sh > 0.0 && sh < 1.0 { Some(x0 - 8.0 + (w + 22.0) * ease::in_out_sine(sh)) } else { None };
                draw_word(
                    p,
                    &items,
                    &WordStyle {
                        fill: vec![g[4], g[5], g[6], g[7]],
                        edge: Some(WHITE),
                        under: Some(g[3]),
                        outline: g[0],
                        ow: 2.0,
                        shadow: scale(g[0], 0.5),
                        shine,
                        shine_y: Some(y0),
                        glint: Some(g[6]),
                    },
                );
                p.glow(sx, sy, 46.0, g[5], 0.25 + 0.15 * throb + (if u < 0.12 { 0.7 * (1.0 - u / 0.12) } else { 0.0 }));
            } else {
                let k = (t - out - 0.06) / 0.22;
                if k > 0.0 && k < 1.0 {
                    p.ring(0.0, 0.0, 8.0 + 26.0 * ease::out_cubic(k), 1.0, if k < 0.4 { WHITE } else { g[6] }, 1.3 * (1.0 - k));
                }
            }
        }
        self.ps.draw(p, None);
        self.gs.draw(p, None);
        self.lights.draw(p);
    }
}
