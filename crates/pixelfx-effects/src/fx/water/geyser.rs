// The column (a banded white core, strands running through it, light down its length) and the slam with its
// floor ring follow Sprite Fusion's open-source holy-light (https://www.spritefusion.com/pixel-art-vfx/holy-light),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{billow, both, drops_reach, lace, puff_reach, rg, ring, ring_reach, thrown, up, Drop, Drops, Launch, Mist, Puff, RingOpts, RippleOpts, Ripples, Spray};
use pixelfx::core::bounds::{box_reach, ellipse_reach, flake, glow_reach, halo_reach, reach, rect, sweep, twinkle, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Geyser",
        desc: "A pool heaves and burbles faster and faster, then blasts a white column of water skyward with a churning foam head; it rains back down in drops and steam, slumps and sputters out.",
        tags: &["water", "geyser", "eruption", "steam", "column", "nature", "one-shot"],
        canvas: reach!(extent),
        duration: 5.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "height": 100,
            "width": 1,
            "blast": 44,
            "blast_steam": 12,
            "spray": 1,
            "steam": 1,
            "rain": 40,
            "column_glow": 1,
            "blast_glow": 1,
            "steam_glow": 1,
            "seed": 4
        }"##,
        steps: &[("width", Step::Num(0.05)), ("spray", Step::Num(0.1)), ("steam", Step::Num(0.1)), ("column_glow", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Column height", group: "Column", help: "How high the water column blasts.", kind: ControlKind::Num { min: 50.0, max: 125.0, step: 1.0 } },
            Control { key: "width", label: "Column width", group: "Column", help: "How thick the column is.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.05 } },
            Control { key: "spray", label: "Spray", group: "Column", help: "How much spray and foam the column sheds while it holds.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("column_glow", "Column"),
            Control { key: "blast", label: "Blast drops", group: "Blast", help: "Drops flung high when it erupts.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "blast_steam", label: "Blast steam", group: "Blast", help: "Clouds of steam rolling out at the eruption.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "steam", label: "Steam", group: "Steam", help: "How much steam pours off the head.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "rain", label: "Collapse rain", group: "Steam", help: "Drops that rain down when the head falls apart.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control::glow("steam_glow", "Steam"),
            Control { key: "palette", label: "Water colours", group: "Colour", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SY: f64 = 0.22;
const G: f64 = 820.0;
const ERUPT: f64 = 1.15;
const FALL: f64 = 2.6;
const GONE: f64 = 3.3;
// small spurts while it builds, and the sputters after: [time, height]
const SPURTS: [[f64; 2]; 6] = [[0.46, 7.0], [0.72, 12.0], [0.92, 9.0], [1.04, 15.0], [GONE + 0.15, 15.0], [GONE + 0.55, 8.0]];
const DIRS5: [[f64; 2]; 5] = [[1.0, 0.0], [-1.0, 0.0], [0.7, -0.7], [-0.7, -0.7], [0.0, -1.0]];
const DRAG: f64 = 0.35;

// the column: its half-width, the rows above its top the shade covers, and the pixels it, its head and the mound can
// put inside one block of the halo's cells
const COLUMN_HALF: f64 = 22.0;
const COLUMN_TOP: f64 = 2.0;
const COLUMN_PX: f64 = 1000.0;
const MOUND_PX: f64 = 60.0;
// the lights with no pixels of their own, on the vent and the pool (y, radius, strength): the column's
const BASE_LIGHT: (f64, f64, f64) = (-2.0, 46.0, 0.24);
const POOL_LIGHT: (f64, f64, f64) = (2.0, 60.0, 0.12);
// the blast's burst at the vent: the circle's (y, radius) and the ellipse's (rx, ry) and the pixels it can put inside
// one block of the halo's cells; the pixels of a drop, and of a ring or a landing's plink
const BURST: [f64; 4] = [-4.0, 7.0, 12.0, 2.6];
const BURST_PX: f64 = 150.0;
const DROP_PX: f64 = 6.0;
const RINGS_PX: f64 = 40.0;
// its ring's reach and the ring thrown across the ground (start, growth)
const BLAST_RING: f64 = 40.0;
const WAVE: [f64; 2] = [6.0, 42.0];
// the build-up: bubbles burst on the mound within `POP_R` of the vent, `POP_Y` up the page, of size `POP_SIZE`, their
// dots flying `POP_OUT` out; each throws a ring (`POP_RING`) and drops (vx, vz, vh) from `POP_H` up, and a puff
const POP_R: f64 = 7.0;
const POP_Y: [f64; 2] = [1.0, 3.0];
const POP_SIZE: [f64; 2] = [1.0, 2.0];
const POP_OUT: f64 = 3.0;
const POP_RING: [f64; 2] = [5.0, 9.0];
const POP_DROP: [[f64; 2]; 3] = [[-25.0, 25.0], [-15.0, 15.0], [50.0, 120.0]];
const POP_H: f64 = 2.0;
const SMALL_LIFE: f64 = 1.0;
/// puffs (x across, y up the page, vx across, vy up the page): off the mound
const MOUND: Puff = Puff { x: [-8.0, 8.0], y: [1.0, 5.0], vx: [-10.0, 10.0], vy: [6.0, 18.0], r1: [5.0, 9.0], life: [0.9, 1.5], a: 0.22 };
// the spurts: speed, speed up, and the height of the drop's start (of the spurt's)
const SPURT_V: [f64; 2] = [10.0, 40.0];
const SPURT_VH: [f64; 2] = [20.0, 90.0];
const SPURT_H: f64 = 0.8;
// the blast: how far from the vent the drops start, their speed, height and speed up
const BLAST_AT: f64 = 3.0;
const BLAST_V: [f64; 2] = [30.0, 120.0];
const BLAST_H: [f64; 2] = [2.0, 10.0];
const BLAST_VH: [f64; 2] = [180.0, 400.0];
/// puffs (x and vx to either side, y and vy up the page): the blast's steam
const BLAST_STEAM: Puff = Puff { x: [3.0, 9.0], y: [1.0, 6.0], vx: [30.0, 80.0], vy: [4.0, 18.0], r1: [9.0, 14.0], life: [1.2, 1.9], a: 0.3 };
/// spray (y up the page): the blast's stars
const BLAST_STAR: Spray = Spray { x: [-16.0, 16.0], y: [8.0, 80.0], vx: [-10.0, 10.0], vy: [-6.0, -6.0], life: [0.3, 0.7], size: [1.0, 2.6] };
// holding: the head's drops (where they start across and along, above the head, their speed and speed up)
const HOLD_AT: [[f64; 2]; 2] = [[-9.0, 9.0], [-4.0, 4.0]];
const HOLD_H: [f64; 2] = [-8.0, 3.0];
const HOLD_V: [f64; 2] = [10.0, 60.0];
const HOLD_VH: [f64; 2] = [-40.0, 60.0];
/// puffs (y from the head, vy up the page; x across, on the head; or x and vx to either side, y and vy up from the vent)
const HEAD_STEAM: Puff = Puff { x: [-8.0, 8.0], y: [-6.0, 2.0], vx: [-34.0, 34.0], vy: [14.0, 34.0], r1: [8.0, 13.0], life: [0.9, 1.4], a: 0.2 };
const EDGE_STEAM: Puff = Puff { x: [3.0, 9.0], y: [1.0, 6.0], vx: [20.0, 50.0], vy: [2.0, 10.0], r1: [8.0, 12.0], life: [1.0, 1.6], a: 0.22 };
// flakes: how high up the column they start (from the bottom, of the height), across (base, spread), their speed
// across (to either side) and up/down, life and size
const FLAKE_H: [f64; 2] = [8.0, 0.95];
const FLAKE_X: [f64; 2] = [3.0, 6.0];
const FLAKE_VX: [f64; 2] = [10.0, 45.0];
const FLAKE_VY: [f64; 2] = [-20.0, 10.0];
const FLAKE_LIFE: [f64; 2] = [0.6, 1.2];
const FLAKE_SIZE: [f64; 2] = [0.6, 1.3];
/// rings the head sends across the pool (where from), and the stars on the column (y up the page; to `y.1` past the head)
const HOLD_RING_AT: [f64; 2] = [-2.0, 2.0];
const HEAD_STAR: Spray = Spray { x: [-14.0, 14.0], y: [10.0, 0.0], vx: [-6.0, 6.0], vy: [-4.0, -4.0], life: [0.25, 0.55], size: [0.8, 2.2] };
const HEAD_STAR_UP: f64 = 8.0;
// the collapse's rain (where it starts, from the head, its speed and speed up) and its steam (y from the top of the
// column, x across)
const RAIN_AT: [[f64; 2]; 2] = [[-6.0, 6.0], [-3.0, 3.0]];
const RAIN_H: [f64; 2] = [-8.0, 4.0];
const RAIN_V: [f64; 2] = [15.0, 80.0];
const RAIN_VH: [f64; 2] = [-40.0, 60.0];
const COLLAPSE_STEAM: Puff = Puff { x: [-8.0, 8.0], y: [-6.0, 6.0], vx: [-34.0, 34.0], vy: [10.0, 26.0], r1: [9.0, 13.0], life: [0.8, 1.2], a: 0.18 };
// where a drop lands: the ring's radius (dry, in the pool) and its growth per size, and the plink's height; and
// the drops it splits into (speed, speed up, and the height they start at)
const LAND_R: (f64, f64) = (1.5, 2.5);
const LAND_S: f64 = 1.6;
const SIZE_MAX: f64 = 3.0;
const PLINK_H: f64 = 3.0;
const SPLIT_V: [f64; 2] = [8.0, 28.0];
const SPLIT_VH: [f64; 2] = [45.0, 95.0];
const SPLIT_H: f64 = 0.5;

// the pool and its lights, the column (to its full height) and what it lights, the burst, the
// rings, and everything thrown: drops (run through the sim, with the drops they split into and where they land),
// mist, stars and flakes. What a setting switches off adds nothing.
fn extent(o: &Opts) -> Extent {
    let hmax = o.num("height");
    let (cg, bg) = (o.num("column_glow"), o.num("blast_glow"));
    let (spray, steam) = (o.num("spray"), o.num("steam"));
    let (blast, blast_steam, rain) = (o.num("blast"), o.num("blast_steam"), o.num("rain"));
    let pool = (0..=500).map(|i| pool_r(i as f64 / 100.0)).fold(0.0, f64::max);
    let mut e = ellipse_reach(0.0, 0.0, pool, pool * SY);
    for (y, r, k) in [BASE_LIGHT, POOL_LIGHT] {
        e = e.union(glow_reach(0.0, y, r, k * cg));
    }
    // the burst at the vent
    let burst = reach(0.0, BURST[0], BURST[1]).union(ellipse_reach(0.0, 0.0, BURST[2], BURST[3]));
    e = e.union(halo_reach(burst, BURST_PX, bg));
    // the column, with its head and the mound it grows from, and what they light
    let column = box_reach(-COLUMN_HALF, -hmax - COLUMN_TOP, COLUMN_HALF, 0.0);
    e = e.union(column).union(halo_reach(column, COLUMN_PX, cg));
    e = e.union(halo_reach(ellipse_reach(0.0, -3.0, 8.0, 6.0), MOUND_PX, cg));
    // the rings: the blast's, the wave, the head's across the pool, the bubbles'
    let mut rings = ring_reach(0.0, 0.0, BLAST_RING, SY, 0.0);
    rings = rings.union(ring_reach(0.0, 0.5, WAVE[0] + WAVE[1], SY, 0.0));
    rings = rings.union(sweep(ring_reach(0.0, 0.0, pool, SY, 0.0), HOLD_RING_AT, [HOLD_RING_AT[0] * SY, HOLD_RING_AT[1] * SY]));
    rings = rings.union(sweep(ring_reach(0.0, 0.0, POP_RING[1], SY, 0.0), [-POP_R, POP_R], [-POP_R * SY, POP_R * SY]));
    e = e.union(rings).union(halo_reach(rings, RINGS_PX, bg));
    // the bubbles' dots, `POP_SIZE.1 + POP_OUT` out from where they burst
    let out = POP_SIZE[1] + POP_OUT;
    e = e.union(rect([-POP_R - out, POP_R + out], [-POP_R * SY - POP_Y[1] - out, POP_R * SY - POP_Y[0] + out]).grow(0.5));
    // the drops
    let long = Drop::DEFAULT.life;
    let spurt_h = SPURTS.iter().fold(0.0, |m, s| js::max(m, s[1])) * SPURT_H;
    let mut launches = vec![
        Launch { x: [-POP_R, POP_R], z: [-POP_R, POP_R], h: [POP_H; 2], vx: POP_DROP[0], vz: POP_DROP[1], vh: POP_DROP[2], s: 1.0, life: SMALL_LIFE },
        thrown([0.0; 2], [0.0; 2], [0.0, spurt_h], SPURT_V, SPURT_VH, 2.0, long),
    ];
    if blast > 0.0 {
        launches.push(thrown([-BLAST_AT, BLAST_AT], [-BLAST_AT, BLAST_AT], BLAST_H, BLAST_V, BLAST_VH, SIZE_MAX, long));
    }
    if spray > 0.0 {
        launches.push(thrown(HOLD_AT[0], HOLD_AT[1], [0.0, hmax + HOLD_H[1]], HOLD_V, HOLD_VH, SIZE_MAX, long));
    }
    if rain > 0.0 {
        launches.push(thrown(RAIN_AT[0], RAIN_AT[1], [0.0, hmax + RAIN_H[1]], RAIN_V, RAIN_VH, SIZE_MAX, long));
    }
    let (mut lx, mut lz) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    let hull = |a: [f64; 2], b: [f64; 2]| [a[0].min(b[0]), a[1].max(b[1])];
    let drops_px = DROP_PX * (blast + rain + 30.0) / 3.0;
    for l in &launches {
        let (fly, x, z) = drops_reach(SY, G, DRAG, l);
        e = e.union(fly).union(halo_reach(fly, drops_px, bg));
        (lx, lz) = (hull(lx, x), hull(lz, z));
    }
    // the big ones split into small ones where they land
    let split = thrown(lx, lz, [SPLIT_H; 2], SPLIT_V, SPLIT_VH, 1.0, SMALL_LIFE);
    let (fly, x, z) = drops_reach(SY, G, DRAG, &split);
    e = e.union(fly).union(halo_reach(fly, drops_px, bg));
    (lx, lz) = (hull(lx, x), hull(lz, z));
    // and make a ring and a plink where they land
    let land = ring_reach(0.0, 0.0, LAND_R.1 + LAND_S * SIZE_MAX, SY, 0.0).union(rect([0.0; 2], [-PLINK_H - 1.0, 0.0]).grow(0.5));
    let land = sweep(land, lx, [lz[0] * SY, lz[1] * SY]);
    e = e.union(land).union(halo_reach(land, RINGS_PX, bg));
    // the mist
    e = e.union(puff_reach(&MOUND, MOUND.x, up(MOUND.y), MOUND.vx, up(MOUND.vy)));
    e = e.union(puff_reach(&COLLAPSE_STEAM, COLLAPSE_STEAM.x, [-hmax + COLLAPSE_STEAM.y[0], COLLAPSE_STEAM.y[1]], COLLAPSE_STEAM.vx, up(COLLAPSE_STEAM.vy)));
    if blast_steam > 0.0 {
        e = e.union(puff_reach(&BLAST_STEAM, both(BLAST_STEAM.x), up(BLAST_STEAM.y), both(BLAST_STEAM.vx), up(BLAST_STEAM.vy)));
    }
    if steam > 0.0 {
        e = e.union(puff_reach(&HEAD_STEAM, HEAD_STEAM.x, [-hmax + HEAD_STEAM.y[0], HEAD_STEAM.y[1]], HEAD_STEAM.vx, up(HEAD_STEAM.vy)));
        e = e.union(puff_reach(&EDGE_STEAM, both(EDGE_STEAM.x), up(EDGE_STEAM.y), both(EDGE_STEAM.vx), up(EDGE_STEAM.vy)));
    }
    // the stars and flakes
    e = e.union(twinkle(&Fly::over(BLAST_STAR.x, up(BLAST_STAR.y), BLAST_STAR.vx, BLAST_STAR.vy, BLAST_STAR.life[1]), BLAST_STAR.size[1]));
    if spray > 0.0 {
        e = e.union(twinkle(&Fly::over(HEAD_STAR.x, [-hmax - HEAD_STAR_UP, -HEAD_STAR.y[0]], HEAD_STAR.vx, HEAD_STAR.vy, HEAD_STAR.life[1]), HEAD_STAR.size[1]));
        let across = FLAKE_X[0] + FLAKE_X[1];
        e = e.union(flake(&Fly::over([-across, across], [-hmax * FLAKE_H[1], -FLAKE_H[0]], both(FLAKE_VX), FLAKE_VY, FLAKE_LIFE[1])));
    }
    e
}

struct Pop {
    x: f64,
    y: f64,
    age: f64,
    r: f64,
}
struct Plink {
    x: f64,
    y: f64,
    s: f64,
    age: f64,
}

struct Geyser {
    c: Vec<u32>,
    r: Rng,
    hmax: f64,
    s: f64,
    ps: Particles,
    mist: Mist,
    rings: Ripples,
    plinks: Vec<Plink>,
    pops: Vec<Pop>,
    v0: f64,
    t: f64,
    drops: Drops,
    done_spurt: [bool; 6],
    done_erupt: bool,
    done_collapse: bool,
    wd: f64,
    blast: usize,
    blast_steam: usize,
    spray: f64,
    steam: f64,
    rain: usize,
    column_glow: f64,
    blast_glow: f64,
    steam_glow: f64,
}

fn pool_r(tt: f64) -> f64 {
    (12.0 + 7.0 * smooth(0.0, 1.0, tt) + 15.0 * ease::out_cubic(clamp01((tt - ERUPT) / 1.2))) * (1.0 - 0.25 * smooth(GONE, 4.6, tt))
}
fn pool_k(tt: f64) -> f64 {
    smooth(0.0, 0.2, tt) * (1.0 - smooth(4.0, 4.85, tt))
}
fn head(tt: f64) -> f64 {
    smooth(ERUPT + 0.08, ERUPT + 0.3, tt) * (1.0 - smooth(FALL + 0.1, FALL + 0.45, tt))
}
fn spurt(tt: f64) -> f64 {
    let mut h = 0.0;
    for [s0, hs] in SPURTS {
        h = js::max(h, hs * js::sin(PI * clamp01((tt - s0) / 0.2)));
    }
    h
}
/// `once(key, at)`: true the first time t reaches at.
fn once(done: &mut bool, t: f64, at: f64) -> bool {
    if !*done && t >= at {
        *done = true;
        true
    } else {
        false
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let hmax = o.num("height");
    let s = o.num("seed");
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ..Default::default() });
    ps.glow[P::STAR as usize] = o.num("blast_glow");
    let v0 = (2.0 * G * hmax).sqrt();
    Box::new(Geyser {
        c,
        r,
        hmax,
        s,
        ps,
        mist: Mist::new(),
        rings: Ripples::new(SY),
        plinks: Vec::new(),
        pops: Vec::new(),
        v0,
        t: 0.0,
        drops: Drops::new(SY, G, DRAG),
        done_spurt: [false; 6],
        done_erupt: false,
        done_collapse: false,
        wd: o.num("width"),
        blast: o.num("blast") as usize,
        blast_steam: o.num("blast_steam") as usize,
        spray: o.num("spray"),
        steam: o.num("steam"),
        rain: o.num("rain") as usize,
        column_glow: o.num("column_glow"),
        blast_glow: o.num("blast_glow"),
        steam_glow: o.num("steam_glow"),
    })
}

impl Geyser {
    // how tall the column stands: a fast blast, surging while it holds, slumping when the pressure goes
    fn top(&self, tt: f64) -> f64 {
        if tt < ERUPT || tt > GONE {
            return 0.0;
        }
        self.hmax * ease::out_cubic(clamp01((tt - ERUPT) / 0.3)) * (0.93 + 0.07 * noise(tt * 2.2, self.s)) * (1.0 - ease::in_quad(clamp01((tt - FALL) / (GONE - FALL))))
    }
    fn emit(&self, rate: f64, dt: f64) -> bool {
        self.r.chance(js::min(1.0, rate * dt))
    }

    // the column: a white core banded out to blue edges, shadowed on the right; 1 px strands
    fn column(&self, p: &mut Painter, hh: f64, thin: f64) {
        if hh < 1.0 {
            return;
        }
        let (t, s, v0, hmax) = (self.t, self.s, self.v0, self.hmax);
        let c = &self.c;
        let tau = |h: f64| (v0 - js::max(0.0, v0 * v0 - 2.0 * G * js::min(h, hmax * 0.96)).sqrt()) / G;
        let lv = [WHITE, c[6], c[5], c[4], c[3]];
        p.glowing(self.column_glow, |p| p.shade(-COLUMN_HALF, -hh - COLUMN_TOP, COLUMN_HALF, 0.0, |x, y, out| {
            let h = -y;
            let v = h / hh;
            let sway = noise(t * 1.6 + h * 0.025, s + 5.0) * 2.5 * v;
            let rag = noise2(h * 0.2 - t * 11.0, if x < sway { 3.0 } else { 7.0 }, s + 6.0) * (0.5 + 1.8 * v);
            let w = (3.6 + 7.5 * js::pow(v, 1.8)) * thin + rag;
            let q = (x - sway) / js::max(1.0, w);
            let aq = q.abs();
            if aq > 1.0 {
                return 0;
            }
            let xf = x.floor();
            let streak = noise2(xf * 1.618 + 0.3, (tau(h) - t) * 14.0, s);
            let body = noise2(((x + 40.0) / 2.0).floor() * 2.3, (tau(h) - t) * 5.0, s + 1.0);
            let mut lvl: i32 = if aq < 0.42 {
                0
            } else if aq < 0.7 {
                1
            } else if aq < 0.9 {
                2
            } else {
                3
            };
            if q > 0.38 {
                lvl += 1;
            }
            if streak > 0.28 {
                lvl -= 1;
            }
            if body < -0.4 {
                lvl += 1;
            }
            out.c = lv[lvl.clamp(0, 4) as usize];
            0
        }));
    }

    // the head: water boiling over at the top and falling back round the column in an umbrella of streaks
    fn foam_head(&self, p: &mut Painter, hh: f64, k: f64, back: bool) {
        if k <= 0.01 || hh < 4.0 {
            return;
        }
        let (t, s) = (self.t, self.s);
        let c = &self.c;
        if back {
            // the umbrella: streaks pouring off the rim of the head, running down and thinning out
            for i in 0..16 {
                let side = if i % 2 != 0 { 1.0 } else { -1.0 };
                let x0 = side * (5.0 + 9.0 * rand!(i, s + 20.0)) * k;
                let len = (14.0 + 26.0 * rand!(i, s + 21.0)) * k;
                let speed = 70.0 + 50.0 * rand!(i, s + 22.0);
                for j in 0..3 {
                    let f = (t * speed / len + j as f64 / 3.0 + rand!(i, s + 23.0)) % 1.0;
                    let y0 = -hh + 2.0 + f * len;
                    let x = x0 + side * f * f * 6.0;
                    let l = 1.0 + 4.0 * f * (1.0 - f) * 2.0;
                    if f < 0.85 {
                        p.line(
                            x,
                            y0,
                            x + side * 0.6,
                            y0 + l,
                            if f < 0.4 {
                                c[6]
                            } else if f < 0.7 {
                                c[5]
                            } else {
                                c[4]
                            },
                            1.0,
                        );
                    }
                }
            }
        }
        let dim = [c[0], c[1], c[2], c[3], c[3], c[4], c[5], c[5]];
        // the boiling head throws light where it is in front of the column
        p.glowing(if back { 0.0 } else { self.column_glow }, |p| {
            for i in 0..12 {
                let fi = i as f64;
                let a = (fi / 12.0) * TAU + t * (if i % 2 != 0 { 1.3 } else { -1.1 });
                let z = js::sin(a);
                if (z < 0.0) != back {
                    continue;
                }
                let rho = (3.0 + 7.0 * rand!(i, s)) * k;
                let x = js::cos(a) * rho * 1.25 + noise(t * 3.0 + fi, s + 8.0) * 2.5;
                let y = -hh + z * rho * 0.45 + (rho / 10.0) * 4.0 - 4.0 * (1.0 - rho / (10.0 * k)) + noise(t * 3.0 + fi + 50.0, s + 9.0) * 2.5;
                let r = (2.0 + 2.6 * rand!(i, s + 2.0) + 0.7 * js::sin(t * 7.0 + fi)) * k;
                if back {
                    billow(p, x, y, r, &dim, 1.0);
                } else {
                    p.circle(x + r * 0.15, y + r * 0.25, r, c[4], 1.0);
                    p.circle(x, y, r * 0.82, if rho > 6.0 * k { c[5] } else { c[6] }, 1.0);
                    p.circle(x - r * 0.25, y - r * 0.3, r * 0.5, WHITE, 1.0);
                }
            }
        });
    }
}

impl Sim for Geyser {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let hh = self.top(t);
        let hk = head(t);
        let k = t / ERUPT;
        let r = self.r.clone();
        let c = self.c.clone();
        // building: bubbles burst on the heaving mound, faster and faster, steam starts to lift
        if t < ERUPT && self.emit(1.5 + 9.0 * k * k, dt) {
            let a = r.range(0.0, TAU);
            let rr = r.range(0.0, POP_R);
            let x = js::cos(a) * rr;
            let z = js::sin(a) * rr;
            let py = z * SY - rg(&r, POP_Y);
            let pr = rg(&r, POP_SIZE);
            self.pops.push(Pop { x, y: py, age: 0.0, r: pr });
            let r1 = rg(&r, POP_RING);
            self.rings.add(x, z, 1.0, r1, 0.55, &RippleOpts { n: 1.0, k: 0.85, ..RippleOpts::DEFAULT });
            let mut i = 0.0;
            while i < r.int(1.0, 3.0) {
                let vx = rg(&r, POP_DROP[0]);
                let vz = rg(&r, POP_DROP[1]);
                let vh = rg(&r, POP_DROP[2]);
                self.drops.add(Drop { x, z, h: POP_H, vx, vz, vh, s: 1.0, small: true, life: SMALL_LIFE, ..Drop::DEFAULT });
                i += 1.0;
            }
        }
        if t < ERUPT && self.emit(3.0 + 7.0 * k, dt) {
            let x = rg(&r, MOUND.x);
            let y = -rg(&r, MOUND.y);
            let vx = rg(&r, MOUND.vx);
            let vy = -rg(&r, MOUND.vy);
            let r1 = rg(&r, MOUND.r1);
            let life = rg(&r, MOUND.life);
            self.mist.add(x, y, vx, vy, 2.0, r1, life, c[6], MOUND.a, 0.0);
        }
        for (si, [s0, hs]) in SPURTS.iter().copied().enumerate() {
            if once(&mut self.done_spurt[si], t, s0 + 0.08) {
                let n = 3.0 + js::round(hs / 4.0);
                let mut i = 0.0;
                while i < n {
                    let a = r.range(0.0, TAU);
                    let v = rg(&r, SPURT_V);
                    let vh = rg(&r, SPURT_VH);
                    let sz = if r.chance(0.3) { 2.0 } else { 1.0 };
                    self.drops.add(Drop { x: 0.0, z: 0.0, h: hs * SPURT_H, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, ..Drop::DEFAULT });
                    i += 1.0;
                }
            }
        }
        if once(&mut self.done_erupt, t, ERUPT) {
            // the blast: a ring thrown across the ground, water flung high, steam rolling out
            self.rings.add(0.0, 0.0, 6.0, BLAST_RING, 1.2, &RippleOpts { n: 2.0, gap: 3.0, k: 1.2, hot: 0.12, glint: 1.0, ..RippleOpts::DEFAULT });
            for _ in 0..self.blast {
                let a = r.range(0.0, TAU);
                let v = rg(&r, BLAST_V);
                let h = rg(&r, BLAST_H);
                let vh = rg(&r, BLAST_VH);
                let sz = if r.chance(0.15) {
                    3.0
                } else if r.chance(0.35) {
                    2.0
                } else {
                    1.0
                };
                let delay = r.range(0.0, 0.12);
                self.drops.add(Drop { x: js::cos(a) * BLAST_AT, z: js::sin(a) * BLAST_AT, h, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, delay, ..Drop::DEFAULT });
            }
            for i in 0..self.blast_steam {
                let sd = if i % 2 != 0 { 1.0 } else { -1.0 };
                let x = sd * rg(&r, BLAST_STEAM.x);
                let y = -rg(&r, BLAST_STEAM.y);
                let vx = sd * rg(&r, BLAST_STEAM.vx);
                let vy = -rg(&r, BLAST_STEAM.vy);
                let r1 = rg(&r, BLAST_STEAM.r1);
                let life = rg(&r, BLAST_STEAM.life);
                let col = if r.chance(0.5) { c[6] } else { WHITE };
                let delay = r.range(0.0, 0.15);
                self.mist.add(x, y, vx, vy, 3.0, r1, life, col, BLAST_STEAM.a, delay);
            }
            for _ in 0..14 {
                let x = rg(&r, BLAST_STAR.x);
                let y = -rg(&r, BLAST_STAR.y);
                let vx = rg(&r, BLAST_STAR.vx);
                let life = rg(&r, BLAST_STAR.life);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = rg(&r, BLAST_STAR.size);
                let delay = r.range(0.05, 0.5);
                self.ps.spawn(P::STAR, x, y, vx, BLAST_STAR.vy[0], life, col, size, delay, 0);
            }
        }
        // holding: the head sheds drops that rain back down, spray hangs off the column, steam pours off the top
        if hk > 0.0 {
            if self.emit(60.0 * hk * self.spray, dt) {
                let a = r.range(0.0, TAU);
                let v = rg(&r, HOLD_V);
                let x = rg(&r, HOLD_AT[0]);
                let z = rg(&r, HOLD_AT[1]);
                let h = hh + rg(&r, HOLD_H);
                let vh = rg(&r, HOLD_VH);
                let sz = if r.chance(0.08) {
                    3.0
                } else if r.chance(0.3) {
                    2.0
                } else {
                    1.0
                };
                self.drops.add(Drop { x, z, h, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, ..Drop::DEFAULT });
            }
            if self.emit(9.0 * hk * self.steam, dt) {
                let x = rg(&r, HEAD_STEAM.x);
                let y = -hh + rg(&r, HEAD_STEAM.y);
                let vx = rg(&r, HEAD_STEAM.vx);
                let vy = -rg(&r, HEAD_STEAM.vy);
                let r1 = rg(&r, HEAD_STEAM.r1);
                let life = rg(&r, HEAD_STEAM.life);
                let col = if r.chance(0.6) { c[6] } else { WHITE };
                self.mist.add(x, y, vx, vy, 3.0, r1, life, col, HEAD_STEAM.a, 0.0);
            }
            if self.emit(5.0 * hk * self.steam, dt) {
                let x = r.sign() * rg(&r, EDGE_STEAM.x);
                let y = -rg(&r, EDGE_STEAM.y);
                let vx = r.sign() * rg(&r, EDGE_STEAM.vx);
                let vy = -rg(&r, EDGE_STEAM.vy);
                let r1 = rg(&r, EDGE_STEAM.r1);
                let life = rg(&r, EDGE_STEAM.life);
                self.mist.add(x, y, vx, vy, 3.0, r1, life, c[6], EDGE_STEAM.a, 0.0);
            }
            if self.emit(40.0 * hk * self.spray, dt) {
                let sd = r.sign();
                let h2 = r.range(FLAKE_H[0], hh * FLAKE_H[1]);
                let vx = sd * rg(&r, FLAKE_VX);
                let vy = rg(&r, FLAKE_VY);
                let life = rg(&r, FLAKE_LIFE);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = rg(&r, FLAKE_SIZE);
                self.ps.spawn(P::FLAKE, sd * (FLAKE_X[0] + FLAKE_X[1] * js::pow(h2 / hh, 1.8)), -h2, vx, vy, life, col, size, 0.0, 0);
            }
            if self.emit(4.0 * hk, dt) {
                let x = rg(&r, HOLD_RING_AT);
                let z = rg(&r, HOLD_RING_AT);
                let r1 = pool_r(t) * r.range(0.7, 1.0);
                self.rings.add(x, z, 4.0, r1, 0.9, &RippleOpts { n: 1.0, k: 0.8, ..RippleOpts::DEFAULT });
            }
            if self.emit(7.0 * hk * self.spray, dt) {
                let x = rg(&r, HEAD_STAR.x);
                let y = -r.range(HEAD_STAR.y[0], hh + HEAD_STAR_UP);
                let vx = rg(&r, HEAD_STAR.vx);
                let life = rg(&r, HEAD_STAR.life);
                let col = if r.chance(0.4) { WHITE } else { c[6] };
                let size = rg(&r, HEAD_STAR.size);
                self.ps.spawn(P::STAR, x, y, vx, HEAD_STAR.vy[0], life, col, size, 0.0, 0);
            }
        }
        if once(&mut self.done_collapse, t, FALL + 0.12) {
            // the head falls apart: a heavy rain of drops all at once
            for _ in 0..self.rain {
                let a = r.range(0.0, TAU);
                let v = rg(&r, RAIN_V);
                let x = rg(&r, RAIN_AT[0]);
                let z = rg(&r, RAIN_AT[1]);
                let h = self.top(t) + rg(&r, RAIN_H);
                let vh = rg(&r, RAIN_VH);
                let sz = if r.chance(0.12) {
                    3.0
                } else if r.chance(0.35) {
                    2.0
                } else {
                    1.0
                };
                let delay = r.range(0.0, 0.25);
                self.drops.add(Drop { x, z, h, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, delay, ..Drop::DEFAULT });
            }
            for _ in 0..6 {
                let x = rg(&r, COLLAPSE_STEAM.x);
                let y = -self.top(t) + rg(&r, COLLAPSE_STEAM.y);
                let vx = rg(&r, COLLAPSE_STEAM.vx);
                let vy = -rg(&r, COLLAPSE_STEAM.vy);
                let r1 = rg(&r, COLLAPSE_STEAM.r1);
                let life = rg(&r, COLLAPSE_STEAM.life);
                self.mist.add(x, y, vx, vy, 4.0, r1, life, c[6], COLLAPSE_STEAM.a, 0.0);
            }
        }
        let mut i = self.pops.len();
        while i > 0 {
            i -= 1;
            self.pops[i].age += dt;
            if self.pops[i].age > 0.12 {
                self.pops.remove(i);
            }
        }
        let mut i = self.plinks.len();
        while i > 0 {
            i -= 1;
            self.plinks[i].age += dt;
            if self.plinks[i].age > 0.14 {
                self.plinks.remove(i);
            }
        }
        let rings = &mut self.rings;
        let plinks = &mut self.plinks;
        self.drops.update_with(dt, |drops, d| {
            let in_pool = js::hypot(d.x, d.z) < pool_r(t);
            rings.add(d.x, d.z, 0.6, (if in_pool { LAND_R.1 } else { LAND_R.0 }) + d.s * LAND_S, 0.32 + d.s * 0.1, &RippleOpts { n: 1.0, k: if in_pool { 0.95 } else { 0.7 }, hot: 0.05, ..RippleOpts::DEFAULT });
            plinks.push(Plink { x: d.x, y: d.z * SY, s: d.s, age: 0.0 });
            if d.s > 1.0 && !d.small {
                for _ in 0..2 {
                    let a = r.range(0.0, TAU);
                    let v = rg(&r, SPLIT_V);
                    let vh = rg(&r, SPLIT_VH);
                    drops.add(Drop { x: d.x, z: d.z, h: SPLIT_H, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: 1.0, small: true, life: SMALL_LIFE, ..Drop::DEFAULT });
                }
            }
        });
        self.rings.update(dt);
        self.mist.update(dt);
        self.ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let c = &self.c;
        // the pool: dark see-through water, a lit far rim
        let pr = pool_r(t);
        let pk = pool_k(t);
        if pk > 0.0 {
            p.each(-pr, -pr * SY, pr, pr * SY, |p, x, y, sx, sy| {
                let d = js::pow(x / pr, 2.0) + js::pow(y / (pr * SY), 2.0);
                if d > 1.0 {
                    return;
                }
                p.blend_px(sx, sy, if d < 0.15 { c[2] } else { c[1] }, 0.6 * pk * js::min(1.0, (1.0 - d) * 4.0));
                if y < 0.0 && d > 0.78 && d < 0.95 {
                    p.blend_px(sx, sy, c[4], 0.7 * pk);
                }
            });
        }
        p.glowing(self.blast_glow, |p| {
            self.rings.draw(p, c, -1.0);
            let u = (t - ERUPT) / 0.4;
            if u > 0.0 && u < 1.0 {
                ring(p, 0.0, 0.5, WAVE[0] + WAVE[1] * ease::out_cubic(u), SY, 1.5 * (1.0 - u), c, &RingOpts { n: 3.0, gap: 1.6 + 2.0 * u, half: -1.0, hot: u < 0.3, seed: 9.0, ..RingOpts::DEFAULT });
            }
        });
        p.on(Layer::Base);
        self.foam_head(p, self.top(t), head(t), true);
        p.glowing(self.blast_glow, |p| self.drops.draw(p, c, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let s = self.s;
        let c = &self.c;
        let hh = self.top(t);
        let hk = head(t);
        let k = clamp01(t / ERUPT);
        let thin = smooth(ERUPT, ERUPT + 0.12, t) * (1.0 - 0.55 * smooth(FALL, GONE, t)) * self.wd;
        let (cg, bg) = (self.column_glow, self.blast_glow);
        p.glowing(bg, |p| {
            self.rings.draw(p, c, 1.0);
            let u = (t - ERUPT) / 0.4;
            if u > 0.0 && u < 1.0 {
                ring(p, 0.0, 0.5, WAVE[0] + WAVE[1] * ease::out_cubic(u), SY, 1.5 * (1.0 - u), c, &RingOpts { n: 3.0, gap: 1.6 + 2.0 * u, half: 1.0, hot: u < 0.3, seed: 9.0, ..RingOpts::DEFAULT });
            }
        });
        // foam rides the pool round the foot of the column
        let fk = smooth(ERUPT, ERUPT + 0.3, t) * (1.0 - smooth(GONE - 0.3, 4.4, t));
        if fk > 0.0 {
            lace(p, 0.0, 0.0, 8.0 + 10.0 * fk, (8.0 + 10.0 * fk) * SY + 0.5, fk, c, t, s);
        }
        // the heaving mound while it builds, beating faster
        if t < ERUPT + 0.05 {
            let beat = js::pow(js::max(0.0, js::sin(t * (8.0 + 18.0 * k * k))), 3.0);
            let rd = 4.0 + 3.5 * k + 1.5 * beat;
            let hd = 1.5 + 3.0 * k + 3.0 * beat;
            p.glowing(cg, |p| {
            p.shade(-rd - 1.0, -hd - 1.0, rd + 1.0, 0.5, |x, y, out| {
                let dx = x / rd;
                let dy = y / hd;
                let d = dx * dx + dy * dy;
                if d > 1.0 || y > 0.5 {
                    return 0;
                }
                // water heaving up: a white rim where it faces the light, a tinted body, shadow low on the right
                let lit = -dx * 0.7 - dy * 0.7;
                let rim = d > 0.68;
                out.c = if rim {
                    if lit > 0.3 {
                        WHITE
                    } else if lit > -0.15 {
                        c[6]
                    } else {
                        c[4]
                    }
                } else if lit > 0.55 {
                    c[6]
                } else if lit > 0.12 {
                    c[5]
                } else if lit > -0.3 {
                    c[4]
                } else {
                    c[3]
                };
                0
            });
            p.px(-rd * 0.35, -hd * 0.6, WHITE);
            });
        }
        // spurts while it builds and sputters as it dies: a short white jet with a bead on top
        let sp = spurt(t);
        if sp > 1.0 && hh < 1.0 {
            p.glowing(cg, |p| {
            p.shade(-2.0, -sp - 1.0, 2.0, 0.0, |x, y, out| {
                let q = x / (1.0 + 0.8 * (1.0 + y / sp));
                if q.abs() > 1.0 {
                    return 0;
                }
                out.c = if q < -0.3 {
                    c[6]
                } else if q < 0.35 {
                    WHITE
                } else {
                    c[5]
                };
                0
            });
            p.circle(0.0, -sp, 1.3, c[6], 1.0);
            p.px(0.0, -sp - 1.0, WHITE);
            });
        }
        self.column(p, hh, thin);
        // the foot: billows boil out round it
        if hk > 0.0 || (hh > 1.0 && t < GONE) {
            for i in 0..7 {
                let fi = i as f64;
                let a = (fi / 7.0) * TAU + t * 2.1;
                let r = 4.0 + 2.0 * js::sin(t * 5.0 + fi * 1.7);
                let x = js::cos(a) * r * 1.3;
                let y = js::sin(a) * r * SY - 2.0;
                billow(p, x, y, (1.6 + 1.2 * rand!(i, s + 4.0)) * js::max(hk, thin * 0.6), c, 1.0);
            }
        }
        self.foam_head(p, hh, hk, false);
        for q in &self.pops {
            let g = q.age / 0.12;
            for [dx, dy] in DIRS5 {
                p.dot(q.x + dx * (q.r + POP_OUT * g), q.y + dy * (q.r + POP_OUT * g), c[6], 1.0 - g);
            }
        }
        p.glowing(bg, |p| {
            for q in &self.plinks {
                let g = q.age / 0.14;
                p.glowing(1.0 - g, |p| {
                    if g < 0.5 {
                        p.px(q.x, q.y, WHITE);
                    }
                    if q.s > 1.0 {
                        p.line(q.x, q.y - 1.0, q.x, q.y - 1.0 - 3.0 * (1.0 - g), if g < 0.4 { WHITE } else { c[6] }, 1.0);
                    }
                });
            }
            self.drops.draw(p, c, Some(Pass::Front));
            // the blast's first two frames: a white burst at the vent
            let f = (t - ERUPT) / 0.07;
            if (0.0..1.0).contains(&f) {
                p.circle(0.0, -4.0, 7.0 * (1.0 - f * 0.4), WHITE, 1.0);
                let c6 = c[6];
                p.ellipse(0.0, 0.0, 12.0, 2.6, move |d: f64, _: f64| if d < 0.6 { WHITE } else { c6 }, 1.0);
            }
        });
        // spray and glints
        p.on(Layer::Front);
        p.glowing(1.0, |p| self.ps.draw(p, None));
        self.mist.draw(p, c[5], self.steam_glow);
        // light with no pixels of its own: the pool round the foot of the column, which the column lights
        p.glow(0.0, BASE_LIGHT.0, BASE_LIGHT.1, c[4], BASE_LIGHT.2 * js::max(hk, 0.3 * k * (if t < ERUPT { 1.0 } else { 0.0 })) * cg);
        p.glow(0.0, POOL_LIGHT.0, POOL_LIGHT.1, c[3], POOL_LIGHT.2 * pool_k(t) * cg);
    }
}
