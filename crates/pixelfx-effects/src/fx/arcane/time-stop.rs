// The cracks walking out from a point and the burst into tumbling shards, glints and light are adapted from
// Sprite Fusion's open-source ice shatter (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::bounds::{bits, dust, ellipse_reach, glow_reach, halo_reach, mote, reach, shard, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const CY: f64 = -42.0;
const OPEN: f64 = 0.3;
const FREEZE: f64 = 1.75;
const CRACK: f64 = 2.2;
const SHATTER: f64 = 2.42;
// the second hand ticks, each wait longer than the last, until time stops
const TICKS: [f64; 8] = [0.36, 0.46, 0.57, 0.7, 0.85, 1.03, 1.24, 1.49];

// what reaches: the face springing open (its overshoot), the pool of light on the floor (radius, strength), the rings
// and flares it throws, the tick stars and ripples, the motes orbiting (outside the face, tilt, flattening), and what
// the shatter throws: shards and chunks (speed, spread, rise, flattening, life, size; gravity, drag, bounce), stars,
// sparks and vapour; the pixels of each light source that can sit within one block of the halo's cells: the clock's
// rings, ticks and hands, and the shatter's flare, ring, stars and sparks
const OVERSHOOT: f64 = 2.6;
const CLOCK_PX: f64 = 800.0;
const SHATTER_PX: f64 = 600.0;
const FLOOR_GLOW: (f64, f64) = (40.0, 0.25);
const OPEN_RING: (f64, f64) = (0.4, 1.2);
const RING_THICK: f64 = 3.0;
const OPEN_FLARE: f64 = 26.0;
const SHATTER_FLARE: f64 = 34.0;
const SHATTER_RING: f64 = 30.0;
const RIPPLE: (f64, f64) = (3.0, 24.0);
const ORBIT: [f64; 2] = [5.0, 14.0];
const ORBIT_TILT: f64 = 0.5;
const ORBIT_FLAT: f64 = 0.3;
const TICK_V: f64 = 30.0;
const TICK_JIT: f64 = 15.0;
const TICK_LIFE: f64 = 0.4;
const TICK_SIZE: f64 = 1.3;
const SHARD_V: [f64; 2] = [40.0, 140.0];
const SHARD_SPREAD: f64 = 25.0;
const SHARD_RISE: [f64; 2] = [40.0, 120.0];
const SHARD_FLAT: f64 = 0.7;
const SHARD_LIFE: f64 = 1.15;
const SHARD_S: f64 = 3.6;
const SHARD_PHYS: (f64, f64, f64) = (0.9, 0.5, 0.25);
const CHUNK_FROM: f64 = 0.6;
const CHUNK_V: [f64; 2] = [40.0, 110.0];
const CHUNK_FLAT: f64 = 0.6;
const CHUNK_RISE: [f64; 2] = [60.0, 130.0];
const CHUNK_LIFE: f64 = 1.15;
const CHUNK_S: f64 = 3.0;
const CHUNK_PHYS: (f64, f64, f64) = (1.0, 0.4, 0.3);
const STAR_V: [f64; 2] = [30.0, 110.0];
const STAR_LIFE: f64 = 0.8;
const STAR_SIZE: f64 = 1.8;
const SPARK_V: [f64; 2] = [90.0, 200.0];
const SPARK_LIFE: f64 = 0.45;
const VAPOUR_FROM: f64 = 0.8;
const VAPOUR_VX: [f64; 2] = [10.0, 40.0];
const VAPOUR_VY: [f64; 2] = [10.0, 30.0];
const VAPOUR_LIFT: [f64; 2] = [5.0, 20.0];
const VAPOUR_LIFE: f64 = 1.0;
const VAPOUR_SIZE: f64 = 6.0;

// the face at the top of its overshoot, the rings, flares and ripples round it, the motes orbiting it and everything
// the ticks and the shatter throw (shards and chunks fall to the floor; the rest are scanned as free flyers), and the
// pool of light on the floor, which has no source drawn there: it stays a glow, at the clock's strength
fn extent(o: &Opts) -> Extent {
    let rc = o.num("size");
    let s = (0..=200).map(|i| ease::out_back_s(i as f64 / 200.0, OVERSHOOT)).fold(1.0, f64::max);
    let mut clock = reach(0.0, CY, (rc * s + 2.0).max(rc * (OPEN_RING.0 + OPEN_RING.1)).max(OPEN_FLARE + 2.0));
    let mut shatter = reach(0.0, CY, (SHATTER_FLARE + 2.0).max(rc + SHATTER_RING));
    let mut e = glow_reach(0.0, -1.0, FLOOR_GLOW.0, FLOOR_GLOW.1 * o.num("clock_glow"));
    e = e.union(reach(0.0, CY, rc + RIPPLE.0 + RIPPLE.1));
    if o.num("motes") > 0.0 {
        let r = rc + ORBIT[1];
        clock = clock.union(ellipse_reach(0.0, CY, r, r * js::hypot(ORBIT_TILT, ORBIT_FLAT)).grow(1.0));
    }
    let ring = rc + 1.0;
    let v = TICK_V + TICK_JIT;
    clock = clock.union(twinkle(&Fly::at(0.0, CY, TICK_LIFE).x(-ring, ring).y(-ring, ring).speed([-v, v], [-v, v]), TICK_SIZE));
    if o.num("shards") > 0.0 {
        let (vx, up) = (SHARD_V[1] + SHARD_SPREAD, SHARD_V[1] * SHARD_FLAT);
        let f = Fly::at(0.0, CY, SHARD_LIFE).x(-rc, rc).y(-rc, rc).speed([-vx, vx], [-(up + SHARD_RISE[1]), up - SHARD_RISE[0]]);
        e = e.union(shard(&f, SHARD_PHYS.0, SHARD_PHYS.1, SHARD_PHYS.2, SHARD_S));
    }
    if o.num("chunks") > 0.0 {
        let (from, up) = (rc * CHUNK_FROM, CHUNK_V[1] * CHUNK_FLAT);
        let f = Fly::at(0.0, CY, CHUNK_LIFE).x(-from, from).y(-from, from).speed([-CHUNK_V[1], CHUNK_V[1]], [-(up + CHUNK_RISE[1]), up - CHUNK_RISE[0]]);
        e = e.union(bits(B::CHUNK, &f, CHUNK_PHYS.0, CHUNK_PHYS.1, CHUNK_PHYS.2, CHUNK_S, 1.3 * CHUNK_S + 1.0));
    }
    if o.num("stars") > 0.0 {
        let f = Fly::at(0.0, CY, STAR_LIFE).polar([0.0, TAU], STAR_V);
        shatter = shatter.union(twinkle(&f, STAR_SIZE)).union(mote(&f, STAR_SIZE));
    }
    if o.num("sparks") > 0.0 {
        shatter = shatter.union(spark(&Fly::at(0.0, CY, SPARK_LIFE).polar([0.0, TAU], SPARK_V), 0.0));
    }
    if o.num("vapour") > 0.0 {
        let from = rc * VAPOUR_FROM;
        let f = Fly::at(0.0, CY, VAPOUR_LIFE).x(-from, from).y(-from, from).speed([-VAPOUR_VX[1], VAPOUR_VX[1]], [-(VAPOUR_VY[1] + VAPOUR_LIFT[1]), VAPOUR_VY[1] - VAPOUR_LIFT[0]]);
        e = e.union(dust(&f, VAPOUR_SIZE));
    }
    e = e.union(clock).union(shatter);
    e = e.union(halo_reach(clock, CLOCK_PX, o.num("clock_glow")));
    e.union(halo_reach(shatter, SHATTER_PX, o.num("shatter_glow")))
}

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Time stop",
        desc: "A clock face springs open, ticks slower and slower, freezes drained of colour, cracks, then shatters into falling shards.",
        tags: &["arcane", "time", "clock", "freeze", "stop", "shatter", "magic", "one-shot"],
        canvas: reach!(extent),
        duration: 3.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "size": 26, "motes": 14, "clock_glow": 1, "cracks": 7, "crack_length": 16, "shards": 64, "chunks": 10, "stars": 26, "sparks": 18, "vapour": 12, "shatter_glow": 1, "seed": 14 }"##,
        controls: &[
            Control { key: "size", label: "Clock size", group: "Clock", help: "Radius of the clock face.", kind: ControlKind::Num { min: 14.0, max: 34.0, step: 1.0 } },
            Control { key: "motes", label: "Orbiting motes", group: "Clock", help: "Motes circling the clock until time stops.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("clock_glow", "Clock"),
            Control { key: "cracks", label: "Cracks", group: "Cracks", help: "Cracks that walk out across the frozen face.", kind: ControlKind::Count { min: 1, max: 12 } },
            Control { key: "crack_length", label: "Crack length", group: "Cracks", help: "How far each crack runs.", kind: ControlKind::Num { min: 8.0, max: 28.0, step: 1.0 } },
            Control { key: "shards", label: "Shards", group: "Shatter", help: "Cold grey shards the face bursts into.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "chunks", label: "Chunks", group: "Shatter", help: "Heavier chunks that tumble down.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "stars", label: "Colour stars", group: "Shatter", help: "Stars and motes of colour flung back into the world.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "sparks", label: "Sparks", group: "Shatter", help: "Sparks flung out at the shatter.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "vapour", label: "Vapour", group: "Shatter", help: "Wisps of cold vapour that lift away.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("shatter_glow", "Shatter"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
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
    // the tick stars, and what the shatter flings
    ps: Particles,
    shatter_ps: Particles,
    // the glow of the clock and of the shatter
    glow: [f64; 2],
    bits: Bits,
    motes: Vec<Mote>,
    ix: f64,
    iy: f64,
    cracks: Vec<Vec<[f64; 2]>>,
    t: f64,
    tc: f64,
    ticked: usize,
    shattered: bool,
    frozen: bool,
    rc: f64,
    shards: usize,
    chunks: usize,
    stars: usize,
    sparks: usize,
    vapour: usize,
}

// cracks: jagged walks out from a point on the face
#[allow(clippy::too_many_arguments)]
fn walk(r: &Rng, cracks: &mut Vec<Vec<[f64; 2]>>, mut x: f64, mut y: f64, mut a: f64, len: f64, depth: f64, rc: f64) {
    let mut pts = vec![[x, y]];
    let mut s = 0.0;
    while s < len {
        a += r.range(-0.55, 0.55);
        x += js::cos(a) * r.range(1.6, 2.6);
        y += js::sin(a) * r.range(1.6, 2.6);
        if js::hypot(x, y) > rc - 0.5 {
            break;
        }
        pts.push([x, y]);
        if depth < 1.0 && pts.len() > 3 && r.chance(0.14) {
            let sg = r.sign();
            walk(r, cracks, x, y, a + sg * r.range(0.6, 1.1), len / 2.0, depth + 1.0, rc);
        }
        s += 1.0;
    }
    cracks.push(pts);
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let rc = o.num("size");
    // the drained ramp: each step's own lightness, cold grey
    let g: Vec<u32> = c
        .iter()
        .map(|&col| {
            let l = luma(col) * 255.0;
            rgb(l * 0.92, l * 0.96, js::min(255.0, l * 1.06))
        })
        .collect();
    let make = || {
        Particles::new(ParticlesOpts {
            rng: Some(r.clone()),
            ground: Some(Box::new(|_| 0.0)),
            sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
            ..Default::default()
        })
    };
    let (mut ps, mut shatter_ps) = (make(), make());
    let glow = [o.num("clock_glow"), o.num("shatter_glow")];
    ps.glow[P::STAR as usize] = glow[0];
    for k in [P::STAR, P::MOTE, P::SPARK] {
        shatter_ps.glow[k as usize] = glow[1];
    }
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let motes = (0..o.num("motes") as usize)
        .map(|i| {
            let a = r.range(0.0, TAU);
            let rr = rc + r.range(ORBIT[0], ORBIT[1]);
            let w = r.range(1.4, 2.6) * (if i % 2 != 0 { 1.0 } else { -1.0 });
            let tilt = r.range(-ORBIT_TILT, ORBIT_TILT);
            let col = r.pick(&[WHITE, c[6], c[5]]);
            Mote { a, r: rr, w, tilt, c: col }
        })
        .collect();
    let ix = r.range(-6.0, 6.0);
    let iy = r.range(-6.0, 6.0);
    let mut cracks = Vec::new();
    let nc = o.num("cracks") as usize;
    for i in 0..nc {
        let a = (i as f64 / nc as f64) * TAU + r.range(-0.3, 0.3);
        walk(&r, &mut cracks, ix, iy, a, o.num("crack_length"), 0.0, rc);
    }
    Box::new(TimeStop {
        c,
        g,
        r,
        ps,
        shatter_ps,
        glow,
        bits,
        motes,
        ix,
        iy,
        cracks,
        t: 0.0,
        tc: 0.0,
        ticked: 0,
        shattered: false,
        frozen: false,
        rc,
        shards: o.num("shards") as usize,
        chunks: o.num("chunks") as usize,
        stars: o.num("stars") as usize,
        sparks: o.num("sparks") as usize,
        vapour: o.num("vapour") as usize,
    })
}

impl TimeStop {
    // the face, in ramp K: glass, rims, ticks and dots, hands, hub
    fn face(&self, p: &mut Painter, k: &[u32], s: f64, cracked: f64) {
        let t = self.t;
        let cy = CY;
        let r = self.rc * s;
        if r < 1.0 {
            return;
        }
        // the dark glass doesn't shine
        p.glowing(0.0, |p| p.disc(0.0, cy, r, k[1], |d: f64, _: f64| 0.3 + 0.35 * d * d));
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
        let y = CY + js::cos(a) * m.r * m.tilt + z * m.r * ORBIT_FLAT;
        let cold = t >= FREEZE;
        let v = flow(t) * m.w;
        let col = if cold { g[6] } else { m.c };
        p.dot(x, y, col, if back { 0.6 } else { 1.0 });
        // a tail while it still moves
        if v.abs() > 0.2 {
            for k in 1..=3 {
                let kf = k as f64;
                let b = a - js::sign(m.w) * kf * 0.05 * js::min(1.0, v.abs());
                p.dot(js::cos(b) * m.r, CY + js::cos(b) * m.r * m.tilt + js::sin(b) * m.r * ORBIT_FLAT, if k < 2 { c[5] } else { c[4] }, (if back { 0.5 } else { 0.9 }) * (1.0 - kf / 4.0));
            }
        }
    }
}

impl Sim for TimeStop {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        self.tc = clock_time(t);
        let (c, g, r) = (&self.c, &self.g, &self.r);
        let (rc, shards, chunks, stars, sparks, vapour) = (self.rc, self.shards, self.chunks, self.stars, self.sparks, self.vapour);
        // each tick sends a ripple and a spark off the hand's tip
        while self.ticked < TICKS.len() && t >= TICKS[self.ticked] {
            self.ticked += 1;
            let a = hand(t + 0.1);
            for _ in 0..3 {
                let vx = js::cos(a) * TICK_V + r.range(-TICK_JIT, TICK_JIT);
                let vy = js::sin(a) * TICK_V + r.range(-TICK_JIT, TICK_JIT);
                let life = r.range(0.2, TICK_LIFE);
                let col = r.pick(&[WHITE, c[6]]);
                let size = r.range(0.7, TICK_SIZE);
                self.ps.spawn(P::STAR, js::cos(a) * (rc + 1.0), CY + js::sin(a) * (rc + 1.0), vx, vy, life, col, size, 0.0, 0);
            }
        }
        if !self.frozen && t >= FREEZE {
            self.frozen = true;
        }
        if !self.shattered && t >= SHATTER {
            self.shattered = true;
            // the face bursts into shards and chunks, cold grey; colour sparks back into the world around them
            for _ in 0..shards {
                let a = r.range(0.0, TAU);
                let d = r.range(0.0, rc);
                let x = js::cos(a) * d;
                let y = CY + js::sin(a) * d;
                let sp = r.range(SHARD_V[0], SHARD_V[1]);
                let dx = x - self.ix;
                let dy = y - CY - self.iy;
                let l = js::hypot(dx, dy);
                let l = if l == 0.0 { 1.0 } else { l };
                let vx = (dx / l) * sp + r.range(-SHARD_SPREAD, SHARD_SPREAD);
                let vy = (dy / l) * sp * SHARD_FLAT - r.range(SHARD_RISE[0], SHARD_RISE[1]);
                let life = r.range(0.8, SHARD_LIFE);
                let an = r.range(0.0, TAU);
                let va = r.range(-22.0, 22.0);
                let s = r.range(1.5, SHARD_S);
                let col = r.pick(&[g[7], g[6], g[6], g[5]]);
                self.bits.add(Bit { kind: B::SHARD, x, y, vx, vy, g: SHARD_PHYS.0, drag: SHARD_PHYS.1, bounce: SHARD_PHYS.2, life, a: an, va, s, c: col, ..Bit::default() });
            }
            for _ in 0..chunks {
                let a = r.range(0.0, TAU);
                let sp = r.range(CHUNK_V[0], CHUNK_V[1]);
                let vy = js::sin(a) * sp * CHUNK_FLAT - r.range(CHUNK_RISE[0], CHUNK_RISE[1]);
                let life = r.range(0.9, CHUNK_LIFE);
                let an = r.range(0.0, TAU);
                let va = r.range(-14.0, 14.0);
                let s = r.range(1.6, CHUNK_S);
                self.bits.add(Bit {
                    kind: B::CHUNK,
                    x: js::cos(a) * rc * CHUNK_FROM,
                    y: CY + js::sin(a) * rc * CHUNK_FROM,
                    vx: js::cos(a) * sp,
                    vy,
                    g: CHUNK_PHYS.0,
                    drag: CHUNK_PHYS.1,
                    bounce: CHUNK_PHYS.2,
                    life,
                    a: an,
                    va,
                    s,
                    ramp: Some(vec![g[1], g[3], g[4], g[6], g[7]]),
                    ..Bit::default()
                });
            }
            for i in 0..stars {
                let a = r.range(0.0, TAU);
                let sp = r.range(STAR_V[0], STAR_V[1]);
                let life = r.range(0.4, STAR_LIFE);
                let col = r.pick(&[WHITE, c[6], c[5]]);
                let size = r.range(0.8, STAR_SIZE);
                self.shatter_ps.spawn(if i % 2 != 0 { P::STAR } else { P::MOTE }, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..sparks {
                let a = r.range(0.0, TAU);
                let sp = r.range(SPARK_V[0], SPARK_V[1]);
                let life = r.range(0.2, SPARK_LIFE);
                self.shatter_ps.spawn(P::SPARK, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            // the stopped time it held lifts away as a cold vapour
            for _ in 0..vapour {
                let a = r.range(0.0, TAU);
                let d = r.range(0.0, rc * VAPOUR_FROM);
                let vx = js::cos(a) * r.range(VAPOUR_VX[0], VAPOUR_VX[1]);
                let vy = js::sin(a) * r.range(VAPOUR_VY[0], VAPOUR_VY[1]) - r.range(VAPOUR_LIFT[0], VAPOUR_LIFT[1]);
                let life = r.range(0.6, VAPOUR_LIFE);
                let col = if r.chance(0.5) { g[5] } else { c[4] };
                let size = r.range(3.0, VAPOUR_SIZE);
                self.shatter_ps.spawn(P::VAPOUR, js::cos(a) * d, CY + js::sin(a) * d, vx, vy, life, col, size, 0.0, 0);
            }
        }
        self.bits.update(dt);
        self.ps.update(dt);
        self.shatter_ps.update(dt);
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
            p.glow(0.0, -1.0, FLOOR_GLOW.0, if cold { g[5] } else { c[4] }, FLOOR_GLOW.1 * k * self.glow[0]);
        }
        // the motes behind the face
        if t < SHATTER {
            for m in &self.motes {
                p.glowing(self.glow[0], |p| self.draw_mote(p, m, true));
            }
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, t, rc) = (&self.c, &self.g, self.t, self.rc);
        let cold = t >= FREEZE;
        let s = if t < OPEN { ease::out_back_s(t / OPEN, OVERSHOOT) } else { 1.0 };
        if t < SHATTER {
            // white for a beat as it freezes, then cold grey; white again in the moment it bursts
            let white = (FREEZE..FREEZE + 0.06).contains(&t) || t >= SHATTER - 0.05;
            let whites = vec![WHITE; g.len()];
            let k: &[u32] = if white { &whites } else if cold { g } else { c };
            p.glowing(self.glow[0], |p| self.face(p, k, s, clamp((t - CRACK) / 0.18, 0.0, 1.0)));
            for m in &self.motes {
                p.glowing(self.glow[0], |p| self.draw_mote(p, m, false));
            }
        }
        // springing open: a ring thrown out and a flare
        if t < 0.35 {
            let q = t / 0.35;
            p.glowing(self.glow[0], |p| {
                p.ring(0.0, CY, rc * (OPEN_RING.0 + OPEN_RING.1 * ease::out_cubic(q)), js::max(1.0, RING_THICK * (1.0 - q)), if q < 0.3 { WHITE } else { c[6] }, 1.2 - q);
                if q < 0.5 {
                    flare(p, 0.0, CY, OPEN_FLARE * (1.0 - q * 2.0) + 2.0, 1.0 - q * 2.0, c);
                }
            });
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
                p.ring(0.0, CY, rc + RIPPLE.0 + RIPPLE.1 * ease::out_cubic(q), 1.0, if cold { g[5] } else { c[5] }, (if cold { 0.6 } else { 0.8 }) * js::pow(1.0 - q, 1.6));
            }
        }
        if (SHATTER..SHATTER + 0.2).contains(&t) {
            let q = (t - SHATTER) / 0.2;
            p.glowing(self.glow[1], |p| {
                flare(p, 0.0, CY, SHATTER_FLARE * (1.0 - q) + 2.0, 1.0 - q, c);
                p.ring(0.0, CY, rc + SHATTER_RING * ease::out_cubic(q), js::max(1.0, RING_THICK * (1.0 - q)), WHITE, 1.2 - q);
            });
        }
        self.bits.draw(p);
        p.glowing(1.0, |p| self.ps.draw(p, None));
        p.glowing(1.0, |p| self.shatter_ps.draw(p, None));
    }
}
