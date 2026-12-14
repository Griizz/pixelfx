// The rocks, grit and dust are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bits_update, chunk, crack_reach, draw_cracks, dust_ring, dust_ring_reach, make_cracks, rock, rock_shape, stone, Crack, CrackOpts, DustRingOpts, RockExtra, Stone, SOOT};
use pixelfx::core::bounds::{dust, ellipse_reach, grit, halo_reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Heavy landing",
        desc: "A character lands hard: the floor dents and cracks under their feet, two rings of dust roll out along the floor one after the other, and pebbles hop away.",
        tags: &["impact", "landing", "ground", "stomp", "dust", "rocks", "actor", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "palette": ["#1c1a24", "#2f2a3a", "#4a4258", "#6b6280", "#9088a4", "#bdb6cc", "#e6e1ee"], "stone": "#4a3f69", "reach": 1, "ring1": 20, "ring2": 18, "cloud": 12, "cracks": 6, "pebbles": 12, "grit": 24, "flash_glow": 1, "seed": 14 }"##,
        controls: &[
            Control { key: "reach", label: "Dust reach", group: "Dust rings", help: "How far the two dust rings roll out along the floor.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.05 } },
            Control { key: "ring1", label: "Fast ring puffs", group: "Dust rings", help: "Puffs riding the first, fast ring.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "ring2", label: "Slow ring puffs", group: "Dust rings", help: "Puffs riding the second, slower ring.", kind: ControlKind::Count { min: 0, max: 36 } },
            Control { key: "cloud", label: "Foot cloud", group: "Dust rings", help: "Low cloud at the feet that rises a little and hangs.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "cracks", label: "Floor cracks", group: "Debris", help: "Cracks spreading under the feet.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "pebbles", label: "Pebbles", group: "Debris", help: "Pebbles that hop away along the floor.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown up.", kind: ControlKind::Count { min: 0, max: 48 } },
            Control::glow("flash_glow", "Flash"),
            Control { key: "palette", label: "Dust palette", group: "Colour", help: "Colours of the flash and dust, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Colour of the pebbles and floor.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

const D: f64 = 1.6;
// the dent, `DENT_X` cells across and `DENT_DEEP` deep; the cracks; the flash on the floor, its streak (half length in
// cells), the light along it that outlasts it, and the pixels the flash can put inside one block of the halo's cells
const DENT_X: (i32, i32) = (-10, 9);
const DENT_DEEP: f64 = 1.8;
const CRACKS: CrackOpts = CrackOpts { len: [8.0, 20.0], dive: 0.7, max_y: 12.0, forks: 0.4, x0: [2.0, 6.0] };
const FLASH: (f64, f64) = (15.0, 2.5);
const STREAK: i32 = 22;
const STREAK_GLOW: (f64, f64) = (20.0, 8.0);
const FLASH_PX: f64 = 150.0;
// the dust rings: their radius starts at `RING_R0` and grows by `RING_REACH` (times the `reach` option), `RING_W` wide
// and flattened to `RING_SY`
const RING_R0: f64 = 6.0;
const RING_REACH: [f64; 2] = [58.0, 42.0];
const RING_W: [f64; 2] = [4.5, 6.0];
const RING_SY: f64 = 0.2;
// the puffs riding them start `PUFF_AT` round the feet and fly at `RING_V` (times `reach`), flattened by `PUFF_VY`
// and lifted by `PUFF_RISE`
const PUFF_AT: (f64, f64) = (4.0, 0.7);
const RING_V: [[f64; 2]; 2] = [[140.0, 190.0], [70.0, 110.0]];
const RING_SIZE: [[f64; 2]; 2] = [[2.2, 3.4], [3.4, 5.4]];
const PUFF_VY: f64 = 0.16;
const PUFF_RISE: [f64; 2] = [2.0, 10.0];
const PUFF_LIFE: [f64; 2] = [0.45, 0.8];
// the foot cloud: `CLOUD_X` out, `CLOUD_Y` up, at `CLOUD_VX` (`CLOUD_SLOW` of it for the first few) and up `CLOUD_VY`
const CLOUD_X: [f64; 2] = [2.0, 10.0];
const CLOUD_Y: [f64; 2] = [1.0, 4.0];
const CLOUD_VX: [f64; 2] = [10.0, 35.0];
const CLOUD_SLOW: f64 = 0.6;
const CLOUD_UP: [f64; 2] = [25.0, 60.0];
const CLOUD_LOW: [f64; 2] = [4.0, 12.0];
const CLOUD_LIFE: [f64; 2] = [0.55, 0.9];
const CLOUD_SIZE: [f64; 2] = [3.0, 5.0];
// pebbles hop off `PEBBLE_X` out at `PEBBLE_VX` and `PEBBLE_VY` up, and kick dust where they land
const PEBBLE_X: [f64; 2] = [3.0, 8.0];
const PEBBLE_VX: [f64; 2] = [50.0, 130.0];
const PEBBLE_VY: [f64; 2] = [140.0, 230.0];
const PEBBLE_LIFE: [f64; 2] = [1.0, 1.45];
const PEBBLE_S: f64 = 2.0;
const PEBBLE_G: f64 = 1.0;
const PEBBLE_DRAG: f64 = 0.5;
const PEBBLE_BOUNCE: f64 = 0.55;
const LAND_VX: [f64; 2] = [6.0, 20.0];
const LAND_VY: [f64; 2] = [2.0, 10.0];
const LAND_LIFE: [f64; 2] = [0.25, 0.45];
const LAND_SIZE: [f64; 2] = [1.0, 1.8];
// grit leaves `GRIT_X` out at `-PI / 2 ± GRIT_FAN` and `GRIT_V`
const GRIT_X: [f64; 2] = [2.0, 7.0];
const GRIT_FAN: [f64; 2] = [0.3, 1.2];
const GRIT_V: [f64; 2] = [60.0, 170.0];
const GRIT_LIFE: [f64; 2] = [0.6, 1.1];

// the dent, cracks and flash under the feet, the two dust rings and the puffs riding them, the foot cloud, pebbles and
// grit; how far the rings roll out (`reach`) moves the rings and their puffs
fn extent(o: &Opts) -> Extent {
    let reach_o = o.num("reach");
    let mut e = Extent::new(-DENT_X.0 as f64 + 0.5, DENT_DEEP + 0.5, DENT_X.1 as f64 + 0.5, js::round(DENT_DEEP) + 0.5);
    let flash = ellipse_reach(0.0, 0.0, FLASH.0, FLASH.1).union(Extent::new(STREAK as f64 + 0.5, 0.5, STREAK as f64 + 0.5, 0.5));
    e = e.union(crack_reach(CRACKS.len[1], CRACKS.x0[1], CRACKS.max_y)).union(flash).union(halo_reach(flash, FLASH_PX, o.num("flash_glow")));
    e = e.union(Extent::new(STREAK_GLOW.0 + STREAK_GLOW.1 + 0.5, STREAK_GLOW.1 + 0.5, STREAK_GLOW.0 + STREAK_GLOW.1 + 0.5, STREAK_GLOW.1 + 0.5));
    for i in 0..2 {
        e = e.union(dust_ring_reach(0.0, 0.0, RING_R0 + RING_REACH[i] * reach_o, RING_W[i] * 2.0, RING_SY));
        let v = RING_V[i][1] * reach_o;
        let puffs = Fly::at(0.0, -1.0, PUFF_LIFE[1]).x(-PUFF_AT.0, PUFF_AT.0).y(-PUFF_AT.1, PUFF_AT.1).speed([-v, v], [-v * PUFF_VY - PUFF_RISE[1], v * PUFF_VY - PUFF_RISE[0]]);
        e = e.union(dust(&puffs, RING_SIZE[i][1]));
    }
    let cloud = Fly::at(0.0, 0.0, CLOUD_LIFE[1]).x(-CLOUD_X[1], CLOUD_X[1]).y(-CLOUD_Y[1], -CLOUD_Y[0]).speed([-CLOUD_VX[1], CLOUD_VX[1]], [-CLOUD_UP[1], -CLOUD_LOW[0]]);
    let pebbles = Fly::at(0.0, -1.0, PEBBLE_LIFE[1]).x(-PEBBLE_X[1], PEBBLE_X[1]).speed([-PEBBLE_VX[1], PEBBLE_VX[1]], [-PEBBLE_VY[1], -PEBBLE_VY[0]]);
    let landed = chunk(&pebbles, PEBBLE_G, PEBBLE_DRAG, PEBBLE_BOUNCE, PEBBLE_S);
    let kicks = Fly::at(0.0, -0.5, LAND_LIFE[1]).x(-landed.l, landed.r).speed([-LAND_VX[1], LAND_VX[1]], [-LAND_VY[1], -LAND_VY[0]]);
    let flung = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(-GRIT_X[1], GRIT_X[1]).polar([-PI / 2.0 - GRIT_FAN[1], -PI / 2.0 + GRIT_FAN[1]], GRIT_V);
    e.union(dust(&cloud, CLOUD_SIZE[1])).union(landed).union(dust(&kicks, LAND_SIZE[1])).union(grit(&flung, 0.0, 2.0))
}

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
    for xi in DENT_X.0..=DENT_X.1 {
        let x = xi as f64;
        let q = (x + 0.5).abs() / 10.0;
        let dep = js::round(DENT_DEEP * (1.0 - q * q));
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
    fg: f64,
    t: f64,
}

#[allow(clippy::too_many_arguments)]
fn ring(r: &Rng, back: &mut Particles, front: &mut Particles, lit: u32, dust: u32, n: usize, v0: f64, v1: f64, size: [f64; 2], delay: f64) {
    for i in 0..n {
        let g = (i as f64 / n as f64) * TAU + r.range(-0.1, 0.1);
        let v = r.range(v0, v1);
        let far = js::sin(g) < 0.0;
        let vy = js::sin(g) * v * PUFF_VY - r.range(PUFF_RISE[0], PUFF_RISE[1]);
        let life = r.range(PUFF_LIFE[0], PUFF_LIFE[1]);
        let col = if r.chance(0.45) { lit } else { dust };
        let sz = r.range(size[0], size[1]);
        let dl = delay + r.range(0.0, 0.03);
        (if far { &mut *back } else { &mut *front }).spawn(P::DUST, js::cos(g) * PUFF_AT.0, js::sin(g) * PUFF_AT.1 - 1.0, js::cos(g) * v, vy, life, col, sz, dl, 0);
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
    let cracks = make_cracks(&r, o.num("cracks") as usize, CRACKS);
    let dust = mix(st.dust, c[5], 0.4);
    let lit = mix(dust, WHITE, 0.3);
    let ph = r.range(0.0, TAU);
    // puffs riding each ring out along the floor
    let reach = o.num("reach");
    ring(&r, &mut back, &mut front, lit, dust, o.num("ring1") as usize, RING_V[0][0] * reach, RING_V[0][1] * reach, RING_SIZE[0], 0.01);
    ring(&r, &mut back, &mut front, lit, dust, o.num("ring2") as usize, RING_V[1][0] * reach, RING_V[1][1] * reach, RING_SIZE[1], 0.12);
    // and a low cloud at the feet that rises a little and hangs
    for i in 0..o.num("cloud") as usize {
        let s = r.sign();
        let up = i < 6;
        let x = s * r.range(CLOUD_X[0], CLOUD_X[1]);
        let y = -r.range(CLOUD_Y[0], CLOUD_Y[1]);
        let vx = s * r.range(CLOUD_VX[0], CLOUD_VX[1]) * (if up { CLOUD_SLOW } else { 1.0 });
        let vy = -(if up { r.range(CLOUD_UP[0], CLOUD_UP[1]) } else { r.range(CLOUD_LOW[0], CLOUD_LOW[1]) });
        let life = r.range(CLOUD_LIFE[0], CLOUD_LIFE[1]);
        let col = if r.chance(0.5) { lit } else { dust };
        let size = r.range(CLOUD_SIZE[0], CLOUD_SIZE[1]);
        let delay = r.range(0.02, 0.1);
        (if i % 2 == 1 { &mut front } else { &mut back }).spawn(P::DUST, x, y, vx, vy, life, col, size, delay, 0);
    }
    // pebbles that hop away along the floor, and grit
    let mut extra = Vec::new();
    for _ in 0..o.num("pebbles") as usize {
        let s = r.sign();
        let v = r.range(PEBBLE_VX[0], PEBBLE_VX[1]);
        let x = s * r.range(PEBBLE_X[0], PEBBLE_X[1]);
        let vy = -r.range(PEBBLE_VY[0], PEBBLE_VY[1]);
        let life = r.range(PEBBLE_LIFE[0], PEBBLE_LIFE[1]);
        let a = r.range(0.0, TAU);
        let va = s * r.range(8.0, 16.0);
        let bs = if r.chance(0.3) { PEBBLE_S } else { 1.0 };
        let pts = rock_shape(&r, 6);
        bits.add(Bit { kind: B::CHUNK, x, y: -1.0, vx: s * v, vy, g: PEBBLE_G, drag: PEBBLE_DRAG, bounce: PEBBLE_BOUNCE, life, a, va, s: bs, ..Bit::default() });
        extra.push(RockExtra { pts, pvy: 0.0 });
    }
    for _ in 0..o.num("grit") as usize {
        let s = r.sign();
        let a = -PI / 2.0 + s * r.range(GRIT_FAN[0], GRIT_FAN[1]);
        let v = r.range(GRIT_V[0], GRIT_V[1]);
        let x = s * r.range(GRIT_X[0], GRIT_X[1]);
        let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
        let col = r.pick(&[st.light, st.body, st.lip]);
        let size = if r.chance(0.3) { 2.0 } else { 1.0 };
        front.spawn(P::GRIT, x, -1.0, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
    }
    Box::new(HeavyLanding { c, st, r, back, front, bits, extra, cracks, dust, lit, ph, reach, fg: o.num("flash_glow"), t: 0.0 })
}

impl HeavyLanding {
    // the two dust rings themselves: soft bands on the floor, the second slower, lumpier and later
    fn rings(&self, p: &mut Painter, far: bool) {
        let (st, t) = (&self.st, self.t);
        for [t0, dur, r1, w, k0, edge] in [[0.01, 0.45, RING_REACH[0], RING_W[0], 0.75, 1.0], [0.12, 0.85, RING_REACH[1], RING_W[1], 0.8, 0.0]] {
            let g = (t - t0) / dur;
            if g <= 0.0 || g >= 1.0 {
                continue;
            }
            let r = RING_R0 + r1 * self.reach * ease::out_cubic(g);
            p.on(if far { Layer::Back } else { Layer::Front });
            dust_ring(
                p,
                0.0,
                0.0,
                r,
                w * (1.0 + g),
                k0 * js::pow(1.0 - g, 1.2) * js::min(1.0, g / 0.06),
                self.dust,
                DustRingOpts { sy: RING_SY, ph: self.ph + t0 * 10.0, brk: g * 0.8, half: if far { -1.0 } else { 1.0 }, ..DustRingOpts::default() },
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
                let vx = r.sign() * r.range(LAND_VX[0], LAND_VX[1]);
                let vy = -r.range(LAND_VY[0], LAND_VY[1]);
                let life = r.range(LAND_LIFE[0], LAND_LIFE[1]);
                let size = r.range(LAND_SIZE[0], LAND_SIZE[1]);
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
        let fg = self.fg;
        if t < 0.035 {
            p.glowing(fg, |p| p.ellipse(0.0, 0.0, FLASH.0, FLASH.1, |d: f64, _: f64| if d < 0.55 { WHITE } else { c[6] }, 1.0));
        } else if t < 0.07 {
            p.glowing(fg, |p| {
                for xi in -STREAK..=STREAK {
                    let x = xi as f64;
                    p.dot(x, 0.0, if x.abs() < 10.0 { WHITE } else { c[5] }, 1.0 - x.abs() / 24.0);
                }
            });
        } else if t < 0.12 {
            p.glow_line(-STREAK_GLOW.0, 0.0, STREAK_GLOW.0, 0.0, STREAK_GLOW.1, c[6], 0.45 * (1.0 - t / 0.12) * fg);
        }
    }
}
