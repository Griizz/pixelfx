// The impact (rocks thrown up that tumble and bounce and kick up dust where they land, gravel, dust rolling out
// along the floor and climbing, a ring on the floor, a white flash) is adapted from Sprite Fusion's open-source
// explosion (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_rock, stone_shape};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.3;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Boulder",
        desc: "A spinning boulder arcs right shedding dust and pebbles, smashes into the floor in a white flash and bursts into tumbling chunks, gravel and rolling dust.",
        tags: &["nature", "earth", "rock", "projectile", "impact", "directional", "one-shot"],
        size: [264.0, 120.0],
        origin: [40.0, 104.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#100e12", "#1e1a22", "#302a36", "#463e4c", "#5e5464", "#7c7080", "#a0949e", "#cec4c8"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "size": 11,
            "throw_speed": 220,
            "throw_lift": 170,
            "chunks": 9,
            "pebbles": 14,
            "gravel": 60,
            "spark_count": 12,
            "dust": 14,
            "cloud": 6,
            "seed": 11
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "size", label: "Boulder radius", group: "Boulder", help: "Radius of the boulder in pixels.", kind: ControlKind::Num { min: 6.0, max: 18.0, step: 1.0 } },
            Control { key: "throw_speed", label: "Throw speed", group: "Boulder", help: "Sideways speed; faster lands it further away.", kind: ControlKind::Num { min: 120.0, max: 300.0, step: 5.0 } },
            Control { key: "throw_lift", label: "Throw lift", group: "Boulder", help: "How steeply the boulder arcs up before it falls.", kind: ControlKind::Num { min: 100.0, max: 240.0, step: 5.0 } },
            Control { key: "chunks", label: "Big chunks", group: "Debris", help: "Big chunks the boulder bursts into.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "pebbles", label: "Small chunks", group: "Debris", help: "Smaller tumbling pieces.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "gravel", label: "Gravel", group: "Debris", help: "Grit thrown up by the hit.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "spark_count", label: "Sparks", group: "Debris", help: "Sparks struck off the stone.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "dust", label: "Floor dust", group: "Dust", help: "Puffs of dust rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "cloud", label: "Dust cloud", group: "Dust", help: "Puffs of dust climbing off the hit.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Stone colours", group: "Colour", help: "Ramp of the stone and dust, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Ramp of the sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const X0: f64 = 6.0;
const Y0: f64 = -26.0;
const G: f64 = 860.0;

// the boulder's own surface, turning with it: a few shallow pits, a mossy rim along one side
#[allow(clippy::too_many_arguments)]
fn surface(p: &mut Painter, x: f64, y: f64, r: f64, a: f64, s: &[u32], m: &[u32]) {
    let c = js::cos(a);
    let sn = js::sin(a);
    let at = |u: f64, v: f64| [x + (u * c - v * sn) * r, y + (u * sn + v * c) * r];
    for [u, v] in [[0.42, 0.12], [-0.3, 0.38]] {
        let [px, py] = at(u, v);
        p.px(px, py, s[3]);
    }
    for k in 0..9 {
        let g = 3.6 + (k as f64 / 8.0) * 1.3;
        let rr = if k % 3 == 1 { 0.78 } else { 0.92 };
        let [px, py] = at(js::cos(g) * rr, js::sin(g) * rr);
        p.px(px, py, m[if k % 3 == 1 { 0 } else if py < y { 2 } else { 1 }]);
    }
}

struct Boulder {
    s: Vec<u32>,
    r: Rng,
    rad: f64,
    dust: u32,
    dust2: u32,
    mossc: [u32; 3],
    ps: Particles,
    bits: Bits,
    // JS spreads `pts` and sets `dusted` on each bit; kept alongside, dropped with them
    extra: Vec<(Vec<[f64; 2]>, bool)>,
    lights: Lights,
    shape: Vec<[f64; 2]>,
    t_hit: f64,
    x_hit: f64,
    t: f64,
    hit: bool,
    thrown: bool,
    vx: f64,
    vy: f64,
    n_chunks: usize,
    n_pebbles: usize,
    n_gravel: usize,
    n_sparks: usize,
    n_dust: usize,
    n_cloud: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let s = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let rad = o.num("size");
    let dust = mix(s[6], hex("#9a8f86"), 0.4);
    let dust2 = mix(s[5], hex("#7a7068"), 0.35);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let mossc = [hex("#1f3a1e"), hex("#3f7a2c"), hex("#7cb83a")];
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let lights = Lights::new();
    let shape = stone_shape(&r, Some(8.0));
    let (vx, vy) = (o.num("throw_speed"), -o.num("throw_lift"));
    let t_hit = (-vy + (vy * vy - 2.0 * G * (Y0 + rad * 0.8)).sqrt()) / G;
    let x_hit = X0 + vx * t_hit;
    let n = |k: &str| o.num(k) as usize;
    Box::new(Boulder { s, r, rad, dust, dust2, mossc, ps, bits, extra: Vec::new(), lights, shape, t_hit, x_hit, t: 0.0, hit: false, thrown: false, vx, vy, n_chunks: n("chunks"), n_pebbles: n("pebbles"), n_gravel: n("gravel"), n_sparks: n("spark_count"), n_dust: n("dust"), n_cloud: n("cloud") })
}

fn at(vx: f64, vy: f64, tt: f64) -> [f64; 2] {
    [X0 + vx * tt, Y0 + vy * tt + 0.5 * G * tt * tt]
}

impl Boulder {
    fn rock(&mut self, b: Bit) {
        let pts = stone_shape(&self.r, None);
        self.bits.add(b);
        self.extra.push((pts, false));
    }
}

impl Sim for Boulder {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let s = self.s.clone();
        let r = self.r.clone();
        let (dust, dust2, rad) = (self.dust, self.dust2, self.rad);
        let f = js::min(1.0, dt * 120.0);
        if !self.thrown {
            self.thrown = true;
            for _ in 0..6 {
                let x = X0 - r.range(0.0, 6.0);
                let y = Y0 + r.range(-4.0, 4.0);
                let vx = -r.range(20.0, 70.0);
                let vy = r.range(-20.0, 20.0);
                let life = r.range(0.4, 0.7);
                let size = r.range(2.5, 4.5);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, dust, size, 0.0, 0);
            }
            self.lights.add(X0, Y0, 30.0, WHITE, 0.3, 0.1);
        }
        if t < self.t_hit {
            // it sheds dust and the odd pebble as it flies
            let [x, y] = at(self.vx, self.vy, t);
            if r.chance(0.5 * f) {
                let px = x - r.range(2.0, 6.0);
                let py = y + r.range(-4.0, 4.0);
                let vx = -r.range(10.0, 40.0);
                let vy = r.range(-10.0, 10.0);
                let life = r.range(0.3, 0.6);
                let size = r.range(2.0, 3.5);
                self.ps.spawn(P::DUST, px, py, vx, vy, life, dust, size, 0.0, 0);
            }
            if r.chance(0.12 * f) {
                let px = x + r.range(-4.0, 4.0);
                let py = y + r.range(-2.0, 4.0);
                let vy = r.range(-40.0, 20.0);
                let life = r.range(0.6, 0.9);
                let col = r.pick(&[s[5], s[4]]);
                let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, px, py, self.vx * 0.3, vy, life, col, size, 0.0, 0);
            }
        }
        if !self.hit && t >= self.t_hit {
            self.hit = true;
            let x = self.x_hit;
            let y = -rad * 0.6;
            self.lights.add(x, y, 36.0, WHITE, 0.75, 0.1);
            self.lights.add(x, y, 60.0, hex("#ffb060"), 0.45, 0.5);
            // big chunks of the boulder, thrown up and on, spinning
            for _ in 0..self.n_chunks {
                let a = -PI / 2.0 + r.range(-1.2, 1.1);
                let sp = r.range(100.0, 240.0);
                let b = Bit {
                    kind: B::CHUNK,
                    x: x + r.range(-5.0, 5.0),
                    y: y + r.range(-5.0, 5.0),
                    vx: js::cos(a) * sp + 30.0,
                    vy: js::sin(a) * sp,
                    g: 1.0,
                    drag: 0.7,
                    bounce: 0.35,
                    life: r.range(1.3, 1.7),
                    a: r.range(0.0, TAU),
                    va: r.range(-14.0, 14.0),
                    s: r.range(2.8, 5.2),
                    ..Bit::default()
                };
                self.rock(b);
            }
            for _ in 0..self.n_pebbles {
                let a = -PI / 2.0 + r.range(-1.4, 1.4);
                let sp = r.range(120.0, 280.0);
                let b = Bit {
                    kind: B::CHUNK,
                    x: x + r.range(-4.0, 4.0),
                    y,
                    vx: js::cos(a) * sp + 25.0,
                    vy: js::sin(a) * sp,
                    g: 1.0,
                    drag: 0.8,
                    bounce: 0.3,
                    life: r.range(1.1, 1.5),
                    a: r.range(0.0, TAU),
                    va: r.range(-18.0, 18.0),
                    s: r.range(1.4, 2.6),
                    ..Bit::default()
                };
                self.rock(b);
            }
            for _ in 0..self.n_gravel {
                let u = r.range(-1.0, 1.0);
                let a = -PI / 2.0 + u * 1.1;
                let sp = r.range(80.0, 300.0) * (1.0 - 0.3 * u.abs());
                let life = r.range(1.0, 1.8);
                let col = r.pick(&[s[6], s[5], s[4], s[4], s[3]]);
                let size = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x + u * 6.0, -1.0, js::cos(a) * sp + 30.0, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..self.n_sparks {
                let a = -PI / 2.0 + r.range(-1.3, 1.3);
                let sp = r.range(150.0, 380.0);
                let life = r.range(0.15, 0.4);
                self.ps.spawn(P::SPARK, x, y, js::cos(a) * sp + 40.0, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            // dust rolling out both ways along the floor, and a cloud climbing off the hit
            for _ in 0..self.n_dust {
                let sd = r.sign();
                let px = x + sd * r.range(2.0, 10.0);
                let py = -r.range(1.0, 5.0);
                let vx = sd * r.range(40.0, 140.0) + 10.0;
                let vy = -r.range(4.0, 20.0);
                let life = r.range(1.1, 1.8);
                let col = if r.chance(0.5) { dust } else { dust2 };
                let size = r.range(4.5, 8.0);
                let delay = r.range(0.0, 0.05);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, col, size, delay, PF::BIG);
            }
            for _ in 0..self.n_cloud {
                let px = x + r.range(-6.0, 6.0);
                let py = -r.range(4.0, 14.0);
                let vx = r.range(-15.0, 25.0);
                let vy = -r.range(30.0, 80.0);
                let life = r.range(1.2, 1.8);
                let size = r.range(6.0, 9.0);
                let delay = r.range(0.0, 0.1);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, dust, size, delay, PF::BIG);
            }
            for _ in 0..3 {
                let px = x + r.range(-8.0, 8.0);
                let py = y + r.range(-10.0, 4.0);
                let life = r.range(0.2, 0.4);
                let size = r.range(1.0, 2.0);
                self.ps.spawn(P::STAR, px, py, 0.0, -4.0, life, s[7], size, 0.0, 0);
            }
        }
        let mut i = self.bits.list.len();
        while i > 0 {
            i -= 1;
            if self.bits.list[i].life - dt <= 0.0 {
                self.extra.remove(i);
            }
        }
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.extra[i].1 {
                self.extra[i].1 = true;
                for _ in 0..2 {
                    let x = b.x + r.range(-1.5, 1.5);
                    let vx = r.sign() * r.range(8.0, 35.0);
                    let vy = -r.range(2.0, 12.0);
                    let life = js::min(r.range(0.3, 0.6), DUR - 0.05 - t);
                    let size = r.range(1.3, 2.6);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust2, size, 0.0, 0);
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
        let (s, t, x_hit) = (&self.s, self.t, self.x_hit);
        let e = t - self.t_hit;
        // the scar it leaves: a dark dent with cracks running from it, fading at the end
        if e > 0.0 {
            let fade = 1.0 - smooth(DUR - 0.6, DUR - 0.15, t);
            let w = 10.0 * js::min(1.0, e / 0.05);
            let mut x = (-w).floor();
            while x <= w {
                let d = x.abs() / w;
                p.dot(x_hit + x, 0.0, if d < 0.6 { s[0] } else { s[1] }, fade);
                if d < 0.5 {
                    p.dot(x_hit + x, 1.0, s[1], fade * 0.8);
                }
                x += 1.0;
            }
            for sd in [-1.0, 1.0] {
                for k in 0..4 {
                    p.dot(x_hit + sd * (w + 2.0 + k as f64 * 3.0), if k & 1 != 0 { 1.0 } else { 0.0 }, s[1], fade * (1.0 - k as f64 / 4.0));
                }
            }
            let k = e / 0.45;
            if k < 1.0 {
                band(p, x_hit, 0.5, 46.0 * ease::out_cubic(k), 0.18, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &[s[4], s[6], hex("#ffd27a"), WHITE], |g| js::sin(g) < 0.0, false);
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, t, x_hit, t_hit, rad) = (&self.s, self.t, self.x_hit, self.t_hit, self.rad);
        if t < t_hit {
            let [x, y] = at(self.vx, self.vy, t);
            let sp = js::hypot(self.vx, self.vy + G * t);
            let ux = self.vx / sp;
            let uy = (self.vy + G * t) / sp;
            // speed lines trailing it
            for i in 0..4 {
                let off = (i as f64 - 1.5) * rad * 0.55;
                let nx = -uy * off;
                let ny = ux * off;
                let l = 10.0 + (i % 2) as f64 * 6.0;
                p.line(x - ux * (rad + 2.0) + nx, y - uy * (rad + 2.0) + ny, x - ux * (rad + 2.0 + l) + nx, y - uy * (rad + 2.0 + l) + ny, if i % 2 != 0 { s[5] } else { s[6] }, 0.8);
            }
            draw_rock(p, x, y, rad, t * 13.0, &self.shape, s, 1.0, false);
            surface(p, x, y, rad * 0.8, t * 13.0, s, &self.mossc);
            p.glow(x, y, rad * 2.0, s[6], 0.12);
        }
        let e = t - t_hit;
        if (0.0..0.07).contains(&e) {
            // the hero frame: the boulder flashes white as it breaks, lines of force burst out
            draw_rock(p, x_hit, -rad * 0.8, rad, t_hit * 13.0, &self.shape, s, 1.0, true);
            sparkle(p, x_hit, -rad * 0.6, 12.0 * (1.0 - e / 0.07), WHITE, hex("#ffd27a"), 0.6);
        }
        if (0.0..0.14).contains(&e) {
            let k = e / 0.14;
            for i in 0..9 {
                let a = -PI + (i as f64 / 8.0) * PI;
                let r0 = rad + 4.0 + 16.0 * k;
                let r1 = r0 + 8.0 * (1.0 - k);
                p.line(x_hit + js::cos(a) * r0, -rad * 0.6 + js::sin(a) * r0, x_hit + js::cos(a) * r1, -rad * 0.6 + js::sin(a) * r1, if k < 0.5 { WHITE } else { s[6] }, 1.0);
            }
        }
        if e > 0.0 {
            let k = e / 0.45;
            if k < 1.0 {
                band(p, x_hit, 0.5, 46.0 * ease::out_cubic(k), 0.18, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &[s[4], s[6], hex("#ffd27a"), WHITE], |g| js::sin(g) >= 0.0, false);
            }
        }
        for (i, b) in self.bits.list.iter().enumerate() {
            draw_rock(p, b.x, b.y, b.s, b.a, &self.extra[i].0, s, js::min(1.0, b.life / 0.4), false);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
