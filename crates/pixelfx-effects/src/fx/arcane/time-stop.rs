// The cracks walking out from a point and the burst into tumbling shards, glints and light are adapted from
// Sprite Fusion's open-source ice shatter (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::js;
use pixelfx::core::*;

const CY: f64 = -42.0;
const RC: f64 = 26.0;
const OPEN: f64 = 0.3;
const FREEZE: f64 = 1.75;
const CRACK: f64 = 2.2;
const SHATTER: f64 = 2.42;
// the second hand ticks, each wait longer than the last, until time stops
const TICKS: [f64; 8] = [0.36, 0.46, 0.57, 0.7, 0.85, 1.03, 1.24, 1.49];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Time stop",
        desc: "A clock face springs open, ticks slower and slower, freezes drained of colour, cracks, then shatters into falling shards.",
        tags: &["arcane", "time", "clock", "freeze", "stop", "shatter", "magic", "one-shot"],
        size: [196.0, 136.0],
        origin: [98.0, 118.0],
        duration: 3.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "seed": 14 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// how far the hand has gone: a snap with a little overshoot at each tick
fn hand(t: f64) -> f64 {
    let mut a = 0.0;
    for tk in TICKS {
        if t > tk {
            a += ease::out_back_s(clamp((t - tk) / 0.07, 0.0, 1.0), 3.0);
        }
    }
    -PI / 2.0 + a * (TAU / 12.0)
}
// how fast time flows: full speed, slowing to nothing at the freeze
fn flow(t: f64) -> f64 {
    if t < OPEN {
        1.0
    } else {
        js::pow(js::max(0.0, 1.0 - (t - OPEN) / (FREEZE - OPEN)), 1.6)
    }
}
// the motes' clock: time itself, slowing down (integrated flow)
fn clock_time(t: f64) -> f64 {
    let mut s = 0.0;
    let mut u = 0.0;
    let end = js::min(t, FREEZE);
    while u < end {
        s += flow(u) / 120.0;
        u += 1.0 / 120.0;
    }
    s
}

struct Mote {
    a: f64,
    r: f64,
    w: f64,
    tilt: f64,
    c: u32,
}

struct TimeStop {
    c: Vec<u32>,
    g: Vec<u32>,
    r: Rng,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    motes: Vec<Mote>,
    ix: f64,
    iy: f64,
    cracks: Vec<Vec<[f64; 2]>>,
    t: f64,
    tc: f64,
    ticked: usize,
    shattered: bool,
    frozen: bool,
}

// cracks: jagged walks out from a point on the face
#[allow(clippy::too_many_arguments)]
fn walk(r: &Rng, cracks: &mut Vec<Vec<[f64; 2]>>, mut x: f64, mut y: f64, mut a: f64, len: f64, depth: f64) {
    let mut pts = vec![[x, y]];
    let mut s = 0.0;
    while s < len {
        a += r.range(-0.55, 0.55);
        x += js::cos(a) * r.range(1.6, 2.6);
        y += js::sin(a) * r.range(1.6, 2.6);
        if js::hypot(x, y) > RC - 0.5 {
            break;
        }
        pts.push([x, y]);
        if depth < 1.0 && pts.len() > 3 && r.chance(0.14) {
            let sg = r.sign();
            walk(r, cracks, x, y, a + sg * r.range(0.6, 1.1), len / 2.0, depth + 1.0);
        }
        s += 1.0;
    }
    cracks.push(pts);
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    // the drained ramp: each step's own lightness, cold grey
    let g: Vec<u32> = c
        .iter()
        .map(|&col| {
            let l = luma(col) * 255.0;
            rgb(l * 0.92, l * 0.96, js::min(255.0, l * 1.06))
        })
        .collect();
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
        ..Default::default()
    });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let motes = (0..14)
        .map(|i| {
            let a = r.range(0.0, TAU);
            let rr = RC + r.range(5.0, 14.0);
            let w = r.range(1.4, 2.6) * (if i % 2 != 0 { 1.0 } else { -1.0 });
            let tilt = r.range(-0.5, 0.5);
            let col = r.pick(&[WHITE, c[6], c[5]]);
            Mote { a, r: rr, w, tilt, c: col }
        })
        .collect();
    let ix = r.range(-6.0, 6.0);
    let iy = r.range(-6.0, 6.0);
    let mut cracks = Vec::new();
    for i in 0..7 {
        let a = (i as f64 / 7.0) * TAU + r.range(-0.3, 0.3);
        walk(&r, &mut cracks, ix, iy, a, 16.0, 0.0);
    }
    Box::new(TimeStop { c, g, r, ps, bits, lights: Lights::new(), motes, ix, iy, cracks, t: 0.0, tc: 0.0, ticked: 0, shattered: false, frozen: false })
}

impl TimeStop {
    // the face, in ramp K: glass, rims, ticks and dots, hands, hub
    fn face(&self, p: &mut Painter, k: &[u32], s: f64, cracked: f64) {
        let t = self.t;
        let cy = CY;
        let r = RC * s;
        if r < 1.0 {
            return;
        }
        p.disc(0.0, cy, r, k[1], |d: f64, _: f64| 0.3 + 0.35 * d * d);
        p.ring(0.0, cy, r + 0.5, 1.0, k[6], 1.0);
        p.ring(0.0, cy, r - 1.5, 1.0, k[4], 1.0);
        p.ring(0.0, cy, r + 2.0, 1.0, k[3], 0.6);
        // minute dots and hour ticks; the quarters long and bright
        for i in 0..60 {
            let a = (i as f64 / 60.0) * TAU;
            if i % 5 != 0 {
                p.dot(js::cos(a) * (r - 3.5), cy + js::sin(a) * (r - 3.5), k[4], 0.8);
            } else {
                let q = i % 15 == 0;
                let r0 = r - if q { 8.0 } else { 6.5 };
                p.line(js::cos(a) * r0, cy + js::sin(a) * r0, js::cos(a) * (r - 3.0), cy + js::sin(a) * (r - 3.0), if q { k[7] } else { k[6] }, 1.0);
            }
        }
        p.ring(0.0, cy, r * 0.3, 1.0, k[4], 0.8);
        // the hour hand, then the second hand with its tail, then the hub
        let ha = -PI / 2.0 + (hand(t) + PI / 2.0) / 12.0 + 0.9;
        let sa = hand(t) + if self.frozen { js::sin(t * 70.0) * 0.012 } else { 0.0 };
        let (k4, k6, k7) = (k[4], k[6], k[7]);
        p.beam(0.0, cy, js::cos(ha) * r * 0.48, cy + js::sin(ha) * r * 0.48, 2.6, |_u: f64, v: f64| if v < 0.5 { k6 } else { k4 }, 1.0);
        p.line(-js::cos(sa) * 5.0, cy - js::sin(sa) * 5.0, js::cos(sa) * (r - 4.0), cy + js::sin(sa) * (r - 4.0), |u: f64| if u > 0.75 { k7 } else { k6 }, 1.0);
        p.line(-js::cos(sa) * 5.0 + 0.5, cy - js::sin(sa) * 5.0, -js::cos(sa) * 2.0, cy - js::sin(sa) * 2.0, k[5], 1.0);
        p.circle(0.0, cy, 2.2, k[5], 1.0);
        p.circle(0.0, cy, 1.2, k[7], 1.0);
        if cracked > 0.0 {
            for pts in &self.cracks {
                let n = (pts.len() as f64 * cracked).floor();
                let mut i = 0.0;
                while i < n {
                    let [x, y] = pts[i as usize];
                    let fresh = i > n - 3.0 && cracked < 1.0;
                    p.px(x, cy + y, if fresh { WHITE } else { k[7] });
                    if !fresh {
                        p.px(x, cy + y - 1.0, k[2]);
                    }
                    i += 1.0;
                }
            }
        }
    }

    // a mote circling the clock on a tilted orbit, slowing with time; drained and still once it stops
    fn draw_mote(&self, p: &mut Painter, m: &Mote, back: bool) {
        let (c, g, t) = (&self.c, &self.g, self.t);
        let a = m.a + m.w * self.tc;
        let z = js::sin(a);
        if (z < 0.0) != back {
            return;
        }
        let x = js::cos(a) * m.r;
        let y = CY + js::cos(a) * m.r * m.tilt + z * m.r * 0.3;
        let cold = t >= FREEZE;
        let v = flow(t) * m.w;
        let col = if cold { g[6] } else { m.c };
        p.dot(x, y, col, if back { 0.6 } else { 1.0 });
        // a tail while it still moves
        if v.abs() > 0.2 {
            for k in 1..=3 {
                let kf = k as f64;
                let b = a - js::sign(m.w) * kf * 0.05 * js::min(1.0, v.abs());
                p.dot(js::cos(b) * m.r, CY + js::cos(b) * m.r * m.tilt + js::sin(b) * m.r * 0.3, if k < 2 { c[5] } else { c[4] }, (if back { 0.5 } else { 0.9 }) * (1.0 - kf / 4.0));
            }
        }
        if !back {
            p.glow(x, y, 5.0, if cold { g[6] } else { c[6] }, 0.3);
        }
    }
}

impl Sim for TimeStop {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        self.tc = clock_time(t);
        let (c, g, r) = (&self.c, &self.g, &self.r);
        // each tick sends a ripple and a spark off the hand's tip
        while self.ticked < TICKS.len() && t >= TICKS[self.ticked] {
            self.ticked += 1;
            let a = hand(t + 0.1);
            self.lights.add(js::cos(a) * (RC - 4.0), CY + js::sin(a) * (RC - 4.0), 22.0, c[6], 0.6, 0.12);
            for _ in 0..3 {
                let vx = js::cos(a) * 30.0 + r.range(-15.0, 15.0);
                let vy = js::sin(a) * 30.0 + r.range(-15.0, 15.0);
                let life = r.range(0.2, 0.4);
                let col = r.pick(&[WHITE, c[6]]);
                let size = r.range(0.7, 1.3);
                self.ps.spawn(P::STAR, js::cos(a) * (RC + 1.0), CY + js::sin(a) * (RC + 1.0), vx, vy, life, col, size, 0.0, 0);
            }
        }
        if !self.frozen && t >= FREEZE {
            self.frozen = true;
            self.lights.add(0.0, CY, 70.0, WHITE, 0.7, 0.2);
        }
        if !self.shattered && t >= SHATTER {
            self.shattered = true;
            self.lights.add(0.0, CY, 80.0, WHITE, 0.8, 0.16);
            self.lights.add(0.0, CY, 100.0, c[5], 0.6, 0.6);
            // the face bursts into shards and chunks, cold grey; colour sparks back into the world around them
            for _ in 0..64 {
                let a = r.range(0.0, TAU);
                let d = r.range(0.0, RC);
                let x = js::cos(a) * d;
                let y = CY + js::sin(a) * d;
                let sp = r.range(40.0, 140.0);
                let dx = x - self.ix;
                let dy = y - CY - self.iy;
                let l = js::hypot(dx, dy);
                let l = if l == 0.0 { 1.0 } else { l };
                let vx = (dx / l) * sp + r.range(-25.0, 25.0);
                let vy = (dy / l) * sp * 0.7 - r.range(40.0, 120.0);
                let life = r.range(0.8, 1.15);
                let an = r.range(0.0, TAU);
                let va = r.range(-22.0, 22.0);
                let s = r.range(1.5, 3.6);
                let col = r.pick(&[g[7], g[6], g[6], g[5]]);
                self.bits.add(Bit { kind: B::SHARD, x, y, vx, vy, g: 0.9, drag: 0.5, bounce: 0.25, life, a: an, va, s, c: col, ..Bit::default() });
            }
            for _ in 0..10 {
                let a = r.range(0.0, TAU);
                let sp = r.range(40.0, 110.0);
                let vy = js::sin(a) * sp * 0.6 - r.range(60.0, 130.0);
                let life = r.range(0.9, 1.15);
                let an = r.range(0.0, TAU);
                let va = r.range(-14.0, 14.0);
                let s = r.range(1.6, 3.0);
                self.bits.add(Bit {
                    kind: B::CHUNK,
                    x: js::cos(a) * RC * 0.6,
                    y: CY + js::sin(a) * RC * 0.6,
                    vx: js::cos(a) * sp,
                    vy,
                    g: 1.0,
                    drag: 0.4,
                    bounce: 0.3,
                    life,
                    a: an,
                    va,
                    s,
                    ramp: Some(vec![g[1], g[3], g[4], g[6], g[7]]),
                    ..Bit::default()
                });
            }
            for i in 0..26 {
                let a = r.range(0.0, TAU);
                let sp = r.range(30.0, 110.0);
                let life = r.range(0.4, 0.8);
                let col = r.pick(&[WHITE, c[6], c[5]]);
                let size = r.range(0.8, 1.8);
                self.ps.spawn(if i % 2 != 0 { P::STAR } else { P::MOTE }, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..18 {
                let a = r.range(0.0, TAU);
                let sp = r.range(90.0, 200.0);
                let life = r.range(0.2, 0.45);
                self.ps.spawn(P::SPARK, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            // the stopped time it held lifts away as a cold vapour
            for _ in 0..12 {
                let a = r.range(0.0, TAU);
                let d = r.range(0.0, RC * 0.8);
                let vx = js::cos(a) * r.range(10.0, 40.0);
                let vy = js::sin(a) * r.range(10.0, 30.0) - r.range(5.0, 20.0);
                let life = r.range(0.6, 1.0);
                let col = if r.chance(0.5) { g[5] } else { c[4] };
                let size = r.range(3.0, 6.0);
                self.ps.spawn(P::VAPOUR, js::cos(a) * d, CY + js::sin(a) * d, vx, vy, life, col, size, 0.0, 0);
            }
        }
        self.bits.update(dt);
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, t) = (&self.c, &self.g, self.t);
        // the floor lit beneath the clock while it stands
        let k = smooth(0.0, OPEN, t) * (1.0 - smooth(SHATTER, SHATTER + 0.5, t));
        let cold = t >= FREEZE;
        if k > 0.0 {
            p.glow(0.0, -1.0, 40.0, if cold { g[5] } else { c[4] }, 0.25 * k);
        }
        // the motes behind the face
        if t < SHATTER {
            for m in &self.motes {
                self.draw_mote(p, m, true);
            }
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, t) = (&self.c, &self.g, self.t);
        let cold = t >= FREEZE;
        let s = if t < OPEN { ease::out_back_s(t / OPEN, 2.6) } else { 1.0 };
        if t < SHATTER {
            // white for a beat as it freezes, then cold grey; white again in the moment it bursts
            let white = (FREEZE..FREEZE + 0.06).contains(&t) || t >= SHATTER - 0.05;
            let whites = vec![WHITE; g.len()];
            let k: &[u32] = if white { &whites } else if cold { g } else { c };
            self.face(p, k, s, clamp((t - CRACK) / 0.18, 0.0, 1.0));
            p.glow(0.0, CY, RC * 1.9, if cold { g[5] } else { c[4] }, 0.32 * s);
            p.glow_ring(0.0, CY, RC, 7.0, if cold { g[6] } else { c[5] }, 0.28 * s);
            for m in &self.motes {
                self.draw_mote(p, m, false);
            }
        }
        // springing open: a ring thrown out and a flare
        if t < 0.35 {
            let q = t / 0.35;
            p.ring(0.0, CY, RC * (0.4 + 1.2 * ease::out_cubic(q)), js::max(1.0, 3.0 * (1.0 - q)), if q < 0.3 { WHITE } else { c[6] }, 1.2 - q);
            if q < 0.5 {
                flare(p, 0.0, CY, 26.0 * (1.0 - q * 2.0) + 2.0, 1.0 - q * 2.0, c);
            }
        }
        // a ripple of time off each tick, on the clock's own slowing time
        if t < SHATTER {
            for tk in TICKS {
                if t < tk {
                    continue;
                }
                let q = (self.tc - clock_time(tk)) / 0.32;
                if q >= 1.0 {
                    continue;
                }
                p.ring(0.0, CY, RC + 3.0 + 24.0 * ease::out_cubic(q), 1.0, if cold { g[5] } else { c[5] }, (if cold { 0.6 } else { 0.8 }) * js::pow(1.0 - q, 1.6));
            }
        }
        if (SHATTER..SHATTER + 0.2).contains(&t) {
            let q = (t - SHATTER) / 0.2;
            flare(p, 0.0, CY, 34.0 * (1.0 - q) + 2.0, 1.0 - q, c);
            p.ring(0.0, CY, RC + 30.0 * ease::out_cubic(q), js::max(1.0, 3.0 * (1.0 - q)), WHITE, 1.2 - q);
        }
        self.bits.draw(p);
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
