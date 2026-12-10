use super::lib_::{floor_pool, ring_fast, Drops, PuffLight, Puffs, PuffsOpts, Ripple, PK};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Grasping hands",
        desc: "Shadow arms burst up out of a dark pool with a splash, clench their hands into claws, strain, and are dragged back under, fingers clawing at the air.",
        tags: &["shadow", "hands", "arms", "grab", "ground", "dark", "magic", "one-shot"],
        size: [200.0, 116.0],
        origin: [100.0, 100.0],
        duration: 3.1,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "pool": 42, "length": 1, "width": 1, "bend": 1, "splash": 12, "clench": 6, "mist": 1, "motes": 1, "glow": 1, "seed": 5 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "pool", label: "Pool width", group: "Pool", help: "Radius of the dark pool the arms rise from.", kind: ControlKind::Num { min: 20.0, max: 70.0, step: 1.0 } },
            Control { key: "glow", label: "Pool glow", group: "Pool", help: "Strength of the violet glow over the pool.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "mist", label: "Dark breath", group: "Pool", help: "How much dark mist and haze rises off the pool.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "motes", label: "Rising motes", group: "Pool", help: "How many bright motes rise off the pool.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "length", label: "Arm length", group: "Arms", help: "How tall the arms rise.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "width", label: "Arm width", group: "Arms", help: "How thick the arms are.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "bend", label: "Elbow bend", group: "Arms", help: "How sharply the arms bend at the elbow.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "splash", label: "Splash drops", group: "Splash", help: "Drops thrown up as the arms burst out.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "clench", label: "Clench sparks", group: "Splash", help: "Sparks at each fist as the hands clench.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const OPEN: f64 = 0.32;
const SHUT: f64 = 2.35;
const LX: f64 = -0.6;
const LY: f64 = -0.8;

struct Arm {
    x: f64,
    y: f64,
    back: bool,
    l: f64,
    w: f64,
    lean: f64,
    bend: f64,
    curve: f64,
    curl: f64,
    t0: f64,
    td: f64,
    ph: f64,
    up: bool,
    shut: bool,
    down: bool,
    snap: Option<(f64, f64, f64)>,
}

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
    th: f64,
    w: f64,
}

// an arm at t: it rises out of the pool along its own shape, bent at the elbow, swaying; returns its spine
fn arm(a: &Arm, t: f64) -> Option<Vec<Pt>> {
    let e = clamp01((t - a.t0) / 0.22);
    let d = clamp01((t - a.td) / 0.34);
    if e <= 0.0 || d >= 1.0 {
        return None;
    }
    let rise = ease::out_back_s(e, 1.6) * (1.0 - ease::in_quad(d));
    let hidden = (1.0 - rise) * a.l;
    let grip = grip_of(a, t);
    let strain = if t > a.t0 + 0.5 && t < a.td { js::sin(t * 47.0 + a.ph) * 0.03 } else { 0.0 };
    let elbow = a.bend * (0.3 + 0.7 * grip) * (1.0 - d) + strain;
    let lean = a.lean + 0.06 * js::sin(t * 2.2 + a.ph) + d * a.lean * 0.6;
    let mut th = -PI / 2.0 + lean;
    let mut x = a.x - js::cos(th) * hidden;
    let mut y = a.y - js::sin(th) * hidden;
    let mut pts = Vec::new();
    let n = (a.l / 0.5).ceil() as usize;
    for i in 0..=n {
        let s = i as f64 * 0.5;
        let u = s / a.l;
        pts.push(Pt { x, y, th, w: a.w * (1.0 - 0.5 * u) + 0.4 });
        th += 0.5 * ((elbow * js::exp(-js::pow((u - 0.52) / 0.07, 2.0))) / (0.07 * PI.sqrt() * a.l) + a.curve / a.l);
        x += js::cos(th) * 0.5;
        y += js::sin(th) * 0.5;
    }
    Some(pts)
}
// how closed the hand is: opens as it rises, snaps shut into a claw, splays as it's dragged down
fn grip_of(a: &Arm, t: f64) -> f64 {
    let shut = ease::out_back_s(clamp01((t - a.t0 - 0.3) / 0.12), 2.2);
    let splay = smooth(a.td, a.td + 0.12, t);
    shut * (1.0 - splay) - 0.35 * splay
}

// the arm in cross-sections, lit like the tendrils: a near-black body, a bright edge toward the light
fn draw_arm(p: &mut Painter, a: &Arm, pts: &[Pt], c: &[u32]) {
    let surf = a.y;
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
    for q in pts {
        if q.y > surf {
            continue;
        }
        let nx = -js::sin(q.th);
        let ny = js::cos(q.th);
        let f = nx * LX + ny * LY;
        let ks = if f >= 0.0 { 1.0 } else { -1.0 };
        let l = ks * q.w;
        if q.y - ny * l <= surf {
            p.px(q.x - nx * l, q.y - ny * l, c[3]);
        }
        if q.y + ny * l <= surf {
            p.px(q.x + nx * l, q.y + ny * l, if f.abs() > 0.8 { c[7] } else { c[6] });
        }
    }
    if let Some(base) = pts.iter().find(|q| q.y <= surf) {
        p.line(base.x - base.w - 1.5, surf, base.x + base.w + 1.5, surf, c[5], 1.0);
    }
}

// a hand on the arm's end: a palm, four fingers and a thumb, each two bones with a lit edge and a pale claw
fn draw_hand(p: &mut Painter, a: &Arm, pts: &[Pt], c: &[u32], t: f64) {
    let tip = pts[pts.len() - 1];
    if tip.y > a.y - 2.0 {
        return;
    }
    let th = tip.th;
    let dx = js::cos(th);
    let dy = js::sin(th);
    let nx = -dy;
    let ny = dx;
    let g = grip_of(a, t);
    let side = a.curl;
    let cx = tip.x + dx * 2.6;
    let cy = tip.y + dy * 2.6;
    p.shade(cx - 5.0, cy - 5.0, cx + 5.0, cy + 5.0, |x, y, _| {
        let aa = (x - cx) * dx + (y - cy) * dy;
        let b = (x - cx) * nx + (y - cy) * ny;
        let d = js::pow(aa / 3.0, 2.0) + js::pow(b / 2.7, 2.0);
        if d > 1.25 {
            return 0;
        }
        if d > 1.0 {
            return if b * side < 0.0 { c[6] } else { c[3] };
        }
        if b * side < -1.0 {
            c[2]
        } else {
            c[1]
        }
    });
    let bone = |p: &mut Painter, x0: f64, y0: f64, ang: f64, len: f64, last: bool| -> [f64; 2] {
        let x1 = x0 + js::cos(ang) * len;
        let y1 = y0 + js::sin(ang) * len;
        let ox = js::round(-(-js::sin(ang) * side));
        let oy = js::round(-(js::cos(ang) * side));
        p.line(x0, y0, x1, y1, c[1], 1.0);
        p.line(x0 + ox, y0 + oy, x1 + ox, y1 + oy, c[5], 1.0);
        if last {
            p.px(x1, y1, WHITE);
            p.px(x1 + js::cos(ang), y1 + js::sin(ang), c[7]);
        }
        [x1, y1]
    };
    let spread = 1.0 - 0.65 * js::max(0.0, g);
    let curl = g * 1.2;
    for (i, o) in [-2.2, -0.75, 0.75, 2.2].into_iter().enumerate() {
        let bx = cx + dx * 2.6 + nx * o * 0.9;
        let by = cy + dy * 2.6 + ny * o * 0.9;
        let len = if i == 0 || i == 3 { 2.6 } else { 3.2 };
        let a0 = th + o * 0.2 * spread;
        let [jx, jy] = bone(p, bx, by, a0 + curl * side * 0.6, len, false);
        bone(p, jx, jy, a0 + curl * side * 1.5, len * 0.85, true);
    }
    let [jx, jy] = bone(p, cx - nx * side * 2.4, cy - ny * side * 2.4, th - side * (1.0 - 0.6 * g), 2.4, false);
    bone(p, jx, jy, th - side * (0.6 - 1.4 * g), 2.0, true);
    p.glow(cx, cy, 8.0, c[5], 0.18 + 0.3 * js::max(0.0, g));
}

fn rx(tt: f64, pool: f64) -> f64 {
    pool * ease::out_cubic(clamp01(tt / OPEN)) * (1.0 - ease::in_cubic(clamp01((tt - SHUT) / 0.45)))
}

struct Splat {
    x: f64,
    t0: f64,
}
struct Glow {
    x: f64,
    y: f64,
    r: f64,
    k: f64,
    life: f64,
    max: f64,
}

struct GraspingHands {
    c: Vec<u32>,
    dim: Vec<u32>,
    r: Rng,
    ps: Particles,
    puffs: Puffs,
    drops: Drops,
    ripples: Vec<Ripple>,
    splats: Vec<Splat>,
    lights: Vec<Glow>,
    arms: Vec<Arm>,
    t: f64,
    acc: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let dim = vec![c[0], c[0], c[1], c[1], c[3], c[4], c[5], c[6]];
    let r = Rng::new(o.num("seed"));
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
    // four arms: two at the back, taller and dimmer, two in front; elbows bending toward the middle
    let lay: [[f64; 3]; 4] = [[-20.0, -2.5, 1.0], [17.0, -2.5, -1.0], [-30.0, 2.5, 1.0], [28.0, 2.5, -1.0]];
    let o1 = [1.0, 3.0, 0.0, 2.0];
    let o2 = [2.0, 0.0, 3.0, 1.0];
    let (len_k, width_k, bend_k) = (o.num("length"), o.num("width"), o.num("bend"));
    let arms = lay
        .iter()
        .enumerate()
        .map(|(i, &[x, y, toward])| Arm {
            x: x + r.range(-3.0, 3.0),
            y,
            back: y < 0.0,
            l: (if y < 0.0 { r.range(44.0, 52.0) } else { r.range(36.0, 44.0) }) * len_k,
            w: (if y < 0.0 { r.range(3.2, 3.8) } else { r.range(3.6, 4.2) }) * width_k,
            lean: -toward * r.range(0.16, 0.3),
            bend: toward * r.range(0.35, 0.6) * bend_k,
            curve: toward * r.range(0.05, 0.15),
            curl: toward,
            t0: 0.3 + o1[i] * 0.06 + r.range(0.0, 0.03),
            td: 1.45 + o2[i] * 0.09 + r.range(0.0, 0.05),
            ph: r.range(0.0, TAU),
            up: false,
            shut: false,
            down: false,
            snap: None,
        })
        .collect();
    Box::new(GraspingHands { c, dim, r, ps, puffs, drops, ripples: Vec::new(), splats: Vec::new(), lights: Vec::new(), arms, t: 0.0, acc: 0.0 })
}

impl GraspingHands {
    fn splash(&mut self, x: f64, y: f64, n: usize, k: f64) {
        let r = &self.r;
        for _ in 0..n {
            let dx = x + r.range(-2.0, 2.0);
            let vx = r.range(-70.0, 70.0) * k;
            let vy = -r.range(90.0, 220.0) * k;
            let s = if r.chance(0.4) { 2.0 } else { 1.0 };
            self.drops.add(dx, y - 1.0, vx, vy, s);
        }
        self.ripples.push(Ripple { x, t0: self.t, life: 0.7, w: 1.0 });
        self.lights.push(Glow { x, y: y - 7.0, r: 30.0, k: 0.55 * k, life: 0.25, max: 0.25 });
    }
}

impl Sim for GraspingHands {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let r = self.r.clone();
        let (pool, mist, motes, n_up) = (o.num("pool"), o.num("mist"), o.num("motes"), o.num("splash") as usize);
        for i in 0..self.arms.len() {
            if !self.arms[i].up && t >= self.arms[i].t0 {
                self.arms[i].up = true;
                let (x, y) = (self.arms[i].x, self.arms[i].y);
                self.splash(x, y, n_up, 1.0);
            }
            if !self.arms[i].shut && t >= self.arms[i].t0 + 0.36 {
                // the clench: a snap of light at the fist, a puff of dark breath, a few sparks
                self.arms[i].shut = true;
                if let Some(pts) = arm(&self.arms[i], t) {
                    let q = pts[pts.len() - 1];
                    self.lights.push(Glow { x: q.x, y: q.y, r: 22.0, k: 0.7, life: 0.2, max: 0.2 });
                    let (sx, sy) = (q.x + js::cos(q.th) * 4.0, q.y + js::sin(q.th) * 4.0);
                    self.arms[i].snap = Some((sx, sy, t));
                    for _ in 0..o.num("clench") as usize {
                        let a = r.range(0.0, TAU);
                        let sp = r.range(60.0, 130.0);
                        let life = r.range(0.12, 0.3);
                        self.ps.spawn(P::SPARK, sx, sy, js::cos(a) * sp, js::sin(a) * sp - 20.0, life, WHITE, 1.0, 0.0, 0);
                    }
                    self.puffs.spawn(PK::SOOT, sx, sy, 0.0, -12.0, 0.6, 3.5, 0.0, false);
                }
            }
            if !self.arms[i].down && t >= self.arms[i].td + 0.28 {
                self.arms[i].down = true;
                let (x, y) = (self.arms[i].x, self.arms[i].y);
                self.splash(x, y, n_up * 2 / 3, 0.7);
            }
        }
        let rr = rx(t, pool);
        if rr > 8.0 && t < SHUT - 0.4 {
            self.acc += dt * 8.0 * mist;
            while self.acc > 1.0 {
                let x = r.range(-0.8, 0.8) * rr;
                let y = -r.range(1.0, 4.0);
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(14.0, 28.0);
                let life = r.range(0.6, 0.85);
                let size = r.range(3.0, 6.0);
                self.puffs.spawn(PK::SOOT, x, y, vx, vy, life, size, 0.0, false);
                self.acc -= 1.0;
            }
            if r.chance(dt * 12.0 * motes) {
                let x = r.range(-0.8, 0.8) * rr;
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(30.0, 70.0);
                let life = r.range(0.5, 0.9);
                let col = r.pick(&[self.c[7], self.c[6], self.c[5]]);
                let size = r.range(0.6, 1.0);
                self.ps.spawn(P::MOTE, x, -2.0, vx, vy, life, col, size, 0.0, 0);
            }
            if r.chance(dt * 6.0 * mist) {
                let x = r.range(-0.7, 0.7) * rr;
                let y = -r.range(2.0, 8.0);
                let vx = r.range(-6.0, 6.0);
                let vy = -r.range(10.0, 22.0);
                let life = r.range(0.6, 0.9);
                let col = if r.chance(0.5) { self.c[3] } else { self.c[4] };
                let size = r.range(3.0, 6.0);
                self.ps.spawn(P::VAPOUR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            if r.chance(dt * 3.0) {
                self.ripples.push(Ripple { x: r.range(-0.7, 0.7) * rr, t0: t, life: 0.6, w: 0.5 });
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
        self.drops.update(dt, |x, _y, _v, _s| {
            if x.abs() < rx(t, pool) * 0.95 {
                ripples.push(Ripple { x, t0: t, life: 0.5, w: 0.6 });
            } else {
                splats.push(Splat { x, t0: t });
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
            p.glow(0.0, -16.0, 80.0, c[4], 0.2 * k * g);
            p.glow(0.0, -8.0, r * 1.7 + 12.0, c[4], 0.3 * k * g);
            p.glow(0.0, 0.0, r * 1.15, c[5], 0.16 * k * g);
        }
        p.on(Layer::Front);
        self.puffs.draw(p, PK::SOOT, Some(PuffLight { x: 0.0, y: 6.0, k, reach: 70.0 }));
        self.ps.draw(p, Some(Pass::Back));
        p.on(Layer::Back);
        for a in &self.arms {
            if a.back {
                if let Some(pts) = arm(a, t) {
                    draw_arm(p, a, &pts, &self.dim);
                    draw_hand(p, a, &pts, &self.dim, t);
                }
            }
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        for a in &self.arms {
            if !a.back {
                if let Some(pts) = arm(a, t) {
                    draw_arm(p, a, &pts, c);
                    draw_hand(p, a, &pts, c, t);
                }
            }
        }
        for a in &self.arms {
            if let Some((sx, sy, t0)) = a.snap {
                if t - t0 < 0.22 {
                    let u = (t - t0) / 0.22;
                    ring_fast(p, sx, sy, 2.0 + 5.0 * ease::out_cubic(u), 1.0, if u < 0.4 { c[6] } else if u < 0.7 { c[5] } else { c[3] }, 1.0);
                }
            }
        }
        self.drops.draw(p, c[1], c[5]);
        for s in &self.splats {
            let a = 1.0 - (t - s.t0) / 0.6;
            p.dot(s.x, -0.5, c[1], a * 1.5);
            p.dot(s.x + 1.0, -0.5, c[2], a);
            p.dot(s.x, -1.5, c[5], a);
        }
        self.ps.draw(p, Some(Pass::Front));
        for l in &self.lights {
            let q = l.life / l.max;
            p.glow(l.x, l.y, l.r * (0.6 + 0.4 * q), c[5], l.k * q * q);
        }
    }
}
