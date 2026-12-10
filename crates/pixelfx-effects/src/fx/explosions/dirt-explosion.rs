// The earth recipe (grit thrown in a fan, rocks that bounce and kick up dust, a dust column and dust rolling out along
// the floor) is adapted from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crater, cull, dome, draw_dirt, fade_edges, pool, rock, Rock, Rocks, Stone};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 3.6;
const SIZE: [f64; 2] = [260.0, 240.0];
const ORIGIN: [f64; 2] = [130.0, 206.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Dirt explosion",
        desc: "A buried charge goes off: a flash under the floor, a V of dirt clods and grit thrown high, a brown dust plume that billows and settles, and a crater left behind.",
        tags: &["explosion", "dirt", "earth", "dust", "debris", "ground", "one-shot"],
        size: SIZE,
        origin: ORIGIN,
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1c1610", "#33281c", "#4f3f2c", "#6e5a40", "#927a58", "#b89f78", "#dcc8a2"],
            "fire": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "sparks": 14,
            "grit": 300,
            "clods": 30,
            "plume": 22,
            "lobes": 14,
            "skirt": 16,
            "soil": 8,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "sparks", label: "Charge sparks", group: "Blast", help: "Sparks out of the hole as the charge goes off.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown in a V.", kind: ControlKind::Count { min: 0, max: 600 } },
            Control { key: "clods", label: "Dirt clods", group: "Debris", help: "Clods thrown high that bounce and break up.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "plume", label: "Plume puffs", group: "Dust", help: "Dust punched straight up.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "lobes", label: "Side plumes", group: "Dust", help: "Dust lobes riding the V.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "skirt", label: "Floor dust", group: "Dust", help: "Dust rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "soil", label: "Dark soil", group: "Dust", help: "Heavier dark soil thrown up with it.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "palette", label: "Dirt palette", group: "Colour", help: "Soil colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "fire", label: "Flash palette", group: "Colour", help: "Colours of the flash under the floor.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

struct Dirt {
    e: Vec<u32>,
    f: Vec<u32>,
    r: Rng,
    clod: Stone,
    dust: u32,
    ps: Particles,
    lights: Lights,
    clods: Rocks,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let e = fit(&o.ramp("palette"), 7);
    let f = fit(&o.ramp("fire"), 8);
    let r = Rng::new(o.num("seed"));
    let clod = Stone { light: e[5], body: e[3], shade: e[2], dust: 0 };
    let dust = mix(e[4], rgb(150.0, 140.0, 150.0), 0.2);
    let soil = mix(e[3], rgb(90.0, 80.0, 90.0), 0.2);
    let dark = mix(e[2], rgb(60.0, 52.0, 60.0), 0.3);
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let mut lights = Lights::new();
    let mut clods = Rocks::new(Box::new(|_| 0.0));

    lights.add(0.0, -10.0, 56.0, f[4], 0.7, 0.22);
    lights.add(0.0, -4.0, 26.0, WHITE, 0.6, 0.06);
    // the charge: a few sparks out of the hole
    let n = |k: &str| o.num(k) as i64;
    for _ in 0..n("sparks") {
        let a = -PI / 2.0 + r.range(-0.7, 0.7);
        let sp = r.range(160.0, 320.0);
        let life = r.range(0.15, 0.35);
        ps.spawn(P::SPARK, 0.0, -2.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
    }
    // the fountain: grit in a V, clods thrown high, a few pebbles
    for _ in 0..n("grit") {
        let side = r.sign();
        let a = -PI / 2.0 + side * r.range(0.05, 0.62);
        let sp = r.range(150.0, 470.0) * (1.0 - 0.3 * (a + PI / 2.0).abs());
        let x = r.range(-4.0, 4.0);
        let life = r.range(1.2, 2.2);
        let col = r.pick(&[e[1], e[2], e[2], e[3], e[3], e[4], e[5]]);
        let sz = if r.chance(0.45) { 2.0 } else { 1.0 };
        let dl = r.range(0.0, 0.06);
        ps.spawn(P::GRIT, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, dl, 0);
    }
    for i in 0..n("clods") {
        let side = r.sign();
        let a = -PI / 2.0 + side * r.range(0.1, 0.6);
        let sp = r.range(200.0, 430.0);
        let x = r.range(-5.0, 5.0);
        let life = r.range(2.2, 3.0);
        let an = r.range(0.0, TAU);
        let va = r.range(-12.0, 12.0);
        let s = if i < 12 { r.range(2.6, 3.8) } else { r.range(1.4, 2.4) };
        clods.add(Rock::new(Bit { kind: B::CHUNK, x, y: -2.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: 1.0, drag: 0.35, bounce: 0.25, life, a: an, va, s, ..Bit::default() }, 0.0));
    }
    // the dust: a plume punched straight up, two lobes riding the V, and a skirt rolling out along the floor
    for _ in 0..n("plume") {
        let x = r.range(-7.0, 7.0);
        let y = -r.range(2.0, 12.0);
        let vx = r.range(-25.0, 25.0);
        let vy = -r.range(70.0, 180.0);
        let life = r.range(1.8, 2.6);
        let col = if r.chance(0.6) { soil } else { dust };
        let sz = r.range(9.0, 14.0);
        let dl = r.range(0.0, 0.14);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, col, sz, dl, PF::BIG);
    }
    for _ in 0..n("lobes") {
        let side = r.sign();
        let a = -PI / 2.0 + side * r.range(0.35, 0.6);
        let sp = r.range(110.0, 210.0);
        let x = side * r.range(2.0, 8.0);
        let y = -r.range(2.0, 8.0);
        let life = r.range(1.6, 2.4);
        let col = if r.chance(0.5) { soil } else { dust };
        let sz = r.range(8.0, 12.0);
        let dl = r.range(0.02, 0.1);
        ps.spawn(P::SMOKE, x, y, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, dl, PF::BIG);
    }
    for _ in 0..n("skirt") {
        let s = r.sign();
        let x = s * r.range(4.0, 16.0);
        let y = -r.range(1.0, 5.0);
        let vx = s * r.range(70.0, 200.0);
        let vy = -r.range(2.0, 12.0);
        let life = r.range(1.4, 2.2);
        let sz = r.range(6.0, 9.0);
        let dl = r.range(0.02, 0.1);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, dust, sz, dl, PF::BIG);
    }
    // dark soil thrown up with it, heavier and lower
    for _ in 0..n("soil") {
        let x = r.range(-8.0, 8.0);
        let y = -r.range(2.0, 8.0);
        let vx = r.range(-40.0, 40.0);
        let vy = -r.range(40.0, 110.0);
        let life = r.range(1.2, 1.8);
        let sz = r.range(6.0, 9.0);
        let dl = r.range(0.0, 0.05);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, dark, sz, dl, 0);
    }
    Box::new(Dirt { e, f, r, clod, dust, ps, lights, clods, t: 0.0 })
}

impl Sim for Dirt {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (r, e, dust) = (&self.r, &self.e, self.dust);
        for b in self.clods.list.iter_mut() {
            b.pvy = b.b.vy;
        }
        self.clods.update(dt);
        // clods thud down: a puff of dust and a spray of crumbs where they land, the big ones break up
        let mut i = self.clods.list.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.clods.list[i];
            if b.b.x < X0 + 4.0 || b.b.x > X1 - 4.0 {
                self.clods.list.remove(i);
                continue;
            }
            let landed = (b.pvy > 0.0 && b.b.vy <= 0.0) || (b.b.rest && !b.thud);
            if !landed || b.pvy < 80.0 {
                if b.b.rest {
                    b.thud = true;
                }
                continue;
            }
            b.thud = b.b.rest;
            let mut j = 0.0;
            while j < 2.0 + js::round(b.b.s) {
                let x = b.b.x + r.range(-2.0, 2.0);
                let vx = r.sign() * r.range(15.0, 55.0);
                let vy = -r.range(4.0, 22.0);
                let life = r.range(0.35, 0.7);
                let sz = r.range(1.6, 1.2 + b.b.s);
                self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust, sz, 0.0, 0);
                j += 1.0;
            }
            let mut j = 0.0;
            while j < js::round(b.b.s * 3.0) {
                let vx = r.range(-70.0, 70.0);
                let vy = -r.range(40.0, 140.0);
                let life = r.range(0.8, 1.4);
                let col = r.pick(&[e[2], e[3], e[4]]);
                self.ps.spawn(P::GRIT, b.b.x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
                j += 1.0;
            }
            if b.b.s > 2.2 && b.pvy > 200.0 {
                b.b.s *= 0.6;
            }
        }
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 24.0, Y1);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (e, t) = (&self.e, self.t);
        crater(p, e, 0.0, 28.0, ease::out_cubic(js::min(1.0, t / 0.12)), 1.0 - smooth(D - 0.7, D - 0.1, t));
        let k = t / 0.45;
        if k < 1.0 {
            p.on(Layer::Back);
            band(p, 0.0, 0.5, 90.0 * ease::out_cubic(k), 0.16, js::max(1.0, 3.0 * (1.0 - k)), 1.1 - k, &[e[2], e[4], e[5], e[6]], |g| js::sin(g) < 0.0, false);
        }
        draw_dirt(p, &mut self.ps, Pass::Back);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (e, f, t) = (&self.e, &self.f, self.t);
        let k = t / 0.45;
        if k < 1.0 {
            band(p, 0.0, 0.5, 90.0 * ease::out_cubic(k), 0.16, js::max(1.0, 3.0 * (1.0 - k)), 1.1 - k, &[e[2], e[4], e[5], e[6]], |g| js::sin(g) >= 0.0, false);
        }
        // the flash out of the ground: a squat dome of white-hot air for a frame or two
        if t < 0.09 {
            dome(p, f, 0.0, 15.0 * (1.0 - t * 3.0), 1.0 - t / 0.09);
        }
        for b in &self.clods.list {
            rock(p, &b.b, b.heat, &self.clod, f);
        }
        draw_dirt(p, &mut self.ps, Pass::Front);
        pool(p, 0.0, 1.0, 60.0, 10.0, f[3], 0.5 * js::max(0.0, 1.0 - t / 0.3));
        self.lights.draw(p);
    }
}
