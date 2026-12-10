// The impact's particle recipe (fire puffs that cool into smoke, sparks, embers, burning brands that land and
// keep burning, rocks, grit, dust, scorch) is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{flame_blade, floor_light, hot_first, sim_draw, LAYERS};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 5.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Meteor",
        desc: "A burning rock streaks in from the upper left in a comet of fire and smashes into the floor: a white flash, a fireball, rocks and brands thrown, a glowing crater that cools.",
        tags: &["fire", "meteor", "impact", "explosion", "spell", "debris", "one-shot"],
        size: [272.0, 232.0],
        origin: [150.0, 208.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "stone": "#4a3f69",
            "rock": ["#120e16", "#2a2230", "#463a4a", "#6a5a66"],
            "size": 1,
            "fire": 34,
            "smoke": 20,
            "sparks": 90,
            "embers": 36,
            "brands": 10,
            "rocks": 28,
            "grit": 80,
            "seed": 9
        }"##,
        controls: &[
            Control { key: "size", label: "Meteor size", group: "Meteor", help: "Size of the burning rock.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "fire", label: "Fireball puffs", group: "Impact", help: "Flame puffs thrown up and forward at impact.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "smoke", label: "Smoke cloud", group: "Impact", help: "Smoke billowing up from the crater.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "White-hot sparks thrown up.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers drifting out of the fireball.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "brands", label: "Burning brands", group: "Debris", help: "Brands that land and keep burning.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "rocks", label: "Rock chunks", group: "Debris", help: "Chunks of rock thrown out.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown up.", kind: ControlKind::Count { min: 0, max: 180 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "rock", label: "Meteor rock", group: "Colour", help: "Colours of the meteor's rock.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Floor stone", group: "Colour", help: "Colour of the floor debris and dust.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const HIT: f64 = 0.62;
const FROM: [f64; 2] = [-112.0, -142.0];

struct Stone {
    light: u32,
    body: u32,
    shade: u32,
    dust: u32,
}
fn stone(c: u32) -> Stone {
    Stone { light: mix(scale(c, 1.35), WHITE, 0.08), body: c, shade: scale(c, 0.64), dust: mix(scale(c, 1.2), rgb(150.0, 140.0, 150.0), 0.3) }
}
fn rock(p: &mut Painter, b: &Bit, st: &Stone, outline: u32) {
    let r = 0.6 + b.s * 0.75;
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    p.shade(b.x - r - 1.0, b.y - r - 1.0, b.x + r + 1.0, b.y + r + 1.0, |x, y, out| {
        let dx = x - b.x;
        let dy = y - b.y;
        let d = js::hypot(dx * 1.15, dy);
        if d > r + 0.9 {
            return 0;
        }
        let lit = dx * lx + dy * ly;
        out.c = if d > r {
            outline
        } else if lit < -0.4 {
            st.light
        } else if lit > 0.6 {
            st.shade
        } else {
            st.body
        };
        out.a = fade;
        0
    });
}

// the flight: speeding up a touch as it falls
fn pos(tt: f64) -> [f64; 2] {
    let k = ease::in_quad(clamp01(tt / HIT)) * 0.35 + clamp01(tt / HIT) * 0.65;
    [FROM[0] * (1.0 - k), FROM[1] * (1.0 - k)]
}

struct Meteor {
    h: Vec<u32>,
    rk: Vec<u32>,
    st: Stone,
    r: Rng,
    s: f64,
    ps: Particles,
    blazes: Blazes,
    bits: Bits,
    dusted: Vec<bool>,
    lights: Lights,
    glow: u32,
    soot: u32,
    soot2: u32,
    outline: u32,
    warm: u32,
    ux: f64,
    uy: f64,
    t: f64,
    hit: bool,
    last: [f64; 2],
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let rk = fit(&o.ramp("rock"), 4);
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    let s = o.num("seed") * 11.0;
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![h[1], h[2], h[4], h[5]]), ..Default::default() });
    let blazes = Blazes::new(&ps);
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let len = js::hypot(FROM[0], FROM[1]);
    let (ux, uy) = (-FROM[0] / len, -FROM[1] / len);
    Box::new(Meteor {
        h,
        rk,
        st,
        r,
        s,
        ps,
        blazes,
        bits: Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) }),
        dusted: Vec::new(),
        lights: Lights::new(),
        glow,
        soot: hex("#0d0a12"),
        soot2: hex("#17121d"),
        outline: hex("#1a1422"),
        warm: rgb(255.0, 176.0, 96.0),
        ux,
        uy,
        t: 0.0,
        hit: false,
        last: pos(0.0),
    })
}

impl Meteor {
    // the meteor: a lumpy rock, white-hot on its leading face, cracks glowing over the dark back, an outline
    #[allow(clippy::too_many_arguments)]
    fn meteor(&self, p: &mut Painter, x: f64, y: f64, r0: f64, cool: f64, alpha: f64) {
        let (h, rk, s, ux, uy, outline) = (&self.h, &self.rk, self.s, self.ux, self.uy, self.outline);
        p.shade(x - r0 - 2.0, y - r0 - 2.0, x + r0 + 2.0, y + r0 + 2.0, |px, py, out| {
            out.a = alpha;
            let dx = px - x;
            let dy = py - y;
            let d = js::hypot(dx, dy);
            let a = js::atan2(dy, dx);
            let rr = r0 * (1.0 + 0.18 * noise(a * 2.2 + 3.0, s) + 0.1 * noise(a * 5.0, s + 1.0));
            if d > rr + 1.0 {
                return 0;
            }
            if d > rr {
                return outline;
            }
            let face = (dx * ux + dy * uy) / js::max(1.0, d);
            let heat = (1.0 - cool) * (face * 0.6 + 0.5 - (d / rr) * 0.25);
            if heat > 0.62 {
                return if heat > 0.85 {
                    h[0]
                } else if heat > 0.74 {
                    h[1]
                } else {
                    h[2]
                };
            }
            if heat > 0.42 {
                return h[4];
            }
            let hh = rand!((px - x).floor(), (py - y).floor(), s + 3.0);
            if hh < 0.22 * (1.0 - cool * 0.7) {
                return if (1.0 - cool) > 0.5 { h[4] } else { h[6] };
            }
            if dx * -0.6 + dy * -0.8 > 0.0 {
                rk[2]
            } else if d / rr > 0.6 {
                rk[0]
            } else {
                rk[1]
            }
        });
    }
    // the crater: hot rock pooled in the dent cooling to soot, a lip of broken floor
    fn crater(&self, p: &mut Painter) {
        let (t, h, st, s) = (self.t, &self.h, &self.st, self.s);
        if t < HIT {
            return;
        }
        let a = t - HIT;
        let end = 1.0 - smooth(DUR - 1.0, DUR - 0.15, t);
        let rx = 36.0 * js::min(1.0, a / 0.08);
        let ry = 6.0;
        let mut y = -1.0;
        while y <= 3.0 {
            let mut x = (-rx).floor();
            while x <= rx.ceil() {
                let dx = (x + 0.5) / rx;
                let dy = (y + 0.5) / ry;
                let d = (dx * dx + dy * dy).sqrt();
                if d <= 1.0 {
                    let k = rand!(x * 31.0 + y, s + 5.0);
                    let tt = js::pow(clamp01(1.0 - a / 2.6), 1.3) * (1.25 - d) - k * 0.35;
                    if tt > 0.06 {
                        let c = h[js::min(8.0, ((1.0 - js::min(1.0, tt)) * 8.0).floor()) as usize];
                        p.dot(x, y, c, end);
                        if js::i32(x) & 3 == 0 {
                            p.glow(x + 0.5, y, 7.0, c, 0.2 * tt * end);
                        }
                    } else {
                        p.dot(x, y, if d < 0.55 { self.soot } else { self.soot2 }, (if d < 0.95 - k * 0.3 { 1.0 } else { 1.0 - d }) * end);
                    }
                }
                x += 1.0;
            }
            y += 1.0;
        }
        // the lip: broken floor heaped round the edge, lit by the glow inside
        for xi in -40..=40 {
            let x = xi as f64;
            let e = x.abs() / 40.0;
            let hh = if e < 0.7 { 0.0 } else { js::round(2.4 * js::sin(((e - 0.7) / 0.3) * PI) * (0.6 + 0.4 * rand!(x, s + 7.0))) };
            let mut j = 0.0;
            while j < hh {
                p.dot(x, -1.0 - j, if j == hh - 1.0 { mix(st.light, h[4], 0.5 * clamp01(1.0 - a / 2.0)) } else { st.shade }, end);
                j += 1.0;
            }
            if hh != 0.0 && !hh.is_nan() {
                p.dot(x, 0.0, self.outline, end);
            }
        }
    }
}

impl Sim for Meteor {
    fn update(&mut self, dt: f64, o: &Opts) {
        let n = |k: &str| o.num(k) as i64;
        self.t += dt;
        let t = self.t;
        let (r, h, st, ux, uy) = (&self.r, &self.h, &self.st, self.ux, self.uy);
        if t < HIT {
            // the flight: a comet of fire shed behind, smoke, sparks, embers
            let [x, y] = pos(t);
            let vx = (x - self.last[0]) / dt;
            let vy = (y - self.last[1]) / dt;
            self.last = [x, y];
            for _ in 0..3 {
                if !r.chance(0.8 * dt * 60.0) {
                    continue;
                }
                let px = x - ux * r.range(2.0, 8.0) + r.range(-3.0, 3.0);
                let py = y - uy * r.range(2.0, 8.0) + r.range(-3.0, 3.0);
                let pvx = vx * 0.15 + r.range(-20.0, 20.0);
                let pvy = vy * 0.15 + r.range(-30.0, 10.0);
                let life = r.range(0.3, 0.6);
                let size = r.range(3.0, 6.0);
                let flag = if r.chance(0.65) { PF::SMOKES | PF::BIG } else { 0 };
                self.ps.spawn(P::FIRE, px, py, pvx, pvy, life, 0, size, 0.0, flag);
            }
            if r.chance(0.6 * dt * 60.0) {
                let pvx = vx * 0.35 + r.range(-80.0, 80.0);
                let pvy = vy * 0.35 + r.range(-80.0, 40.0);
                let life = r.range(0.2, 0.5);
                self.ps.spawn(P::SPARK, x, y, pvx, pvy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(0.3 * dt * 60.0) {
                let pvx = vx * 0.1 + r.range(-30.0, 30.0);
                let pvy = vy * 0.1 + r.range(-40.0, 0.0);
                let life = r.range(0.8, 1.6);
                let size = if r.chance(0.2) { 2.0 } else { 1.0 };
                self.ps.spawn(P::EMBER, x, y, pvx, pvy, life, h[3], size, 0.0, 0);
            }
        } else if !self.hit {
            self.hit = true;
            // the impact: flash, fireball thrown up and forward with the rock's momentum, a column, smoke, sparks
            self.lights.add(0.0, -40.0, 100.0, self.warm, 0.95, 0.9);
            self.lights.add(0.0, -20.0, 46.0, WHITE, 0.9, 0.12);
            for _ in 0..n("fire") {
                let a = -PI / 2.0 + r.range(-1.3, 1.3) + 0.25;
                let sp = r.range(50.0, 210.0);
                let x = r.range(-6.0, 6.0);
                let y = -r.range(2.0, 10.0);
                let life = r.range(0.5, 1.1);
                let size = r.range(5.0, 9.0);
                let flag = if r.chance(0.5) { PF::SMOKES | PF::BIG } else { 0 };
                self.ps.spawn(P::FIRE, x, y, js::cos(a) * sp, js::sin(a) * sp * 0.75 - 30.0, life, 0, size, 0.0, flag);
            }
            for _ in 0..9 {
                let x = r.range(-6.0, 6.0);
                let vx = r.range(-14.0, 14.0);
                let vy = -r.range(130.0, 220.0);
                let life = r.range(0.8, 1.2);
                let size = r.range(6.0, 8.5);
                let delay = r.range(0.0, 0.12);
                self.ps.spawn(P::FIRE, x, -6.0, vx, vy, life, 0, size, delay, PF::SMOKES | PF::BIG);
            }
            for _ in 0..n("smoke") {
                let a = r.range(-PI, 0.0);
                let d = r.range(4.0, 18.0);
                let y = -r.range(6.0, 24.0);
                let vx = js::cos(a) * r.range(10.0, 40.0);
                let vy = -r.range(30.0, 110.0);
                let life = r.range(1.8, 2.8);
                let size = r.range(8.0, 12.0);
                let delay = r.range(0.15, 0.5);
                self.ps.spawn(P::SMOKE, js::cos(a) * d, y, vx, vy, life, 0, size, delay, PF::BIG);
            }
            for _ in 0..16 {
                let s = r.sign();
                let x = s * r.range(4.0, 18.0);
                let y = -r.range(1.0, 5.0);
                let vx = s * r.range(60.0, 130.0) + 10.0;
                let vy = -r.range(2.0, 12.0);
                let life = r.range(1.2, 2.0);
                let size = r.range(5.0, 8.0);
                let delay = r.range(0.0, 0.06);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..n("sparks") {
                let a = -PI / 2.0 + r.range(-1.3, 1.3) + 0.15;
                let sp = r.range(100.0, 300.0);
                let life = r.range(0.2, 0.7);
                self.ps.spawn(P::SPARK, 0.0, -4.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..n("embers") {
                let a = r.range(0.0, TAU);
                let sp = r.range(40.0, 150.0);
                let life = r.range(1.2, 2.6);
                self.ps.spawn(P::EMBER, js::cos(a) * 8.0, -8.0 + js::sin(a) * 6.0, js::cos(a) * sp, js::sin(a) * sp - 70.0, life, h[3], 1.0, 0.0, 0);
            }
            for _ in 0..n("brands") {
                let a = -PI / 2.0 + r.range(-1.0, 1.05);
                let sp = r.range(130.0, 240.0);
                let life = r.range(0.7, 1.3);
                self.ps.spawn(P::BRAND, 0.0, -6.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..n("rocks") {
                let x = r.range(-8.0, 8.0);
                let vx = r.range(-80.0, 110.0);
                let vy = -r.range(140.0, 340.0);
                let life = r.range(1.8, 2.8);
                let a = r.range(0.0, TAU);
                let va = r.range(-16.0, 16.0);
                let sz = r.int(1.0, 3.0);
                let ramp = vec![self.outline, st.shade, st.body, st.light, mix(st.light, WHITE, 0.3)];
                self.bits.add(Bit { kind: B::CHUNK, x, y: -3.0, vx, vy, g: 1.0, drag: 0.4, bounce: 0.3, life, a, va, s: sz, ramp: Some(ramp), ..Bit::default() });
                self.dusted.push(false);
            }
            for _ in 0..n("grit") {
                let u = r.range(-1.0, 1.0);
                let a = -PI / 2.0 + u * 0.7 + 0.15;
                let sp = r.range(90.0, 270.0) * (1.0 - 0.4 * u.abs());
                let life = r.range(1.2, 2.2);
                let col = r.pick(&[st.light, st.body, st.body, st.shade]);
                let size = if r.chance(0.45) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, u * 6.0, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
        }
        // Bits has no room for the JS `dusted` mark: keep it alongside, dropping what update() removes
        let keep: Vec<bool> = self.bits.list.iter().map(|b| b.life - dt > 0.0).collect();
        let mut kk = keep.iter();
        self.dusted.retain(|_| *kk.next().unwrap());
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.dusted[i] {
                self.dusted[i] = true;
                for _ in 0..3 {
                    let x = b.x + r.range(-1.5, 1.5);
                    let vx = r.sign() * r.range(8.0, 35.0);
                    let vy = -r.range(2.0, 18.0);
                    let life = r.range(0.3, 0.6);
                    let size = r.range(1.3, 2.6);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, st.dust, size, 0.0, 0);
                }
            }
        }
        self.blazes.update(dt, &mut self.ps);
        let blazes = &mut self.blazes;
        self.ps.update_with(dt, |x, y| {
            let life = r.range(0.9, 1.6);
            let power = r.range(0.5, 0.85);
            blazes.add(x, y - 0.25, life, power);
        });
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.crater(p);
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Back));
        p.on(Layer::Base);
        self.blazes.draw_back(p);
        p.on(Layer::Back);
        let (t, h, st) = (self.t, &self.h, &self.st);
        let k = (t - HIT) / 0.5;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, 110.0 * ease::out_cubic(k), 0.16, js::max(1.0, 5.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, h[4], h[1]], |g| js::sin(g) < 0.0, false);
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (t, h, st, glow, ux, uy, s) = (self.t, &self.h, &self.st, self.glow, self.ux, self.uy, self.s);
        let k = (t - HIT) / 0.5;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, 110.0 * ease::out_cubic(k), 0.16, js::max(1.0, 5.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, h[4], h[1]], |g| js::sin(g) >= 0.0, k < 0.12);
        }
        for b in &self.bits.list {
            rock(p, b, st, self.outline);
        }
        if t < HIT {
            // the comet: tongues of flame streaming back off the rock, the rock, its light; the floor lights up below
            let [x, y] = pos(t);
            let nz = |rate: f64, seed: f64, off: f64| noise(t * rate + off, seed);
            floor_light(p, 0.0, 0.5, 30.0 + 40.0 * (t / HIT), 7.0, glow, 0.5 * js::pow(t / HIT, 2.0));
            for (i, &[l, w, off]) in [[36.0, 7.0, 0.0], [26.0, 7.5, -2.5], [26.0, 7.5, 2.5], [16.0, 8.0, 0.0]].iter().enumerate() {
                let n = (s + i as f64) * 13.0;
                flame_blade(p, x - uy * off, y + ux * off, -ux, -uy, l * (0.85 + 0.25 * nz(5.0, n, 0.0)), w, nz(3.0, n + 3.0, 0.0) * 3.0, &nz, n, h, LAYERS, 0.5, 1.6);
            }
            self.meteor(p, x, y, 6.5 * o.num("size"), 0.0, 1.0);
            p.glow(x, y, 46.0, glow, 0.55);
            p.glow(x, y, 12.0, h[1], 0.4);
        } else {
            // the core of the meteor sits half-buried in the crater, cooling
            let a = t - HIT;
            let cool = clamp01(a / 2.8);
            let end = 1.0 - smooth(DUR - 1.1, DUR - 0.2, t);
            if end > 0.0 {
                self.meteor(p, 0.0, 0.0, 5.5 * o.num("size"), cool, end);
                p.glow(0.0, -2.0, 22.0, glow, 0.4 * (1.0 - cool) * end);
            }
        }
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Front));
        let h = &self.h;
        // the hero frame: a white-hot flash and a flare of rays
        let f = (t - HIT) / 0.08;
        if f > 0.0 && f < 1.0 {
            p.circle(0.0, -6.0, 11.0 * (1.0 - f * 0.3) + 1.5, h[3], 1.0);
            p.circle(0.0, -6.0, 11.0 * (1.0 - f * 0.3), if f < 0.5 { h[1] } else { h[2] }, 1.0);
            p.circle(0.0, -6.0, 7.0 * (1.0 - f * 0.3), if f < 0.5 { WHITE } else { h[1] }, 1.0);
        }
        let fr = (t - HIT) / 0.24;
        if fr > 0.0 && fr < 1.0 {
            flare(p, 0.0, -6.0, 44.0 * js::pow(1.0 - fr, 1.4), 1.0 - fr, &[h[6], h[4], h[2], h[1]]);
        }
        self.lights.draw(p);
    }
}
