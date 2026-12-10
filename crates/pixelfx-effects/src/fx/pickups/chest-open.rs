// The collection pop (white squash, a ring snapping out, star sparks) and the glints follow Sprite Fusion's
// open-source pickup (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, coin, gemlet, glint, pool, Offscreen};
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Chest open",
        desc: "A banded chest rattles with gold light leaking from its seam, the lid kicks open, rays fan up, and coins and gems arc out, bounce, glint and get collected.",
        tags: &["pickup", "chest", "treasure", "loot", "reward", "gold", "one-shot"],
        size: [176.0, 112.0],
        origin: [88.0, 96.0],
        duration: 4.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1e1206", "#4a2c08", "#86520c", "#c48412", "#f0b424", "#ffe066", "#fff6c4", "#ffffff"],
            "wood": ["#110a10", "#24131a", "#3a1f1f", "#552d24", "#73402c", "#925737", "#b07246"],
            "coins": 12,
            "gems": 4,
            "spread": 1,
            "toss": 1,
            "rays": 9,
            "ray_len": 1,
            "hold": 2.55,
            "glow": 1,
            "pickup_sparks": 4,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "coins", label: "Coins", group: "Loot", help: "Coins thrown out of the chest.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "gems", label: "Gems", group: "Loot", help: "Gems thrown out with the coins.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "spread", label: "Fan spread", group: "Loot", help: "How wide the loot fans out.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "toss", label: "Toss force", group: "Loot", help: "How hard the loot is thrown.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "hold", label: "Hold time", group: "Timing", help: "When the loot starts getting collected, in seconds.", kind: ControlKind::Num { min: 1.5, max: 2.8, step: 0.05 } },
            Control { key: "pickup_sparks", label: "Pickup sparks", group: "Timing", help: "Sparks thrown off as each piece is collected.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "rays", label: "Light rays", group: "Light", help: "Rays of light fanning out of the open chest.", kind: ControlKind::Count { min: 2, max: 16 } },
            Control { key: "ray_len", label: "Ray length", group: "Light", help: "How far the rays reach.", kind: ControlKind::Num { min: 0.5, max: 1.05, step: 0.05 } },
            Control { key: "glow", label: "Hoard glow", group: "Light", help: "How brightly the hoard glows.", kind: ControlKind::Num { min: 0.4, max: 1.4, step: 0.05 } },
            Control { key: "palette", label: "Gold colours", group: "Colour", help: "Gold ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "wood", label: "Wood colours", group: "Colour", help: "Wood ramp for the chest, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// gems that come out with the gold: ruby, emerald, sapphire, amethyst (dark to bright)
static GEMS: LazyLock<Vec<Vec<u32>>> = LazyLock::new(|| {
    [
        ["#2a0612", "#6e0f2a", "#b81c3c", "#f0405a", "#ff8a96", "#ffd2d6"],
        ["#06200f", "#0f4a26", "#1a8040", "#34c060", "#8af0a0", "#d8ffe0"],
        ["#0a1030", "#142a70", "#2050c0", "#3a8cf0", "#8ccaff", "#dcf0ff"],
        ["#1a0a2a", "#3e1466", "#6a28a8", "#a050e0", "#d09cff", "#f0e0ff"],
    ]
    .iter()
    .map(|g| ramp(g))
    .collect()
});

const T_OPEN: f64 = 0.8;
const T_POOF: f64 = 3.3;
const RATTLES: [[f64; 2]; 4] = [[0.1, 0.4], [0.32, 0.62], [0.5, 0.8], [0.64, 1.0]];
// the chest: 24 px wide, a 9 px front face, seen from a little above (tilt sin 0.34) so the open top shows
const HW: i32 = 12;
const FH: i32 = 9;
const CS: f64 = 0.94;
const SN: f64 = 0.34;
const HB: f64 = FH as f64 / CS;
const LA: f64 = 6.0;
const LB: f64 = 5.5;
const STRAPS: [i32; 2] = [-9, 7];
static IRON: LazyLock<Vec<u32>> = LazyLock::new(|| ramp(&["#0e0d16", "#1d1c28", "#2f2e3e", "#474658", "#6a6a7e", "#9898ac"]));

struct LidRow {
    row: f64,
    al: f64,
    dep: f64,
    out: bool,
    lit: f64,
    crest: bool,
    seam: bool,
}

// the lid as rows of screen pixels: which point of its curved profile each row shows, which side, how lit.
// Points that swing below the rim (behind the back wall) are hidden.
fn lid_rows(th: f64) -> Vec<LidRow> {
    let mut best: Vec<LidRow> = Vec::new();
    let ct = js::cos(th);
    let st = js::sin(th);
    for i in 0..=260 {
        let al = (i as f64 / 260.0) * PI;
        let dz = LA + LA * js::cos(al);
        let dy = LB * js::sin(al);
        let z = -LA + dz * ct - dy * st;
        let y = HB + dz * st + dy * ct;
        if y < HB - 0.05 {
            continue;
        }
        let mut nz = js::cos(al) / LA;
        let mut ny = js::sin(al) / LB;
        let nl = js::hypot(nz, ny);
        nz /= nl;
        ny /= nl;
        let nzz = nz * ct - ny * st;
        let nyy = nz * st + ny * ct;
        let v = y * CS + (LA - z) * SN;
        let dep = z * CS + y * SN;
        let row = (-v).floor();
        let e = LidRow { row, al, dep, out: nzz * CS + nyy * SN > 0.0, lit: nyy * 0.95 + nzz * 0.3 - 0.2, crest: false, seam: false };
        match best.iter_mut().find(|r| r.row == row) {
            None => best.push(e),
            Some(cur) => {
                if dep > cur.dep {
                    *cur = e;
                }
            }
        }
    }
    let mut rows = best;
    rows.sort_by(|a, b| (a.row - b.row).partial_cmp(&0.0).unwrap());
    // the lit crest: the outside row facing the light most squarely
    let mut hi: Option<usize> = None;
    for (k, r) in rows.iter().enumerate() {
        if r.out && hi.is_none_or(|h| r.lit > rows[h].lit) {
            hi = Some(k);
        }
    }
    if let Some(h) = hi {
        if rows[h].lit > 0.5 {
            rows[h].crest = true;
        }
    }
    // stave seams: the row nearest each seam angle
    for s in [PI / 3.0, (2.0 * PI) / 3.0] {
        let mut k: Option<usize> = None;
        for (j, r) in rows.iter().enumerate() {
            if k.is_none_or(|k| (r.al - s).abs() < (rows[k].al - s).abs()) {
                k = Some(j);
            }
        }
        if let Some(k) = k {
            if (rows[k].al - s).abs() < 0.4 {
                rows[k].seam = true;
            }
        }
    }
    rows
}

fn tone(r: &[u32], l: f64, steps: [usize; 5]) -> u32 {
    r[steps[if l > 0.6 {
        0
    } else if l > 0.25 {
        1
    } else if l > -0.1 {
        2
    } else if l > -0.45 {
        3
    } else {
        4
    }]]
}

fn heat(c: &[u32], g: f64, k: f64) -> u32 {
    c[clamp(js::round(k + g * 2.2), 0.0, 7.0) as usize]
}

// the glowing hoard inside the open top: a mound of gold, lit from within
fn paint_hoard(l: &mut Offscreen, c: &[u32], w: &[u32], g: f64) {
    for y in -13..=-10 {
        for x in -HW..HW {
            let (fx, fy) = (x as f64, y as f64);
            let h = rand!(x, y, 7);
            let k = if h < 0.18 {
                5.0
            } else if h < 0.55 {
                4.0
            } else {
                3.0
            };
            l.set(fx, fy, if y == -13 && (fx + 0.5).abs() > 9.0 { w[2] } else { heat(c, g, k - (if y == -13 { 1.0 } else { 0.0 })) });
        }
    }
    for x in -9..9 {
        let fx = x as f64;
        let top = -13.0 - js::round(2.2 * js::pow(js::cos(((fx + 0.5) / 10.0) * (PI / 2.0)), 1.4));
        let mut y = top;
        while y < -13.0 {
            l.set(fx, y, heat(c, g, if y == top { 5.0 } else { 4.0 + (if rand!(x, y, 3) < 0.3 { 1.0 } else { 0.0 }) }));
            y += 1.0;
        }
    }
}

// the lid at angle th: wood staves, iron straps, a gold lip and hasp outside; dark wood lit by the hoard inside
fn paint_lid(l: &mut Offscreen, c: &[u32], w: &[u32], th: f64, g: f64) {
    let rows = lid_rows(th);
    let iron = &*IRON;
    let top = if rows.is_empty() { 0.0 } else { rows[0].row };
    for r in &rows {
        let u = r.al;
        for x in -HW..HW {
            let fx = x as f64;
            let strap = STRAPS.iter().any(|&s| x == s || x == s + 1);
            let left = STRAPS.contains(&x);
            let side = (fx + HW as f64 + 0.5) / (2.0 * HW as f64);
            let corner = x == -HW || x == HW - 1;
            let col;
            if r.out {
                if r.row == top && corner && th < 0.6 {
                    continue;
                }
                let lt = r.lit + 0.2 - side * 0.35 - (if r.row == top { 0.45 } else { 0.0 });
                if u < 0.3 || (u < 0.55 && (-2..=1).contains(&x)) {
                    col = tone(c, lt + (if (-2..=1).contains(&x) { 0.15 } else { 0.1 }), [6, 5, 5, 4, 3]);
                } else if corner {
                    col = if x < 0 { iron[4] } else { iron[2] };
                } else if strap {
                    col = tone(iron, lt + (if left { 0.3 } else { -0.3 }), [5, 4, 3, 2, 1]);
                } else if r.seam {
                    col = w[0];
                } else {
                    let mut cc = if r.crest && side < 0.62 { w[6] } else { tone(w, lt, [5, 4, 3, 2, 1]) };
                    if rand!(x >> 1, js::round(u * 6.0), 11) < 0.2 {
                        let i = w.iter().position(|&k| k == cc).map_or(-1, |i| i as i64);
                        cc = w[(i - 1).max(0) as usize];
                    }
                    col = cc;
                }
            } else {
                // the inside of the lid, lit by the hoard from below
                let k = g * js::pow(u / PI, 1.3);
                let mut cc = if u < 0.3 {
                    heat(c, g, 1.0)
                } else if r.seam {
                    w[0]
                } else if k > 0.6 {
                    mix(w[4], c[5], 0.3)
                } else if k > 0.35 {
                    w[3]
                } else if k > 0.15 {
                    w[2]
                } else {
                    w[1]
                };
                if corner {
                    cc = w[0];
                }
                col = cc;
            }
            l.set(fx, r.row, col);
        }
    }
}

// the front face: a gold rim, two planks, iron straps and corners with rivets, a gold lock plate and keyhole
fn paint_front(l: &mut Offscreen, c: &[u32], w: &[u32], g: f64) {
    let iron = &*IRON;
    for y in -FH..=-1 {
        for x in -HW..HW {
            let side = (x as f64 + HW as f64 + 0.5) / (2.0 * HW as f64);
            let mut col = if y == -FH {
                if side < 0.3 {
                    c[6]
                } else if side < 0.7 {
                    c[5]
                } else {
                    c[4]
                }
            } else if y == -1 {
                w[1]
            } else if y == -5 {
                w[0]
            } else {
                let top = y == -8 || y == -4;
                let bot = y == -6 || y == -2;
                let mut cc = w[if top {
                    if side < 0.45 {
                        4
                    } else {
                        3
                    }
                } else if bot {
                    2
                } else {
                    3
                }];
                if !top && rand!(x >> 1, y, 5) < 0.2 {
                    cc = w[if bot { 1 } else { 2 }];
                }
                cc
            };
            if x == -HW {
                col = if y == -FH { c[5] } else { iron[4] };
            }
            if x == HW - 1 {
                col = if y == -FH { c[3] } else { iron[2] };
            }
            for s in STRAPS {
                if x == s && y > -FH {
                    col = if y == -7 || y == -3 { iron[5] } else { iron[4] };
                }
                if x == s + 1 && y > -FH {
                    col = iron[2];
                }
            }
            l.set(x as f64, y as f64, col);
        }
    }
    for y in -FH..=-4 {
        for x in -2..=1 {
            l.set(x as f64, y as f64, if x == 1 || y == -4 { c[3] } else if x == -2 && y == -FH { c[7] } else { c[5] });
        }
    }
    let kh = if g < 0.15 {
        w[0]
    } else if g < 0.4 {
        c[4]
    } else if g < 0.7 {
        c[6]
    } else {
        WHITE
    };
    l.set(-1.0, -7.0, kh);
    l.set(0.0, -7.0, kh);
    l.set(-1.0, -6.0, kh);
    l.set(0.0, -6.0, scale(kh, 0.85));
}

// the whole chest: past upright the lid stands behind the hoard, before that it covers it
fn paint_chest(l: &mut Offscreen, c: &[u32], w: &[u32], th: f64, g: f64) {
    if th > 1.2 {
        paint_lid(l, c, w, th, g);
        paint_hoard(l, c, w, g);
    } else {
        paint_hoard(l, c, w, g);
        paint_lid(l, c, w, th, g);
    }
    paint_front(l, c, w, g);
}

struct Ray {
    a: f64,
    len: f64,
    w: f64,
    d: f64,
    f: f64,
    ph: f64,
}

struct Loot {
    gem: bool,
    g: usize,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    t0: f64,
    up: bool,
    rest: bool,
    r: f64,
    ax: f64,
    spin: f64,
    vs: f64,
    settle: f64,
    ph: f64,
    pop: f64,
    gone: bool,
}

struct Ring {
    x: f64,
    y: f64,
    t0: f64,
}

struct PoofBit {
    x: f64,
    y: f64,
    c: u32,
    td: f64,
    mote: bool,
    done: bool,
}

struct Shake {
    dx: f64,
    hop: f64,
    lid: f64,
}

struct ChestOpen {
    c: Vec<u32>,
    w: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    loot: Vec<Loot>,
    rings: Vec<Ring>,
    bits: Vec<PoofBit>,
    dust: Particles,
    dust_c: u32,
    rays: Vec<Ray>,
    t: f64,
    opened: bool,
    poofed: bool,
    t_collect: f64,
    light: f64,
    sparks: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let w = fit(&o.ramp("wood"), 7);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![c[7], c[6], c[5], c[4]]),
        haze: Some(c[4]),
        ..Default::default()
    });
    let dust = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[5], c[5], c[4], c[3]]), ..Default::default() });
    // the rays that fan out of the open chest
    let nr = o.num("rays") as usize;
    let rl = o.num("ray_len");
    let rays = (0..nr)
        .map(|i| {
            let u = (i as f64 / (nr - 1) as f64) * 2.0 - 1.0;
            let a = u * 1.05 + r.range(-0.06, 0.06);
            let len = r.range(46.0, 64.0) * rl * (1.2 - 0.4 * u.abs());
            let w = r.range(0.035, 0.08);
            let d = r.range(0.0, 0.06);
            let f = r.range(5.0, 10.0);
            let ph = r.range(0.0, TAU);
            Ray { a, len, w, d, f, ph }
        })
        .collect();
    // the loot: coins and gems, launched in a fan out of the mouth
    let n = o.num("coins") as usize;
    let ng = o.num("gems") as usize;
    let (spread, toss, tc) = (o.num("spread"), o.num("toss"), o.num("hold"));
    let mut loot = Vec::new();
    for i in 0..n + ng {
        let gem = i >= n;
        let s = if i % 2 != 0 { 1.0 } else { -1.0 };
        let a = s * r.range(0.1, 0.5) * spread;
        let sp = r.range(190.0, 270.0) * toss;
        let x = r.range(-7.0, 7.0);
        let t0 = T_OPEN + 0.03 + r.range(0.0, 0.2);
        let ax = r.range(-0.6, 0.6);
        let spin = r.range(0.0, TAU);
        let vs = r.sign() * r.range(14.0, 24.0);
        let ph = r.next();
        loot.push(Loot {
            gem,
            g: if gem { (i - n) % GEMS.len() } else { 0 },
            x,
            y: -12.0,
            vx: js::sin(a) * sp,
            vy: -js::cos(a) * sp,
            t0,
            up: false,
            rest: false,
            r: if gem { 2.6 } else { 3.0 },
            ax,
            spin,
            vs,
            settle: 0.0,
            ph,
            pop: 0.0,
            gone: false,
        });
    }
    // they get picked up from the outside in
    let mut order: Vec<usize> = (0..loot.len()).collect();
    order.sort_by(|&a, &b| (loot[b].vx.abs() - loot[a].vx.abs()).partial_cmp(&0.0).unwrap());
    for (k, &i) in order.iter().enumerate() {
        loot[i].pop = tc + k as f64 * 0.04 + r.range(0.0, 0.02);
    }
    Box::new(ChestOpen {
        c,
        w,
        r,
        ps,
        lights: Lights::new(),
        loot,
        rings: Vec::new(),
        bits: Vec::new(),
        dust,
        dust_c: hex("#5e5068"),
        rays,
        t: 0.0,
        opened: false,
        poofed: false,
        t_collect: tc,
        light: o.num("glow"),
        sparks: o.num("pickup_sparks") as usize,
    })
}

impl ChestOpen {
    fn shake(&self) -> Shake {
        let t = self.t;
        let mut dx = 0.0;
        let mut hop = 0.0;
        let mut lid: f64 = 0.0;
        for [t0, s] in RATTLES {
            let u = t - t0;
            if !(0.0..=0.18).contains(&u) {
                continue;
            }
            let e = 1.0 - u / 0.18;
            dx += js::sin(u * 90.0) * 1.6 * s * e;
            if u < 0.06 && s > 0.5 {
                hop = 1.0;
            }
            lid = js::max(lid, js::max(0.0, js::sin(u * 38.0)) * 0.13 * s * e);
        }
        if (T_OPEN..T_OPEN + 0.08).contains(&t) {
            hop = 1.0;
        }
        // the last strain: the lid creeps up off the seam just before it bursts open
        let strain = smooth(T_OPEN - 0.14, T_OPEN, t);
        if t < T_OPEN {
            lid = js::max(lid, 0.07 * strain);
            dx += if strain > 0.2 { (if (t * 60.0).floor() % 2.0 != 0.0 { 1.0 } else { -1.0 }) * 0.6 } else { 0.0 };
        }
        Shake { dx: js::round(dx), hop, lid }
    }
    fn lid_angle(&self, lid: f64) -> f64 {
        let t = self.t;
        if t < T_OPEN {
            return lid;
        }
        let u = t - T_OPEN;
        let w = 30.0;
        let z = 0.55;
        let wd = w * (1.0f64 - z * z).sqrt();
        1.98 * (1.0 - js::exp(-z * w * u) * (js::cos(wd * u) + ((z * w) / wd) * js::sin(wd * u)))
    }
    // the light inside: it builds through the rattles, flares as the lid goes, then settles and fades
    fn inner(&self) -> f64 {
        let t = self.t;
        if t < T_OPEN {
            let mut k = 0.1 + 0.45 * smooth(0.0, T_OPEN, t) + 0.5 * smooth(T_OPEN - 0.14, T_OPEN, t);
            for [t0, s] in RATTLES {
                if t > t0 {
                    k += 0.45 * s * js::exp(-(t - t0) * 9.0);
                }
            }
            return k;
        }
        (0.62 + 0.3 * js::exp(-(t - T_OPEN) * 5.0)) * (1.0 - smooth(self.t_collect - 0.3, T_POOF, t)) + 0.05 * js::sin(t * 9.0)
    }
    fn ray_k(&self, r: &Ray) -> f64 {
        let t = self.t;
        let u = t - T_OPEN - r.d;
        if u < 0.0 {
            return 0.0;
        }
        ease::out_cubic(clamp01(u / 0.1)) * (1.0 - smooth(1.0, 2.1, u)) * (0.72 + 0.28 * js::sin(t * r.f + r.ph))
    }
}

impl Sim for ChestOpen {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let g = self.inner() * self.light;
        let lid0 = self.lid_angle(0.0);
        let Self { c, w, r, ps, lights, loot, rings, bits, dust, dust_c, .. } = self;
        let dc = *dust_c;
        for [t0, s] in RATTLES {
            if s > 0.5 && t - dt < t0 + 0.05 && t >= t0 + 0.05 {
                for i in 0..4 {
                    let sd = if i % 2 != 0 { 1.0 } else { -1.0 };
                    let x = sd * r.range(9.0, 13.0);
                    let vx = sd * r.range(20.0, 50.0);
                    let vy = -r.range(2.0, 8.0);
                    let life = r.range(0.3, 0.5);
                    let size = r.range(1.2, 2.2) * s;
                    ps.spawn(P::DUST, x, -1.0, vx, vy, life, dc, size, 0.0, 0);
                }
            }
        }
        // anticipation: motes of light squeeze out of the seam and the keyhole
        if t < T_OPEN && r.chance(g * 0.08) {
            let x = r.range(-11.0, 11.0);
            let vy = -r.range(8.0, 30.0);
            let life = r.range(0.3, 0.6);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            let size = r.range(0.4, 1.2);
            ps.spawn(P::STAR, x, -10.0, x * 1.5, vy, life, col, size, 0.0, 0);
        }
        if !self.opened && t >= T_OPEN {
            self.opened = true;
            lights.add(0.0, -18.0, 64.0, c[5], 0.45, 0.7);
            lights.add(0.0, -16.0, 22.0, WHITE, 0.35, 0.1);
            for _ in 0..7 {
                let a = -PI / 2.0 + r.range(-1.1, 1.1);
                let sp = r.range(120.0, 260.0);
                let x = r.range(-8.0, 8.0);
                let life = r.range(0.12, 0.26);
                ps.spawn(P::SPARK, x, -13.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..8 {
                let s = r.sign();
                let x = s * r.range(10.0, 14.0);
                let vx = s * r.range(30.0, 80.0);
                let vy = -r.range(2.0, 10.0);
                let life = r.range(0.4, 0.7);
                let size = r.range(1.6, 3.0);
                ps.spawn(P::DUST, x, -1.0, vx, vy, life, dc, size, 0.0, 0);
            }
        }
        // the hold: gold dust rising out of the hoard, twinkles in the light
        if t > T_OPEN && t < self.t_collect {
            if r.chance(0.22) {
                let x = r.range(-9.0, 9.0);
                let vx = r.range(-12.0, 12.0);
                let vy = -r.range(25.0, 60.0);
                let life = r.range(0.8, 1.5);
                let size = r.range(0.8, 1.6);
                ps.spawn(P::EMBER, x, -13.0, vx, vy, life, c[5], size, 0.0, 0);
            }
            if r.chance(0.12) {
                let a = r.range(-1.0, 1.0);
                let d = r.range(10.0, 40.0);
                let vy = -r.range(4.0, 12.0);
                let life = r.range(0.3, 0.7);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.5, 2.0);
                ps.spawn(P::STAR, js::sin(a) * d, -12.0 - js::cos(a) * d, 0.0, vy, life, col, size, 0.0, 0);
            }
        }
        // the loot flies, bounces and settles
        for it in loot.iter_mut() {
            if it.gone || t < it.t0 {
                continue;
            }
            it.up = true;
            if t >= it.pop + 0.13 {
                it.gone = true;
                let y = it.y - 6.0;
                let gm = &GEMS[it.g];
                if it.gem {
                    rings.push(Ring { x: it.x, y, t0: t });
                }
                lights.add(it.x, y, 18.0, if it.gem { gm[4] } else { c[5] }, 0.65, 0.25);
                for i in 0..self.sparks {
                    let a = r.range(0.0, TAU);
                    let sp = r.range(25.0, 55.0);
                    let life = r.range(0.3, 0.55);
                    let col = if i != 0 {
                        if it.gem {
                            gm[5]
                        } else {
                            c[6]
                        }
                    } else {
                        WHITE
                    };
                    let size = r.range(0.6, 1.5);
                    ps.spawn(P::STAR, it.x, y, js::cos(a) * sp - it.x * 0.25, js::sin(a) * sp - 20.0, life, col, size, 0.0, 0);
                }
                continue;
            }
            if it.rest {
                it.settle += dt;
                it.vx -= it.vx * 9.0 * dt;
                it.x = clamp(it.x + it.vx * dt, -74.0, 74.0);
                continue;
            }
            it.vy += 950.0 * dt;
            it.x += it.vx * dt;
            // keep the loot on the canvas: the far ones skid back off its edge
            if it.x.abs() > 74.0 {
                it.x = js::sign(it.x) * 74.0;
                it.vx *= -0.3;
            }
            it.y += it.vy * dt;
            it.spin += it.vs * dt;
            let bottom = it.y + it.r;
            if bottom >= -0.5 && it.vy > 0.0 {
                it.y = -0.5 - it.r;
                if it.vy > 110.0 {
                    let vx = r.range(-20.0, 20.0);
                    let vy = -r.range(4.0, 12.0);
                    let life = r.range(0.25, 0.45);
                    let size = r.range(1.0, 1.8);
                    ps.spawn(P::DUST, it.x, -1.0, vx, vy, life, dc, size, 0.0, 0);
                    if it.vy > 220.0 {
                        for _ in 0..2 {
                            let vx = r.range(-90.0, 90.0);
                            let vy = -r.range(60.0, 140.0);
                            let life = r.range(0.1, 0.22);
                            ps.spawn(P::SPARK, it.x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                        }
                        lights.add(it.x, -2.0, 9.0, c[5], 0.5, 0.12);
                    }
                    it.vy = -it.vy * 0.42;
                    it.vx *= 0.5;
                    it.vs *= 0.55;
                } else {
                    it.rest = true;
                    it.vy = 0.0;
                }
            }
        }
        rings.retain(|rg| t - rg.t0 <= 0.3);
        if !self.poofed && t >= T_POOF {
            // the empty chest dissolves from the lid down into rising gold dust
            self.poofed = true;
            lights.add(0.0, -12.0, 40.0, c[5], 0.5, 0.6);
            let mut l = Offscreen::new(40, 44);
            l.begin(-20.0, -32.0);
            paint_chest(&mut l, c, w, lid0, 0.3);
            l.outline(w[0], false);
            let f = &l.f;
            let mut top = 0.0;
            for (i, &cc) in f.color.iter().enumerate() {
                if cc != 0 {
                    top = js::min(top, (i / f.w) as f64 + f.oy as f64);
                }
            }
            for (i, &cc) in f.color.iter().enumerate() {
                if cc == 0 {
                    continue;
                }
                let x = (i % f.w) as f64 + f.ox as f64;
                let y = (i / f.w) as f64 + f.oy as f64;
                // (JS compares the frame's Uint32 color with W[0], an int32 from hex(): never equal)
                bits.push(PoofBit { x, y, c: cc, td: T_POOF + ((y - top) / -top) * 0.32 + rand!(x, y, 21) * 0.05, mote: rand!(x, y, 23) < 0.14, done: false });
            }
        }
        for b in bits.iter_mut() {
            if !b.done && t >= b.td {
                b.done = true;
                if b.mote {
                    let vx = r.range(-28.0, 28.0);
                    let vy = -r.range(14.0, 50.0);
                    let life = r.range(0.4, 0.8);
                    let size = r.range(0.5, 1.1);
                    dust.spawn(P::EMBER, b.x + 0.5, b.y + 0.5, vx, vy, life, c[5], size, 0.0, 0);
                }
            }
        }
        ps.update(dt);
        dust.update(dt);
        lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let t = self.t;
        if t < T_POOF + 0.2 {
            blob_shadow(p, 0.0, 15.0, 1.0 - smooth(T_POOF, T_POOF + 0.2, t), 0.0);
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(pixelfx::core::Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let (c, w, t) = (&self.c, &self.w, self.t);
        let g = self.inner() * self.light;
        let sh = self.shake();
        let th = self.lid_angle(sh.lid);
        // light on the floor and round the chest
        let open = if t >= T_OPEN { 1.0 } else { 0.0 };
        pool(p, 0.0, 0.0, 30.0 + 10.0 * g, 4.0, c[4], (0.1 + 0.18 * open) * g);
        p.glow(0.0, -16.0, 24.0 + 8.0 * g, c[4], (0.1 + 0.2 * open) * g);
        if t < T_POOF {
            let mut l = Offscreen::new(40, 44);
            l.begin(-20.0, -32.0);
            paint_chest(&mut l, c, w, th, js::min(1.2, g));
            l.outline(w[0], false);
            l.draw(p, sh.dx, -sh.hop, 1.0, None);
        } else {
            for b in &self.bits {
                if !b.done {
                    // (JS compares the Uint32 color with W[0], an int32 from hex(): never equal)
                    p.px(b.x, b.y, if b.td - t < 0.04 { c[6] } else { b.c });
                }
            }
        }
        // light leaking from the seam before it opens
        if t < T_OPEN {
            p.glow_line(-11.0, -9.5 - sh.hop, 11.0, -9.5 - sh.hop, 5.0, c[5], 0.22 * g);
            // light through the crack under the lid, growing as the hoard brightens
            if g > 0.35 && sh.lid < 0.015 {
                p.line(
                    -10.0 + sh.dx,
                    -10.0 - sh.hop,
                    9.0 + sh.dx,
                    -10.0 - sh.hop,
                    |u: f64| if (u - 0.5).abs() < 0.2 { WHITE } else { c[6] },
                    |u: f64| (g - 0.35) * 2.2 * (1.0 - (u - 0.5).abs() * 0.9),
                );
            }
            p.glow(sh.dx, -7.0 - sh.hop, 6.0, c[6], 0.35 * g);
            // each bump lifts the lid off the seam and light shoots out of the crack in thin rays
            if sh.lid > 0.015 {
                for i in 0..8 {
                    let x = -10.5 + i as f64 * 3.0 + sh.dx + (rand!(i, 3) - 0.5) * 1.5;
                    let a = -PI / 2.0 + (x / 11.0) * 1.25;
                    let l = (7.0 + rand!(i, (t * 30.0).floor(), 1) * 12.0) * js::min(1.0, sh.lid / 0.05);
                    let y0 = -10.0 - sh.hop;
                    p.line(
                        x,
                        y0,
                        x + js::cos(a) * l,
                        y0 + js::sin(a) * l,
                        |u: f64| if u < 0.25 { WHITE } else if u < 0.6 { c[6] } else { c[5] },
                        |u: f64| 1.15 - u,
                    );
                    p.glow_line(x, y0, x + js::cos(a) * l * 0.7, y0 + js::sin(a) * l * 0.7, 3.0, c[5], 0.25);
                }
            }
        }
        // the rays: wedges of light fanning out of the open chest
        for r in &self.rays {
            let k = self.ray_k(r);
            if k <= 0.01 {
                continue;
            }
            let ox = js::sin(r.a) * 7.0;
            let oy = -12.0;
            let dx = js::sin(r.a);
            let dy = -js::cos(r.a);
            let len = r.len * (0.88 + 0.12 * js::sin(t * r.f * 0.7 + r.ph));
            let tw = js::tan(r.w);
            let x1 = ox + dx * len;
            let y1 = oy + dy * len;
            p.shade(js::min(ox, x1) - 8.0, js::min(oy, y1) - 8.0, js::max(ox, x1) + 8.0, js::max(oy, y1) + 8.0, |x, y, out| {
                let rx = x - ox;
                let ry = y - oy;
                let d = rx * dx + ry * dy;
                if d < 0.0 || d > len {
                    return 0;
                }
                let q = (rx * dy - ry * dx).abs();
                let hw = 0.6 + d * tw;
                let f = if q < hw { 1.0 - 0.35 * (q / hw) } else { 0.65 * (1.0 - (q - hw) / 1.6) };
                if f <= 0.0 {
                    return 0;
                }
                out.l = if q < hw * 0.45 { c[6] } else { c[5] };
                out.k = k * 0.55 * f * js::pow(1.0 - d / len, 1.4) * smooth(5.0, 14.0, d);
                0
            });
        }
        // the release: a flare out of the mouth
        if (T_OPEN..T_OPEN + 0.2).contains(&t) {
            let a = (t - T_OPEN) / 0.2;
            flare(p, 0.0, -14.0, 22.0 * js::pow(1.0 - a, 1.4), 1.0 - a, c);
        }
        // the loot
        let mut il = Offscreen::new(16, 16);
        for it in &self.loot {
            if !it.up || it.gone {
                continue;
            }
            let gm = &GEMS[it.g];
            let pu = t - it.pop;
            let lift = if pu > 0.0 { 6.0 * ease::out_cubic(clamp01(pu / 0.1)) } else { 0.0 };
            let wh = pu > 0.095;
            let mut y = it.y - lift;
            let mut ax = it.ax;
            let mut spin = it.spin;
            let mut flat = false;
            if it.rest && !it.gem {
                // a coin falls flat with a wobble, then lies there as a lens of gold
                let wb = js::exp(-it.settle * 8.0) * js::cos(it.settle * 22.0).abs();
                ax = 0.0;
                spin = js::acos(clamp(0.5 + 0.5 * wb, 0.0, 1.0));
                flat = wb < 0.12;
                y = if flat { -1.5 - lift } else { -it.r * js::cos(spin) - lift };
            }
            if it.y > -10.0 {
                p.on(Layer::Back);
                blob_shadow(p, it.x, 3.0, 0.7 * (1.0 - clamp01(-it.y / 30.0)), 0.0);
                p.on(Layer::Base);
            }
            if it.gem {
                gemlet(&mut il, p, it.x, y, it.r, if it.rest { 0.4 * js::sign(it.vs) } else { it.spin }, gm, wh, 1.0);
            } else {
                coin(&mut il, p, if flat { js::round(it.x) + 0.5 } else { it.x }, y, it.r, ax, if flat { js::acos(0.5) } else { spin }, c, wh, 1.0, !flat);
            }
            p.glow(it.x, y, 9.0, if it.gem { gm[4] } else { c[5] }, if it.rest { 0.26 } else { 0.18 });
            p.glow(it.x, y, 3.0, WHITE, 0.12);
            // resting loot glints in turn
            if it.rest && t < it.pop {
                let u = (t * 0.9 + it.ph) % 1.0;
                if u < 0.16 {
                    let col = if it.gem { gm[5] } else { c[6] };
                    glint(p, it.x - 1.0, y - 1.5, 2.6 * js::sin((u / 0.16) * PI), col, 0.5, scale(col, 0.8));
                }
            }
        }
        for r in &self.rings {
            let k = (t - r.t0) / 0.3;
            let e = ease::out_cubic(k);
            p.ring(r.x, r.y, 2.0 + 5.0 * e, 1.0, if k < 0.3 { WHITE } else { c[6] }, 1.15 - k);
            p.glow(r.x, r.y, 12.0, c[5], 0.45 * (1.0 - k));
            if k < 0.5 {
                glint(p, r.x, r.y, 3.4 * (1.0 - k / 0.5), c[6], 0.55, scale(c[6], 0.8));
            }
        }
        self.ps.draw(p, Some(pixelfx::core::Pass::Front));
        self.dust.draw(p, None);
        self.lights.draw(p);
    }
}
