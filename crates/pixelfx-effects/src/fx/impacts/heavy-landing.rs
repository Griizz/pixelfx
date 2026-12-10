// The rocks, grit and dust are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bits_update, draw_cracks, dust_ring, make_cracks, rock, rock_shape, stone, Crack, CrackOpts, DustRingOpts, RockExtra, Stone, SOOT};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Heavy landing",
        desc: "A character lands hard: the floor dents and cracks under their feet, two rings of dust roll out along the floor one after the other, and pebbles hop away.",
        tags: &["impact", "landing", "ground", "stomp", "dust", "rocks", "actor", "one-shot"],
        size: [176.0, 80.0],
        origin: [88.0, 60.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "palette": ["#1c1a24", "#2f2a3a", "#4a4258", "#6b6280", "#9088a4", "#bdb6cc", "#e6e1ee"], "stone": "#4a3f69", "reach": 1, "ring1": 20, "ring2": 18, "cloud": 12, "cracks": 6, "pebbles": 12, "grit": 24, "seed": 14 }"##,
        controls: &[
            Control { key: "reach", label: "Dust reach", group: "Dust rings", help: "How far the two dust rings roll out along the floor.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.05 } },
            Control { key: "ring1", label: "Fast ring puffs", group: "Dust rings", help: "Puffs riding the first, fast ring.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "ring2", label: "Slow ring puffs", group: "Dust rings", help: "Puffs riding the second, slower ring.", kind: ControlKind::Count { min: 0, max: 36 } },
            Control { key: "cloud", label: "Foot cloud", group: "Dust rings", help: "Low cloud at the feet that rises a little and hangs.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "cracks", label: "Floor cracks", group: "Debris", help: "Cracks spreading under the feet.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "pebbles", label: "Pebbles", group: "Debris", help: "Pebbles that hop away along the floor.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown up.", kind: ControlKind::Count { min: 0, max: 48 } },
            Control { key: "palette", label: "Dust palette", group: "Colour", help: "Colours of the flash and dust, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Colour of the pebbles and floor.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

const D: f64 = 1.6;

pub fn act() -> Act {
    let fall = pose! { turn: 0.8, y: -46, crouch: -1, lean: -1, fx: -9, fy: -42, bx: 10, by: -42, ffx: 6, ffy: -8, fbx: -3, fby: -3, toeB: true, ghost: 1 };
    let hero = pose! { y: 0, crouch: 8, lean: 5, fx: 13, fy: -8, bx: -6, by: -23, ffx: 11, fbx: -10 };
    Act {
        poses: Some(vec![
            key(-0.26, fall.clone()),
            key_how(-0.01, pose! { ..fall, y: -6 }, "in"),
            key_how(0.0, hero.clone(), "snap"),
            key(0.55, pose! { ..hero, crouch: 7 }),
            key(0.95, pose! { ..hero, crouch: 5, lean: 3, fx: 13, fy: -15, bx: -5, by: -20 }),
            key(1.3, READY.clone()),
            key(1.6, READY.clone()),
        ]),
        hits: vec![Hit { t: 0.005, stop: Some(0.13), shake: Some(0.32), amp: Some(3.0), ..Hit::DEFAULT }],
        ..Act::DEFAULT
    }
}

// the dent: the floor's edge pressed into a shallow dish, scuffed lips either side
fn dent(p: &mut Painter, st: &Stone, k: f64) {
    for xi in -10..=9 {
        let x = xi as f64;
        let q = (x + 0.5).abs() / 10.0;
        let dep = js::round(1.8 * (1.0 - q * q));
        if q < 0.82 {
            let mut y = 0.0;
            while y < dep {
                p.dot(x, y, SOOT, k);
                y += 1.0;
            }
            p.dot(x, dep, st.lip, k);
        } else {
            p.dot(x, -1.0, if q > 0.92 { st.light } else { st.lip }, k);
        }
    }
}

struct HeavyLanding {
    c: Vec<u32>,
    st: Stone,
    r: Rng,
    back: Particles,
    front: Particles,
    bits: Bits,
    extra: Vec<RockExtra>,
    cracks: Vec<Crack>,
    dust: u32,
    lit: u32,
    ph: f64,
    reach: f64,
    t: f64,
}

#[allow(clippy::too_many_arguments)]
fn ring(r: &Rng, back: &mut Particles, front: &mut Particles, lit: u32, dust: u32, n: usize, v0: f64, v1: f64, size: [f64; 2], delay: f64) {
    for i in 0..n {
        let g = (i as f64 / n as f64) * TAU + r.range(-0.1, 0.1);
        let v = r.range(v0, v1);
        let far = js::sin(g) < 0.0;
        let vy = js::sin(g) * v * 0.16 - r.range(2.0, 10.0);
        let life = r.range(0.45, 0.8);
        let col = if r.chance(0.45) { lit } else { dust };
        let sz = r.range(size[0], size[1]);
        let dl = delay + r.range(0.0, 0.03);
        (if far { &mut *back } else { &mut *front }).spawn(P::DUST, js::cos(g) * 4.0, js::sin(g) * 0.7 - 1.0, js::cos(g) * v, vy, life, col, sz, dl, 0);
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    // the rings' far halves go behind the character, the near halves and all the debris in front
    let mut back = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    let mut front = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    let mut bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let cracks = make_cracks(&r, o.num("cracks") as usize, CrackOpts { len: [8.0, 20.0], dive: 0.7, max_y: 12.0, forks: 0.4, x0: [2.0, 6.0] });
    let dust = mix(st.dust, c[5], 0.4);
    let lit = mix(dust, WHITE, 0.3);
    let ph = r.range(0.0, TAU);
    // puffs riding each ring out along the floor
    let reach = o.num("reach");
    ring(&r, &mut back, &mut front, lit, dust, o.num("ring1") as usize, 140.0 * reach, 190.0 * reach, [2.2, 3.4], 0.01);
    ring(&r, &mut back, &mut front, lit, dust, o.num("ring2") as usize, 70.0 * reach, 110.0 * reach, [3.4, 5.4], 0.12);
    // and a low cloud at the feet that rises a little and hangs
    for i in 0..o.num("cloud") as usize {
        let s = r.sign();
        let up = i < 6;
        let x = s * r.range(2.0, 10.0);
        let y = -r.range(1.0, 4.0);
        let vx = s * r.range(10.0, 35.0) * (if up { 0.6 } else { 1.0 });
        let vy = -(if up { r.range(25.0, 60.0) } else { r.range(4.0, 12.0) });
        let life = r.range(0.55, 0.9);
        let col = if r.chance(0.5) { lit } else { dust };
        let size = r.range(3.0, 5.0);
        let delay = r.range(0.02, 0.1);
        (if i % 2 == 1 { &mut front } else { &mut back }).spawn(P::DUST, x, y, vx, vy, life, col, size, delay, 0);
    }
    // pebbles that hop away along the floor, and grit
    let mut extra = Vec::new();
    for _ in 0..o.num("pebbles") as usize {
        let s = r.sign();
        let v = r.range(50.0, 130.0);
        let x = s * r.range(3.0, 8.0);
        let vy = -r.range(140.0, 230.0);
        let life = r.range(1.0, 1.45);
        let a = r.range(0.0, TAU);
        let va = s * r.range(8.0, 16.0);
        let bs = if r.chance(0.3) { 2.0 } else { 1.0 };
        let pts = rock_shape(&r, 6);
        bits.add(Bit { kind: B::CHUNK, x, y: -1.0, vx: s * v, vy, g: 1.0, drag: 0.5, bounce: 0.55, life, a, va, s: bs, ..Bit::default() });
        extra.push(RockExtra { pts, pvy: 0.0 });
    }
    for _ in 0..o.num("grit") as usize {
        let s = r.sign();
        let a = -PI / 2.0 + s * r.range(0.3, 1.2);
        let v = r.range(60.0, 170.0);
        let x = s * r.range(2.0, 7.0);
        let life = r.range(0.6, 1.1);
        let col = r.pick(&[st.light, st.body, st.lip]);
        let size = if r.chance(0.3) { 2.0 } else { 1.0 };
        front.spawn(P::GRIT, x, -1.0, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
    }
    Box::new(HeavyLanding { c, st, r, back, front, bits, extra, cracks, dust, lit, ph, reach, t: 0.0 })
}

impl HeavyLanding {
    // the two dust rings themselves: soft bands on the floor, the second slower, lumpier and later
    fn rings(&self, p: &mut Painter, far: bool) {
        let (st, t) = (&self.st, self.t);
        for [t0, dur, r1, w, k0, edge] in [[0.01, 0.45, 58.0, 4.5, 0.75, 1.0], [0.12, 0.85, 42.0, 6.0, 0.8, 0.0]] {
            let g = (t - t0) / dur;
            if g <= 0.0 || g >= 1.0 {
                continue;
            }
            let r = 6.0 + r1 * self.reach * ease::out_cubic(g);
            p.on(if far { Layer::Back } else { Layer::Front });
            dust_ring(
                p,
                0.0,
                0.0,
                r,
                w * (1.0 + g),
                k0 * js::pow(1.0 - g, 1.2) * js::min(1.0, g / 0.06),
                self.dust,
                DustRingOpts { sy: 0.2, ph: self.ph + t0 * 10.0, brk: g * 0.8, half: if far { -1.0 } else { 1.0 }, ..DustRingOpts::default() },
            );
            // the fast ring's leading edge: a crisp lit band on the floor
            if edge != 0.0 && g < 0.75 {
                p.on(if far { Layer::Back } else { Layer::Base });
                band(p, 0.0, 0.5, r + 2.0, 0.2, js::max(1.0, 2.5 * (1.0 - g)), 1.1 - g / 0.75, &[st.body, st.light, self.lit, WHITE], |a| (js::sin(a) < 0.0) == far, false);
            }
        }
    }
}

impl Sim for HeavyLanding {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        bits_update(&mut self.bits, &mut self.extra, dt);
        let r = &self.r;
        for (b, e) in self.bits.list.iter().zip(self.extra.iter_mut()) {
            if e.pvy > 80.0 && b.vy <= 0.0 {
                let vx = r.sign() * r.range(6.0, 20.0);
                let vy = -r.range(2.0, 10.0);
                let life = r.range(0.25, 0.45);
                let size = r.range(1.0, 1.8);
                self.front.spawn(P::DUST, b.x, -0.5, vx, vy, life, self.dust, size, 0.0, 0);
                e.pvy = 0.0;
            }
        }
        self.back.update(dt);
        self.front.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (st, t) = (&self.st, self.t);
        let fade = 1.0 - smooth(D - 0.5, D - 0.1, t);
        dent(p, st, fade);
        draw_cracks(p, &self.cracks, |cr| cr.len * ease::out_cubic(clamp01((t - cr.t0) / 0.08)), |_| 0.0, [WHITE, WHITE, WHITE, WHITE], SOOT, st.light, fade);
        self.rings(p, true);
        self.back.draw(p, None);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.rings(p, false);
        p.on(Layer::Base);
        self.front.draw(p, None);
        let (c, t) = (&self.c, self.t);
        for (b, e) in self.bits.list.iter().zip(self.extra.iter()) {
            rock(p, b, &e.pts, &self.st);
        }
        // the thud: a flat streak of light along the floor for a frame or two
        if t < 0.035 {
            p.ellipse(0.0, 0.0, 15.0, 2.5, |d: f64, _: f64| if d < 0.55 { WHITE } else { c[6] }, 1.0);
        } else if t < 0.07 {
            for xi in -22..=22 {
                let x = xi as f64;
                p.dot(x, 0.0, if x.abs() < 10.0 { WHITE } else { c[5] }, 1.0 - x.abs() / 24.0);
            }
        }
        if t < 0.12 {
            p.glow_line(-20.0, 0.0, 20.0, 0.0, 8.0, c[6], 0.45 * (1.0 - t / 0.12));
        }
    }
}
