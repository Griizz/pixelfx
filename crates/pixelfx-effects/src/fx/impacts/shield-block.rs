// Mapping a lattice onto a dome by longitude and latitude, the ripple measured over its surface, the rim light
// and the glancing sparks are adapted from Sprite Fusion's open-source shield
// (https://www.spritefusion.com/pixel-art-vfx/shield), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{spikes, star, Spike, SpikeOpts};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shield block",
        desc: "A blow is caught on a half-dome of energy in front of the character: its diamond lattice flashes, a ripple runs over it, sparks glance off, then it blinks out cell by cell.",
        tags: &["impact", "block", "shield", "barrier", "energy", "ripple", "actor", "one-shot"],
        size: [148.0, 104.0],
        origin: [40.0, 88.0],
        duration: 1.1,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "grid": 3.4,
            "spikes": 8,
            "spray": 14,
            "motes": 1,
            "seed": 12
        }"##,
        controls: &[
            Control { key: "grid", label: "Lattice density", group: "Dome", help: "How fine the diamond lattice is.", kind: ControlKind::Num { min: 2.0, max: 6.0, step: 0.1 } },
            Control { key: "motes", label: "Motes", group: "Dome", help: "Motes of light lifting off as the cells blink out.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "spikes", label: "Impact star points", group: "Impact", help: "Points of the hot star where the blow lands.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control { key: "spray", label: "Glancing sparks", group: "Impact", help: "Sparks glancing off the dome.", kind: ControlKind::Count { min: 1, max: 40 } },
            Control { key: "palette", label: "Dome palette", group: "Colour", help: "Dome colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark palette", group: "Colour", help: "Colours of the spark and star, hot to cool.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let brace = pose! { ..READY, crouch: 4, lean: 2, fx: 13, fy: -28, bx: 6, by: -21, ffx: 9, fbx: -9 };
    Act {
        poses: Some(vec![
            key(-0.36, READY.clone()),
            key(-0.1, brace.clone()),
            key_how(0.0, pose! { ..brace, x: -3, crouch: 6, lean: -2, fx: 10, fy: -26 }, "snap"),
            key(0.18, pose! { ..brace, x: -4, crouch: 5, lean: 0 }),
            key(0.65, pose! { ..brace, x: -3 }),
            key(1.1, pose! { ..READY, x: 0 }),
        ]),
        hits: vec![Hit { t: 0.005, stop: Some(0.09), shake: Some(0.2), amp: Some(2.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.01, x: -10.0, n: Some(6.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

// the dome's flat face, its depth and height
const CX: f64 = 3.0;
const RX: f64 = 28.0;
const RY: f64 = 44.0;
// where the blow lands; when the dome starts to blink out
const HIT_LON: f64 = 1.18;
const HIT_LAT: f64 = 0.5;
const GONE: f64 = 0.5;

// a point on the dome's surface (lon round from facing us, lat up from the floor) to local space
fn on_dome(lon: f64, lat: f64) -> [f64; 2] {
    [CX + RX * js::cos(lat) * js::sin(lon), -RY * js::sin(lat)]
}

struct ShieldBlock {
    c: Vec<u32>,
    s: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    hx: f64,
    hy: f64,
    sp: Vec<Spike>,
    grid: f64,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let s = fit(&o.ramp("sparks"), 4);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(s.clone()), ..Default::default() });
    let mut lights = Lights::new();
    let [hx, hy] = on_dome(HIT_LON, HIT_LAT);
    let sp = spikes(&r, o.num("spikes") as usize, 0.2, SpikeOpts { len: [5.0, 8.0], w: [1.4, 1.9], fwd: 1.2, back: 0.3, ..SpikeOpts::default() });

    lights.add(hx, hy, 40.0, s[1], 0.7, 0.2);
    lights.add(hx, hy, 12.0, WHITE, 0.7, 0.06);
    // sparks glance off the dome: out and along its surface, mostly upward
    let na = js::atan2(-js::sin(HIT_LAT) / RY, (js::cos(HIT_LAT) * js::sin(HIT_LON)) / RX); // the outward normal, roughly
    for i in 0..o.num("spray") as usize {
        let a = na + r.range(-1.2, 0.9);
        let v = r.range(130.0, 300.0);
        let life = r.range(0.15, 0.42);
        let delay = if i > 10 { r.range(0.01, 0.04) } else { 0.0 };
        ps.spawn(P::SPARK, hx + 1.0, hy, js::cos(a) * v, js::sin(a) * v - 30.0, life, WHITE, 1.0, delay, 0);
    }
    Box::new(ShieldBlock { c, s, r, ps, lights, hx, hy, sp, grid: o.num("grid"), t: 0.0 })
}

impl ShieldBlock {
    // the dome, front (back = false) or the far side seen through it (back = true)
    fn dome(&self, p: &mut Painter, back: bool) {
        let (c, t) = (&self.c, self.t);
        let fade = 1.0 - smooth(GONE + 0.35, GONE + 0.55, t);
        if fade <= 0.0 {
            return;
        }
        let mut y = -RY - 1.0;
        while y < 0.0 {
            let mut x = CX;
            while x <= CX + RX + 1.0 {
                self.dome_px(p, back, x, y, fade, c, t);
                x += 1.0;
            }
            y += 1.0;
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn dome_px(&self, p: &mut Painter, back: bool, x: f64, y: f64, fade: f64, c: &[u32], t: f64) {
        let u = (x + 0.5 - CX) / RX;
        let v = -(y + 0.5) / RY;
        let q = u * u + v * v;
        if q > 1.0 || u < 0.0 || v < 0.0 {
            return;
        }
        let z = (1.0 - q).sqrt() * (if back { -1.0 } else { 1.0 });
        let lon = js::atan2(u, z);
        let lat = js::asin(clamp01(v));
        // the lattice, and which cell this is: each cell keeps its own clock for blinking out
        let a = (lon + lat) * self.grid;
        let b = (lon - lat) * self.grid;
        let fa = a - a.floor();
        let fb = b - b.floor();
        let cell = rand!(a.floor(), b.floor(), 31);
        let line = js::min_n(&[fa, 1.0 - fa, fb, 1.0 - fb]) < 0.13;
        let gone = GONE + cell * 0.35;
        if t > gone {
            return;
        }
        // how far over the surface from the blow, and the two ripples running out from it
        let d = js::acos(clamp(js::cos(lat) * js::cos(HIT_LAT) * js::cos(lon - HIT_LON) + js::sin(lat) * js::sin(HIT_LAT), -1.0, 1.0));
        let mut hit = 0.0;
        for [t0, k0] in [[0.0, 1.0], [0.12, 0.55]] {
            let k = t - t0;
            let front = k * 3.6;
            if k < 0.0 || k > 0.55 {
                continue;
            }
            if (d - front).abs() < 0.2 {
                hit = js::max(hit, k0 * (1.0 - k / 0.55));
            } else if d < front {
                hit = js::max(hit, 0.3 * k0 * (1.0 - k / 0.55));
            }
        }
        let rim = 1.0 - z.abs();
        let flash = t < 0.05;
        let blink = t > gone - 0.06;
        let sheen = ((((lat * 0.8 - lon * 0.3 - t * 1.6) % 1.0 + 1.0) % 1.0) - 0.5).abs() < 0.05;
        if back {
            if line {
                p.dot(x, y, c[3], 0.5 * fade);
            }
            return;
        }
        if q > 0.9 {
            p.dot(x, y, if flash || hit > 0.5 { WHITE } else { c[6] }, fade);
        } else if line {
            let col = if flash || blink || hit > 0.5 {
                WHITE
            } else if hit > 0.2 || sheen {
                c[6]
            } else if rim > 0.7 {
                c[5]
            } else if rim > 0.35 {
                c[4]
            } else {
                c[3]
            };
            p.dot(x, y, col, fade);
        } else {
            p.blend(x, y, if flash || hit > 0.35 { c[6] } else { c[3] }, fade * js::min(0.85, (if flash { 0.35 } else { 0.1 + 0.25 * rim * rim }) + hit * 0.65));
        }
        if (js::i32(x * 7.0 + y * 3.0) & 15) == 0 {
            p.light(x, y, c[4], 0.15 + 0.5 * hit);
        }
    }
}

impl Sim for ShieldBlock {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let r = &self.r;
        // as cells blink out, little motes of light lift off
        if t > GONE && t < GONE + 0.38 && r.chance(0.5 * o.num("motes")) {
            let lon = r.range(0.0, PI / 2.0);
            let lat = r.range(0.05, 1.4);
            let [x, y] = on_dome(lon, lat);
            let vx = r.range(-10.0, 10.0);
            let vy = -r.range(10.0, 40.0);
            let life = r.range(0.2, 0.36);
            let col = if r.chance(0.5) { self.c[6] } else { self.c[5] };
            let size = r.range(0.6, 1.4);
            self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.dome(p, true);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.dome(p, false);
        let (c, s, t) = (&self.c, &self.s, self.t);
        // where the dome meets the floor
        let fade = 1.0 - smooth(GONE + 0.3, GONE + 0.55, t);
        if fade > 0.0 {
            let mut x = CX;
            while x <= CX + RX {
                p.dot(x, 0.0, if t < 0.05 { WHITE } else { c[5] }, fade * (0.6 + 0.4 * ((x - CX) / RX)));
                x += 1.0;
            }
        }
        // the blow: a hot star where it lands, then the sparks glancing off
        if t < 0.03 {
            star(p, self.hx, self.hy, &self.sp, 1.0, 1.0, [s[3], s[0], s[1], WHITE], 1.0, 2.0);
        } else if t < 0.06 {
            star(p, self.hx, self.hy, &self.sp, 1.25, 0.55, [s[3], s[1], s[2], s[0]], 1.0, 2.0);
        }
        self.ps.draw(p, None);
        p.glow(CX + RX * 0.5, -RY * 0.45, RY * 0.9, c[4], 0.2 * (1.0 - smooth(GONE, GONE + 0.55, t)) + 0.35 * js::exp(-t / 0.08));
        self.lights.draw(p);
    }
}
