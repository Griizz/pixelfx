// The pop (a white flash, a ring snapping out, star sparks with short trails) follows Sprite Fusion's
// open-source pickup (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::glint;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Collect burst",
        desc: "The moment of pickup: a white flash and a cross of light, a thin ring snapping out ahead of a softer one, twinkles thrown wide on curving paths that brake, hang and wink out.",
        tags: &["pickup", "collect", "burst", "sparkle", "reward", "one-shot"],
        size: [112.0, 108.0],
        origin: [56.0, 94.0],
        duration: 1.35,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1a0516", "#3d0a33", "#701560", "#b0228f", "#f53cd1", "#ff86e6", "#ffd2f6", "#ffffff"],
            "stars": 14,
            "speed": 1,
            "hang": 1,
            "trail": 4,
            "motes": 7,
            "flash": 26,
            "ring": 23,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "stars", label: "Twinkles", group: "Twinkles", help: "Twinkles thrown out by the burst.", kind: ControlKind::Count { min: 1, max: 28 } },
            Control { key: "speed", label: "Throw speed", group: "Twinkles", help: "How fast the twinkles are thrown.", kind: ControlKind::Num { min: 0.5, max: 1.1, step: 0.05 } },
            Control { key: "hang", label: "Hang time", group: "Twinkles", help: "How long the twinkles last.", kind: ControlKind::Num { min: 0.5, max: 1.15, step: 0.05 } },
            Control { key: "trail", label: "Trail length", group: "Twinkles", help: "Dots in each twinkle's short trail.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "motes", label: "Motes", group: "Twinkles", help: "Motes drifting up after the burst.", kind: ControlKind::Count { min: 1, max: 14 } },
            Control { key: "flash", label: "Flash size", group: "Flash", help: "How far the cross of light reaches, in pixels.", kind: ControlKind::Num { min: 10.0, max: 30.0, step: 1.0 } },
            Control { key: "ring", label: "Ring size", group: "Flash", help: "How far the thin ring snaps out, in pixels.", kind: ControlKind::Num { min: 10.0, max: 26.0, step: 1.0 } },
            Control { key: "palette", label: "Burst colours", group: "Colour", help: "Pink ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CY: f64 = -30.0;

struct Star {
    x: f64,
    y: f64,
    a: f64,
    sp: f64,
    turn: f64,
    life: f64,
    age: f64,
    size: f64,
    tr: Vec<[f64; 2]>,
    c: u32,
    ph: f64,
}

struct Mote {
    x: f64,
    y: f64,
    vy: f64,
    life: f64,
    d: f64,
    w: f64,
}

struct CollectBurst {
    c: Vec<u32>,
    lights: Lights,
    stars: Vec<Star>,
    motes: Vec<Mote>,
    t: f64,
    trail: usize,
    flash: f64,
    ring: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let mut lights = Lights::new();
    lights.add(0.0, CY, 36.0, c[5], 0.85, 0.32);
    lights.add(0.0, CY, 14.0, WHITE, 0.75, 0.08);
    // twinkles thrown out on curving paths: each one's heading turns as it flies, and drag brakes it
    let n = o.num("stars") as usize;
    let (speed, hang) = (o.num("speed"), o.num("hang"));
    let stars = (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64) * TAU + r.range(-0.2, 0.2);
            let sp = r.range(145.0, 225.0) * (if i % 3 == 0 { 1.12 } else { 0.85 }) * speed;
            let turn = (if i % 2 != 0 { 1.0 } else { -1.0 }) * r.range(2.5, 5.0);
            let life = r.range(0.75, 1.15) * hang;
            let size = if i % 3 == 0 { 2.6 } else { r.range(1.2, 2.0) };
            let col = if i % 4 == 0 {
                WHITE
            } else if i % 2 != 0 {
                c[6]
            } else {
                c[5]
            };
            let ph = r.range(0.0, TAU);
            Star { x: 0.0, y: CY, a, sp, turn, life, age: 0.0, size, tr: Vec::new(), c: col, ph }
        })
        .collect();
    let motes = (0..o.num("motes") as usize)
        .map(|_| {
            let x = r.range(-8.0, 8.0);
            let y = CY + r.range(-4.0, 6.0);
            let vy = -r.range(12.0, 30.0);
            let life = r.range(0.5, 0.9);
            let d = r.range(0.05, 0.25);
            let w = r.range(0.0, TAU);
            Mote { x, y, vy, life, d, w }
        })
        .collect();
    Box::new(CollectBurst { c, lights, stars, motes, t: 0.0, trail: o.num("trail") as usize, flash: o.num("flash"), ring: o.num("ring") })
}

impl Sim for CollectBurst {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        for s in &mut self.stars {
            if s.age > s.life {
                continue;
            }
            s.age += dt;
            s.tr.insert(0, [s.x, s.y]);
            if s.tr.len() > self.trail {
                s.tr.pop();
            }
            s.a += s.turn * dt * js::max(0.0, 1.0 - s.age * 1.5);
            s.sp -= s.sp * 4.3 * dt;
            s.x += js::cos(s.a) * s.sp * dt;
            s.y += js::sin(s.a) * s.sp * dt + 6.0 * s.age * dt;
            // the floor turns them back up
            if s.y > -2.0 {
                s.y = -2.0;
                s.a = -s.a.abs();
                s.sp *= 0.5;
            }
        }
        self.lights.update(dt);
    }

    fn draw(&mut self, p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // the flash: a white disc and a cross of light, gone in a few frames
        if t < 0.07 {
            p.circle(0.0, CY, 5.5 * (1.0 - t / 0.07) + 1.0, WHITE, 1.0);
        }
        if t < 0.16 {
            let k = 1.0 - t / 0.16;
            let l = self.flash * ease::out_cubic(js::min(1.0, t / 0.03 + 0.4)) * k;
            for [dx, dy, ll] in [[1.0, 0.0, 1.0], [-1.0, 0.0, 1.0], [0.0, 1.0, 0.6], [0.0, -1.0, 0.6]] {
                p.line(
                    0.0,
                    CY,
                    dx * l * ll,
                    CY + dy * l * ll,
                    |u: f64| if u < 0.3 { WHITE } else if u < 0.65 { c[6] } else { c[5] },
                    |u: f64| (if u < 0.5 { 1.0 } else { (1.0 - u) * 2.0 }) * (0.5 + k),
                );
            }
            p.glow(0.0, CY, 20.0 * k + 4.0, c[5], 0.6 * k);
        }
        // a thin ring snapping out fast, a softer ring following
        let u1 = t / 0.32;
        if u1 < 1.0 {
            let r = 3.0 + self.ring * ease::out_expo(u1);
            p.ring(0.0, CY, r, 1.0, if u1 < 0.3 { WHITE } else { c[6] }, 1.3 - u1 * 1.2);
            p.glow_ring(0.0, CY, r, 4.0, c[5], 0.4 * (1.0 - u1));
        }
        let u2 = (t - 0.04) / 0.5;
        if u2 > 0.0 && u2 < 1.0 {
            let r = 2.0 + 16.0 * ease::out_cubic(u2);
            p.ring(0.0, CY, r, js::max(1.0, 2.6 * (1.0 - u2)), c[5], 1.0 - u2);
        }
        // the twinkles, with short trails, flickering as they hang and wink out
        p.on(Layer::Front);
        for s in &self.stars {
            if s.age > s.life {
                continue;
            }
            let k = 1.0 - s.age / s.life;
            let tw = 0.65 + 0.35 * js::sin(s.age * 26.0 + s.ph);
            for (i, &[x, y]) in s.tr.iter().enumerate() {
                if i > 0 {
                    p.dot(x, y, if i < 2 { c[5] } else { c[4] }, (1.0 - i as f64 / self.trail as f64) * k * 1.4);
                }
            }
            if k < 0.3 && js::sin(s.age * 40.0 + s.ph) < 0.0 {
                continue;
            }
            glint(p, s.x, s.y, js::round(s.size * tw * js::min(1.0, k * 2.5)), s.c, 0.45 * k, scale(s.c, 0.8));
        }
        // motes drifting up after
        p.on(Layer::Base);
        for m in &self.motes {
            let a = t - m.d;
            if a < 0.0 || a > m.life {
                continue;
            }
            let k = 1.0 - a / m.life;
            let x = m.x + js::sin(a * 6.0 + m.w) * 1.5;
            let y = m.y + m.vy * a;
            p.dot(x, y, if k > 0.5 { c[6] } else { c[5] }, k * 1.5);
            p.glow(x + 0.5, y + 0.5, 3.0, c[5], 0.3 * k);
        }
        self.lights.draw(p);
    }
}
