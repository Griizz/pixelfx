// The hit recipe (a tracer from the right, a flash and a ripple over a hex shell mapped by longitude and
// latitude, sparks glancing off) is adapted from Sprite Fusion's open-source shield
// (https://www.spritefusion.com/pixel-art-vfx/shield), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{since, Ghosts, GhostsOpts};
use pixelfx::core::bounds::{ellipse_reach, glow_reach, halo_reach, mote, reach, rect, smoke, spark, twinkle, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;
use std::sync::Arc;

const D: f64 = 2.4;
// where the tracers come in from, and the right edge of the box the sparks are kept in (the old canvas' right edge)
const W: f64 = 108.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Force field",
        desc: "A glassy dome of hex plates over the hero: plates glint, tracers from the right slam into it, a ripple and cracks of light race across, sparks glance off.",
        tags: &["scifi", "shield", "barrier", "dome", "hex", "hit", "defense", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#0b1030", "#152a63", "#1d4f9e", "#2582d2", "#36b9ee", "#8ae8ff", "#d4fbff", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "radius": 44,
            "plates": 6.3,
            "glints": 0.2,
            "cracks": 5,
            "glance": 24,
            "motes": 7,
            "smoke": 3,
            "emitters": 10,
            "dome_glow": 1,
            "hit_glow": 1,
            "seed": 5
        }"##,
        steps: &[("plates", Step::Num(0.1)), ("glints", Step::Num(0.05))],
        controls: &[
            Control { key: "radius", label: "Dome radius", group: "Dome", help: "How wide the dome stands.", kind: ControlKind::Num { min: 30.0, max: 64.0, step: 1.0 } },
            Control { key: "plates", label: "Plate density", group: "Dome", help: "Hex plates per radian; higher gives smaller plates.", kind: ControlKind::Num { min: 3.0, max: 12.0, step: 0.1 } },
            Control { key: "glints", label: "Plate glints", group: "Dome", help: "Share of plates that glint during the quiet part of the loop.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.05 } },
            Control { key: "emitters", label: "Foot emitters", group: "Dome", help: "Lights chasing round the dome's foot.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("dome_glow", "Dome"),
            Control { key: "cracks", label: "Cracks", group: "Hit", help: "Fractures racing out from the heavy hit.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "glance", label: "Glancing sparks", group: "Hit", help: "Sparks glancing off the shell on the heavy hit.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "motes", label: "Hit motes", group: "Hit", help: "Soft motes drifting off each hit.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "smoke", label: "Hit smoke", group: "Hit", help: "Puffs of smoke after each hit.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control::glow("hit_glow", "Hit"),
            Control { key: "palette", label: "Shield colours", group: "Colour", help: "Ramp of the glass and plates, dark to white.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Tracer colours", group: "Colour", help: "Ramp of the tracer and sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let hold = pose! { turn: 1, crouch: 3, lean: 1, fx: -9, fy: -38, bx: 10, by: -38, ffx: -5, fbx: 6 };
    let hit = pose! { ..hold.clone(), x: -2, crouch: 5, lean: -3 };
    Act {
        poses: Some(vec![
            key(0.0, hold.clone()),
            key(0.42, hold.clone()),
            key_how(0.42, hit.clone(), "snap"),
            key(0.7, pose! { ..hold.clone(), x: -1 }),
            key(1.1, hold.clone()),
            key(1.5, hold.clone()),
            key_how(1.5, pose! { ..hit, crouch: 4, lean: -2 }, "snap"),
            key(1.75, hold.clone()),
            key(2.4, hold),
        ]),
        hits: vec![
            Hit { t: 0.42, stop: Some(0.07), shake: Some(0.16), amp: Some(2.0), ..Hit::DEFAULT },
            Hit { t: 1.5, stop: Some(0.03), shake: Some(0.08), amp: Some(1.0), ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

fn s3() -> f64 {
    3f64.sqrt()
}
const SA: f64 = 0.13; // we look down on the dome a little
fn ca() -> f64 {
    (1.0 - SA * SA).sqrt()
}
const KY: f64 = 1.12; // the plates' stretch in latitude

// the sparks' and motes' box (a spark trails `TRAIL` behind its head), how many each shot throws (the draw's share and
// the ghosts'), the sparks (aim per shot, spread, speed, life, kick up), the motes, the stars at a hit, the smoke
const GHOST_BOX: [f64; 4] = [-70.0, -80.0, W - 6.0, 14.0];
const TRAIL: f64 = 9.5;
const SHOT_N: [f64; 2] = [1.0, 0.55];
const FLASH_N: [f64; 2] = [1.0, 0.6];
const SPARK_A: [f64; 2] = [-0.9, -0.55];
const SPARK_SPREAD: [f64; 2] = [-0.7, 0.65];
const SPARK_V: [f64; 2] = [100.0, 280.0];
const SPARK_LIFE: [f64; 2] = [0.25, 0.75];
const SPARK_KICK: f64 = 30.0;
const MOTE_A: f64 = -0.9;
const MOTE_SPREAD: f64 = 1.2;
const MOTE_V: [f64; 2] = [30.0, 90.0];
const MOTE_LIFE: [f64; 2] = [0.3, 0.6];
const MOTE_KICK: f64 = 15.0;
const MOTE_SIZE: f64 = 0.7;
const HIT_STAR: [f64; 2] = [6.0, 5.0];
const HIT_STAR_RISE: f64 = 4.0;
const STAR_SIZE: [f64; 2] = [1.0, 2.0];
const GLINT_SIZE: f64 = 1.4;
const PUFF_X: [f64; 2] = [2.0, 2.0];
const PUFF_V: [f64; 2] = [8.0, 22.0];
const PUFF_RISE: [f64; 2] = [4.0, 14.0];
const PUFF_LIFE: [f64; 2] = [0.9, 1.3];
const PUFF_SIZE: [f64; 2] = [2.2, 3.4];
// the tracer (in from `TRACER_IN` short of the right edge, `TRACER_UP` above the hit), the impact (a star)
const TRACER_IN: f64 = 3.0;
const TRACER_UP: f64 = 12.0;
const SPARKLE: [f64; 2] = [7.0, 1.0];
// the dome's own light, which has no drawn source (centre, radius, strength at rest and when hit)
const DOME_LIGHT: [f64; 4] = [0.45, 1.3, 0.11, 0.1];
// the pixels that can sit within one block of the halo's cells: the shell's lit pixels, the foot, a crack, a tracer, an
// impact's star, a spark's line, a mote, a glint's star
const SHELL_PX: f64 = 150.0;
const FOOT_PX: f64 = 60.0;
const CRACK_PX: f64 = 30.0;
const TRACER_PX: f64 = 25.0;
const SPARKLE_PX: f64 = 40.0;
const SPARK_PX: f64 = 10.0;
const MOTE_PX: f64 = 4.0;
const STAR_PX: f64 = 8.0;

// the dome (its silhouette, with what lies on it: cracks and glints' stars), its foot and the emitters along it, the
// dome's light, each shot's tracer and impact, and what the hits throw, which the ghost box keeps in; and what throws
// light of them
fn extent(o: &Opts) -> Extent {
    let big_r = o.num("radius");
    let (dg, hg) = (o.num("dome_glow"), o.num("hit_glow"));
    let flat = rect([-big_r, big_r], [-big_r, big_r * SA]);
    let ghost = Extent::new(-GHOST_BOX[0], -GHOST_BOX[1], GHOST_BOX[2], GHOST_BOX[3]).grow(TRAIL);
    let glint = twinkle(&Fly::over([-big_r, big_r], [-big_r, big_r * SA], [0.0; 2], [-3.0; 2], 0.4), GLINT_SIZE + 1.0).intersect(ghost);
    let shell = ellipse_reach(0.0, 0.0, big_r + 1.0, (big_r + 1.0) * SA).grow(1.0);
    let cracks = if o.num("cracks") > 0.0 { flat } else { Extent::ZERO };
    let mut e = flat.union(halo_reach(cracks, CRACK_PX, hg)).union(glint).union(halo_reach(glint, STAR_PX, dg)).union(shell).union(halo_reach(shell, SHELL_PX, dg));
    if o.num("emitters") > 0.0 {
        let foot = rect([-big_r - 2.0, big_r + 2.0], [-big_r * SA - 1.0, big_r * SA + 1.0]);
        e = e.union(halo_reach(foot, FOOT_PX, dg));
    }
    e = e.union(glow_reach(0.0, -big_r * DOME_LIGHT[0], big_r * DOME_LIGHT[1], (DOME_LIGHT[2] + DOME_LIGHT[3]) * dg));
    let (glance, motes, puffs) = (o.num("glance") > 0.0, o.num("motes") > 0.0, o.num("smoke") > 0.0);
    for (i, s) in shots().iter().enumerate() {
        let [hx, hy, _] = project(big_r, s.lon, s.lat);
        let (n, m) = (SHOT_N[if s.big { 0 } else { 1 }], FLASH_N[if s.big { 0 } else { 1 }]);
        let sx = W - TRACER_IN;
        let tracer = rect([hx.min(sx), hx.max(sx)], [(hy - TRACER_UP).min(hy), (hy - TRACER_UP).max(hy)]).grow(1.0);
        e = e.union(tracer).union(halo_reach(tracer, TRACER_PX, hg));
        let arm = (SPARKLE[0] + SPARKLE[1]) * m;
        let star = reach(hx, hy, arm);
        e = e.union(star).union(halo_reach(star, SPARKLE_PX, hg));
        let stars = twinkle(&Fly::over([hx - HIT_STAR[0], hx + HIT_STAR[0]], [hy - HIT_STAR[1], hy + HIT_STAR[1]], [0.0; 2], [-HIT_STAR_RISE; 2], 0.5), STAR_SIZE[1]);
        e = e.union(stars).union(halo_reach(stars, STAR_PX, hg));
        let a = SPARK_A[i];
        let v = [SPARK_V[0] * (0.7 + 0.3 * n), SPARK_V[1] * (0.7 + 0.3 * n)];
        if glance {
            let f = Fly::at(hx, hy, SPARK_LIFE[1]).polar([a + SPARK_SPREAD[0], a + SPARK_SPREAD[1]], v).push([0.0; 2], [-SPARK_KICK; 2]);
            let sparks = spark(&f, 0.0).intersect(ghost);
            e = e.union(sparks).union(halo_reach(sparks, SPARK_PX, hg));
        }
        if motes {
            let f = Fly::at(hx, hy, MOTE_LIFE[1]).polar([MOTE_A - MOTE_SPREAD, MOTE_A + MOTE_SPREAD], MOTE_V).push([0.0; 2], [-MOTE_KICK; 2]);
            let motes = mote(&f, MOTE_SIZE).intersect(ghost);
            e = e.union(motes).union(halo_reach(motes, MOTE_PX, hg));
        }
        if puffs {
            let f = Fly::over([hx + PUFF_X[0] - PUFF_X[1], hx + PUFF_X[0] + PUFF_X[1]], [hy - 1.0; 2], PUFF_V, [-PUFF_RISE[1], -PUFF_RISE[0]], PUFF_LIFE[1]);
            e = e.union(smoke(&f, PUFF_SIZE[1], false).intersect(ghost));
        }
    }
    e
}

// the shots, once a loop: a heavy one that cracks the shell, a lighter one lower down that it shrugs off
#[derive(Clone, Copy)]
struct Shot {
    t: f64,
    lon: f64,
    lat: f64,
    big: bool,
    n: [f64; 3],
}
fn shots() -> [Shot; 2] {
    let mk = |t: f64, lon: f64, lat: f64, big: bool| Shot { t, lon, lat, big, n: [js::cos(lat) * js::sin(lon), js::sin(lat), js::cos(lat) * js::cos(lon)] };
    [mk(0.42, 0.66, 0.62, true), mk(1.5, 0.95, 0.26, false)]
}

// the pointy-top hex (corner radius 1) under grid point (gx, gy): its axial coords, how near its edge (1 on it)
// and how near one of its corners (0 on it)
struct Cell {
    q: f64,
    r: f64,
    e: f64,
    corner: f64,
}
fn cell(gx: f64, gy: f64) -> Cell {
    let s3 = s3();
    let fq = (s3 / 3.0) * gx - gy / 3.0;
    let fr = (2.0 / 3.0) * gy;
    let fs = -fq - fr;
    let mut q = js::round(fq);
    let mut r = js::round(fr);
    let s = js::round(fs);
    let dq = (q - fq).abs();
    let dr = (r - fr).abs();
    let ds = (s - fs).abs();
    if dq > dr && dq > ds {
        q = -r - s;
    } else if dr > ds {
        r = -q - s;
    }
    let hx = s3 * (q + r / 2.0);
    let hy = 1.5 * r;
    let dx = gx - hx;
    let dy = gy - hy;
    let ax = dx.abs();
    let e = js::max_n(&[ax, (ax / 2.0 + (dy * s3) / 2.0).abs(), (ax / 2.0 - (dy * s3) / 2.0).abs()]) / (s3 / 2.0);
    let k = js::round((js::atan2(dy, dx) - PI / 6.0) / (PI / 3.0));
    let ca = PI / 6.0 + (k * PI) / 3.0;
    Cell { q, r, e, corner: js::hypot(dx - js::cos(ca), dy - js::sin(ca)) }
}

// a point on the dome (longitude, latitude) to the screen: [x, y, facing (> 0 on the near side)]
fn project(big_r: f64, lon: f64, lat: f64) -> [f64; 3] {
    let x = js::cos(lat) * js::sin(lon);
    let y = js::sin(lat);
    let z = js::cos(lat) * js::cos(lon);
    let ca = ca();
    [big_r * x, -big_r * (y * ca - z * SA), y * SA + z * ca]
}

// every pixel of the near and far shell: where it sits on the sphere and on the plates, and whether it's a seam
// (the last pixel of a plate before the next) or a plate's lit top-left edge (JS caches it per radius)
struct ShellPx {
    x: f64,
    y: f64,
    sx: f64,
    sy: f64,
    sz: f64,
    lon: f64,
    lat: f64,
    q: f64,
    r: f64,
    e: f64,
    corner: f64,
    rim: f64,
    sil: f64,
    seam: bool,
    bevel: bool,
}
fn shell(big_r: f64, g: f64) -> (Vec<ShellPx>, Vec<ShellPx>) {
    let ca = ca();
    let mut near = Vec::new();
    let mut far = Vec::new();
    let n = big_r.ceil() + 1.0;
    let w = 2.0 * n + 1.0;
    let mut ids: [HashMap<i64, f64>; 2] = [HashMap::new(), HashMap::new()];
    let mut idv: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    let mut y = -n;
    while y <= (big_r * SA).ceil() + 1.0 {
        let mut x = -n;
        while x <= n {
            let u = (x + 0.5) / big_r;
            let vy = -(y + 0.5) / big_r;
            let q = u * u + vy * vy;
            if q <= 1.0 {
                let vz = (1.0 - q).sqrt();
                for s in [1.0, -1.0] {
                    let yy = vy * ca + s * vz * SA;
                    let zz = -vy * SA + s * vz * ca;
                    if yy < 0.0 {
                        continue;
                    }
                    let lon = js::atan2(u, zz);
                    let lat = js::asin(js::min(1.0, yy));
                    let c = cell(lon * g, lat * g * KY);
                    let id = c.q * 1000.0 + c.r;
                    let px = ShellPx { x, y, sx: u, sy: yy, sz: zz, lon, lat, q: c.q, r: c.r, e: c.e, corner: c.corner, rim: 1.0 - vz, sil: (1.0 - q.sqrt()) * big_r, seam: false, bevel: false };
                    let side = if s > 0.0 { 0 } else { 1 };
                    if side == 0 {
                        near.push(px);
                    } else {
                        far.push(px);
                    }
                    idv[side].push(id);
                    ids[side].insert(((y + n) * w + x + n) as i64, id);
                }
            }
            x += 1.0;
        }
        y += 1.0;
    }
    for (i, list) in [&mut near, &mut far].into_iter().enumerate() {
        let at = |x: f64, y: f64| ids[i].get(&(((y + n) * w + x + n) as i64)).copied();
        for (j, q) in list.iter_mut().enumerate() {
            let id = idv[i][j];
            let r = at(q.x + 1.0, q.y);
            let d = at(q.x, q.y + 1.0);
            let l = at(q.x - 1.0, q.y);
            let u = at(q.x, q.y - 1.0);
            q.seam = r.is_some_and(|v| v != id) || d.is_some_and(|v| v != id);
            q.bevel = !q.seam && (l.is_some_and(|v| v != id) || u.is_some_and(|v| v != id));
        }
    }
    (near, far)
}

// fractures: jagged forked paths from the hit across the plates, laid out by longitude and latitude so they
// bend with the dome; each point carries how far along it is, so they can race out from the hit
fn cracks(big_r: f64, seed: f64, s: &Shot, n: usize) -> Vec<Vec<[f64; 4]>> {
    let rn = Rng::new(seed * 13.0 + 5.0);
    let mut out = Vec::new();
    let to_screen = |path: &[[f64; 2]], u0: f64, u1: f64| {
        let mut pts = Vec::new();
        for (i, &[lon, lat]) in path.iter().enumerate() {
            if lat < 0.03 || lat > 1.52 || lon.abs() > 1.5 {
                break;
            }
            let [x, y, f] = project(big_r, lon, lat);
            pts.push([x, y, f, u0 + ((u1 - u0) * i as f64) / (path.len() as f64 - 1.0)]);
        }
        pts
    };
    for i in 0..n {
        let a = (i as f64 / n as f64) * TAU + rn.range(-0.35, 0.35);
        let l = rn.range(0.42, 0.8);
        let path = bolt(&rn, s.lon, s.lat, s.lon + (js::cos(a) * l) / js::cos(s.lat), s.lat + js::sin(a) * l, 0.2, 4.0);
        out.push(to_screen(&path, 0.0, 1.0));
        let count = rn.int(0.0, 2.0);
        for f in forks(&rn, &path, ForkOpts { count, len: l * 0.5, jag: 0.25, spread: 0.9 }) {
            let j = path.iter().position(|q| q[0] == f[0][0] && q[1] == f[0][1]).map_or(-1.0, |j| j as f64);
            let u0 = js::max(0.0, j) / (path.len() as f64 - 1.0);
            out.push(to_screen(&f, u0, u0 + 0.5));
        }
    }
    out
}

fn glints(s: f64, q: f64, r: f64, rate: f64) -> bool {
    rand!(s, q, r, 3) < rate
}
// when a plate glints: only in the quiet part of the loop, so nothing competes with the big hit
fn glint_at(s: f64, q: f64, r: f64) -> f64 {
    let g = rand!(s, q, r) * 1.7;
    if g < 1.4 { 1.0 + g } else { g - 1.4 }
}

// what the shots throw off and the glints on the plates, born once a loop (JS caches them)
fn ghosts(o: &Opts, c: &[u32], big_r: f64) -> (Ghosts, Ghosts) {
    let seed = o.num("seed");
    let rn = Rng::new(seed);
    let (glance, motes, smoke, pl, rate) = (o.num("glance"), o.num("motes"), o.num("smoke"), o.num("plates"), o.num("glints"));
    let mut g = Ghosts::new(D, GhostsOpts { ground: Some(Arc::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), box_: Some(GHOST_BOX), ..Default::default() });
    // the hits' sparks, motes and stars are the hit's light, the glints' stars the dome's
    for k in [P::SPARK, P::MOTE, P::STAR] {
        g.ps.glow[k as usize] = o.num("hit_glow");
    }
    let mut gl = Ghosts::new(D, GhostsOpts { ground: Some(Arc::new(|_| 0.0)), box_: Some(GHOST_BOX), ..Default::default() });
    gl.ps.glow[P::STAR as usize] = o.num("dome_glow");
    for s in shots() {
        let [hx, hy, _] = project(big_r, s.lon, s.lat);
        let n = if s.big { SHOT_N[0] } else { SHOT_N[1] };
        // glancing off the curve: up and away to the right, the way the shot was going when it was turned
        let mut i = 0.0;
        while i < glance * n {
            let a = (if s.big { SPARK_A[0] } else { SPARK_A[1] }) + rn.range(SPARK_SPREAD[0], SPARK_SPREAD[1]);
            let sp = rn.range(SPARK_V[0], SPARK_V[1]) * (0.7 + 0.3 * n);
            let born = s.t + rn.range(0.0, 0.02);
            let life = rn.range(SPARK_LIFE[0], SPARK_LIFE[1]);
            g.add(born, P::SPARK, hx, hy, js::cos(a) * sp, js::sin(a) * sp - SPARK_KICK, life, WHITE, 1.0, 0);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < motes * n {
            let a = MOTE_A + rn.range(-MOTE_SPREAD, MOTE_SPREAD);
            let sp = rn.range(MOTE_V[0], MOTE_V[1]);
            let born = s.t + rn.range(0.0, 0.05);
            let life = rn.range(MOTE_LIFE[0], MOTE_LIFE[1]);
            let col = rn.pick(&[c[5], c[6], c[4]]);
            g.add(born, P::MOTE, hx, hy, js::cos(a) * sp, js::sin(a) * sp - MOTE_KICK, life, col, MOTE_SIZE, 0);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < 3.0 * n {
            let x = hx + rn.range(-HIT_STAR[0], HIT_STAR[0]);
            let y = hy + rn.range(-HIT_STAR[1], HIT_STAR[1]);
            let life = rn.range(0.3, 0.5);
            let size = rn.range(STAR_SIZE[0], STAR_SIZE[1]);
            g.add(s.t + 0.04 + i * 0.07, P::STAR, x, y, 0.0, -HIT_STAR_RISE, life, c[6], size, 0);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < smoke * n {
            let x = hx + PUFF_X[0] + rn.range(-PUFF_X[1], PUFF_X[1]);
            let vx = rn.range(PUFF_V[0], PUFF_V[1]);
            let vy = rn.range(-PUFF_RISE[1], -PUFF_RISE[0]);
            let life = rn.range(PUFF_LIFE[0], PUFF_LIFE[1]);
            let size = rn.range(PUFF_SIZE[0], PUFF_SIZE[1]);
            g.add(s.t + 0.03 + i * 0.04, P::SMOKE, x, hy - 1.0, vx, vy, life, hex("#5b5f78"), size, 0);
            i += 1.0;
        }
    }
    // a star on each plate as it glints
    let s3 = s3();
    for r in 0..12 {
        let r = r as f64;
        for q in -14..=14 {
            let q = q as f64;
            if !glints(seed, q, r, rate) {
                continue;
            }
            let lon = (s3 * (q + r / 2.0)) / pl;
            let lat = (1.5 * r) / (pl * KY);
            let [x, y, f] = project(big_r, lon, lat);
            if f < 0.25 || lat < 0.15 || lat > 1.45 || lon.abs() > 1.3 {
                continue;
            }
            gl.add(glint_at(seed, q, r) + 0.03, P::STAR, x, y, 0.0, -3.0, 0.4, c[6], GLINT_SIZE + rand!(q, r, 9), 0);
        }
    }
    (g, gl)
}

thread_local! {
    #[allow(clippy::type_complexity)]
    static SHELLS: std::cell::RefCell<HashMap<(u64, u64), Arc<(Vec<ShellPx>, Vec<ShellPx>)>>> = std::cell::RefCell::new(HashMap::new());
}
/// `shell(R, G)` worked out once per radius and plate density, as the JS caches it.
fn cached_shell(big_r: f64, g: f64) -> Arc<(Vec<ShellPx>, Vec<ShellPx>)> {
    SHELLS.with(|m| {
        let mut m = m.borrow_mut();
        let key = (big_r.to_bits(), g.to_bits());
        if m.len() > 64 && !m.contains_key(&key) {
            m.clear();
        }
        m.entry(key).or_insert_with(|| Arc::new(shell(big_r, g))).clone()
    })
}

fn draw_shell(p: &mut Painter, t: f64, o: &Opts, c: &[u32], near: bool) {
    let big_r = o.num("radius");
    let dg = o.num("dome_glow");
    let s0 = o.num("seed");
    let ph = t / D;
    let shell = cached_shell(big_r, o.num("plates"));
    let rate = o.num("glints");
    let (n_list, f_list) = (&shell.0, &shell.1);
    let shots = shots();
    let ages: Vec<f64> = shots.iter().map(|s| since(t, s.t, D)).collect();
    // the scan: a band of light climbing the dome once a loop
    let sk = clamp01((ph - 0.72) / 0.26);
    let scan_lat = -0.2 + sk * 2.0;
    let scan_k = js::sin(PI * sk);
    for q in if near { n_list } else { f_list } {
        let ff = q.rim * q.rim;
        // the ripples: a front racing out over the sphere from each hit, the plates behind it still humming
        let mut rp: f64 = 0.0;
        let mut hot: f64 = 0.0;
        for (i, s) in shots.iter().enumerate() {
            let age = ages[i];
            if age >= 1.0 {
                continue;
            }
            let d = js::acos(clamp(q.sx * s.n[0] + q.sy * s.n[1] + q.sz * s.n[2], -1.0, 1.0));
            let f = 0.06 + 3.1 * age;
            let k = (1.0 - age) * (if s.big { 1.0 } else { 0.7 });
            rp = js::max_n(&[rp, js::exp(-js::pow((d - f) / 0.15, 2.0)) * k, if d < f { 0.22 * k * k * (1.0 - d / f) } else { 0.0 }]);
            let hr = if s.big { 0.3 } else { 0.17 };
            if age < 0.55 && d < hr {
                hot = js::max(hot, if age < 0.07 && d < hr * 0.75 { 2.0 } else { js::pow(1.0 - age / 0.55, 1.5) * (1.1 - (0.6 * d) / hr) });
            }
        }
        // plates glint now and then
        let mut gl = 0.0;
        if glints(s0, q.q, q.r, rate) {
            let a = since(t, glint_at(s0, q.q, q.r), D);
            if a < 0.45 {
                gl = 1.0 - a / 0.45;
            }
        }
        let sc = scan_k * js::exp(-js::pow((q.lat - scan_lat) / 0.09, 2.0));
        if !near {
            // the far side, seen through the glass: dim seams, a breath of tint
            if q.seam {
                p.blend(q.x + 0.5, q.y + 0.5, if rp > 0.3 { c[5] } else { c[3] }, clamp01(0.18 + 0.25 * ff + 0.6 * rp + 0.3 * sc));
            } else {
                p.blend(q.x + 0.5, q.y + 0.5, c[2], 0.04 + 0.06 * ff + 0.15 * rp);
            }
            continue;
        }
        if q.sil < 1.15 {
            // the rim: a hard bright edge, whiter where the light catches it
            let lit = -q.sx * 0.55 + q.sy * 0.85;
            p.glowing(dg, |p| p.px(q.x, q.y, if rp > 0.4 || lit > 0.8 { WHITE } else if lit > 0.3 { c[6] } else { c[5] }));
            continue;
        }
        if hot >= 2.0 {
            // the hero frame: the struck plates go white
            p.glowing(dg, |p| p.px(q.x, q.y, if q.seam { c[6] } else { WHITE }));
            continue;
        }
        if q.seam {
            let ii = 0.12 + 0.5 * ff + 0.08 * js::sin(q.lon * 2.3 + q.lat * 3.0 - ph * TAU) + (if q.corner < 0.32 { 0.18 } else { 0.0 }) + 0.9 * gl + 0.7 * sc + 1.3 * rp + hot;
            let col = if gl > 0.6 || rp > 0.55 || hot > 0.5 {
                WHITE
            } else if ii > 0.8 {
                c[6]
            } else if ii > 0.55 {
                c[5]
            } else {
                c[4]
            };
            p.glowing(dg, |p| {
                if ii > 0.36 {
                    p.px(q.x, q.y, col);
                } else {
                    p.blend(q.x + 0.5, q.y + 0.5, col, 0.3 + ii);
                }
            });
        } else {
            // the glass: thin face-on, thicker toward the rim, a lit top-left edge on every plate
            let a = 0.05 + 0.34 * ff * q.rim + 0.1 * js::pow(q.e, 4.0) + (if q.bevel { 0.12 + 0.2 * ff } else { 0.0 }) + 0.35 * gl + 0.1 * sc + 0.3 * rp + 0.6 * hot;
            let col = if hot > 0.6 {
                WHITE
            } else if hot > 0.3 || gl > 0.5 {
                c[6]
            } else if rp > 0.4 || q.bevel {
                c[5]
            } else if ff > 0.5 {
                c[4]
            } else {
                c[3]
            };
            // only the plates a ripple, a hit or a glint is on throw light
            p.glowing(if rp > 0.1 || hot > 0.0 || gl > 0.0 { dg } else { 0.0 }, |p| p.blend(q.x + 0.5, q.y + 0.5, col, clamp01(a)));
        }
    }
}

// the dome's foot: a ring on the floor with emitters round it, chasing
fn draw_foot(p: &mut Painter, t: f64, c: &[u32], big_r: f64, near: bool, n: usize, dg: f64) {
    let keep = |g: f64| (js::sin(g) >= 0.0) == near;
    p.glowing(dg, |p| band(p, 0.0, 0.0, big_r + 1.0, SA, 2.0, 1.0, &[c[1], c[3], c[5], c[6]], keep, false));
    for i in 0..n {
        let fi = i as f64;
        let g = (fi / n as f64) * TAU + 0.31;
        if !keep(g) {
            continue;
        }
        let x = js::cos(g) * (big_r - 0.5);
        let y = js::sin(g) * big_r * SA;
        let k = 0.5 + 0.5 * js::cos(TAU * (2.0 * (t / D) - fi / 10.0));
        p.glowing(dg, |p| {
            p.px(x - 1.0, y, c[2]);
            p.px(x + 1.0, y, c[2]);
            p.px(x, y, if k > 0.6 { WHITE } else { c[5] });
        });
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let big_r = o.num("radius");
    draw_foot(p, t, &c, big_r, false, o.num("emitters") as usize, o.num("dome_glow"));
    draw_shell(p, t, o, &c, false);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let sp = fit(&o.ramp("sparks"), 4);
    let big_r = o.num("radius");
    let seed = o.num("seed");
    draw_shell(p, t, o, &c, true);
    draw_foot(p, t, &c, big_r, true, o.num("emitters") as usize, o.num("dome_glow"));
    let shots = shots();
    let hg = o.num("hit_glow");
    for s in &shots {
        let age = since(t, s.t, D);
        let [hx, hy, _] = project(big_r, s.lon, s.lat);
        let n = if s.big { FLASH_N[0] } else { FLASH_N[1] };
        // the fractures: race out from the hit white-hot, then cool down the ramp and fade
        if s.big && age < 0.9 {
            let fade = 1.0 - smooth(0.35, 0.9, age);
            let reach = clamp01(age / 0.09);
            let cr = cracks(big_r, seed, s, o.num("cracks") as usize);
            for pass in [0, 1] {
                for cc in &cr {
                    for i in 1..cc.len() {
                        let [x0, y0, f0, _] = cc[i - 1];
                        let [x1, y1, f1, u] = cc[i];
                        if u > reach || f0 < 0.05 || f1 < 0.05 {
                            continue;
                        }
                        let k = fade * (1.2 - u * 0.4);
                        if pass == 0 {
                            if age < 0.32 {
                                for [ox, oy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                                    p.glowing(hg, |p| p.line(x0 + ox, y0 + oy, x1 + ox, y1 + oy, if age < 0.12 { c[6] } else { c[5] }, k * (1.0 - age / 0.32)));
                                }
                            }
                            continue;
                        }
                        p.glowing(hg, |p| p.line(x0, y0, x1, y1, if age < 0.12 + u * 0.08 { WHITE } else if age < 0.3 + u * 0.1 { c[6] } else { c[5] }, k));
                    }
                }
            }
        }
        // the tracer, in from the right: a streak that comes out of the edge, its tail never past where it entered
        let tk = (t - (s.t - 0.1)) / 0.1;
        if (0.0..1.0).contains(&tk) {
            let sx = W - TRACER_IN;
            let sy = hy - TRACER_UP;
            let l = js::hypot(sx - hx, sy - hy);
            let at = |d: f64| [sx + ((hx - sx) * js::max(0.0, d)) / l, sy + ((hy - sy) * js::max(0.0, d)) / l];
            let h = l * tk;
            let [x, y] = at(h);
            let [x2, y2] = at(h - 2.0);
            let [x7, y7] = at(h - 7.0);
            let [x16, y16] = at(h - 16.0);
            p.glowing(hg, |p| {
                p.line(x16, y16, x7, y7, sp[3], 1.0);
                p.line(x7, y7, x2, y2, sp[1], 1.0);
                p.line(x2, y2, x, y, sp[0], 1.0);
                p.px(x, y, WHITE);
            });
        }
        // the impact: a white star
        if age < 0.14 {
            p.glowing(hg, |p| sparkle(p, hx, hy, (SPARKLE[0] * (1.0 - age / 0.14) + SPARKLE[1]) * n, c[6], c[5], 0.0));
        }
    }
    // the dome's own light has no drawn source: it follows the dome's glow; and what glances off
    let a0 = since(t, shots[0].t, D);
    p.glow(0.0, -big_r * DOME_LIGHT[0], big_r * DOME_LIGHT[1], c[3], (DOME_LIGHT[2] + DOME_LIGHT[3] * js::max(0.0, 1.0 - a0 * 2.0)) * o.num("dome_glow"));
    let (mut hit, mut glints) = ghosts(o, &c, big_r);
    p.glowing(1.0, |p| {
        glints.at(t).draw(p, None);
        hit.at(t).draw(p, None);
    });
}
