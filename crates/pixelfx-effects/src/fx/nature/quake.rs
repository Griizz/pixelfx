// The ground's part (grit thrown up that bounces and settles, stones that tumble and kick up dust where they land,
// dust rolling out along the floor and climbing) is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_rock, stone_shape};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.1;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Quake",
        desc: "The ground jolts three times: a rift tears out along the floor glowing deep inside, slabs of floor heave up and drop back askew, pebbles hop and dust bursts out of the split.",
        tags: &["nature", "earth", "quake", "rift", "aoe", "ground", "one-shot"],
        size: [288.0, 104.0],
        origin: [144.0, 88.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0e0c14", "#1a1724", "#211d2d", "#2b2639", "#3a3450", "#4a4263", "#6a6088", "#8e86a8"],
            "glow": ["#4a1a0c", "#a8401a", "#ff8a2a", "#ffd27a", "#fff4d0"],
            "reach": 118,
            "rift_width": 1,
            "shake": 1,
            "slab_spacing": 1,
            "grit": 70,
            "stones": 8,
            "dust": 14,
            "sparks": 10,
            "seed": 12
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("rift_width", Step::Num(0.05)), ("shake", Step::Num(0.1)), ("slab_spacing", Step::Num(0.05))],
        controls: &[
            Control { key: "reach", label: "Reach", group: "Rift", help: "How far the rift tears out along the floor, each way.", kind: ControlKind::Num { min: 40.0, max: 130.0, step: 1.0 } },
            Control { key: "rift_width", label: "Rift width", group: "Rift", help: "How wide the split gapes open.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control { key: "glow", label: "Rift glow colours", group: "Rift", help: "Ramp of the glow deep in the rift.", kind: ControlKind::Palette },
            Control { key: "shake", label: "Shake", group: "Jolts", help: "How hard the ground jolts sideways.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "slab_spacing", label: "Slab spacing", group: "Slabs", help: "How far apart the slabs of floor that heave up are.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control { key: "stones", label: "Stones", group: "Debris", help: "Stones thrown up that tumble and bounce.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Grit thrown up on each jolt.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "dust", label: "Dust", group: "Debris", help: "Dust bursting out of the split.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Sparks", group: "Debris", help: "Sparks struck off the rift.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Stone colours", group: "Colour", help: "Ramp of the stone, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const JOLTS: [f64; 3] = [0.06, 0.5, 0.92];
const CLOSE: f64 = 2.2;

struct Slab {
    x: f64,
    y: f64,
    vy: f64,
    a: f64,
    va: f64,
    rest: bool,
    s: f64,
    side: f64,
}

struct Quake {
    s: Vec<u32>,
    g: Vec<u32>,
    r: Rng,
    reach: f64,
    dust: u32,
    dust2: u32,
    ps: Particles,
    bits: Bits,
    // JS puts `pts` and `dusted` on each bit; kept alongside, dropped with them
    extra: Vec<(Vec<[f64; 2]>, bool)>,
    lights: Lights,
    rift: Vec<[f64; 2]>,
    slabs: Vec<Slab>,
    slab_pts: Vec<[f64; 2]>,
    t: f64,
    j: usize,
    rift_w: f64,
    shake_amp: f64,
    grit: f64,
    stones: f64,
    dust_n: f64,
    sparks: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let s = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("glow"), 5);
    let r = Rng::new(o.num("seed"));
    let reach = o.num("reach");
    let dust = mix(s[6], hex("#8c8494"), 0.4);
    let dust2 = mix(s[5], hex("#6c6474"), 0.35);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![g[4], g[3], g[2], g[1]]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // the rift: a jagged line out both ways, its depth into the floor at each step
    let mut rift = Vec::new();
    let mut x = -reach;
    while x <= reach {
        rift.push([x, r.int(0.0, 2.0)]);
        x += r.range(2.5, 5.0);
    }
    let mut slabs = Vec::new();
    let mut x = -reach + 8.0;
    while x < reach - 6.0 {
        let sx = x + r.range(-2.0, 2.0);
        let ss = r.range(4.5, 6.0);
        let side = r.sign();
        slabs.push(Slab { x: sx, y: 0.0, vy: 0.0, a: 0.0, va: 0.0, rest: true, s: ss, side });
        x += r.range(12.0, 17.0) * o.num("slab_spacing");
    }
    let slab_pts = vec![[-1.0, -0.38], [1.0, -0.42], [1.02, 0.4], [-0.98, 0.38]];
    Box::new(Quake { s, g, r, reach, dust, dust2, ps, bits, extra: Vec::new(), lights: Lights::new(), rift, slabs, slab_pts, t: 0.0, j: 0, rift_w: o.num("rift_width"), shake_amp: o.num("shake"), grit: o.num("grit"), stones: o.num("stones"), dust_n: o.num("dust"), sparks: o.num("sparks") })
}

impl Quake {
    fn open(&self) -> f64 {
        let t = self.t;
        ease::out_cubic(clamp01((t - JOLTS[0]) / 0.45)) * self.reach * (0.55 + 0.45 * smooth(JOLTS[1], JOLTS[1] + 0.3, t))
    }
    fn gap(&self, x: f64) -> f64 {
        let t = self.t;
        (1.0 - smooth(CLOSE, CLOSE + 0.5, t)) * (1.0 + 2.6 * (1.0 - x.abs() / self.reach)) * (0.6 + 0.4 * smooth(JOLTS[1], JOLTS[2] + 0.2, t)) * self.rift_w
    }
    fn heat(&self) -> f64 {
        let t = self.t;
        smooth(0.0, 0.3, t) * (1.0 - smooth(1.4, CLOSE + 0.3, t)) * (0.8 + 0.2 * js::sin(t * 17.0))
    }
    fn shake(&self) -> f64 {
        let t = self.t;
        JOLTS.iter().enumerate().fold(0.0, |s, (i, &tj)| if t > tj { s + js::exp(-(t - tj) * 9.0) * js::sin((t - tj) * 80.0) * (1.6 - i as f64 * 0.3) } else { s }) * self.shake_amp
    }
}

impl Sim for Quake {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let s = self.s.clone();
        let g = self.g.clone();
        let r = self.r.clone();
        let (dust, dust2, reach) = (self.dust, self.dust2, self.reach);
        let f = js::min(1.0, dt * 120.0);
        while self.j < JOLTS.len() && t >= JOLTS[self.j] {
            let k = 1.0 - self.j as f64 * 0.2;
            let l = self.open() + 10.0;
            self.j += 1;
            self.lights.add(0.0, -2.0, 60.0, g[2], 0.5 * k, 0.5);
            self.lights.add(0.0, -2.0, 26.0, WHITE, 0.4 * k, 0.07);
            // the floor heaves
            for sl in self.slabs.iter_mut() {
                let d = sl.x.abs() / reach;
                if sl.x.abs() > l || r.chance(0.25 + d * 0.3) {
                    continue;
                }
                sl.rest = false;
                sl.vy = -r.range(70.0, 170.0) * k * (1.0 - d * 0.5);
                sl.va = sl.side * r.range(3.0, 8.0);
            }
            let mut i = 0.0;
            while i < self.grit * k {
                let x = r.range(-l, l);
                let a = -PI / 2.0 + r.range(-0.6, 0.6);
                let sp = r.range(40.0, 200.0) * k;
                let life = r.range(0.6, 1.2);
                let col = r.pick(&[s[7], s[6], s[5], s[4]]);
                let size = if r.chance(0.35) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
                i += 1.0;
            }
            let mut i = 0.0;
            while i < self.stones * k {
                let x = r.range(-l, l) * 0.8;
                let a = -PI / 2.0 + r.range(-0.9, 0.9);
                let sp = r.range(100.0, 230.0) * k;
                let b = Bit {
                    kind: B::CHUNK,
                    x,
                    y: -2.0,
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp,
                    g: 1.0,
                    drag: 0.5,
                    bounce: 0.3,
                    life: js::min(r.range(1.1, 1.6), DUR - 0.1 - t),
                    a: r.range(0.0, TAU),
                    va: r.range(-14.0, 14.0),
                    s: r.range(1.6, 3.2),
                    ..Bit::default()
                };
                let pts = stone_shape(&r, None);
                self.bits.add(b);
                self.extra.push((pts, false));
                i += 1.0;
            }
            let mut i = 0.0;
            while i < self.dust_n * k {
                let x = r.range(-l, l) * 0.9;
                let y = -r.range(1.0, 4.0);
                let vx = r.range(-40.0, 40.0);
                let vy = -r.range(15.0, 55.0) * k;
                let life = r.range(1.0, 1.7);
                let col = if r.chance(0.5) { dust } else { dust2 };
                let size = r.range(4.0, 7.0) * k;
                let delay = r.range(0.0, 0.15);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, PF::BIG);
                i += 1.0;
            }
            let mut i = 0.0;
            while i < self.sparks * k {
                let x = r.range(-l, l) * 0.7;
                let a = -PI / 2.0 + r.range(-1.0, 1.0);
                let sp = r.range(120.0, 300.0);
                let life = r.range(0.12, 0.3);
                self.ps.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
                i += 1.0;
            }
        }
        // between jolts the split keeps breathing grit and wisps of dust, embers float up out of it
        if t > JOLTS[0] && t < CLOSE && r.chance(0.3 * f) {
            let x = r.range(-1.0, 1.0) * self.open();
            let vx = r.range(-20.0, 20.0);
            let vy = -r.range(20.0, 70.0);
            let life = r.range(0.5, 0.8);
            let col = r.pick(&[s[6], s[5]]);
            self.ps.spawn(P::GRIT, x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
            if r.chance(0.3) {
                let vx = r.range(-10.0, 10.0);
                let vy = -r.range(20.0, 45.0);
                let life = js::min(r.range(0.6, 1.2), DUR - 0.1 - t);
                self.ps.spawn(P::EMBER, x, -1.0, vx, vy, life, g[3], 1.0, 0.0, 0);
            }
            if r.chance(0.25) {
                let vx = r.range(-15.0, 15.0);
                let vy = -r.range(4.0, 14.0);
                let life = r.range(0.5, 0.8);
                let size = r.range(2.0, 3.5);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, dust2, size, 0.0, 0);
            }
        }
        for sl in self.slabs.iter_mut() {
            if sl.rest {
                continue;
            }
            sl.vy += 950.0 * dt;
            sl.y += sl.vy * dt;
            sl.a += sl.va * dt;
            if sl.y >= 0.0 && sl.vy > 0.0 {
                sl.y = 0.0;
                sl.a = clamp(sl.a, -0.45, 0.45);
                if sl.vy > 160.0 {
                    sl.vy *= -0.25;
                    sl.va *= -0.4;
                } else {
                    sl.rest = true;
                    for _ in 0..3 {
                        let x = sl.x + r.range(-5.0, 5.0);
                        let vx = r.sign() * r.range(10.0, 40.0);
                        let vy = -r.range(2.0, 12.0);
                        let life = r.range(0.4, 0.7);
                        let size = r.range(1.5, 3.0);
                        self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust2, size, 0.0, 0);
                    }
                }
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
                let vx = r.sign() * r.range(8.0, 30.0);
                let vy = -r.range(2.0, 10.0);
                let life = js::min(r.range(0.3, 0.6), DUR - 0.1 - t);
                let size = r.range(1.3, 2.4);
                self.ps.spawn(P::DUST, b.x, -0.5, vx, vy, life, dust2, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, g, t) = (&self.s, &self.g, self.t);
        // the rift: lit along its upper lip, dark inside with a deep glow, opening out from the middle
        let l = self.open();
        let hk = self.heat();
        let jx = self.shake();
        let fade = 1.0 - smooth(CLOSE + 0.3, CLOSE + 0.7, t);
        if t > JOLTS[0] {
            for i in 1..self.rift.len() {
                let [x0, d0] = self.rift[i - 1];
                let [x1, d1] = self.rift[i];
                if x0.abs() > l {
                    continue;
                }
                let mut x = x0.ceil();
                while x < x1 {
                    let u = (x - x0) / (x1 - x0);
                    let d = js::round(d0 + (d1 - d0) * u);
                    let w = self.gap(x);
                    let xx = x + jx;
                    if w < 0.4 {
                        p.dot(xx, d, s[1], fade);
                        x += 1.0;
                        continue;
                    }
                    p.dot(xx, d - 1.0, s[6], fade);
                    let deep = rand!((x / 3.0).floor(), 41) + (w - 1.5) * 0.35;
                    let hot = hk * clamp(deep - 0.35, 0.0, 1.0) * 1.6;
                    let mut y = 0.0;
                    while y < w {
                        let col = if y > w / 2.0 - 1.0 && hot > 0.25 {
                            if hot > 0.9 && rand!(x, (t * 12.0).floor()) < 0.6 {
                                g[3]
                            } else {
                                g[2]
                            }
                        } else if y > w / 2.0 - 1.0 && hot > 0.08 {
                            g[1]
                        } else {
                            s[0]
                        };
                        p.dot(xx, d + y, col, fade);
                        y += 1.0;
                    }
                    p.dot(xx, d + w.ceil(), s[2], fade);
                    x += 1.0;
                }
                if i % 3 == 0 && hk > 0.0 {
                    p.glow(x1 + jx, d1 + 1.0, 9.0, g[2], 0.35 * hk * (1.0 - x1.abs() / (self.reach * 1.2)));
                }
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, t) = (&self.s, self.t);
        // slabs of floor heaved up out of it, tilted, sinking back as it closes
        let jx = self.shake();
        let sink = smooth(CLOSE, CLOSE + 0.6, t);
        for sl in &self.slabs {
            if !(sl.rest && sl.a == 0.0 && sl.y == 0.0) && sink < 1.0 {
                draw_rock(p, sl.x + jx, sl.y - 1.5 + sink * 4.0, sl.s, sl.a, &self.slab_pts, s, 1.0 - sink, false);
            }
        }
        for (i, b) in self.bits.list.iter().enumerate() {
            draw_rock(p, b.x, b.y, b.s, b.a, &self.extra[i].0, s, js::min(1.0, b.life / 0.4), false);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
