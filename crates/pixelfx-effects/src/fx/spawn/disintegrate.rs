// The flickering outline, the white silhouette flash and the body's own pixels flying off as bits of light are
// adapted from Sprite Fusion's open-source movement (https://www.spritefusion.com/pixel-art-vfx/movement),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{body_of, rim_of, Body, RimPx};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Disintegrate",
        desc: "The character crackles with light, flashes white, then peels away from the head down: each pixel flares white-hot and streams off on the wind as a cooling mote of light.",
        tags: &["spawn", "death", "disintegrate", "dissolve", "pixels", "energy", "light", "one-shot"],
        size: [176.0, 100.0],
        origin: [48.0, 86.0],
        duration: 3.4,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#120a26", "#2a1658", "#3d2f9c", "#3f68d4", "#3fa8ec", "#86e0ff", "#d6f8ff", "#ffffff"],
            "accent": ["#7a3ae4", "#b682ff", "#ecd2ff"],
            "wind": 1,
            "peel": 1.2,
            "rise": 1,
            "ash": 0.22,
            "fine": 0.42,
            "crackle": 0.55,
            "burst": 14,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "peel", label: "Peel time", group: "Disintegration", help: "Seconds the body takes to peel away, head to feet.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "wind", label: "Wind", group: "Motes", help: "How hard the motes are blown sideways.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control { key: "rise", label: "Updraft", group: "Motes", help: "How strongly the motes drift upward.", kind: ControlKind::Num { min: 0.3, max: 1.5, step: 0.05 } },
            Control { key: "ash", label: "Ash on the floor", group: "Motes", help: "Share of low pixels that fall and rest on the ground.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "fine", label: "Fine specks", group: "Motes", help: "Share of pixels that burn off as quick short-lived specks.", kind: ControlKind::Num { min: 0.1, max: 0.8, step: 0.02 } },
            Control { key: "crackle", label: "Crackle", group: "Charge", help: "How often light streaks pull in while the body charges.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "burst", label: "Flash stars", group: "Charge", help: "Stars thrown out by the white flash.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Light colours", group: "Colour", help: "Glow and mote ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "accent", label: "Accent colours", group: "Colour", help: "Colours of the tinted motes.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let agony = pose! { turn: 1.15, crouch: 0, hy: -1, fx: -14, fy: -36, bx: 15, by: -36, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.2, READY.clone()),
            key(0.05, pose! { turn: 1, crouch: 3, fx: -9, fy: -16, bx: 10, by: -16, ffx: -3, fbx: 4 }),
            key(0.3, agony.clone()),
            key(3.4, agony),
        ]),
        ..Act::DEFAULT
    }
}

const FLASH: f64 = 0.42;
const WHITE_T: f64 = 0.07;
const P0: f64 = FLASH + WHITE_T;
const CORE_Y: f64 = -20.0;

pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if t < FLASH - 0.1 {
        1.0
    } else {
        0.0
    }
}

struct Mote {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    max: f64,
    c: u32,
    kind: u8,
    lift: f64,
    cool: usize,
    own: bool,
    rest: bool,
    seed: f64,
}

struct Disintegrate {
    c: Vec<u32>,
    cool: [[u32; 4]; 3],
    r: Rng,
    wind: f64,
    peel: f64,
    rise: f64,
    ash: f64,
    fine: f64,
    crackle: f64,
    burst: usize,
    body: Body,
    rim: Vec<RimPx>,
    ps: Particles,
    lights: Lights,
    motes: Vec<Mote>,
    t: f64,
    flashed: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let a = fit(&o.ramp("accent"), 3);
    let r = Rng::new(o.num("seed"));
    let cool = [[c[6], c[5], c[5], c[4]], [a[2], a[1], a[1], a[0]], [WHITE, c[6], c[5], c[5]]];
    let mut body = body_of(o.actor().unwrap(), &c);
    let rim = rim_of(&body);
    let (top, h) = (body.y, body.h);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    for b in &mut body.list {
        let u = (b.y - top) / h;
        b.key = u + 0.14 * (rand!(b.mx, b.my, 3) - 0.5) + 0.05 * noise(b.mx * 0.45, 7.0) - (if b.edge { 0.03 } else { 0.0 });
        b.gone = false;
    }
    Box::new(Disintegrate { c, cool, r, wind: o.num("wind"), peel: o.num("peel"), rise: o.num("rise"), ash: o.num("ash"), fine: o.num("fine"), crackle: o.num("crackle"), burst: o.num("burst") as usize, body, rim, ps, lights: Lights::new(), motes: Vec::new(), t: 0.0, flashed: false })
}

fn front(t: f64, peel: f64) -> f64 {
    -0.06 + 1.14 * ease::in_out_sine(clamp01((t - P0) / peel))
}
fn gust(t: f64) -> f64 {
    0.7 + 0.5 * (noise(t * 1.6, 11.0) * 0.5 + 0.5)
}

impl Disintegrate {
    fn let_go(&mut self, i: usize) {
        let (c, r, w, ash, fine) = (&self.c, &self.r, self.wind, self.ash, self.fine);
        let b = &mut self.body.list[i];
        b.gone = true;
        let lo = b.y > -9.0 && r.chance(ash);
        let kind = if lo {
            2
        } else if r.chance(fine) {
            1
        } else if r.chance(0.07) {
            3
        } else {
            0
        };
        if kind == 3 {
            self.ps.spawn(P::STAR, b.x, b.y, r.range(-6.0, 14.0) * w, r.range(-26.0, -8.0), r.range(0.6, 1.1), if r.chance(0.5) { c[6] } else { WHITE }, r.range(1.0, 2.2), 0.0, 0);
            return;
        }
        let life = if kind == 2 {
            r.range(0.7, 1.2)
        } else if kind == 1 {
            r.range(0.25, 0.5)
        } else {
            r.range(0.9, 1.7)
        };
        let out = (b.x + 0.5) * r.range(2.0, 6.0);
        self.motes.push(Mote {
            x: b.x + 0.5,
            y: b.y + 0.5,
            vx: (out + r.range(-6.0, 16.0)) * (if kind == 2 { 0.4 } else { 1.0 }),
            vy: if kind == 2 { r.range(-30.0, -8.0) } else { r.range(-46.0, -8.0) },
            life,
            max: life,
            c: b.c,
            kind,
            lift: r.range(0.4, 1.4),
            cool: if r.chance(0.3) {
                1
            } else if r.chance(0.3) {
                2
            } else {
                0
            },
            own: r.chance(0.2),
            rest: false,
            seed: r.range(0.0, 100.0),
        });
    }
}

impl Sim for Disintegrate {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        {
            let (c, r) = (&self.c, &self.r);
            if t < FLASH - 0.05 && r.chance(self.crackle) {
                let a = r.range(0.0, TAU);
                let d = r.range(22.0, 44.0);
                let tt = r.range(0.16, 0.26);
                let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
                let x = js::cos(a) * d;
                let y = js::min(CORE_Y + js::sin(a) * d * 0.9, -3.0);
                let h = js::hypot(x, y - CORE_Y);
                let l = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
                self.ps.spawn(P::STREAK, x, y, (-x / l) * v, ((CORE_Y - y) / l) * v, tt, if r.chance(0.5) { c[6] } else { c[5] }, 1.0, 0.0, 0);
            }
            if !self.flashed && t >= FLASH {
                self.flashed = true;
                self.lights.add(0.0, CORE_Y, 64.0, c[4], 0.85, 0.6);
                self.lights.add(0.0, CORE_Y, 30.0, WHITE, 0.8, 0.14);
                for _ in 0..self.burst {
                    let a = r.range(0.0, TAU);
                    let sp = r.range(50.0, 150.0);
                    self.ps.spawn(P::STAR, r.range(-6.0, 6.0), CORE_Y + r.range(-10.0, 10.0), js::cos(a) * sp, js::sin(a) * sp * 0.7 - 25.0, r.range(0.35, 0.8), r.pick(&[WHITE, c[6], c[5]]), r.range(0.6, 1.8), 0.0, 0);
                }
            }
        }
        if t >= P0 {
            let f = front(t, self.peel);
            for i in 0..self.body.list.len() {
                let b = &self.body.list[i];
                if !b.gone && b.key < f {
                    self.let_go(i);
                }
            }
        }
        let (w, peel) = (self.wind, self.peel);
        let g = gust(t) * (1.0 - 0.55 * smooth(P0 + peel, P0 + peel + 1.2, t));
        let mut i = self.motes.len();
        while i > 0 {
            i -= 1;
            let m = &mut self.motes[i];
            m.life -= dt;
            if m.life <= 0.0 {
                self.motes.remove(i);
                continue;
            }
            if m.kind == 2 {
                if m.rest {
                    continue;
                }
                m.vx += (w * 30.0 * g - m.vx * 1.2) * dt;
                m.vy += 260.0 * dt - m.vy * 1.2 * dt;
                m.x += m.vx * dt;
                let ny = m.y + m.vy * dt;
                if m.vy > 0.0 && ny >= -0.5 {
                    if m.vy > 50.0 {
                        m.vy *= -0.35;
                        m.vx *= 0.6;
                        m.y = -0.6;
                    } else {
                        m.rest = true;
                        m.y = -0.5;
                    }
                } else {
                    m.y = ny;
                }
                continue;
            }
            let age = m.max - m.life;
            let k = js::min(1.0, age / 0.15);
            let fx = w * (100.0 * g + 30.0 * noise2(m.x * 0.07, m.y * 0.07 - t * 0.8, 3.0)) * k;
            let fy = (-30.0 * m.lift * self.rise + 42.0 * noise2(m.x * 0.06 + 40.0, m.y * 0.06 - t * 1.1, 5.0)) * k;
            let drag = if m.kind == 1 { 3.0 } else { 1.5 };
            m.vx += (fx - m.vx * drag) * dt;
            m.vy += (fy - m.vy * drag) * dt;
            m.x += m.vx * dt;
            m.y += m.vy * dt;
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let k = (t - FLASH) / 0.5;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.0, 6.0 + 30.0 * ease::out_cubic(k), 0.18, js::max(1.0, 3.5 * (1.0 - k)), 1.15 - k, c, |g| js::sin(g) < 0.0, k < 0.12);
        }
        let pool = smooth(0.1, FLASH, t) * (1.0 - smooth(P0 + self.peel * 0.8, P0 + self.peel + 0.6, t));
        if pool > 0.0 {
            p.glow(0.0, -1.0, 30.0, c[4], 0.22 * pool);
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let body = &self.body;
        let f = front(t, self.peel);
        if t < FLASH {
            let k = t / FLASH;
            let fr = (t * 30.0).floor();
            for q in &self.rim {
                let h = rand!(q.mx * 61.0 + q.my, fr, 7);
                if h < 0.12 + 0.62 * k * k {
                    p.px(q.x, q.y, if k > 0.72 && rand!(q.mx, q.my, fr) < 0.5 { WHITE } else if h < 0.2 { c[6] } else { c[5] });
                }
            }
            p.glow(0.0, CORE_Y, 26.0, c[4], 0.42 * k);
            p.glow(0.0, CORE_Y, 12.0, c[6], 0.25 * k * k);
        }
        if t >= FLASH - 0.1 {
            let shake = if t < FLASH { (if (t * 60.0).floor() % 2.0 != 0.0 { 1.0 } else { -1.0 }) * 0.6 } else { 0.0 };
            let white = (FLASH..P0).contains(&t);
            for b in &body.list {
                if b.gone {
                    continue;
                }
                let col = if white {
                    if b.edge { c[6] } else { WHITE }
                } else if t < FLASH {
                    if b.edge { mix(b.c, c[6], 0.7) } else { mix(b.c, c[5], 0.25) }
                } else {
                    let d = b.key - f;
                    let above = !body.on(b.mx, b.my - 1.0) || body.list[body.cell(b.mx, b.my - 1.0).unwrap()].gone;
                    if above && d < 0.06 {
                        WHITE
                    } else if d < 0.03 {
                        mix(b.c, c[6], 0.7)
                    } else if d < 0.1 {
                        mix(b.c, c[5], 0.4)
                    } else if b.edge {
                        mix(b.c, c[5], 0.5)
                    } else {
                        mix(b.c, c[4], 0.16)
                    }
                };
                p.px(b.x + shake, b.y, col);
            }
            if white {
                p.glow(0.0, CORE_Y, 34.0, c[5], 0.7);
                sparkle(p, 0.0, CORE_Y - 3.0, 9.0, c[6], c[4], 0.5);
            }
        }
        if t >= P0 && f < 1.05 {
            let fy = body.y + clamp01(f) * body.h;
            let k = 1.0 - smooth(0.85, 1.05, f);
            p.glow_line(-10.0, fy, 10.0, fy, 8.0, c[5], 0.32 * k);
            p.glow(0.0, fy, 22.0, c[4], 0.2 * k);
        }
        let k = (t - FLASH) / 0.5;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.0, 6.0 + 30.0 * ease::out_cubic(k), 0.18, js::max(1.0, 3.5 * (1.0 - k)), 1.15 - k, c, |g| js::sin(g) >= 0.0, k < 0.12);
        }
        for m in &self.motes {
            let cool = &self.cool[m.cool];
            let age = m.max - m.life;
            let k2 = m.life / m.max;
            let a = if k2 < 0.35 { k2 / 0.35 } else { 1.0 };
            let col = if age < 0.034 {
                mix(m.c, WHITE, 0.55)
            } else if age < 0.06 {
                WHITE
            } else if age < 0.15 {
                cool[0]
            } else {
                let u = (age - 0.15) / js::max(0.05, m.max - 0.15);
                let cc = cool[1 + js::min(2.0, (u * 3.0).floor()) as usize];
                let mut col = if m.own && u < 0.5 { mix(m.c, cc, 0.55) } else { cc };
                if m.kind == 0 && js::sin(t * 21.0 + m.seed) > 0.8 {
                    col = cool[0];
                }
                col
            };
            if m.kind == 2 {
                p.dot(m.x, m.y, col, a);
                p.glow(m.x, m.y, 3.0, c[5], 0.3 * k2);
                continue;
            }
            let sp = js::hypot(m.vx, m.vy);
            let spd = if sp != 0.0 && !sp.is_nan() { sp } else { 1.0 };
            let ux = m.vx / spd;
            let uy = m.vy / spd;
            if sp > 30.0 && m.kind == 0 {
                p.dot(m.x - ux * 1.2, m.y - uy * 1.2, scale(col, 0.6), a * 0.85);
            }
            if sp > 85.0 && m.kind == 0 {
                p.dot(m.x - ux * 2.4, m.y - uy * 2.4, scale(col, 0.4), a * 0.6);
            }
            p.dot(m.x, m.y, col, a);
            if k2 > 0.15 {
                p.glow(m.x, m.y, 2.5, col, (if m.kind == 1 { 0.16 } else { 0.11 }) * k2);
            }
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
