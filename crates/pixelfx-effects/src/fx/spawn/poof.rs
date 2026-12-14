// The soft, top-lit smoke puffs (a body, a denser core, a lit cap) follow Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{back_dip, back_peak};
use pixelfx::core::bounds::{drift, dust, glow_reach, halo_reach, ray_reach, reach, sweep, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Poof",
        desc: "A cartoon death poof: a white pop, a ring of soft round smoke balls bursting out between speed lines, little stars spinning off, and the cloud lifting and thinning away.",
        tags: &["spawn", "death", "despawn", "smoke", "poof", "cartoon", "one-shot"],
        canvas: reach!(extent),
        duration: 1.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#2a2440", "#5e5878", "#9a94b4", "#cdc8e0", "#f2f0fa", "#ffffff"],
            "stars": ["#ffd84a", "#fff3a6", "#ffffff"],
            "puffs": 9,
            "puff_size": 1,
            "puff_speed": 1,
            "lingering": 5,
            "streaks": 12,
            "star_count": 7,
            "sparkles": 10,
            "dust": 6,
            "smoke_glow": 1,
            "streaks_glow": 1,
            "stars_glow": 1,
            "seed": 21
        }"##,
        controls: &[
            Control { key: "puffs", label: "Smoke puffs", group: "Smoke", help: "Round smoke balls bursting out in a ring.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control { key: "lingering", label: "Slow puffs", group: "Smoke", help: "Big puffs that stay and lift away.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "puff_size", label: "Puff size", group: "Smoke", help: "Scales every smoke ball.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "puff_speed", label: "Burst speed", group: "Smoke", help: "How fast the puffs fly out.", kind: ControlKind::Num { min: 0.4, max: 1.5, step: 0.05 } },
            Control::glow("smoke_glow", "Smoke"),
            Control { key: "streaks", label: "Speed lines", group: "Streaks", help: "Lines shooting out of the pop.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("streaks_glow", "Streaks"),
            Control { key: "star_count", label: "Big stars", group: "Stars", help: "Stars spinning up and away.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "sparkles", label: "Sparkles", group: "Stars", help: "Tiny stars scattered around.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("stars_glow", "Stars"),
            Control { key: "dust", label: "Ground dust", group: "Dust", help: "Specks kicked up along the floor.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Smoke colours", group: "Colour", help: "Smoke ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "stars", label: "Star colours", group: "Colour", help: "Colours of the stars and sparkles.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CY: f64 = -17.0;

// what reaches: the three groups of balls (start radius, speed, size, life, delay, flattening and lift of the vertical;
// the lingering ones start at `LINGER_R0` of the size), how they slow and rise and how their radius swells; the
// speed lines (length, width) and the pop's flash, flare and ring; the stars, sparkles and dust thrown (start, speed,
// life, size, lift); the lights, the glow behind, and what a ball leaves when it pops
const RING_AT: f64 = 3.0;
const RING_V: [f64; 2] = [95.0, 140.0];
const RING_R: [f64; 2] = [5.0, 7.0];
const RING_LIFE: [f64; 2] = [0.7, 1.05];
const RING_DELAY: [f64; 2] = [0.0, 0.03];
const RING_FLAT: f64 = 0.8;
const RING_LIFT: f64 = 12.0;
const LINGER_AT: f64 = 2.0;
const LINGER_V: [f64; 2] = [20.0, 60.0];
const LINGER_R: [f64; 2] = [6.5, 8.5];
const LINGER_R0: f64 = 4.0;
const LINGER_LIFE: [f64; 2] = [0.85, 1.2];
const LINGER_DELAY: [f64; 2] = [0.02, 0.06];
const LINGER_LIFT: f64 = 16.0;
const FAST_N: usize = 7;
const FAST_AT: f64 = 4.0;
const FAST_V: [f64; 2] = [170.0, 240.0];
const FAST_R: [f64; 2] = [2.2, 3.6];
const FAST_LIFE: [f64; 2] = [0.32, 0.5];
const FAST_DELAY: [f64; 2] = [0.01, 0.04];
const FAST_FLAT: f64 = 0.75;
const FAST_LIFT: f64 = 10.0;
const BALL_DRAG: f64 = 7.0;
const BALL_RISE: f64 = 30.0;
const BALL_BACK: f64 = 2.0;
const BALL_IN: f64 = 1.4;
const BALL_BREATHE: f64 = 0.06;
const BALL_FLOOR: f64 = 0.7;
const RING_R0: f64 = 0.5;
const FAST_R0: f64 = 0.6;
// the three discs of a ball: (x, y, radius) as shares of its radius
const BALL_BODY: [(f64, f64, f64); 2] = [(0.16, 0.2, 1.0), (-0.06, -0.08, 0.86)];
const POP_MIN_R: f64 = 4.0;
const POP_STAR: (f64, f64, f64) = (-8.0, 0.22, 0.6);
const STREAK_R: [f64; 2] = [24.0, 34.0];
const STREAK_W: f64 = 1.0;
const FLOOR: f64 = -2.0;
const FLASH: [f64; 2] = [9.0, 3.0];
const FLASH_FLARE: f64 = 20.0;
const PULSE: [f64; 2] = [8.0, 18.0];
const STAR_AT: f64 = 6.0;
const STAR_V: [f64; 2] = [70.0, 125.0];
const STAR_A: [f64; 2] = [-PI, 0.3];
const STAR_LIFE: [f64; 2] = [0.55, 0.95];
const STAR_SIZE: [f64; 2] = [1.3, 2.4];
const STAR_LIFT: f64 = 30.0;
const SPARKLE_AT: f64 = 5.0;
const SPARKLE_V: [f64; 2] = [40.0, 110.0];
const SPARKLE_LIFE: [f64; 2] = [0.3, 0.6];
const SPARKLE_SIZE: f64 = 0.6;
const SPARKLE_LIFT: f64 = 20.0;
const DUST_X: [f64; 2] = [1.0, 6.0];
const DUST_V: [f64; 2] = [25.0, 70.0];
const DUST_UP: [f64; 2] = [2.0, 10.0];
const DUST_LIFE: [f64; 2] = [0.4, 0.7];
const DUST_SIZE: [f64; 2] = [1.6, 3.0];
// the pixels one block of the halo's cells can hold: the pop's flash, a speed line, a star's cross
const POP_PX: f64 = 450.0;
const LINE_PX: f64 = 6.0;
const STAR_PX: f64 = 9.0;
const BACK_GLOW: (f64, f64) = (26.0, 0.25);

struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r0: f64,
    r1: f64,
    life: f64,
    max: f64,
    delay: f64,
}
struct Line {
    a: f64,
    r1: f64,
    d: f64,
}

fn radius(b: &Ball) -> f64 {
    let age = b.max - b.life;
    let u = age / b.max;
    let grow = b.r0 + (b.r1 - b.r0) * ease::out_back_s(clamp01(age / 0.22), BALL_BACK);
    let breathe = 1.0 + BALL_BREATHE * js::sin(age * 14.0 + b.r1);
    grow * breathe * (if u < 0.62 { 1.0 } else { 1.0 - ease::in_back_s(clamp01((u - 0.62) / 0.38), BALL_IN) })
}

fn draw_ball(p: &mut Painter, c: &[u32], b: &Ball, layer: u8) {
    let age = b.max - b.life;
    let r = radius(b);
    let a = js::min(1.0, age * 20.0);
    let lit = age < 0.12;
    if r < 0.6 {
        return;
    }
    let hy = (b.y - CY + 6.0) / 14.0;
    let lo = hy > 0.4;
    let hi = hy < -0.3;
    if layer == 0 {
        p.disc(b.x + r * BALL_BODY[0].0, b.y + r * BALL_BODY[0].1, r, if lit { c[3] } else if lo { c[1] } else { c[2] }, 0.8 * a);
    } else if layer == 1 {
        p.disc(b.x + r * BALL_BODY[1].0, b.y + r * BALL_BODY[1].1, r * BALL_BODY[1].2, if lit { c[4] } else if lo { c[2] } else { c[3] }, 0.88 * a);
    } else if !lo || lit {
        p.disc(b.x - r * 0.28, b.y - r * 0.34, r * 0.42, if lit || hi { WHITE } else { c[4] }, 0.85 * a);
        if age < 0.25 {
            p.disc(b.x - r * 0.3, b.y - r * 0.38, r * 0.2, WHITE, 0.9 * a * (1.0 - age / 0.25));
        }
    }
}

struct Poof {
    c: Vec<u32>,
    ps: Particles,
    glow: [f64; 3],
    balls: Vec<Ball>,
    lines: Vec<Line>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 6);
    let s = fit(&o.ramp("stars"), 3);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, s[1], s[0], c[2]]), ..Default::default() });
    let glow = [o.num("smoke_glow"), o.num("streaks_glow"), o.num("stars_glow")];
    ps.glow[P::STAR as usize] = glow[2];
    let mut balls = Vec::new();
    let mut lines = Vec::new();
    let ring = o.num("puffs") as usize;
    let (size, spd) = (o.num("puff_size"), o.num("puff_speed"));
    for i in 0..ring {
        let a = (i as f64 / ring as f64) * TAU + r.range(-0.2, 0.2);
        let sp = r.range(RING_V[0], RING_V[1]) * spd;
        let rr = r.range(RING_R[0], RING_R[1]) * size;
        let life = r.range(RING_LIFE[0], RING_LIFE[1]);
        let delay = r.range(RING_DELAY[0], RING_DELAY[1]);
        balls.push(Ball { x: js::cos(a) * RING_AT, y: CY + js::sin(a) * RING_AT, vx: js::cos(a) * sp, vy: js::sin(a) * sp * RING_FLAT - RING_LIFT, r0: rr * RING_R0, r1: rr, life, max: 0.0, delay });
    }
    for _ in 0..o.num("lingering") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(LINGER_V[0], LINGER_V[1]) * spd;
        let r1 = r.range(LINGER_R[0], LINGER_R[1]) * size;
        let life = r.range(LINGER_LIFE[0], LINGER_LIFE[1]);
        let delay = r.range(LINGER_DELAY[0], LINGER_DELAY[1]);
        balls.push(Ball { x: js::cos(a) * LINGER_AT, y: CY + js::sin(a) * LINGER_AT, vx: js::cos(a) * sp, vy: js::sin(a) * sp - LINGER_LIFT, r0: LINGER_R0 * size, r1, life, max: 0.0, delay });
    }
    for _ in 0..FAST_N {
        let a = r.range(0.0, TAU);
        let sp = r.range(FAST_V[0], FAST_V[1]) * spd;
        let rr = r.range(FAST_R[0], FAST_R[1]) * size;
        let life = r.range(FAST_LIFE[0], FAST_LIFE[1]);
        let delay = r.range(FAST_DELAY[0], FAST_DELAY[1]);
        balls.push(Ball { x: js::cos(a) * FAST_AT, y: CY + js::sin(a) * FAST_AT, vx: js::cos(a) * sp, vy: js::sin(a) * sp * FAST_FLAT - FAST_LIFT, r0: rr * FAST_R0, r1: rr, life, max: 0.0, delay });
    }
    for b in &mut balls {
        b.max = b.life;
    }
    let nl = o.num("streaks") as usize;
    for i in 0..nl {
        let a = (i as f64 / nl as f64) * TAU + r.range(-0.12, 0.12) + 0.13;
        let sa = js::sin(a);
        let r1 = js::min(r.range(STREAK_R[0], STREAK_R[1]), if sa > 0.1 { (FLOOR - CY) / sa } else { 99.0 });
        let d = r.range(0.0, 0.04);
        lines.push(Line { a, r1, d });
    }
    for _ in 0..o.num("star_count") as usize {
        let a = r.range(STAR_A[0], STAR_A[1]);
        let sp = r.range(STAR_V[0], STAR_V[1]);
        ps.spawn(P::STAR, js::cos(a) * STAR_AT, CY + js::sin(a) * STAR_AT, js::cos(a) * sp, js::sin(a) * sp - STAR_LIFT, r.range(STAR_LIFE[0], STAR_LIFE[1]), r.pick(&[s[2], s[1], s[1], s[0]]), r.range(STAR_SIZE[0], STAR_SIZE[1]), r.range(0.02, 0.1), 0);
    }
    for _ in 0..o.num("sparkles") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(SPARKLE_V[0], SPARKLE_V[1]);
        ps.spawn(P::STAR, js::cos(a) * SPARKLE_AT, CY + js::sin(a) * SPARKLE_AT, js::cos(a) * sp, js::sin(a) * sp - SPARKLE_LIFT, r.range(SPARKLE_LIFE[0], SPARKLE_LIFE[1]), r.pick(&[WHITE, s[1]]), SPARKLE_SIZE, r.range(0.0, 0.08), 0);
    }
    for _ in 0..o.num("dust") as usize {
        let sg = r.sign();
        ps.spawn(P::DUST, sg * r.range(DUST_X[0], DUST_X[1]), -1.0, sg * r.range(DUST_V[0], DUST_V[1]), -r.range(DUST_UP[0], DUST_UP[1]), r.range(DUST_LIFE[0], DUST_LIFE[1]), c[2], r.range(DUST_SIZE[0], DUST_SIZE[1]), r.range(0.02, 0.08), 0);
    }
    Box::new(Poof { c, ps, glow, balls, lines, t: 0.0 })
}

// the glow behind; the balls (flights from a small disc round the pop, slowed and lifted, kept above
// the floor, each a body of discs at the radius it swells and shrinks to) and the stars they leave; the flash, flare
// and ring of the pop; the speed lines, cut at the floor; the stars, sparkles and dust thrown
fn extent(o: &Opts) -> Extent {
    let (size, spd) = (o.num("puff_size"), o.num("puff_speed"));
    let at = |r: f64| reach(0.0, CY, r);
    let mut stars = Extent::ZERO;
    let mut e = glow_reach(0.0, -1.0, BACK_GLOW.0, BACK_GLOW.1 * o.num("smoke_glow"));
    // the pop's flash, flare and ring light the scene
    let pop = at(FLASH[0] + FLASH[1]).union(at(FLASH_FLARE)).union(at(PULSE[0] + PULSE[1]));
    e = e.union(halo_reach(pop, POP_PX, o.num("smoke_glow")));
    // a ball's radius: its swell, breathing and the dip before it shrinks
    let swell = back_peak(BALL_BACK);
    let dip = 1.0 - back_dip(BALL_IN);
    let ball = |at: f64, v: f64, flat: f64, lift: f64, life: f64, r0: f64, r1: f64| {
        let rm = (r0 + (r1 - r0) * swell) * (1.0 + BALL_BREATHE) * dip;
        let v = v * spd;
        let f = Fly::at(0.0, CY, life).x(-at, at).y(-at, at).speed([-v, v], [-v * flat - lift, v * flat - lift]);
        let c = drift(&f, [0.0; 2], [-BALL_RISE; 2], BALL_DRAG, BALL_DRAG);
        let body = BALL_BODY.iter().fold(Extent::ZERO, |e, b| e.union(reach(b.0 * rm, b.1 * rm, b.2 * rm)));
        // y is held at or above `-BALL_FLOOR * r`
        let low = (BALL_BODY[0].1 + 1.0 - BALL_FLOOR) * rm + 0.5;
        let mut shape = c.plus(body);
        shape.b = js::min(shape.b, low);
        // a ball that is big enough pops into a star where it ends
        let pop = if r1 > POP_MIN_R { sweep(twinkle(&Fly::at(0.0, 0.0, POP_STAR.1).speed([0.0; 2], [POP_STAR.0; 2]), POP_STAR.2), [-c.l, c.r], [-c.t, c.b]) } else { Extent::ZERO };
        shape.union(pop)
    };
    e = e.union(ball(RING_AT, RING_V[1], RING_FLAT, RING_LIFT, RING_LIFE[1], RING_R[1] * size * RING_R0, RING_R[1] * size));
    if o.num("lingering") > 0.0 {
        e = e.union(ball(LINGER_AT, LINGER_V[1], 1.0, LINGER_LIFT, LINGER_LIFE[1], LINGER_R0 * size, LINGER_R[1] * size));
    }
    e = e.union(ball(FAST_AT, FAST_V[1], FAST_FLAT, FAST_LIFT, FAST_LIFE[1], FAST_R[1] * size * FAST_R0, FAST_R[1] * size));
    if o.num("streaks") > 0.0 {
        let line = ray_reach(0.0, CY, [0.0, TAU], STREAK_R[1], STREAK_W).intersect(Extent::new(1e9, 1e9, 1e9, FLOOR + STREAK_W + 0.5));
        e = e.union(halo_reach(line, LINE_PX * o.num("streaks"), o.num("streaks_glow"))).union(line);
    }
    if o.num("star_count") > 0.0 {
        let f = Fly::at(0.0, CY, STAR_LIFE[1]).x(-STAR_AT, STAR_AT).y(-STAR_AT, STAR_AT).polar(STAR_A, STAR_V).push([0.0; 2], [-STAR_LIFT; 2]);
        let part = twinkle(&f, STAR_SIZE[1]);
        stars = stars.union(part);
        e = e.union(part);
    }
    if o.num("sparkles") > 0.0 {
        let f = Fly::at(0.0, CY, SPARKLE_LIFE[1]).x(-SPARKLE_AT, SPARKLE_AT).y(-SPARKLE_AT, SPARKLE_AT).polar([0.0, TAU], SPARKLE_V).push([0.0; 2], [-SPARKLE_LIFT; 2]);
        let part = twinkle(&f, SPARKLE_SIZE);
        stars = stars.union(part);
        e = e.union(part);
    }
    if o.num("dust") > 0.0 {
        let f = Fly::over([-DUST_X[1], DUST_X[1]], [-1.0, -1.0], [-DUST_V[1], DUST_V[1]], [-DUST_UP[1], -DUST_UP[0]], DUST_LIFE[1]);
        e = e.union(dust(&f, DUST_SIZE[1]));
    }
    let n = o.num("star_count") + o.num("sparkles");
    e.union(halo_reach(stars, STAR_PX * n, o.num("stars_glow")))
}

impl Sim for Poof {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let mut i = self.balls.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.balls[i];
            if b.delay > 0.0 {
                b.delay -= dt;
                continue;
            }
            b.life -= dt;
            if b.life <= 0.0 {
                if b.r1 > POP_MIN_R {
                    let (x, y) = (b.x, b.y);
                    self.ps.spawn(P::STAR, x, y, 0.0, POP_STAR.0, POP_STAR.1, WHITE, POP_STAR.2, 0.0, 0);
                }
                self.balls.remove(i);
                continue;
            }
            b.vx -= b.vx * BALL_DRAG * dt;
            b.vy -= b.vy * BALL_DRAG * dt + BALL_RISE * dt;
            b.x += b.vx * dt;
            b.y = js::min(b.y + b.vy * dt, -radius(b) * BALL_FLOOR);
        }
        self.ps.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let s = 1.0 - smooth(0.1, 0.9, self.t);
        if s > 0.0 {
            p.glow(0.0, -1.0, BACK_GLOW.0, self.c[4], BACK_GLOW.1 * s * self.glow[0]);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        p.on(Layer::Front);
        for layer in 0..3 {
            for b in self.balls.iter().filter(|b| b.delay <= 0.0) {
                draw_ball(p, c, b, layer);
            }
        }
        p.on(Layer::Base);
        p.glowing(self.glow[0], |p| {
            if t < 0.07 {
                let k = t / 0.07;
                p.circle(0.0, CY, FLASH[0] + FLASH[1] * k, c[4], 1.0);
                p.circle(0.0, CY, 7.0 + 3.0 * k, WHITE, 1.0);
                flare(p, 0.0, CY, FLASH_FLARE * (1.0 - k * 0.5), 1.0 - k, c);
            }
            let rk = (t - 0.03) / 0.2;
            if rk > 0.0 && rk < 1.0 {
                p.ring(0.0, CY, PULSE[0] + PULSE[1] * ease::out_cubic(rk), js::max(1.0, 2.5 * (1.0 - rk)), if rk < 0.3 { WHITE } else { c[4] }, 1.1 - rk);
            }
        });
        p.glowing(self.glow[1], |p| for l in &self.lines {
            let u = (t - l.d) / 0.2;
            if u <= 0.0 || u >= 1.0 {
                continue;
            }
            let head = 8.0 + (l.r1 - 8.0) * ease::out_expo(clamp01(u / 0.6));
            let tail = 8.0 + (l.r1 - 8.0) * ease::in_cubic(u);
            let ca = js::cos(l.a);
            let sa = js::sin(l.a);
            p.line(ca * tail, CY + sa * tail, ca * head, CY + sa * head, |v: f64| if v > 0.6 { WHITE } else { c[4] }, 1.0);
        });
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
