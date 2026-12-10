// The streaks pulled in, the rings and lights at the burst and the collapse pop are adapted from Sprite
// Fusion's open-source black-hole (https://www.spritefusion.com/pixel-art-vfx/black-hole),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spawn portal",
        desc: "A rift tears open on the floor and swirls, belches violet smoke and sparks, spits a fountain of wisps up out of itself, then twists shut with a pop.",
        tags: &["spawn", "portal", "summon", "rift", "arcane", "smoke", "ground", "one-shot"],
        size: [208.0, 150.0],
        origin: [104.0, 122.0],
        duration: 3.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#12081f", "#2a0f4d", "#481b8c", "#7330d0", "#a35cff", "#cf9bff", "#f1dcff", "#ffffff"],
            "width": 28,
            "belch": 6,
            "drift": 0.16,
            "burst_smoke": 18,
            "burst_sparks": 34,
            "wisps": 5,
            "rocks": 12,
            "stars": 14,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "width", label: "Portal width", group: "Portal", help: "Half width of the rift, in pixels.", kind: ControlKind::Num { min: 12.0, max: 40.0, step: 1.0 } },
            Control { key: "belch", label: "Belch puffs", group: "Smoke", help: "Smoke puffs of the first belch (the second adds two).", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "drift", label: "Rising smoke", group: "Smoke", help: "Chance per frame of a wisp of smoke while open.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "burst_smoke", label: "Burst smoke", group: "Smoke", help: "Big smoke puffs at the burst.", kind: ControlKind::Count { min: 0, max: 36 } },
            Control { key: "wisps", label: "Wisps", group: "Wisps", help: "Wisps spat out of the portal.", kind: ControlKind::Count { min: 0, max: 9 } },
            Control { key: "burst_sparks", label: "Burst sparks", group: "Sparks", help: "Sparks thrown up at the burst.", kind: ControlKind::Count { min: 0, max: 70 } },
            Control { key: "stars", label: "Burst stars", group: "Sparks", help: "Stars flashing around the burst.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "rocks", label: "Rocks", group: "Debris", help: "Chunks of floor thrown up at the burst.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "palette", label: "Portal colours", group: "Colour", help: "Rift and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const OPEN: f64 = 0.3;
const BELCH: [f64; 2] = [0.52, 0.76];
const BURST: f64 = 1.0;
const SHUT: f64 = 1.9;
const POP: f64 = 2.22;
const SY: f64 = 0.34;
const STONE: [&str; 5] = ["#1a1424", "#2b2639", "#4a4263", "#6c6488", "#9a91b4"];

fn radius(t: f64, rx: f64) -> f64 {
    if t < OPEN {
        return rx * ease::out_back_s(clamp01(t / OPEN), 2.2);
    }
    if t < SHUT {
        return rx * (1.0 + 0.035 * js::sin(t * 9.0) + 0.1 * js::exp(-js::pow(t - BURST - 0.05, 2.0) / 0.006));
    }
    let k = clamp01((t - SHUT) / (POP - SHUT));
    rx * (if k < 0.35 { 1.0 + 0.1 * js::sin((k / 0.35) * PI * 0.5) } else { 1.1 * (1.0 - js::pow((k - 0.35) / 0.65, 1.6)) })
}
fn spin_at(t: f64) -> f64 {
    t * 2.4 + 1.5 * smooth(BURST - 0.1, BURST + 0.3, t) + 10.0 * js::pow(clamp01((t - SHUT) / (POP - SHUT)), 2.2)
}
fn lip_at(th: f64, spin: f64) -> f64 {
    1.0 + 0.05 * noise(th * 3.0 + spin * 0.6, 5.0) + 0.035 * noise(th * 8.0 - spin * 1.3, 9.0)
}

#[allow(clippy::too_many_arguments)]
fn hole(p: &mut Painter, c: &[u32], void: u32, rx: f64, spin: f64, heat: f64, wind: f64) {
    if rx < 1.0 {
        return;
    }
    let ry = rx * SY;
    p.shade(-rx - 2.0, -ry - 2.0, rx + 2.0, ry + 2.0, |x, y, out| {
        let u = x / rx;
        let v = y / ry;
        let q = js::hypot(u, v);
        let th = js::atan2(v, u);
        let lip = lip_at(th, spin);
        if q > lip {
            return 0;
        }
        let w = q / lip;
        out.c = if v < 0.0 && w > 0.72 {
            if w > 0.86 { c[2] } else { c[1] }
        } else if w > 0.55 {
            c[0]
        } else {
            void
        };
        0
    });
    let n = js::max(40.0, js::round(rx * 5.0));
    for i in 0..3 {
        let mut j = 0.0;
        while j <= n {
            let q = 0.14 + 0.82 * (j / n);
            let th = spin + (i as f64 * TAU) / 3.0 - wind * js::log(q);
            let lip = lip_at(th, spin);
            let x = js::cos(th) * q * lip * rx;
            let y = js::sin(th) * q * lip * ry;
            let col = if q > 0.8 {
                if heat > 1.1 { WHITE } else { c[6] }
            } else if q > 0.55 {
                c[5]
            } else if q > 0.32 {
                c[4]
            } else {
                c[3]
            };
            p.dot(x, y, col, if q > 0.3 { 1.0 } else { q / 0.3 });
            if q > 0.4 && j % 2.0 == 0.0 {
                let t2 = th - 0.32;
                let x2 = js::cos(t2) * q * 0.94 * lip * rx;
                let y2 = js::sin(t2) * q * 0.94 * lip * ry;
                p.dot(x2, y2, if q > 0.7 { c[4] } else { c[3] }, 0.85);
            }
            j += 1.0;
        }
    }
    p.glow(0.0, 0.0, rx * 0.45, c[3], 0.35 * heat);
}

#[allow(clippy::too_many_arguments)]
fn lip(p: &mut Painter, c: &[u32], rx: f64, spin: f64, heat: f64, near: bool) {
    if rx < 1.0 {
        return;
    }
    let ry = rx * SY;
    let n = (rx * 7.0).ceil();
    let mut j = 0.0;
    while j < n {
        let th = (j / n) * TAU;
        let s = js::sin(th);
        if (s >= 0.0) != near {
            j += 1.0;
            continue;
        }
        let l = lip_at(th, spin);
        let x = js::cos(th) * rx * l;
        let y = s * ry * l;
        let f = noise(th * 9.0 + spin * 3.0, 13.0);
        p.dot(js::cos(th) * (rx * l + 1.2), s * (ry * l + 1.0), c[1], 1.0);
        p.dot(x, y, if near { if f > -0.3 || heat > 1.1 { WHITE } else { c[6] } } else if f > 0.2 { c[6] } else { c[5] }, 1.0);
        if j % 6.0 == 0.0 {
            p.glow(x, y, 7.0, c[5], (if near { 0.3 } else { 0.2 }) * js::min(1.4, heat));
        }
        j += 1.0;
    }
}

struct Swirl {
    a: f64,
    r: f64,
    w: f64,
    inw: f64,
    c: u32,
}
struct Wisp {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    max: f64,
    tr: Vec<[f64; 2]>,
    acc: f64,
    ph: f64,
}
struct Ring {
    t0: f64,
    life: f64,
    r0: f64,
    r1: f64,
    th: f64,
    hot: bool,
}

fn ring(p: &mut Painter, c: &[u32], r: &Ring, t: f64, near: bool) {
    let k = (t - r.t0) / r.life;
    if !(0.0..1.0).contains(&k) {
        return;
    }
    band(p, 0.0, 0.0, r.r0 + (r.r1 - r.r0) * ease::out_cubic(k), SY * 0.62, js::max(1.0, r.th * (1.0 - k)), 1.15 - k, c, |g| (js::sin(g) >= 0.0) == near, r.hot && k < 0.15);
}

struct Knobs {
    belch: usize,
    burst_smoke: usize,
    burst_sparks: usize,
    wisps: usize,
    rocks: usize,
    stars: usize,
    drift: f64,
}

struct Portal {
    c: Vec<u32>,
    sm: [u32; 3],
    void: u32,
    dust: u32,
    stone: Vec<u32>,
    rxw: f64,
    r: Rng,
    ps: Particles,
    rocks: Bits,
    dusted: Vec<bool>,
    lights: Lights,
    swirl: Vec<Swirl>,
    wisps: Vec<Wisp>,
    rings: Vec<Ring>,
    done: [bool; 5],
    t: f64,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let fume = hex("#3a3046");
    let sm = [mix(c[4], fume, 0.4), mix(c[3], fume, 0.3), mix(c[5], fume, 0.55)];
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    let rocks = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    Box::new(Portal {
        c,
        sm,
        void: hex("#06030b"),
        dust: hex("#5a5070"),
        stone: ramp(&STONE),
        rxw: o.num("width"),
        r,
        ps,
        rocks,
        dusted: Vec::new(),
        lights: Lights::new(),
        swirl: Vec::new(),
        wisps: Vec::new(),
        rings: Vec::new(),
        done: [false; 5],
        t: 0.0,
        k: Knobs {
            belch: o.num("belch") as usize,
            burst_smoke: o.num("burst_smoke") as usize,
            burst_sparks: o.num("burst_sparks") as usize,
            wisps: o.num("wisps") as usize,
            rocks: o.num("rocks") as usize,
            stars: o.num("stars") as usize,
            drift: o.num("drift"),
        },
    })
}

impl Portal {
    fn once(&mut self, k: usize, at: f64) -> bool {
        if !self.done[k] && self.t >= at {
            self.done[k] = true;
            true
        } else {
            false
        }
    }
    fn add_swirl(&mut self, r0: f64) {
        let (c, r) = (&self.c, &self.r);
        let a = r.range(0.0, TAU);
        let w = r.range(2.2, 4.0);
        let inw = r.range(0.3, 0.7);
        let col = r.pick(&[WHITE, c[6], c[6], c[5]]);
        self.swirl.push(Swirl { a, r: r0, w, inw, c: col });
    }
    fn pull(&mut self) {
        let (c, r) = (&self.c, &self.r);
        let a = r.range(PI * 1.03, PI * 1.97);
        let d = r.range(40.0, 86.0);
        let tt = r.range(0.24, 0.42);
        let x = js::cos(a) * d * 1.08;
        let y = js::sin(a) * d * 0.85;
        let l = js::hypot(x, y);
        let v = (0.6 * l) / (1.0 - js::exp(-0.6 * tt));
        self.ps.spawn(P::MOTE, x, y, (-x / l) * v, (-y / l) * v, tt, r.pick(&[WHITE, c[6], c[5], c[5], c[4]]), r.range(1.0, 1.7), 0.0, 0);
    }
    fn puff(&mut self, n: usize, big: bool, sp: f64) {
        let r = &self.r;
        let rx = self.rxw;
        for _ in 0..n {
            let a = r.range(0.0, TAU);
            let d = r.range(0.0, 0.55) * rx;
            self.ps.spawn(
                P::SMOKE,
                js::cos(a) * d,
                js::sin(a) * d * SY - 2.0,
                r.range(-1.0, 1.0) * sp * 0.6,
                -r.range(0.4, 1.0) * sp,
                r.range(1.2, 2.2) * (if big { 1.15 } else { 0.8 }),
                r.pick(&self.sm),
                r.range(2.8, 4.6) * (if big { 1.15 } else { 0.9 }),
                if big { r.range(0.0, 0.3) } else { r.range(0.0, 0.1) },
                if big { PF::BIG } else { 0 },
            );
        }
    }
    fn sparks(&mut self, n: usize, up: f64, spread: f64) {
        let r = &self.r;
        for _ in 0..n {
            let a = -PI / 2.0 + r.range(-spread, spread);
            let sp = r.range(0.5, 1.0) * up;
            self.ps.spawn(P::SPARK, r.range(-0.5, 0.5) * self.rxw, -1.0, js::cos(a) * sp, js::sin(a) * sp, r.range(0.35, 0.8), WHITE, 1.0, 0.0, 0);
        }
    }
    fn draw_swirl(&self, p: &mut Painter, near: bool) {
        let rx = radius(self.t, self.rxw);
        let c = &self.c;
        for s in &self.swirl {
            for j in 0..3 {
                let fj = j as f64;
                let a = s.a - fj * 0.08 * (1.4 / js::max(0.3, s.r));
                let x = js::cos(a) * s.r * rx;
                let y = js::sin(a) * s.r * rx * SY;
                if (js::sin(a) >= 0.0) != near {
                    continue;
                }
                p.dot(x, y - 0.5, if j != 0 { c[5] } else { s.c }, if j != 0 { 0.9 - fj * 0.3 } else { 1.0 });
                if j == 0 {
                    p.glow(x, y, 3.0, c[5], 0.35);
                }
            }
        }
    }
}

impl Sim for Portal {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let rxw = self.rxw;
        let shutting = t > SHUT && t < POP;
        if (t < OPEN + 0.15 || shutting) && self.r.chance(0.55) {
            let (c, r) = (&self.c, &self.r);
            let s = r.sign();
            let d = r.range(rxw * 1.3, rxw * 2.4);
            let tt = r.range(0.18, 0.3);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            self.ps.spawn(P::STREAK, s * d, -r.range(0.0, 3.0), -s * v, r.range(-2.0, 2.0), tt, if r.chance(0.5) { c[6] } else { c[5] }, 1.0, 0.0, 0);
        }
        if t > 0.1 && t < POP - 0.1 && self.r.chance(if shutting { 0.85 } else if t < BURST { 0.55 } else { 0.1 }) {
            self.pull();
        }
        if t < POP && t > 0.12 && self.r.chance(if shutting { 0.5 } else { 0.25 }) {
            let r0 = self.r.range(1.1, 1.5);
            self.add_swirl(r0);
        }
        if self.once(0, OPEN * 0.7) {
            let (c, r) = (&self.c, &self.r);
            self.lights.add(0.0, -8.0, 50.0, c[4], 0.75, 0.45);
            self.rings.push(Ring { t0: t, life: 0.42, r0: rxw * 0.8, r1: rxw * 1.9, th: 2.5, hot: true });
            for _ in 0..8 {
                self.ps.spawn(P::DUST, r.sign() * r.range(0.7, 1.1) * rxw, -1.0, r.sign() * r.range(10.0, 45.0), -r.range(4.0, 14.0), r.range(0.4, 0.7), self.dust, r.range(1.5, 3.0), 0.0, 0);
            }
        }
        if self.once(1, BELCH[0]) {
            self.puff(self.k.belch, false, 34.0);
            self.sparks(8, 210.0, 0.55);
            self.lights.add(0.0, -6.0, 44.0, self.c[4], 0.6, 0.3);
        }
        if self.once(2, BELCH[1]) {
            self.puff(self.k.belch + 2, false, 40.0);
            self.sparks(12, 240.0, 0.6);
            self.lights.add(0.0, -6.0, 48.0, self.c[4], 0.65, 0.3);
        }
        if self.once(3, BURST) {
            self.lights.add(0.0, -26.0, 74.0, self.c[4], 1.0, 0.75);
            self.lights.add(0.0, -10.0, 40.0, WHITE, 0.85, 0.14);
            self.rings.push(Ring { t0: t, life: 0.55, r0: rxw * 1.0, r1: rxw * 2.5, th: 3.5, hot: true });
            self.rings.push(Ring { t0: t + 0.06, life: 0.45, r0: rxw * 0.8, r1: rxw * 1.8, th: 2.0, hot: false });
            self.puff(self.k.burst_smoke, true, 70.0);
            self.sparks(self.k.burst_sparks, 400.0, 0.8);
            let (c, r) = (&self.c, &self.r);
            let nw = self.k.wisps;
            for i in 0..nw {
                let a = -PI / 2.0 + (i as f64 - (nw as f64 - 1.0) / 2.0) * 0.27 + r.range(-0.08, 0.08);
                let sp = r.range(185.0, 235.0);
                let x = r.range(-4.0, 4.0);
                let life = r.range(0.75, 1.0);
                let ph = r.range(0.0, TAU);
                self.wisps.push(Wisp { x, y: -2.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp, life, max: 1.0, tr: Vec::new(), acc: 0.0, ph });
            }
            for _ in 0..self.k.rocks {
                self.rocks.add(Bit {
                    kind: B::CHUNK,
                    x: r.sign() * r.range(0.75, 1.05) * rxw,
                    y: -1.0,
                    vx: r.range(-100.0, 100.0),
                    vy: -r.range(150.0, 280.0),
                    g: 1.0,
                    drag: 0.4,
                    bounce: 0.3,
                    life: r.range(1.3, 1.9),
                    a: r.range(0.0, TAU),
                    va: r.range(-14.0, 14.0),
                    s: r.range(1.0, 2.4),
                    ramp: Some(self.stone.clone()),
                    ..Bit::default()
                });
                self.dusted.push(false);
            }
            for _ in 0..self.k.stars {
                self.ps.spawn(P::STAR, r.range(-0.8, 0.8) * rxw, -r.range(4.0, 34.0), r.range(-30.0, 30.0), -r.range(10.0, 60.0), r.range(0.5, 1.1), r.pick(&[WHITE, c[6], c[5]]), r.range(0.8, 2.0), 0.0, 0);
            }
        }
        if t > OPEN && t < SHUT && self.r.chance(self.k.drift) {
            self.puff(1, false, 22.0);
        }
        if t > OPEN && t < SHUT + 0.1 && self.r.chance(0.06) {
            self.sparks(1, 160.0, 0.4);
        }
        if self.once(4, POP) {
            let (c, r) = (&self.c, &self.r);
            self.lights.add(0.0, -4.0, 50.0, c[4], 0.95, 0.5);
            self.lights.add(0.0, -2.0, 28.0, WHITE, 0.9, 0.12);
            self.rings.push(Ring { t0: t, life: 0.35, r0: 2.0, r1: rxw * 1.9, th: 2.5, hot: true });
            for _ in 0..18 {
                let a = r.range(-PI, 0.0);
                let sp = r.range(90.0, 270.0);
                self.ps.spawn(P::SPARK, 0.0, -1.0, js::cos(a) * sp, js::sin(a) * sp * 0.8, r.range(0.25, 0.6), WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..9 {
                let a = r.range(0.0, TAU);
                let sp = r.range(30.0, 95.0);
                self.ps.spawn(P::STAR, 0.0, -2.0, js::cos(a) * sp, js::sin(a) * sp * 0.5 - 20.0, r.range(0.4, 0.9), r.pick(&[WHITE, c[6]]), r.range(0.8, 1.8), 0.0, 0);
            }
            for _ in 0..6 {
                self.ps.spawn(P::SMOKE, r.range(-6.0, 6.0), -r.range(1.0, 4.0), r.range(-34.0, 34.0), -r.range(10.0, 30.0), r.range(0.8, 1.3), self.sm[2], r.range(2.5, 4.5), 0.0, 0);
            }
            for _ in 0..14 {
                self.ps.spawn(P::STAR, r.range(-1.0, 1.0) * rxw * 0.9, -r.range(0.5, 2.0), r.range(-4.0, 4.0), -r.range(0.0, 4.0), r.range(0.6, 1.4), r.pick(&[c[6], c[5], c[5]]), r.range(0.4, 0.9), r.range(0.0, 0.25), 0);
            }
        }
        let mut i = self.swirl.len();
        while i > 0 {
            i -= 1;
            let s = &mut self.swirl[i];
            let k = if shutting { 2.4 } else { 1.0 };
            s.a += s.w * k * dt * (1.4 / js::max(0.3, s.r));
            s.r -= s.inw * k * dt;
            if s.r < 0.25 || t > POP {
                self.swirl.remove(i);
            }
        }
        let (c, r, sm) = (&self.c, &self.r, &self.sm);
        let ps = &mut self.ps;
        let mut i = self.wisps.len();
        while i > 0 {
            i -= 1;
            let w = &mut self.wisps[i];
            w.tr.insert(0, [w.x, w.y]);
            if w.tr.len() > 12 {
                w.tr.pop();
            }
            w.life -= dt;
            if w.life <= 0.0 || (w.vy > 0.0 && w.y > -2.0) {
                for _ in 0..8 {
                    let a = r.range(0.0, TAU);
                    let sp = r.range(30.0, 120.0);
                    ps.spawn(P::SPARK, w.x, w.y, js::cos(a) * sp + w.vx * 0.2, js::sin(a) * sp + w.vy * 0.2, r.range(0.2, 0.5), WHITE, 1.0, 0.0, 0);
                }
                ps.spawn(P::STAR, w.x, w.y, 0.0, -6.0, 0.45, WHITE, 2.4, 0.0, 0);
                self.lights.add(w.x, w.y, 24.0, c[5], 0.65, 0.25);
                self.wisps.remove(i);
                continue;
            }
            w.vy += 360.0 * dt;
            w.vx += js::sin((w.max - w.life) * 16.0 + w.ph) * 160.0 * dt;
            w.vx -= w.vx * 1.1 * dt;
            w.vy -= w.vy * 1.1 * dt;
            w.x += w.vx * dt;
            w.y += w.vy * dt;
            w.acc += dt;
            while w.acc > 0.03 {
                ps.spawn(P::SMOKE, w.x, w.y, w.vx * 0.05, w.vy * 0.05 - 4.0, r.range(0.6, 1.0), sm[0], r.range(1.5, 2.4), 0.0, 0);
                w.acc -= 0.03;
            }
            if r.chance(0.3) {
                ps.spawn(P::MOTE, w.x, w.y, -w.vx * 0.2 + r.range(-15.0, 15.0), -w.vy * 0.2 + r.range(-15.0, 15.0), r.range(0.2, 0.4), c[6], 0.6, 0.0, 0);
            }
        }
        let mut i = self.rings.len();
        while i > 0 {
            i -= 1;
            if t - self.rings[i].t0 > self.rings[i].life {
                self.rings.remove(i);
            }
        }
        // Bits.update drops exactly the bits whose life runs out this step: keep the per-rock `dusted` flags in step
        let mut k = 0;
        let lives: Vec<bool> = self.rocks.list.iter().map(|b| b.life - dt > 0.0).collect();
        self.dusted.retain(|_| {
            k += 1;
            lives[k - 1]
        });
        self.rocks.update(dt);
        for (b, d) in self.rocks.list.iter().zip(self.dusted.iter_mut()) {
            if b.rest && !*d {
                *d = true;
                for _ in 0..2 {
                    ps.spawn(P::DUST, b.x + r.range(-1.5, 1.5), -0.5, r.sign() * r.range(6.0, 30.0), -r.range(2.0, 12.0), r.range(0.3, 0.6), self.dust, r.range(1.2, 2.4), 0.0, 0);
                }
            }
        }
        ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c, rxw) = (self.t, &self.c, self.rxw);
        let rx = radius(t, rxw);
        let spin = spin_at(t);
        let heat = 0.85 + 0.15 * js::sin(t * 7.0) + 0.6 * js::exp(-js::pow(t - BURST, 2.0) / 0.01);
        if t < POP {
            p.glow(0.0, -4.0, rx * 1.8 + 10.0, c[4], 0.32 * clamp01(rx / rxw));
            p.glow_line(0.0, -2.0, 0.0, -44.0, rx * 0.7 + 6.0, c[4], 0.16 * clamp01(rx / rxw));
        }
        if t < OPEN * 0.6 {
            let k = t / (OPEN * 0.6);
            let l = rxw * 1.1 * ease::out_cubic(k);
            p.line(-l, 0.0, l, 0.0, |u: f64| if (u - 0.5).abs() < 0.3 { WHITE } else { c[6] }, 1.0);
            p.glow_line(-l, 0.0, l, 0.0, 7.0, c[5], 0.6);
        }
        if t > OPEN * 0.35 && t < POP {
            hole(p, c, self.void, rx, spin, heat + 0.4 * smooth(SHUT, POP, t), 2.3 + 2.6 * smooth(SHUT, POP - 0.05, t));
            lip(p, c, rx, spin, heat, false);
        }
        for rg in &self.rings {
            ring(p, c, rg, t, false);
        }
        self.draw_swirl(p, false);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c, rxw) = (self.t, &self.c, self.rxw);
        let rx = radius(t, rxw);
        let spin = spin_at(t);
        let heat = 0.85 + 0.15 * js::sin(t * 7.0) + 0.6 * js::exp(-js::pow(t - BURST, 2.0) / 0.01);
        if t > OPEN * 0.35 && t < POP {
            lip(p, c, rx, spin, heat, true);
        }
        for rg in &self.rings {
            ring(p, c, rg, t, true);
        }
        self.draw_swirl(p, true);
        let b = t - BURST;
        if b > 0.0 && b < 0.45 {
            let k = b / 0.45;
            let top = -84.0 * ease::out_expo(clamp01(b / 0.14));
            let bot = -1.0 - 60.0 * ease::in_quad(k);
            let w0 = rxw * 0.55 * (1.0 - k * 0.8);
            p.shade(-w0 - 1.0, top, w0 + 1.0, bot, |x, y, out| {
                let u = (y - bot) / (top - bot);
                let half = w0 * js::pow(1.0 - u, 0.8) * (0.85 + 0.15 * js::sin(y * 0.7 + t * 40.0));
                let d = x.abs() / js::max(0.5, half);
                if d > 1.0 {
                    return 0;
                }
                out.c = if d < 0.35 {
                    WHITE
                } else if d < 0.7 {
                    c[6]
                } else {
                    c[5]
                };
                0
            });
            p.glow_line(0.0, bot, 0.0, top, w0 + 12.0, c[5], 0.55 * (1.0 - k));
            if b < 0.14 {
                flare(p, 0.0, -4.0, 36.0 * (1.0 - b / 0.14), 1.0 - b / 0.14, c);
            }
        }
        let q = t - POP;
        if q > -0.08 && q < 0.25 {
            sparkle(p, 0.0, -1.0, js::round((if q < 0.0 { 4.0 } else { 12.0 }) * (1.0 - clamp01(q / 0.25))), WHITE, c[5], 0.7 * (1.0 - clamp01(q / 0.25)));
        }
        self.rocks.draw(p);
        for w in &self.wisps {
            let k = w.life / w.max;
            let n = w.tr.len();
            for i in 1..n {
                let [x0, y0] = w.tr[i - 1];
                let [x1, y1] = w.tr[i];
                let u = i as f64 / n as f64;
                p.line(x0, y0, x1, y1, if u < 0.25 { WHITE } else if u < 0.55 { c[6] } else { c[4] }, 1.15 - u);
                if u < 0.35 {
                    p.line(x0 + 1.0, y0, x1 + 1.0, y1, c[5], 1.0);
                }
            }
            p.circle(w.x, w.y, 2.0, c[5], 1.0);
            p.circle(w.x, w.y, 1.2, c[6], 1.0);
            p.px(w.x, w.y, WHITE);
            p.glow(w.x, w.y, 12.0, c[5], 0.5 * k + 0.2);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
