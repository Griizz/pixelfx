// The rocks, grit, rolling floor dust and dust column are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bits_update, draw_cracks, front_crescent, make_cracks, rock, rock_shape, star, stone, Crack, CrackOpts, RockExtra, Spike, Stone, SOOT};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ground slam",
        desc: "Something lands hard: the floor flashes and cracks, two crescent shock waves race out along it, a dust wave and a tall dust cloud rise, rocks erupt, bounce and settle.",
        tags: &["impact", "ground", "slam", "shockwave", "quake", "rocks", "dust", "one-shot"],
        size: [288.0, 208.0],
        origin: [144.0, 164.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#2a1712", "#5e2c1c", "#a4502a", "#e8893a", "#ffc764", "#fff0b4", "#ffffff"], "stone": "#4a3f69", "reach": 104, "cracks": 10, "sparks": 56, "rocks": 20, "grit": 110, "cloud": 28, "bank": 10, "flakes": 26, "seed": 5 }"##,
        controls: &[
            Control { key: "reach", label: "Shock reach", group: "Shock waves", help: "How far the crescent shock waves race along the floor.", kind: ControlKind::Num { min: 40.0, max: 130.0, step: 2.0 } },
            Control { key: "cracks", label: "Floor cracks", group: "Floor", help: "Cracks splitting the floor.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks flying off the stone.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "rocks", label: "Rocks", group: "Debris", help: "Rocks that erupt, bounce and settle.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "A fan of floor bits.", kind: ControlKind::Count { min: 0, max: 250 } },
            Control { key: "cloud", label: "Dust column", group: "Dust", help: "Puffs of the tall dust cloud.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "bank", label: "Dust bank", group: "Dust", help: "A heavy bank of dust at the foot.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "flakes", label: "Fine dust", group: "Dust", help: "Fine dust settling out of the cloud.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "palette", label: "Flash palette", group: "Colour", help: "Colours of the flash and sparks, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const D: f64 = 3.2;
const WAVE: f64 = 0.6; // seconds for the shock fronts to run out

// the dent: the floor's edge caves into a shallow dish, its bottom glowing while hot, lips thrown up either side
fn crater(p: &mut Painter, st: &Stone, hot: f64, c: &[u32], k: f64) {
    for xi in -12..=11 {
        let x = xi as f64;
        let q = (x + 0.5).abs() / 12.0;
        let dep = js::round(2.6 * (1.0 - q * q));
        if q < 0.84 {
            let mut y = 0.0;
            while y < dep {
                p.dot(x, y, SOOT, k);
                y += 1.0;
            }
            p.dot(x, dep, if hot > 0.5 { c[5] } else if hot > 0.2 { c[4] } else { st.lip }, k);
        } else {
            p.dot(x, -1.0, if q > 0.93 { st.light } else { st.lip }, k);
            if q < 0.9 {
                p.dot(x, -2.0, st.light, k * 0.8);
            }
        }
    }
}

fn heat(t: f64) -> f64 {
    js::pow(clamp01(1.0 - t / 0.8), 1.4)
}
// a front's height and thickness
fn crest(u: f64) -> [f64; 2] {
    [6.0 + 28.0 * js::pow(1.0 - u, 0.75), 1.5 + 5.0 * js::pow(1.0 - u, 0.9)]
}

struct Ember {
    x: f64,
    y: f64,
    life: f64,
    ph: f64,
}

struct GroundSlam {
    c: Vec<u32>,
    st: Stone,
    reach: f64,
    r: Rng,
    ps: Particles,
    bits: Bits,
    extra: Vec<RockExtra>,
    lights: Lights,
    hot: [u32; 4],
    dust_lit: u32,
    cracks: Vec<Crack>,
    burst: Vec<Spike>,
    embers: Vec<Ember>,
    acc: [f64; 2],
    t: f64,
}

impl GroundSlam {
    fn front(&self, t: f64) -> f64 {
        7.0 + (self.reach - 7.0) * ease::out_cubic(clamp01((t - 0.015) / WAVE))
    }
    fn ring(&self, p: &mut Painter, back: bool) {
        let (c, st, t) = (&self.c, &self.st, self.t);
        let u = clamp01((t - 0.015) / (WAVE + 0.1));
        if t < 0.015 || u >= 0.9 {
            return;
        }
        let ramp = if u < 0.35 { [c[3], c[4], c[5], c[6]] } else { [st.body, st.light, c[4], c[5]] };
        band(
            p,
            0.0,
            0.5,
            self.front(t) + 1.0,
            0.16,
            js::max(1.0, 4.0 * js::pow(1.0 - u, 0.8)),
            if u < 0.55 { 1.1 } else { (0.9 - u) / 0.35 },
            &ramp,
            |g| (js::sin(g) < 0.0) == back,
            t < 0.09,
        );
    }
    fn fronts(&self, p: &mut Painter) {
        let (c, st, t) = (&self.c, &self.st, self.t);
        let u = clamp01((t - 0.03) / (WAVE + 0.16));
        if t < 0.03 || u >= 1.0 {
            return;
        }
        let fr = self.front(t);
        let [h, w] = crest(u);
        let k = if u < 0.7 { 1.0 } else { (1.0 - u) / 0.3 };
        let cols = if u < 0.14 {
            [WHITE, c[6], c[5]]
        } else if u < 0.34 {
            [c[6], c[5], c[4]]
        } else if u < 0.55 {
            [c[5], c[4], st.lip]
        } else {
            [st.lip, st.light, st.dust]
        };
        for s in [-1.0, 1.0] {
            front_crescent(p, s * fr, s, h, w, cols, k);
            p.glow(s * fr, -h * 0.3, 8.0 + h * 0.7, c[4], 0.5 * (1.0 - u) * k);
        }
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let st = stone(o.color("stone"));
    let reach = o.num("reach");
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    let mut bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let mut lights = Lights::new();
    let hot = [WHITE, c[5], c[4], c[3]];
    let dust_lit = mix(st.dust, WHITE, 0.2);
    let cracks = make_cracks(&r, o.num("cracks") as usize, CrackOpts { len: [22.0, 58.0], dive: 0.55, max_y: 22.0, forks: 0.7, x0: [2.0, 9.0] });
    // the flash: a flat half-star hugging the floor, long rays along it, short ones up
    let mut burst = Vec::new();
    burst.push(Spike { a: -0.07, len: r.range(34.0, 40.0), w: 1.9 });
    burst.push(Spike { a: PI + 0.07, len: r.range(34.0, 40.0), w: 1.9 });
    let a = -0.42 + r.range(-0.08, 0.08);
    burst.push(Spike { a, len: r.range(15.0, 20.0), w: 1.5 });
    let a = -PI + 0.42 + r.range(-0.08, 0.08);
    burst.push(Spike { a, len: r.range(15.0, 20.0), w: 1.5 });
    let a = -PI / 2.0 + r.range(-0.15, 0.15);
    burst.push(Spike { a, len: r.range(18.0, 24.0), w: 1.7 });
    let a = -1.05 + r.range(-0.1, 0.1);
    burst.push(Spike { a, len: r.range(10.0, 14.0), w: 1.2 });
    let a = -PI + 1.05 + r.range(-0.1, 0.1);
    burst.push(Spike { a, len: r.range(10.0, 14.0), w: 1.2 });
    // embers caught in the cracks, flickering as they cool
    let mut embers = Vec::new();
    for cr in &cracks {
        for &[x, y, d] in &cr.pts {
            if d > 3.0 && d < 32.0 && r.chance(0.25) {
                let life = r.range(0.8, 2.2);
                let ph = r.range(0.0, TAU);
                embers.push(Ember { x, y, life, ph });
            }
        }
    }

    // contact: light floods out, sparks fly off the stone and skitter along the floor
    lights.add(0.0, -12.0, 96.0, c[4], 0.6, 0.6);
    lights.add(0.0, -4.0, 50.0, WHITE, 0.9, 0.14);
    for i in 0..o.num("sparks") as usize {
        let low = i < 14;
        let s = r.sign();
        let a = if low {
            if s > 0.0 {
                -r.range(0.04, 0.6)
            } else {
                PI + r.range(0.04, 0.6)
            }
        } else {
            -PI / 2.0 + r.range(-1.15, 1.15)
        };
        let sp = if low { r.range(150.0, 380.0) } else { r.range(200.0, 500.0) };
        let x = r.range(-4.0, 4.0);
        let life = if low { r.range(0.2, 0.5) } else { r.range(0.25, 0.65) };
        let delay = if low { 0.0 } else { r.range(0.0, 0.05) };
        ps.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, delay, 0);
    }
    // rocks erupt from the dent: three heavy ones that barely clear it, the rest thrown high
    let mut extra = Vec::new();
    for i in 0..o.num("rocks") as usize {
        let s = if i < 3 { 4.0 } else { r.int(1.0, 3.0) };
        let a = -PI / 2.0 + r.range(-0.5, 0.5);
        let sp = if s > 3.0 { r.range(110.0, 190.0) } else { r.range(170.0, 380.0) * (if s > 2.0 { 0.8 } else { 1.0 }) };
        let x = r.range(-7.0, 7.0);
        let life = r.range(1.9, 2.7);
        let ba = r.range(0.0, TAU);
        let va = r.range(-14.0, 14.0);
        let pts = rock_shape(&r, 6);
        bits.add(Bit { kind: B::CHUNK, x, y: -2.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: 1.0, drag: 0.4, bounce: 0.38, life, a: ba, va, s, ..Bit::default() });
        extra.push(RockExtra { pts, pvy: 0.0 });
    }
    // grit: a fan of floor bits that bounce once and settle
    for _ in 0..o.num("grit") as usize {
        let u = r.range(-1.0, 1.0);
        let a = -PI / 2.0 + u * 0.65;
        let sp = r.range(110.0, 380.0) * (1.0 - 0.35 * u.abs());
        let life = r.range(1.0, 2.2);
        let col = r.pick(&[st.light, st.body, st.body, st.shade, st.shade, st.lip]);
        let size = if r.chance(0.35) { 2.0 } else { 1.0 };
        ps.spawn(P::GRIT, u * 6.0, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
    }
    // the dust cloud: a column that shoots up and spreads at the top, lit on top, and a heavy bank at its foot
    for i in 0..o.num("cloud") as usize {
        let core = i < 14;
        let s = r.sign();
        let x = if core { r.range(-5.0, 5.0) } else { s * r.range(4.0, 12.0) };
        let y = -r.range(2.0, 10.0);
        let vx = if core { r.range(-12.0, 12.0) } else { s * r.range(14.0, 38.0) };
        let vy = -r.range(50.0, 130.0) * (if core { 1.0 } else { r.range(0.3, 0.6) });
        let life = r.range(1.9, 2.7);
        let col = if r.chance(0.35) { dust_lit } else { st.dust };
        let size = if core { r.range(4.5, 9.0) } else { r.range(4.0, 7.5) };
        let delay = r.range(0.02, 0.22);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, PF::BIG);
    }
    for _ in 0..o.num("bank") as usize {
        let s = r.sign();
        let x = s * r.range(2.0, 14.0);
        let y = -r.range(2.0, 6.0);
        let vx = s * r.range(20.0, 70.0);
        let vy = -r.range(4.0, 20.0);
        let life = r.range(1.4, 2.3);
        let size = r.range(6.0, 9.0);
        let delay = r.range(0.0, 0.08);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, size, delay, PF::BIG);
    }
    // fine dust settling out of the cloud while it hangs
    for _ in 0..o.num("flakes") as usize {
        let x = r.range(-22.0, 22.0);
        let y = -r.range(14.0, 80.0);
        let vx = r.range(-12.0, 12.0);
        let vy = r.range(-10.0, 4.0);
        let life = r.range(1.2, 2.0);
        let col = if r.chance(0.5) { st.lip } else { dust_lit };
        let size = r.range(0.5, 1.2);
        let delay = r.range(0.25, 1.0);
        ps.spawn(P::FLAKE, x, y, vx, vy, life, col, size, delay, 0);
    }
    let acc = [r.next(), r.next()];
    Box::new(GroundSlam { c, st, reach, r, ps, bits, extra, lights, hot, dust_lit, cracks, burst, embers, acc, t: 0.0 })
}

impl Sim for GroundSlam {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let st = self.st;
        let dust_lit = self.dust_lit;
        // dust kicked up behind the racing fronts, and spray off their crests
        let u = clamp01((t - 0.015) / WAVE);
        if u > 0.0 && u < 1.0 {
            let fr = self.front(t);
            let [h, _] = crest(u);
            let r = &self.r;
            for k in 0..2 {
                let s = if k == 1 { 1.0 } else { -1.0 };
                self.acc[k] += dt * 120.0 * (1.0 - u * 0.7);
                while self.acc[k] > 1.0 {
                    let x = s * (fr - r.range(1.0, 7.0));
                    let y = -r.range(0.5, 3.0);
                    let vx = s * r.range(15.0, 70.0) * (1.0 - u);
                    let vy = -r.range(2.0, 12.0);
                    let life = r.range(1.0, 2.1);
                    let col = if r.chance(0.3) { dust_lit } else { st.dust };
                    let size = r.range(2.5, 6.5) * (1.0 - 0.4 * u);
                    self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, 0.0, PF::BIG);
                    if r.chance(0.5) {
                        let x = s * (fr - r.range(0.0, 3.0));
                        let y = -r.range(0.3, 0.9) * h;
                        let vx = s * r.range(-15.0, 25.0);
                        let vy = -r.range(8.0, 35.0);
                        let life = r.range(0.3, 0.6);
                        let col = if r.chance(0.5) { dust_lit } else { st.dust };
                        let size = r.range(1.2, 2.4);
                        self.ps.spawn(P::DUST, x, y, vx, vy, life, col, size, 0.0, 0);
                    }
                    if r.chance(0.4) {
                        let vx = s * r.range(10.0, 60.0);
                        let vy = -r.range(40.0, 140.0) * (1.0 - u);
                        let life = r.range(0.5, 1.0);
                        let col = r.pick(&[st.light, st.body, st.lip]);
                        self.ps.spawn(P::GRIT, s * fr, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
                    }
                    if u < 0.45 && r.chance(0.2) {
                        let vx = s * r.range(60.0, 200.0);
                        let vy = -r.range(30.0, 160.0);
                        let life = r.range(0.12, 0.3);
                        self.ps.spawn(P::SPARK, s * fr, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                    }
                    self.acc[k] -= 1.0;
                }
            }
        }
        bits_update(&mut self.bits, &mut self.extra, dt);
        // rocks that land hard kick up dust
        let r = &self.r;
        for (b, e) in self.bits.list.iter().zip(self.extra.iter_mut()) {
            if e.pvy > 70.0 && b.vy <= 0.0 {
                let n = if e.pvy > 200.0 { 3 } else { 2 };
                for _ in 0..n {
                    let x = b.x + r.range(-1.5, 1.5);
                    let vx = r.sign() * r.range(8.0, 35.0);
                    let vy = -r.range(2.0, 16.0);
                    let life = r.range(0.3, 0.65);
                    let size = r.range(1.3, 2.4) * (0.7 + b.s * 0.25);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, st.dust, size, 0.0, 0);
                }
                e.pvy = 0.0;
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, st, t) = (&self.c, &self.st, self.t);
        let fade = 1.0 - smooth(D - 0.9, D - 0.15, t);
        let hh = heat(t);
        if t > 0.02 {
            crater(p, st, hh, c, fade);
        }
        draw_cracks(p, &self.cracks, |cr| cr.len * ease::out_cubic(clamp01((t - cr.t0) / 0.1)), |d| hh * clamp01(1.2 - d / 40.0), self.hot, SOOT, st.light, fade);
        p.on(Layer::Base);
        for e in &self.embers {
            let k = 1.0 - (t - 0.1) / e.life;
            if t < 0.1 || k <= 0.0 {
                continue;
            }
            let f = 0.6 + 0.4 * js::sin(t * 23.0 + e.ph);
            p.px(e.x, e.y, if k * f > 0.55 { c[5] } else if k * f > 0.25 { c[4] } else { c[3] });
            p.glow(e.x, e.y, 4.0, c[4], 0.35 * k * f);
        }
        p.on(Layer::Back);
        self.ring(p, true);
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.ring(p, false);
        self.fronts(p);
        let (c, st, t) = (&self.c, &self.st, self.t);
        for (b, e) in self.bits.list.iter().zip(self.extra.iter()) {
            rock(p, b, &e.pts, st);
        }
        self.ps.draw(p, Some(Pass::Front));
        if t < 0.035 {
            p.ellipse(0.0, 0.0, 30.0, 4.5, |d: f64, _: f64| if d > 0.8 { c[4] } else if d > 0.5 { c[6] } else { WHITE }, 1.0);
            star(p, 0.0, -1.0, &self.burst, 1.0, 1.0, [c[4], c[6], WHITE, WHITE], 1.0, 2.4);
        } else if t < 0.07 {
            star(p, 0.0, -1.0, &self.burst, 1.25, 0.5, [c[3], c[5], c[6], WHITE], 1.0, 2.4);
        }
        // the floor flashes along its length, then the dent glows while the cracks are hot
        if t < 0.14 {
            p.glow_line(-80.0, 0.0, 80.0, 0.0, 10.0, c[5], 0.55 * (1.0 - t / 0.14));
        }
        let hh = heat(t);
        if hh > 0.0 {
            p.glow(0.0, 1.0, 46.0, c[4], 0.35 * hh);
        }
        self.lights.draw(p);
    }
}
