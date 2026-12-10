// The wave (spikes punching up one after another, each bigger, with overshoot, a white frame, a burst of debris
// and glints, a line running along the floor ahead of them) is adapted from Sprite Fusion's open-source ice
// spikes (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_leaf, draw_rock, stone_shape};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Thorns",
        desc: "A seam races along the floor and hooked thorns punch up out of it one after another, each bigger than the last, in bursts of dirt and green light; they hold, then sink.",
        tags: &["nature", "thorns", "plant", "spikes", "ground", "attack", "one-shot"],
        size: [232.0, 92.0],
        origin: [48.0, 78.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#160c0e", "#2e1418", "#4e2224", "#743a30", "#9a5a3e", "#c08458", "#e2b484", "#fbe8c8"],
            "glow": ["#123818", "#2f7a2a", "#6cb83a", "#c8f070"],
            "soil": ["#120c0c", "#251917", "#3b2a24", "#553d31", "#715440", "#8f6e52", "#b8966e", "#e6d0a8"],
            "count": 6,
            "span": 104,
            "height": 1,
            "width": 1,
            "pace": 0.075,
            "debris": 1,
            "dust": 1,
            "motes": 4,
            "seed": 8
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("height", Step::Num(0.05)), ("width", Step::Num(0.05)), ("pace", Step::Num(0.005)), ("debris", Step::Num(0.1)), ("dust", Step::Num(0.1))],
        controls: &[
            Control { key: "count", label: "Thorns", group: "Thorns", help: "How many thorns punch up along the seam.", kind: ControlKind::Count { min: 2, max: 10 } },
            Control { key: "span", label: "Length of the line", group: "Thorns", help: "How far the line of thorns runs along the floor.", kind: ControlKind::Num { min: 50.0, max: 150.0, step: 1.0 } },
            Control { key: "height", label: "Height", group: "Thorns", help: "How tall the thorns grow.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "width", label: "Thickness", group: "Thorns", help: "How thick the thorns are at the base.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "pace", label: "Stagger", group: "Timing", help: "Seconds between one thorn and the next.", kind: ControlKind::Num { min: 0.03, max: 0.12, step: 0.005 } },
            Control { key: "debris", label: "Dirt and chips", group: "Debris", help: "How much dirt and rock each thorn throws up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "dust", label: "Dust", group: "Debris", help: "How much dust each thorn raises.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "motes", label: "Green motes", group: "Light", help: "Motes of green light rising from each thorn.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "palette", label: "Thorn colours", group: "Colour", help: "Ramp of the thorns, dark to bright.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Glow colours", group: "Colour", help: "Ramp of the green light.", kind: ControlKind::Palette },
            Control { key: "soil", label: "Soil colours", group: "Colour", help: "Ramp of the thrown-up dirt.", kind: ControlKind::Palette },
        ],
        layers_fn: Some(layers),
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const RISE: f64 = 0.11;
const SINK: f64 = 0.36;

struct Thorn {
    x: f64,
    h: f64,
    w: f64,
    lean: f64,
    hook: f64,
    at: f64,
    sink: f64,
    seed: f64,
    up: bool,
    down: bool,
}

// a hooked thorn. JS opts: { white, base = 0, a = 1 }
fn thorn(p: &mut Painter, s: &Thorn, h: f64, c: &[u32], white: bool, base: f64) {
    if h < 1.5 {
        return;
    }
    let (x, w, hook, lean) = (s.x, s.w, s.hook, s.lean);
    let a = 1.0;
    let cx = |u: f64| x + lean * u + hook * js::pow(u, 2.4);
    let hw = |u: f64| (w / 2.0) * js::pow(1.0 - u, 0.9) + 0.25;
    let inside = |px: f64, py: f64| -> bool {
        let u = (base - (py + 0.5)) / h;
        if u < 0.0 || u > 1.0 || py + 0.5 > 0.0 {
            return false;
        }
        let cc = cx(u);
        let fx = px + 0.5;
        (fx - cc).abs() <= hw(u)
    };
    let x0 = (x - w - 6.0).floor();
    let x1 = (x + w / 2.0 + lean.abs() + hook.abs() + 2.0).ceil();
    let mut py = (base - h).floor() - 1.0;
    while py <= js::min(0.0, base.ceil()) {
        let mut px = x0;
        while px <= x1 {
            if !inside(px, py) {
                if py <= 0.0 && (inside(px - 1.0, py) || inside(px + 1.0, py) || inside(px, py + 1.0) || inside(px, py - 1.0)) {
                    p.dot(px, py, c[0], a);
                }
                px += 1.0;
                continue;
            }
            if white {
                p.px(px, py, WHITE);
                px += 1.0;
                continue;
            }
            let u = (base - (py + 0.5)) / h;
            let cc = cx(u);
            let r = hw(u);
            let q = (px + 0.5 - (cc - r)) / (2.0 * r);
            let mut i: usize = if q < 0.0 {
                4
            } else if q < 0.16 {
                6
            } else if q < 0.36 {
                5
            } else if q < 0.46 {
                7
            } else if q < 0.7 {
                4
            } else if q < 0.86 {
                3
            } else {
                2
            };
            if u > 0.86 {
                i = if q < 0.6 { 7 } else { 5 };
            }
            if i < 7 && i > 2 && rand!(px, ((py + 0.5 - base) / 3.0).floor(), s.seed) < 0.12 {
                i -= 1;
            }
            p.px(px, py, c[i]);
            px += 1.0;
        }
        py += 1.0;
    }
    // a barb off its back, raking up and away
    if !white && h > 14.0 {
        let u0 = 0.34;
        let u1 = 0.46;
        let y0 = base - u0 * h;
        let y1 = base - u1 * h;
        let e0 = cx(u0) - hw(u0);
        let e1 = cx(u1) - hw(u1);
        let l = w * 0.45;
        if y0 <= 0.0 {
            p.tri(e0 + 0.5, y0, e1 + 0.5, y1, e1 - l, y1 - l * 0.7, c[3], 1.0);
            p.line(e1, y1, e1 - l, y1 - l * 0.7, c[6], 1.0);
            p.px(e1 - l, y1 - l * 0.7, c[7]);
            p.line(e0, y0 + 1.0, e1 - l + 1.0, y1 - l * 0.7 + 1.0, c[0], 1.0);
        }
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

struct Thorns {
    c: Vec<u32>,
    g: Vec<u32>,
    s: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    chips: Vec<Chip>,
    list: Vec<Thorn>,
    reach: f64,
    t: f64,
    debris: f64,
    dust: f64,
    motes: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("glow"), 4);
    let s = fit(&o.ramp("soil"), 8);
    let r = Rng::new(o.num("seed"));
    let n = js::max(2.0, o.num("count"));
    let (span, hs, ws, pace) = (o.num("span"), o.num("height"), o.num("width"), o.num("pace"));
    let pk = pace / 0.075;
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![g[3], g[2], g[1], g[0]]), ..Default::default() });
    let list: Vec<Thorn> = (0..n as usize)
        .map(|i| {
            let i = i as f64;
            let k = i / (n - 1.0);
            let h = (12.0 + 36.0 * k + r.range(-1.5, 1.5)) * hs;
            let x = 10.0 + i * (span / (n - 1.0)) + r.range(-3.0, 3.0);
            let w = (6.0 + 9.0 * k) * ws;
            let lean = r.range(-1.0, 1.5) + k * 2.0;
            let hook = h * r.range(0.14, 0.22);
            let seed = r.int(1.0, 999.0);
            Thorn { x, h, w, lean, hook, at: 0.12 + i * pace, sink: 1.45 + i * 0.06 * pk, seed, up: false, down: false }
        })
        .collect();
    let reach = list[list.len() - 1].x + 8.0;
    Box::new(Thorns { c, g, s, r, ps, lights: Lights::new(), chips: Vec::new(), list, reach, t: 0.0, debris: o.num("debris"), dust: o.num("dust"), motes: o.num("motes") as usize })
}

impl Thorns {
    fn chip(&mut self, x: f64, sp: f64, nn: f64) {
        let r = &self.r;
        let t = self.t;
        let mut i = 0.0;
        while i < nn {
            let a = -PI / 2.0 + r.range(-1.1, 1.1);
            let v = r.range(60.0, 210.0) * sp;
            let cx = x + r.range(-3.0, 3.0);
            let ca = r.range(0.0, TAU);
            let va = r.range(-15.0, 15.0);
            let s = r.range(1.3, 2.6) * sp.sqrt();
            let pts = stone_shape(r, None);
            let life = js::min(r.range(0.7, 1.1), DUR - 0.05 - t);
            self.chips.push(Chip { x: cx, y: -1.0, vx: js::cos(a) * v, vy: js::sin(a) * v, a: ca, va, s, pts, life });
            i += 1.0;
        }
    }
    fn grown(&self, s: &Thorn) -> f64 {
        if self.t < s.at {
            0.0
        } else {
            ease::out_back_s(clamp01((self.t - s.at) / RISE), 2.4)
        }
    }
    fn sunk(&self, s: &Thorn) -> f64 {
        smooth(s.sink, s.sink + SINK, self.t)
    }
}

impl Sim for Thorns {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, g, s, r) = (self.c.clone(), self.g.clone(), self.s.clone(), self.r.clone());
        let f = js::min(1.0, dt * 120.0);
        for i in 0..self.list.len() {
            let th = &self.list[i];
            let (x, h, w, lean, hook, at, sink) = (th.x, th.h, th.w, th.lean, th.hook, th.at, th.sink);
            let k = h / 48.0;
            if !self.list[i].up && t >= at {
                self.list[i].up = true;
                self.lights.add(x, -h * 0.5, 18.0 + 18.0 * k, WHITE, 0.45, 0.08);
                self.lights.add(x, -h * 0.4, 26.0 + 26.0 * k, g[2], 0.45, 0.4);
                self.chip(x, 0.6 + 0.6 * k, (3.0 + js::round(5.0 * k)) * self.debris);
                let mut j = 0.0;
                while j < (10.0 + 18.0 * k) * self.debris {
                    let a = -PI / 2.0 + r.range(-1.0, 1.0);
                    let v = r.range(60.0, 230.0) * (0.6 + 0.6 * k);
                    let px = x + r.range(-w / 3.0, w / 3.0);
                    let life = r.range(0.6, 1.1);
                    let col = r.pick(&[s[5], s[4], s[3]]);
                    let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                    self.ps.spawn(P::GRIT, px, -1.0, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
                    j += 1.0;
                }
                let mut j = 0.0;
                while j < (3.0 + 5.0 * k) * self.dust {
                    let px = x + r.range(-4.0, 4.0);
                    let py = -r.range(1.0, 4.0);
                    let vx = r.sign() * r.range(20.0, 80.0);
                    let vy = -r.range(5.0, 25.0);
                    let life = r.range(0.7, 1.2);
                    let size = r.range(3.0, 5.5) * (0.6 + 0.5 * k);
                    self.ps.spawn(P::SMOKE, px, py, vx, vy, life, s[5], size, 0.0, 0);
                    j += 1.0;
                }
                let mut j = 0.0;
                while j < 2.0 + 3.0 * k {
                    let px = x + hook * 0.8 + r.range(-3.0, 3.0);
                    let py = -h * r.range(0.5, 1.0);
                    let vx = r.range(-10.0, 10.0);
                    let vy = -r.range(5.0, 20.0);
                    let life = r.range(0.3, 0.6);
                    let size = r.range(0.8, 2.0);
                    let delay = r.range(0.0, 0.12);
                    self.ps.spawn(P::STAR, px, py, vx, vy, life, g[3], size, delay, 0);
                    j += 1.0;
                }
                for _ in 0..self.motes {
                    let px = x + r.range(-3.0, 3.0);
                    let py = -r.range(2.0, h * 0.6);
                    let vx = r.range(-20.0, 20.0);
                    let vy = -r.range(30.0, 70.0);
                    let life = r.range(0.4, 0.8);
                    self.ps.spawn(P::MOTE, px, py, vx, vy, life, g[3], 0.7, 0.0, 0);
                }
            }
            if !self.list[i].down && t >= sink {
                self.list[i].down = true;
                self.chip(x, 0.35, (2.0 + js::round(2.0 * k)) * self.debris);
                let mut j = 0.0;
                while j < (3.0 + 3.0 * k) * self.dust {
                    let px = x + r.range(-w / 2.0, w / 2.0);
                    let py = -r.range(0.0, 3.0);
                    let vx = r.sign() * r.range(15.0, 50.0);
                    let vy = -r.range(2.0, 10.0);
                    let life = js::min(r.range(0.4, 0.7), DUR - 0.05 - t);
                    let size = r.range(2.0, 4.0);
                    self.ps.spawn(P::DUST, px, py, vx, vy, life, s[5], size, 0.0, 0);
                    j += 1.0;
                }
            }
            // while they stand, glints run up their lit edges
            if self.list[i].up && !self.list[i].down && t > at + 0.2 && r.chance(0.05 * f) {
                let py = -h * r.range(0.3, 0.8);
                let life = r.range(0.25, 0.45);
                let size = r.range(0.8, 1.8);
                self.ps.spawn(P::STAR, x + lean * 0.5 - w * 0.15, py, 0.0, -3.0, life, c[7], size, 0.0, 0);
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
                if ch.vy > 120.0 {
                    ch.y = 0.0;
                    ch.vy *= -0.3;
                    ch.vx *= 0.6;
                    ch.va *= 0.5;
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
        let (g, s, t) = (&self.g, &self.s, self.t);
        // the seam racing ahead along the floor
        let run = ease::out_cubic(clamp01((t - 0.04) / 0.5)) * self.reach;
        let fade = 1.0 - smooth(1.9, 2.3, t);
        let mut x = -2.0;
        while x <= run {
            let hot = clamp01(1.0 - (run - x) / 18.0) * (1.0 - smooth(0.6, 1.2, t));
            let h = rand!(x, 31);
            p.dot(x, 0.0, if hot > 0.4 { g[3] } else if hot > 0.1 { g[2] } else { s[0] }, fade);
            if h < 0.5 {
                p.dot(x, 1.0, s[1], fade * 0.8);
            }
            if h < 0.15 {
                p.dot(x, -1.0, s[4], fade);
            }
            if hot > 0.3 && (js::i32(x) & 3) == 0 {
                p.glow(x, 0.0, 6.0, g[2], 0.3 * hot);
            }
            x += 1.0;
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, s, t) = (&self.c, &self.g, &self.s, self.t);
        for th in &self.list {
            let gr = self.grown(th);
            let k = self.sunk(th);
            if gr <= 0.0 || k >= 1.0 {
                continue;
            }
            thorn(p, th, th.h * gr, c, t - th.at < 0.035, k * th.h * 1.05);
            if t - th.at < 0.3 {
                p.glow(th.x, -th.h * 0.5 * gr, th.h * 0.6 + 6.0, g[2], 0.35 * (1.0 - (t - th.at) / 0.3));
            }
            // a collar of leaves round its foot
            let lk = clamp01((t - th.at - 0.04) / 0.18) * (1.0 - k);
            let lw = th.w * 0.5;
            if lk > 0.05 {
                for [sd, a0, sz] in [[-1.0, -2.5, 1.0], [1.0, -0.55, 0.9], [-1.0, -1.9, 0.7]] {
                    let la = a0 + sd * 0.25 * (1.0 - lk) + js::sin(t * 4.0 + th.x) * 0.06;
                    let l = (5.0 + th.w * 0.45) * sz * lk;
                    draw_leaf(p, th.x + sd * lw + js::cos(la) * l * 0.5, -1.0 + js::sin(la) * l * 0.5, l, 1.4 + th.w * 0.1 * sz, la, 0.35, &[g[0], g[1], g[2], g[3]], 1.0);
                }
            }
            p.glow(th.x, -2.0, th.w + 6.0, g[2], 0.18 * lk);
        }
        for ch in &self.chips {
            draw_rock(p, ch.x, ch.y, ch.s, ch.a, &ch.pts, s, js::min(1.0, ch.life / 0.25), false);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}

// front is drawn on only by the dust
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("dust") > 0.0 {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Back, Layer::Base, Layer::Light]
    }
}
