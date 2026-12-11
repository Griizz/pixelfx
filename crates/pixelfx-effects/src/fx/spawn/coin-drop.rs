// The coin's spin (squashed toward its edge), glints and burst of light, and the soft smoke of the poof, follow
// Sprite Fusion's open-source pickup (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::bounds::{drift, dust, glow_reach, reach, sweep, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Coin drop",
        desc: "An enemy goes up in a soft poof and gold coins spin out of it, bounce with a glint on each hit, settle on the floor, twinkle, and wink out one by one.",
        tags: &["spawn", "death", "loot", "coins", "gold", "drop", "pickup", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: 3.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#2a1606", "#5c3208", "#9a5a0c", "#d48c14", "#f5b82a", "#ffe066", "#fff6c4", "#ffffff"],
            "smoke": ["#3a3450", "#6c6688", "#a8a2c0", "#dcd8ea"],
            "coins": 7,
            "toss": 1,
            "spread": 1.6,
            "bounce": 0.45,
            "hold": 2.15,
            "puffs": 10,
            "puff_size": 1,
            "sparks": 8,
            "seed": 23
        }"##,
        controls: &[
            Control { key: "coins", label: "Coins", group: "Coins", help: "How many coins spin out.", kind: ControlKind::Count { min: 1, max: 10 } },
            Control { key: "toss", label: "Toss strength", group: "Coins", help: "How hard the coins are thrown up.", kind: ControlKind::Num { min: 0.5, max: 1.05, step: 0.05 } },
            Control { key: "spread", label: "Fan width", group: "Coins", help: "How wide the coins fan out sideways.", kind: ControlKind::Num { min: 0.2, max: 1.8, step: 0.1 } },
            Control { key: "bounce", label: "Bounciness", group: "Coins", help: "How much speed a coin keeps on each bounce.", kind: ControlKind::Num { min: 0.2, max: 0.7, step: 0.05 } },
            Control { key: "hold", label: "Rest time", group: "Timing", help: "Seconds before the first coin winks out.", kind: ControlKind::Num { min: 0.8, max: 2.15, step: 0.05 } },
            Control { key: "puffs", label: "Smoke puffs", group: "Smoke", help: "Puffs of the opening poof.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control { key: "puff_size", label: "Puff size", group: "Smoke", help: "Scales every puff.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "sparks", label: "Glint stars", group: "Sparks", help: "Stars thrown out by the opening pop.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Gold colours", group: "Colour", help: "Coin and glow ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "smoke", label: "Smoke colours", group: "Colour", help: "Smoke ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CY: f64 = -16.0;
const COIN: [&str; 8] = ["..oooo..", ".ohhlmo.", "ohlmmmdo", "ohmdhmdo", "olmdhmdo", "olmmmmdo", ".oddddo.", "..oooo.."];
const FLAT: [&str; 3] = [".lhhhl.", "olmmmdo", ".odddo."];

// what reaches: the poof's balls (start radius, speed, life, size, flattening and lift of the vertical, how they
// slow and rise, their swell and the discs of their body), the pop (flash, flare, lights, stars) and the coins: their
// launch (angle jitter, speed, sideways share, start x, birth, gap and jitter of when each winks out), the fall, the
// drag, the floor, the least speed that bounces, what the bounce keeps of the sideways speed; round a coin its glow
// (flying, resting, behind), the sprite's half size, the sparkles of its wink, glint and ring; the stars, dust and
// lights a bounce and a wink throw
const PUFF_AT: f64 = 2.0;
const PUFF_V: [f64; 2] = [60.0, 100.0];
const PUFF_LIFE: [f64; 2] = [0.55, 0.85];
const PUFF_R: [f64; 2] = [4.0, 6.0];
const PUFF_FLAT: f64 = 0.7;
const PUFF_LIFT: f64 = 10.0;
const PUFF_DRAG: f64 = 7.0;
const PUFF_RISE: f64 = 26.0;
const PUFF_SWELL: [f64; 2] = [0.6, 0.6];
// the discs of a puff: (x, y, radius) as shares of its radius
const PUFF_BODY: [(f64, f64, f64); 2] = [(0.15, 0.2, 1.0), (-0.06, -0.08, 0.86)];
const FLASH: [f64; 2] = [8.0, 2.0];
const FLASH_FLARE: f64 = 16.0;
const LIGHT: [(f64, f64); 2] = [(44.0, 0.7), (20.0, 0.7)];
const SPARK_V: [f64; 2] = [50.0, 120.0];
const SPARK_LIFE: [f64; 2] = [0.3, 0.6];
const SPARK_SIZE: [f64; 2] = [0.8, 1.8];
const SPARK_LIFT: f64 = 20.0;
const COIN_JITTER: f64 = 0.1;
const COIN_V: [f64; 2] = [230.0, 300.0];
const COIN_SIDE: f64 = 0.4;
const COIN_X: f64 = 3.0;
const COIN_BORN: [f64; 2] = [0.04, 0.12];
const COIN_GAP: f64 = 0.07;
const COIN_OUT: f64 = 0.1;
const COIN_G: f64 = 820.0;
const COIN_DRAG: f64 = 0.4;
const COIN_FLOOR: f64 = -1.5;
const COIN_REST_V: f64 = 110.0;
const COIN_KEEP: f64 = 0.7;
const COIN_GLOW: (f64, f64) = (8.0, 0.3);
const REST_GLOW: (f64, f64) = (6.0, 0.25);
const BACK_GLOW: (f64, f64) = (7.0, 0.18);
const COIN_HALF: [f64; 2] = [4.0, 4.0];
const WINK_ARM: f64 = 5.0;
const WINK_K: f64 = 0.5;
const WINK_RING: [f64; 2] = [2.0, 5.0];
const GLINT_ARM: f64 = 3.0;
const GLINT_K: f64 = 0.4;
const GONE_V: [f64; 2] = [25.0, 60.0];
const GONE_LIFE: [f64; 2] = [0.3, 0.55];
const GONE_SIZE: [f64; 2] = [0.7, 1.4];
const GONE_LIGHT: (f64, f64) = (14.0, 0.6);
const HIT_STAR: (f64, f64, f64) = (-8.0, 0.25, 2.2);
const HIT_DUST_X: f64 = 1.0;
const HIT_DUST_V: [f64; 2] = [8.0, 24.0];
const HIT_DUST_UP: [f64; 2] = [2.0, 8.0];
const HIT_DUST_LIFE: [f64; 2] = [0.25, 0.45];
const HIT_DUST_SIZE: [f64; 2] = [1.0, 1.8];
const HIT_LIGHT: (f64, f64) = (12.0, 0.5);

struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r: f64,
    life: f64,
    max: f64,
}
struct Coin {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    ph: f64,
    w: f64,
    rest: bool,
    hits: f64,
    out: f64,
    glint: f64,
    born: f64,
    gone: bool,
    rest_at: f64,
}

struct CoinDrop {
    c: Vec<u32>,
    sm: Vec<u32>,
    pal: Vec<(char, u32)>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    coins: Vec<Coin>,
    balls: Vec<Ball>,
    bounce: f64,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let sm = fit(&o.ramp("smoke"), 4);
    let r = Rng::new(o.num("seed"));
    let pal = vec![('o', c[1]), ('h', c[6]), ('l', c[5]), ('m', c[4]), ('d', c[3])];
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[3]]), ..Default::default() });
    let mut lights = Lights::new();
    let mut coins = Vec::new();
    let mut balls = Vec::new();
    let (puffs, size) = (o.num("puffs") as usize, o.num("puff_size"));
    for i in 0..puffs {
        let a = (i as f64 / puffs as f64) * TAU + r.range(-0.25, 0.25);
        let sp = r.range(PUFF_V[0], PUFF_V[1]);
        let life = r.range(PUFF_LIFE[0], PUFF_LIFE[1]);
        let rr = r.range(PUFF_R[0], PUFF_R[1]) * size;
        balls.push(Ball { x: js::cos(a) * PUFF_AT, y: CY + js::sin(a) * PUFF_AT, vx: js::cos(a) * sp, vy: js::sin(a) * sp * PUFF_FLAT - PUFF_LIFT, r: rr, life, max: life });
    }
    let (n, toss, spread, hold) = (o.num("coins"), o.num("toss"), o.num("spread"), o.num("hold"));
    let mut i = 0.0;
    while i < n {
        let u = if n > 1.0 { i / (n - 1.0) - 0.5 } else { 0.0 };
        let a = -PI / 2.0 + u * spread + r.range(-COIN_JITTER, COIN_JITTER);
        let sp = r.range(COIN_V[0], COIN_V[1]) * toss;
        coins.push(Coin {
            x: r.range(-COIN_X, COIN_X),
            y: CY,
            vx: js::cos(a) * sp * COIN_SIDE,
            vy: js::sin(a) * sp,
            ph: r.range(0.0, TAU),
            w: r.range(9.0, 15.0) * r.sign(),
            rest: false,
            hits: 0.0,
            out: hold + i * COIN_GAP + r.range(0.0, COIN_OUT),
            glint: r.range(1.2, 1.9),
            born: r.range(COIN_BORN[0], COIN_BORN[1]),
            gone: false,
            rest_at: 0.0,
        });
        i += 1.0;
    }
    for _ in 0..o.num("sparks") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(SPARK_V[0], SPARK_V[1]);
        ps.spawn(P::STAR, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp - SPARK_LIFT, r.range(SPARK_LIFE[0], SPARK_LIFE[1]), r.pick(&[WHITE, c[6], c[5]]), r.range(SPARK_SIZE[0], SPARK_SIZE[1]), 0.0, 0);
    }
    lights.add(0.0, CY, LIGHT[0].0, c[4], LIGHT[0].1, 0.4);
    lights.add(0.0, CY, LIGHT[1].0, WHITE, LIGHT[1].1, 0.1);
    Box::new(CoinDrop { c, sm, pal, r, ps, lights, coins, balls, bounce: o.num("bounce"), t: 0.0 })
}

// where a coin's centre goes: it leaves anywhere in the fan (the angle either side of straight up, the speed) from
// anywhere on `COIN_X`, steps the way `update` does until it comes to rest or winks out, the last that may
fn coin_span(o: &Opts) -> ([f64; 2], [f64; 2]) {
    let (n, toss, spread, hold) = (o.num("coins"), o.num("toss"), o.num("spread"), o.num("hold"));
    let fan = if n > 1.0 { 0.5 * spread + COIN_JITTER } else { COIN_JITTER };
    let out = hold + (n - 1.0) * COIN_GAP + COIN_OUT;
    let (mut x, mut y) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    const STEPS: usize = 48;
    for i in 0..=STEPS {
        let a = -PI / 2.0 - fan + 2.0 * fan * i as f64 / STEPS as f64;
        for sp in COIN_V {
            for x0 in [-COIN_X, COIN_X] {
                let (mut px, mut py, mut vx, mut vy) = (x0, CY, js::cos(a) * sp * toss * COIN_SIDE, js::sin(a) * sp * toss);
                let mut t = 0.0;
                while t < out {
                    t += SIM_STEP;
                    if t < COIN_BORN[0] {
                        continue;
                    }
                    vy += COIN_G * SIM_STEP;
                    vx -= vx * COIN_DRAG * SIM_STEP;
                    px += vx * SIM_STEP;
                    py += vy * SIM_STEP;
                    x = [x[0].min(px), x[1].max(px)];
                    y = [y[0].min(py), y[1].max(py)];
                    if py >= COIN_FLOOR && vy > 0.0 {
                        py = COIN_FLOOR;
                        if vy > COIN_REST_V {
                            vy *= -o.num("bounce");
                            vx *= COIN_KEEP;
                        } else {
                            break;
                        }
                    }
                }
            }
        }
    }
    (x, y)
}

// the lights, flash and flare; the poof's balls (flights from a small disc, slowed and lifted, each of the discs of
// its body at the radius it swells to); the coins' own reach and the stars, dust, sparkles and lights thrown where one
// bounces, rests or winks out; the pop's stars
fn extent(o: &Opts) -> Extent {
    let at = |r: f64| reach(0.0, CY, r);
    let mut e = glow_reach(0.0, CY, LIGHT[0].0, LIGHT[0].1).union(glow_reach(0.0, CY, LIGHT[1].0, LIGHT[1].1));
    e = e.union(at(FLASH[0] + FLASH[1])).union(at(FLASH_FLARE));
    let rm = PUFF_R[1] * o.num("puff_size") * (PUFF_SWELL[0] + PUFF_SWELL[1]);
    let f = Fly::at(0.0, CY, PUFF_LIFE[1]).x(-PUFF_AT, PUFF_AT).y(-PUFF_AT, PUFF_AT).speed([-PUFF_V[1], PUFF_V[1]], [-PUFF_V[1] * PUFF_FLAT - PUFF_LIFT, PUFF_V[1] * PUFF_FLAT - PUFF_LIFT]);
    let body = PUFF_BODY.iter().fold(Extent::ZERO, |e, b| e.union(reach(b.0 * rm, b.1 * rm, b.2 * rm)));
    e = e.union(drift(&f, [0.0; 2], [-PUFF_RISE; 2], PUFF_DRAG, PUFF_DRAG).plus(body));
    if o.num("sparks") > 0.0 {
        let f = Fly::at(0.0, CY, SPARK_LIFE[1]).polar([0.0, TAU], SPARK_V).push([0.0; 2], [-SPARK_LIFT; 2]);
        e = e.union(twinkle(&f, SPARK_SIZE[1]));
    }
    let (x, y) = coin_span(o);
    // what a coin is, wherever it is: its glow, its sprite
    let coin = glow_reach(0.0, 0.0, COIN_GLOW.0, COIN_GLOW.1).union(Extent::new(COIN_HALF[0] + 1.0, COIN_HALF[1] + 1.0, COIN_HALF[0] + 1.0, COIN_HALF[1] + 1.0));
    e = e.union(sweep(coin, x, y));
    // on the floor: the resting glow, the glint and the wink's sparkle and ring, the stars, dust and lights
    let rest = glow_reach(0.0, -2.0, REST_GLOW.0, REST_GLOW.1)
        .union(glow_reach(0.0, -1.0, BACK_GLOW.0, BACK_GLOW.1))
        .union(glow_reach(-1.0, -3.0, 4.0 + 2.0 * GLINT_ARM, GLINT_K))
        .union(glow_reach(0.0, -2.0, 4.0 + 2.0 * WINK_ARM, WINK_K))
        .union(reach(0.0, -3.0, WINK_RING[0] + WINK_RING[1]))
        .union(glow_reach(0.0, -3.0, GONE_LIGHT.0, GONE_LIGHT.1))
        .union(glow_reach(0.0, -3.0, HIT_LIGHT.0, HIT_LIGHT.1))
        .union(twinkle(&Fly::at(0.0, -3.0, GONE_LIFE[1]).polar([-PI, 0.0], GONE_V), GONE_SIZE[1]))
        .union(twinkle(&Fly::at(0.0, -3.0, HIT_STAR.1).speed([0.0; 2], [HIT_STAR.0; 2]), HIT_STAR.2))
        .union(dust(&Fly::over([-HIT_DUST_X, HIT_DUST_X], [-0.5, -0.5], [-HIT_DUST_V[1], HIT_DUST_V[1]], [-HIT_DUST_UP[1], -HIT_DUST_UP[0]], HIT_DUST_LIFE[1]), HIT_DUST_SIZE[1]));
    e.union(sweep(rest, x, [0.0, 0.0]))
}

fn draw_coin(p: &mut Painter, cc: &[u32], pal: &[(char, u32)], x: f64, y: f64, ph: f64) {
    let c = js::cos(ph);
    let sx = c.abs();
    if sx < 0.28 {
        let mut dy = -3.0;
        while dy <= 3.0 {
            p.px(x, y + dy, if dy.abs() == 3.0 { cc[1] } else if dy < 0.0 { cc[6] } else { cc[5] });
            dy += 1.0;
        }
        if sx > 0.12 {
            let mut dy = -2.0;
            while dy <= 2.0 {
                p.px(x + if c > 0.0 { 1.0 } else { -1.0 }, y + dy, cc[3]);
                dy += 1.0;
            }
        }
        return;
    }
    let half = 4.0 * sx;
    let mut px = (x - half).floor();
    while px < (x + half).ceil() {
        let mut col = ((px + 0.5 - x) / sx + 4.0).floor();
        if !(0.0..=7.0).contains(&col) {
            px += 1.0;
            continue;
        }
        if c < 0.0 {
            col = 7.0 - col;
        }
        for (row, line) in COIN.iter().enumerate() {
            let ch = line.as_bytes()[col as usize] as char;
            if ch != '.' {
                let pc = pal.iter().find(|(k, _)| *k == ch).map_or(0, |e| e.1);
                p.px(px, js::round(y - 4.0 + row as f64), pc);
            }
        }
        px += 1.0;
    }
}

impl Sim for CoinDrop {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let mut i = self.balls.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.balls[i];
            b.life -= dt;
            if b.life <= 0.0 {
                self.balls.remove(i);
                continue;
            }
            b.vx -= b.vx * PUFF_DRAG * dt;
            b.vy -= b.vy * PUFF_DRAG * dt + PUFF_RISE * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        let (c, sm, r) = (&self.c, &self.sm, &self.r);
        for k in &mut self.coins {
            if !k.gone && t >= k.out {
                k.gone = true;
                for _ in 0..5 {
                    let a = r.range(-PI, 0.0);
                    let sp = r.range(GONE_V[0], GONE_V[1]);
                    self.ps.spawn(P::STAR, k.x, -3.0, js::cos(a) * sp, js::sin(a) * sp, r.range(GONE_LIFE[0], GONE_LIFE[1]), r.pick(&[WHITE, c[6], c[5]]), r.range(GONE_SIZE[0], GONE_SIZE[1]), 0.0, 0);
                }
                self.lights.add(k.x, -3.0, GONE_LIGHT.0, c[5], GONE_LIGHT.1, 0.2);
            }
            if t < k.born || t > k.out || k.rest {
                continue;
            }
            k.vy += COIN_G * dt;
            k.vx -= k.vx * COIN_DRAG * dt;
            k.x += k.vx * dt;
            k.y += k.vy * dt;
            k.ph += k.w * dt;
            if k.y >= COIN_FLOOR && k.vy > 0.0 {
                k.y = COIN_FLOOR;
                k.hits += 1.0;
                self.ps.spawn(P::STAR, k.x, -3.0, 0.0, HIT_STAR.0, HIT_STAR.1, WHITE, if k.hits == 1.0 { HIT_STAR.2 } else { 1.4 }, 0.0, 0);
                for _ in 0..2 {
                    self.ps.spawn(P::DUST, k.x + r.range(-HIT_DUST_X, HIT_DUST_X), -0.5, r.sign() * r.range(HIT_DUST_V[0], HIT_DUST_V[1]), -r.range(HIT_DUST_UP[0], HIT_DUST_UP[1]), r.range(HIT_DUST_LIFE[0], HIT_DUST_LIFE[1]), sm[1], r.range(HIT_DUST_SIZE[0], HIT_DUST_SIZE[1]), 0.0, 0);
                }
                self.lights.add(k.x, -3.0, HIT_LIGHT.0, c[5], HIT_LIGHT.1, 0.15);
                if k.vy > COIN_REST_V {
                    k.vy *= -self.bounce;
                    k.vx *= COIN_KEEP;
                    k.w = k.w * 0.8 + r.range(-2.0, 2.0);
                } else {
                    k.rest = true;
                    k.vx = 0.0;
                    k.vy = 0.0;
                    k.rest_at = t;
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
        for k in &self.coins {
            if k.rest && self.t < k.out {
                p.glow(k.x, -1.0, BACK_GLOW.0, self.c[4], BACK_GLOW.1);
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c, sm) = (self.t, &self.c, &self.sm);
        p.on(Layer::Front);
        for layer in 0..3 {
            for b in &self.balls {
                let age = b.max - b.life;
                let k = b.life / b.max;
                let r = b.r * (PUFF_SWELL[0] + PUFF_SWELL[1] * ease::out_cubic(clamp01(age / 0.2))) * (if k < 0.35 { k / 0.35 } else { 1.0 });
                if r < 0.6 {
                    continue;
                }
                if layer == 0 {
                    p.disc(b.x + r * PUFF_BODY[0].0, b.y + r * PUFF_BODY[0].1, r, sm[1], 0.8);
                } else if layer == 1 {
                    p.disc(b.x + r * PUFF_BODY[1].0, b.y + r * PUFF_BODY[1].1, r * PUFF_BODY[1].2, if b.y > CY + 2.0 { sm[1] } else { sm[2] }, 0.85);
                } else if b.y < CY + 2.0 {
                    p.disc(b.x - r * 0.28, b.y - r * 0.34, r * 0.4, sm[3], 0.85);
                }
            }
        }
        p.on(Layer::Base);
        if t < 0.07 {
            let k = t / 0.07;
            p.circle(0.0, CY, FLASH[0] + FLASH[1] * k, c[6], 1.0);
            p.circle(0.0, CY, 6.0 + 2.0 * k, WHITE, 1.0);
            flare(p, 0.0, CY, FLASH_FLARE * (1.0 - k * 0.5), 1.0 - k, c);
        }
        for k in &self.coins {
            if t < k.born || t > k.out + 0.12 {
                continue;
            }
            if t > k.out {
                let q = (t - k.out) / 0.12;
                sparkle(p, k.x, -2.0, js::round(WINK_ARM * (1.0 - q)), WHITE, c[5], WINK_K);
                p.ring(k.x, -3.0, WINK_RING[0] + WINK_RING[1] * ease::out_cubic(q), 1.0, c[6], 1.1 - q);
                continue;
            }
            if k.rest {
                p.sprite(&FLAT, &self.pal, js::round(k.x) - 3.0, -3.0, &SpriteOpts::default());
                p.glow(k.x, -2.0, REST_GLOW.0, c[5], REST_GLOW.1);
                let g = ((t - k.rest_at + k.glint) % 0.95) / 0.95;
                if g < 0.2 {
                    sparkle(p, k.x - 1.0, -3.0, js::round(GLINT_ARM * js::sin((g / 0.2) * PI)), WHITE, c[5], GLINT_K);
                }
            } else {
                draw_coin(p, c, &self.pal, k.x, k.y, k.ph);
                p.glow(k.x, k.y, COIN_GLOW.0, c[4], COIN_GLOW.1);
                if js::cos(k.ph).abs() > 0.96 {
                    p.px(k.x - 1.0, k.y - 2.0, WHITE);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
