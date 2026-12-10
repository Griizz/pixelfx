// The coin's spin (squashed toward its edge), glints and burst of light, and the soft smoke of the poof, follow
// Sprite Fusion's open-source pickup (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Coin drop",
        desc: "An enemy goes up in a soft poof and gold coins spin out of it, bounce with a glint on each hit, settle on the floor, twinkle, and wink out one by one.",
        tags: &["spawn", "death", "loot", "coins", "gold", "drop", "pickup", "ground", "one-shot"],
        size: [160.0, 88.0],
        origin: [80.0, 78.0],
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
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CY: f64 = -16.0;
const COIN: [&str; 8] = ["..oooo..", ".ohhlmo.", "ohlmmmdo", "ohmdhmdo", "olmdhmdo", "olmmmmdo", ".oddddo.", "..oooo.."];
const FLAT: [&str; 3] = [".lhhhl.", "olmmmdo", ".odddo."];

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
        let sp = r.range(60.0, 100.0);
        let life = r.range(0.55, 0.85);
        let rr = r.range(4.0, 6.0) * size;
        balls.push(Ball { x: js::cos(a) * 2.0, y: CY + js::sin(a) * 2.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp * 0.7 - 10.0, r: rr, life, max: life });
    }
    let (n, toss, spread, hold) = (o.num("coins"), o.num("toss"), o.num("spread"), o.num("hold"));
    let mut i = 0.0;
    while i < n {
        let u = if n > 1.0 { i / (n - 1.0) - 0.5 } else { 0.0 };
        let a = -PI / 2.0 + u * spread + r.range(-0.1, 0.1);
        let sp = r.range(230.0, 300.0) * toss;
        coins.push(Coin {
            x: r.range(-3.0, 3.0),
            y: CY,
            vx: js::cos(a) * sp * 0.4,
            vy: js::sin(a) * sp,
            ph: r.range(0.0, TAU),
            w: r.range(9.0, 15.0) * r.sign(),
            rest: false,
            hits: 0.0,
            out: hold + i * 0.07 + r.range(0.0, 0.1),
            glint: r.range(1.2, 1.9),
            born: r.range(0.04, 0.12),
            gone: false,
            rest_at: 0.0,
        });
        i += 1.0;
    }
    for _ in 0..o.num("sparks") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(50.0, 120.0);
        ps.spawn(P::STAR, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp - 20.0, r.range(0.3, 0.6), r.pick(&[WHITE, c[6], c[5]]), r.range(0.8, 1.8), 0.0, 0);
    }
    lights.add(0.0, CY, 44.0, c[4], 0.7, 0.4);
    lights.add(0.0, CY, 20.0, WHITE, 0.7, 0.1);
    Box::new(CoinDrop { c, sm, pal, r, ps, lights, coins, balls, bounce: o.num("bounce"), t: 0.0 })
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
            b.vx -= b.vx * 7.0 * dt;
            b.vy -= b.vy * 7.0 * dt + 26.0 * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        let (c, sm, r) = (&self.c, &self.sm, &self.r);
        for k in &mut self.coins {
            if !k.gone && t >= k.out {
                k.gone = true;
                for _ in 0..5 {
                    let a = r.range(-PI, 0.0);
                    let sp = r.range(25.0, 60.0);
                    self.ps.spawn(P::STAR, k.x, -3.0, js::cos(a) * sp, js::sin(a) * sp, r.range(0.3, 0.55), r.pick(&[WHITE, c[6], c[5]]), r.range(0.7, 1.4), 0.0, 0);
                }
                self.lights.add(k.x, -3.0, 14.0, c[5], 0.6, 0.2);
            }
            if t < k.born || t > k.out || k.rest {
                continue;
            }
            k.vy += 820.0 * dt;
            k.vx -= k.vx * 0.4 * dt;
            k.x += k.vx * dt;
            k.y += k.vy * dt;
            k.ph += k.w * dt;
            if k.y >= -1.5 && k.vy > 0.0 {
                k.y = -1.5;
                k.hits += 1.0;
                self.ps.spawn(P::STAR, k.x, -3.0, 0.0, -8.0, 0.25, WHITE, if k.hits == 1.0 { 2.2 } else { 1.4 }, 0.0, 0);
                for _ in 0..2 {
                    self.ps.spawn(P::DUST, k.x + r.range(-1.0, 1.0), -0.5, r.sign() * r.range(8.0, 24.0), -r.range(2.0, 8.0), r.range(0.25, 0.45), sm[1], r.range(1.0, 1.8), 0.0, 0);
                }
                self.lights.add(k.x, -3.0, 12.0, c[5], 0.5, 0.15);
                if k.vy > 110.0 {
                    k.vy *= -self.bounce;
                    k.vx *= 0.7;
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
                p.glow(k.x, -1.0, 7.0, self.c[4], 0.18);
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
                let r = b.r * (0.6 + 0.6 * ease::out_cubic(clamp01(age / 0.2))) * (if k < 0.35 { k / 0.35 } else { 1.0 });
                if r < 0.6 {
                    continue;
                }
                if layer == 0 {
                    p.disc(b.x + r * 0.15, b.y + r * 0.2, r, sm[1], 0.8);
                } else if layer == 1 {
                    p.disc(b.x - r * 0.06, b.y - r * 0.08, r * 0.86, if b.y > CY + 2.0 { sm[1] } else { sm[2] }, 0.85);
                } else if b.y < CY + 2.0 {
                    p.disc(b.x - r * 0.28, b.y - r * 0.34, r * 0.4, sm[3], 0.85);
                }
            }
        }
        p.on(Layer::Base);
        if t < 0.07 {
            let k = t / 0.07;
            p.circle(0.0, CY, 8.0 + 2.0 * k, c[6], 1.0);
            p.circle(0.0, CY, 6.0 + 2.0 * k, WHITE, 1.0);
            flare(p, 0.0, CY, 16.0 * (1.0 - k * 0.5), 1.0 - k, c);
        }
        for k in &self.coins {
            if t < k.born || t > k.out + 0.12 {
                continue;
            }
            if t > k.out {
                let q = (t - k.out) / 0.12;
                sparkle(p, k.x, -2.0, js::round(5.0 * (1.0 - q)), WHITE, c[5], 0.5);
                p.ring(k.x, -3.0, 2.0 + 5.0 * ease::out_cubic(q), 1.0, c[6], 1.1 - q);
                continue;
            }
            if k.rest {
                p.sprite(&FLAT, &self.pal, js::round(k.x) - 3.0, -3.0, &SpriteOpts::default());
                p.glow(k.x, -2.0, 6.0, c[5], 0.25);
                let g = ((t - k.rest_at + k.glint) % 0.95) / 0.95;
                if g < 0.2 {
                    sparkle(p, k.x - 1.0, -3.0, js::round(3.0 * js::sin((g / 0.2) * PI)), WHITE, c[5], 0.4);
                }
            } else {
                draw_coin(p, c, &self.pal, k.x, k.y, k.ph);
                p.glow(k.x, k.y, 8.0, c[4], 0.3);
                if js::cos(k.ph).abs() > 0.96 {
                    p.px(k.x - 1.0, k.y - 2.0, WHITE);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
