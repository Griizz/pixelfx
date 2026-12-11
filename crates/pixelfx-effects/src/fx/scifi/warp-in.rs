// The column (bands of the ramp across it, strands, pulses scrolling along it, a guide thread before it lands,
// rings riding it) is adapted from Sprite Fusion's open-source holy light
// (https://www.spritefusion.com/pixel-art-vfx/holy-light), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::bounds::{drift, glow_radius, glow_reach, mote, rect, spark, twinkle, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

const ORIGIN: [f64; 2] = [96.0, 128.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Warp in",
        desc: "A beam slams down, rings run down it and a scanline paints the hero in from head to toe, white-hot pixels cooling to their own colors; the beam pinches shut in sparks.",
        tags: &["scifi", "teleport", "warp", "beam", "spawn", "arrive", "one-shot"],
        canvas: reach!(extent),
        duration: 3.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#0b1030", "#152a63", "#1d4f9e", "#2582d2", "#36b9ee", "#8ae8ff", "#d4fbff", "#ffffff"],
            "width": 15,
            "strands": 5,
            "ring_gap": 0.17,
            "gather": 0.8,
            "slam_sparks": 34,
            "slam_dust": 18,
            "snap_sparks": 22,
            "motes": 18,
            "glow": 1,
            "seed": 3
        }"##,
        steps: &[("ring_gap", Step::Num(0.01)), ("gather", Step::Num(0.05)), ("glow", Step::Num(0.05))],
        controls: &[
            Control { key: "width", label: "Beam width", group: "Beam", help: "Half width of the beam.", kind: ControlKind::Num { min: 6.0, max: 30.0, step: 1.0 } },
            Control { key: "strands", label: "Beam strands", group: "Beam", help: "Thin bright threads drifting inside the beam.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "ring_gap", label: "Ring spacing", group: "Beam", help: "Time between rings running down the beam; smaller gives more rings.", kind: ControlKind::Num { min: 0.08, max: 0.4, step: 0.01 } },
            Control { key: "glow", label: "Beam glow", group: "Beam", help: "Strength of the light along the beam.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "gather", label: "Gathering streaks", group: "Landing", help: "How often energy streaks in before the beam lands.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "slam_sparks", label: "Slam sparks", group: "Landing", help: "Sparks thrown up when the beam slams down.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "slam_dust", label: "Slam vapour", group: "Landing", help: "Puffs of vapour blown out along the floor on the slam.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "snap_sparks", label: "Closing sparks", group: "Closing", help: "Sparks thrown out as the beam snaps shut.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "motes", label: "Rising motes", group: "Closing", help: "Motes that keep rising where the beam stood.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "palette", label: "Beam colours", group: "Colour", help: "Ramp of the beam's light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let inp = pose! { crouch: 7, lean: 3, fx: 9, fy: -12, bx: 12, by: -12, ffx: 8, fbx: -6 };
    Act {
        on_body: true,
        follow: Some(0.0),
        poses: Some(vec![
            key(0.0, inp.clone()),
            key(1.82, inp),
            key(2.05, pose! { crouch: 3, fx: 8, fy: -19, bx: 8, by: -18, ffx: 4, fbx: -3 }),
            key(2.5, READY.clone()),
            key(3.0, READY.clone()),
        ]),
        ..Act::DEFAULT
    }
}

// the beats: the guide thread, the slam, the tube opens, the scan, the cooling, the beam narrows, it snaps shut
const SLAM: f64 = 0.34;
const OPEN: f64 = 0.52;
const SCAN0: f64 = 0.62;
const SCAN1: f64 = 1.4;
const COOL: f64 = 0.42;
const DONE: f64 = SCAN1 + COOL;
const CLOSE: f64 = 1.9;
const SNAP: f64 = 2.16;
const TOP: f64 = -ORIGIN[1];

// how the beam overshoots as it lands (decaying, hum), how far past its half width the column is drawn, the glow
// down the column (radius per half width, past it; strength hollow, strength tube), the glow on its sides (offset,
// radius past, strength), a ring (rise below the sky, per half width, past it, depth, light past, strength), the
// floor pool (per half width, wobble, light offset, light radius per pool, strength) and its rows, the rings
// spreading on the floor, the slam's wave, the snap's ring, how flat they lie, the scanline (past the beam, light,
// arm), the guide's light and the target ring, the slam's flash
const OVER: [f64; 2] = [0.45, 0.03];
const HALO: f64 = 1.35;
const COL_GLOW: [f64; 4] = [2.6, 6.0, 0.55, 0.32];
const SIDE_GLOW: [f64; 3] = [3.0, 8.0, 0.24];
const RING: [f64; 6] = [6.0, 1.18, 1.0, 2.6, 6.0, 0.25];
const POOL: [f64; 5] = [1.9, 2.0, 0.6, 1.3, 0.3];
const POOL_ROWS: i32 = 4;
const FLOOR_RING: [f64; 2] = [1.2, 1.3];
const SHOCK: f64 = 92.0;
const SNAP_RING: [f64; 2] = [10.0, 26.0];
const FLAT: f64 = 0.16;
const SCAN_W: f64 = 1.5;
const SCAN_GLOW: [f64; 2] = [5.0, 0.5];
const SCAN_ARM: f64 = 2.0;
const GUIDE_GLOW: f64 = 10.0;
const TARGET: [f64; 2] = [34.0, 12.0];
const SLAM_ARM: f64 = 12.0;
// the lights the slam and the snap flare (y, radius, strength)
const SLAM_LIGHTS: [[f64; 3]; 2] = [[-40.0, 120.0, 1.0], [-10.0, 44.0, 0.9]];
const SNAP_LIGHTS: [[f64; 3]; 2] = [[-1.0, 32.0, 0.5], [-1.0, 10.0, 0.5]];

// what is spawned: ranges of start x and y (up), vx, vy (up), life and size
struct Burst {
    x: [f64; 2],
    y: [f64; 2],
    vx: [f64; 2],
    vy: [f64; 2],
    life: [f64; 2],
    size: [f64; 2],
}
// energy streaks in (angle off the floor as shares of pi, distance, life; flatten, where they aim)
const GATHER_ANG: [f64; 2] = [0.95, 0.05];
const GATHER_D: [f64; 2] = [30.0, 64.0];
const GATHER_T: [f64; 2] = [0.18, 0.28];
const GATHER_SQ: f64 = 0.8;
const AIM: f64 = -2.0;
const FLOOR_MIST: Burst = Burst { x: [30.0, 56.0], y: [0.0, 2.0], vx: [40.0, 70.0], vy: [0.0, 4.0], life: [0.3, 0.45], size: [2.0, 3.0] };
// the slam's sparks (angle off straight up, speed, share of the beam's width, life), vapour and stars (their x is a
// share of the width)
const SLAM_SPARK: ([f64; 2], [f64; 2], f64, [f64; 2]) = ([0.35, 1.45], [110.0, 270.0], 0.6, [0.25, 0.75]);
const SLAM_DUST: Burst = Burst { x: [4.0, 18.0], y: [0.0, 4.0], vx: [40.0, 150.0], vy: [2.0, 18.0], life: [0.5, 0.95], size: [3.0, 6.0] };
const SLAM_STAR_X: f64 = 1.3;
const SLAM_STARS: Burst = Burst { x: [0.0, 0.0], y: [2.0, 40.0], vx: [-20.0, 20.0], vy: [10.0, 40.0], life: [0.4, 0.8], size: [1.0, 2.2] };
// the beam sheds streaks (x a share of its width) and glints, and the floor puffs
const BEAM_STREAK_X: f64 = 0.8;
const BEAM_STREAK: Burst = Burst { x: [0.0, 0.0], y: [9.0, 36.0], vx: [0.0, 0.0], vy: [60.0, 110.0], life: [0.3, 0.45], size: [1.0, 1.0] };
const GLINT_X: [f64; 2] = [0.8, 1.3];
const GLINT: Burst = Burst { x: [0.0, 0.0], y: [4.0, 70.0], vx: [0.0, 0.0], vy: [5.0, 20.0], life: [0.3, 0.6], size: [0.6, 1.8] };
const PUFF: Burst = Burst { x: [8.0, 16.0], y: [0.0, 3.0], vx: [20.0, 50.0], vy: [2.0, 8.0], life: [0.5, 0.8], size: [2.5, 4.0] };
// bits off the body's edges as the scanline crosses, glints once it is set
const SCAN_BIT: Burst = Burst { x: [0.0, 0.0], y: [0.0, 0.0], vx: [40.0, 90.0], vy: [-20.0, 10.0], life: [0.15, 0.3], size: [0.6, 0.6] };
const SET_STAR: Burst = Burst { x: [0.0, 0.0], y: [0.0, 0.0], vx: [-6.0, 6.0], vy: [6.0, 20.0], life: [0.4, 0.8], size: [1.0, 2.0] };
// the snap's sparks (angle either side of straight up, speed, x, life), stars and motes
const SNAP_SPARK: (f64, [f64; 2], f64, [f64; 2]) = (1.4, [90.0, 260.0], 2.0, [0.2, 0.6]);
const SNAP_STAR: Burst = Burst { x: [-16.0, 16.0], y: [0.0, 46.0], vx: [-10.0, 10.0], vy: [8.0, 26.0], life: [0.5, 0.9], size: [0.6, 1.8] };
const SNAP_MOTE: Burst = Burst { x: [-6.0, 6.0], y: [10.0, 100.0], vx: [-6.0, 6.0], vy: [14.0, 40.0], life: [0.5, 0.75], size: [0.5, 1.4] };
// a streak's trail (it is clamped at 7 long) and glow, a spark's trail
const STREAK_REACH: f64 = 8.0;

// vapour (the engine's `P::VAPOUR`): drag 4 and a rise of 5, a disc of 1.5 size and a haze of 1.8 that
fn vapour(f: &Fly, size: f64) -> Extent {
    drift(f, [0.0; 2], [-5.0; 2], 4.0, 4.0).grow((1.5 * size + 1.0).max(glow_radius(1.5 * size * 1.8, 0.16) + 0.5))
}
// a streak (`P::STREAK`) speeds up as it flies
fn streak(f: &Fly) -> Extent {
    drift(f, [0.0; 2], [0.0; 2], -3.0, -3.0).grow(STREAK_REACH)
}

// the beam at its widest, its light and the rings and floor round it, the scanline and the body it builds, and what
// is thrown up at the slam and the snap
fn extent(o: &Opts) -> Extent {
    let a = o.actor().expect("warp-in needs an actor");
    let (ww, gw) = (o.num("width"), o.num("glow"));
    let wm = ww * (1.0 + OVER[0] + OVER[1]);
    let big = 1e6;
    // the glows down the column are cut at the sky by their own radius
    let sky = Extent::new(big, 2.0 + 0.5 - TOP, big, big);
    let mut e = rect([-wm * HALO - 1.0, wm * HALO + 1.0], [TOP - 1.0, 0.0]).grow(1.0);
    e = e.union(rect([0.0, 0.0], [TOP, -8.0]).grow(glow_radius(wm * COL_GLOW[0] + COL_GLOW[1], COL_GLOW[2] * gw) + 0.5).intersect(sky));
    e = e.union(rect([-wm - SIDE_GLOW[0], wm + SIDE_GLOW[0]], [TOP, -8.0]).grow(glow_radius(wm + SIDE_GLOW[1], SIDE_GLOW[2] * gw) + 0.5).intersect(sky));
    // rings riding down it, ripples on the floor, the slam's wave, the snap's ring
    let rx = wm * RING[1] + RING[2];
    e = e.union(rect([-rx, rx], [TOP + RING[0] - RING[3], -1.0 + RING[3]]).grow(1.0));
    e = e.union(rect([0.0, 0.0], [TOP + RING[0], -1.0]).grow(glow_radius(rx + RING[4], RING[5]) + 0.5));
    let pool = ww * POOL[0] + POOL[1];
    e = e.union(rect([-pool - 1.0, pool + 1.0], [-(POOL_ROWS as f64) - 1.0, POOL_ROWS as f64 + 1.0]));
    e = e.union(rect([-pool * POOL[2], pool * POOL[2]], [-1.0, -1.0]).grow(glow_radius(pool * POOL[3], POOL[4]) + 0.5));
    let floor_ring = ww * (FLOOR_RING[0] + FLOOR_RING[1]);
    for r in [floor_ring, SHOCK, SNAP_RING[0] + SNAP_RING[1]] {
        e = e.union(rect([-r, r], [0.5 - FLAT * r, 0.5 + FLAT * r]).grow(1.0));
    }
    // the guide thread and its target, the scanline and the body it builds
    e = e.union(rect([0.0, 0.0], [TOP, 0.0]).grow(glow_radius(GUIDE_GLOW, 0.5 * 0.8) + 0.5));
    e = e.union(rect([-TARGET[0], TARGET[0]], [-FLAT * TARGET[0], FLAT * TARGET[0]]).grow(1.0));
    let sw = wm * SCAN_W;
    e = e.union(rect([-sw - 1.0, sw + 1.0], [a.y - 2.0, 1.0]).grow(1.0));
    e = e.union(rect([-sw, sw], [a.y - 2.0, 1.0]).grow(glow_radius(SCAN_GLOW[0], SCAN_GLOW[1]) + 0.5));
    let body = rect([a.x - 1.0, a.x + a.w + 1.0], [a.y - 1.0, a.y + a.h + 1.0]);
    e = e.union(body.grow(SCAN_ARM + 1.0)).union(rect([0.0, 0.0], [-2.0, -2.0]).grow(SLAM_ARM + 1.0));
    // the lights
    for l in SLAM_LIGHTS.iter().chain(SNAP_LIGHTS.iter()) {
        e = e.union(glow_reach(0.0, l[0], l[1], l[2]));
    }
    // what is thrown up
    let at = |b: &Burst, x: f64| Fly::over([-x, x], [-b.y[1], -b.y[0]], b.vx, [-b.vy[1], -b.vy[0]], b.life[1]);
    let mut ex = Extent::ZERO;
    if o.num("gather") > 0.0 {
        ex = ex.union(rect([-GATHER_D[1], GATHER_D[1]], [-GATHER_D[1] * GATHER_SQ + AIM, AIM]).grow(STREAK_REACH));
        let m = [-FLOOR_MIST.vx[1], FLOOR_MIST.vx[1]];
        let f = Fly::over([-FLOOR_MIST.x[1], FLOOR_MIST.x[1]], [-FLOOR_MIST.y[1], 0.0], m, [-FLOOR_MIST.vy[1], 0.0], FLOOR_MIST.life[1]);
        ex = ex.union(vapour(&f, FLOOR_MIST.size[1]));
    }
    if o.num("slam_sparks") > 0.0 {
        let f = Fly::over([-ww * SLAM_SPARK.2, ww * SLAM_SPARK.2], [-1.0, -1.0], [0.0; 2], [0.0; 2], SLAM_SPARK.3[1]).polar([-PI / 2.0 - SLAM_SPARK.0[1], -PI / 2.0 + SLAM_SPARK.0[1]], SLAM_SPARK.1);
        ex = ex.union(spark(&f, 0.0));
    }
    if o.num("slam_dust") > 0.0 {
        let f = Fly::over([-SLAM_DUST.x[1], SLAM_DUST.x[1]], [-SLAM_DUST.y[1], 0.0], [-SLAM_DUST.vx[1], SLAM_DUST.vx[1]], [-SLAM_DUST.vy[1], -SLAM_DUST.vy[0]], SLAM_DUST.life[1]);
        ex = ex.union(vapour(&f, SLAM_DUST.size[1]));
    }
    ex = ex.union(twinkle(&at(&SLAM_STARS, ww * SLAM_STAR_X), SLAM_STARS.size[1]));
    ex = ex.union(streak(&Fly::over([-wm * BEAM_STREAK_X, wm * BEAM_STREAK_X], [TOP + BEAM_STREAK.y[0], TOP + BEAM_STREAK.y[1]], [0.0; 2], BEAM_STREAK.vy, BEAM_STREAK.life[1])));
    ex = ex.union(twinkle(&at(&GLINT, wm * GLINT_X[1]), GLINT.size[1]));
    ex = ex.union(vapour(&Fly::over([-PUFF.x[1], PUFF.x[1]], [-PUFF.y[1], 0.0], [-PUFF.vx[1], PUFF.vx[1]], [-PUFF.vy[1], -PUFF.vy[0]], PUFF.life[1]), PUFF.size[1]));
    {
        // bits off the body's edges, glints on the set body
        let rows = Fly::over([a.x, a.x + a.w + 1.0], [a.y, 0.0], [-SCAN_BIT.vx[1], SCAN_BIT.vx[1]], SCAN_BIT.vy, SCAN_BIT.life[1]);
        ex = ex.union(mote(&rows, SCAN_BIT.size[0]));
        let set = Fly::over([a.x, a.x + a.w + 1.0], [a.y, a.y + a.h + 1.0], SET_STAR.vx, [-SET_STAR.vy[1], -SET_STAR.vy[0]], SET_STAR.life[1]);
        ex = ex.union(twinkle(&set, SET_STAR.size[1]));
    }
    if o.num("snap_sparks") > 0.0 {
        let f = Fly::over([-SNAP_SPARK.2, SNAP_SPARK.2], [-1.0, -1.0], [0.0; 2], [0.0; 2], SNAP_SPARK.3[1]).polar([-PI / 2.0 - SNAP_SPARK.0, -PI / 2.0 + SNAP_SPARK.0], SNAP_SPARK.1);
        ex = ex.union(spark(&f, 0.0));
    }
    ex = ex.union(twinkle(&at(&SNAP_STAR, 0.0).x(SNAP_STAR.x[0], SNAP_STAR.x[1]), SNAP_STAR.size[1]));
    if o.num("motes") > 0.0 {
        let f = Fly::over(SNAP_MOTE.x, [-SNAP_MOTE.y[1], -SNAP_MOTE.y[0]], SNAP_MOTE.vx, [-SNAP_MOTE.vy[1], -SNAP_MOTE.vy[0]], SNAP_MOTE.life[1]);
        ex = ex.union(twinkle(&f, SNAP_MOTE.size[1])).union(mote(&f, SNAP_MOTE.size[1]));
    }
    e.union(ex)
}

pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if t >= DONE { 1.0 } else { 0.0 }
}

// when the scanline crosses row y (top to bottom, easing in and out), for a body from y0 to the floor
fn scan_y(t: f64, y0: f64) -> f64 {
    lerp(y0 - 2.0, 1.0, ease::in_out_sine(clamp01((t - SCAN0) / (SCAN1 - SCAN0))))
}
fn scan_t(y: f64, y0: f64) -> f64 {
    SCAN0 + ((SCAN1 - SCAN0) * js::acos(1.0 - 2.0 * clamp01((y + 0.5 - (y0 - 2.0)) / (3.0 - y0)))) / PI
}

// the beam's half width over time: overshoots as it lands, hums, narrows to a thread
fn width_at(t: f64, w: f64) -> f64 {
    if t < SLAM {
        return 0.0;
    }
    if t < CLOSE {
        return w * (1.0 + OVER[0] * js::exp(-(t - SLAM) * 14.0) + OVER[1] * js::sin(t * 31.0));
    }
    lerp(w, 0.7, ease::out_cubic(clamp01((t - CLOSE) / (SNAP - CLOSE))))
}

struct BodyPx {
    x: f64,
    y: f64,
    c: u32,
    edge: bool,
    ts: f64,
    j: f64,
}

struct WarpIn {
    c: Vec<u32>,
    w: f64,
    seed: f64,
    ay: f64,
    r: Rng,
    ps: Particles,
    lights: Lights,
    body: Vec<BodyPx>,
    rows: HashMap<i64, [f64; 2]>,
    rings: Vec<f64>,
    t: f64,
    slammed: bool,
    snapped: bool,
    next_ring: f64,
    last_row: f64,
    strands: usize,
    ring_gap: f64,
    gather: f64,
    n_slam: usize,
    n_dust: usize,
    n_snap: usize,
    n_motes: usize,
    glow: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let w = o.num("width");
    let seed = o.num("seed");
    let r = Rng::new(seed);
    let a = o.actor().expect("warp-in needs an actor");
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[3]]),
        haze: Some(c[5]),
        ..Default::default()
    });
    // the body: each filled pixel, its own color, whether it's on the outline, and each row's extent
    let m = &*a.mask;
    let pixels = a.pixels.as_deref().expect("warp-in needs actor pixels");
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && x < m.w as i64 && y < m.h as i64 && m.data[y as usize * m.w + x as usize] != 0;
    let mut body = Vec::new();
    let mut rows: HashMap<i64, [f64; 2]> = HashMap::new();
    for my in 0..m.h {
        for mx in 0..m.w {
            let i = my * m.w + mx;
            if m.data[i] == 0 {
                continue;
            }
            let (mxi, myi) = (mx as i64, my as i64);
            let x = a.x + mx as f64;
            let y = a.y + my as f64;
            let edge = !on(mxi - 1, myi) || !on(mxi + 1, myi) || !on(mxi, myi - 1) || !on(mxi, myi + 1);
            let col = if pixels[i] != 0 { pixels[i] } else { c[2] };
            body.push(BodyPx { x, y, c: col, edge, ts: scan_t(y, a.y), j: rand!(seed, mx, my) });
            let rr = rows.get(&(y as i64)).copied().unwrap_or([x, x]);
            rows.insert(y as i64, [js::min(rr[0], x), js::max(rr[1], x)]);
        }
    }
    Box::new(WarpIn {
        c,
        w,
        seed,
        ay: a.y,
        r,
        ps,
        lights: Lights::new(),
        body,
        rows,
        rings: Vec::new(),
        t: 0.0,
        slammed: false,
        snapped: false,
        next_ring: SLAM + 0.08,
        last_row: a.y - 3.0,
        strands: o.num("strands") as usize,
        ring_gap: o.num("ring_gap"),
        gather: o.num("gather"),
        n_slam: o.num("slam_sparks") as usize,
        n_dust: o.num("slam_dust") as usize,
        n_snap: o.num("snap_sparks") as usize,
        n_motes: o.num("motes") as usize,
        glow: o.num("glow"),
    })
}

impl WarpIn {
    fn column(&self, p: &mut Painter) {
        let (t, c, ww) = (self.t, &self.c, self.w);
        let w = width_at(t, ww);
        if w <= 0.05 || t > SNAP + 0.14 {
            return;
        }
        // it falls from the sky as it lands, and snaps back up into it at the end
        let bottom = if t - SLAM < 0.06 {
            lerp(TOP, 0.0, ease::in_cubic(clamp01((t - SLAM) / 0.06) * 0.5 + 0.5))
        } else if t > SNAP {
            lerp(0.0, TOP, ease::out_expo((t - SNAP) / 0.14))
        } else {
            0.0
        };
        // the core hollows out from the middle into a tube of light, and the tube's walls close into a thread
        let hero = t - SLAM < 0.07;
        let hollow = 0.78 * smooth(OPEN - 0.16, OPEN, t);
        let thin = 1.0 - clamp01((w - 1.5) / (ww - 1.5));
        let mut y = TOP.floor();
        while y < bottom {
            let pulse = if ((((y - TOP) * 0.028 - t * 2.6) % 1.0) + 1.0) % 1.0 < 0.09 { 1.0 } else { 0.0 };
            let mut x = (-w * HALO).floor();
            while x <= (w * HALO).ceil() {
                let q = (x + 0.5).abs() / w;
                if q > 1.35 {
                    x += 1.0;
                    continue;
                }
                if hero {
                    p.dot(
                        x,
                        y,
                        if q < 0.55 {
                            WHITE
                        } else if q < 0.8 {
                            c[6]
                        } else if q < 1.0 {
                            c[5]
                        } else {
                            c[4]
                        },
                        if q < 1.0 { 1.0 } else { (1.35 - q) / 0.35 },
                    );
                    x += 1.0;
                    continue;
                }
                if w < 2.4 {
                    p.dot(x, y, if q < 0.7 { WHITE } else { c[6] }, if q < 1.0 { 1.0 } else { (1.35 - q) / 0.35 });
                    x += 1.0;
                    continue;
                }
                // strands: thin bright threads drifting inside the beam
                let mut strand = 0.0;
                for s in 0..self.strands {
                    let sf = s as f64;
                    if ((x + 0.5) / w - (rand!(self.seed, sf) - 0.5) * 1.3 - 0.06 * js::sin(t * (1.5 + sf) + sf * 2.0)).abs() < 0.05 {
                        strand = 1.0;
                    }
                }
                if q < hollow {
                    p.blend(x + 0.5, y + 0.5, if strand != 0.0 || pulse != 0.0 { c[6] } else { c[5] }, clamp01(0.12 + 0.3 * q * q + 0.3 * strand + 0.25 * pulse + 0.7 * thin));
                } else if q < 0.78 {
                    let lvl = js::max(0.0, (if q < 0.22 { 0.0 } else if q < 0.45 { 1.0 } else { 2.0 }) - pulse - strand);
                    p.px(x, y, if lvl == 0.0 { WHITE } else { c[(7.0 - lvl) as usize] });
                } else if q < 0.96 {
                    p.px(x, y, if q > 0.86 && q < 0.93 { WHITE } else { c[6] });
                } else {
                    p.dot(x, y, if q < 1.1 { c[5] } else { c[4] }, (1.35 - q) / 0.39);
                }
                x += 1.0;
            }
            // light rides the walls, not the middle, so the body being built inside stays readable
            if (js::i32(y) & 7) == 0 {
                let r = js::min(w + SIDE_GLOW[1], y - TOP + 2.0);
                if hollow < 0.4 {
                    p.glow(0.0, y, js::min(w * COL_GLOW[0] + COL_GLOW[1], y - TOP + 2.0), c[4], (if hero { COL_GLOW[2] } else { COL_GLOW[3] }) * self.glow);
                } else {
                    for s in [-1.0, 1.0] {
                        p.glow(s * (w + SIDE_GLOW[0]), y, r, c[4], SIDE_GLOW[2] * self.glow);
                    }
                }
            }
            y += 1.0;
        }
    }

    // a ring riding down the beam: the near half in front, the far half behind
    fn ring(&self, p: &mut Painter, near: bool) {
        let (t, c) = (self.t, &self.c);
        let w = width_at(t, self.w);
        for &t0 in &self.rings {
            let k = (t - t0) / 0.5;
            if !(0.0..1.0).contains(&k) {
                continue;
            }
            let y = lerp(TOP + RING[0], -1.0, ease::in_quad(k));
            let rx = w * RING[1] + RING[2];
            let cc = if k < 0.25 { WHITE } else { c[6] };
            band(p, 0.0, y, rx, RING[3] / rx, 1.5, 1.0, &[c[3], c[5], cc, WHITE], |g| (js::sin(g) >= 0.0) == near, false);
            if near {
                p.glow(0.0, y, rx + RING[4], c[5], RING[5]);
            }
        }
    }

    // the floor where the beam stands: a pool of light, ripples where rings land, the slam's shockwave
    fn floor(&self, p: &mut Painter, near: bool) {
        let (t, c, ww) = (self.t, &self.c, self.w);
        let on = if t < SLAM { smooth(0.0, SLAM, t) * 0.5 } else { 1.0 - smooth(SNAP, SNAP + 0.5, t) };
        if !near && on > 0.01 {
            let rx = ww * POOL[0] + if t < SLAM { 0.0 } else { POOL[1] * js::sin(t * 6.0) };
            let ry = POOL_ROWS as f64;
            for y in -POOL_ROWS..=POOL_ROWS {
                let y = y as f64;
                let mut x = (-rx).floor();
                while x <= rx.ceil() {
                    let d = js::hypot((x + 0.5) / rx, (y + 0.5) / ry);
                    if d <= 1.0 {
                        p.dot(
                            x,
                            y,
                            if d < 0.35 {
                                c[7]
                            } else if d < 0.6 {
                                c[6]
                            } else if d < 0.85 {
                                c[5]
                            } else {
                                c[4]
                            },
                            on * clamp01((1.05 - d) * 2.4),
                        );
                    }
                    x += 1.0;
                }
            }
            for x in [-rx * POOL[2], 0.0, rx * POOL[2]] {
                p.glow(x, -1.0, rx * POOL[3], c[4], POOL[4] * on);
            }
        }
        let keep = |g: f64| (js::sin(g) >= 0.0) == near;
        for &t0 in &self.rings {
            let k = (t - t0 - 0.5) / 0.35;
            if (0.0..1.0).contains(&k) {
                band(p, 0.0, 0.0, ww * (FLOOR_RING[0] + FLOOR_RING[1] * ease::out_cubic(k)), FLAT, 1.5, 1.0 - k, &[c[3], c[4], c[5], c[6]], keep, false);
            }
        }
        for [d, s] in [[0.0, 1.0], [0.08, 0.65]] {
            let k = (t - SLAM - d) / 0.55;
            if (0.0..1.0).contains(&k) {
                band(p, 0.0, 0.5, SHOCK * s * ease::out_cubic(k), FLAT, js::max(1.0, 5.0 * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], keep, k < 0.25);
            }
        }
        let k = (t - SNAP) / 0.45;
        if (0.0..1.0).contains(&k) {
            band(p, 0.0, 0.0, SNAP_RING[0] + SNAP_RING[1] * ease::out_cubic(k), FLAT, 2.0 * (1.0 - k) + 0.5, 1.1 - k, &[c[4], c[5], c[6], WHITE], keep, k < 0.3);
        }
    }

    // the hero, built out of light: the blueprint first, then each row as the scanline crosses it, white-hot
    // and cooling through the beam's color to its own
    fn hero(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if t >= DONE || t < SCAN0 - 0.2 {
            return;
        }
        let blink = (t * 24.0).floor();
        for b in &self.body {
            let a = t - b.ts;
            if a < 0.0 {
                if b.edge && rand!(b.x, b.y, blink) < 0.6 {
                    p.dot(b.x, b.y, c[1], 0.8 * smooth(SCAN0 - 0.25, SCAN0 - 0.05, t));
                }
                continue;
            }
            let k = a / COOL;
            // the newest rows jitter sideways a pixel, as if still arriving
            let dx = if a < 0.06 && b.j < 0.3 { if b.j < 0.15 { -1.0 } else { 1.0 } } else { 0.0 };
            p.px(
                b.x + dx,
                b.y,
                if k < 0.18 {
                    WHITE
                } else if k < 0.45 {
                    mix(b.c, c[6], 0.72)
                } else if k < 0.75 {
                    mix(b.c, c[5], 0.38)
                } else {
                    b.c
                },
            );
            if k < 0.5 {
                p.light(b.x + dx, b.y, c[5], 0.22 * (1.0 - k / 0.5));
            }
        }
    }

    // the scanline: a white rule across the beam, hottest where it crosses the body, sparking at its edges
    fn scanline(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if !(SCAN0..=SCAN1).contains(&t) {
            return;
        }
        let y = scan_y(t, self.ay).floor();
        let w = width_at(t, self.w) * SCAN_W;
        let r = self.rows.get(&(y as i64)).copied();
        let mut x = (-w).floor();
        while x <= w.ceil() {
            let inside = r.is_some_and(|r| x >= r[0] && x <= r[1]);
            p.dot(x, y, if inside { WHITE } else { c[6] }, if inside { 1.0 } else { 1.0 - (x + 0.5).abs() / (w + 1.0) });
            x += 1.0;
        }
        p.glow_line(-w, y, w, y, SCAN_GLOW[0], c[5], SCAN_GLOW[1]);
        if let Some(r) = r {
            for x in r {
                sparkle(p, x + 0.5, y, SCAN_ARM, c[6], c[5], 0.3);
            }
        }
    }
}

impl Sim for WarpIn {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (t, ww) = (self.t, self.w);
        let (r, c) = (&self.r, &self.c);
        let ps = &mut self.ps;
        // gathering: energy streaks in toward the spot, vapour slides along the floor
        if t < SLAM - 0.04 {
            if r.chance(self.gather) {
                let a = r.range(-PI * GATHER_ANG[0], -PI * GATHER_ANG[1]);
                let d = r.range(GATHER_D[0], GATHER_D[1]);
                let tt = r.range(GATHER_T[0], GATHER_T[1]);
                let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
                let x = js::cos(a) * d;
                let y = js::sin(a) * d * GATHER_SQ + AIM;
                let h = js::hypot(x, y - AIM);
                let l = if h == 0.0 || h.is_nan() { 1.0 } else { h };
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                ps.spawn(P::STREAK, x, y, (-x / l) * v, (-(y - AIM) / l) * v, tt, col, 1.0, 0.0, 0);
            }
            if r.chance(0.12) {
                let s = r.sign();
                let x = s * r.range(FLOOR_MIST.x[0], FLOOR_MIST.x[1]);
                let y = -r.range(FLOOR_MIST.y[0], FLOOR_MIST.y[1]);
                let vx = -s * r.range(FLOOR_MIST.vx[0], FLOOR_MIST.vx[1]);
                let vy = -r.range(FLOOR_MIST.vy[0], FLOOR_MIST.vy[1]);
                let life = r.range(FLOOR_MIST.life[0], FLOOR_MIST.life[1]);
                let sz = r.range(FLOOR_MIST.size[0], FLOOR_MIST.size[1]);
                ps.spawn(P::VAPOUR, x, y, vx, vy, life, c[5], sz, 0.0, 0);
            }
        }
        if t >= SLAM && !self.slammed {
            self.slammed = true;
            self.lights.add(0.0, SLAM_LIGHTS[0][0], SLAM_LIGHTS[0][1], c[4], SLAM_LIGHTS[0][2], 0.55);
            self.lights.add(0.0, SLAM_LIGHTS[1][0], SLAM_LIGHTS[1][1], WHITE, SLAM_LIGHTS[1][2], 0.14);
            for _ in 0..self.n_slam {
                let a = -PI / 2.0 + r.sign() * r.range(SLAM_SPARK.0[0], SLAM_SPARK.0[1]);
                let sp = r.range(SLAM_SPARK.1[0], SLAM_SPARK.1[1]);
                let x = r.range(-ww, ww) * SLAM_SPARK.2;
                let life = r.range(SLAM_SPARK.3[0], SLAM_SPARK.3[1]);
                ps.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.n_dust {
                let s = r.sign();
                let x = s * r.range(SLAM_DUST.x[0], SLAM_DUST.x[1]);
                let y = -r.range(SLAM_DUST.y[0], SLAM_DUST.y[1]);
                let vx = s * r.range(SLAM_DUST.vx[0], SLAM_DUST.vx[1]);
                let vy = -r.range(SLAM_DUST.vy[0], SLAM_DUST.vy[1]);
                let life = r.range(SLAM_DUST.life[0], SLAM_DUST.life[1]);
                let col = if r.chance(0.6) { c[6] } else { c[5] };
                let sz = r.range(SLAM_DUST.size[0], SLAM_DUST.size[1]);
                ps.spawn(P::VAPOUR, x, y, vx, vy, life, col, sz, 0.0, 0);
            }
            for _ in 0..10 {
                let x = r.range(-ww, ww) * SLAM_STAR_X;
                let y = -r.range(SLAM_STARS.y[0], SLAM_STARS.y[1]);
                let vx = r.range(SLAM_STARS.vx[0], SLAM_STARS.vx[1]);
                let vy = -r.range(SLAM_STARS.vy[0], SLAM_STARS.vy[1]);
                let life = r.range(SLAM_STARS.life[0], SLAM_STARS.life[1]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let sz = r.range(SLAM_STARS.size[0], SLAM_STARS.size[1]);
                ps.spawn(P::STAR, x, y, vx, vy, life, col, sz, 0.0, 0);
            }
        }
        if self.slammed && t < CLOSE {
            // rings ride down, light falls down the beam, glints wink at its walls
            if t >= self.next_ring {
                self.rings.push(self.next_ring);
                self.next_ring += self.ring_gap;
            }
            let w = width_at(t, ww);
            if r.chance(0.5) {
                let x = r.range(-BEAM_STREAK_X, BEAM_STREAK_X) * w;
                let y = TOP + r.range(BEAM_STREAK.y[0], BEAM_STREAK.y[1]);
                let vy = r.range(BEAM_STREAK.vy[0], BEAM_STREAK.vy[1]);
                let life = r.range(BEAM_STREAK.life[0], BEAM_STREAK.life[1]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                ps.spawn(P::STREAK, x, y, 0.0, vy, life, col, 1.0, 0.0, 0);
            }
            if r.chance(0.18) {
                let x = r.sign() * w * r.range(GLINT_X[0], GLINT_X[1]);
                let y = -r.range(GLINT.y[0], GLINT.y[1]);
                let vy = -r.range(GLINT.vy[0], GLINT.vy[1]);
                let life = r.range(GLINT.life[0], GLINT.life[1]);
                let sz = r.range(GLINT.size[0], GLINT.size[1]);
                ps.spawn(P::STAR, x, y, 0.0, vy, life, c[6], sz, 0.0, 0);
            }
            if r.chance(0.1) {
                let s = r.sign();
                let x = s * r.range(PUFF.x[0], PUFF.x[1]);
                let y = -r.range(PUFF.y[0], PUFF.y[1]);
                let vx = s * r.range(PUFF.vx[0], PUFF.vx[1]);
                let vy = -r.range(PUFF.vy[0], PUFF.vy[1]);
                let life = r.range(PUFF.life[0], PUFF.life[1]);
                let sz = r.range(PUFF.size[0], PUFF.size[1]);
                ps.spawn(P::VAPOUR, x, y, vx, vy, life, c[5], sz, 0.0, 0);
            }
        }
        // the scanline spits light off the edges of the body as it crosses
        if t > SCAN0 && t < SCAN1 {
            let y = scan_y(t, self.ay).floor();
            if y != self.last_row {
                self.last_row = y;
                if let Some(rw) = self.rows.get(&(y as i64)).copied() {
                    if r.chance(0.7) {
                        for (x, s) in [(rw[0], -1.0), (rw[1] + 1.0, 1.0)] {
                            if r.chance(0.6) {
                                let vx = s * r.range(SCAN_BIT.vx[0], SCAN_BIT.vx[1]);
                                let vy = r.range(SCAN_BIT.vy[0], SCAN_BIT.vy[1]);
                                let life = r.range(SCAN_BIT.life[0], SCAN_BIT.life[1]);
                                let col = if r.chance(0.5) { WHITE } else { c[6] };
                                ps.spawn(P::MOTE, x, y, vx, vy, life, col, SCAN_BIT.size[0], 0.0, 0);
                            }
                        }
                    }
                }
            }
        }
        if t >= DONE && t - dt < DONE {
            // set: a glint or two on the new body
            for _ in 0..6 {
                let b = &self.body[(r.next() * self.body.len() as f64).floor() as usize];
                let vx = r.range(SET_STAR.vx[0], SET_STAR.vx[1]);
                let vy = -r.range(SET_STAR.vy[0], SET_STAR.vy[1]);
                let life = r.range(SET_STAR.life[0], SET_STAR.life[1]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let sz = r.range(SET_STAR.size[0], SET_STAR.size[1]);
                ps.spawn(P::STAR, b.x + 0.5, b.y + 0.5, vx, vy, life, col, sz, 0.0, 0);
            }
        }
        if t >= SNAP && !self.snapped {
            self.snapped = true;
            self.lights.add(0.0, SNAP_LIGHTS[0][0], SNAP_LIGHTS[0][1], c[4], SNAP_LIGHTS[0][2], 0.25);
            self.lights.add(0.0, SNAP_LIGHTS[1][0], SNAP_LIGHTS[1][1], WHITE, SNAP_LIGHTS[1][2], 0.08);
            for _ in 0..self.n_snap {
                let a = -PI / 2.0 + r.range(-SNAP_SPARK.0, SNAP_SPARK.0);
                let sp = r.range(SNAP_SPARK.1[0], SNAP_SPARK.1[1]);
                let x = r.range(-SNAP_SPARK.2, SNAP_SPARK.2);
                let life = r.range(SNAP_SPARK.3[0], SNAP_SPARK.3[1]);
                ps.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..12 {
                let x = r.range(SNAP_STAR.x[0], SNAP_STAR.x[1]);
                let y = -r.range(SNAP_STAR.y[0], SNAP_STAR.y[1]);
                let vx = r.range(SNAP_STAR.vx[0], SNAP_STAR.vx[1]);
                let vy = -r.range(SNAP_STAR.vy[0], SNAP_STAR.vy[1]);
                let life = r.range(SNAP_STAR.life[0], SNAP_STAR.life[1]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let sz = r.range(SNAP_STAR.size[0], SNAP_STAR.size[1]);
                ps.spawn(P::STAR, x, y, vx, vy, life, col, sz, 0.0, 0);
            }
            // where the beam stood, motes keep rising for a while
            for _ in 0..self.n_motes {
                let k = if r.chance(0.6) { P::STAR } else { P::MOTE };
                let x = r.range(SNAP_MOTE.x[0], SNAP_MOTE.x[1]);
                let y = -r.range(SNAP_MOTE.y[0], SNAP_MOTE.y[1]);
                let vx = r.range(SNAP_MOTE.vx[0], SNAP_MOTE.vx[1]);
                let vy = -r.range(SNAP_MOTE.vy[0], SNAP_MOTE.vy[1]);
                let life = r.range(SNAP_MOTE.life[0], SNAP_MOTE.life[1]);
                let col = if r.chance(0.4) {
                    WHITE
                } else if r.chance(0.5) {
                    c[6]
                } else {
                    c[5]
                };
                let sz = r.range(SNAP_MOTE.size[0], SNAP_MOTE.size[1]);
                let dl = r.range(0.0, 0.25);
                ps.spawn(k, x, y, vx, vy, life, col, sz, dl, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        self.floor(p, false);
        self.ring(p, false);
        p.on(Layer::Base);
        self.column(p);
        // the guide thread: a dotted line pricking down to the spot, brightening
        if t < SLAM {
            let a = smooth(0.0, SLAM * 0.8, t) * 0.8;
            let head = lerp(TOP, 0.0, ease::out_cubic(clamp01(t / (SLAM * 0.6))));
            let mut y = TOP;
            while y < head {
                p.dot(0.0, y, if (js::i32(y) & 1) == 0 { c[6] } else { c[5] }, a * (0.35 + 0.65 * ((y - TOP) / -TOP)));
                y += 1.0;
            }
            p.glow(0.0, head, GUIDE_GLOW, c[5], 0.5 * a);
            p.on(Layer::Back);
            // a target on the floor, closing in
            let rx = lerp(TARGET[0], TARGET[1], ease::out_cubic(t / SLAM));
            let k = smooth(0.0, 0.15, t);
            for i in 0..48 {
                let g = (i as f64 / 48.0) * TAU + t * 3.0;
                if (i / 4) % 2 != 0 {
                    continue;
                }
                p.dot(js::cos(g) * rx, js::sin(g) * rx * 0.16, if i % 4 == 0 { WHITE } else { c[5] }, k);
            }
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (t, c) = (self.t, &self.c);
        self.hero(p);
        self.scanline(p);
        self.ring(p, true);
        self.floor(p, true);
        // the set body's outline flares as it lands, then fades
        if (DONE..DONE + 0.3).contains(&t) {
            let a = o.actor().expect("warp-in needs an actor");
            p.outline(&a.mask, a.x, a.y, c[6], 1.0 - (t - DONE) / 0.3);
        }
        if t > SLAM && t < SLAM + 0.16 {
            sparkle(p, 0.0, -2.0, SLAM_ARM * (1.0 - (t - SLAM) / 0.16), c[6], c[5], 0.6);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
