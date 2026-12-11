// The pop (a white flash, a ring snapping out, star sparks with short trails) follows Sprite Fusion's
// open-source pickup (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{glint, glint_reach};
use pixelfx::core::bounds::{glow_radius, reach, sweep};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Collect burst",
        desc: "The moment of pickup: a white flash and a cross of light, a thin ring snapping out ahead of a softer one, twinkles thrown wide on curving paths that brake, hang and wink out.",
        tags: &["pickup", "collect", "burst", "sparkle", "reward", "one-shot"],
        geometry,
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
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CY: f64 = -30.0;
// what reaches: the two lights (radius, strength, life), the flash's disc (radius, extra) and cross (the vertical
// arms' share of its size), glow (radius, extra, strength), the thin ring (start radius, glow width, strength) and the
// soft one (start, growth, width), the twinkles (heading spread, speed base and spread, the quick ones' and the slow
// ones' share of it, life base and spread, drag, the push down, the floor, the quick ones' size and the slow ones'
// range, glint strength) and the motes (out, start up and down, rise, life, sway, glow and its strength)
const LIGHT_BIG: [f64; 3] = [36.0, 0.85, 0.32];
const LIGHT_SMALL: [f64; 3] = [14.0, 0.75, 0.08];
const FLASH_DISC: [f64; 2] = [5.5, 1.0];
const CROSS_SHORT: f64 = 0.6;
const FLASH_GLOW: [f64; 3] = [20.0, 4.0, 0.6];
const RING: [f64; 3] = [3.0, 4.0, 0.4];
const RING_SOFT: [f64; 3] = [2.0, 16.0, 2.6];
const JITTER: f64 = 0.2;
const SPEED: [f64; 2] = [145.0, 225.0];
const QUICK: [f64; 2] = [1.12, 0.85];
const LIFE: [f64; 2] = [0.75, 1.15];
const DRAG: f64 = 4.3;
const DROP: f64 = 6.0;
const FLOOR: f64 = -2.0;
const SIZE: [f64; 3] = [2.6, 1.2, 2.0];
const STAR_K: f64 = 0.45;
const MOTE_X: f64 = 8.0;
const MOTE_Y: [f64; 2] = [-4.0, 6.0];
const MOTE_RISE: [f64; 2] = [12.0, 30.0];
const MOTE_LIFE: [f64; 2] = [0.5, 0.9];
const MOTE_SWAY: f64 = 1.5;
const MOTE_GLOW: [f64; 2] = [3.0, 0.3];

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
    lights.add(0.0, CY, LIGHT_BIG[0], c[5], LIGHT_BIG[1], LIGHT_BIG[2]);
    lights.add(0.0, CY, LIGHT_SMALL[0], WHITE, LIGHT_SMALL[1], LIGHT_SMALL[2]);
    // twinkles thrown out on curving paths: each one's heading turns as it flies, and drag brakes it
    let n = o.num("stars") as usize;
    let (speed, hang) = (o.num("speed"), o.num("hang"));
    let stars = (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64) * TAU + r.range(-JITTER, JITTER);
            let sp = r.range(SPEED[0], SPEED[1]) * (if i % 3 == 0 { QUICK[0] } else { QUICK[1] }) * speed;
            let turn = (if i % 2 != 0 { 1.0 } else { -1.0 }) * r.range(2.5, 5.0);
            let life = r.range(LIFE[0], LIFE[1]) * hang;
            let size = if i % 3 == 0 { SIZE[0] } else { r.range(SIZE[1], SIZE[2]) };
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
            let x = r.range(-MOTE_X, MOTE_X);
            let y = CY + r.range(MOTE_Y[0], MOTE_Y[1]);
            let vy = -r.range(MOTE_RISE[0], MOTE_RISE[1]);
            let life = r.range(MOTE_LIFE[0], MOTE_LIFE[1]);
            let d = r.range(0.05, 0.25);
            let w = r.range(0.0, TAU);
            Mote { x, y, vy, life, d, w }
        })
        .collect();
    Box::new(CollectBurst { c, lights, stars, motes, t: 0.0, trail: o.num("trail") as usize, flash: o.num("flash"), ring: o.num("ring") })
}

// round the burst at (0, `CY`) go the lights, the flash, its glow and cross, the rings, the twinkles (the farthest
// point a heading reaches is where drag has brought it by then, plus what the floor's push down adds, with the glint
// it has left at that time; none go below the floor) and the motes
fn geometry(o: &Opts) -> Geometry {
    let (speed, hang, flash, ring) = (o.num("speed"), o.num("hang"), o.num("flash"), o.num("ring"));
    let at = |r: f64| reach(0.0, CY, r);
    let mut e = at(glow_radius(LIGHT_BIG[0], LIGHT_BIG[1])).union(at(glow_radius(LIGHT_SMALL[0], LIGHT_SMALL[1])));
    e = e.union(at(FLASH_DISC[0] + FLASH_DISC[1])).union(at(glow_radius(FLASH_GLOW[0] + FLASH_GLOW[1], FLASH_GLOW[2])));
    e = e.union(reach(0.0, CY, 0.0).plus(Extent::new(flash + 1.0, CROSS_SHORT * flash + 1.0, flash + 1.0, CROSS_SHORT * flash + 1.0)));
    e = e.union(at(RING[0] + ring + js::max(1.0, glow_radius(RING[1], RING[2]))));
    e = e.union(at(RING_SOFT[0] + RING_SOFT[1] + RING_SOFT[2] + 1.0));
    let steps = 64;
    for (sp, size) in [(SPEED[1] * QUICK[0] * speed, SIZE[0]), (SPEED[1] * QUICK[1] * speed, SIZE[2])] {
        let life = LIFE[1] * hang;
        for i in 0..=steps {
            let t = life * i as f64 / steps as f64;
            let k = 1.0 - t / life;
            let g = glint_reach(js::round(size * js::min(1.0, k * 2.5)), STAR_K * k).r;
            let went = sp / DRAG * (1.0 - js::exp(-DRAG * t)) + DROP * t * t / 2.0 + g;
            e = e.union(at(went).intersect(Extent::new(1e9, 1e9, 1e9, FLOOR + g)));
        }
    }
    if o.num("motes") > 0.0 {
        let x = MOTE_X + MOTE_SWAY;
        let mote = reach(0.5, 0.5, glow_radius(MOTE_GLOW[0], MOTE_GLOW[1])).union(Extent::ZERO.grow(1.0));
        e = e.union(sweep(mote, [-x, x], [CY + MOTE_Y[0] - MOTE_RISE[1] * MOTE_LIFE[1], CY + MOTE_Y[1]]));
    }
    e.slack().geometry()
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
            s.sp -= s.sp * DRAG * dt;
            s.x += js::cos(s.a) * s.sp * dt;
            s.y += js::sin(s.a) * s.sp * dt + DROP * s.age * dt;
            // the floor turns them back up
            if s.y > FLOOR {
                s.y = FLOOR;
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
            p.circle(0.0, CY, FLASH_DISC[0] * (1.0 - t / 0.07) + FLASH_DISC[1], WHITE, 1.0);
        }
        if t < 0.16 {
            let k = 1.0 - t / 0.16;
            let l = self.flash * ease::out_cubic(js::min(1.0, t / 0.03 + 0.4)) * k;
            for [dx, dy, ll] in [[1.0, 0.0, 1.0], [-1.0, 0.0, 1.0], [0.0, 1.0, CROSS_SHORT], [0.0, -1.0, CROSS_SHORT]] {
                p.line(
                    0.0,
                    CY,
                    dx * l * ll,
                    CY + dy * l * ll,
                    |u: f64| if u < 0.3 { WHITE } else if u < 0.65 { c[6] } else { c[5] },
                    |u: f64| (if u < 0.5 { 1.0 } else { (1.0 - u) * 2.0 }) * (0.5 + k),
                );
            }
            p.glow(0.0, CY, FLASH_GLOW[0] * k + FLASH_GLOW[1], c[5], FLASH_GLOW[2] * k);
        }
        // a thin ring snapping out fast, a softer ring following
        let u1 = t / 0.32;
        if u1 < 1.0 {
            let r = RING[0] + self.ring * ease::out_expo(u1);
            p.ring(0.0, CY, r, 1.0, if u1 < 0.3 { WHITE } else { c[6] }, 1.3 - u1 * 1.2);
            p.glow_ring(0.0, CY, r, RING[1], c[5], RING[2] * (1.0 - u1));
        }
        let u2 = (t - 0.04) / 0.5;
        if u2 > 0.0 && u2 < 1.0 {
            let r = RING_SOFT[0] + RING_SOFT[1] * ease::out_cubic(u2);
            p.ring(0.0, CY, r, js::max(1.0, RING_SOFT[2] * (1.0 - u2)), c[5], 1.0 - u2);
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
            glint(p, s.x, s.y, js::round(s.size * tw * js::min(1.0, k * 2.5)), s.c, STAR_K * k, scale(s.c, 0.8));
        }
        // motes drifting up after
        p.on(Layer::Base);
        for m in &self.motes {
            let a = t - m.d;
            if a < 0.0 || a > m.life {
                continue;
            }
            let k = 1.0 - a / m.life;
            let x = m.x + js::sin(a * 6.0 + m.w) * MOTE_SWAY;
            let y = m.y + m.vy * a;
            p.dot(x, y, if k > 0.5 { c[6] } else { c[5] }, k * 1.5);
            p.glow(x + 0.5, y + 0.5, MOTE_GLOW[0], c[5], MOTE_GLOW[1] * k);
        }
        self.lights.draw(p);
    }
}
