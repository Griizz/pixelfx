// The blast (fire puffs that cool into smoke, sparks, embers, burning brands that land and keep burning, grit, scorch,
// rings) is adapted from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cull, draw_ps, fade_edges, fire_ramp, heat_ramp, outline, pool, scorch, Rock, Rocks};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 5.2;
const SIZE: [f64; 2] = [300.0, 240.0];
const ORIGIN: [f64; 2] = [150.0, 204.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Barrel explosion",
        desc: "An explosive barrel shudders, its lid bulging and spitting flame, then blows: a fireball column, staves and the lid flying, burning fuel splashed over the floor.",
        tags: &["explosion", "barrel", "fire", "smoke", "debris", "ground", "one-shot"],
        size: SIZE,
        origin: ORIGIN,
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "barrel": ["#1c0a0e", "#4a1218", "#7c1a1e", "#b02a26", "#d8483a", "#f08a70"],
            "fire": 30,
            "smoke": 12,
            "sparks": 90,
            "embers": 40,
            "brands": 14,
            "staves": 9,
            "pools": 7,
            "seed": 8
        }"##,
        controls: &[
            Control { key: "fire", label: "Fire puffs", group: "Blast", help: "Fire puffs in the fireball.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Puffs of oily black smoke.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "sparks", label: "Spark count", group: "Sparks", help: "Sparks thrown out by the blast.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "embers", label: "Ember count", group: "Sparks", help: "Glowing embers that drift away.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "brands", label: "Burning fuel", group: "Debris", help: "Burning fuel flung out that lands and keeps burning.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "staves", label: "Barrel staves", group: "Debris", help: "Plates torn off the drum and thrown out.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "pools", label: "Fuel pools", group: "Debris", help: "Puddles of fuel left burning on the floor.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "barrel", label: "Barrel palette", group: "Colour", help: "Colours of the barrel, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const BLOW: f64 = 0.8;
const BW: f64 = 8.0;
const BH: f64 = 22.0;
const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

struct Lid {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    on: bool,
    rest: bool,
}
struct Pool {
    x: f64,
    w: f64,
}

struct Barrel {
    f: Vec<u32>,
    fr: Vec<u32>,
    hr: Vec<u32>,
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    blazes: Blazes,
    lights: Lights,
    staves: Rocks,
    oil: u32,
    soot: u32,
    lid: Lid,
    pools: Vec<Pool>,
    t: f64,
    blown: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let fr = fire_ramp(&f);
    let hr = heat_ramp(&fr);
    let c = fit(&o.ramp("barrel"), 6);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let blazes = Blazes::new(&ps);
    Box::new(Barrel {
        f,
        fr,
        hr,
        c,
        r,
        ps,
        blazes,
        lights: Lights::new(),
        staves: Rocks::new(Box::new(|_| 0.0)),
        oil: hex("#221a22"),
        soot: hex("#1f1a24"),
        lid: Lid { x: 0.0, y: -BH, vx: 0.0, vy: 0.0, a: 0.0, va: 0.0, on: false, rest: false },
        pools: Vec::new(),
        t: 0.0,
        blown: false,
    })
}

impl Barrel {
    fn blow(&mut self, o: &Opts) {
        let n = |k: &str| o.num(k) as i64;
        self.blown = true;
        let (r, f) = (&self.r, &self.f);
        let ps = &mut self.ps;
        let y = -BH * 0.5;
        self.lights.add(0.0, y - 20.0, 90.0, mix(f[3], f[6], 0.45), 0.85, 0.9);
        self.lights.add(0.0, y, 44.0, WHITE, 0.7, 0.09);
        // the fireball: bursting out, then a column of fire driven up out of the drum
        for _ in 0..5 {
            let x = r.range(-3.0, 3.0);
            let yy = y + r.range(-3.0, 3.0);
            let vx = r.range(-20.0, 20.0);
            let vy = r.range(-40.0, -10.0);
            let life = r.range(0.18, 0.28);
            let sz = r.range(9.0, 12.0);
            ps.spawn(P::FIRE, x, yy, vx, vy, life, 0, sz, 0.0, 0);
        }
        for _ in 0..n("fire") {
            let a = r.range(-PI - 0.15, 0.15);
            let d = r.range(0.0, 8.0);
            let sp = r.range(50.0, 190.0);
            let life = r.range(0.55, 1.05);
            let sz = r.range(5.0, 10.0);
            let fl = if r.chance(0.5) { PF::SMOKES | PF::BIG } else { 0 };
            ps.spawn(P::FIRE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * 0.8 - 40.0, life, 0, sz, 0.0, fl);
        }
        for _ in 0..12 {
            let x = r.range(-6.0, 6.0);
            let yy = y - r.range(0.0, 10.0);
            let vx = r.range(-14.0, 14.0);
            let vy = -r.range(170.0, 300.0);
            let life = r.range(0.7, 1.15);
            let sz = r.range(6.0, 10.0);
            let dl = r.range(0.0, 0.12);
            let fl = if r.chance(0.7) { PF::SMOKES | PF::BIG } else { 0 };
            ps.spawn(P::FIRE, x, yy, vx, vy, life, 0, sz, dl, fl);
        }
        // oily black smoke
        for _ in 0..n("smoke") {
            let a = r.range(-PI, 0.0);
            let d = r.range(4.0, 16.0);
            let vy = -r.range(30.0, 90.0);
            let life = r.range(1.6, 2.6);
            let sz = r.range(8.0, 13.0);
            let dl = r.range(0.1, 0.4);
            ps.spawn(P::SMOKE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * 30.0, vy, life, self.soot, sz, dl, PF::BIG);
        }
        for _ in 0..n("sparks") {
            let a = r.range(0.0, TAU);
            let sp = r.range(160.0, 400.0);
            let life = r.range(0.2, 0.6);
            ps.spawn(P::SPARK, 0.0, y, js::cos(a) * sp, js::sin(a) * sp - 70.0, life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..n("embers") {
            let a = r.range(0.0, TAU);
            let sp = r.range(30.0, 140.0);
            let life = r.range(1.2, 2.6);
            ps.spawn(P::EMBER, js::cos(a) * 8.0, y + js::sin(a) * 8.0, js::cos(a) * sp, js::sin(a) * sp - 70.0, life, f[3], 1.0, 0.0, 0);
        }
        // burning fuel flung out in arcs: it lands and keeps burning
        for _ in 0..n("brands") {
            let a = -PI / 2.0 + r.range(-1.2, 1.2);
            let sp = r.range(120.0, 300.0);
            let x = r.range(-4.0, 4.0);
            let life = r.range(0.8, 1.4);
            ps.spawn(P::BRAND, x, y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
        }
        // the staves: the drum's plates torn off and thrown out, tumbling
        for i in 0..n("staves") {
            let side = if i % 2 != 0 { 1.0 } else { -1.0 };
            let a = -PI / 2.0 + side * r.range(0.25, 1.15);
            let sp = r.range(170.0, 330.0);
            let x = side * r.range(2.0, 6.0);
            let yy = -r.range(4.0, BH - 4.0);
            let life = r.range(3.0, 3.8);
            let an = r.range(0.0, TAU);
            let va = r.range(-16.0, 16.0);
            let s = r.range(9.0, 13.0);
            let heat = r.range(0.4, 0.9);
            self.staves.add(Rock::new(Bit { kind: B::CHUNK, x, y: yy, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: 1.0, drag: 0.5, bounce: 0.35, life, a: an, va, s, ..Bit::default() }, heat));
        }
        // the lid, flung high and spinning
        let lid = &mut self.lid;
        lid.on = true;
        lid.x = 0.0;
        lid.y = -BH;
        lid.vx = r.range(-40.0, 40.0);
        lid.vy = -r.range(430.0, 480.0);
        lid.a = 0.0;
        lid.va = r.sign() * r.range(10.0, 14.0);
        // the fuel on the floor, and the floor's own dust and grit
        for _ in 0..n("pools") {
            let x = r.range(-34.0, 34.0);
            let w = r.range(5.0, 10.0);
            self.pools.push(Pool { x, w });
            let life = r.range(2.2, 3.0);
            let power = r.range(0.8, 1.3);
            self.blazes.add(x, -0.25, life, power);
        }
        for _ in 0..12 {
            let s = r.sign();
            let x = s * r.range(0.0, 10.0);
            let yy = -r.range(1.0, 4.0);
            let vx = s * r.range(80.0, 220.0);
            let vy = -r.range(2.0, 12.0);
            let life = r.range(1.1, 1.8);
            let sz = r.range(6.0, 9.0);
            let dl = r.range(0.0, 0.05);
            ps.spawn(P::SMOKE, x, yy, vx, vy, life, hex("#7d7280"), sz, dl, PF::BIG);
        }
        for _ in 0..60 {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * 0.7;
            let sp = r.range(120.0, 330.0) * (1.0 - 0.4 * u.abs());
            let life = r.range(1.1, 1.9);
            let col = r.pick(&[hex("#5a4f6b"), hex("#3e3650"), hex("#776c88")]);
            let sz = if r.chance(0.4) { 2.0 } else { 1.0 };
            ps.spawn(P::GRIT, u * 6.0, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
    }
}

impl Sim for Barrel {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.blown {
            let r = &self.r;
            // the drum strains: flame and smoke spitting from the seam under the lid, quicker as it goes
            let k = t / BLOW;
            if r.chance((6.0 + 30.0 * k * k) * dt) {
                let s = r.sign();
                let x = s * r.range(4.0, 7.0);
                let vx = s * r.range(20.0, 60.0);
                let vy = -r.range(20.0, 60.0);
                let life = r.range(0.15, 0.3);
                let sz = r.range(1.5, 3.0);
                self.ps.spawn(P::FIRE, x, -BH + 1.0, vx, vy, life, 0, sz, 0.0, 0);
                let vx = s * r.range(40.0, 140.0);
                let vy = -r.range(20.0, 120.0);
                let life = r.range(0.1, 0.25);
                self.ps.spawn(P::SPARK, s * 6.0, -BH + 1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(10.0 * dt) {
                let x = r.range(-5.0, 5.0);
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(15.0, 35.0);
                let life = r.range(0.8, 1.3);
                let sz = r.range(2.5, 4.0);
                self.ps.spawn(P::SMOKE, x, -BH, vx, vy, life, 0, sz, 0.0, 0);
            }
            if t >= BLOW {
                self.blow(o);
            }
        }
        let r = &self.r;
        let lid = &mut self.lid;
        if lid.on && !lid.rest {
            lid.vy += 950.0 * dt;
            lid.vx -= lid.vx * 0.4 * dt;
            lid.x += lid.vx * dt;
            lid.y += lid.vy * dt;
            lid.a += lid.va * dt;
            if lid.y >= -1.0 && lid.vy > 0.0 {
                // a clank: sparks and dust where it lands, then it bounces flat and settles
                for _ in 0..6 {
                    let vx = r.range(-90.0, 90.0);
                    let vy = -r.range(40.0, 140.0);
                    let life = r.range(0.1, 0.25);
                    self.ps.spawn(P::SPARK, lid.x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..5 {
                    let x = lid.x + r.range(-4.0, 4.0);
                    let vx = r.sign() * r.range(15.0, 60.0);
                    let vy = -r.range(4.0, 18.0);
                    let life = r.range(0.35, 0.7);
                    let sz = r.range(1.8, 3.0);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, hex("#7d7280"), sz, 0.0, 0);
                }
                lid.y = -1.0;
                if lid.vy > 160.0 {
                    lid.vy *= -0.3;
                    lid.vx *= 0.5;
                    lid.va *= 0.5;
                } else {
                    lid.rest = true;
                    lid.a = PI / 2.0;
                }
            }
        }
        self.staves.update(dt);
        let mut i = self.staves.list.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.staves.list[i];
            if b.b.x < X0 + 8.0 || b.b.x > X1 - 8.0 {
                self.staves.list.remove(i);
            } else if b.heat > 0.0 {
                b.heat = js::max(0.0, b.heat - dt * 0.35);
            }
        }
        self.blazes.update(dt, &mut self.ps);
        let blazes = &mut self.blazes;
        self.ps.update_with(dt, |x, y| {
            let life = r.range(1.2, 2.2);
            let power = r.range(0.6, 1.0);
            blazes.add(x, y - 0.25, life, power);
        });
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 24.0, Y1);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, oil) = (&self.f, self.t, self.oil);
        if self.blown {
            let u = t - BLOW;
            let out = 1.0 - smooth(D - BLOW - 1.0, D - BLOW - 0.2, u);
            scorch(p, &self.hr, u, 30.0, 2.2, out, 3.0);
            // the spilled fuel: a dark slick on the floor, lit by its own fire, shrinking as it burns off
            p.on(Layer::Back);
            let left = 1.0 - smooth(1.6, 3.4, u);
            if left > 0.0 {
                for q in &self.pools {
                    let mut x = (-q.w * left).floor();
                    while x <= (q.w * left).ceil() {
                        let e = x.abs() / (q.w * left + 0.01);
                        p.dot(q.x + x, 1.0, if rand!((q.x + x).floor(), (t * 12.0).floor()) < 0.25 { f[4] } else { oil }, out * (if e < 0.8 { 1.0 } else { 0.6 }));
                        if e < 0.6 {
                            p.dot(q.x + x, 2.0, oil, out * 0.8);
                        }
                        x += 1.0;
                    }
                }
            }
            let k = u / 0.45;
            if k < 1.0 {
                p.on(Layer::Back);
                band(p, 0.0, 0.5, 100.0 * ease::out_cubic(k), 0.16, js::max(1.0, 4.5 * (1.0 - k)), 1.15 - k, &[hex("#4a3f69"), hex("#6e6390"), f[3], f[6]], |g| js::sin(g) < 0.0, false);
            }
        }
        draw_ps(p, &mut self.ps, Pass::Back, &self.fr);
        p.on(Layer::Base);
        self.blazes.draw_back(p);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, c, t) = (&self.f, &self.c, self.t);
        if !self.blown {
            // the barrel, shaking harder, its lid bulging
            let k = t / BLOW;
            let jx = js::sin(t * 70.0) * k * k * 1.4;
            let jy = js::sin(t * 53.0).abs() * k * k * 0.8;
            draw_barrel(p, c, jx, -jy, k);
            p.glow(0.0, -BH, 10.0 + 8.0 * k, f[4], 0.25 + 0.35 * k * k * (0.6 + 0.4 * js::sin(t * 40.0)));
        } else {
            let u = t - BLOW;
            let k = u / 0.45;
            if k < 1.0 {
                band(p, 0.0, 0.5, 100.0 * ease::out_cubic(k), 0.16, js::max(1.0, 4.5 * (1.0 - k)), 1.15 - k, &[hex("#4a3f69"), hex("#6e6390"), f[3], f[6]], |g| js::sin(g) >= 0.0, false);
            }
        }
        draw_ps(p, &mut self.ps, Pass::Front, &self.fr);
        for b in &self.staves.list {
            stave(p, &b.b, b.heat, c, &self.fr);
        }
        if self.lid.on {
            draw_lid(p, c, &self.lid, js::min(1.0, (D - t) / 0.4));
        }
        if self.blown {
            let u = t - BLOW;
            if u < 0.08 {
                let k2 = 1.0 - u / 0.08;
                let r = 18.0 * (0.85 + 0.15 * k2);
                let y = -BH * 0.5;
                p.circle(0.0, y, r + 1.4, f[2], 1.0);
                p.circle(0.0, y, r, if k2 > 0.45 { f[6] } else { f[5] }, 1.0);
                p.circle(0.0, y, r * 0.6, if k2 > 0.45 { WHITE } else { f[6] }, 1.0);
            }
            if u < 0.22 {
                flare(p, 0.0, -BH * 0.5, 54.0 * js::pow(1.0 - u / 0.22, 1.4), 1.0 - u / 0.22, f);
            }
            // the burning fuel lights the floor
            pool(p, 0.0, 1.0, 90.0, 14.0, f[3], 0.5 * js::max(0.0, 1.0 - u / 0.7) + 0.22 * (1.0 - smooth(1.6, 3.4, u)));
        }
        self.lights.draw(p);
    }
}

// a steel drum standing on the floor at x: red, two ribs, a lit left side, a dark right side, an outline, a pale
// band; the lid bulges with k
fn draw_barrel(p: &mut Painter, c: &[u32], x: f64, y: f64, k: f64) {
    let bulge = js::round(k * k * 2.0);
    let ol = outline();
    let (b0, b1, b2) = (hex("#e8d8b0"), hex("#b8a888"), hex("#6e6050"));
    p.shade(x - BW - 1.0, y - BH - 3.0, x + BW + 1.0, y + 0.5, |px, py, _| {
        let dx = (px - x) / BW;
        let v = (y - py) / BH; // dx -1..1 across, v 0 at the floor .. 1 at the top
        if dx.abs() > 1.1 || v < 0.0 || v > 1.05 {
            return 0;
        }
        let edge = dx.abs() > 0.92 || v > 0.97 || v < 0.04;
        if edge {
            return ol;
        }
        let rib = (v - 0.33).abs() < 0.035 || (v - 0.67).abs() < 0.035;
        let rib_lit = (v - 0.31).abs() < 0.03 || (v - 0.65).abs() < 0.03;
        let band = v > 0.44 && v < 0.56;
        let lit = -dx; // light from the left
        let mut i: f64 = if lit > 0.55 {
            5.0
        } else if lit > 0.15 {
            4.0
        } else if lit > -0.35 {
            3.0
        } else if lit > -0.75 {
            2.0
        } else {
            1.0
        };
        if band {
            return if lit > 0.3 { b0 } else if lit > -0.4 { b1 } else { b2 };
        }
        if rib {
            i = js::max(1.0, i - 2.0);
        } else if rib_lit {
            i = js::min(5.0, i + 1.0);
        }
        c[i as usize]
    });
    // the lid: a dark ellipse with a lit rim, pushed up as the drum swells
    p.ellipse(x, y - BH - bulge * 0.5, BW - 0.5, 2.2 + bulge * 0.4, |d: f64, a: f64| if d > 0.7 { if js::sin(a) < 0.0 { c[4] } else { c[2] } } else { c[1] }, 1.0);
}

// a stave: a curved plate torn from the drum, its painted face and its dark inside showing as it turns; hot edges glow
fn stave(p: &mut Painter, b: &Bit, heat: f64, c: &[u32], fr: &[u32]) {
    let ol = outline();
    let fade = js::min(1.0, b.life / 0.5);
    let ca = js::cos(b.a);
    let sa = js::sin(b.a);
    let l = b.s;
    let face = js::cos(b.a * 1.7) > 0.0;
    let mut d = -l / 2.0;
    while d <= l / 2.0 {
        let bow = (1.0 - js::pow((2.0 * d) / l, 2.0)) * 1.2;
        let x = b.x + ca * d - sa * bow;
        let y = b.y + sa * d + ca * bow;
        let hot = heat > 0.3 && d.abs() > l / 2.0 - 1.0;
        p.dot(x + sa, y - ca, ol, fade);
        p.dot(x, y, if hot { fr[if heat > 0.6 { 3 } else { 5 }] } else if face { c[4] } else { c[1] }, fade);
        p.dot(x - sa, y + ca, if face { c[2] } else { ol }, fade);
        d += 0.5;
    }
    if heat > 0.3 {
        p.glow(b.x, b.y, 6.0, fr[4], 0.25 * heat * fade);
    }
}

// the lid: a disc turning as it flies (an ellipse whose width follows its spin), lying flat once it lands
fn draw_lid(p: &mut Painter, c: &[u32], lid: &Lid, a: f64) {
    let w = js::max(0.8, js::cos(lid.a).abs() * 7.5);
    let h = js::max(1.2, js::sin(lid.a).abs() * 7.5);
    let rx = if lid.rest { 7.5 } else { w };
    let ry = if lid.rest { 1.6 } else { h };
    let y = lid.y - if lid.rest { 0.5 } else { 0.0 };
    p.ellipse(lid.x, y, rx + 0.8, ry + 0.8, outline(), a);
    p.ellipse(lid.x, y, rx, ry, |d: f64, an: f64| if d > 0.65 { if js::sin(an) < 0.0 { c[4] } else { c[2] } } else { c[3] }, a);
}
