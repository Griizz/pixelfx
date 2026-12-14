use super::lib_::{shake, shake_reach};
use pixelfx::core::bounds::{box_reach, drift, dust, ember, halo_reach, reach, shard, spark, twinkle, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Heart lost",
        desc: "A HUD heart is hit: it flashes white and jolts, a crack runs down it, it splits into two halves that tumble away, leaving an empty socket that fades.",
        tags: &["ui", "health", "heart", "hud", "damage", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#1a0508", "#4a0b12", "#8c1420", "#d42a2e", "#ff5a4a", "#ff9a86", "#ffd8cc", "#ffffff"],
            "shake": 3,
            "sparks": 8,
            "shards": 12,
            "dust": 5,
            "stars": 6,
            "flecks": 5,
            "toss": 1,
            "gravity": 520,
            "hit_glow": 1,
            "break_glow": 1,
            "halves_glow": 1,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "shake", label: "Hit shake", group: "Hit", help: "How hard the heart jolts when hit.", kind: ControlKind::Num { min: 0.0, max: 6.0, step: 0.5 } },
            Control { key: "sparks", label: "Hit sparks", group: "Hit", help: "Sparks thrown out by the hit.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("hit_glow", "Hit"),
            Control { key: "shards", label: "Crack shards", group: "Break", help: "Shards thrown from the crack as it splits.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "dust", label: "Red dust", group: "Break", help: "Puffs of dust from the break.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "stars", label: "Break stars", group: "Break", help: "Stars thrown out by the break.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control::glow("break_glow", "Break"),
            Control { key: "toss", label: "Toss force", group: "Halves", help: "How hard the halves are thrown apart.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control { key: "gravity", label: "Gravity", group: "Halves", help: "How fast the halves fall.", kind: ControlKind::Num { min: 200.0, max: 900.0, step: 20.0 } },
            Control { key: "flecks", label: "Fade flecks", group: "Halves", help: "Stars shed by each half as it fades.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control::glow("halves_glow", "Halves"),
            Control { key: "palette", label: "Colours", group: "Colour", help: "Heart and spark ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 1.5;
const HIT: f64 = 0.14;
const CRACK: f64 = 0.24;
const SPLIT: f64 = 0.5;
// the heart's shape, 19 x 16, centred on (0, 0)
const MASK: [&str; 16] = [
    "....xxxx...xxxx....",
    "..xxxxxxx.xxxxxxx..",
    ".xxxxxxxxxxxxxxxxx.",
    "xxxxxxxxxxxxxxxxxxx",
    "xxxxxxxxxxxxxxxxxxx",
    "xxxxxxxxxxxxxxxxxxx",
    "xxxxxxxxxxxxxxxxxxx",
    ".xxxxxxxxxxxxxxxxx.",
    "..xxxxxxxxxxxxxxx..",
    "...xxxxxxxxxxxxx...",
    "....xxxxxxxxxxx....",
    ".....xxxxxxxxx.....",
    "......xxxxxxx......",
    ".......xxxxx.......",
    "........xxx........",
    ".........x.........",
];
const MW: f64 = 19.0;
const MH: f64 = 16.0;
const OX: f64 = -9.5;
const OY: f64 = -8.0;
// what reaches: the socket's and the part's shade boxes (half-width, half-height), the sparkle (x, y, arm), the
// break ring (start, swell, width); the hit's sparks
// (start, speed, lift, life), the crack shards (spread, speed, gravity, drag, life, size), the dust (start, speed,
// life, size), the break's stars (start, speed, life, size) and the halves' toss (speed, spin gravity drag, start x),
// their flecks and trail embers (start, speed, life) and the pop in the beat
const SOCKET_BOX: [f64; 2] = [12.0, 10.0];
const PART_BOX: f64 = 13.0;
// the heart glows this much more when it flashes white
const FLASH: f64 = 1.67;
// the most pixels that sit within one block of the halo's cells: a heart, the halves together, the break's ring, a spark or a star
const HEART_PX: f64 = 250.0;
const HALVES_PX: f64 = 250.0;
const RING_PX: f64 = 80.0;
const SPARK_PX: f64 = 8.0;
const STAR_PX: f64 = 17.0;
const BEAT: f64 = 0.08;
const SPARKLE: [f64; 3] = [-6.0, -5.0, 2.5];
const RING: [f64; 3] = [8.0, 16.0, 2.0];
const HIT_SPARKS: [[f64; 2]; 3] = [[9.0, 7.0], [80.0, 170.0], [0.1, 0.22]];
const HIT_LIFT: f64 = 30.0;
const SHARDS: [f64; 6] = [1.4, 40.0, 100.0, 0.5, 1.0, 3.0];
const SHARD_LIFE: f64 = 0.55;
const DUST: [[f64; 2]; 3] = [[2.0, 6.0], [25.0, 20.0], [0.35, 0.6]];
const DUST_SIZE: f64 = 3.5;
const STARS: [f64; 4] = [4.0, 30.0, 70.0, 0.45];
const STAR_SIZE: f64 = 1.4;
const TOSS: [[f64; 2]; 2] = [[55.0, 70.0], [60.0, 80.0]];
const HALF_X: f64 = 4.5;
const HALF_DRAG: f64 = 0.6;
const FLECKS: [f64; 4] = [4.0, 20.0, 50.0, 0.35];
const FLECK_SIZE: f64 = 1.3;
const FLECK_LIFT: f64 = 10.0;
const TRAIL: [[f64; 2]; 3] = [[-10.0, 10.0], [-10.0, 5.0], [0.3, 0.5]];
const GONE: f64 = 0.95;
const TRAIL_END: f64 = 0.92;
fn in_mask(i: f64, j: f64) -> bool {
    i >= 0.0 && j >= 0.0 && i < MW && j < MH && MASK[j as usize].as_bytes()[i as usize] == b'x'
}

// where a half's pivot is `tau` s after the split: thrown out and up (`toss`), drag on x, gravity down
fn half_at(tau: f64, toss: f64, gravity: f64) -> Extent {
    let f = Fly::over([-HALF_X, HALF_X], [0.0; 2], [-TOSS[0][1] * toss, TOSS[0][1] * toss], [-TOSS[1][1] * toss, -TOSS[1][0] * toss], tau);
    drift(&f, [0.0; 2], [gravity; 2], HALF_DRAG, 0.0)
}

// the socket, the whole heart (shaking, trembling) with its glow and sparkle, the halves over their tumble and the
// break's ring and particles
fn extent(o: &Opts) -> Extent {
    let (toss, gravity) = (o.num("toss"), o.num("gravity"));
    let [x0, x1] = (1..=14).fold([f64::MAX, f64::MIN], |m, j| [m[0].min(CRACK_X[j] + OX), m[1].max(CRACK_X[j] + OX)]);
    let part = box_reach(-PART_BOX, -PART_BOX, PART_BOX, PART_BOX);
    let beat = 1.0 + BEAT;
    let (hg, bg, vg) = (o.num("hit_glow"), o.num("break_glow"), o.num("halves_glow"));
    let heart = part.plus(shake_reach(o.num("shake")).plus(Extent::new(1.0, 0.0, 1.0, 0.0))).union(reach(SPARKLE[0], SPARKLE[1], 4.0 + 2.0 * js::round(SPARKLE[2])));
    let ring = reach(0.0, 0.0, RING[0] + RING[1] + RING[2]);
    let halves = part.plus(half_at(1.0 - SPLIT, toss, gravity));
    let mut e = box_reach(-SOCKET_BOX[0], -SOCKET_BOX[1], SOCKET_BOX[0], SOCKET_BOX[1])
        .union(heart)
        .union(halo_reach(heart, HEART_PX, hg * beat))
        .union(ring)
        .union(halo_reach(ring, RING_PX, bg))
        .union(halves)
        .union(halo_reach(halves, HALVES_PX, vg));
    let at = |s: [f64; 2], v: [f64; 2], life: f64| Fly::at(0.0, 0.0, life).x(-s[0], s[0]).y(-s[1], s[1]).polar([0.0, TAU], v);
    if o.num("sparks") > 0.0 {
        let s = spark(&at(HIT_SPARKS[0], HIT_SPARKS[1], HIT_SPARKS[2][1]).push([0.0; 2], [-HIT_LIFT; 2]), f64::INFINITY);
        e = e.union(s).union(halo_reach(s, SPARK_PX, hg));
    }
    if o.num("shards") > 0.0 {
        let f = Fly::over([x0, x1], [1.0 + OY, 14.0 + OY], [0.0; 2], [0.0; 2], SHARD_LIFE).polar([-PI / 2.0 - SHARDS[0], -PI / 2.0 + SHARDS[0]], [SHARDS[1], SHARDS[2]]);
        let s = shard(&f, SHARDS[3], SHARDS[4], Bit::default().bounce, SHARDS[5]);
        e = e.union(s).union(halo_reach(s, SPARK_PX, bg));
    }
    if o.num("dust") > 0.0 {
        e = e.union(dust(&Fly::over([-DUST[0][0], DUST[0][0]], [-DUST[0][1], DUST[0][1]], [-DUST[1][0], DUST[1][0]], [-DUST[1][1], 5.0], DUST[2][1]), DUST_SIZE));
    }
    if o.num("stars") > 0.0 {
        let s = twinkle(&at([STARS[0]; 2], [STARS[1], STARS[2]], STARS[3]), STAR_SIZE);
        e = e.union(s).union(halo_reach(s, STAR_PX, bg));
    }
    if o.num("flecks") > 0.0 {
        // from where a half is when they fly, with the circle they start on
        let h = half_at(GONE - SPLIT, toss, gravity);
        let f = Fly::over([-h.l - FLECKS[0], h.r + FLECKS[0]], [-h.t - FLECKS[0], h.b + FLECKS[0]], [0.0; 2], [0.0; 2], FLECKS[3]).polar([0.0, TAU], [FLECKS[1], FLECKS[2]]).push([0.0; 2], [-FLECK_LIFT; 2]);
        let s = twinkle(&f, FLECK_SIZE);
        e = e.union(s).union(halo_reach(s, STAR_PX, vg));
    }
    // an ember drops off each half as it tumbles
    let h = half_at(TRAIL_END - SPLIT, toss, gravity);
    let f = Fly::over([-h.l, h.r], [-h.t, h.b], TRAIL[0], TRAIL[1], TRAIL[2][1]);
    let trail = ember(&f, 1.0);
    e.union(trail).union(halo_reach(trail, SPARK_PX, vg))
}

// the crack: a zigzag from the notch to the tip, as a column per row
const CRACK_X: [f64; 16] = [9.0, 9.0, 10.0, 9.0, 8.0, 8.0, 9.0, 10.0, 10.0, 9.0, 8.0, 9.0, 9.0, 10.0, 9.0, 9.0];

// the heart's own color at mask pixel (i, j): a lit left lobe with a white glint, shade down the right
fn shade_at(c: &[u32], i: f64, j: f64) -> u32 {
    let u = (i - 9.0) / 9.5;
    let v = (j - 7.0) / 8.0;
    if (i == 3.0 || i == 4.0) && (j == 2.0 || j == 3.0) && !(i == 4.0 && j == 3.0) {
        return WHITE;
    }
    if (2.0..=5.0).contains(&i) && (2.0..=5.0).contains(&j) && u + v < -0.75 {
        return c[5];
    }
    let l = -(u * 0.55 + v * 0.65);
    if l > 0.25 {
        c[4]
    } else if l > -0.3 {
        c[3]
    } else if l > -0.6 {
        c[2]
    } else {
        c[1]
    }
}

// draw part of the heart (side: -1 left of the crack, 1 right, 0 whole) turned by a about its pivot
#[allow(clippy::too_many_arguments)]
fn draw_part(p: &mut Painter, c: &[u32], side: f64, x: f64, y: f64, a: f64, white: bool, crack_k: f64, alpha: f64) {
    let ca = js::cos(a);
    let sa = js::sin(a);
    let px0 = if side < 0.0 { -HALF_X } else if side > 0.0 { HALF_X } else { 0.0 };
    let py0 = 0.0;
    let own = |i: f64, j: f64| in_mask(i, j) && (side == 0.0 || (if side < 0.0 { i < CRACK_X[j as usize] } else { i >= CRACK_X[j as usize] }));
    p.shade(x - PART_BOX, y - PART_BOX, x + PART_BOX, y + PART_BOX, |sx, sy, o| {
        // back into the heart's own pixels
        let dx = sx - x;
        let dy = sy - y;
        let lx = dx * ca + dy * sa + px0;
        let ly = -dx * sa + dy * ca + py0;
        let i = (lx - OX).floor();
        let j = (ly - OY).floor();
        if !own(i, j) {
            return 0;
        }
        o.a = alpha;
        let edge = !own(i - 1.0, j) || !own(i + 1.0, j) || !own(i, j - 1.0) || !own(i, j + 1.0);
        if white {
            return if edge { c[6] } else { WHITE };
        }
        if edge {
            return c[0];
        }
        // the crack opens down the middle, dark with a lit lip
        if side == 0.0 && j / MH < crack_k {
            if i == CRACK_X[j as usize] {
                return c[0];
            }
            if i == CRACK_X[j as usize] - 1.0 {
                return c[6];
            }
        }
        shade_at(c, i, j)
    });
}

struct Half {
    s: f64,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
}

struct HeartLost {
    c: Vec<u32>,
    r: Rng,
    seed: f64,
    ps: Particles,
    break_ps: Particles,
    half_ps: Particles,
    hit_glow: f64,
    break_glow: f64,
    halves_glow: f64,
    bits: Bits,
    socket: [u32; 3],
    halves: Vec<Half>,
    t: f64,
    hit: bool,
    split: bool,
    gone: bool,
    shake: f64,
    gravity: f64,
    sparks: usize,
    shards: usize,
    dust: usize,
    stars: usize,
    flecks: usize,
}

const END: f64 = DUR - 0.05;

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let particles = |glow: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
        for kind in [P::SPARK, P::STAR, P::EMBER] {
            ps.glow[kind as usize] = glow;
        }
        ps
    };
    // one set of particles for each group that throws them
    let (ps, break_ps, half_ps) = (particles(o.num("hit_glow")), particles(o.num("break_glow")), particles(o.num("halves_glow")));
    let socket = [hex("#0d0a14"), hex("#2a2338"), hex("#3c3350")];
    let toss = o.num("toss");
    let halves = [-1.0, 1.0]
        .into_iter()
        .map(|s| {
            let vx = s * r.range(TOSS[0][0], TOSS[0][1]) * toss;
            let vy = -r.range(TOSS[1][0], TOSS[1][1]) * toss;
            Half { s, x: s * HALF_X, y: 0.0, vx, vy, a: 0.0, va: s * r.range(2.2, 3.2) }
        })
        .collect();
    Box::new(HeartLost {
        c,
        r,
        seed: o.num("seed"),
        ps,
        break_ps,
        half_ps,
        hit_glow: o.num("hit_glow"),
        break_glow: o.num("break_glow"),
        halves_glow: o.num("halves_glow"),
        bits: Bits::new(BitsOpts::default()),
        socket,
        halves,
        t: 0.0,
        hit: false,
        split: false,
        gone: false,
        shake: o.num("shake"),
        gravity: o.num("gravity"),
        sparks: o.num("sparks") as usize,
        shards: o.num("shards") as usize,
        dust: o.num("dust") as usize,
        stars: o.num("stars") as usize,
        flecks: o.num("flecks") as usize,
    })
}

impl Sim for HeartLost {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        let t = self.t;
        if !self.hit && t >= HIT {
            self.hit = true;
            for _ in 0..self.sparks {
                let an = r.range(0.0, TAU);
                let sp = r.range(HIT_SPARKS[1][0], HIT_SPARKS[1][1]);
                let life = r.range(HIT_SPARKS[2][0], HIT_SPARKS[2][1]);
                self.ps.spawn(P::SPARK, js::cos(an) * HIT_SPARKS[0][0], js::sin(an) * HIT_SPARKS[0][1], js::cos(an) * sp, js::sin(an) * sp - HIT_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if !self.split && t >= SPLIT {
            self.split = true;
            // the break throws shards from the crack and a puff of red dust
            for _ in 0..self.shards {
                let j = r.int(1.0, 14.0);
                let an = -PI / 2.0 + r.range(-SHARDS[0], SHARDS[0]);
                let sp = r.range(SHARDS[1], SHARDS[2]);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: CRACK_X[j as usize] + OX,
                    y: j + OY,
                    vx: js::cos(an) * sp,
                    vy: js::sin(an) * sp,
                    g: SHARDS[3],
                    drag: SHARDS[4],
                    life: r.range(0.35, SHARD_LIFE),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(1.5, SHARDS[5]),
                    c: r.pick(&[c[6], c[5], c[4], c[3]]),
                    ..Bit::default()
                });
            }
            for _ in 0..self.dust {
                let x = r.range(-DUST[0][0], DUST[0][0]);
                let y = r.range(-DUST[0][1], DUST[0][1]);
                let vx = r.range(-DUST[1][0], DUST[1][0]);
                let vy = r.range(-DUST[1][1], 5.0);
                let life = r.range(DUST[2][0], DUST[2][1]);
                let size = r.range(2.0, DUST_SIZE);
                self.break_ps.spawn(P::DUST, x, y, vx, vy, life, c[2], size, 0.0, 0);
            }
            for i in 0..self.stars {
                let an = r.range(0.0, TAU);
                let sp = r.range(STARS[1], STARS[2]);
                let life = r.range(0.25, STARS[3]);
                let col = r.pick(&[c[7], c[6]]);
                self.break_ps.spawn(P::STAR, js::cos(an) * STARS[0], js::sin(an) * STARS[0], js::cos(an) * sp, js::sin(an) * sp, life, col, if i % 2 != 0 { 0.6 } else { STAR_SIZE }, 0.0, 0);
            }
        }
        if self.split && !self.gone && t >= GONE {
            self.gone = true;
            for h in &self.halves {
                for i in 0..self.flecks {
                    let an = r.range(0.0, TAU);
                    let sp = r.range(FLECKS[1], FLECKS[2]);
                    let life = js::min(r.range(0.2, FLECKS[3]), END - t);
                    let col = r.pick(&[c[7], c[6], c[5]]);
                    self.half_ps.spawn(P::STAR, h.x + js::cos(an) * FLECKS[0], h.y + js::sin(an) * FLECKS[0], js::cos(an) * sp, js::sin(an) * sp - FLECK_LIFT, life, col, if i != 0 { 0.6 } else { FLECK_SIZE }, 0.0, 0);
                }
            }
        }
        if self.split {
            for h in self.halves.iter_mut() {
                h.vy += self.gravity * dt;
                h.vx -= h.vx * HALF_DRAG * dt;
                h.x += h.vx * dt;
                h.y += h.vy * dt;
                h.a += h.va * dt;
                // a shard or two of red trails off each half as it tumbles
                if t < TRAIL_END && r.chance(0.05) {
                    let vx = r.range(TRAIL[0][0], TRAIL[0][1]);
                    let vy = r.range(TRAIL[1][0], TRAIL[1][1]);
                    let life = js::min(r.range(0.3, TRAIL[2][1]), END - t);
                    self.half_ps.spawn(P::EMBER, h.x, h.y, vx, vy, life, c[4], 1.0, 0.0, 0);
                }
            }
        }
        self.bits.update(dt);
        self.ps.update(dt);
        self.break_ps.update(dt);
        self.half_ps.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, socket) = (&self.c, self.t, self.socket);
        let [jx, jy] = shake(t, self.shake, HIT, 0.25, self.seed, 32.0);
        let tremble = if t > CRACK && t < SPLIT { js::round(js::sin(t * 90.0)) } else { 0.0 };
        // the empty socket it leaves behind, which fades away at the end
        let sk = seg(t, SPLIT - 0.05, SPLIT + 0.1) * (1.0 - seg(t, 1.15, 1.4));
        if sk > 0.0 {
            p.shade(-SOCKET_BOX[0], -SOCKET_BOX[1], SOCKET_BOX[0], SOCKET_BOX[1], |sx, sy, out| {
                let i = (sx - OX).floor();
                let j = (sy - OY).floor();
                if !in_mask(i, j) {
                    return 0;
                }
                out.a = sk;
                let edge = !in_mask(i - 1.0, j) || !in_mask(i + 1.0, j) || !in_mask(i, j - 1.0) || !in_mask(i, j + 1.0);
                if edge {
                    socket[2]
                } else if j < 3.0 {
                    socket[1]
                } else {
                    socket[0]
                }
            });
        }
        if t < SPLIT {
            // whole: it beats before the hit, flashes white and jolts on it, then trembles as the crack runs down
            let beat = if t < HIT { 1.0 + BEAT * js::max(0.0, js::sin(t * 22.0)) } else { 1.0 };
            let white = (HIT..HIT + 0.07).contains(&t);
            p.glowing(self.hit_glow * beat * (1.0 + if white { FLASH } else { 0.0 }), |p| {
                draw_part(p, c, 0.0, jx + tremble, jy, 0.0, white, seg(t, CRACK, SPLIT - 0.06), 1.0);
                if t < HIT {
                    sparkle(p, SPARKLE[0], SPARKLE[1], SPARKLE[2] * js::max(0.0, js::sin(t * 22.0)), c[7], c[6], 0.0);
                }
            });
        } else {
            // the halves tumble away, flashing white on the break, and fade
            let fade = 1.0 - seg(t, 0.9, 1.0);
            let white = t < SPLIT + 0.05;
            if fade > 0.0 {
                p.glowing(self.halves_glow * fade * (1.0 + if white { FLASH } else { 0.0 }), |p| {
                    for h in &self.halves {
                        draw_part(p, c, h.s, h.x, h.y, h.a, white, 0.0, fade);
                    }
                });
            }
            let rk = (t - SPLIT) / 0.3;
            if rk < 1.0 {
                p.glowing(self.break_glow * (1.0 - rk), |p| p.ring(0.0, 0.0, RING[0] + RING[1] * ease::out_cubic(rk), js::max(1.0, RING[2] * (1.0 - rk)), if rk < 0.3 { WHITE } else { c[5] }, 1.2 - rk));
            }
        }
        p.glowing(self.break_glow, |p| self.bits.draw(p));
        p.glowing(1.0, |p| {
            self.ps.draw(p, None);
            self.break_ps.draw(p, None);
            self.half_ps.draw(p, None);
        });
    }
}
