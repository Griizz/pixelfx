#![allow(clippy::type_complexity)]
// The rubble, dust, grit, embers and smoke recipe is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::flames;
use pixelfx::core::bounds::{bits, cell_box, dust, ellipse_reach, ember, glow_reach, halo_reach, grit, box_reach, smoke, spark, Fly};
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

const DUR: f64 = 4.6;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Summon rise",
        desc: "A rune circle burns into the floor, the ground bursts, and a horned brute heaves up out of it through dust and rubble, lit from below, until its eyes flare.",
        tags: &["spawn", "summon", "demon", "rise", "runes", "dust", "rubble", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1a0608", "#3d0c0c", "#7a1a10", "#c0381a", "#f06a1e", "#ffae3a", "#ffe08a", "#ffffff"],
            "body": ["#060409", "#0e0913", "#170f1e", "#211628", "#2d2036"],
            "horn": ["#0c080c", "#201820", "#352a32", "#4e3f48", "#6e5c64"],
            "stone": ["#1a1424", "#2b2639", "#4a4263", "#6c6488", "#9a91b4"],
            "runes": 12,
            "cracks": 7,
            "rubble": 18,
            "grit": 60,
            "clouds": 12,
            "sparks": 24,
            "embers": 0.2,
            "flames": 0.4,
            "rune_circle_glow": 1,
            "burst_glow": 1,
            "seed": 9
        }"##,
        controls: &[
            Control { key: "runes", label: "Runes", group: "Rune circle", help: "Glyphs burned around the circle.", kind: ControlKind::Count { min: 4, max: 16 } },
            Control { key: "cracks", label: "Floor cracks", group: "Rune circle", help: "Cracks spreading across the floor before it bursts.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "flames", label: "Circle flames", group: "Rune circle", help: "How densely flames lick up from the circle.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "embers", label: "Embers", group: "Rune circle", help: "How many embers drift off the circle.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control::glow("rune_circle_glow", "Rune circle"),
            Control { key: "rubble", label: "Rubble", group: "Burst", help: "Chunks of floor thrown up as the ground bursts.", kind: ControlKind::Count { min: 0, max: 36 } },
            Control { key: "grit", label: "Grit", group: "Burst", help: "Small stones sprayed up by the burst.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "clouds", label: "Dust clouds", group: "Burst", help: "Big clouds of dust rolling out.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "sparks", label: "Sparks", group: "Burst", help: "Sparks flung up out of the hole.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control::glow("burst_glow", "Burst"),
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Fire and glow ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "body", label: "Body colours", group: "Colour", help: "The brute's body ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "horn", label: "Horn colours", group: "Colour", help: "Horns and claws ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Stone colours", group: "Colour", help: "Rubble and dust ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const IGN: f64 = 0.5;
const RUNES: f64 = 0.78;
const BREAK: f64 = 1.05;
const EYES: f64 = 2.3;
const FADE: f64 = 3.4;
const SY: f64 = 0.3;
const R0: f64 = 36.0;

// what reaches: the beast (its sprite, as high as it heaves), the rune circle (its ring and the runes inside it),
// cracks, the hole, the glows of the fire (the heat at its peak), the lights, and the particles: the circle's sparks,
// embers, flames and smoke, the grit and dust of the cracking, the rubble, grit, clouds and sparks of the burst,
// the grit and smoke heaving up the beast's edge, the eyes' sparks and dust, and what burns off the beast
const BEAST_W: usize = 46;
const BEAST_H: usize = 46;
const CRACK_STEP: [f64; 2] = [2.0, 4.0];
const CRACK_LEN: [f64; 2] = [0.6, 1.05];
const HEAT: [f64; 4] = [0.85, 0.15, 0.5, 0.3];
const BACK_GLOWS: [(f64, f64, f64); 3] = [(-2.0, 52.0, 0.28), (-22.0, 72.0, 0.1), (-1.0, 22.0, 0.2)];
const RING_OUT: f64 = 2.2;
const HOLE: f64 = 15.0;
// the emitting pixels one block of the halo's cells can hold: the circle with its runes and flames; the hole's rim and a spark each
const CIRCLE_PX: f64 = 250.0;
const HOLE_PX: f64 = 60.0;
const SPARK_PX: f64 = 8.0;
const EYE_FLASH: f64 = 9.0;
const BEAST_GLOW: (f64, f64, f64) = (-6.0, 30.0, 0.25);
const IGN_SPARK: (f64, [f64; 2], f64) = (40.0, [40.0, 130.0], 0.45);
const IGN_EMBER: (f64, [f64; 2], f64, f64) = (20.0, [30.0, 70.0], 0.6, 1.4);
const RING_EMBER: (f64, [f64; 2], f64, f64) = (10.0, [20.0, 50.0], 1.6, 1.8);
const FLAME: (f64, [f64; 2], f64, f64) = (4.0, [6.0, 16.0], 0.4, 1.6);
const FLAME_LIFT: f64 = 0.5;
const RING_SMOKE: (f64, f64, [f64; 2], f64, f64) = (0.9, 4.0, [12.0, 24.0], 2.2, 3.4);
const CRACK_GRIT: (f64, [f64; 2], f64) = (20.0, [40.0, 120.0], 0.9);
const CRACK_DUST: (f64, [f64; 2], f64, f64) = (12.0, [4.0, 12.0], 0.7, 2.5);
const RUBBLE: (f64, f64, [f64; 2], f64, f64, f64, f64, f64) = (14.0, 75.0, [170.0, 320.0], 1.0, 0.7, 0.32, 2.4, 3.0);
const BURST_GRIT: (f64, [f64; 2], f64, f64, f64) = (0.7, [80.0, 230.0], 0.4, 10.0, 1.8);
const CLOUD: ([f64; 2], [f64; 2], [f64; 2], [f64; 2], f64, f64) = ([2.0, 14.0], [1.0, 5.0], [35.0, 100.0], [4.0, 24.0], 2.0, 6.0);
const PLUME: ([f64; 2], [f64; 2], [f64; 2], [f64; 2], f64, f64) = ([10.0, 18.0], [2.0, 8.0], [10.0, 30.0], [40.0, 90.0], 2.2, 6.5);
const BURST_SPARK: (f64, [f64; 2], f64, f64) = (1.1, [150.0, 360.0], 6.0, 0.65);
const EDGE_GRIT: (f64, [f64; 2], f64) = (25.0, [10.0, 60.0], 1.4);
const HEAVE: ([f64; 2], [f64; 2], [f64; 2], [f64; 2], f64, f64) = ([10.0, 22.0], [1.0, 4.0], [30.0, 80.0], [2.0, 12.0], 1.8, 5.5);
const SIDE_ROCK: ([f64; 2], [f64; 2], [f64; 2], f64, f64, f64, f64, f64) = ([10.0, 22.0], [25.0, 70.0], [90.0, 180.0], 1.0, 0.7, 0.3, 1.8, 2.4);
const EYE_SPARK: (f64, [f64; 2], f64) = (90.0, [-90.0, 20.0], 0.35);
const EYE_DUST: ([f64; 2], [f64; 2], [f64; 2], f64, f64) = ([8.0, 20.0], [30.0, 80.0], [3.0, 10.0], 0.8, 3.0);
const BURNT: (f64, [f64; 2], f64, f64) = (6.0, [10.0, 26.0], 1.5, 3.4);
const BURNT_EMBER: (f64, [f64; 2], f64) = (10.0, [15.0, 40.0], 1.2);
const ROCK_DUST: (f64, [f64; 2], [f64; 2], f64, f64) = (1.5, [6.0, 30.0], [2.0, 12.0], 0.6, 2.4);
const R1: f64 = 27.0;

struct Beast {
    w: usize,
    h: usize,
    part: Vec<u8>,
    amb: Vec<f32>,
    down: Vec<f32>,
    rim: Vec<f32>,
    crease: Vec<bool>,
    outline: Vec<[f64; 2]>,
    eyes: Vec<[f64; 2]>,
    tusks: Vec<[f64; 2]>,
    glints: [[f64; 2]; 2],
}

struct Raster {
    w: usize,
    h: usize,
}
impl Raster {
    fn put(&self, cur: &mut [u8], x: f64, y: f64) {
        let x = js::round(x);
        let y = js::round(y);
        if x >= 0.0 && y >= 0.0 && x < self.w as f64 && y < self.h as f64 {
            cur[y as usize * self.w + x as usize] = 1;
        }
    }
    fn ell(&self, cur: &mut [u8], cx: f64, cy: f64, rx: f64, ry: f64) {
        let mut y = (cy - ry).floor();
        while y <= (cy + ry).ceil() {
            let mut x = (cx - rx).floor();
            while x <= (cx + rx).ceil() {
                let dx = (x + 0.5 - cx) / rx;
                let dy = (y + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.put(cur, x, y);
                }
                x += 1.0;
            }
            y += 1.0;
        }
    }
    fn stroke(&self, cur: &mut [u8], pts: &[[f64; 2]], r0: f64, r1: f64) {
        let mut l = Vec::new();
        let mut total = 0.0;
        for i in 1..pts.len() {
            let v = js::hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
            l.push(v);
            total += v;
        }
        let mut acc = 0.0;
        for i in 1..pts.len() {
            let n = (l[i - 1] * 3.0).ceil() + 1.0;
            let mut j = 0.0;
            while j <= n {
                let u = j / n;
                let r = r0 + (r1 - r0) * ((acc + l[i - 1] * u) / total);
                self.ell(cur, pts[i - 1][0] + (pts[i][0] - pts[i - 1][0]) * u, pts[i - 1][1] + (pts[i][1] - pts[i - 1][1]) * u, r, r);
                j += 1.0;
            }
            acc += l[i - 1];
        }
    }
}

fn beast() -> Beast {
    const W: usize = BEAST_W;
    const H: usize = BEAST_H;
    const N: usize = W * H;
    const C: f64 = 22.5;
    let rs = Raster { w: W, h: H };
    let mut parts: Vec<Vec<u8>> = (0..8).map(|_| vec![0u8; N]).collect();
    // parts: 0 head, 1 horns, 2 arms, 3 shoulders, 4 chest, 5 waist, 6 legs, 7 tail
    for s in [-1.0, 1.0] {
        let x = |d: f64| C + s * d;
        rs.stroke(&mut parts[1], &[[x(4.0), 11.0], [x(8.0), 8.0], [x(12.0), 6.5], [x(15.0), 4.0], [x(16.0), 1.5], [x(15.2), 0.0]], 2.3, 0.45);
        rs.ell(&mut parts[3], x(10.0), 16.0, 7.0, 5.0);
        rs.ell(&mut parts[3], x(8.5), 19.5, 5.5, 4.2);
        rs.stroke(&mut parts[2], &[[x(14.5), 16.5], [x(17.5), 22.0], [x(18.5), 28.0]], 4.0, 3.2);
        rs.stroke(&mut parts[2], &[[x(18.5), 28.0], [x(19.0), 33.0], [x(19.2), 36.5]], 3.4, 2.8);
        rs.ell(&mut parts[2], x(19.2), 37.8, 3.0, 2.3);
        rs.stroke(&mut parts[2], &[[x(17.2), 39.0], [x(16.6), 41.8]], 0.9, 0.4);
        rs.stroke(&mut parts[2], &[[x(19.2), 39.5], [x(19.3), 42.6]], 0.9, 0.4);
        rs.stroke(&mut parts[2], &[[x(21.2), 38.8], [x(22.0), 41.4]], 0.9, 0.4);
        rs.stroke(&mut parts[6], &[[x(5.5), 31.0], [x(8.0), 37.0], [x(7.5), 42.0]], 4.0, 3.0);
        rs.ell(&mut parts[6], x(8.5), 44.3, 4.2, 1.7);
    }
    rs.stroke(&mut parts[7], &[[C, 30.0], [C + 0.5, 36.0], [C + 2.5, 41.5], [C + 7.0, 44.6], [C + 12.5, 44.2], [C + 14.5, 42.5]], 2.3, 0.6);
    rs.ell(&mut parts[4], C, 22.5, 8.2, 7.5);
    rs.ell(&mut parts[5], C, 29.5, 6.2, 4.5);
    rs.ell(&mut parts[0], C, 12.5, 5.2, 4.6);
    rs.ell(&mut parts[0], C, 16.0, 4.2, 2.8);
    let mut part = vec![0u8; N];
    for i in 0..N {
        for (k, pm) in parts.iter().enumerate() {
            if pm[i] != 0 {
                part[i] = k as u8 + 1;
                break;
            }
        }
    }
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && x < W as i64 && y < H as i64 && part[y as usize * W + x as usize] > 0;
    let blur = |src: &[u8]| -> Vec<f32> {
        let mut a: Vec<f32> = src.iter().map(|&v| v as f32).collect();
        let mut b = vec![0f32; N];
        for _ in 0..2 {
            for y in 0..H as i64 {
                for x in 0..W as i64 {
                    let mut s = 0.0f64;
                    for d in -2..=2i64 {
                        s += if x + d >= 0 && x + d < W as i64 { a[(y * W as i64 + x + d) as usize] as f64 } else { 0.0 };
                    }
                    b[(y * W as i64 + x) as usize] = (s / 5.0) as f32;
                }
            }
            for y in 0..H as i64 {
                for x in 0..W as i64 {
                    let mut s = 0.0f64;
                    for d in -2..=2i64 {
                        s += if y + d >= 0 && y + d < H as i64 { b[((y + d) * W as i64 + x) as usize] as f64 } else { 0.0 };
                    }
                    a[(y * W as i64 + x) as usize] = (s / 5.0) as f32;
                }
            }
        }
        a
    };
    let mut amb = vec![0f32; N];
    let mut down = vec![0f32; N];
    let mut rim = vec![0f32; N];
    let mut crease = vec![false; N];
    for (k, pm) in parts.iter().enumerate() {
        let bl = blur(pm);
        let at = |x: i64, y: i64| if x >= 0 && y >= 0 && x < W as i64 && y < H as i64 { bl[y as usize * W + x as usize] as f64 } else { 0.0 };
        for y in 0..H as i64 {
            for x in 0..W as i64 {
                let i = y as usize * W + x as usize;
                if part[i] as usize != k + 1 {
                    continue;
                }
                let gx = at(x + 1, y) - at(x - 1, y);
                let gy = at(x, y + 1) - at(x, y - 1);
                let hg = js::hypot(gx, gy);
                let g = if hg != 0.0 && !hg.is_nan() { hg } else { 1e-6 };
                let ox = -gx / g;
                let oy = -gy / g;
                let e = clamp01(g / 0.28);
                amb[i] = (0.42 + e * (0.4 * js::max(0.0, -oy) + 0.14 * js::max(0.0, -ox) - 0.3 * js::max(0.0, oy) - 0.08 * js::max(0.0, ox))) as f32;
                down[i] = (e * js::max(0.0, oy) * (if (x as f64 + 0.5 - C).abs() < 7.0 && y > 27 { 0.3 } else { 1.0 })) as f32;
                for [dx, dy] in [[1i64, 0i64], [-1, 0], [0, 1], [0, -1]] {
                    if on(x + dx, y + dy) {
                        let j = ((y + dy) * W as i64 + x + dx) as usize;
                        if part[j] as usize > k + 1 {
                            crease[i] = true;
                        }
                    }
                }
            }
        }
    }
    for y in 0..H as i64 {
        for x in 0..W as i64 {
            if !on(x, y) {
                continue;
            }
            let k = if !on(x, y + 1) {
                1.0
            } else if !on(x, y + 2) {
                0.5
            } else {
                0.0
            };
            rim[y as usize * W + x as usize] = (if (x as f64 + 0.5 - C).abs() < 7.0 && y > 27 { k * 0.3 } else { k }) as f32;
        }
    }
    let mut outline = Vec::new();
    for y in -1..=H as i64 {
        for x in -1..=W as i64 {
            if !on(x, y) && (on(x - 1, y) || on(x + 1, y) || on(x, y - 1) || on(x, y + 1)) {
                outline.push([x as f64, y as f64]);
            }
        }
    }
    let mut eyes = Vec::new();
    let mut tusks = Vec::new();
    for s in [-1.0, 1.0] {
        eyes.push([js::round(C + s * 2.2 - 0.5), 12.0]);
        eyes.push([js::round(C + s * 3.2 - 0.5), 12.0]);
        tusks.push([js::round(C + s * 3.4 - 0.5), 16.0]);
        tusks.push([js::round(C + s * 3.6 - 0.5), 15.0]);
    }
    let (wf, hf) = (W as f64, H as f64);
    Beast {
        w: W,
        h: H,
        part,
        amb,
        down,
        rim,
        crease,
        outline,
        eyes,
        tusks,
        glints: [[js::round(C - 2.7 - 0.5) - wf / 2.0, 12.0 - hf], [js::round(C + 2.7 - 0.5) - wf / 2.0, 12.0 - hf]],
    }
}
static BEAST: LazyLock<Beast> = LazyLock::new(beast);

// the beast stands as high as it heaves (`rise` at its peak, found by scanning the heave)
fn heave_peak() -> f64 {
    (0..=1400).map(|i| rise(BREAK + i as f64 * 0.001)).fold(0.0, js::max)
}

// the grit of the burst fans out at `-PI / 2 + u * BURST_GRIT.0`, slower to the sides: its launch speeds over `u`
fn burst_grit_launch() -> ([f64; 2], [f64; 2]) {
    let (mut vx, mut vy) = (0.0, [f64::MAX, 0.0]);
    for i in 0..=64 {
        let u = i as f64 / 64.0;
        let a = u * BURST_GRIT.0;
        for sp in BURST_GRIT.1 {
            let s = sp * (1.0 - BURST_GRIT.2 * u);
            vx = js::max(vx, s * js::sin(a));
            vy = [js::min(vy[0], s * js::cos(a)), js::max(vy[1], s * js::cos(a))];
        }
    }
    ([-vx, vx], [-vy[1], -vy[0]])
}

fn extent(o: &Opts) -> Extent {
    let peak = heave_peak();
    let heat = HEAT[0] + HEAT[1] + js::max(HEAT[2], HEAT[3]);
    let (bw, bh) = (BEAST_W as f64, BEAST_H as f64);
    let up = |u: [f64; 2]| [-u[1], -u[0]];
    // the beast, its glints, the glows and lights
    let (circle_k, burst_k) = (o.num("rune_circle_glow"), o.num("burst_glow"));
    let mut e = cell_box(-bw / 2.0 - 1.0, -bh * peak - 1.0, bw / 2.0, 0.0);
    // the fire's light on the floor and on the beast has no drawn source of its own
    for (y, r, k) in BACK_GLOWS {
        e = e.union(glow_reach(0.0, y, r, k * heat * circle_k));
    }
    e = e.union(glow_reach(0.0, BEAST_GLOW.0, BEAST_GLOW.1, BEAST_GLOW.2 * heat * peak * circle_k));
    let hole = box_reach(-HOLE - 1.0, -1.0, HOLE + 1.0, 4.0);
    e = e.union(hole);
    // the rune circle: its ring, the cracks (ending at most one step past their length)
    let out = R0 + RING_OUT;
    let mut circle = ellipse_reach(0.0, 0.0, out, out * SY);
    if o.num("cracks") > 0.0 {
        let rr = R1 * CRACK_LEN[1] + CRACK_STEP[1];
        circle = circle.union(ellipse_reach(0.0, 0.0, rr, rr * SY));
    }
    e = e.union(circle);
    // the eyes
    let mut burst = hole;
    for [ex, ey] in BEAST.glints {
        // a glint rides up from the ground to its place in the face
        let part = cell_box(ex - 0.5, ey - 1.0, ex + 1.5, 0.0).union(cell_box(ex - EYE_FLASH, ey - 2.0, ex + EYE_FLASH, 0.0));
        circle = circle.union(part);
        e = e.union(part);
        let part = spark(&Fly::over([ex; 2], [ey; 2], [-EYE_SPARK.0, EYE_SPARK.0], EYE_SPARK.1, EYE_SPARK.2), 0.0);
        burst = burst.union(part);
        e = e.union(part);
    }
    e = e.union(dust(&Fly::over([-EYE_DUST.0[1], EYE_DUST.0[1]], [-1.0; 2], [-EYE_DUST.1[1], EYE_DUST.1[1]], up(EYE_DUST.2), EYE_DUST.3), EYE_DUST.4));
    // sparks and embers of the lighting ring
    let ring = [-R0, R0];
    let part = spark(&Fly::over(ring, [-R0 * SY, -0.5], [-IGN_SPARK.0, IGN_SPARK.0], up(IGN_SPARK.1), IGN_SPARK.2), 0.0);
    burst = burst.union(part);
    e = e.union(part);
    let part = ember(&Fly::over(ring, [-0.5, R0 * SY], [-IGN_EMBER.0, IGN_EMBER.0], up(IGN_EMBER.1), IGN_EMBER.2), IGN_EMBER.3);
    circle = circle.union(part);
    e = e.union(part);
    e = e.union(smoke(&Fly::over([-R0 * RING_SMOKE.0, R0 * RING_SMOKE.0], [-R0 * SY * RING_SMOKE.0 - 1.0, R0 * SY * RING_SMOKE.0 - 1.0], [-RING_SMOKE.1, RING_SMOKE.1], up(RING_SMOKE.2), RING_SMOKE.3), RING_SMOKE.4, false));
    e = e.union(grit(&Fly::over([-R1, R1], [-0.5; 2], [-CRACK_GRIT.0, CRACK_GRIT.0], up(CRACK_GRIT.1), CRACK_GRIT.2), 0.0, 1.0));
    e = e.union(dust(&Fly::over([-R1, R1], [-1.0; 2], [-CRACK_DUST.0, CRACK_DUST.0], up(CRACK_DUST.1), CRACK_DUST.2), CRACK_DUST.3));
    if o.num("embers") > 0.0 {
        let part = ember(&Fly::over(ring, [-R0 * SY, R0 * SY], [-RING_EMBER.0, RING_EMBER.0], up(RING_EMBER.1), RING_EMBER.2), RING_EMBER.3);
        circle = circle.union(part);
        e = e.union(part);
    }
    if o.num("flames") > 0.0 {
        let part = flames(Fly::over(ring, [-R0 * SY - FLAME_LIFT, R0 * SY - FLAME_LIFT], [-FLAME.0, FLAME.0], up(FLAME.1), FLAME.2), FLAME.3);
        circle = circle.union(part);
        e = e.union(part);
    }
    // the burst
    let mut rocks = Extent::ZERO;
    if o.num("rubble") > 0.0 {
        let f = Fly::over([-RUBBLE.0, RUBBLE.0], [-2.0; 2], [-RUBBLE.1, RUBBLE.1], up(RUBBLE.2), RUBBLE.6);
        rocks = bits(B::CHUNK, &f, RUBBLE.3, RUBBLE.4, RUBBLE.5, RUBBLE.7, 1.3 * RUBBLE.7 + 1.0);
    }
    let f = Fly::over([-SIDE_ROCK.0[1], SIDE_ROCK.0[1]], [-2.0; 2], [-SIDE_ROCK.1[1], SIDE_ROCK.1[1]], up(SIDE_ROCK.2), SIDE_ROCK.6);
    rocks = rocks.union(bits(B::CHUNK, &f, SIDE_ROCK.3, SIDE_ROCK.4, SIDE_ROCK.5, SIDE_ROCK.7, 1.3 * SIDE_ROCK.7 + 1.0));
    e = e.union(rocks);
    // a rock coming to rest raises dust where it lies
    e = e.union(dust(&Fly::over([-rocks.l, rocks.r], [-0.5; 2], [-ROCK_DUST.1[1], ROCK_DUST.1[1]], up(ROCK_DUST.2), ROCK_DUST.3), ROCK_DUST.4).grow(ROCK_DUST.0));
    if o.num("grit") > 0.0 {
        let (vx, vy) = burst_grit_launch();
        e = e.union(grit(&Fly::over([-BURST_GRIT.3, BURST_GRIT.3], [-1.0; 2], vx, vy, BURST_GRIT.4), 0.0, 2.0));
    }
    if o.num("clouds") > 0.0 {
        let s = [-CLOUD.0[1], CLOUD.0[1]];
        e = e.union(smoke(&Fly::over(s, [-CLOUD.1[1], -CLOUD.1[0]], [-CLOUD.2[1], CLOUD.2[1]], up(CLOUD.3), CLOUD.4 + 0.1), CLOUD.5, true));
    }
    let s = [-PLUME.0[1], PLUME.0[1]];
    e = e.union(smoke(&Fly::over(s, [-PLUME.1[1], -PLUME.1[0]], [-PLUME.2[1], PLUME.2[1]], up(PLUME.3), PLUME.4 + 0.12), PLUME.5, true));
    if o.num("sparks") > 0.0 {
        let f = Fly::at(0.0, -2.0, BURST_SPARK.3).x(-BURST_SPARK.2, BURST_SPARK.2).polar([-PI / 2.0 - BURST_SPARK.0, -PI / 2.0 + BURST_SPARK.0], BURST_SPARK.1);
        let part = spark(&f, 0.0);
        burst = burst.union(part);
        e = e.union(part);
    }
    // what the beast sheds as it heaves, and burns off
    let s = [-bw / 2.0, bw / 2.0];
    let edge = Fly::over(s, [-bh * peak, -1.0], [-EDGE_GRIT.0, EDGE_GRIT.0], up(EDGE_GRIT.1), EDGE_GRIT.2);
    e = e.union(grit(&edge, 0.0, 2.0));
    let s = [-HEAVE.0[1], HEAVE.0[1]];
    e = e.union(smoke(&Fly::over(s, [-HEAVE.1[1], -HEAVE.1[0]], [-HEAVE.2[1], HEAVE.2[1]], up(HEAVE.3), HEAVE.4), HEAVE.5, true));
    let body = [-bw / 2.0, bw / 2.0];
    let on = [-bh, 0.0];
    e = e.union(smoke(&Fly::over(body, on, [-BURNT.0, BURNT.0], up(BURNT.1), BURNT.2), BURNT.3, false));
    let part = ember(&Fly::over(body, on, [-BURNT_EMBER.0, BURNT_EMBER.0], up(BURNT_EMBER.1), BURNT_EMBER.2), 1.0);
    circle = circle.union(part);
    e.union(part).union(halo_reach(circle, CIRCLE_PX, circle_k)).union(halo_reach(burst, HOLE_PX + SPARK_PX * (o.num("sparks") + 10.0), burst_k))
}

type Glyph = &'static [&'static [[f64; 2]]];
const GLYPHS: [Glyph; 6] = [
    &[&[[0.0, -2.0], [0.0, 2.0]], &[[-1.5, -1.0], [1.5, 1.0]]],
    &[&[[-1.5, 2.0], [0.0, -2.0], [1.5, 2.0]], &[[-0.8, 0.4], [0.8, 0.4]]],
    &[&[[-1.5, -2.0], [-1.5, 2.0], [1.5, 2.0]], &[[0.0, -2.0], [1.5, -0.5]]],
    &[&[[0.0, -2.0], [0.0, 2.0]], &[[0.0, -2.0], [1.6, -0.6], [0.0, 0.6]]],
    &[&[[-1.5, -2.0], [1.5, 2.0]], &[[1.5, -2.0], [-1.5, 2.0]], &[[-1.5, 0.0], [1.5, 0.0]]],
    &[&[[-1.4, -2.0], [1.4, -2.0], [-1.4, 2.0], [1.4, 2.0]]],
];

struct Rune {
    a: f64,
    g: Glyph,
}

struct Knobs {
    rubble: usize,
    grit: usize,
    clouds: usize,
    sparks: usize,
    embers: f64,
    flames: f64,
}

struct Summon {
    c: Vec<u32>,
    sh: Vec<u32>,
    hr: Vec<u32>,
    st: Vec<u32>,
    dust: u32,
    soot: u32,
    rub: Vec<u32>,
    r: Rng,
    ps: Particles,
    rocks: Bits,
    dusted: Vec<bool>,
    glow: [f64; 2],
    runes: Vec<Rune>,
    cracks: Vec<Vec<[f64; 2]>>,
    t: f64,
    done: [bool; 5],
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let sh = fit(&o.ramp("body"), 5);
    let hr = fit(&o.ramp("horn"), 5);
    let st = fit(&o.ramp("stone"), 5);
    let dust = mix(st[2], hex("#7a6c78"), 0.45);
    let r = Rng::new(o.num("seed"));
    let glow = [o.num("rune_circle_glow"), o.num("burst_glow")];
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    ps.glow[P::FIRE as usize] = glow[0];
    ps.glow[P::EMBER as usize] = glow[0];
    ps.glow[P::SPARK as usize] = glow[1];
    let rub = vec![st[0], st[1], mix(st[2], c[2], 0.3), mix(st[3], c[4], 0.3), mix(st[4], c[5], 0.35)];
    let rocks = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let nr = o.num("runes") as usize;
    let runes = (0..nr).map(|i| Rune { a: (i as f64 / nr as f64) * TAU + 0.13, g: GLYPHS[(i * 5 + 2) % GLYPHS.len()] }).collect();
    let mut cracks = Vec::new();
    let nk = o.num("cracks") as usize;
    for i in 0..nk {
        let mut a = (i as f64 / nk as f64) * TAU + r.range(-0.25, 0.25);
        let mut rr = 3.0;
        let mut pts = vec![[0.0, 0.0]];
        let len = r.range(R1 * CRACK_LEN[0], R1 * CRACK_LEN[1]);
        while rr < len {
            rr += r.range(CRACK_STEP[0], CRACK_STEP[1]);
            a += r.range(-0.3, 0.3);
            pts.push([js::cos(a) * rr, js::sin(a) * rr * SY]);
        }
        cracks.push(pts);
    }
    let k = Knobs { rubble: o.num("rubble") as usize, grit: o.num("grit") as usize, clouds: o.num("clouds") as usize, sparks: o.num("sparks") as usize, embers: o.num("embers"), flames: o.num("flames") };
    Box::new(Summon { c, sh, hr, st, dust, soot: hex("#2a1e2a"), rub, r, ps, rocks, dusted: Vec::new(), glow, runes, cracks, t: 0.0, done: [false; 5], k })
}

fn rise(t: f64) -> f64 {
    if t < BREAK {
        return 0.0;
    }
    let a = ease::out_cubic(clamp01((t - BREAK) / 0.4)) * 0.56;
    let sag = 0.04 * js::sin(PI * clamp01((t - BREAK - 0.42) / 0.3));
    let b = ease::out_back_s(clamp01((t - BREAK - 0.62) / 0.45), 1.4) * 0.44;
    a - sag + b
}
fn heat(t: f64) -> f64 {
    smooth(0.0, IGN, t)
        * (1.0 - smooth(FADE, FADE + 0.8, t))
        * (1.0 - 0.25 * smooth(EYES + 0.2, EYES + 0.9, t))
        * (HEAT[0] + HEAT[1] * noise(t * 9.0, 3.0) + HEAT[2] * js::exp(-js::pow(t - BREAK, 2.0) / 0.02) + HEAT[3] * js::exp(-js::pow(t - EYES, 2.0) / 0.01))
}

impl Summon {
    fn once(&mut self, k: usize, at: f64) -> bool {
        if !self.done[k] && self.t >= at {
            self.done[k] = true;
            true
        } else {
            false
        }
    }
    fn top_edge(&self) -> Vec<[f64; 2]> {
        let bs = &*BEAST;
        let off = bs.h as f64 * (1.0 - rise(self.t));
        let mut pts = Vec::new();
        for x in 0..bs.w {
            for y in 0..bs.h {
                if bs.part[y * bs.w + x] != 0 {
                    let ly = y as f64 - bs.h as f64 + off;
                    if ly < 0.0 {
                        pts.push([x as f64 - bs.w as f64 / 2.0, ly]);
                    }
                    break;
                }
            }
        }
        pts
    }
}

impl Sim for Summon {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let bs = &*BEAST;
        let h = heat(t);
        {
            let (c, st, r) = (&self.c, &self.st, &self.r);
            let dust = self.dust;
            let left = |a: f64, b: f64| js::max(0.05, js::min(r.range(a, b), DUR - 0.1 - t));
            let ps = &mut self.ps;
            if t < IGN {
                let ph = (t / IGN) * PI;
                for s in [-1.0, 1.0] {
                    let a = PI / 2.0 + s * ph;
                    let y = js::sin(a) * R0 * SY;
                    if r.chance(0.5) {
                        if y < -0.5 {
                            ps.spawn(P::SPARK, js::cos(a) * R0, y, r.range(-IGN_SPARK.0, IGN_SPARK.0), -r.range(IGN_SPARK.1[0], IGN_SPARK.1[1]), r.range(0.2, IGN_SPARK.2), WHITE, 1.0, 0.0, 0);
                        } else {
                            ps.spawn(P::EMBER, js::cos(a) * R0, y, r.range(-IGN_EMBER.0, IGN_EMBER.0), -r.range(IGN_EMBER.1[0], IGN_EMBER.1[1]), r.range(0.3, IGN_EMBER.2), c[6], IGN_EMBER.3, 0.0, 0);
                        }
                    }
                }
            }
            if t > 0.2 && t < FADE + 0.6 && r.chance(self.k.embers * h) {
                let a = r.range(0.0, TAU);
                let rr = r.pick(&[R0, R1, R0]);
                ps.spawn(P::EMBER, js::cos(a) * rr, js::sin(a) * rr * SY, r.range(-RING_EMBER.0, RING_EMBER.0), -r.range(RING_EMBER.1[0], RING_EMBER.1[1]), left(0.8, RING_EMBER.2), c[5], r.range(1.0, RING_EMBER.3), 0.0, 0);
            }
            if t > 0.15 && r.chance(self.k.flames * js::min(1.0, h)) {
                let a = r.range(0.0, TAU);
                let rr = if r.chance(0.7) { R0 } else { R1 };
                if if t < IGN { (((a - PI / 2.0 + PI * 3.0) % TAU) - PI).abs() < (t / IGN) * PI } else { true } {
                    ps.spawn(P::FIRE, js::cos(a) * rr, js::sin(a) * rr * SY - FLAME_LIFT, r.range(-FLAME.0, FLAME.0), -r.range(FLAME.1[0], FLAME.1[1]), r.range(0.18, FLAME.2), 0, r.range(0.8, FLAME.3) * js::min(1.0, h), 0.0, if r.chance(0.25) { PF::SMOKES } else { 0 });
                }
            }
            if t > 0.3 && t < FADE + 0.4 && r.chance(0.05 * h) {
                let a = r.range(0.0, TAU);
                ps.spawn(P::SMOKE, js::cos(a) * R0 * RING_SMOKE.0, js::sin(a) * R0 * SY - 1.0, r.range(-RING_SMOKE.1, RING_SMOKE.1), -r.range(RING_SMOKE.2[0], RING_SMOKE.2[1]), left(1.4, RING_SMOKE.3), 0, r.range(2.2, RING_SMOKE.4), 0.0, 0);
            }
            if !self.done[0] && t >= IGN {
                self.done[0] = true;
            }
            if !self.done[1] && t >= RUNES {
                self.done[1] = true;
            }
            if t > RUNES && t < BREAK && r.chance(0.35) {
                ps.spawn(P::GRIT, r.range(-R1, R1), -0.5, r.range(-CRACK_GRIT.0, CRACK_GRIT.0), -r.range(CRACK_GRIT.1[0], CRACK_GRIT.1[1]), r.range(0.5, CRACK_GRIT.2), r.pick(&[st[2], st[3], st[4]]), 1.0, 0.0, 0);
            }
            if t > RUNES && t < BREAK && r.chance(0.1) {
                ps.spawn(P::DUST, r.range(-R1, R1), -1.0, r.range(-CRACK_DUST.0, CRACK_DUST.0), -r.range(CRACK_DUST.1[0], CRACK_DUST.1[1]), r.range(0.4, CRACK_DUST.2), dust, r.range(1.5, CRACK_DUST.3), 0.0, 0);
            }
        }
        if self.once(2, BREAK) {
            let (st, r, dust) = (&self.st, &self.r, self.dust);
            for _ in 0..self.k.rubble {
                self.rocks.add(Bit {
                    kind: B::CHUNK,
                    x: r.range(-RUBBLE.0, RUBBLE.0),
                    y: -2.0,
                    vx: r.range(-RUBBLE.1, RUBBLE.1),
                    vy: -r.range(RUBBLE.2[0], RUBBLE.2[1]),
                    g: RUBBLE.3,
                    drag: RUBBLE.4,
                    bounce: RUBBLE.5,
                    life: r.range(1.6, RUBBLE.6),
                    a: r.range(0.0, TAU),
                    va: r.range(-14.0, 14.0),
                    s: r.range(1.3, RUBBLE.7),
                    ramp: Some(self.rub.clone()),
                    ..Bit::default()
                });
                self.dusted.push(false);
            }
            for _ in 0..self.k.grit {
                let u = r.range(-1.0, 1.0);
                let a = -PI / 2.0 + u * BURST_GRIT.0;
                let sp = r.range(BURST_GRIT.1[0], BURST_GRIT.1[1]) * (1.0 - BURST_GRIT.2 * u.abs());
                self.ps.spawn(P::GRIT, u * BURST_GRIT.3, -1.0, js::cos(a) * sp, js::sin(a) * sp, r.range(1.0, BURST_GRIT.4), r.pick(&[st[2], st[3], st[3], st[4]]), if r.chance(0.4) { 2.0 } else { 1.0 }, 0.0, 0);
            }
            for _ in 0..self.k.clouds {
                let s = r.sign();
                self.ps.spawn(P::SMOKE, s * r.range(CLOUD.0[0], CLOUD.0[1]), -r.range(CLOUD.1[0], CLOUD.1[1]), s * r.range(CLOUD.2[0], CLOUD.2[1]), -r.range(CLOUD.3[0], CLOUD.3[1]), r.range(1.2, CLOUD.4), dust, r.range(3.5, CLOUD.5), r.range(0.0, 0.1), PF::BIG);
            }
            for _ in 0..4 {
                let s = r.sign();
                self.ps.spawn(P::SMOKE, s * r.range(PLUME.0[0], PLUME.0[1]), -r.range(PLUME.1[0], PLUME.1[1]), s * r.range(PLUME.2[0], PLUME.2[1]), -r.range(PLUME.3[0], PLUME.3[1]), r.range(1.4, PLUME.4), dust, r.range(4.0, PLUME.5), r.range(0.0, 0.12), PF::BIG);
            }
            for _ in 0..self.k.sparks {
                let a = -PI / 2.0 + r.range(-BURST_SPARK.0, BURST_SPARK.0);
                let sp = r.range(BURST_SPARK.1[0], BURST_SPARK.1[1]);
                self.ps.spawn(P::SPARK, r.range(-BURST_SPARK.2, BURST_SPARK.2), -2.0, js::cos(a) * sp, js::sin(a) * sp, r.range(0.25, BURST_SPARK.3), WHITE, 1.0, 0.0, 0);
            }
        }
        let rv = rise(t) - rise(t - dt);
        if t > BREAK && t < BREAK + 1.2 && rv > 0.0 {
            if self.r.chance(js::min(0.9, rv * 140.0)) {
                let e = self.top_edge();
                if !e.is_empty() {
                    let (st, r) = (&self.st, &self.r);
                    let [x, y] = r.pick(&e);
                    self.ps.spawn(P::GRIT, x, y, r.range(-EDGE_GRIT.0, EDGE_GRIT.0), -r.range(EDGE_GRIT.1[0], EDGE_GRIT.1[1]), r.range(0.8, EDGE_GRIT.2), r.pick(&[st[2], st[3], st[4]]), if r.chance(0.3) { 2.0 } else { 1.0 }, 0.0, 0);
                }
            }
            let r = &self.r;
            if r.chance(js::min(0.8, rv * 70.0)) {
                let s = r.sign();
                self.ps.spawn(P::SMOKE, s * r.range(HEAVE.0[0], HEAVE.0[1]), -r.range(HEAVE.1[0], HEAVE.1[1]), s * r.range(HEAVE.2[0], HEAVE.2[1]), -r.range(HEAVE.3[0], HEAVE.3[1]), r.range(1.0, HEAVE.4), self.dust, r.range(3.0, HEAVE.5), 0.0, PF::BIG);
            }
        }
        if self.once(3, BREAK + 0.64) {
            let r = &self.r;
            for _ in 0..8 {
                self.rocks.add(Bit {
                    kind: B::CHUNK,
                    x: r.sign() * r.range(SIDE_ROCK.0[0], SIDE_ROCK.0[1]),
                    y: -2.0,
                    vx: r.sign() * r.range(SIDE_ROCK.1[0], SIDE_ROCK.1[1]),
                    vy: -r.range(SIDE_ROCK.2[0], SIDE_ROCK.2[1]),
                    g: SIDE_ROCK.3,
                    drag: SIDE_ROCK.4,
                    bounce: SIDE_ROCK.5,
                    life: r.range(1.2, SIDE_ROCK.6),
                    a: r.range(0.0, TAU),
                    va: r.range(-12.0, 12.0),
                    s: r.range(1.2, SIDE_ROCK.7),
                    ramp: Some(self.rub.clone()),
                    ..Bit::default()
                });
                self.dusted.push(false);
            }
        }
        if self.once(4, EYES) {
            let r = &self.r;
            for [ex, ey] in bs.glints {
                for _ in 0..5 {
                    self.ps.spawn(P::SPARK, ex, ey, r.range(-EYE_SPARK.0, EYE_SPARK.0), r.range(EYE_SPARK.1[0], EYE_SPARK.1[1]), r.range(0.15, EYE_SPARK.2), WHITE, 1.0, 0.0, 0);
                }
            }
            for _ in 0..10 {
                let s = r.sign();
                self.ps.spawn(P::DUST, s * r.range(EYE_DUST.0[0], EYE_DUST.0[1]), -1.0, s * r.range(EYE_DUST.1[0], EYE_DUST.1[1]), -r.range(EYE_DUST.2[0], EYE_DUST.2[1]), r.range(0.4, EYE_DUST.3), self.dust, r.range(1.5, EYE_DUST.4), 0.0, 0);
            }
        }
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        if t > FADE + 0.05 && t < FADE + 0.75 && r.chance(0.45) {
            let x = r.int(4.0, bs.w as f64 - 5.0);
            let y = r.int(2.0, bs.h as f64 - 4.0);
            if bs.part[y as usize * bs.w + x as usize] != 0 {
                let left = |a: f64, b: f64| js::max(0.05, js::min(r.range(a, b), DUR - 0.1 - t));
                let lx = x - bs.w as f64 / 2.0;
                let ly = y - bs.h as f64;
                ps.spawn(P::SMOKE, lx, ly, r.range(-BURNT.0, BURNT.0), -r.range(BURNT.1[0], BURNT.1[1]), left(0.9, BURNT.2), self.soot, r.range(2.0, BURNT.3), 0.0, 0);
                if r.chance(0.3) {
                    ps.spawn(P::EMBER, lx, ly, r.range(-BURNT_EMBER.0, BURNT_EMBER.0), -r.range(BURNT_EMBER.1[0], BURNT_EMBER.1[1]), left(0.6, BURNT_EMBER.2), c[4], 1.0, 0.0, 0);
                }
            }
        }
        // Bits.update drops exactly the bits whose life runs out this step: keep the per-rock `dusted` flags in step
        let lives: Vec<bool> = self.rocks.list.iter().map(|b| b.life - dt > 0.0).collect();
        let mut k = 0;
        self.dusted.retain(|_| {
            k += 1;
            lives[k - 1]
        });
        self.rocks.update(dt);
        for (b, d) in self.rocks.list.iter().zip(self.dusted.iter_mut()) {
            if b.rest && !*d {
                *d = true;
                for _ in 0..2 {
                    ps.spawn(P::DUST, b.x + r.range(-ROCK_DUST.0, ROCK_DUST.0), -0.5, r.sign() * r.range(ROCK_DUST.1[0], ROCK_DUST.1[1]), -r.range(ROCK_DUST.2[0], ROCK_DUST.2[1]), r.range(0.3, ROCK_DUST.3), self.dust, r.range(1.2, ROCK_DUST.4), 0.0, 0);
                }
            }
        }
        ps.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let h = heat(t);
        if h <= 0.01 {
            return;
        }
        // the fire's light on the floor has no drawn source: the circle's glow scales it
        p.glow(0.0, BACK_GLOWS[0].0, BACK_GLOWS[0].1, c[4], BACK_GLOWS[0].2 * h * self.glow[0]);
        p.glow(0.0, BACK_GLOWS[1].0, BACK_GLOWS[1].1, c[4], BACK_GLOWS[1].2 * h * self.glow[0]);
        p.glow(0.0, BACK_GLOWS[2].0, BACK_GLOWS[2].1, c[5], BACK_GLOWS[2].2 * h * self.glow[0]);
        p.glowing(self.glow[0], |p| {
        let ck = smooth(RUNES, BREAK, t) * (1.0 - smooth(FADE, FADE + 0.7, t));
        if ck > 0.0 {
            for pts in &self.cracks {
                let n = pts.len() as f64;
                for i in 1..pts.len() {
                    let u = i as f64 / n;
                    if u > ck * 1.1 {
                        break;
                    }
                    let cool = smooth(BREAK + 0.1, BREAK + 1.1, t);
                    let ci = js::round(6.0 - u * 2.0 - cool * 2.6);
                    p.line(pts[i - 1][0], pts[i - 1][1], pts[i][0], pts[i][1], c[clamp(ci, 2.0, 6.0) as usize], 1.0);
                }
            }
        }
        let n = 220;
        let prog = clamp01(t / IGN) * PI;
        for j in 0..n {
            let a = (j as f64 / n as f64) * TAU;
            let d = (((a - PI / 2.0 + PI * 3.0) % TAU) - PI).abs();
            if d > prog {
                continue;
            }
            let fresh = prog - d < 0.25 && t < IGN + 0.1;
            let f = noise(a * 6.0 + t * 5.0, 4.0) * 0.5 + 0.5;
            let k = h * (0.7 + 0.5 * f);
            let ca = js::cos(a);
            let sa = js::sin(a);
            p.dot(ca * R0, sa * R0 * SY, if fresh { WHITE } else if k > 0.95 { c[6] } else if k > 0.6 { c[5] } else if k > 0.35 { c[4] } else { c[3] }, 1.0);
            p.dot(ca * (R0 + RING_OUT), sa * (R0 + RING_OUT) * SY, if k > 0.8 { c[4] } else { c[3] }, 0.9);
            if t > RUNES - 0.15 {
                p.dot(ca * R1, sa * R1 * SY, if k > 0.9 { c[5] } else if k > 0.5 { c[4] } else { c[3] }, smooth(RUNES - 0.15, RUNES + 0.05, t));
            }
        }
        let rk = smooth(RUNES - 0.1, RUNES + 0.15, t);
        if rk > 0.0 {
            for rn in &self.runes {
                let k = h * rk * (0.75 + 0.35 * noise(t * 4.0 + rn.a * 5.0, 8.0));
                let mid = (R0 + R1) / 2.0 + 0.5;
                let ta = [-js::sin(rn.a), js::cos(rn.a)];
                let na = [js::cos(rn.a), js::sin(rn.a)];
                let proj = |[u, v]: [f64; 2]| [na[0] * mid + ta[0] * u * 1.1 + na[0] * v, (na[1] * mid + ta[1] * u * 1.1 + na[1] * v) * SY];
                for stroke in rn.g {
                    for i in 1..stroke.len() {
                        let [x0, y0] = proj(stroke[i - 1]);
                        let [x1, y1] = proj(stroke[i]);
                        p.line(x0, y0, x1, y1, if k > 0.9 { c[6] } else if k > 0.55 { c[5] } else { c[4] }, js::min(1.0, k * 1.5));
                    }
                }
            }
        }
        });
        let hole = smooth(BREAK - 0.05, BREAK + 0.15, t) * (1.0 - smooth(BREAK + 0.95, BREAK + 1.5, t));
        if hole > 0.0 {
            let hw = HOLE * hole;
            // the hole is dark but for its rim, which is lit: draw it once without emitting, then its rim again with
            let lit = std::cell::Cell::new(false);
            let shade = |x: f64, y: f64, out: &mut Out| -> u32 {
                let d = js::hypot(x / hw, (y - 0.5) / 3.2);
                if d > 1.0 || (lit.get() && d <= 0.86) {
                    return 0;
                }
                out.c = if d > 0.86 {
                    c[4]
                } else if d > 0.62 {
                    c[1]
                } else {
                    c[0]
                };
                0
            };
            p.glowing(0.0, |p| p.shade(-hw - 1.0, -1.0, hw + 1.0, 4.0, &shade));
            lit.set(true);
            p.glowing(self.glow[1], |p| p.shade(-hw - 1.0, -1.0, hw + 1.0, 4.0, &shade));
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c, sh, hr) = (self.t, &self.c, &self.sh, &self.hr);
        let bs = &*BEAST;
        let r = rise(t);
        let off = bs.h as f64 * (1.0 - r);
        let h = heat(t);
        let fade = smooth(FADE + 0.1, FADE + 0.8, t);
        if r > 0.0 {
            let (w, hh) = (bs.w, bs.h);
            let (wf, hf) = (w as f64, hh as f64);
            let x0 = -wf / 2.0;
            let oy = off - hf;
            let k = js::min(1.0, h);
            let gone = |x: f64, y: f64| fade > 0.0 && fade > 0.06 + 0.86 * (0.55 * (1.0 - y / hf) + 0.45 * rand!(x, y, 3));
            for &[x, y] in &bs.outline {
                if y + oy < 0.0 && !gone(x, js::min(hf - 1.0, js::max(0.0, y))) {
                    p.px(x0 + x, y + oy, sh[0]);
                }
            }
            for y in 0..hh {
                let fy = y as f64;
                let ly = fy + oy;
                if ly >= 0.0 {
                    break;
                }
                let up_rim = js::exp(ly / 17.0) * k;
                let up_plane = js::exp(ly / 19.0) * k;
                for x in 0..w {
                    let fx = x as f64;
                    let i = y * w + x;
                    let pt = bs.part[i];
                    if pt == 0 || gone(fx, fy) {
                        continue;
                    }
                    let ramp = if pt == 2 { hr } else { sh };
                    let a = bs.amb[i] as f64;
                    let mut si = if bs.crease[i] {
                        0
                    } else if a > 0.74 {
                        4
                    } else if a > 0.56 {
                        3
                    } else if a > 0.36 {
                        2
                    } else {
                        1
                    };
                    if pt == 2 && si > 0 {
                        si = 4.min(si + if y < 3 { 2 } else { 1 });
                    }
                    let lr = bs.rim[i] as f64 * up_rim;
                    let lp = bs.down[i] as f64 * up_plane * 0.6;
                    let mut col = ramp[si];
                    if lr > 0.7 {
                        col = c[5];
                    } else if lr > 0.48 {
                        col = c[4];
                    } else if lr > 0.3 || lp > 0.42 {
                        col = c[3];
                    } else if lr > 0.17 || lp > 0.26 {
                        col = mix(c[2], ramp[si], 0.3);
                    } else if lr > 0.08 || lp > 0.12 {
                        col = mix(ramp[si], c[1], 0.6);
                    }
                    p.px(x0 + fx, ly, col);
                }
            }
            for &[x, y] in &bs.tusks {
                if y + oy < 0.0 && !gone(x, y) {
                    p.px(x0 + x, y + oy, mix(hr[4], c[4], 0.35 * k));
                }
            }
            // the eyes emit once they flare; the beast itself is only lit
            p.glowing(if t > EYES - 0.05 { self.glow[0] } else { 0.0 }, |p| for &[x, y] in &bs.eyes {
                if y + oy < 0.0 && !gone(x, y) {
                    p.px(x0 + x, y + oy, if t > EYES - 0.05 { if t < EYES + 0.1 { WHITE } else { c[6] } } else if t > BREAK + 0.5 { c[2] } else { sh[0] });
                }
            });
            p.glowing(self.glow[0], |p| if t > EYES - 0.05 {
                let k = (1.0 - smooth(FADE + 0.6, FADE + 1.0, t)) * (0.85 + 0.15 * js::sin(t * 13.0));
                for [ex, ey0] in bs.glints {
                    let ey = ey0 + off;
                    if ey >= 0.0 {
                        continue;
                    }
                    let g = (t - EYES) / 0.3;
                    if g > 0.0 && g < 1.0 {
                        let l = EYE_FLASH * js::pow(1.0 - g, 1.5);
                        p.line(ex - l, ey, ex + l, ey, |u: f64| if (u - 0.5).abs() < 0.18 { WHITE } else if (u - 0.5).abs() < 0.35 { c[6] } else { c[5] }, 1.0);
                        if g < 0.4 {
                            p.line(ex, ey - 2.0 * (1.0 - g), ex, ey + 2.0 * (1.0 - g), c[6], 1.0);
                        }
                    } else if fade > 0.6 && k > 0.05 {
                        p.px(ex, ey, c[6]);
                    }
                }
            });
            // the fire's light on the beast has no drawn source
            p.glow(0.0, BEAST_GLOW.0, BEAST_GLOW.1, c[4], BEAST_GLOW.2 * h * r * self.glow[0]);
        }
        self.rocks.draw(p);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
