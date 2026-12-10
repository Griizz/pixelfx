// The hold-then-break (it closes round the character, holds with glints, cracks, then bursts into tumbling
// pieces, mist and light) is adapted from Sprite Fusion's open-source ice freeze (https://www.spritefusion.com/pixel-art-vfx/ice),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_leaf, draw_rock, floor_crack, stone_shape};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.7;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Root snare",
        desc: "The floor cracks and roots burst up round the character, spiralling round its legs; they cinch tight with a snap, hold, then crack and crumble into bark and dust.",
        tags: &["nature", "roots", "plant", "snare", "root", "status", "actor", "one-shot"],
        size: [128.0, 96.0],
        origin: [64.0, 78.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#140c08", "#2a1a10", "#46301e", "#64462a", "#86623a", "#a8824e", "#ccaa70", "#ecd6a0"],
            "glow": ["#123818", "#2f7a2a", "#6cb83a", "#c8f070"],
            "roots": 5,
            "reach": 1,
            "length": 1,
            "turns": 1,
            "chips": 4,
            "snap_dust": 8,
            "crumble": 4,
            "mist": 10,
            "seed": 7
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("reach", Step::Num(0.05)), ("length", Step::Num(0.05)), ("turns", Step::Num(0.05))],
        controls: &[
            Control { key: "roots", label: "Roots", group: "Roots", help: "Roots bursting up round the character.", kind: ControlKind::Count { min: 3, max: 8 } },
            Control { key: "reach", label: "Reach", group: "Roots", help: "How far out from the feet the roots break the floor.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "length", label: "Length", group: "Roots", help: "How high the roots climb the legs.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "turns", label: "Spiral turns", group: "Roots", help: "How many times each root winds round the legs.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "palette", label: "Bark colours", group: "Roots", help: "Ramp of the bark, dark to bright.", kind: ControlKind::Palette },
            Control { key: "chips", label: "Burst chips", group: "Debris", help: "Chips of floor thrown up as each root bursts out.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "snap_dust", label: "Snap dust", group: "Debris", help: "Dust shaken out when the roots cinch tight.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "crumble", label: "Crumble spacing", group: "Debris", help: "Gap between bark pieces along each root when it breaks; smaller means more pieces.", kind: ControlKind::Count { min: 2, max: 10 } },
            Control { key: "mist", label: "Mist", group: "Debris", help: "Puffs of mist as the roots crumble.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "glow", label: "Glow colours", group: "Light", help: "Ramp of the mossy light seeping from the cracks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let grab = pose! { turn: 0.9, crouch: 3, fx: -12, fy: -34, bx: 12, by: -28, ffx: -2, fbx: 3 };
    Act {
        poses: Some(vec![
            key(-0.24, pose! { ..READY, ffx: -2, fbx: 3 }),
            key(0.3, pose! { turn: 0.9, lean: -1, crouch: 2, fx: -10, fy: -24, bx: 11, by: -24, ffx: -2, fbx: 3 }),
            key_how(0.62, grab.clone(), "snap"),
            key(0.86, pose! { ..grab, lean: -3, fy: -37, by: -27 }),
            key(1.1, pose! { ..grab, lean: 3, fy: -27, by: -37 }),
            key(1.34, pose! { ..grab, lean: -3, fy: -37, by: -27 }),
            key(1.58, pose! { ..grab, lean: 3, fy: -27, by: -37 }),
            key(1.75, pose! { ..grab, crouch: 6 }),
            key_how(1.8, pose! { turn: 1.1, crouch: -1, y: -3, fx: -14, fy: -36, bx: 15, by: -36, ffx: -3, ffy: -6, fbx: 4, fby: -6 }, "snap"),
            key(2.05, pose! { ..READY, y: 0, crouch: 5 }),
            key(2.7, pose! { ..READY, ffx: -2, fbx: 3 }),
        ]),
        hits: vec![
            Hit { t: 0.62, stop: Some(0.05), shake: Some(0.1), amp: Some(1.0), ..Hit::DEFAULT },
            Hit { t: 1.75, stop: Some(0.04), shake: Some(0.14), amp: Some(2.0), ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

const SY: f64 = 0.34;
const CINCH: f64 = 0.62;
const BREAK: f64 = 1.75;
const NP: usize = 48;

struct Root {
    th0: f64,
    dir: f64,
    turns: f64,
    r0: f64,
    leg: f64,
    h: f64,
    at: f64,
    buds: [f64; 2],
    burst: bool,
}

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
    z: f64,
    s: f64,
}

// one root: from the floor outside the feet it spirals in round the legs and climbs, thinning to its tip
fn path(r: &Root, cinch: f64) -> Vec<Pt> {
    let mut pts = Vec::with_capacity(NP + 1);
    for i in 0..=NP {
        let s = i as f64 / NP as f64;
        let th = r.th0 + r.dir * TAU * r.turns * s;
        let rad = lerp(r.r0, r.leg - cinch * 1.6, ease::out_cubic(js::min(1.0, s * 3.5)));
        pts.push(Pt { x: js::cos(th) * rad, y: -r.h * js::pow(s, 1.05) + js::sin(th) * rad * SY, z: js::sin(th), s });
    }
    pts
}

// a stroke of bark along the path
fn root(p: &mut Painter, pts: &[Pt], g: f64, c: &[u32], back: bool, a: f64) {
    let n = (NP as f64 * g).floor();
    let mut i = 0usize;
    while (i as f64) < n {
        let pa = pts[i];
        let pb = pts[i + 1];
        let front = (pa.z + pb.z) / 2.0 >= 0.0;
        if front == back {
            i += 1;
            continue;
        }
        let dx = pb.x - pa.x;
        let dy = pb.y - pa.y;
        let l = js::hypot(dx, dy);
        let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
        let nx = -dy / l;
        let ny = dx / l;
        let up = if nx * -0.6 + ny * -0.8 > 0.0 { 1.0 } else { -1.0 };
        let w = (1.4 + 3.6 * js::pow(1.0 - pa.s, 0.8)) / 2.0 + 0.35;
        let dim = if back { 1 } else { 0 };
        let mut y = (js::min(pa.y, pb.y) - w - 1.0).floor();
        while y <= (js::max(pa.y, pb.y) + w + 1.0).ceil() {
            if y > 0.0 {
                y += 1.0;
                continue;
            }
            let mut x = (js::min(pa.x, pb.x) - w - 1.0).floor();
            while x <= (js::max(pa.x, pb.x) + w + 1.0).ceil() {
                let px = x + 0.5 - pa.x;
                let py = y + 0.5 - pa.y;
                let u = (px * dx + py * dy) / (l * l);
                if u < -0.2 || u > 1.2 {
                    x += 1.0;
                    continue;
                }
                let d = px * nx + py * ny;
                if d.abs() > w {
                    x += 1.0;
                    continue;
                }
                let side = js::sign(d) * up;
                let q = d.abs() / w;
                let mut i2: i64 = if q > 0.72 {
                    if side > 0.0 {
                        7
                    } else {
                        1
                    }
                } else if side > 0.0 {
                    if q > 0.3 {
                        6
                    } else {
                        5
                    }
                } else if q > 0.35 {
                    2
                } else {
                    3
                };
                if q < 0.25 && rand!(js::round(pa.s * 40.0), 3) < 0.4 {
                    i2 = 4;
                }
                p.dot(x, y, c[std::cmp::max(1, i2 - dim) as usize], a);
                x += 1.0;
            }
            y += 1.0;
        }
        // rootlet hairs off its underside now and then
        if i % 7 == 3 && w > 1.2 {
            p.dot(pa.x - nx * up * (w + 1.0), pa.y - ny * up * (w + 1.0), c[(2 - dim) as usize], a);
        }
        i += 1;
    }
}

struct Chip {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    s: f64,
    pts: Vec<[f64; 2]>,
    life: f64,
}

struct RootSnare {
    c: Vec<u32>,
    g: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    chips: Vec<Chip>,
    roots: Vec<Root>,
    cracks: Vec<Vec<[f64; 2]>>,
    t: f64,
    cinched: bool,
    broken: bool,
    chips_n: usize,
    snap_dust: usize,
    crumble: usize,
    mist: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("glow"), 4);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![g[3], g[2], g[1], g[0]]), ..Default::default() });
    let n = o.num("roots") as usize;
    let (reach, length, turns) = (o.num("reach"), o.num("length"), o.num("turns"));
    let roots = (0..n)
        .map(|i| {
            let fi = i as f64;
            let th0 = (fi / n as f64) * TAU + r.range(-0.3, 0.3);
            let dir = if i % 2 != 0 { 1.0 } else { -1.0 };
            let turns = r.range(1.1, 1.6) * turns;
            let r0 = r.range(14.0, 19.0) * reach;
            let leg = r.range(8.0, 10.0);
            let h = r.range(13.0, 21.0) * length;
            let at = 0.16 + fi * (0.07 * (5.0 / n as f64)) + r.range(0.0, 0.04);
            let b0 = r.range(0.35, 0.55);
            let b1 = r.range(0.6, 0.85);
            Root { th0, dir, turns, r0, leg, h, at, buds: [b0, b1], burst: false }
        })
        .collect();
    let l0 = r.range(18.0, 26.0);
    let c0 = floor_crack(&r, -1.0, l0);
    let l1 = r.range(18.0, 26.0);
    let c1 = floor_crack(&r, 1.0, l1);
    Box::new(RootSnare { c, g, r, ps, lights: Lights::new(), chips: Vec::new(), roots, cracks: vec![c0, c1], t: 0.0, cinched: false, broken: false, chips_n: o.num("chips") as usize, snap_dust: o.num("snap_dust") as usize, crumble: o.num("crumble") as usize, mist: o.num("mist") as usize })
}

impl RootSnare {
    fn grow(&self, r: &Root) -> f64 {
        ease::out_cubic(clamp01((self.t - r.at) / 0.32))
    }
    fn squeeze(&self) -> f64 {
        let t = self.t;
        smooth(CINCH - 0.03, CINCH + 0.05, t) * (1.0 - 0.4 * smooth(CINCH + 0.05, CINCH + 0.25, t))
    }
}

impl Sim for RootSnare {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, g, r) = (self.c.clone(), self.g.clone(), self.r.clone());
        let f = js::min(1.0, dt * 120.0);
        if t < 0.4 && r.chance(0.3 * f) {
            let sd = r.sign();
            let x = sd * r.range(4.0, 22.0);
            let vx = r.range(-20.0, 20.0);
            let vy = -r.range(30.0, 90.0);
            let life = r.range(0.5, 0.9);
            let col = r.pick(&[c[5], c[4]]);
            self.ps.spawn(P::GRIT, x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
        }
        for ri in 0..self.roots.len() {
            if !self.roots[ri].burst && t >= self.roots[ri].at {
                self.roots[ri].burst = true;
                let x = js::cos(self.roots[ri].th0) * self.roots[ri].r0;
                for _ in 0..self.chips_n {
                    let vx = r.range(-60.0, 60.0);
                    let vy = -r.range(60.0, 160.0);
                    let a = r.range(0.0, TAU);
                    let va = r.range(-15.0, 15.0);
                    let s = r.range(1.2, 2.0);
                    let pts = stone_shape(&r, None);
                    let life = r.range(0.6, 0.9);
                    self.chips.push(Chip { x, y: -1.0, vx, vy, a, va, s, pts, life });
                }
                for _ in 0..3 {
                    let vx = r.range(-25.0, 25.0);
                    let vy = -r.range(4.0, 18.0);
                    let life = r.range(0.4, 0.8);
                    let size = r.range(2.0, 3.5);
                    self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, c[5], size, 0.0, 0);
                }
                self.lights.add(x, -4.0, 20.0, g[2], 0.35, 0.3);
            }
        }
        if !self.cinched && t >= CINCH {
            self.cinched = true;
            self.lights.add(0.0, -10.0, 40.0, g[3], 0.5, 0.3);
            self.lights.add(0.0, -10.0, 16.0, WHITE, 0.4, 0.06);
            for _ in 0..self.snap_dust {
                let x = r.range(-12.0, 12.0);
                let y = -r.range(0.0, 4.0);
                let vx = r.sign() * r.range(20.0, 60.0);
                let vy = -r.range(4.0, 14.0);
                let life = r.range(0.5, 0.9);
                let size = r.range(2.0, 3.5);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, c[5], size, 0.0, 0);
            }
            for _ in 0..6 {
                let x = r.range(-9.0, 9.0);
                let y = -r.range(4.0, 20.0);
                let life = r.range(0.25, 0.5);
                let size = r.range(0.8, 1.8);
                let delay = r.range(0.0, 0.1);
                self.ps.spawn(P::STAR, x, y, 0.0, -4.0, life, g[3], size, delay, 0);
            }
        }
        // while it holds, motes of green rise off the roots
        if t > CINCH && t < BREAK && r.chance(0.06 * f) {
            let x = r.range(-9.0, 9.0);
            let y = -r.range(3.0, 18.0);
            let vx = r.range(-6.0, 6.0);
            let vy = -r.range(14.0, 30.0);
            let life = r.range(0.5, 0.9);
            self.ps.spawn(P::MOTE, x, y, vx, vy, life, g[3], 0.6, 0.0, 0);
        }
        if !self.broken && t >= BREAK {
            self.broken = true;
            self.lights.add(0.0, -10.0, 36.0, g[2], 0.4, 0.25);
            // every root crumbles into bark chunks and splinters along its length
            for ri in 0..self.roots.len() {
                let pts = path(&self.roots[ri], 1.0);
                let mut i = 2;
                while i < NP {
                    let q = pts[i];
                    let w = 1.4 + 3.6 * js::pow(1.0 - q.s, 0.8);
                    let sg = js::sign(q.x);
                    let sg = if sg != 0.0 && !sg.is_nan() { sg } else { 1.0 };
                    let vx = sg * r.range(25.0, 85.0) + q.x * 3.0;
                    let vy = -r.range(50.0, 150.0);
                    let a = r.range(0.0, TAU);
                    let va = r.range(-10.0, 10.0);
                    let s = clamp(w * 0.75, 1.5, 3.0);
                    let cpts = stone_shape(&r, None);
                    let life = js::min(r.range(0.7, 0.95), DUR - 0.05 - t);
                    self.chips.push(Chip { x: q.x, y: js::min(q.y, -1.0), vx, vy, a, va, s, pts: cpts, life });
                    if i % 10 == 2 {
                        let vx = r.range(-40.0, 40.0);
                        let vy = -r.range(20.0, 80.0);
                        let life = js::min(r.range(0.6, 0.9), DUR - 0.05 - t);
                        let col = r.pick(&[c[4], c[3], c[2]]);
                        let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                        self.ps.spawn(P::GRIT, q.x, js::min(q.y, -1.0), vx, vy, life, col, size, 0.0, 0);
                    }
                    i += self.crumble;
                }
            }
            for _ in 0..self.mist {
                let x = r.range(-12.0, 12.0);
                let y = -r.range(2.0, 16.0);
                let vx = r.range(-25.0, 25.0);
                let vy = -r.range(5.0, 20.0);
                let life = js::min(r.range(0.6, 0.9), DUR - 0.05 - t);
                let size = r.range(3.0, 5.0);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, c[5], size, 0.0, 0);
            }
        }
        let mut i = self.chips.len();
        while i > 0 {
            i -= 1;
            let ch = &mut self.chips[i];
            ch.life -= dt;
            if ch.life <= 0.0 {
                self.chips.remove(i);
                continue;
            }
            ch.vy += 950.0 * dt;
            ch.x += ch.vx * dt;
            ch.y += ch.vy * dt;
            ch.a += ch.va * dt;
            if ch.y > 0.0 && ch.vy > 0.0 {
                if ch.vy > 110.0 {
                    ch.y = 0.0;
                    ch.vy *= -0.3;
                    ch.vx *= 0.5;
                } else {
                    ch.y = 0.0;
                    ch.va = 0.0;
                    ch.vx = 0.0;
                    ch.vy = 0.0;
                }
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, t) = (&self.c, &self.g, self.t);
        // cracks run out from the feet, a mossy light seeping up from them
        let open = ease::out_cubic(clamp01(t / 0.25));
        let hot = smooth(0.0, 0.3, t) * (1.0 - smooth(0.5, 1.4, t));
        let fade = 1.0 - smooth(DUR - 0.6, DUR - 0.15, t);
        for cr in &self.cracks {
            let m = js::max(2.0, (cr.len() as f64 * open).ceil()) as usize;
            for k in 1..m {
                let [x0, y0] = cr[k - 1];
                let [x1, y1] = cr[k];
                p.line(x0, y0 + 1.0, x1, y1 + 1.0, c[0], fade);
                p.line(x0, y0, x1, y1, if hot > 0.5 { g[3] } else if hot > 0.2 { g[2] } else { c[1] }, fade);
                if k % 2 == 0 {
                    p.glow(x1, y1, 6.0, g[2], 0.3 * hot);
                }
            }
        }
        let hold = smooth(0.3, CINCH, t) * (1.0 - smooth(BREAK, BREAK + 0.3, t)) * (0.8 + 0.2 * js::sin(t * 8.0));
        if hold > 0.0 {
            p.glow(0.0, -12.0, 30.0, g[2], 0.3 * hold);
            p.glow(0.0, -1.0, 22.0, g[3], 0.16 * hold);
        }
        if t < BREAK {
            for r in &self.roots {
                if t > r.at {
                    root(p, &path(r, self.squeeze()), self.grow(r), c, true, 1.0);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, t) = (&self.c, &self.g, self.t);
        if t < BREAK {
            for r in &self.roots {
                if t <= r.at {
                    continue;
                }
                let pts = path(r, self.squeeze());
                let gr = self.grow(r);
                root(p, &pts, gr, c, false, 1.0);
                // buds open into small leaves once it has hold of them
                for &b in &r.buds {
                    let q = pts[(b * NP as f64).floor() as usize];
                    let lk = clamp01((t - CINCH - 0.1 - b * 0.2) / 0.25);
                    if b > gr || lk <= 0.0 || q.z < 0.0 {
                        continue;
                    }
                    draw_leaf(p, q.x + 2.0, q.y - 2.0, 5.0 * lk, 1.6, -0.6 + js::sin(t * 5.0 + b * 9.0) * 0.2, 0.3, &[g[0], g[1], g[2], g[3]], 1.0);
                }
            }
            // the snap as they cinch
            let e = t - CINCH;
            if e > 0.0 && e < 0.12 {
                for [x, y] in [[-8.0, -6.0], [8.0, -10.0], [-7.0, -15.0]] {
                    sparkle(p, x, y, 5.0 * (1.0 - e / 0.12), c[7], g[3], 0.4);
                }
            }
            // the white flash just before they go
            let w = BREAK - t;
            if w > 0.0 && w < 0.05 {
                for r in &self.roots {
                    for q in path(r, 1.0) {
                        if q.z >= 0.0 {
                            p.px(q.x, q.y, WHITE);
                        }
                    }
                }
            }
        }
        let bark = [c[0], c[1], c[2], c[2], c[3], c[4], c[5]];
        for ch in &self.chips {
            draw_rock(p, ch.x, ch.y, ch.s, ch.a, &ch.pts, &bark, js::min(1.0, ch.life / 0.25), false);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
