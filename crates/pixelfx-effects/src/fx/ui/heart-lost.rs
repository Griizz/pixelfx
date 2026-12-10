use super::lib_::shake;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Heart lost",
        desc: "A HUD heart is hit: it flashes white and jolts, a crack runs down it, it splits into two halves that tumble away, leaving an empty socket that fades.",
        tags: &["ui", "health", "heart", "hud", "damage", "one-shot"],
        size: [96.0, 88.0],
        origin: [48.0, 34.0],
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
            "seed": 5
        }"##,
        controls: &[
            Control { key: "shake", label: "Hit shake", group: "Hit", help: "How hard the heart jolts when hit.", kind: ControlKind::Num { min: 0.0, max: 6.0, step: 0.5 } },
            Control { key: "sparks", label: "Hit sparks", group: "Hit", help: "Sparks thrown out by the hit.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "shards", label: "Crack shards", group: "Break", help: "Shards thrown from the crack as it splits.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "dust", label: "Red dust", group: "Break", help: "Puffs of dust from the break.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "stars", label: "Break stars", group: "Break", help: "Stars thrown out by the break.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "toss", label: "Toss force", group: "Halves", help: "How hard the halves are thrown apart.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control { key: "gravity", label: "Gravity", group: "Halves", help: "How fast the halves fall.", kind: ControlKind::Num { min: 200.0, max: 900.0, step: 20.0 } },
            Control { key: "flecks", label: "Fade flecks", group: "Halves", help: "Stars shed by each half as it fades.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Heart and spark ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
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
fn in_mask(i: f64, j: f64) -> bool {
    i >= 0.0 && j >= 0.0 && i < MW && j < MH && MASK[j as usize].as_bytes()[i as usize] == b'x'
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
    let px0 = if side < 0.0 { -4.5 } else if side > 0.0 { 4.5 } else { 0.0 };
    let py0 = 0.0;
    let own = |i: f64, j: f64| in_mask(i, j) && (side == 0.0 || (if side < 0.0 { i < CRACK_X[j as usize] } else { i >= CRACK_X[j as usize] }));
    p.shade(x - 13.0, y - 13.0, x + 13.0, y + 13.0, |sx, sy, o| {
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
    bits: Bits,
    lights: Lights,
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
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    let socket = [hex("#0d0a14"), hex("#2a2338"), hex("#3c3350")];
    let toss = o.num("toss");
    let halves = [-1.0, 1.0]
        .into_iter()
        .map(|s| {
            let vx = s * r.range(55.0, 70.0) * toss;
            let vy = -r.range(60.0, 80.0) * toss;
            Half { s, x: s * 4.5, y: 0.0, vx, vy, a: 0.0, va: s * r.range(2.2, 3.2) }
        })
        .collect();
    Box::new(HeartLost {
        c,
        r,
        seed: o.num("seed"),
        ps,
        bits: Bits::new(BitsOpts::default()),
        lights: Lights::new(),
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
            self.lights.add(0.0, 0.0, 40.0, c[5], 0.6, 0.3);
            for _ in 0..self.sparks {
                let an = r.range(0.0, TAU);
                let sp = r.range(80.0, 170.0);
                let life = r.range(0.1, 0.22);
                self.ps.spawn(P::SPARK, js::cos(an) * 9.0, js::sin(an) * 7.0, js::cos(an) * sp, js::sin(an) * sp - 30.0, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if !self.split && t >= SPLIT {
            self.split = true;
            self.lights.add(0.0, 0.0, 44.0, WHITE, 0.6, 0.12);
            self.lights.add(0.0, 0.0, 50.0, c[5], 0.5, 0.4);
            // the break throws shards from the crack and a puff of red dust
            for _ in 0..self.shards {
                let j = r.int(1.0, 14.0);
                let an = -PI / 2.0 + r.range(-1.4, 1.4);
                let sp = r.range(40.0, 100.0);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: CRACK_X[j as usize] + OX,
                    y: j + OY,
                    vx: js::cos(an) * sp,
                    vy: js::sin(an) * sp,
                    g: 0.5,
                    drag: 1.0,
                    life: r.range(0.35, 0.55),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(1.5, 3.0),
                    c: r.pick(&[c[6], c[5], c[4], c[3]]),
                    ..Bit::default()
                });
            }
            for _ in 0..self.dust {
                let x = r.range(-2.0, 2.0);
                let y = r.range(-6.0, 6.0);
                let vx = r.range(-25.0, 25.0);
                let vy = r.range(-20.0, 5.0);
                let life = r.range(0.35, 0.6);
                let size = r.range(2.0, 3.5);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, c[2], size, 0.0, 0);
            }
            for i in 0..self.stars {
                let an = r.range(0.0, TAU);
                let sp = r.range(30.0, 70.0);
                let life = r.range(0.25, 0.45);
                let col = r.pick(&[c[7], c[6]]);
                self.ps.spawn(P::STAR, js::cos(an) * 4.0, js::sin(an) * 4.0, js::cos(an) * sp, js::sin(an) * sp, life, col, if i % 2 != 0 { 0.6 } else { 1.4 }, 0.0, 0);
            }
        }
        if self.split && !self.gone && t >= 0.95 {
            self.gone = true;
            for h in &self.halves {
                for i in 0..self.flecks {
                    let an = r.range(0.0, TAU);
                    let sp = r.range(20.0, 50.0);
                    let life = js::min(r.range(0.2, 0.35), END - t);
                    let col = r.pick(&[c[7], c[6], c[5]]);
                    self.ps.spawn(P::STAR, h.x + js::cos(an) * 4.0, h.y + js::sin(an) * 4.0, js::cos(an) * sp, js::sin(an) * sp - 10.0, life, col, if i != 0 { 0.6 } else { 1.3 }, 0.0, 0);
                }
            }
        }
        if self.split {
            for h in self.halves.iter_mut() {
                h.vy += self.gravity * dt;
                h.vx -= h.vx * 0.6 * dt;
                h.x += h.vx * dt;
                h.y += h.vy * dt;
                h.a += h.va * dt;
                // a shard or two of red trails off each half as it tumbles
                if t < 0.92 && r.chance(0.05) {
                    let vx = r.range(-10.0, 10.0);
                    let vy = r.range(-10.0, 5.0);
                    let life = js::min(r.range(0.3, 0.5), END - t);
                    self.ps.spawn(P::EMBER, h.x, h.y, vx, vy, life, c[4], 1.0, 0.0, 0);
                }
            }
        }
        self.bits.update(dt);
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, socket) = (&self.c, self.t, self.socket);
        let [jx, jy] = shake(t, self.shake, HIT, 0.25, self.seed, 32.0);
        let tremble = if t > CRACK && t < SPLIT { js::round(js::sin(t * 90.0)) } else { 0.0 };
        // the empty socket it leaves behind, which fades away at the end
        let sk = seg(t, SPLIT - 0.05, SPLIT + 0.1) * (1.0 - seg(t, 1.15, 1.4));
        if sk > 0.0 {
            p.shade(-12.0, -10.0, 12.0, 10.0, |sx, sy, out| {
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
            let beat = if t < HIT { 1.0 + 0.08 * js::max(0.0, js::sin(t * 22.0)) } else { 1.0 };
            let white = (HIT..HIT + 0.07).contains(&t);
            draw_part(p, c, 0.0, jx + tremble, jy, 0.0, white, seg(t, CRACK, SPLIT - 0.06), 1.0);
            p.glow(0.0, 0.0, 18.0 * beat, c[4], 0.3 + (if white { 0.5 } else { 0.0 }));
            if t < HIT {
                sparkle(p, -6.0, -5.0, 2.5 * js::max(0.0, js::sin(t * 22.0)), c[7], c[6], 0.3);
            }
        } else {
            // the halves tumble away, flashing white on the break, and fade
            let fade = 1.0 - seg(t, 0.9, 1.0);
            let white = t < SPLIT + 0.05;
            if fade > 0.0 {
                for h in &self.halves {
                    draw_part(p, c, h.s, h.x, h.y, h.a, white, 0.0, fade);
                }
            }
            let rk = (t - SPLIT) / 0.3;
            if rk < 1.0 {
                p.ring(0.0, 0.0, 8.0 + 16.0 * ease::out_cubic(rk), js::max(1.0, 2.0 * (1.0 - rk)), if rk < 0.3 { WHITE } else { c[5] }, 1.2 - rk);
            }
        }
        self.bits.draw(p);
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
