use super::lib_::{floor_pool, Drops, PuffLight, Puffs, PuffsOpts, Ripple, PK};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shadow tendrils",
        desc: "A dark pool opens on the floor; tentacles with lit rims and hooked tips lash up out of it with a splash, writhe, and sink back as it closes.",
        tags: &["shadow", "tentacle", "tendril", "ground", "dark", "magic", "one-shot"],
        size: [208.0, 130.0],
        origin: [104.0, 106.0],
        duration: 3.2,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "pool": 40, "length": 1, "width": 1, "hook": 1, "writhe": 1, "splash": 12, "sparks": 4, "mist": 1, "motes": 1, "glow": 1, "seed": 3 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "pool", label: "Pool width", group: "Pool", help: "Radius of the dark pool the tentacles rise from.", kind: ControlKind::Num { min: 20.0, max: 70.0, step: 1.0 } },
            Control { key: "glow", label: "Pool glow", group: "Pool", help: "Strength of the violet glow over the pool.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "mist", label: "Dark breath", group: "Pool", help: "How much dark mist and haze rises off the pool.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "motes", label: "Rising motes", group: "Pool", help: "How many bright motes rise off the pool.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "length", label: "Tentacle length", group: "Tentacles", help: "How tall the tentacles lash up.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "width", label: "Tentacle width", group: "Tentacles", help: "How thick the tentacles are.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "hook", label: "Hook curl", group: "Tentacles", help: "How sharply the tips hook over.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "writhe", label: "Writhing", group: "Tentacles", help: "How much the tentacles writhe.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "splash", label: "Splash drops", group: "Splash", help: "Drops thrown up as each tentacle bursts out.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Splash sparks", group: "Splash", help: "Sparks thrown up as each tentacle bursts out.", kind: ControlKind::Count { min: 0, max: 12 } },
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
    let lift = 0.07 * js::sin(PI * clamp01(s1 / 0.3));
    let down = ease::in_out_cubic(clamp01((s1 - 0.12) / 0.88));
    let rise = ease::out_back_s(e, 1.8) * (1.0 + lift) * (1.0 - down);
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

// a tentacle in cross-sections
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
                p.px(x, y, if u > 0.55 { c[2] } else if u > -0.45 { c[1] } else { c[0] });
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
    // the tip catches the light, and light runs along it
    let tip = pts[pts.len() - 1];
    if tip.y <= surf {
        p.px(tip.x, tip.y, WHITE);
        p.glow(tip.x, tip.y, 6.0, c[6], 0.25);
    }
    let mut i = 0;
    while i < pts.len() {
        if pts[i].y < surf {
            p.glow(pts[i].x, pts[i].y, 9.0, c[4], 0.1);
        }
        i += 8;
    }
    let pq = pts[js::min((pts.len() - 1) as f64, js::max(0.0, js::round(pulse * 2.0))) as usize];
    if pulse < tn.l && pq.y < surf {
        p.glow(pq.x, pq.y, 10.0, c[6], 0.45);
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
struct Glow {
    x: f64,
    y: f64,
    r: f64,
    k: f64,
    life: f64,
    max: f64,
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
    lights: Vec<Glow>,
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
    let drops = Drops::new(None, 0.8);
    // seven tentacles in two rows: the back row taller and dimmer, hooks mostly curling inward
    let rows: [[f64; 2]; 7] = [[-22.0, -2.5], [-8.0, -3.0], [7.0, -3.0], [21.0, -2.5], [-28.0, 2.5], [-1.0, 3.0], [27.0, 2.5]];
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
                x: x + r.range(-3.0, 3.0),
                y,
                back,
                l: (if back { r.range(46.0, 62.0) } else { r.range(32.0, 46.0) }) * len_k,
                w: (if back { r.range(3.2, 4.0) } else { r.range(3.8, 4.6) }) * width_k,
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
    Box::new(ShadowTendrils { c, dim, r, ps, puffs, drops, ripples: Vec::new(), splats: Vec::new(), lights: Vec::new(), tents, t: 0.0, acc: 0.0 })
}

impl ShadowTendrils {
    fn splash(&mut self, x: f64, y: f64, n: usize, power: f64) {
        let r = &self.r;
        for _ in 0..n {
            let dx = x + r.range(-2.0, 2.0);
            let vx = r.range(-70.0, 70.0) * power;
            let vy = -r.range(90.0, 230.0) * power;
            let s = if r.chance(0.4) { 2.0 } else { 1.0 };
            self.drops.add(dx, y - 1.0, vx, vy, s);
        }
        self.ripples.push(Ripple { x, t0: self.t, life: 0.7, w: 1.0 });
        self.lights.push(Glow { x, y: y - 7.0, r: 30.0, k: 0.6 * power, life: 0.25, max: 0.25 });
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
                    let vx = r.range(-80.0, 80.0);
                    let vy = -r.range(120.0, 260.0);
                    let life = r.range(0.2, 0.45);
                    self.ps.spawn(P::SPARK, tx, ty - 2.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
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
                let x = r.range(-0.8, 0.8) * rr;
                let y = -r.range(1.0, 4.0);
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(14.0, 30.0);
                let life = r.range(0.6, 0.85);
                let size = r.range(3.0, 6.0);
                self.puffs.spawn(PK::SOOT, x, y, vx, vy, life, size, 0.0, false);
                self.acc -= 1.0;
            }
            if r.chance(dt * 16.0 * motes) {
                let x = r.range(-0.8, 0.8) * rr;
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(30.0, 80.0);
                let life = r.range(0.5, 1.0);
                let col = r.pick(&[c[7], c[6], c[6], c[5]]);
                let size = r.range(0.6, 1.1);
                self.ps.spawn(P::MOTE, x, -2.0, vx, vy, life, col, size, 0.0, 0);
            }
            if r.chance(dt * 5.0) {
                let x = r.range(-0.8, 0.8) * rr;
                let vx = r.range(-10.0, 10.0);
                let vy = -r.range(20.0, 45.0);
                let life = r.range(0.6, 1.0);
                self.ps.spawn(P::EMBER, x, -3.0, vx, vy, life, c[6], 1.0, 0.0, 0);
            }
            if r.chance(dt * 3.0) {
                self.ripples.push(Ripple { x: r.range(-0.7, 0.7) * rr, t0: t, life: 0.6, w: 0.5 });
            }
            // a violet haze hangs over the pool, lit from inside
            if r.chance(dt * 7.0 * mist) {
                let x = r.range(-0.7, 0.7) * rr;
                let y = -r.range(2.0, 8.0);
                let vx = r.range(-6.0, 6.0);
                let vy = -r.range(10.0, 22.0);
                let life = r.range(0.6, 0.9);
                let col = if r.chance(0.5) { c[3] } else { c[4] };
                let size = r.range(3.0, 6.0);
                self.ps.spawn(P::VAPOUR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
        }
        self.ripples.retain(|q| !(t - q.t0 > q.life));
        self.splats.retain(|q| !(t - q.t0 > 0.6));
        let mut i = self.lights.len();
        while i > 0 {
            i -= 1;
            self.lights[i].life -= dt;
            if self.lights[i].life <= 0.0 {
                self.lights.remove(i);
            }
        }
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
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let pool = o.num("pool");
        let r = rx(t, pool);
        let k = r / pool;
        let g = o.num("glow");
        floor_pool(p, c, r, t, &self.ripples);
        if k > 0.0 {
            p.glow(0.0, -16.0, 86.0, c[4], 0.22 * k * g);
            p.glow(0.0, -8.0, r * 1.7 + 12.0, c[4], 0.32 * k * (0.9 + 0.1 * js::sin(t * 5.0)) * g);
            p.glow(0.0, 0.0, r * 1.15, c[5], 0.18 * k * g);
        }
        p.on(Layer::Front);
        self.puffs.draw(p, PK::SOOT, Some(PuffLight { x: 0.0, y: 6.0, k, reach: 70.0 }));
        self.ps.draw(p, Some(Pass::Back));
        p.on(Layer::Back);
        for tn in &self.tents {
            if tn.back {
                if let Some(pts) = spine(tn, t) {
                    tentacle(p, tn, &pts, &self.dim, t);
                }
            }
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        for tn in &self.tents {
            if !tn.back {
                if let Some(pts) = spine(tn, t) {
                    tentacle(p, tn, &pts, c, t);
                }
            }
        }
        self.drops.draw(p, c[1], c[5]);
        for s in &self.splats {
            let a = 1.0 - (t - s.t0) / 0.6;
            p.dot(s.x, -0.5, c[1], a * 1.5);
            p.dot(s.x + 1.0, -0.5, c[2], a);
            if s.s > 1.0 {
                p.dot(s.x - 1.0, -0.5, c[2], a);
            }
            p.dot(s.x, -1.5, c[5], a);
        }
        self.ps.draw(p, Some(Pass::Front));
        for l in &self.lights {
            let q = l.life / l.max;
            p.glow(l.x, l.y, l.r * (0.6 + 0.4 * q), c[5], l.k * q * q);
        }
    }
}
