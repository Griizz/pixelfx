// The faceted ice shell, the cracks, and the shards, mist and glints of the burst are adapted from Sprite
// Fusion's open-source ice (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{back_peak, body_of};
use pixelfx::core::bounds::{cell_box, dust, glow_reach, halo_reach, reach, rect, shard, sweep, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

const DUR: f64 = 3.3;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shatter death",
        desc: "Frost races up the body and seals it in faceted ice, a glint sweeps it, cracks spread from the chest, then it bursts into its own facets that tumble, bounce and melt.",
        tags: &["spawn", "death", "ice", "freeze", "shatter", "shards", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#0e1636", "#1a2f66", "#2557a3", "#3488d6", "#5fc0f0", "#a2e6ff", "#dcf8ff", "#ffffff"],
            "facets": 22,
            "spikes": 7,
            "cracks": 7,
            "force": 1,
            "splinters": 64,
            "mist": 14,
            "glints": 16,
            "frost": 0.7,
            "ice_glow": 1,
            "burst_glow": 1,
            "seed": 14
        }"##,
        controls: &[
            Control { key: "facets", label: "Ice facets", group: "Ice", help: "Facets the body's ice shell is cut into; each becomes a tumbling piece.", kind: ControlKind::Count { min: 8, max: 40 } },
            Control { key: "spikes", label: "Ice spikes", group: "Ice", help: "Crystal spikes growing from the shell.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "cracks", label: "Cracks", group: "Ice", help: "Cracks spreading from the chest.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "frost", label: "Frost glints", group: "Ice", help: "Chance per frame of a glint while the frost climbs.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("ice_glow", "Ice"),
            Control { key: "force", label: "Burst force", group: "Burst", help: "How hard the pieces are thrown.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "splinters", label: "Splinters", group: "Burst", help: "Small shards that fly from the burst.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "mist", label: "Frost mist", group: "Burst", help: "Clouds of vapour from the burst.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glints", label: "Glint stars", group: "Burst", help: "Stars flashing around the burst.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("burst_glow", "Burst"),
            Control { key: "palette", label: "Ice colours", group: "Colour", help: "Ice ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let fear = pose! { turn: 0.9, lean: -2, crouch: 2, fx: -9, fy: -31, bx: 9, by: -31, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.2, READY.clone()),
            key_how(0.08, fear.clone(), "snap"),
            key(0.3, pose! { ..fear, lean: -3, fy: -34 }),
            key(0.5, fear.clone()),
            key(3.3, fear),
        ]),
        hits: vec![
            Hit { t: 0.5, stop: Some(0.02), shake: Some(0.06), amp: Some(1.0), ..Hit::DEFAULT },
            Hit { t: 1.4, stop: Some(0.09), shake: Some(0.26), amp: Some(3.0), ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

const LOCK: f64 = 0.5;
const CRACK: f64 = 1.05;
const BURST: f64 = 1.4;

// what reaches: the ice (the body's box, a cell more, shaking a cell), the spikes it grows, the frost line, glow and
// sparkle, the burst's flash and the pieces it throws (their centres, a radius as large as a piece can
// get, the rime they leave), splinters, mist, glints, and the frost's own stars and chill
const IX: f64 = 0.48;
const IY: f64 = 0.42;
const SPIKE_H: [f64; 2] = [3.0, 6.0];
const SPIKE_W: [f64; 2] = [2.5, 3.5];
const SPIKE_LEAN: f64 = 2.5;
const SPIKE_BACK: f64 = 2.4;
const SIDE_H: [[f64; 2]; 2] = [[8.0, 11.0], [5.0, 7.0]];
const SIDE_X: [[f64; 2]; 2] = [[7.0, 9.0], [11.0, 13.0]];
const SIDE_LEAN: [f64; 2] = [0.25, 0.45];
const SIDE_W: [f64; 2] = [4.5, 3.5];
const PIECE_SP: [f64; 2] = [55.0, 115.0];
const PIECE_LIFE: [f64; 2] = [1.3, 1.85];
const PIECE_JIT: f64 = 18.0;
const PIECE_FLAT: f64 = 0.6;
const PIECE_UP: [f64; 2] = [110.0, 220.0];
const PIECE_G: f64 = 900.0;
const PIECE_DRAG: f64 = 0.5;
const PIECE_FLOOR: f64 = 0.55;
const PIECE_REST_V: f64 = 90.0;
const PIECE_BOUNCE: f64 = 0.32;
const PIECE_KEEP: f64 = 0.65;
const PIECE_SLIDE_V: f64 = 12.0;
const PIECE_SLIDE: f64 = 0.9;
// the pixels one block of the halo's cells can hold: the freezing front, the glint band and the cracks; the burst's flash and its hot pieces
const ICE_PX: f64 = 150.0;
const BURST_PX: f64 = 600.0;
const RIME_W: (f64, f64) = (2.0, 0.6);
const SPLINTER_A: f64 = 1.45;
const SPLINTER_V: [f64; 2] = [60.0, 180.0];
const SPLINTER_X: f64 = 6.0;
const SPLINTER_Y: f64 = 8.0;
const SPLINTER_LIFE: [f64; 2] = [0.9, 1.6];
const SPLINTER_BITS: (f64, f64, f64, f64) = (0.85, 0.6, 0.3, 3.2);
const MIST_X: f64 = 10.0;
const MIST_Y: [f64; 2] = [1.0, 20.0];
const MIST_VX: [f64; 2] = [20.0, 80.0];
const MIST_VY: [f64; 2] = [4.0, 20.0];
const MIST_LIFE: f64 = 1.1;
const MIST_SIZE: f64 = 4.5;
const GLINT_X: f64 = 16.0;
const GLINT_Y: [f64; 2] = [4.0, 38.0];
const GLINT_VX: f64 = 40.0;
const GLINT_VY: [f64; 2] = [10.0, 60.0];
const GLINT_LIFE: f64 = 1.0;
const GLINT_SIZE: f64 = 2.4;
const FROST_X: f64 = 10.0;
const FROST_VX: f64 = 12.0;
const FROST_UP: f64 = 18.0;
const FROST_LIFE: f64 = 0.5;
const FROST_SIZE: f64 = 1.8;
const CHILL_X: f64 = 8.0;
const CHILL_VX: [f64; 2] = [15.0, 50.0];
const CHILL_VY: f64 = 10.0;
const CHILL_LIFE: f64 = 1.0;
const CHILL_SIZE: f64 = 3.5;
const LOCK_STAR_X: f64 = 12.0;
const LOCK_STAR_Y: f64 = 36.0;
const LOCK_STAR_LIFE: f64 = 0.7;
const LOCK_STAR_SIZE: f64 = 2.4;
const GLEAM_X: f64 = 11.0;
const GLEAM_Y: f64 = 36.0;
const GLEAM_LIFE: f64 = 0.6;
const GLEAM_SIZE: f64 = 2.0;
const CRACK_BIT_V: [f64; 2] = [60.0, 150.0];
const CRACK_BIT_LIFT: f64 = 60.0;
const CRACK_BIT_LIFE: f64 = 0.9;
const CRACK_BITS: (f64, f64, f64, f64) = (0.8, 0.6, 0.3, 2.0);
const REST_PUFF_VX: f64 = 4.0;
const REST_PUFF_VY: [f64; 2] = [4.0, 10.0];
const REST_PUFF_LIFE: f64 = 0.8;
const REST_PUFF_SIZE: f64 = 2.5;
const LAND_DUST_X: f64 = 2.0;
const LAND_DUST_VX: [f64; 2] = [10.0, 30.0];
const LAND_DUST_VY: [f64; 2] = [2.0, 8.0];
const LAND_DUST_LIFE: f64 = 0.5;
const LAND_DUST_SIZE: f64 = 2.0;
const FROST_LINE: [f64; 2] = [6.0, 12.0];
const BACK_GLOW: (f64, f64) = (26.0, 0.25);
const GLEAM_AT: (f64, f64) = (-4.0, 8.0);
const GLEAM_ARM: f64 = 8.0;
const FLASH: (f64, f64) = (10.0, 3.0);
const HAZE: f64 = 1.8;

pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if t < BURST {
        1.0
    } else {
        0.0
    }
}

struct Spike {
    x: f64,
    base: f64,
    h: f64,
    w: f64,
    lean: f64,
    at: f64,
}
struct Piece {
    id: f64,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    r: f64,
    map: HashMap<(i64, i64), u32>,
    life: f64,
    max: f64,
    rest: bool,
    n: usize,
}
struct Rime {
    x: f64,
    w: f64,
    t0: f64,
}

struct Ice {
    w: usize,
    h: usize,
    ice: Vec<i16>,
}
impl Ice {
    fn at(&self, x: f64, y: f64) -> bool {
        x >= 0.0 && y >= 0.0 && x < self.w as f64 && y < self.h as f64 && self.ice[y as usize * self.w + x as usize] >= 0
    }
}

struct ShatterDeath {
    c: Vec<u32>,
    r: Rng,
    grid: Ice,
    col: Vec<u32>,
    glass: Vec<u32>,
    solid: Vec<bool>,
    x0: f64,
    y0: f64,
    ix: f64,
    iy: f64,
    spikes: Vec<Spike>,
    cracks: Vec<Vec<[f64; 2]>>,
    ps: Particles,
    ice_ps: Particles,
    glow: [f64; 2],
    bits: Bits,
    pieces: Vec<Piece>,
    rime: Vec<Rime>,
    t: f64,
    locked: bool,
    cracked: bool,
    burst: bool,
    splinters: usize,
    mist: usize,
    glints: usize,
    force: f64,
    frost: f64,
}

#[allow(clippy::too_many_arguments)]
fn walk(r: &Rng, grid: &Ice, cracks: &mut Vec<Vec<[f64; 2]>>, mut x: f64, mut y: f64, mut a: f64, len: f64) {
    let mut pts = vec![[x, y]];
    let mut s = 0.0;
    while s < len {
        a += r.range(-0.5, 0.5);
        x += js::cos(a) * r.range(1.4, 2.4);
        y += js::sin(a) * r.range(1.4, 2.4);
        if !grid.at(x.floor(), y.floor()) {
            break;
        }
        pts.push([x, y]);
        if pts.len() > 3 && cracks.len() < 18 && r.chance(0.15) {
            let na = a + r.sign() * r.range(0.6, 1.1);
            walk(r, grid, cracks, x, y, na, len / 2.0);
        }
        s += 1.0;
    }
    cracks.push(pts);
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let body = body_of(o.actor().unwrap(), &c);
    let w = body.w as usize + 2;
    let h = body.h as usize + 1;
    let (wf, hf) = (w as f64, h as f64);
    let x0 = body.x - 1.0;
    let y0 = body.y - 1.0;
    let mut grid = Ice { w, h, ice: vec![-1i16; w * h] };
    let mut col = vec![0u32; w * h];
    let mut glass = vec![0u32; w * h];
    let mut solid = vec![false; w * h];
    let in_body = |mx: f64, my: f64| body.on(mx, my);
    for y in 0..h {
        for x in 0..w {
            let mx = x as f64 - 1.0;
            let my = y as f64 - 1.0;
            if in_body(mx, my) || (my < body.h - 1.0 && (in_body(mx - 1.0, my) || in_body(mx + 1.0, my) || in_body(mx, my - 1.0) || in_body(mx, my + 1.0))) {
                grid.ice[y * w + x] = 0;
            }
        }
    }
    let mut seeds: Vec<[f64; 2]> = Vec::new();
    for _ in 0..o.num("facets") as usize {
        let (mut x, mut y);
        let mut tries = 0;
        loop {
            x = r.range(0.0, wf);
            y = r.range(0.0, hf);
            if !(grid.ice[y.floor() as usize * w + x.floor() as usize] < 0 && {
                tries += 1;
                tries < 40
            }) {
                break;
            }
        }
        seeds.push([x, y]);
    }
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if grid.ice[i] < 0 {
                continue;
            }
            let (fx, fy) = (x as f64, y as f64);
            let (mut d1, mut d2, mut k) = (1e9, 1e9, 0usize);
            for (j, &[sx, sy]) in seeds.iter().enumerate() {
                let d = js::hypot(fx + 0.5 - sx, (fy + 0.5 - sy) * 0.85);
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    k = j;
                } else if d < d2 {
                    d2 = d;
                }
            }
            grid.ice[i] = k as i16;
            let [sx, sy] = seeds[k];
            let lit = clamp01(0.55 + 0.35 * (rand!(k as f64, 41) - 0.5) - 0.5 * ((sx - wf / 2.0) / wf) - 0.55 * ((sy - hf / 2.0) / hf));
            let own = body.cell(fx - 1.0, fy - 1.0).map(|ci| body.list[ci].c);
            col[i] = match own {
                Some(oc) => mix(oc, c[4], 0.36),
                None => c[3],
            };
            glass[i] = c[3 + js::min(2.0, (lit * 3.0).floor()) as usize];
            let mut sc = 0;
            if d2 - d1 < 0.42 && own.is_none() {
                sc = if lit > 0.5 { c[6] } else { c[5] };
            } else if d2 - d1 < 0.42 {
                col[i] = mix(col[i], c[6], 0.45);
            }
            if !grid.at(fx - 1.0, fy) || !grid.at(fx, fy - 1.0) {
                sc = c[6];
            }
            if !grid.at(fx + 1.0, fy) || (!grid.at(fx, fy + 1.0) && y < h - 1) {
                sc = c[3];
            }
            if sc != 0 {
                col[i] = sc;
                solid[i] = true;
            }
        }
    }
    let mut spikes = Vec::new();
    for _ in 0..o.num("spikes") as usize {
        let x = r.int(1.0, wf - 2.0);
        let yy0 = r.int(2.0, hf - 3.0);
        let mut y = yy0;
        while y > 0.0 && grid.at(x, y - 1.0) {
            y -= 1.0;
        }
        if grid.at(x, y) {
            let sh = r.range(SPIKE_H[0], SPIKE_H[1]);
            let sw = r.range(SPIKE_W[0], SPIKE_W[1]);
            let lean = r.range(-SPIKE_LEAN, SPIKE_LEAN);
            let at = LOCK + r.range(-0.02, 0.08);
            spikes.push(Spike { x: x0 + x + 0.5, base: y0 + y + 1.0, h: sh, w: sw, lean, at });
        }
    }
    for sd in [-1.0, 1.0] {
        for i in 0..2 {
            let k = (i != 0) as usize;
            let sh = r.range(SIDE_H[k][0], SIDE_H[k][1]);
            let x = sd * r.range(SIDE_X[k][0], SIDE_X[k][1]);
            let lean = sd * sh * r.range(SIDE_LEAN[0], SIDE_LEAN[1]);
            let at = r.range(0.08, 0.2);
            spikes.push(Spike { x, base: 0.0, h: sh, w: SIDE_W[k], lean, at });
        }
    }
    let ix = js::round(wf * IX);
    let iy = js::round(hf * IY);
    let mut cracks = Vec::new();
    let nc = o.num("cracks") as usize;
    for i in 0..nc {
        let a = (i as f64 / nc as f64) * TAU + r.range(-0.3, 0.3);
        walk(&r, &grid, &mut cracks, ix, iy, a, 20.0);
    }
    let glow = [o.num("ice_glow"), o.num("burst_glow")];
    // the frost's particles and the burst's are two systems, each lit by its own group
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let mut ice_ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    for k in [P::STAR, P::VAPOUR] {
        ice_ps.glow[k as usize] = glow[0];
        ps.glow[k as usize] = glow[1];
    }
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    Box::new(ShatterDeath {
        c,
        r,
        grid,
        col,
        glass,
        solid,
        x0,
        y0,
        ix,
        iy,
        spikes,
        cracks,
        ps,
        ice_ps,
        glow,
        bits,
        pieces: Vec::new(),
        rime: Vec::new(),
        t: 0.0,
        locked: false,
        cracked: false,
        burst: false,
        splinters: o.num("splinters") as usize,
        mist: o.num("mist") as usize,
        glints: o.num("glints") as usize,
        force: o.num("force"),
        frost: o.num("frost"),
    })
}

// no piece can be bounded by a seed-free rule (a cell can be as big as the shell), so its radius is taken as this many
// times the mean cell's, which random cells of `facets` seeds do not pass
const CELL_SPREAD: f64 = 2.5;

// where the pieces' centres go: each starts in the shell (grid cells `x` by `y`, from `x0`, `y0`), is thrown from the
// chest (`ix`, `iy`) at a speed and angle by where it starts, and steps the way `update` does for its life; a piece
// of radius `rr` bounces off a floor `PIECE_FLOOR` of its radius up, so the lowest and the highest floor are taken
#[allow(clippy::too_many_arguments)]
fn piece_span(o: &Opts, x0: f64, y0: f64, w: f64, h: f64, ix: f64, iy: f64, rr: f64) -> ([f64; 2], [f64; 2]) {
    let (mut sx, mut sy) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    const STEPS: usize = 8;
    let force = o.num("force");
    for i in 0..=STEPS {
        for j in 0..=STEPS {
            let (cx, cy) = (w * i as f64 / STEPS as f64, h * j as f64 / STEPS as f64);
            let (dx, dy) = (cx - ix, cy - iy);
            let hy = js::hypot(dx, dy);
            let d = if hy != 0.0 && !hy.is_nan() { hy } else { 1.0 };
            for sp in PIECE_SP {
                for jit in [-PIECE_JIT, PIECE_JIT] {
                    for up in PIECE_UP {
                        for rad in [1.0, rr] {
                            let (mut px, mut py) = (x0 + cx, y0 + cy);
                            let (mut vx, mut vy) = ((dx / d) * sp * force + jit, (dy / d) * sp * force * PIECE_FLAT - up * force);
                            let mut t = 0.0;
                            while t < PIECE_LIFE[1] {
                                t += SIM_STEP;
                                vy += PIECE_G * SIM_STEP;
                                vx -= vx * PIECE_DRAG * SIM_STEP;
                                px += vx * SIM_STEP;
                                py += vy * SIM_STEP;
                                sx = [sx[0].min(px), sx[1].max(px)];
                                sy = [sy[0].min(py), sy[1].max(py)];
                                let floor = -rad * PIECE_FLOOR;
                                if py > floor && vy > 0.0 {
                                    py = floor;
                                    if vy > PIECE_REST_V {
                                        vy *= -PIECE_BOUNCE;
                                        vx *= PIECE_KEEP;
                                    } else if vx.abs() > PIECE_SLIDE_V {
                                        vy = 0.0;
                                        vx *= PIECE_SLIDE;
                                    } else {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    (sx, sy)
}

fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (x0, y0, w, h) = (a.x - 1.0, a.y - 1.0, a.w + 2.0, a.h + 1.0);
    let (ix, iy) = (js::round(w * IX), js::round(h * IY));
    let chest = (x0 + ix, y0 + iy);
    // the ice, shaking a cell, and its outline a cell out
    let (ice_k, burst_k) = (o.num("ice_glow"), o.num("burst_glow"));
    let mut e = cell_box(x0 - 1.0 - 1.0, y0, x0 + w + 1.0, y0 + h - 1.0);
    let body = e;
    // the spikes: grown from the shell, and the pairs at the sides, overshooting as they rise
    let peak = back_peak(SPIKE_BACK);
    let spike = |x: [f64; 2], base: [f64; 2], hh: f64, ww: f64, lean: f64| {
        let m = ww / 2.0 + lean * peak + 2.0 + 1.0;
        cell_box(x[0] - m, base[0] - hh * peak - 1.0, x[1] + m, base[1]).grow(1.0)
    };
    if o.num("spikes") > 0.0 {
        e = e.union(spike([x0 + 1.5, x0 + w - 1.5], [y0 + 1.0, y0 + h], SPIKE_H[1], SPIKE_W[1], SPIKE_LEAN));
    }
    for k in 0..2 {
        let hh = SIDE_H[k][1];
        e = e.union(spike([-SIDE_X[k][1], SIDE_X[k][1]], [0.0; 2], hh, SIDE_W[k], hh * SIDE_LEAN[1]));
    }
    let line = FROST_LINE[0] + FROST_LINE[1];
    e = e.union(cell_box(-line - 1.0, -1.0, line + 1.0, 1.0)).union(glow_reach(0.0, -2.0, BACK_GLOW.0, BACK_GLOW.1 * ice_k));
    // what lights the scene: the ice's front, glints and cracks, and the burst's flash and pieces
    let gleam = reach(GLEAM_AT.0, y0 + GLEAM_AT.1, GLEAM_ARM);
    let flash = reach(chest.0, chest.1, FLASH.0 + FLASH.1);
    e = e.union(gleam).union(flash).union(halo_reach(body.union(gleam), ICE_PX, ice_k));
    // the pieces: centres, and the cells of a piece's disc round them
    let rr = CELL_SPREAD * (w * h / (o.num("facets") * PI)).sqrt() + 1.0;
    let (px, py) = piece_span(o, x0, y0, w, h, ix, iy, rr);
    let disc = rr.ceil() + 1.0;
    e = e.union(rect(px, py).grow(disc)).union(halo_reach(flash.union(rect(px, py).grow(disc)), BURST_PX, burst_k));
    e = e.union(sweep(Extent::ZERO.grow(RIME_W.0 + RIME_W.1 * rr + 1.5), px, [0.0, 1.0]));
    e = e.union(dust(&Fly::over([px[0] - LAND_DUST_X, px[1] + LAND_DUST_X], [-0.5; 2], [-LAND_DUST_VX[1], LAND_DUST_VX[1]], [-LAND_DUST_VY[1], -LAND_DUST_VY[0]], LAND_DUST_LIFE), LAND_DUST_SIZE));
    e = e.union(dust(&Fly::over(px, [py[0] - 1.0, py[1] - 1.0], [-REST_PUFF_VX, REST_PUFF_VX], [-REST_PUFF_VY[1], -REST_PUFF_VY[0]], REST_PUFF_LIFE), REST_PUFF_SIZE * HAZE));
    e = e.union(twinkle(&Fly::over(px, py, [0.0; 2], [-6.0; 2], 0.3), 1.2));
    // the frost, chill, lock and gleam stars, the cracking shards, then the burst's splinters, mist and glints
    if o.num("frost") > 0.0 {
        e = e.union(twinkle(&Fly::over([-FROST_X, FROST_X], [y0, y0 + h], [-FROST_VX, FROST_VX], [-FROST_UP, 0.0], FROST_LIFE), FROST_SIZE));
    }
    e = e.union(dust(&Fly::over([-CHILL_X, CHILL_X], [-1.0; 2], [-CHILL_VX[1], CHILL_VX[1]], [-CHILL_VY, -2.0], CHILL_LIFE), CHILL_SIZE * HAZE));
    e = e.union(twinkle(&Fly::over([-LOCK_STAR_X, LOCK_STAR_X], [-LOCK_STAR_Y, -4.0], [0.0; 2], [-4.0; 2], LOCK_STAR_LIFE), LOCK_STAR_SIZE));
    e = e.union(twinkle(&Fly::over([-GLEAM_X, GLEAM_X], [-GLEAM_Y, -2.0], [0.0; 2], [-3.0; 2], GLEAM_LIFE), GLEAM_SIZE));
    let bits = Fly::at(chest.0, chest.1, CRACK_BIT_LIFE).polar([0.0, TAU], CRACK_BIT_V).push([0.0; 2], [-CRACK_BIT_LIFT; 2]);
    e = e.union(shard(&bits, CRACK_BITS.0, CRACK_BITS.1, CRACK_BITS.2, CRACK_BITS.3));
    if o.num("splinters") > 0.0 {
        let f = Fly::at(chest.0, chest.1, SPLINTER_LIFE[1]).x(-SPLINTER_X, SPLINTER_X).y(-SPLINTER_Y, SPLINTER_Y).polar([-PI / 2.0 - SPLINTER_A, -PI / 2.0 + SPLINTER_A], SPLINTER_V);
        e = e.union(shard(&f, SPLINTER_BITS.0, SPLINTER_BITS.1, SPLINTER_BITS.2, SPLINTER_BITS.3));
    }
    if o.num("mist") > 0.0 {
        e = e.union(dust(&Fly::over([-MIST_X, MIST_X], [-MIST_Y[1], -MIST_Y[0]], [-MIST_VX[1], MIST_VX[1]], [-MIST_VY[1], -MIST_VY[0]], MIST_LIFE), MIST_SIZE * HAZE));
    }
    if o.num("glints") > 0.0 {
        e = e.union(twinkle(&Fly::over([-GLINT_X, GLINT_X], [-GLINT_Y[1], -GLINT_Y[0]], [-GLINT_VX, GLINT_VX], [-GLINT_VY[1], -GLINT_VY[0]], GLINT_LIFE), GLINT_SIZE));
    }
    e
}

impl ShatterDeath {
    fn level(&self, t: f64) -> f64 {
        self.grid.h as f64 * (1.0 - ease::out_cubic(clamp01(t / LOCK)))
    }
    fn shatter(&mut self) {
        let (c, r) = (&self.c, &self.r);
        let (w, h) = (self.grid.w, self.grid.h);
        let mut keys: Vec<i16> = Vec::new();
        let mut cells: HashMap<i16, Vec<(f64, f64, u32)>> = HashMap::new();
        for y in 0..h {
            for x in 0..w {
                let k = self.grid.ice[y * w + x];
                if k < 0 {
                    continue;
                }
                let i = y * w + x;
                let v = if self.solid[i] { self.col[i] } else { mix(self.col[i], self.glass[i], 0.3) };
                cells
                    .entry(k)
                    .or_insert_with(|| {
                        keys.push(k);
                        Vec::new()
                    })
                    .push((x as f64, y as f64, v));
            }
        }
        for k in keys {
            let px = &cells[&k];
            let (mut cx, mut cy) = (0.0, 0.0);
            for &(x, y, _) in px {
                cx += x + 0.5;
                cy += y + 0.5;
            }
            cx /= px.len() as f64;
            cy /= px.len() as f64;
            let mut map = HashMap::new();
            let rr = js::max_n(&px.iter().map(|&(x, y, _)| js::hypot(x + 0.5 - cx, y + 0.5 - cy)).collect::<Vec<_>>()) + 1.0;
            for &(x, y, v) in px {
                map.insert((js::round(x + 0.5 - cx) as i64, js::round(y + 0.5 - cy) as i64), v);
            }
            let dx = cx - self.ix;
            let dy = cy - self.iy;
            let hy = js::hypot(dx, dy);
            let d = if hy != 0.0 && !hy.is_nan() { hy } else { 1.0 };
            let sp = r.range(PIECE_SP[0], PIECE_SP[1]) * self.force;
            let life = r.range(PIECE_LIFE[0], PIECE_LIFE[1]);
            let vx = (dx / d) * sp + r.range(-PIECE_JIT, PIECE_JIT);
            let vy = (dy / d) * sp * PIECE_FLAT - r.range(PIECE_UP[0], PIECE_UP[1]) * self.force;
            let va = r.range(-9.0, 9.0);
            let id = self.pieces.len() as f64 + 1.0;
            self.pieces.push(Piece { id, x: self.x0 + cx, y: self.y0 + cy, vx, vy, a: 0.0, va, r: rr, map, life, max: life, rest: false, n: px.len() });
        }
        let (ix, iy, x0, y0) = (self.ix, self.iy, self.x0, self.y0);
        for _ in 0..self.splinters {
            let a = -PI / 2.0 + r.range(-SPLINTER_A, SPLINTER_A);
            let sp = r.range(SPLINTER_V[0], SPLINTER_V[1]);
            self.bits.add(Bit {
                kind: B::SHARD,
                x: x0 + ix + r.range(-SPLINTER_X, SPLINTER_X),
                y: y0 + iy + r.range(-SPLINTER_Y, SPLINTER_Y),
                vx: js::cos(a) * sp,
                vy: js::sin(a) * sp,
                g: SPLINTER_BITS.0,
                drag: SPLINTER_BITS.1,
                bounce: SPLINTER_BITS.2,
                life: r.range(SPLINTER_LIFE[0], SPLINTER_LIFE[1]),
                a: r.range(0.0, TAU),
                va: r.range(-20.0, 20.0),
                s: r.range(1.5, SPLINTER_BITS.3),
                c: r.pick(&[c[7], c[6], c[5]]),
                ..Bit::default()
            });
        }
        for _ in 0..self.mist {
            self.ps.spawn(P::VAPOUR, r.range(-MIST_X, MIST_X), -r.range(MIST_Y[0], MIST_Y[1]), r.sign() * r.range(MIST_VX[0], MIST_VX[1]), -r.range(MIST_VY[0], MIST_VY[1]), r.range(0.6, MIST_LIFE), if r.chance(0.5) { c[6] } else { c[5] }, r.range(2.5, MIST_SIZE), 0.0, 0);
        }
        for _ in 0..self.glints {
            self.ps.spawn(P::STAR, r.range(-GLINT_X, GLINT_X), -r.range(GLINT_Y[0], GLINT_Y[1]), r.range(-GLINT_VX, GLINT_VX), -r.range(GLINT_VY[0], GLINT_VY[1]), r.range(0.4, GLINT_LIFE), r.pick(&[WHITE, c[6]]), r.range(1.0, GLINT_SIZE), 0.0, 0);
        }
    }
}

impl Sim for ShatterDeath {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        {
            let (c, r) = (&self.c, &self.r);
            let ps = &mut self.ice_ps;
            if t < LOCK {
                let y = self.y0 + self.grid.h as f64 * (1.0 - ease::out_cubic(clamp01(t / LOCK)));
                if r.chance(self.frost) {
                    ps.spawn(P::STAR, r.range(-FROST_X, FROST_X), y, r.range(-FROST_VX, FROST_VX), -r.range(0.0, FROST_UP), r.range(0.25, FROST_LIFE), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.8, FROST_SIZE), 0.0, 0);
                }
                if r.chance(0.25) {
                    ps.spawn(P::VAPOUR, r.range(-CHILL_X, CHILL_X), -1.0, r.sign() * r.range(CHILL_VX[0], CHILL_VX[1]), -r.range(2.0, CHILL_VY), r.range(0.6, CHILL_LIFE), c[6], r.range(2.0, CHILL_SIZE), 0.0, 0);
                }
            }
            if !self.locked && t >= LOCK {
                self.locked = true;
                for _ in 0..6 {
                    ps.spawn(P::STAR, r.range(-LOCK_STAR_X, LOCK_STAR_X), -r.range(4.0, LOCK_STAR_Y), 0.0, -4.0, r.range(0.35, LOCK_STAR_LIFE), r.pick(&[WHITE, c[6]]), r.range(1.2, LOCK_STAR_SIZE), 0.0, 0);
                }
            }
            if self.locked && t < CRACK && r.chance(0.08) {
                ps.spawn(P::STAR, r.range(-GLEAM_X, GLEAM_X), -r.range(2.0, GLEAM_Y), 0.0, -3.0, r.range(0.3, GLEAM_LIFE), r.pick(&[WHITE, c[6]]), r.range(0.8, GLEAM_SIZE), 0.0, 0);
            }
            if !self.cracked && t >= CRACK {
                self.cracked = true;
                for _ in 0..5 {
                    let a = r.range(0.0, TAU);
                    let sp = r.range(CRACK_BIT_V[0], CRACK_BIT_V[1]);
                    self.bits.add(Bit {
                        kind: B::SHARD,
                        x: self.x0 + self.ix,
                        y: self.y0 + self.iy,
                        vx: js::cos(a) * sp,
                        vy: js::sin(a) * sp - CRACK_BIT_LIFT,
                        g: CRACK_BITS.0,
                        drag: CRACK_BITS.1,
                        bounce: CRACK_BITS.2,
                        life: r.range(0.5, CRACK_BIT_LIFE),
                        a: r.range(0.0, TAU),
                        va: r.range(-20.0, 20.0),
                        s: r.range(1.0, CRACK_BITS.3),
                        c: c[6],
                        ..Bit::default()
                    });
                }
            }
        }
        if !self.burst && t >= BURST {
            self.burst = true;
            self.shatter();
        }
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        let mut i = self.pieces.len();
        while i > 0 {
            i -= 1;
            let q = &mut self.pieces[i];
            q.life -= dt;
            if q.life <= 0.0 {
                self.pieces.remove(i);
                continue;
            }
            if q.rest {
                if t < DUR - 0.9 && r.chance(0.02) {
                    ps.spawn(P::VAPOUR, q.x, q.y - 1.0, r.range(-REST_PUFF_VX, REST_PUFF_VX), -r.range(REST_PUFF_VY[0], REST_PUFF_VY[1]), r.range(0.5, REST_PUFF_LIFE), c[5], r.range(1.5, REST_PUFF_SIZE), 0.0, 0);
                }
                continue;
            }
            q.vy += PIECE_G * dt;
            q.vx -= q.vx * PIECE_DRAG * dt;
            q.x += q.vx * dt;
            q.y += q.vy * dt;
            q.a += q.va * dt;
            let g = -q.r * PIECE_FLOOR;
            if q.y > g && q.vy > 0.0 {
                q.y = g;
                if q.vy > PIECE_REST_V {
                    self.rime.push(Rime { x: q.x, w: RIME_W.0 + q.r * RIME_W.1, t0: t });
                    q.vy *= -PIECE_BOUNCE;
                    q.vx *= PIECE_KEEP;
                    q.va = q.va * 0.5 + r.range(-4.0, 4.0);
                    if q.n > 8 {
                        ps.spawn(P::STAR, q.x, q.y, 0.0, -6.0, 0.3, WHITE, 1.2, 0.0, 0);
                    }
                    for _ in 0..2 {
                        ps.spawn(P::DUST, q.x + r.range(-LAND_DUST_X, LAND_DUST_X), -0.5, r.sign() * r.range(LAND_DUST_VX[0], LAND_DUST_VX[1]), -r.range(LAND_DUST_VY[0], LAND_DUST_VY[1]), r.range(0.3, LAND_DUST_LIFE), c[5], r.range(1.2, LAND_DUST_SIZE), 0.0, 0);
                    }
                } else if q.vx.abs() > PIECE_SLIDE_V {
                    q.vy = 0.0;
                    q.vx *= PIECE_SLIDE;
                    q.va *= 0.85;
                } else {
                    q.rest = true;
                    q.vx = 0.0;
                    q.vy = 0.0;
                }
            }
        }
        self.bits.update(dt);
        ps.update(dt);
        self.ice_ps.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let k = smooth(0.1, LOCK, t) * (1.0 - smooth(BURST + 0.6, BURST + 1.6, t));
        let reach = FROST_LINE[0] + FROST_LINE[1] * smooth(0.0, LOCK + 0.3, t);
        if k > 0.0 {
            let mut x = (-reach).floor();
            while x <= reach.ceil() {
                let h = rand!(x, 17);
                let e = 1.0 - x.abs() / (reach + 1.0);
                p.dot(x, 0.0, if h < 0.3 { WHITE } else { c[6] }, k * js::min(1.0, e * 2.0));
                if h < 0.5 {
                    p.dot(x, 1.0, c[5], k * e);
                }
                if h < 0.35 && e > 0.3 {
                    p.dot(x, -1.0, c[6], k * e);
                }
                x += 1.0;
            }
        }
        if k > 0.0 {
            p.glow(0.0, -2.0, BACK_GLOW.0, c[4], BACK_GLOW.1 * k * self.glow[0]);
        }
        for rm in &self.rime {
            let a = clamp01((t - rm.t0) / 0.08) * (1.0 - smooth(DUR - 1.0, DUR - 0.15, t));
            let mut x = (rm.x - rm.w).floor();
            while x <= rm.x + rm.w {
                let h = rand!(x, 23);
                if h < 0.7 {
                    p.dot(x, 0.0, if h < 0.25 { WHITE } else { c[6] }, a);
                }
                if h < 0.3 {
                    p.dot(x, 1.0, c[5], a * 0.7);
                }
                x += 1.0;
            }
        }
        p.glowing(1.0, |p| {
            self.ice_ps.draw(p, Some(Pass::Back));
            self.ps.draw(p, Some(Pass::Back));
        });
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let (x0, y0) = (self.x0, self.y0);
        let grid = &self.grid;
        let (w, h) = (grid.w, grid.h);
        let (wf, hf) = (w as f64, h as f64);
        let glow = self.glow;
        if !self.burst {
            let lv = self.level(t);
            let shake = if t > CRACK && t < BURST { (if (t * 50.0).floor() % 2.0 != 0.0 { 1.0 } else { -1.0 }) * (if t > BURST - 0.15 { 1.0 } else { 0.5 }) } else { 0.0 };
            let glint = if t > LOCK { ((t - LOCK) * 0.9) % 1.6 } else { -1.0 };
            // the freezing front and the glint's band throw light, the rest of the shell does not
            p.glowing(1.0, |p| for y in 0..h {
                let fy = y as f64;
                if fy < lv.floor() {
                    continue;
                }
                for x in 0..w {
                    let fx = x as f64;
                    let i = y * w + x;
                    if grid.ice[i] < 0 {
                        continue;
                    }
                    // JS compares a Uint32Array read (col) with ramp colors: only a value still taken from col
                    // matches col[i], and it never matches C[3]
                    let mut lit = false;
                    let (mut col, mut from_col) = if fy == lv.floor() && t < LOCK {
                        lit = true;
                        (if rand!(fx, 5) < 0.6 { WHITE } else { c[6] }, false)
                    } else if (LOCK..LOCK + 0.05).contains(&t) {
                        (WHITE, false)
                    } else {
                        (self.col[i], true)
                    };
                    let g = ((fx + (hf - fy) * 0.6) / (wf + hf * 0.6) - glint).abs();
                    let on = (0.0..=1.0).contains(&glint);
                    if on && g < 0.035 {
                        col = WHITE;
                        from_col = false;
                        lit = true;
                    } else if on && g < 0.07 && (from_col || col != c[3]) {
                        col = c[6];
                        from_col = false;
                        lit = true;
                    }
                    p.glowing(if lit { glow[0] } else { 0.0 }, |p| p.px(x0 + fx + shake, y0 + fy, col));
                    if !self.solid[i] && from_col {
                        p.glowing(0.0, |p| p.blend(x0 + fx + shake, y0 + fy, self.glass[i], 0.3));
                    }
                }
            });
            let mut y = js::max(0.0, lv.floor() - 1.0);
            while y <= hf {
                let mut x = -1.0;
                while x <= wf {
                    if !grid.at(x, y) && (grid.at(x - 1.0, y) || grid.at(x + 1.0, y) || (grid.at(x, y + 1.0) && y + 1.0 >= lv) || grid.at(x, y - 1.0)) && y < hf {
                        p.px(x0 + x + shake, y0 + y, c[0]);
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
            for s in &self.spikes {
                let g = ease::out_back_s(clamp01((t - s.at) / 0.12), SPIKE_BACK);
                if g > 0.0 {
                    crystal(p, s.x + shake, s.base, s.h * g, s.w, s.lean * g, c, &CrystalOpts { white: t < s.at + 0.04, ..CrystalOpts::default() });
                }
            }
            // the cracks and the gleam throw light
            p.glowing(glow[0], |p| {
                if self.cracked {
                    let k = clamp01((t - CRACK) / 0.25);
                    for pts in &self.cracks {
                        let n = (pts.len() as f64 * k).floor() as usize;
                        for (i, &[x, y]) in pts.iter().enumerate().take(n) {
                            let fresh = i as f64 > n as f64 - 3.0 && t - CRACK < 0.3;
                            p.px(x0 + x + shake, y0 + y, if fresh { WHITE } else { c[7] });
                            if !fresh {
                                p.px(x0 + x + shake, y0 + y + 1.0, c[1]);
                            }
                        }
                    }
                }
                if t > LOCK && t < LOCK + 0.18 {
                    sparkle(p, GLEAM_AT.0, y0 + GLEAM_AT.1, js::round(GLEAM_ARM * (1.0 - (t - LOCK) / 0.18)), WHITE, c[5], 0.0);
                }
            });
        } else if t < BURST + 0.08 {
            let k = (t - BURST) / 0.08;
            p.glowing(glow[1], |p| p.circle(x0 + self.ix, y0 + self.iy, FLASH.0 * (1.0 - k) + FLASH.1, WHITE, 1.0));
        }
        // the big pieces are hot as they leave
        p.glowing(1.0, |p| for q in &self.pieces {
            p.glowing(if q.n > 6 { glow[1] } else { 0.0 }, |p| {
            let ca = js::cos(q.a);
            let sa = js::sin(q.a);
            let fade = js::min(1.0, q.life / 0.5);
            let r = q.r.ceil();
            let mut py = -r;
            while py <= r {
                let mut px = -r;
                while px <= r {
                    let ux = js::round(px * ca + py * sa);
                    let uy = js::round(-px * sa + py * ca);
                    if let Some(&col) = q.map.get(&(ux as i64, uy as i64)) {
                        if rand!(ux, uy, q.id) < fade {
                            p.px(q.x.floor() + px, q.y.floor() + py, if q.max - q.life < 0.05 { WHITE } else { col });
                        }
                    }
                    px += 1.0;
                }
                py += 1.0;
            }
            });
        });
        self.bits.draw(p);
        p.glowing(1.0, |p| {
            self.ice_ps.draw(p, Some(Pass::Front));
            self.ps.draw(p, Some(Pass::Front));
        });
    }
}
