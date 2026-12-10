// The particle recipe (fire puffs that cool into smoke, sparks, embers, burning brands, grit, rocks, scorch) is
// adapted from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{stone, Rock, Rocks, Stone};
use pixelfx::core::js;
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::render::frame_count;
use pixelfx::core::*;

const D: f64 = 5.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Explosion",
        desc: "A ground blast: a white flash and shock rings, fire that cools into a rolling smoke column, sparks, burning brands that land and keep burning, tumbling rocks and a glowing scorch.",
        tags: &["explosion", "fire", "smoke", "debris", "impact", "one-shot"],
        size: [300.0, 240.0],
        origin: [150.0, 196.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"], "stone": "#4a3f69", "size": 1, "fire": 1, "smoke": 1, "sparks": 1, "embers": 1, "brands": 1, "rocks": 1, "seed": 7 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        geometry: Some(geometry),
        steps: &[("size", Step::Num(0.1))],
        controls: &[
            Control { key: "size", label: "Blast size", group: "Blast", help: "Radius of the explosion; the canvas grows with it.", kind: ControlKind::Num { min: 0.5, max: 2.5, step: 0.1 } },
            Control { key: "fire", label: "Fire density", group: "Blast", help: "How many fire puffs the fireball throws.", kind: ControlKind::Num { min: 0.2, max: 2.0, step: 0.1 } },
            Control { key: "smoke", label: "Smoke density", group: "Smoke", help: "How much smoke the blast leaves.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "sparks", label: "Spark density", group: "Sparks", help: "How many sparks fly out.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "embers", label: "Ember density", group: "Sparks", help: "How many glowing embers drift.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "brands", label: "Burning brands", group: "Debris", help: "Flaming scraps that land and keep burning.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "rocks", label: "Rock density", group: "Debris", help: "Rocks thrown up by the blast.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Rock colour", group: "Colour", help: "Colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// the canvas at size 1, scaled up with a bigger blast; a smaller one still throws sparks and smoke about as far
fn geometry(o: &Opts) -> Geometry {
    let g = js::max(1.0, o.num("size"));
    let (ox, oy, below) = ((150.0 * g).round(), (196.0 * g).round(), (44.0 * g).round());
    Geometry { size: [ox * 2.0, oy + below], origin: [ox, oy], frames: frame_count(&EFFECT.meta, EFFECT.meta.fps) }
}

// the floor under the blast: white-hot, cooling through the fire ramp to soot
#[allow(clippy::too_many_arguments)]
fn scorch(p: &mut Painter, f: &[u32], t: f64, rx0: f64, cool: f64, fade: f64) {
    if fade <= 0.0 {
        return;
    }
    let (soot, soot2) = (hex("#0d0a12"), hex("#17121d"));
    let rx = rx0 * js::min(1.0, t / 0.08);
    let ry = 4.0;
    let heat: Vec<u32> = f.iter().rev().copied().collect();
    let hn = heat.len() as f64;
    for y in 0..=2 {
        let y = y as f64;
        let mut x = (-rx).floor();
        while x <= rx.ceil() {
            let dx = (x + 0.5) / rx;
            let dy = (y + 0.5) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= 1.0 {
                let k = rand!(x * 31.0 + y, 3);
                let tt = js::pow(clamp01(1.0 - t / cool), 1.4) * (1.25 - d) - k * 0.35;
                if tt > 0.06 {
                    let c = heat[js::min(hn - 1.0, ((1.0 - js::min(1.0, tt)) * (hn - 1.0)).floor()) as usize];
                    p.dot(x, y, c, fade);
                    if (js::i32(x) & 3) == 0 {
                        p.glow(x + 0.5, y, 6.0, c, 0.18 * tt * fade);
                    }
                } else {
                    p.dot(x, y, if d < 0.5 { soot } else { soot2 }, (if d < 0.95 - k * 0.3 { 1.0 } else { 1.0 - d }) * fade);
                }
            }
            x += 1.0;
        }
    }
}

// a rock: a lit side, a shaded side, an outline, spinning
fn rock(p: &mut Painter, b: &Bit, st: &Stone) {
    let ol = hex("#1a1422");
    let r = 0.6 + b.s * 0.75;
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    let (bx, by) = (b.x, b.y);
    p.shade(bx - r - 1.0, by - r - 1.0, bx + r + 1.0, by + r + 1.0, |x, y, out| {
        let dx = x - bx;
        let dy = y - by;
        let d = js::hypot(dx * 1.15, dy);
        if d > r + 0.9 {
            return 0;
        }
        let lit = dx * lx + dy * ly;
        out.c = if d > r {
            ol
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

struct Flash {
    r: f64,
    life: f64,
    max: f64,
}
struct Ring {
    r0: f64,
    r1: f64,
    life: f64,
    max: f64,
    thick: f64,
    c: u32,
}

struct SmallExplosion {
    f: Vec<u32>,
    s: f64,
    rad: f64,
    st: Stone,
    r: Rng,
    ps: Particles,
    blazes: Blazes,
    rocks: Rocks,
    lights: Lights,
    flashes: Vec<Flash>,
    rings: Vec<Ring>,
    y: f64,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let size = o.num("size");
    let (k_fire, k_smoke, k_sparks, k_embers, k_brands, k_rocks) = (o.num("fire"), o.num("smoke"), o.num("sparks"), o.num("embers"), o.num("brands"), o.num("rocks"));
    let rad = 18.0 * size;
    let power = 0.9 * js::pow(size, 0.8);
    let earth = 1.6;
    let st = stone(o.color("stone"));
    let r = Rng::new(s);
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let blazes = Blazes::new(&ps);
    let mut rocks = Rocks::new(Box::new(|_| 0.0));
    let mut lights = Lights::new();
    let mut flashes = Vec::new();
    let mut rings = Vec::new();
    let y = -rad * 0.3;

    // the fireball
    flashes.push(Flash { r: rad * 1.05, life: 0.06, max: 0.06 });
    rings.push(Ring { r0: rad * 0.45, r1: rad * 2.7, life: 0.34, max: 0.34, thick: 3.0, c: f[5] });
    rings.push(Ring { r0: rad * 0.3, r1: rad * 1.6, life: 0.22, max: 0.22, thick: 1.8, c: f[3] });
    lights.add(0.0, y, rad * 3.4, rgb(255.0, 176.0, 96.0), 0.6 * power, 0.7);
    lights.add(0.0, y, rad * 1.6, WHITE, 0.6, 0.08);
    for _ in 0..5 {
        let x = r.range(-2.5, 2.5);
        let yy = y + r.range(-2.5, 2.5);
        let vx = r.range(-20.0, 20.0);
        let vy = r.range(-40.0, -10.0);
        let life = r.range(0.18, 0.3);
        let sz = r.range(rad * 0.4, rad * 0.55);
        ps.spawn(P::FIRE, x, yy, vx, vy, life, 0, sz, 0.0, 0);
    }
    for _ in 0..js::round(28.0 * power * k_fire) as i64 {
        let a = r.range(0.0, TAU);
        let d = r.range(0.0, rad * 0.55);
        let sp = r.range(40.0, 210.0) * power;
        let life = r.range(0.55, 1.15);
        let sz = r.range(rad * 0.22, rad * 0.46);
        let fl = if r.chance(0.45) { PF::SMOKES | PF::BIG } else { 0 };
        ps.spawn(P::FIRE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * 0.8 - 40.0, life, 0, sz, 0.0, fl);
    }
    for _ in 0..5 {
        let a = r.range(0.0, TAU);
        let d = r.range(rad * 0.1, rad * 0.5);
        let life = r.range(0.9, 1.5);
        let sz = r.range(rad * 0.15, rad * 0.26);
        let dl = r.range(0.06, 0.2);
        ps.spawn(P::SMOKE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * 30.0, js::sin(a) * 20.0 - 30.0, life, rgb(34.0, 29.0, 38.0), sz, dl, PF::BIG);
    }
    for _ in 0..5 {
        let x = r.range(-rad * 0.25, rad * 0.25);
        let vx = r.range(-12.0, 12.0);
        let vy = r.range(-180.0, -100.0);
        let life = r.range(0.8, 1.3);
        let sz = r.range(rad * 0.24, rad * 0.36);
        let dl = r.range(0.0, 0.1);
        let fl = if r.chance(0.6) { PF::SMOKES | PF::BIG } else { 0 };
        ps.spawn(P::FIRE, x, y, vx, vy, life, 0, sz, dl, fl);
    }
    for _ in 0..js::round(10.0 * power * k_smoke) as i64 {
        let a = r.range(0.0, TAU);
        let d = r.range(0.0, rad * 0.7);
        let sp = r.range(15.0, 100.0);
        let life = r.range(1.8, 2.8);
        let sz = r.range(rad * 0.26, rad * 0.44);
        let dl = r.range(0.12, 0.45);
        ps.spawn(P::SMOKE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * 0.6 - 35.0, life, 0, sz, dl, PF::BIG);
    }
    for _ in 0..js::round(80.0 * power * k_sparks) as i64 {
        let a = r.range(0.0, TAU);
        let sp = r.range(140.0, 380.0) * power;
        let life = r.range(0.18, 0.6);
        ps.spawn(P::SPARK, 0.0, y, js::cos(a) * sp, js::sin(a) * sp - 70.0, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..js::round(40.0 * power * k_embers) as i64 {
        let a = r.range(0.0, TAU);
        let sp = r.range(30.0, 150.0);
        let life = r.range(1.2, 2.6);
        ps.spawn(P::EMBER, js::cos(a) * rad * 0.4, y + js::sin(a) * rad * 0.4, js::cos(a) * sp, js::sin(a) * sp - 75.0, life, f[3], 1.0, 0.0, 0);
    }
    // the bound is re-rolled on every pass, as in JS
    let mut i = 0.0;
    while i < js::round(r.range(9.0, 14.0) * js::max(0.0, power - 0.55) * k_brands) {
        let a = -PI / 2.0 + r.range(-1.35, 1.35);
        let sp = r.range(170.0, 330.0);
        let life = r.range(0.7, 1.3);
        ps.spawn(P::BRAND, 0.0, y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
        i += 1.0;
    }
    // the ground's part: dust rolling out along the floor, rocks and grit thrown up, a dust column
    for _ in 0..js::round(rad * 0.5) as i64 {
        let sg = r.sign();
        let x = sg * r.range(0.0, rad * 0.6);
        let yy = -r.range(1.0, 5.0 + rad * 0.04);
        let vx = sg * r.range(3.0, 9.5) * rad;
        let vy = -r.range(2.0, 15.0);
        let life = r.range(1.1, 2.0);
        let sz = r.range(4.0, 7.0) + rad / 6.0;
        let dl = r.range(0.0, 0.06);
        ps.spawn(P::SMOKE, x, yy, vx, vy, life, st.dust, sz, dl, PF::BIG);
    }
    let mut i = 0.0;
    while i < 26.0 * js::min(1.5, size) * k_rocks {
        let x = r.range(-0.4, 0.4) * rad;
        let vx = r.range(-9.0, 9.0) * rad * 0.25;
        let vy = -r.range(7.0, 16.0) * rad * 0.9;
        let life = r.range(1.8, 2.6);
        let a = r.range(0.0, TAU);
        let va = r.range(-16.0, 16.0);
        let s = r.int(1.0, 3.0);
        rocks.add(Rock::new(Bit { kind: B::CHUNK, x, y: -3.0, vx, vy, g: 1.0, drag: 0.4, bounce: 0.3, life, a, va, s, ..Bit::default() }, 0.0));
        i += 1.0;
    }
    for _ in 0..js::round(earth * rad * 4.0) as i64 {
        let u = r.range(-1.0, 1.0);
        let a = -PI / 2.0 + u * 0.5;
        let sp = r.range(5.0, 15.0) * rad * (1.0 - 0.45 * u.abs());
        let life = r.range(1.2, 2.2);
        let col = r.pick(&[st.light, st.body, st.body, st.shade]);
        let sz = if r.chance(0.45) { 2.0 } else { 1.0 };
        ps.spawn(P::GRIT, u * 0.25 * rad, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
    }
    for _ in 0..js::round(earth * 12.0) as i64 {
        let x = r.range(-0.3, 0.3) * rad;
        let yy = -r.range(2.0, rad * 0.6);
        let vx = r.range(-15.0, 15.0);
        let vy = -r.range(60.0, 190.0) * earth * 0.6;
        let life = r.range(1.6, 2.6);
        let sz = r.range(5.0, 9.0) * size.sqrt() + rad / 7.0;
        let dl = r.range(0.0, 0.15);
        ps.spawn(P::SMOKE, x, yy, vx, vy, life, st.dust, sz, dl, PF::BIG);
    }
    Box::new(SmallExplosion { f, s: size, rad, st, r, ps, blazes, rocks, lights, flashes, rings, y, t: 0.0 })
}

impl Sim for SmallExplosion {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let mut i = self.flashes.len();
        while i > 0 {
            i -= 1;
            self.flashes[i].life -= dt;
            if self.flashes[i].life <= 0.0 {
                self.flashes.remove(i);
            }
        }
        let mut i = self.rings.len();
        while i > 0 {
            i -= 1;
            self.rings[i].life -= dt;
            if self.rings[i].life <= 0.0 {
                self.rings.remove(i);
            }
        }
        self.rocks.update(dt);
        // rocks that hit hard kick up dust
        let r = &self.r;
        for b in self.rocks.list.iter_mut() {
            if b.b.rest && !b.dusted {
                b.dusted = true;
                for _ in 0..3 {
                    let x = b.b.x + r.range(-1.5, 1.5);
                    let vx = r.sign() * r.range(10.0, 55.0) * 0.6;
                    let vy = -r.range(2.0, 22.0);
                    let life = r.range(0.3, 0.65);
                    let sz = r.range(1.3, 2.8);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, self.st.dust, sz, 0.0, 0);
                }
            }
        }
        self.blazes.update(dt, &mut self.ps);
        let blazes = &mut self.blazes;
        self.ps.update_with(dt, |x, y| {
            let life = r.range(0.9, 1.5);
            let power = r.range(0.55, 0.85);
            blazes.add(x, y - 0.25, life, power);
        });
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, st, rad, s) = (&self.f, self.t, &self.st, self.rad, self.s);
        scorch(p, f, t, 22.0 * s, 1.2 + rad / 14.0, 1.0 - smooth(D - 1.2, D - 0.2, t));
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
        self.blazes.draw_back(p);
        p.on(Layer::Back);
        let k = t / 0.5;
        if k < 1.0 {
            band(p, 0.0, 0.5, 80.0 * s * ease::out_cubic(k), 0.16, js::max(1.0, (2.0 + rad / 9.0) * (1.0 - k)), 1.15 - k, &[st.body, st.light, f[3], f[6]], |g| js::sin(g) < 0.0, false);
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, st, rad, s, y) = (&self.f, self.t, &self.st, self.rad, self.s, self.y);
        let k = t / 0.5;
        if k < 1.0 {
            band(p, 0.0, 0.5, 80.0 * s * ease::out_cubic(k), 0.16, js::max(1.0, (2.0 + rad / 9.0) * (1.0 - k)), 1.15 - k, &[st.body, st.light, f[3], f[6]], |g| js::sin(g) >= 0.0, false);
        }
        for b in &self.rocks.list {
            rock(p, &b.b, st);
        }
        self.ps.draw(p, Some(Pass::Front));
        for fl in &self.flashes {
            let k2 = fl.life / fl.max;
            let r = fl.r * (0.8 + 0.2 * k2);
            p.circle(0.0, y, r + 1.2, f[2], 1.0);
            p.circle(0.0, y, r, if k2 > 0.45 { f[6] } else { f[5] }, 1.0);
            p.circle(0.0, y, r * 0.6, if k2 > 0.45 { WHITE } else { f[6] }, 1.0);
        }
        for rg in &self.rings {
            let k2 = rg.life / rg.max;
            let e = 1.0 - js::pow(k2, 3.0);
            p.ring(0.0, y, rg.r0 + (rg.r1 - rg.r0) * e, js::max(1.0, rg.thick * k2 + 0.4), rg.c, js::min(1.0, k2 * 1.6));
        }
        self.lights.draw(p);
    }
}
