use super::lib_::{floor_pool, puff_reach, vapour, Drops, PuffLight, Puffs, PuffsOpts, Ripple, DROP_DRAG, PK};
use pixelfx::core::bounds::{self, box_reach, glow_reach, halo_reach, rect, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shadow tendrils",
        desc: "A dark pool opens on the floor; tentacles with lit rims and hooked tips lash up out of it with a splash, writhe, and sink back as it closes.",
        tags: &["shadow", "tentacle", "tendril", "ground", "dark", "magic", "one-shot"],
        canvas: reach!(extent),
        duration: 3.2,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "pool": 40, "length": 1, "width": 1, "hook": 1, "writhe": 1, "splash": 12, "sparks": 4, "mist": 1, "motes": 1, "pool_glow": 1, "tentacles_glow": 1, "splash_glow": 1, "seed": 3 }"##,
        controls: &[
            Control { key: "pool", label: "Pool width", group: "Pool", help: "Radius of the dark pool the tentacles rise from.", kind: ControlKind::Num { min: 20.0, max: 70.0, step: 1.0 } },
            Control { key: "mist", label: "Dark breath", group: "Pool", help: "How much dark mist and haze rises off the pool.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "motes", label: "Rising motes", group: "Pool", help: "How many bright motes rise off the pool.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control::glow("pool_glow", "Pool"),
            Control { key: "length", label: "Tentacle length", group: "Tentacles", help: "How tall the tentacles lash up.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "width", label: "Tentacle width", group: "Tentacles", help: "How thick the tentacles are.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "hook", label: "Hook curl", group: "Tentacles", help: "How sharply the tips hook over.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "writhe", label: "Writhing", group: "Tentacles", help: "How much the tentacles writhe.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control::glow("tentacles_glow", "Tentacles"),
            Control { key: "splash", label: "Splash drops", group: "Splash", help: "Drops thrown up as each tentacle bursts out.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Splash sparks", group: "Splash", help: "Sparks thrown up as each tentacle bursts out.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("splash_glow", "Splash"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const OPEN: f64 = 0.34;
const SHUT: f64 = 2.5;
const SINK: f64 = 0.5;
const LX: f64 = -0.6;
const LY: f64 = -0.8;

// the tentacles' places (x, the surface's y), how far each strays from its place, the ranges a tentacle's length and
// width are drawn from (the back row first), and how it lashes up: the overshoot's steepness, and the lift going
const ROWS: [[f64; 2]; 7] = [[-22.0, -2.5], [-8.0, -3.0], [7.0, -3.0], [21.0, -2.5], [-28.0, 2.5], [-1.0, 3.0], [27.0, 2.5]];
const STRAY: f64 = 3.0;
const LEN: [(f64, f64); 2] = [(46.0, 62.0), (32.0, 46.0)];
const WIDTH: [(f64, f64); 2] = [(3.2, 4.0), (3.8, 4.6)];
const RISE_S: f64 = 1.8;
const LIFT: f64 = 0.07;
// the glows the pool throws on the floor, which have no drawn source (y, share of the pool's radius, added radius,
// strength)
const POOL_GLOWS: [(f64, f64, f64, f64); 3] = [(-16.0, 0.0, 86.0, 0.22), (-8.0, 1.7, 12.0, 0.32), (0.0, 1.15, 0.0, 0.18)];
// the splash: spread, sideways speed, upward speed, the drops' share of gravity; the sparks (sideways speed, upward speed, life, how far above the surface they start)
const SPLASH_X: f64 = 2.0;
const SPLASH_VX: f64 = 70.0;
const SPLASH_VY: (f64, f64) = (90.0, 230.0);
const DROP_G: f64 = 0.8;
// the lit pixels that can sit within one block of the halo's cells: the tentacles' rims and pulses, a drop's, a spark's,
// a rising mote's
const TENT_PX: f64 = 300.0;
const DROP_PX: f64 = 4.0;
const SPARK_PX: f64 = 10.0;
const MOTE_PX: f64 = 20.0;
const EMBER_PX: f64 = 4.0;
const SPARK_VX: f64 = 80.0;
const SPARK_VY: (f64, f64) = (120.0, 260.0);
const SPARK_LIFE: (f64, f64) = (0.2, 0.45);
const SPARK_UP: f64 = 2.0;
// the breath off the pool: its spread (of the pool's radius), then the mist puffs', the motes', the embers' and the
// vapour's sideways speed, rise, life and size
const MIST_X: f64 = 0.8;
const MIST_VX: f64 = 8.0;
const MIST_Y: (f64, f64) = (1.0, 4.0);
const MIST_VY: (f64, f64) = (14.0, 30.0);
const MIST_LIFE: (f64, f64) = (0.6, 0.85);
const MIST_SIZE: (f64, f64) = (3.0, 6.0);
const MOTE_Y: f64 = 2.0;
const MOTE_VY: (f64, f64) = (30.0, 80.0);
const MOTE_LIFE: (f64, f64) = (0.5, 1.0);
const MOTE_SIZE: (f64, f64) = (0.6, 1.1);
const EMBER_Y: f64 = 3.0;
const EMBER_VX: f64 = 10.0;
const EMBER_VY: (f64, f64) = (20.0, 45.0);
const EMBER_LIFE: (f64, f64) = (0.6, 1.0);
const VAPOUR_X: f64 = 0.7;
const VAPOUR_VX: f64 = 6.0;
const VAPOUR_Y: (f64, f64) = (2.0, 8.0);
const VAPOUR_VY: (f64, f64) = (10.0, 22.0);
const VAPOUR_LIFE: (f64, f64) = (0.6, 0.9);
const VAPOUR_SIZE: (f64, f64) = (3.0, 6.0);

// the pool and its glows, the tentacles (every point of one is within its length, grown by how far it lashes past it, of
// where it rises), the splash and what it throws, the breath rising off the pool, and the light they throw
fn extent(o: &Opts) -> Extent {
    let (pool, g, len_k, width_k) = (o.num("pool"), o.num("pool_glow"), o.num("length"), o.num("width"));
    let (tg, sg) = (o.num("tentacles_glow"), o.num("splash_glow"));
    let ry = pool * 0.17 + 0.6;
    let floor = box_reach(-pool - 3.0, -ry - 2.0, pool + 3.0, ry + 2.0);
    let glows = POOL_GLOWS.iter().map(|&(y, per, base, k)| glow_reach(0.0, y, per * pool + base, k * g)).fold(Extent::ZERO, Extent::union);
    // a tentacle lashes up to `rise` of its length: a point of it is at most that far from where it rises
    let rise = (0..=100).map(|i| ease::out_back_s(i as f64 / 100.0, RISE_S)).fold(1.0 + LIFT, f64::max);
    let wc = WIDTH[0].1.max(WIDTH[1].1) * width_k + 0.45 + 1.5 + 1.0;
    let (mut tents, mut hull, mut collars) = (Extent::ZERO, [[0.0f64; 2]; 2], Extent::ZERO);
    for &[x, y] in &ROWS {
        let b = (y > 0.0) as usize;
        let r = LEN[b].1 * len_k * rise.max(1.0);
        let top = rect([x - STRAY - r, x + STRAY + r], [y - r, y]);
        hull = [[hull[0][0].min(x - STRAY - r), hull[0][1].max(x + STRAY + r)], [hull[1][0].min(y - r), hull[1][1].max(y)]];
        tents = tents.union(top.grow(1.5));
        collars = collars.union(rect([x - STRAY - wc, x + STRAY + wc], [y, y]).grow(1.5));
    }
    let glints = bounds::twinkle(&Fly::over(hull[0], hull[1], [0.0; 2], [-4.0; 2], 0.5), 2.2);
    // the splash: drops thrown from each tentacle's place, flying until they land, and the light over it
    let xs = [ROWS.iter().map(|a| a[0]).fold(f64::INFINITY, f64::min) - STRAY - SPLASH_X, ROWS.iter().map(|a| a[0]).fold(f64::NEG_INFINITY, f64::max) + STRAY + SPLASH_X];
    let ys = [ROWS.iter().map(|a| a[1]).fold(f64::INFINITY, f64::min) - 1.0, ROWS.iter().map(|a| a[1]).fold(f64::NEG_INFINITY, f64::max) - 1.0];
    let (up, gd) = (SPLASH_VY.1, GRAVITY * DROP_G);
    let fall = (up + (up * up + 2.0 * gd * ys[1].max(0.0)).sqrt()) / gd;
    let drops = Extent::new(
        -(xs[0] + fly_span(-SPLASH_VX, 0.0, DROP_DRAG, fall)[0]),
        -(ys[0] + sim_span(-up, gd, 0.0, fall)[0]),
        xs[1] + fly_span(SPLASH_VX, 0.0, DROP_DRAG, fall)[1],
        ys[1].max(0.0),
    )
    .grow(2.0);
    let sparks = bounds::spark(&Fly::over(xs, [-SPARK_UP + ys[0] + 1.0, -SPARK_UP + ys[1] + 1.0], [-SPARK_VX, SPARK_VX], [-SPARK_VY.1, -SPARK_VY.0], SPARK_LIFE.1), 0.0);
    // breath off the pool: soot, motes, embers and vapour from anywhere across the pool
    let at = |k: f64, y: [f64; 2], vx: f64, vy: (f64, f64), life: f64| Fly::over([-k * pool, k * pool], [-y[1], -y[0]], [-vx, vx], [-vy.1, -vy.0], life);
    let mist = at(MIST_X, [MIST_Y.0, MIST_Y.1], MIST_VX, MIST_VY, MIST_LIFE.1);
    let motes = at(MIST_X, [MOTE_Y; 2], MIST_VX, MOTE_VY, MOTE_LIFE.1);
    let embers = at(MIST_X, [EMBER_Y; 2], EMBER_VX, EMBER_VY, EMBER_LIFE.1);
    let haze = at(VAPOUR_X, [VAPOUR_Y.0, VAPOUR_Y.1], VAPOUR_VX, VAPOUR_VY, VAPOUR_LIFE.1);
    let breath = puff_reach(PK::SOOT, &mist, MIST_SIZE.1).union(bounds::mote(&motes, MOTE_SIZE.1)).union(bounds::ember(&embers, 1.0)).union(vapour(&haze, VAPOUR_SIZE.1, g));
    let lit_by = halo_reach(tents.union(collars).union(glints), TENT_PX, tg)
        .union(halo_reach(drops, DROP_PX * o.num("splash"), sg))
        .union(halo_reach(sparks, SPARK_PX * o.num("sparks"), sg))
        .union(halo_reach(bounds::mote(&motes, MOTE_SIZE.1).union(bounds::ember(&embers, 1.0)), MOTE_PX * o.num("motes") + EMBER_PX, g));
    floor.union(glows).union(tents).union(collars).union(glints).union(drops).union(sparks).union(breath).union(lit_by)
}

struct Whip {
    t: f64,
    a: f64,
}
struct Tent {
    x: f64,
    y: f64,
    back: bool,
    l: f64,
    w: f64,
    lean: f64,
    curl: f64,
    lam: f64,
    om: f64,
    ph: f64,
    a: f64,
    h: f64,
    t0: f64,
    t1: f64,
    whip: Option<Whip>,
    up: bool,
    down: bool,
}

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
    th: f64,
    w: f64,
    u: f64,
    s: f64,
}

// a tentacle's spine at t
fn spine(tn: &Tent, t: f64) -> Option<Vec<Pt>> {
    let e = clamp01((t - tn.t0) / 0.2);
    let s1 = clamp01((t - tn.t1) / SINK);
    if e <= 0.0 || s1 >= 1.0 {
        return None;
    }
    // it lashes up past its length and settles; going, it lifts a little, then slides back under
    let lift = LIFT * js::sin(PI * clamp01(s1 / 0.3));
    let down = ease::in_out_cubic(clamp01((s1 - 0.12) / 0.88));
    let rise = ease::out_back_s(e, RISE_S) * (1.0 + lift) * (1.0 - down);
    let hidden = (1.0 - rise) * tn.l;
    let writhe = tn.a * (0.25 + 0.75 * smooth(tn.t0 + 0.08, tn.t0 + 0.5, t));
    let hook = (0.04 + tn.h * ease::out_back_s(clamp01((t - tn.t0 - 0.1) / 0.32), 2.5)) * (1.0 + 0.5 * s1) * (1.0 + 0.18 * js::sin(t * 2.3 + tn.ph));
    let mut lean = tn.lean + 0.12 * js::sin(t * 1.6 + tn.ph);
    if let Some(w) = &tn.whip {
        lean += w.a * js::exp(-js::pow((t - w.t) / 0.14, 2.0));
    }
    let mut th = -PI / 2.0 + lean;
    let mut x = tn.x - js::cos(th) * hidden;
    let mut y = tn.y - js::sin(th) * hidden;
    let mut pts = Vec::new();
    let n = (tn.l / 0.5).ceil() as usize;
    for i in 0..=n {
        let s = i as f64 * 0.5;
        let u = s / tn.l;
        pts.push(Pt { x, y, th, w: tn.w * js::pow(1.0 - u, 0.75) + 0.45, u, s });
        th += 0.5 * (writhe * js::sin((s / tn.lam) * TAU - tn.om * t + tn.ph) + tn.curl * hook * smooth(0.58, 1.0, u));
        x += js::cos(th) * 0.5;
        y += js::sin(th) * 0.5;
    }
    Some(pts)
}

// a tentacle in cross-sections: the lit rim, tip and pulses throw light (call it inside a `glowing`), the body none
fn tentacle(p: &mut Painter, tn: &Tent, pts: &[Pt], c: &[u32], t: f64) {
    let surf = tn.y;
    for q in pts {
        if q.y > surf {
            continue;
        }
        let nx = -js::sin(q.th);
        let ny = js::cos(q.th);
        let ks = if nx * LX + ny * LY >= 0.0 { 1.0 } else { -1.0 };
        let mut v = -q.w;
        while v <= q.w {
            let x = q.x + nx * v;
            let y = q.y + ny * v;
            let u = (v / q.w) * ks;
            if y <= surf {
                // the body is black ink: it throws no light
                p.glowing(0.0, |p| p.px(x, y, if u > 0.55 { c[2] } else if u > -0.45 { c[1] } else { c[0] }));
            }
            v += 0.5;
        }
    }
    // a pulse of light runs up it as it lashes, then slower ones while it writhes
    let pulse = (t - tn.t0) * 150.0;
    let slow = (((t - tn.t0) * 55.0) % (tn.l * 1.8)) - 4.0;
    for q in pts {
        if q.y > surf {
            continue;
        }
        let nx = -js::sin(q.th);
        let ny = js::cos(q.th);
        let f = nx * LX + ny * LY;
        let ks = if f >= 0.0 { 1.0 } else { -1.0 };
        let lit = ks * q.w;
        let x0 = q.x + nx * lit;
        let y0 = q.y + ny * lit;
        let x1 = q.x - nx * lit;
        let y1 = q.y - ny * lit;
        if y1 <= surf {
            p.px(x1, y1, c[3]);
        }
        if y0 <= surf {
            p.px(
                x0,
                y0,
                if f.abs() > 0.8 && q.u > 0.15 {
                    c[7]
                } else if q.u > 0.85 || f.abs() > 0.3 {
                    c[6]
                } else {
                    c[5]
                },
            );
        }
        if q.u > 0.62 && q.u < 0.93 && q.s % 3.0 < 0.5 {
            p.px(q.x + nx * tn.curl * q.w * 0.45, q.y + ny * tn.curl * q.w * 0.45, c[4]);
        }
        let dp = js::min((q.s - pulse).abs(), (q.s - slow).abs() * 1.6);
        if dp < 2.5 {
            p.px(q.x, q.y, if dp < 1.0 { c[7] } else { c[5] });
        }
    }
    // the tip catches the light
    let tip = pts[pts.len() - 1];
    if tip.y <= surf {
        p.px(tip.x, tip.y, WHITE);
    }
    // where it breaks the surface: a lit collar of ink
    // (the last point's width is NaN while it is the only one above the surface)
    if let Some(base) = pts.iter().find(|q| q.y <= surf && !q.w.is_nan()) {
        let w = base.w + 1.5;
        p.line(base.x - w, surf, base.x + w, surf, c[5], 1.0);
        p.px(base.x - w - 1.0, surf + 0.5, c[3]);
        p.px(base.x + w + 1.0, surf + 0.5, c[3]);
    }
}

fn rx(tt: f64, pool: f64) -> f64 {
    pool * ease::out_cubic(clamp01(tt / OPEN)) * (1.0 - ease::in_cubic(clamp01((tt - SHUT) / 0.45)))
}

struct Splat {
    x: f64,
    t0: f64,
    s: f64,
}

struct ShadowTendrils {
    c: Vec<u32>,
    dim: Vec<u32>,
    r: Rng,
    ps: Particles,
    puffs: Puffs,
    drops: Drops,
    ripples: Vec<Ripple>,
    splats: Vec<Splat>,
    tents: Vec<Tent>,
    t: f64,
    acc: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let dim = vec![c[0], c[0], c[1], c[1], c[3], c[4], c[5], c[6]];
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[4]), ..Default::default() });
    let puffs = Puffs::new(PuffsOpts {
        rng: r.clone(),
        flame: vec![c[7], c[6], c[5], c[4], c[3], c[2], c[1], c[1], c[0]],
        soot: vec![mix(c[3], c[2], 0.55), mix(c[2], c[1], 0.5)],
        cap: mix(c[4], c[2], 0.5),
        rim: vec![c[6], c[5], c[4]],
        floor: Some(Box::new(|_| 0.0)),
    });
    let drops = Drops::new(None, DROP_G);
    // seven tentacles in two rows: the back row taller and dimmer, hooks mostly curling inward
    let rows = ROWS;
    let order = [3.0, 0.0, 5.0, 2.0, 4.0, 1.0, 6.0];
    let last = [1.0, 5.0, 0.0, 6.0, 3.0, 2.0, 4.0];
    let (len_k, width_k, hook_k, writhe_k) = (o.num("length"), o.num("width"), o.num("hook"), o.num("writhe"));
    let tents = rows
        .iter()
        .enumerate()
        .map(|(i, &[x, y])| {
            let back = y < 0.0;
            let sg = js::sign(x);
            let sx = if sg != 0.0 && !sg.is_nan() { sg } else { 1.0 };
            Tent {
                x: x + r.range(-STRAY, STRAY),
                y,
                back,
                l: (if back { r.range(LEN[0].0, LEN[0].1) } else { r.range(LEN[1].0, LEN[1].1) }) * len_k,
                w: (if back { r.range(WIDTH[0].0, WIDTH[0].1) } else { r.range(WIDTH[1].0, WIDTH[1].1) }) * width_k,
                lean: sx * (0.06 + x.abs() / 120.0) + r.range(-0.06, 0.06),
                curl: if r.chance(0.75) { -sx } else { sx },
                lam: r.range(36.0, 50.0),
                om: r.range(4.5, 7.0) * r.sign(),
                ph: r.range(0.0, TAU),
                a: r.range(0.06, 0.085) * writhe_k,
                h: r.range(0.15, 0.32) * hook_k,
                t0: 0.3 + order[i] * 0.045 + r.range(0.0, 0.03),
                t1: 1.5 + last[i] * 0.1 + r.range(0.0, 0.05),
                whip: if r.chance(0.45) { Some(Whip { t: r.range(0.9, 1.5), a: r.range(0.28, 0.45) * r.sign() }) } else { None },
                up: false,
                down: false,
            }
        })
        .collect();
    Box::new(ShadowTendrils { c, dim, r, ps, puffs, drops, ripples: Vec::new(), splats: Vec::new(), tents, t: 0.0, acc: 0.0 })
}

impl ShadowTendrils {
    fn splash(&mut self, x: f64, y: f64, n: usize, power: f64) {
        let r = &self.r;
        for _ in 0..n {
            let dx = x + r.range(-SPLASH_X, SPLASH_X);
            let vx = r.range(-SPLASH_VX, SPLASH_VX) * power;
            let vy = -r.range(SPLASH_VY.0, SPLASH_VY.1) * power;
            let s = if r.chance(0.4) { 2.0 } else { 1.0 };
            self.drops.add(dx, y - 1.0, vx, vy, s);
        }
        self.ripples.push(Ripple { x, t0: self.t, life: 0.7, w: 1.0 });
    }
}

impl Sim for ShadowTendrils {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let r = self.r.clone();
        let c = self.c.clone();
        let (pool, mist, motes, n_up, n_sp) = (o.num("pool"), o.num("mist"), o.num("motes"), o.num("splash") as usize, o.num("sparks") as usize);
        for i in 0..self.tents.len() {
            let (tx, ty) = (self.tents[i].x, self.tents[i].y);
            if !self.tents[i].up && t >= self.tents[i].t0 {
                self.tents[i].up = true;
                self.splash(tx, ty, n_up, 1.0);
                for _ in 0..n_sp {
                    let vx = r.range(-SPARK_VX, SPARK_VX);
                    let vy = -r.range(SPARK_VY.0, SPARK_VY.1);
                    let life = r.range(SPARK_LIFE.0, SPARK_LIFE.1);
                    self.ps.spawn(P::SPARK, tx, ty - SPARK_UP, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
            }
            if !self.tents[i].down && t >= self.tents[i].t1 + SINK * 0.8 {
                self.tents[i].down = true;
                self.splash(tx, ty, n_up / 2, 0.6);
            }
            // glints run over the rims while they stand
            if t > self.tents[i].t0 + 0.2 && t < self.tents[i].t1 && r.chance(dt * 1.6) {
                let pts = spine(&self.tents[i], t);
                let q = pts.as_ref().map(|pts| pts[(r.range(0.3, 0.95) * pts.len() as f64).floor() as usize]);
                if let Some(q) = q {
                    if q.y < ty {
                        let life = r.range(0.25, 0.5);
                        let size = r.range(1.0, 2.2);
                        self.ps.spawn(P::STAR, q.x - js::sin(q.th) * q.w, q.y + js::cos(q.th) * q.w, 0.0, -4.0, life, c[6], size, 0.0, 0);
                    }
                }
            }
        }
        // the pool breathes out wisps and motes while it's open
        let rr = rx(t, pool);
        if rr > 8.0 && t < SHUT - 0.4 {
            self.acc += dt * 9.0 * mist;
            while self.acc > 1.0 {
                let x = r.range(-MIST_X, MIST_X) * rr;
                let y = -r.range(MIST_Y.0, MIST_Y.1);
                let vx = r.range(-MIST_VX, MIST_VX);
                let vy = -r.range(MIST_VY.0, MIST_VY.1);
                let life = r.range(MIST_LIFE.0, MIST_LIFE.1);
                let size = r.range(MIST_SIZE.0, MIST_SIZE.1);
                self.puffs.spawn(PK::SOOT, x, y, vx, vy, life, size, 0.0, false);
                self.acc -= 1.0;
            }
            if r.chance(dt * 16.0 * motes) {
                let x = r.range(-MIST_X, MIST_X) * rr;
                let vx = r.range(-MIST_VX, MIST_VX);
                let vy = -r.range(MOTE_VY.0, MOTE_VY.1);
                let life = r.range(MOTE_LIFE.0, MOTE_LIFE.1);
                let col = r.pick(&[c[7], c[6], c[6], c[5]]);
                let size = r.range(MOTE_SIZE.0, MOTE_SIZE.1);
                self.ps.spawn(P::MOTE, x, -MOTE_Y, vx, vy, life, col, size, 0.0, 0);
            }
            if r.chance(dt * 5.0) {
                let x = r.range(-MIST_X, MIST_X) * rr;
                let vx = r.range(-EMBER_VX, EMBER_VX);
                let vy = -r.range(EMBER_VY.0, EMBER_VY.1);
                let life = r.range(EMBER_LIFE.0, EMBER_LIFE.1);
                self.ps.spawn(P::EMBER, x, -EMBER_Y, vx, vy, life, c[6], 1.0, 0.0, 0);
            }
            if r.chance(dt * 3.0) {
                self.ripples.push(Ripple { x: r.range(-0.7, 0.7) * rr, t0: t, life: 0.6, w: 0.5 });
            }
            // a violet haze hangs over the pool, lit from inside
            if r.chance(dt * 7.0 * mist) {
                let x = r.range(-VAPOUR_X, VAPOUR_X) * rr;
                let y = -r.range(VAPOUR_Y.0, VAPOUR_Y.1);
                let vx = r.range(-VAPOUR_VX, VAPOUR_VX);
                let vy = -r.range(VAPOUR_VY.0, VAPOUR_VY.1);
                let life = r.range(VAPOUR_LIFE.0, VAPOUR_LIFE.1);
                let col = if r.chance(0.5) { c[3] } else { c[4] };
                let size = r.range(VAPOUR_SIZE.0, VAPOUR_SIZE.1);
                self.ps.spawn(P::VAPOUR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
        }
        self.ripples.retain(|q| !(t - q.t0 > q.life));
        self.splats.retain(|q| !(t - q.t0 > 0.6));
        let (ripples, splats) = (&mut self.ripples, &mut self.splats);
        self.drops.update(dt, |x, _y, _v, s| {
            if x.abs() < rx(t, pool) * 0.95 {
                ripples.push(Ripple { x, t0: t, life: 0.5, w: 0.6 });
            } else {
                splats.push(Splat { x, t0: t, s });
            }
        });
        self.puffs.update(dt);
        self.ps.update(dt);
        // the sparks are the splash's, the glints the tentacles', the motes, embers and haze the pool's
        let (pg, tg, sg) = (o.num("pool_glow"), o.num("tentacles_glow"), o.num("splash_glow"));
        self.ps.glow[P::SPARK as usize] = sg;
        self.ps.glow[P::STAR as usize] = tg;
        self.ps.glow[P::MOTE as usize] = pg;
        self.ps.glow[P::EMBER as usize] = pg;
        self.ps.glow[P::VAPOUR as usize] = pg;
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let pool = o.num("pool");
        let r = rx(t, pool);
        let k = r / pool;
        let g = o.num("pool_glow");
        floor_pool(p, c, r, t, &self.ripples);
        if k > 0.0 {
            let [a, b, d] = POOL_GLOWS;
            p.glow(0.0, a.0, a.1 * r + a.2, c[4], a.3 * k * g);
            p.glow(0.0, b.0, b.1 * r + b.2, c[4], b.3 * k * (0.9 + 0.1 * js::sin(t * 5.0)) * g);
            p.glow(0.0, d.0, d.1 * r + d.2, c[5], d.3 * k * g);
        }
        p.on(Layer::Front);
        self.puffs.draw(p, PK::SOOT, Some(PuffLight { x: 0.0, y: 6.0, k, reach: 70.0 }));
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
        p.on(Layer::Back);
        p.glowing(o.num("tentacles_glow"), |p| {
            for tn in &self.tents {
                if tn.back {
                    if let Some(pts) = spine(tn, t) {
                        tentacle(p, tn, &pts, &self.dim, t);
                    }
                }
            }
        });
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        p.glowing(o.num("tentacles_glow"), |p| {
            for tn in &self.tents {
                if !tn.back {
                    if let Some(pts) = spine(tn, t) {
                        tentacle(p, tn, &pts, c, t);
                    }
                }
            }
        });
        p.glowing(o.num("splash_glow"), |p| self.drops.draw(p, c[1], c[5]));
        for s in &self.splats {
            let a = 1.0 - (t - s.t0) / 0.6;
            p.dot(s.x, -0.5, c[1], a * 1.5);
            p.dot(s.x + 1.0, -0.5, c[2], a);
            if s.s > 1.0 {
                p.dot(s.x - 1.0, -0.5, c[2], a);
            }
            p.dot(s.x, -1.5, c[5], a);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
