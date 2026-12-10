// The slanted streaks landing with a ring and a kick of bits follow Sprite Fusion's open-source rain
// (https://www.spritefusion.com/pixel-art-vfx/rain), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Star fall",
        desc: "Stars streak down on long trails across an area, each landing with a white flash, a ring across the floor and a kick of sparks.",
        tags: &["arcane", "star", "meteor", "rain", "aoe", "magic", "ground", "one-shot"],
        size: [232.0, 172.0],
        origin: [124.0, 150.0],
        duration: 2.5,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "stars": 11, "spread": 46, "height": 124, "slant": 0.38, "trail": 0.17, "big": 0.35, "glitter": 0.55, "sparks": 9, "ring": 1, "seed": 13 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "stars", label: "Stars", group: "Stars", help: "How many stars fall.", kind: ControlKind::Count { min: 1, max: 14 } },
            Control { key: "spread", label: "Area width", group: "Stars", help: "Half-width of the area they land in.", kind: ControlKind::Num { min: 20.0, max: 56.0, step: 1.0 } },
            Control { key: "height", label: "Fall height", group: "Stars", help: "How high up the stars start.", kind: ControlKind::Num { min: 60.0, max: 130.0, step: 2.0 } },
            Control { key: "slant", label: "Slant", group: "Stars", help: "How far the stars slant sideways as they fall.", kind: ControlKind::Num { min: -0.5, max: 0.5, step: 0.02 } },
            Control { key: "big", label: "Big stars", group: "Stars", help: "Share of the stars that are big ones.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "trail", label: "Trail length", group: "Trails", help: "How long, in seconds, each trail is.", kind: ControlKind::Num { min: 0.05, max: 0.4, step: 0.01 } },
            Control { key: "glitter", label: "Trail glitter", group: "Trails", help: "How often a star sheds glitter on its way.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "sparks", label: "Landing sparks", group: "Landing", help: "Sparks kicked up when a star lands (big stars add five).", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "ring", label: "Landing ring", group: "Landing", help: "Size of the ring across the floor.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

struct Star {
    x: f64,
    y: f64,
    sx: f64,
    sy: f64,
    t0: f64,
    tt: f64,
    landed: bool,
    big: bool,
    ph: f64,
}
struct Landing {
    x: f64,
    y: f64,
    t: f64,
    big: bool,
}

struct StarFall {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    stars: Vec<Star>,
    hits: Vec<Landing>,
    t: f64,
    trail: f64,
    glitter: f64,
    sparks: usize,
    ring: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
        ..Default::default()
    });
    // where they land: spread over the area in a shuffled order, a little in front of or behind the line
    let (n, spread, height, slant) = (o.num("stars") as usize, o.num("spread"), o.num("height"), o.num("slant"));
    let mut xs: Vec<f64> = (0..n).map(|i| -spread + ((i as f64 + r.range(0.2, 0.8)) * 2.0 * spread) / n as f64).collect();
    let mut i = n - 1;
    while i > 0 {
        let j = r.int(0.0, i as f64) as usize;
        xs.swap(i, j);
        i -= 1;
    }
    let big_share = o.num("big");
    let stars = xs
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let y = r.range(-3.0, 2.0);
            let h = height * r.range(0.85, 1.0);
            let t0 = 0.04 + i as f64 * 0.105 + r.range(0.0, 0.05);
            let tt = r.range(0.3, 0.4);
            let big = r.chance(big_share);
            let ph = r.range(0.0, TAU);
            Star { x, y, sx: x - h * slant, sy: y - h, t0, tt, landed: false, big, ph }
        })
        .collect();
    Box::new(StarFall { c, r, ps, lights: Lights::new(), stars, hits: Vec::new(), t: 0.0, trail: o.num("trail"), glitter: o.num("glitter"), sparks: o.num("sparks") as usize, ring: o.num("ring") })
}

fn star_at(s: &Star, tt: f64) -> [f64; 3] {
    let q = clamp((tt - s.t0) / s.tt, 0.0, 1.0);
    let e = q * (0.35 + 0.65 * q);
    [s.sx + (s.x - s.sx) * e, s.sy + (s.y - s.sy) * e, q]
}

impl StarFall {
    fn star(&self, p: &mut Painter, s: &Star) {
        let (c, t) = (&self.c, self.t);
        let [x, y, _q] = star_at(s, t);
        // the trail: a long tapered streak back up its path, white at the head, thinning into violet
        let n = 20;
        for k in (1..=n).rev() {
            let kf = k as f64;
            let nf = n as f64;
            let [ax, ay, _] = star_at(s, t - (kf * self.trail) / nf);
            let [bx, by, _] = star_at(s, t - ((kf - 1.0) * self.trail) / nf);
            let u = kf / nf;
            if t - (kf * self.trail) / nf < s.t0 {
                continue;
            }
            let col = if u < 0.15 {
                WHITE
            } else if u < 0.4 {
                c[6]
            } else if u < 0.7 {
                c[5]
            } else {
                c[4]
            };
            // a second line beside the first near the head gives it body; the tail thins to a dithered thread
            if u < (if s.big { 0.55 } else { 0.35 }) {
                p.line(ax + 1.0, ay, bx + 1.0, by, if u < 0.2 { c[6] } else { c[5] }, 1.1 - u * 1.4);
            }
            p.line(ax, ay, bx, by, col, 1.3 - u);
            if k % 3 == 0 {
                p.glow(ax, ay, 7.0 * (1.0 - u) + 2.0, c[5], 0.3 * (1.0 - u));
            }
        }
        // the head: a twinkling four-point star
        if s.big {
            flare(p, x, y, 7.0 + 1.5 * js::sin(t * 40.0 + s.ph), 0.8, c);
        } else {
            sparkle(p, x, y, 3.5 + js::sin(t * 40.0 + s.ph), c[6], c[5], 0.6);
        }
        p.circle(x, y, if s.big { 1.6 } else { 1.1 }, WHITE, 1.0);
        p.glow(x, y, if s.big { 18.0 } else { 13.0 }, c[5], 0.6);
        p.glow(x, y, 5.0, WHITE, 0.35);
    }

    fn hit(&self, p: &mut Painter, h: &Landing, far: bool) {
        let (c, t) = (&self.c, self.t);
        let k = (t - h.t) / 0.45;
        if k < 0.0 || k >= 1.0 {
            return;
        }
        band(p, h.x, h.y, 3.0 + (if h.big { 22.0 } else { 16.0 }) * self.ring * ease::out_cubic(k), 0.26, js::max(1.0, 2.5 * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], |g| (js::sin(g) < 0.0) == far, k < 0.2);
    }
}

impl Sim for StarFall {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r) = (&self.c, &self.r);
        for s in self.stars.iter_mut() {
            if t < s.t0 || s.landed {
                continue;
            }
            let [x, y, q] = star_at(s, t);
            if r.chance(self.glitter) {
                let px = x + r.range(-1.5, 1.5);
                let py = y + r.range(-1.5, 1.5);
                let vx = r.range(-12.0, 12.0);
                let vy = r.range(-8.0, 4.0);
                let life = r.range(0.35, 0.7);
                let col = r.pick(&[WHITE, c[6], c[5]]);
                let size = if r.chance(0.7) { r.range(0.4, 0.9) } else { r.range(1.2, 1.8) };
                self.ps.spawn(P::STAR, px, py, vx, vy, life, col, size, 0.0, 0);
            }
            if q >= 1.0 {
                s.landed = true;
                self.hits.push(Landing { x: s.x, y: s.y, t, big: s.big });
                self.lights.add(s.x, s.y - 12.0, if s.big { 46.0 } else { 38.0 }, c[5], 0.9, 0.32);
                self.lights.add(s.x, s.y - 3.0, 16.0, WHITE, 0.8, 0.08);
                for _ in 0..(self.sparks + if s.big { 5 } else { 0 }) {
                    let a = -PI / 2.0 + r.range(-1.35, 1.35);
                    let sp = r.range(50.0, 150.0);
                    let life = r.range(0.2, 0.5);
                    self.ps.spawn(P::SPARK, s.x, js::min(-1.0, s.y - 1.0), js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..4 {
                    let px = s.x + r.range(-4.0, 4.0);
                    let py = s.y - r.range(2.0, 8.0);
                    let vx = r.range(-15.0, 15.0);
                    let vy = -r.range(10.0, 35.0);
                    let life = r.range(0.4, 0.8);
                    let col = r.pick(&[WHITE, c[6]]);
                    let size = r.range(0.8, 2.0);
                    self.ps.spawn(P::STAR, px, py, vx, vy, life, col, size, 0.0, 0);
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
        // the area lit beneath while they fall
        let k = clamp(t / 0.3, 0.0, 1.0) * (1.0 - clamp((t - 1.7) / 0.7, 0.0, 1.0));
        if k > 0.0 {
            for x in [-36.0, 0.0, 36.0] {
                p.glow(x, -1.0, 40.0, c[4], 0.14 * k);
            }
        }
        for h in &self.hits {
            self.hit(p, h, true);
        }
        // a glowing mark where each landed, cooling away
        for h in &self.hits {
            let k2 = 1.0 - (t - h.t) / 0.7;
            if k2 <= 0.0 {
                continue;
            }
            p.dot(h.x, h.y, if k2 > 0.6 { WHITE } else { c[6] }, k2 * 1.5);
            for dx in [-1.0, 1.0] {
                p.dot(h.x + dx, h.y, c[5], k2 * 1.2);
            }
            p.glow(h.x, h.y - 1.0, 10.0, c[5], 0.35 * k2);
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        for s in &self.stars {
            if t >= s.t0 && !s.landed {
                self.star(p, s);
            }
        }
        for h in &self.hits {
            self.hit(p, h, false);
            let k = (t - h.t) / 0.22;
            if k < 0.0 || k >= 1.0 {
                continue;
            }
            if k < 0.35 {
                p.circle(h.x, h.y - 2.0, 5.0 * (1.0 - k / 0.35) + 1.0, WHITE, 1.0);
            }
            flare(p, h.x, h.y - 2.0, (if h.big { 16.0 } else { 12.0 }) * js::pow(1.0 - k, 1.5) + 2.0, 1.0 - k, c);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
