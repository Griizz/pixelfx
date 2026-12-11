use super::lib_::box_reach;
use pixelfx::core::bounds::{dust, ellipse_reach, flake, reach, shard, twinkle, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Frost nova",
        desc: "Frost spirals into a spinning snowflake, then a wave blooms three rings of ice crystals round the caster; snow drifts, frost creeps, and the ice melts back into the floor.",
        tags: &["ice", "nova", "aoe", "frost", "magic", "one-shot"],
        geometry,
        duration: 3.4,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "reach": 104, "density": 1, "crystal_height": 1, "wave": 10, "flake_size": 5.5, "shards": 22, "flurry": 14, "seed": 4 }"##,
        controls: &[
            Control { key: "reach", label: "Nova reach", group: "Nova", help: "How far the frost wave spreads.", kind: ControlKind::Num { min: 50.0, max: 130.0, step: 1.0 } },
            Control { key: "wave", label: "Wave thickness", group: "Nova", help: "Thickness of the freezing wave as it passes.", kind: ControlKind::Num { min: 4.0, max: 16.0, step: 0.5 } },
            Control { key: "flake_size", label: "Snowflake size", group: "Nova", help: "Size of the spinning snowflake the nova charges up as.", kind: ControlKind::Num { min: 3.0, max: 9.0, step: 0.25 } },
            Control { key: "density", label: "Crystal density", group: "Crystals", help: "How many ice crystals each ring grows.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control { key: "crystal_height", label: "Crystal height", group: "Crystals", help: "How tall the crystals grow.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "shards", label: "Ice shards", group: "Debris", help: "Shards of ice thrown out when the nova bursts.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "flurry", label: "Snow flurry", group: "Debris", help: "Snowflakes thrown up when the nova bursts.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let high = pose! { turn: 1.15, crouch: 0, fx: -7, fy: -44, bx: 8, by: -44, ffx: -5, fbx: 6 };
    let slam = pose! { turn: 1.15, crouch: 8, lean: 3, fx: -9, fy: -8, bx: 11, by: -8, ffx: -8, fbx: 9 };
    let ease_p = pose! { turn: 1, crouch: 2, fx: -8, fy: -17, bx: 9, by: -17, ffx: -4, fbx: 5 };
    Act {
        targets: vec![TargetDef { x: Some(76.0) }],
        poses: Some(vec![
            key(-0.34, READY.clone()),
            key(-0.04, pose! { ..high, crouch: 2, fy: -36, by: -36 }),
            key(0.36, high.clone()),
            key_how(0.42, slam.clone(), "snap"),
            key(0.9, pose! { ..slam, crouch: 7 }),
            key(1.9, pose! { ..slam, crouch: 6 }),
            key(2.6, ease_p),
            key(3.4, READY.clone()),
        ]),
        hits: vec![
            Hit { t: 0.42, stop: Some(0.1), shake: Some(0.26), amp: Some(2.0), target: false, ..Hit::DEFAULT },
            Hit { t: 0.66, push: Some(0.9), straw: Some(6.0), y: Some(-10.0), skin: Skin::Is("ice"), shiver: Some(1.7), ..Hit::DEFAULT },
            Hit { t: 2.9, push: Some(0.2), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        dust: vec![
            Dust { t: 0.42, x: 10.0, n: Some(5.0), dir: Some(1.0), c: Some("#d8f2ff") },
            Dust { t: 0.42, x: -10.0, n: Some(5.0), dir: Some(-1.0), c: Some("#d8f2ff") },
        ],
        ..Act::DEFAULT
    }
}

const CHARGE: f64 = 0.42;
const SPREAD: f64 = 0.62;
const HOLD: f64 = 1.95;
const MELT: f64 = 0.7;
const CORE_Y: f64 = -24.0;

struct Ring {
    q: [f64; 2],
    h: [f64; 2],
    w: [f64; 2],
    n: usize,
    kids: usize,
}
const RINGS: [Ring; 3] = [
    Ring { q: [0.15, 0.24], h: [24.0, 32.0], w: [10.0, 13.0], n: 2, kids: 2 },
    Ring { q: [0.36, 0.52], h: [13.0, 19.0], w: [7.0, 9.0], n: 3, kids: 1 },
    Ring { q: [0.62, 0.9], h: [5.0, 10.0], w: [4.0, 6.0], n: 4, kids: 0 },
];
// the crystals: each ring's children (height, offset, lean as shares; width) and the lean of its main one;
// `out_back_s(.., 2.6)` overshoots its end by `GROW_MAX`
const KID_H: [f64; 2] = [0.4, 0.62];
const KID_DX: [f64; 2] = [0.3, 0.5];
const KID_LEAN: [f64; 2] = [0.35, 0.6];
const KID_W: f64 = 0.62;
const MAIN_LEAN: [f64; 2] = [0.1, 0.28];
const GROW_MAX: f64 = 1.21;
// the snowflake (beat at most), the flare and glow at the burst, the lights
const BEAT_MAX: f64 = 1.55;
const FLARE: f64 = 36.0;
const BURST_GLOW: f64 = 46.0;
const LIGHTS: [f64; 2] = [84.0, 45.0];
// the frost along the floor (tuft and root heights), the wave's glow on each side, the glows along the floor
const FROST_TUFT: (f64, f64) = (1.0, 3.0);
const FROST_ROOT: (f64, f64) = (4.0, 4.0);
const SIDE_GLOW: f64 = 22.0;
const FLOOR_GLOW: (f64, f64, f64) = (3.0, -4.0, 26.0);
// the charge: streaks fall in from `STREAK_D` away (life `STREAK_LIFE`), vapour from `PUFF_D`
const STREAK_D: [f64; 2] = [26.0, 58.0];
const STREAK_LIFE: [f64; 2] = [0.2, 0.3];
const PUFF_D: [f64; 2] = [28.0, 60.0];
const PUFF_VX: [f64; 2] = [35.0, 70.0];
const PUFF_Y: f64 = 2.0;
const PUFF_VY: [f64; 2] = [0.0, 3.0];
const PUFF_LIFE: [f64; 2] = [0.35, 0.5];
const PUFF_SIZE: [f64; 2] = [2.0, 3.0];
// the burst: shards (start across, fan, speed, physics, life, size), flurry (speed, life)
const SHARD_X: f64 = 3.0;
const SHARD_FAN: [f64; 2] = [-PI, 0.25];
const SHARD_V: [f64; 2] = [110.0, 280.0];
const SHARD_PHYS: (f64, f64, f64) = (0.7, 0.6, 0.3);
const SHARD_LIFE: [f64; 2] = [0.9, 1.5];
const SHARD_S: [f64; 2] = [1.5, 3.5];
const FLURRY_V: [f64; 2] = [40.0, 160.0];
const FLURRY_LIFE: [f64; 2] = [1.2, 1.8];
// at the wave's head: vapour (start spread, up, speed, life, size) and flakes (speed, life)
const HEAD_X: f64 = 2.0;
const HEAD_Y: [f64; 2] = [0.0, 5.0];
const HEAD_VX: [f64; 2] = [15.0, 75.0];
const HEAD_VY: [f64; 2] = [2.0, 15.0];
const HEAD_LIFE: [f64; 2] = [0.6, 1.0];
const HEAD_SIZE: [f64; 2] = [3.0, 5.5];
const HEAD_FLAKE_VX: [f64; 2] = [10.0, 45.0];
const HEAD_FLAKE_VY: [f64; 2] = [30.0, 85.0];
const HEAD_FLAKE_LIFE: [f64; 2] = [1.1, 1.9];
// a crystal coming up: shards (fan, speed scaled by `0.5 + h / 40`, physics, life, size), a puff, a glint, a twinkle
const UP_X: f64 = 3.0;
const UP_FAN: f64 = 1.3;
const UP_V: [f64; 2] = [60.0, 200.0];
const UP_PHYS: (f64, f64, f64) = (0.8, 0.6, 0.3);
const UP_LIFE: [f64; 2] = [0.9, 1.6];
const UP_S: [f64; 2] = [1.5, 3.0];
const UP_PUFF_VX: f64 = 30.0;
const UP_PUFF_VY: [f64; 2] = [2.0, 8.0];
const UP_PUFF_LIFE: [f64; 2] = [0.5, 0.9];
const UP_PUFF_SIZE: [f64; 2] = [2.5, 4.0];
const GLINT: (f64, [f64; 2], [f64; 2]) = (3.0, [0.3, 0.6], [1.0, 2.4]);
const GLINT2: (f64, [f64; 2], [f64; 2]) = (3.0, [0.3, 0.6], [0.6, 2.2]);
// snow drifting down over the nova (up, drift, fall, life), the melt's vapour (up, speed, life, size)
const DRIFT_Y: [f64; 2] = [40.0, 90.0];
const DRIFT_VX: f64 = 5.0;
const DRIFT_VY: [f64; 2] = [3.0, 10.0];
const DRIFT_LIFE: [f64; 2] = [1.1, 1.5];
const MELT_X: f64 = 0.8;
const MELT_Y: f64 = 3.0;
const MELT_VX: f64 = 10.0;
const MELT_VY: [f64; 2] = [6.0, 16.0];
const MELT_LIFE: [f64; 2] = [0.6, 1.0];
const MELT_SIZE: [f64; 2] = [3.0, 5.0];
const HAZE: f64 = 1.8;

// the snowflake (largest when it beats) with its glow, the burst's flare, glow and lights, the ring and its glows, the
// frost along the floor, the crystals of every ring at their tallest and overshooting as they grow, the glows along the
// floor, and what flies: the charge's streaks and vapour, the burst's shards and flurry, the wave's vapour and flakes,
// each crystal's shards, puff and glints, the drifting snow and the melt's vapour; reach, flake size and crystal
// height move them
fn geometry(o: &Opts) -> Geometry {
    let (rch, fs, hk) = (o.num("reach"), o.num("flake_size"), o.num("crystal_height"));
    let l = (2.0 + fs) * BEAT_MAX;
    let mut e = reach(0.0, CORE_Y, js::max(10.0 + 3.0 * l, js::max(FLARE + 1.5, BURST_GLOW)));
    e = e.union(reach(0.0, CORE_Y, js::max(LIGHTS[0], LIGHTS[1])));
    e = e.union(ellipse_reach(0.0, 0.0, rch + 2.0, (rch + 2.0) * 0.16).grow(1.0));
    e = e.union(reach(rch + 2.0, -2.0, SIDE_GLOW)).union(reach(-rch - 2.0, -2.0, SIDE_GLOW));
    e = e.union(Extent::new(rch + 2.0, js::round(FROST_TUFT.0 + FROST_TUFT.1) + 1.0, rch + 2.0, FROST_ROOT.0 + FROST_ROOT.1 + 1.0));
    let fx = FLOOR_GLOW.0 / (FLOOR_GLOW.0 + 0.5) * rch;
    e = e.union(reach(fx, FLOOR_GLOW.1, FLOOR_GLOW.2)).union(reach(-fx, FLOOR_GLOW.1, FLOOR_GLOW.2));
    // the crystals
    let mut hmax: f64 = 0.0;
    for ring in &RINGS {
        let xr = ring.q[1] * rch;
        let (h, w) = (ring.h[1] * hk, ring.w[1]);
        hmax = js::max(hmax, h);
        let half = (KID_DX[1] + KID_W / 2.0) * w + w / 2.0 + js::max(MAIN_LEAN[1], KID_LEAN[1] * KID_H[1]) * h * GROW_MAX + 3.0;
        e = e.union(box_reach(-xr - half, -h * GROW_MAX - 3.0, xr + half, 1.0));
    }
    let xs = RINGS[2].q[1] * rch;
    // the charge
    e = e.union(reach(0.0, CORE_Y, STREAK_D[1] + 12.0));
    let charge = Fly::at(0.0, 0.0, PUFF_LIFE[1]).x(-PUFF_D[1], PUFF_D[1]).y(-PUFF_Y, 0.0).speed([-PUFF_VX[1], PUFF_VX[1]], [-PUFF_VY[1], 0.0]);
    e = e.union(dust(&charge, PUFF_SIZE[1] * HAZE));
    // the burst
    let burst = Fly::at(0.0, CORE_Y, SHARD_LIFE[1]).x(-SHARD_X, SHARD_X).polar(SHARD_FAN, SHARD_V);
    let mut debris = shard(&burst, SHARD_PHYS.0, SHARD_PHYS.1, SHARD_PHYS.2, SHARD_S[1]);
    let flurry = Fly::at(0.0, CORE_Y, FLURRY_LIFE[1]).polar([-PI, 0.0], FLURRY_V);
    e = e.union(flake(&flurry));
    // the wave's head
    let head = Fly::at(0.0, 0.0, HEAD_LIFE[1]).x(-rch - HEAD_X, rch + HEAD_X).y(-HEAD_Y[1], -HEAD_Y[0]).speed([-HEAD_VX[1], HEAD_VX[1]], [-HEAD_VY[1], -HEAD_VY[0]]);
    e = e.union(dust(&head, HEAD_SIZE[1] * HAZE));
    let head_flake = Fly::at(0.0, -2.0, HEAD_FLAKE_LIFE[1]).x(-rch, rch).speed([-HEAD_FLAKE_VX[1], HEAD_FLAKE_VX[1]], [-HEAD_FLAKE_VY[1], -HEAD_FLAKE_VY[0]]);
    e = e.union(flake(&head_flake));
    // the crystals' shards, puffs and glints
    let k = 0.5 + hmax / 40.0;
    let site = |life: f64, pad: f64| Fly::at(0.0, 0.0, life).x(-xs - pad, xs + pad);
    let spray = site(UP_LIFE[1], UP_X).polar([-PI / 2.0 - UP_FAN, -PI / 2.0 + UP_FAN], [UP_V[0] * 0.5, UP_V[1] * k]);
    debris = debris.union(shard(&spray, UP_PHYS.0, UP_PHYS.1, UP_PHYS.2, UP_S[1]));
    let puff = site(UP_PUFF_LIFE[1], 0.0).y(-1.0, -1.0).speed([-UP_PUFF_VX, UP_PUFF_VX], [-UP_PUFF_VY[1], -UP_PUFF_VY[0]]);
    e = e.union(dust(&puff, UP_PUFF_SIZE[1] * HAZE));
    let glint = site(GLINT.1[1], UP_X).y(-hmax * 0.9, -2.0).speed([0.0; 2], [-GLINT.0; 2]);
    e = e.union(twinkle(&glint, js::max(GLINT.2[1], GLINT2.2[1])));
    // the drifting snow and the melt
    let drift = Fly::at(0.0, 0.0, DRIFT_LIFE[1]).x(-rch, rch).y(-DRIFT_Y[1], -DRIFT_Y[0]).speed([-DRIFT_VX, DRIFT_VX], DRIFT_VY);
    e = e.union(flake(&drift));
    let melt = Fly::at(0.0, 0.0, MELT_LIFE[1]).x(-rch * MELT_X, rch * MELT_X).y(-MELT_Y, 0.0).speed([-MELT_VX, MELT_VX], [-MELT_VY[1], -MELT_VY[0]]);
    e = e.union(dust(&melt, MELT_SIZE[1] * HAZE));
    e.union(debris).slack().geometry()
}

#[allow(clippy::too_many_arguments)]
fn frost(p: &mut Painter, c: &[u32], x0: f64, x1: f64, reach: f64, a: f64, edge: f64) {
    let mut x = x0.floor();
    while x <= x1.ceil() {
        let d = (x + 0.5).abs();
        let q = d / reach;
        let k = clamp01((a * 1.15 - q) / 0.15);
        if k <= 0.0 {
            x += 1.0;
            continue;
        }
        let h = rand!(x, 17);
        let fresh = edge > 0.0 && d > edge - 3.0;
        let tuft = if h < 0.45 { js::round((FROST_TUFT.0 + rand!(x, 5) * FROST_TUFT.1) * (1.0 - q * 0.6)) } else { 0.0 };
        let dd = (FROST_ROOT.0 + rand!(x, 11) * FROST_ROOT.1) * (1.0 - q * 0.5);
        p.dot(x, 0.0, if fresh || h < 0.25 { WHITE } else { c[6] }, k);
        let mut j = 1.0;
        while j <= tuft {
            p.dot(x, -j, if j == tuft { WHITE } else { c[5] }, k);
            j += 1.0;
        }
        if tuft > 1.0 && rand!(x, 9) < 0.5 {
            p.dot(x + (if rand!(x, 3) < 0.5 { -1.0 } else { 1.0 }), -tuft + 1.0, c[6], k);
        }
        let mut j = 1.0;
        while j <= dd {
            let v = j / dd;
            p.dot(x, j, if rand!(x * 31.0 + j, 7) < 0.06 { WHITE } else if v < 0.25 { c[6] } else if v < 0.55 { c[5] } else { c[4] }, k * (1.1 - v) * (if fresh { 1.3 } else { 1.0 }));
            j += 1.0;
        }
        x += 1.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn snowflake(p: &mut Painter, c: &[u32], x: f64, y: f64, l: f64, spin: f64, k: f64) {
    if l < 0.8 {
        return;
    }
    for i in 0..6 {
        let a = spin + (i as f64 * TAU) / 6.0;
        let ca = js::cos(a);
        let sa = js::sin(a);
        let mut d = 0.0;
        while d <= l {
            p.dot(x + ca * d, y + sa * d, if d < l * 0.4 { WHITE } else { c[6] }, k + 0.2);
            d += 0.5;
        }
        if l > 3.0 {
            for s in [-1.0, 1.0] {
                let bx = x + ca * l * 0.6;
                let by = y + sa * l * 0.6;
                let ba = a + s * 0.9;
                let mut d = 0.0;
                while d <= l * 0.35 {
                    p.dot(bx + js::cos(ba) * d, by + js::sin(ba) * d, c[5], k);
                    d += 0.5;
                }
            }
        }
    }
    p.px(x, y, WHITE);
    p.glow(x, y, 10.0 + l * 3.0, c[5], 0.35 + 0.5 * k);
}

struct Part {
    dx: f64,
    h: f64,
    w: f64,
    lean: f64,
}
struct Site {
    x: f64,
    h: f64,
    back: bool,
    t0: f64,
    up: bool,
    parts: Vec<Part>,
    phase: f64,
}

struct FrostNova {
    c: Vec<u32>,
    dim: Vec<u32>,
    reach: f64,
    r: Rng,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    sites: Vec<Site>,
    t: f64,
    released: bool,
    wave: f64,
    flake_size: f64,
    shards: usize,
    flurry: usize,
}

fn sink(tt: f64) -> f64 {
    smooth(HOLD, HOLD + MELT, tt)
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let dim = vec![c[0], c[0], c[1], c[2], c[3], c[4], c[5], c[6]];
    let reach = o.num("reach");
    let (dens, hk) = (o.num("density"), o.num("crystal_height"));
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let reached_at = |d: f64| CHARGE + SPREAD * (1.0 - js::cbrt(1.0 - js::min(1.0, d / reach)));
    let mut sites = Vec::new();
    for side in [-1.0, 1.0] {
        for (ri, ring) in RINGS.iter().enumerate() {
            let n = js::round(ring.n as f64 * dens) as usize;
            for i in 0..n {
                let q = ring.q[0] + ((ring.q[1] - ring.q[0]) * (i as f64 + r.range(0.2, 0.8))) / n as f64;
                let h = r.range(ring.h[0], ring.h[1]) * hk;
                let w = r.range(ring.w[0], ring.w[1]);
                let mut parts = vec![Part { dx: 0.0, h, w, lean: side * h * r.range(MAIN_LEAN[0], MAIN_LEAN[1]) }];
                for k in 0..ring.kids {
                    let s = if k % 2 != 0 { -side } else { side };
                    let kh = h * r.range(KID_H[0], KID_H[1]);
                    let dx = s * r.range(KID_DX[0], KID_DX[1]) * w;
                    let lean = s * kh * r.range(KID_LEAN[0], KID_LEAN[1]);
                    parts.insert(0, Part { dx, h: kh, w: w * KID_W, lean });
                }
                let t0 = reached_at(q * reach) + r.range(0.0, 0.03);
                let phase = r.next();
                sites.push(Site { x: side * q * reach, h, back: (i + ri + if side > 0.0 { 1 } else { 0 }) % 2 == 1, t0, up: false, parts, phase });
            }
        }
    }
    Box::new(FrostNova { c, dim, reach, r, ps, bits, lights: Lights::new(), sites, t: 0.0, released: false, wave: o.num("wave"), flake_size: o.num("flake_size"), shards: o.num("shards") as usize, flurry: o.num("flurry") as usize })
}

impl FrostNova {
    fn front(&self, t: f64) -> f64 {
        if t < CHARGE {
            0.0
        } else {
            self.reach * (1.0 - js::pow(1.0 - clamp01((t - CHARGE) / SPREAD), 3.0))
        }
    }
    fn draw_crystals(&self, p: &mut Painter, back: bool) {
        let t = self.t;
        let m = sink(t);
        for s in &self.sites {
            if !s.up || s.back != back || m >= 1.0 {
                continue;
            }
            let g = ease::out_back_s(clamp01((t - s.t0) / 0.1), 2.6);
            let white = t < s.t0 + 0.03;
            let sw = (((t - s.t0) * 0.7 + s.phase * 3.0) % 1.6) / 0.5;
            for q in &s.parts {
                crystal(
                    p,
                    s.x + q.dx,
                    if back { -1.0 } else { 0.0 },
                    q.h * g * (1.0 - m),
                    q.w * (1.0 - m * 0.3),
                    q.lean * g * (1.0 - m),
                    if back { &self.dim } else { &self.c },
                    &CrystalOpts { white, glint: if sw <= 1.0 { sw } else { -1.0 }, ..CrystalOpts::default() },
                );
            }
        }
    }
    fn ring(&self, p: &mut Painter, back: bool) {
        let t = self.t;
        if t < CHARGE {
            return;
        }
        let u = clamp01((t - CHARGE) / (SPREAD + 0.15));
        if u >= 1.0 {
            return;
        }
        let c = &self.c;
        band(p, 0.0, 0.0, self.front(t) + 2.0, 0.16, js::max(2.0, self.wave * js::pow(1.0 - u, 0.7)), if u < 0.75 { 1.0 } else { (1.0 - u) / 0.25 }, c, |g| (js::sin(g) < 0.0) == back, t - CHARGE < 0.1);
        if !back {
            for s in [-1.0, 1.0] {
                p.glow(s * (self.front(t) + 2.0), -2.0, SIDE_GLOW, c[5], 0.55 * (1.0 - u));
            }
        }
    }
}

impl Sim for FrostNova {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r, reach) = (&self.c, &self.r, self.reach);
        let ps = &mut self.ps;
        let bits = &mut self.bits;
        if t < CHARGE - 0.06 {
            if r.chance(0.9) {
                let a = r.range(0.0, TAU);
                let d = r.range(STREAK_D[0], STREAK_D[1]);
                let tt = r.range(STREAK_LIFE[0], STREAK_LIFE[1]);
                let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
                let x = js::cos(a) * d;
                let y = js::min(CORE_Y + js::sin(a) * d * 0.8, -2.0);
                let h = js::hypot(x, y - CORE_Y);
                let l = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
                ps.spawn(P::STREAK, x, y, (-x / l) * v, ((CORE_Y - y) / l) * v, tt, if r.chance(0.5) { c[6] } else { c[5] }, 1.0, 0.0, 0);
            }
            if r.chance(0.14) {
                let s = r.sign();
                ps.spawn(P::VAPOUR, s * r.range(PUFF_D[0], PUFF_D[1]), -r.range(0.0, PUFF_Y), -s * r.range(PUFF_VX[0], PUFF_VX[1]), -r.range(PUFF_VY[0], PUFF_VY[1]), r.range(PUFF_LIFE[0], PUFF_LIFE[1]), c[6], r.range(PUFF_SIZE[0], PUFF_SIZE[1]), 0.0, 0);
            }
        }
        if t >= CHARGE && !self.released {
            self.released = true;
            self.lights.add(0.0, CORE_Y, LIGHTS[0], c[4], 0.8, 0.55);
            self.lights.add(0.0, CORE_Y, LIGHTS[1], WHITE, 0.7, 0.12);
            for _ in 0..self.shards {
                let a = r.range(SHARD_FAN[0], SHARD_FAN[1]);
                let sp = r.range(SHARD_V[0], SHARD_V[1]);
                bits.add(Bit {
                    kind: B::SHARD,
                    x: r.range(-SHARD_X, SHARD_X),
                    y: CORE_Y,
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp,
                    g: SHARD_PHYS.0,
                    drag: SHARD_PHYS.1,
                    bounce: SHARD_PHYS.2,
                    life: r.range(SHARD_LIFE[0], SHARD_LIFE[1]),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(SHARD_S[0], SHARD_S[1]),
                    c: r.pick(&[c[7], c[6], c[5]]),
                    ..Bit::default()
                });
            }
            for _ in 0..self.flurry {
                let a = r.range(-PI, 0.0);
                let sp = r.range(FLURRY_V[0], FLURRY_V[1]);
                ps.spawn(P::FLAKE, 0.0, CORE_Y, js::cos(a) * sp, js::sin(a) * sp, r.range(FLURRY_LIFE[0], FLURRY_LIFE[1]), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.6), 0.0, 0);
            }
        }
        let fr = if t < CHARGE { 0.0 } else { reach * (1.0 - js::pow(1.0 - clamp01((t - CHARGE) / SPREAD), 3.0)) };
        if t > CHARGE && t < CHARGE + SPREAD {
            for s in [-1.0, 1.0] {
                ps.spawn(P::VAPOUR, s * fr + r.range(-HEAD_X, HEAD_X), -r.range(HEAD_Y[0], HEAD_Y[1]), s * r.range(HEAD_VX[0], HEAD_VX[1]), -r.range(HEAD_VY[0], HEAD_VY[1]), r.range(HEAD_LIFE[0], HEAD_LIFE[1]), if r.chance(0.7) { c[6] } else { c[5] }, r.range(HEAD_SIZE[0], HEAD_SIZE[1]) * (1.0 - 0.4 * (fr / reach)), 0.0, 0);
                if r.chance(0.45) {
                    ps.spawn(P::FLAKE, s * fr, -2.0, s * r.range(HEAD_FLAKE_VX[0], HEAD_FLAKE_VX[1]), -r.range(HEAD_FLAKE_VY[0], HEAD_FLAKE_VY[1]), r.range(HEAD_FLAKE_LIFE[0], HEAD_FLAKE_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.2), 0.0, 0);
                }
            }
        }
        for s in &mut self.sites {
            if !s.up && t >= s.t0 {
                s.up = true;
                let n = 2.0 + js::round(s.h / 8.0);
                let mut i = 0.0;
                while i < n {
                    let a = -PI / 2.0 + r.range(-UP_FAN, UP_FAN);
                    let sp = r.range(UP_V[0], UP_V[1]) * (0.5 + s.h / 40.0);
                    bits.add(Bit {
                        kind: B::SHARD,
                        x: s.x + r.range(-UP_X, UP_X),
                        y: 0.0,
                        vx: js::cos(a) * sp,
                        vy: js::sin(a) * sp,
                        g: UP_PHYS.0,
                        drag: UP_PHYS.1,
                        bounce: UP_PHYS.2,
                        life: r.range(UP_LIFE[0], UP_LIFE[1]),
                        a: r.range(0.0, TAU),
                        va: r.range(-18.0, 18.0),
                        s: r.range(UP_S[0], UP_S[1]),
                        c: r.pick(&[c[7], c[6], c[5]]),
                        ..Bit::default()
                    });
                    i += 1.0;
                }
                ps.spawn(P::VAPOUR, s.x, -1.0, r.range(-UP_PUFF_VX, UP_PUFF_VX), -r.range(UP_PUFF_VY[0], UP_PUFF_VY[1]), r.range(UP_PUFF_LIFE[0], UP_PUFF_LIFE[1]), c[6], r.range(UP_PUFF_SIZE[0], UP_PUFF_SIZE[1]), 0.0, 0);
                if s.h > 10.0 {
                    ps.spawn(P::STAR, s.x + r.range(-UP_X, UP_X), -r.range(4.0, s.h * 0.8), 0.0, -GLINT.0, r.range(GLINT.1[0], GLINT.1[1]), c[6], r.range(GLINT.2[0], GLINT.2[1]), 0.0, 0);
                }
            }
        }
        if t > CHARGE + 0.2 && t < HOLD + 0.2 {
            if r.chance(0.5) {
                let s = &self.sites[r.pick_index(self.sites.len())];
                if s.up {
                    ps.spawn(P::STAR, s.x + r.range(-UP_X, UP_X), -r.range(2.0, s.h * 0.9), 0.0, -GLINT2.0, r.range(GLINT2.1[0], GLINT2.1[1]), if r.chance(0.6) { c[6] } else { WHITE }, r.range(GLINT2.2[0], GLINT2.2[1]), 0.0, 0);
                }
            }
            if t < HOLD - 0.3 && r.chance(0.16) {
                ps.spawn(P::FLAKE, r.range(-1.0, 1.0) * fr, -r.range(DRIFT_Y[0], DRIFT_Y[1]), r.range(-DRIFT_VX, DRIFT_VX), r.range(DRIFT_VY[0], DRIFT_VY[1]), r.range(DRIFT_LIFE[0], DRIFT_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.4), 0.0, 0);
            }
        }
        if t > HOLD && t < HOLD + MELT {
            if r.chance(0.5) {
                let s = &self.sites[r.pick_index(self.sites.len())];
                bits.add(Bit { kind: B::DRIP, x: s.x + r.range(-3.0, 3.0), y: -r.range(3.0, s.h * 0.6 * (1.0 - sink(t))), vy: 10.0, g: 0.6, life: 1.0, c: c[5], ..Bit::default() });
            }
            if r.chance(0.25) {
                ps.spawn(P::VAPOUR, r.range(-1.0, 1.0) * reach * MELT_X, -r.range(0.0, MELT_Y), r.range(-MELT_VX, MELT_VX), -r.range(MELT_VY[0], MELT_VY[1]), r.range(MELT_LIFE[0], MELT_LIFE[1]), c[5], r.range(MELT_SIZE[0], MELT_SIZE[1]), 0.0, 0);
            }
        }
        ps.update(dt);
        bits.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let out = 1.0 - smooth(HOLD + 0.2, HOLD + MELT + 0.6, t);
        let fr = self.front(t);
        p.on(Layer::Back);
        if out > 0.0 && t > CHARGE {
            frost(p, &self.c, -js::max(12.0, fr + 1.0), js::max(12.0, fr + 1.0), self.reach, out, fr);
        }
        self.ring(p, true);
        self.draw_crystals(p, true);
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let c = &self.c;
        self.ring(p, false);
        self.draw_crystals(p, false);
        if t < CHARGE {
            let k = t / CHARGE;
            let beat = 1.0 + 0.25 * js::exp(-js::pow(t - CHARGE * 0.55, 2.0) / 0.002) + 0.3 * js::exp(-js::pow(t - CHARGE * 0.85, 2.0) / 0.002);
            snowflake(p, c, 0.0, CORE_Y, (2.0 + self.flake_size * k * k) * beat, t * 4.0, k);
        } else if t < CHARGE + 0.22 {
            let a = (t - CHARGE) / 0.22;
            flare(p, 0.0, CORE_Y, FLARE * js::pow(1.0 - a, 1.5), 1.0 - a, c);
            p.glow(0.0, CORE_Y, BURST_GLOW, WHITE, 0.6 * (1.0 - a));
        }
        if t > CHARGE {
            let k = (1.0 - smooth(HOLD, HOLD + MELT + 0.3, t)) * (0.85 + 0.15 * js::sin(t * 2.4));
            let fr = self.front(t);
            for i in -3..=3 {
                p.glow((i as f64 / (FLOOR_GLOW.0 + 0.5)) * fr, FLOOR_GLOW.1, FLOOR_GLOW.2, c[4], 0.16 * k);
            }
        }
        self.bits.draw(p);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
