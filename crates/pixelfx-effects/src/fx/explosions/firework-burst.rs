// The flare, the twinkling crosses and the glitter are adapted from Sprite Fusion's open-source sparkle
// (https://www.spritefusion.com/pixel-art-vfx/sparkle), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Firework burst",
        desc: "A shell climbs, slows and bursts into a sphere of coloured trailing stars round a gold core; they droop, crackle into white pops and fade, leaving glitter.",
        tags: &["firework", "celebration", "sparkle", "sky", "burst", "one-shot"],
        size: [240.0, 248.0],
        origin: [120.0, 100.0],
        duration: 3.6,
        loop_: false,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#3d0a33", "#701560", "#b0228f", "#f53cd1", "#ff86e6", "#ffd2f6", "#ffffff"],
            "core": ["#4a2c08", "#86520c", "#c48412", "#f0b424", "#ffe066", "#fff6c4", "#ffffff"],
            "stars": 66,
            "coreStars": 26,
            "speed": 1,
            "droop": 88,
            "trail": 0.34,
            "glitter": 1,
            "pops": 2,
            "seed": 9
        }"##,
        controls: &[
            Control { key: "stars", label: "Star count", group: "Burst", help: "Trailing stars in the main shell.", kind: ControlKind::Count { min: 10, max: 140 } },
            Control { key: "speed", label: "Burst speed", group: "Burst", help: "How fast, and so how wide, the shell flies out.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "coreStars", label: "Core stars", group: "Burst", help: "Gold stars in the small inner core.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "droop", label: "Droop", group: "Trails", help: "How hard gravity pulls the stars down.", kind: ControlKind::Num { min: 0.0, max: 130.0, step: 2.0 } },
            Control { key: "trail", label: "Trail length", group: "Trails", help: "How long each star's streak lingers.", kind: ControlKind::Num { min: 0.1, max: 0.6, step: 0.02 } },
            Control { key: "glitter", label: "Glitter", group: "Trails", help: "How much glitter the stars shed.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "pops", label: "Crackle pops", group: "Burst", help: "White pops as each star burns out.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "palette", label: "Star palette", group: "Colour", help: "Colours of the main shell, dark to bright.", kind: ControlKind::Palette },
            Control { key: "core", label: "Core palette", group: "Colour", help: "Colours of the core stars, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const RISE: f64 = 0.42;
const Y0: f64 = 72.0;
const DRAG: f64 = 2.6;

const TURN: f64 = 0.22;

struct Star {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    age: f64,
    /// false: the palette C, true: the core K
    core: bool,
    big: bool,
    pts: Vec<[f64; 3]>,
    acc: f64,
    seed: f64,
}
struct Pop {
    x: f64,
    y: f64,
    t0: f64,
    life: f64,
    c: u32,
}

struct Burst {
    c: Vec<u32>,
    k: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    stars: Vec<Star>,
    pops: Vec<Pop>,
    t: f64,
    burst: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let k = fit(&o.ramp("core"), 7);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![k[6], k[5], k[4], k[3]]), ..Default::default() });
    Box::new(Burst { c, k, r, ps, lights: Lights::new(), stars: Vec::new(), pops: Vec::new(), t: 0.0, burst: false })
}

impl Burst {
    // a shell of stars thrown over a sphere: seen side-on, the ones flying at us or away look slower;
    // the outer stars burn gold for a beat, then turn to their color
    fn shell(&mut self, n: usize, speed: f64, core: bool, life: [f64; 2]) {
        let r = &self.r;
        for _ in 0..n {
            let z = r.range(-1.0, 1.0);
            let a = r.range(0.0, TAU);
            let s = (1.0 - z * z).sqrt();
            let v = speed * r.range(0.93, 1.05);
            let l = r.range(life[0], life[1]);
            let big = r.chance(0.2);
            let acc = r.next();
            let seed = r.range(0.0, 100.0);
            self.stars.push(Star { x: 0.0, y: 0.0, vx: js::cos(a) * s * v, vy: js::sin(a) * s * v, life: l, age: 0.0, core, big, pts: Vec::new(), acc, seed });
        }
    }
}

impl Sim for Burst {
    fn update(&mut self, dt: f64, o: &Opts) {
        let (g, trail, glitter, pops) = (o.num("droop"), o.num("trail"), o.num("glitter"), o.num("pops") as i64);
        self.t += dt;
        let t = self.t;
        // the shell climbs, slowing, shedding a fizz of gold sparks
        if t < RISE {
            let r = &self.r;
            let y = Y0 * (1.0 - ease::out_cubic(t / RISE));
            if r.chance(50.0 * dt) {
                let x = r.range(-0.5, 0.5);
                let vx = r.range(-25.0, 25.0);
                let vy = r.range(20.0, 70.0);
                let life = r.range(0.15, 0.35);
                self.ps.spawn(P::SPARK, x, y + 2.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(14.0 * dt) {
                let x = r.range(-1.0, 1.0);
                let vx = r.range(-3.0, 3.0);
                let vy = r.range(5.0, 15.0);
                let life = r.range(0.5, 0.8);
                let sz = r.range(1.5, 2.5);
                self.ps.spawn(P::VAPOUR, x, y + 3.0, vx, vy, life, hex("#4a4458"), sz, 0.0, 0);
            }
        }
        if !self.burst && t >= RISE {
            self.burst = true;
            self.lights.add(0.0, 0.0, 110.0, self.c[4], 0.6, 1.5);
            self.lights.add(0.0, 0.0, 30.0, WHITE, 0.5, 0.07);
            self.shell(o.num("stars") as usize, 236.0 * o.num("speed"), false, [1.35, 1.9]);
            self.shell(o.num("coreStars") as usize, 120.0, true, [1.0, 1.4]);
            let r = &self.r;
            // the burst charge's smoke, drifting where the shell broke
            for _ in 0..7 {
                let a = r.range(0.0, TAU);
                let d = r.range(0.0, 8.0);
                let vx = js::cos(a) * r.range(10.0, 30.0);
                let vy = js::sin(a) * r.range(10.0, 30.0);
                let life = r.range(2.2, 3.0);
                let sz = r.range(6.0, 11.0);
                self.ps.spawn(P::VAPOUR, js::cos(a) * d, js::sin(a) * d, vx, vy, life, hex("#4a4458"), sz, 0.0, 0);
            }
            for _ in 0..24 {
                let a = r.range(0.0, TAU);
                let sp = r.range(40.0, 140.0);
                let life = r.range(0.15, 0.35);
                self.ps.spawn(P::SPARK, 0.0, 0.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        let r = &self.r;
        let (c, kk) = (&self.c, &self.k);
        let mut i = self.stars.len();
        while i > 0 {
            i -= 1;
            let s = &mut self.stars[i];
            s.age += dt;
            let k = s.age / s.life;
            if k >= 1.0 {
                // the star crackles out in a few white pops
                let ramp = if s.core { kk } else { c };
                for _ in 0..pops + if s.big { 1 } else { 0 } {
                    let x = s.x + r.range(-3.0, 3.0);
                    let y = s.y + r.range(-3.0, 3.0);
                    let t0 = t + r.range(0.0, 0.18);
                    let life = r.range(0.06, 0.12);
                    let col = if r.chance(0.6) { WHITE } else { ramp[5] };
                    self.pops.push(Pop { x, y, t0, life, c: col });
                }
                self.stars.remove(i);
                continue;
            }
            s.vx -= s.vx * DRAG * dt;
            s.vy -= s.vy * DRAG * dt - g * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.pts.push([s.x, s.y, t]);
            while s.pts.len() > 1 && t - s.pts[0][2] > trail {
                s.pts.remove(0);
            }
            // glitter shed along the way: specks that hang, twinkle and fall
            s.acc += dt * (if k < 0.25 { 4.0 } else { 11.0 }) * glitter;
            while s.acc > 1.0 {
                let vx = s.vx * 0.15 + r.range(-6.0, 6.0);
                let vy = s.vy * 0.15 + r.range(0.0, 10.0);
                let life = r.range(0.35, 0.8);
                let col = if r.chance(0.5) { kk[5] } else { WHITE };
                let sz = if r.chance(0.15) { r.range(1.0, 1.6) } else { 0.5 };
                self.ps.spawn(P::STAR, s.x, s.y, vx, vy, life, col, sz, 0.0, 0);
                s.acc -= 1.0;
            }
        }
        let mut i = self.pops.len();
        while i > 0 {
            i -= 1;
            if t > self.pops[i].t0 + self.pops[i].life {
                self.pops.remove(i);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let trail = o.num("trail");
        let (c, kk, t) = (&self.c, &self.k, self.t);
        if t < RISE {
            // the shell: a hot dot with a short tail
            let u = t / RISE;
            let y = Y0 * (1.0 - ease::out_cubic(u));
            p.line(0.0, y, 0.0, y + 3.0 + 6.0 * (1.0 - u), |q: f64| if q < 0.3 { kk[5] } else { kk[3] }, 1.0);
            p.px(0.0, y, WHITE);
            p.glow(0.0, y, 7.0, kk[4], 0.5);
        }
        for s in &self.stars {
            let k = s.age / s.life;
            let n = s.pts.len();
            let (sramp, first) = (if s.core { kk } else { c }, kk);
            // the trail: a 1 px line from the head back along where it has been, cooling and dithering out
            let mut j = n as isize - 1;
            while j > 0 {
                let ju = j as usize;
                let [x1, y1, t1] = s.pts[ju];
                let [x0, y0, _] = s.pts[ju - 1];
                let u = (t - t1) / trail;
                if u >= 1.0 {
                    break;
                }
                let ramp = if s.age - (t - t1) < TURN { first } else { sramp };
                let col = if u < 0.3 { ramp[5] } else if u < 0.6 { ramp[4] } else { ramp[3] };
                p.line(x1, y1, x0, y0, col, js::pow(1.0 - u, 0.8) * (1.3 - k * 0.6));
                j -= 1;
            }
            // the head: white-hot, then its color; late on it flickers before it crackles out
            if k > 0.72 && js::sin(t * 60.0 + s.seed) < -0.2 {
                continue;
            }
            let ramp = if s.age < TURN { first } else { sramp };
            let head = if s.age < 0.04 {
                WHITE
            } else if k < 0.55 {
                ramp[if s.age < TURN { 5 } else { 6 }]
            } else {
                ramp[5]
            };
            p.px(s.x, s.y, head);
            if s.big && k < 0.6 && s.age > 0.06 {
                for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                    p.px(s.x + dx, s.y + dy, ramp[5]);
                }
            }
            p.glow(s.x, s.y, if s.big { 7.0 } else { 5.0 }, ramp[4], (if s.big { 0.7 } else { 0.5 }) * (1.0 - k * 0.6) * js::min(1.0, s.age / 0.2));
        }
        for q in &self.pops {
            let u = (t - q.t0) / q.life;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            sparkle(p, q.x, q.y, 2.6 * js::sin(PI * u), q.c, mix(q.c, c[3], 0.5), 0.5);
        }
        // the burst: a flare and a white heart, the sky lit up behind it
        let b = t - RISE;
        if (0.0..0.28).contains(&b) {
            let u = b / 0.28;
            let l = 32.0 * js::pow(1.0 - u, 1.3);
            flare_rays(p, 0.0, 0.0, l, u * 0.6, c, kk);
            if b < 0.07 {
                p.circle(0.0, 0.0, 2.6 - b * 20.0, WHITE, 1.0);
            }
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}

// an 8-ray flare: long rays on the axes with a white core and tinted ends, short gold diagonals, turning slowly
#[allow(clippy::too_many_arguments)]
fn flare_rays(p: &mut Painter, x: f64, y: f64, l: f64, ang: f64, c: &[u32], k: &[u32]) {
    if l < 1.0 {
        return;
    }
    for i in 0..8 {
        let diag = i % 2 == 1;
        let an = ang + (i as f64 * TAU) / 8.0;
        let len = if diag { l * 0.42 } else { l };
        let ca = js::cos(an);
        let sa = js::sin(an);
        let mut d = 0.0;
        while d <= len {
            let u = d / len;
            let col = if diag {
                if u < 0.5 { k[5] } else { k[4] }
            } else if u < 0.3 {
                WHITE
            } else if u < 0.65 {
                c[5]
            } else {
                c[4]
            };
            p.dot(x + ca * d, y + sa * d, col, if u < 0.7 { 1.0 } else { 1.0 - (u - 0.7) / 0.35 });
            d += 0.5;
        }
    }
    p.glow(x, y, 4.0 + l * 1.2, c[4], 0.3);
    p.glow(x, y, 2.0 + l * 0.3, WHITE, 0.25);
}
