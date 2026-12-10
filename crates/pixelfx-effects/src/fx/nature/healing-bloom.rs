// The healing light (a soft column of glow, a lit ring on the floor, motes and bevelled crosses drifting up and
// glinting) is adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::draw_leaf;
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.3;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Healing bloom",
        desc: "A sprout pushes up and unfurls, a bud swells and opens round a glowing golden heart in a flare of healing light; its petals lift away one by one as motes.",
        tags: &["nature", "heal", "flower", "plant", "buff", "ground", "one-shot"],
        size: [124.0, 120.0],
        origin: [62.0, 108.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0c1a10", "#173a1a", "#24582a", "#357a34", "#52a03e", "#86c84e", "#c4ec7a", "#f4ffd0"],
            "petal": ["#4a1a3a", "#a8406e", "#ec8ab0", "#ffd8e8"],
            "heart": ["#a8641a", "#f0b42e", "#ffe680", "#fffbe0"],
            "height": 36,
            "petals": 6,
            "burst": 16,
            "crosses": 0.13,
            "motes": 0.35,
            "glow": 1,
            "seed": 4
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("crosses", Step::Num(0.01)), ("motes", Step::Num(0.01)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Stem height", group: "Plant", help: "How tall the stem grows.", kind: ControlKind::Num { min: 20.0, max: 56.0, step: 1.0 } },
            Control { key: "petals", label: "Petals", group: "Plant", help: "Petals round the heart, each lifting away in turn.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "petal", label: "Petal colours", group: "Plant", help: "Ramp of the petals.", kind: ControlKind::Palette },
            Control { key: "heart", label: "Heart colours", group: "Plant", help: "Ramp of the glowing golden heart.", kind: ControlKind::Palette },
            Control { key: "burst", label: "Opening burst", group: "Healing light", help: "Motes thrown out when the bud opens.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "crosses", label: "Light crosses", group: "Healing light", help: "How often crosses of light drift up.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.01 } },
            Control { key: "motes", label: "Drifting motes", group: "Healing light", help: "How often motes of light drift up.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.01 } },
            Control { key: "glow", label: "Glow", group: "Healing light", help: "Strength of the healing glow and light column.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "palette", label: "Leaf colours", group: "Colour", help: "Ramp of the stem, leaves and light, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const STEM: f64 = 0.42;
const BUD: f64 = 0.75;
const OPEN: f64 = 1.05;
const LIFT: f64 = 1.7;
const WILT: f64 = 2.4;

// a bevelled cross of light
#[allow(clippy::too_many_arguments)]
fn cross(p: &mut Painter, x: f64, y: f64, l: f64, c: &[u32], a: f64, glint: bool) {
    let xx = js::round(x);
    let yy = js::round(y);
    let ins = |dx: f64, dy: f64| (dx == 0.0 && dy.abs() <= l) || (dy == 0.0 && dx.abs() <= l);
    let mut dy = -l - 1.0;
    while dy <= l + 1.0 {
        let mut dx = -l - 1.0;
        while dx <= l + 1.0 {
            if ins(dx, dy) {
                p.dot(xx + dx, yy + dy, if glint && dx == 0.0 && dy == 0.0 { WHITE } else if dy < 0.0 || dx < 0.0 { c[6] } else { c[5] }, a);
            } else if l > 1.0 && (ins(dx - 1.0, dy) || ins(dx + 1.0, dy) || ins(dx, dy - 1.0) || ins(dx, dy + 1.0)) {
                p.dot(xx + dx, yy + dy, c[2], a * 0.8);
            }
            dx += 1.0;
        }
        dy += 1.0;
    }
    p.glow(x, y, 5.0 + l * 2.0, c[6], 0.35 * a);
}

struct Petal {
    az: f64,
    gone: bool,
    at: f64,
}
struct Flying {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    fl: f64,
    vf: f64,
    life: f64,
}
struct Glyph {
    x: f64,
    y: f64,
    t0: f64,
    life: f64,
    l: f64,
    seed: f64,
}

struct HealingBloom {
    c: Vec<u32>,
    pt: Vec<u32>,
    ht: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    flying: Vec<Flying>,
    glyphs: Vec<Glyph>,
    petals: Vec<Petal>,
    t: f64,
    popped: bool,
    sprouted: bool,
    h: f64,
    burst: usize,
    crosses: f64,
    motes: f64,
    light: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let pt = fit(&o.ramp("petal"), 4);
    let ht = fit(&o.ramp("heart"), 4);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![ht[3], ht[2], ht[1], ht[0]]), ..Default::default() });
    let n_petals = o.num("petals") as usize;
    let petals = (0..n_petals)
        .map(|i| {
            let i = i as f64;
            Petal { az: (i / n_petals as f64) * TAU + 0.3, gone: false, at: LIFT + ((i * 0.37) % 1.0) * 0.55 }
        })
        .collect();
    Box::new(HealingBloom { c, pt, ht, r, ps, lights: Lights::new(), flying: Vec::new(), glyphs: Vec::new(), petals, t: 0.0, popped: false, sprouted: false, h: o.num("height"), burst: o.num("burst") as usize, crosses: o.num("crosses"), motes: o.num("motes"), light: o.num("glow") })
}

impl HealingBloom {
    fn grow(&self) -> f64 {
        let t = self.t;
        ease::out_cubic(clamp01(t / STEM)) * (1.0 - ease::in_cubic(clamp01((t - WILT) / 0.6)))
    }
    fn sway(&self) -> f64 {
        let t = self.t;
        js::sin(t * 2.6) * 1.4 * smooth(0.2, 0.6, t)
    }
    // the stem's points, base to tip: a gentle S that sways
    fn stem(&self) -> Vec<[f64; 2]> {
        let g = self.grow();
        let mut pts = Vec::new();
        for i in 0..=12 {
            let s = i as f64 / 12.0;
            pts.push([js::sin(s * 3.2) * 2.2 * s + self.sway() * s * s, (1.0 - g) * self.h * 1.1 - s * self.h]);
        }
        pts
    }
    fn open(&self) -> f64 {
        ease::out_back_s(clamp01((self.t - BUD) / (OPEN - BUD)), 1.4)
    }
    // a petal: from closed round the bud to splayed open round the heart, foreshortened by where it points
    fn petal(&self, p: &mut Painter, q: &Petal, top: [f64; 2]) {
        let pt = &self.pt;
        let op = self.open();
        let e = lerp(0.15, PI / 2.0 - 0.2, op);
        let dx = js::sin(e) * js::cos(q.az);
        let dz = js::sin(e) * js::sin(q.az);
        let dy = -js::cos(e);
        let l = lerp(8.0, 12.0, op);
        let len = l * js::hypot(dx, dy);
        let ang = js::atan2(dy, dx);
        let back = dz < 0.0;
        let cy = top[1] - 3.0;
        if len < 1.5 {
            return;
        }
        let pal = if back { [pt[0], pt[0], pt[1], pt[2]] } else { [pt[0], pt[1], pt[2], pt[3]] };
        draw_leaf(p, top[0] + dx * l * 0.5, cy + dy * l * 0.5, len + 1.0, 3.0 + (1.0 - dz.abs()) * 0.8, ang, if back { 0.9 } else { 0.2 }, &pal, 1.0);
    }
}

impl Sim for HealingBloom {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, pt, ht, r) = (self.c.clone(), self.pt.clone(), self.ht.clone(), self.r.clone());
        let f = js::min(1.0, dt * 120.0);
        let top = self.stem()[12];
        if !self.sprouted {
            self.sprouted = true;
            for _ in 0..8 {
                let x = r.range(-3.0, 3.0);
                let vx = r.range(-40.0, 40.0);
                let vy = -r.range(40.0, 100.0);
                let life = r.range(0.5, 0.8);
                let col = r.pick(&[c[2], c[3]]);
                self.ps.spawn(P::GRIT, x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
            }
            for _ in 0..3 {
                let x = r.range(-3.0, 3.0);
                let vx = r.sign() * r.range(10.0, 30.0);
                let vy = -r.range(4.0, 10.0);
                let life = r.range(0.4, 0.6);
                let size = r.range(1.5, 2.5);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, c[3], size, 0.0, 0);
            }
        }
        // the bud draws light in as it swells
        if t > STEM && t < BUD && r.chance(0.3 * f) {
            let a = r.range(0.0, TAU);
            let d = r.range(14.0, 26.0);
            let x = top[0] + js::cos(a) * d;
            let y = top[1] - 3.0 + js::sin(a) * d * 0.8;
            let life = r.range(0.18, 0.26);
            let col = if r.chance(0.5) { ht[2] } else { c[6] };
            self.ps.spawn(P::STREAK, x, y, (top[0] - x) * 3.4, (top[1] - 3.0 - y) * 3.4, life, col, 1.0, 0.0, 0);
        }
        if !self.popped && t >= OPEN - 0.12 {
            self.popped = true;
            self.lights.add(top[0], top[1] - 3.0, 22.0, WHITE, 0.45, 0.08);
            self.lights.add(top[0], top[1] - 3.0, 70.0, ht[2], 0.5, 0.8);
            for _ in 0..self.burst {
                let a = r.range(0.0, TAU);
                let sp = r.range(40.0, 120.0);
                let life = r.range(0.4, 0.8);
                let col = if r.chance(0.5) { ht[3] } else { c[7] };
                self.ps.spawn(P::MOTE, top[0], top[1] - 3.0, js::cos(a) * sp, js::sin(a) * sp - 20.0, life, col, 0.7, 0.0, 0);
            }
            for _ in 0..5 {
                let x = top[0] + r.range(-10.0, 10.0);
                let y = top[1] - r.range(0.0, 14.0);
                let life = r.range(0.3, 0.6);
                let size = r.range(1.0, 2.4);
                let delay = r.range(0.0, 0.3);
                self.ps.spawn(P::STAR, x, y, 0.0, -6.0, life, ht[3], size, delay, 0);
            }
        }
        // while it blooms: crosses and motes of light drift up round it
        if t > OPEN && t < WILT && r.chance(self.crosses * f) {
            let x = r.range(-22.0, 22.0);
            let y = -r.range(2.0, 36.0);
            let life = js::min(r.range(0.7, 1.1), DUR - 0.05 - t);
            let l = if r.chance(0.35) { 3.0 } else { 2.0 };
            let seed = r.next() * 9.0;
            self.glyphs.push(Glyph { x, y, t0: t, life, l, seed });
        }
        if t > OPEN - 0.1 && t < WILT && r.chance(self.motes * f) {
            let x = r.range(-20.0, 20.0);
            let y = -r.range(0.0, 8.0);
            let vx = r.range(-6.0, 6.0);
            let vy = -r.range(25.0, 55.0);
            let life = js::min(r.range(0.6, 1.1), DUR - 0.05 - t);
            let col = if r.chance(0.6) { c[6] } else { ht[2] };
            let size = if r.chance(0.3) { 2.0 } else { 1.0 };
            self.ps.spawn(P::EMBER, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        self.glyphs.retain(|g| !(t - g.t0 > g.life));
        // petals let go one by one and lift away, turning, until they twinkle out
        for q in self.petals.iter_mut() {
            if !q.gone && t >= q.at {
                q.gone = true;
                let e = PI / 2.0 - 0.15;
                let dx = js::sin(e) * js::cos(q.az);
                let l = 10.0;
                let vx = dx * 30.0 + r.range(-10.0, 10.0);
                let vy = -r.range(25.0, 45.0);
                let va = r.range(-5.0, 5.0);
                let vf = r.range(5.0, 9.0);
                let life = js::min(r.range(0.75, 1.0), DUR - 0.45 - t);
                self.flying.push(Flying { x: top[0] + dx * l * 0.6, y: top[1] - 3.0 - js::cos(e) * l * 0.6, vx, vy, a: js::atan2(-js::cos(e), dx), va, fl: 0.0, vf, life });
            }
        }
        let mut i = self.flying.len();
        while i > 0 {
            i -= 1;
            let q = &mut self.flying[i];
            q.life -= dt;
            if q.life <= 0.0 {
                let (x, y) = (q.x, q.y);
                self.ps.spawn(P::STAR, x, y, 0.0, -8.0, js::min(0.35, DUR - 0.05 - t), pt[3], 1.8, 0.0, 0);
                self.flying.remove(i);
                continue;
            }
            q.vx -= q.vx * 1.5 * dt;
            q.vy -= q.vy * 0.8 * dt + 10.0 * dt;
            q.x += q.vx * dt + js::sin(q.fl) * 12.0 * dt;
            q.y += q.vy * dt;
            q.a += q.va * dt;
            q.fl += q.vf * dt;
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, ht, t) = (&self.c, &self.ht, self.t);
        let bloom = smooth(OPEN - 0.15, OPEN + 0.2, t) * (1.0 - smooth(WILT - 0.2, WILT + 0.5, t));
        let top = self.stem()[12];
        // a column of soft healing light, and a lit ring on the floor that blooms out as it opens
        let mut h = 0.0;
        while h < 70.0 {
            p.glow(0.0, -h, 22.0, c[5], 0.12 * bloom * (1.0 - h / 80.0) * self.light);
            h += 7.0;
        }
        let k = clamp01((t - OPEN + 0.12) / 0.6);
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, 6.0 + 30.0 * ease::out_cubic(k), 0.18, js::max(1.0, 3.0 * (1.0 - k)), 1.1 - k, &[c[3], c[5], ht[2], ht[3]], |g| js::sin(g) < 0.0, false);
        }
        let fw = 6.0 + 16.0 * smooth(0.0, 0.8, t);
        let mut x = (-fw).floor();
        while x <= fw {
            let u = x.abs() / fw;
            let a = (1.0 - u).sqrt() * smooth(0.0, 0.4, t) * (1.0 - smooth(WILT, WILT + 0.6, t));
            p.dot(x, 0.0, if u < 0.3 { c[6] } else if u < 0.65 { c[5] } else { c[4] }, a);
            if x % 5.0 == 0.0 {
                p.glow(x, 0.0, 8.0, c[5], 0.2 * a * (1.0 - u));
            }
            x += 1.0;
        }
        // the far petals sit behind the heart
        p.on(Layer::Base);
        if t > BUD - 0.05 {
            for q in &self.petals {
                if js::sin(q.az) < 0.0 && !q.gone {
                    self.petal(p, q, top);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, pt, ht, t) = (&self.c, &self.pt, &self.ht, self.t);
        let pts = self.stem();
        let top = pts[12];
        let g = self.grow();
        if g > 0.02 {
            // the stem: a 2 px shoot, lit down its left side
            for i in 1..pts.len() {
                let [x0, y0] = pts[i - 1];
                let [x1, y1] = pts[i];
                if y1 > 0.0 {
                    continue;
                }
                p.line(x0, y0, x1, y1, c[5], 1.0);
                p.line(x0 + 1.0, y0, x1 + 1.0, y1, c[3], 1.0);
            }
            // leaves unfurl off it
            for (i, sd, d) in [(4usize, -1.0, 0.1), (7, 1.0, 0.22)] {
                let lk = ease::out_back_s(clamp01((t - d - 0.12) / 0.3), 1.6) * (1.0 - smooth(WILT, WILT + 0.5, t) * 0.4);
                let [x, y] = pts[i];
                if lk <= 0.0 || y > -1.0 {
                    continue;
                }
                let la = if sd < 0.0 { -2.6 + 0.4 * (1.0 - lk) } else { -0.55 - 0.4 * (1.0 - lk) };
                draw_leaf(p, x + js::cos(la) * 6.0 * lk, y + js::sin(la) * 6.0 * lk, 12.0 * lk, 3.4, la, 0.25, &[c[1], c[3], c[5], c[6]], 1.0);
            }
            // the bud, then the heart once it opens
            if t > STEM - 0.1 && t < OPEN - 0.1 {
                let b = clamp01((t - STEM + 0.1) / (BUD - STEM));
                let w = 2.0 + 2.5 * b;
                let h = 3.5 + 5.0 * b;
                let (p0, p1, p2) = (pt[0], pt[1], pt[2]);
                p.ellipse(top[0], top[1] - h * 0.6, w, h, |d: f64, a: f64| if js::cos(a) < -0.2 { p2 } else if d > 0.7 { p0 } else { p1 }, 1.0);
                p.glow(top[0], top[1] - h * 0.6, 8.0 + 8.0 * b, ht[2], 0.25 * b);
            }
        }
        for q in &self.petals {
            if js::sin(q.az) >= 0.0 && !q.gone && t > BUD - 0.05 {
                self.petal(p, q, top);
            }
        }
        if t > OPEN - 0.12 && t < WILT + 0.3 {
            let pulse = 0.85 + 0.15 * js::sin(t * 9.0);
            let k = 1.0 - smooth(WILT - 0.3, WILT + 0.3, t);
            let cy = top[1] - 4.0;
            p.circle(top[0], cy, 3.3 * k, ht[1], 1.0);
            p.circle(top[0] - 0.5, cy - 0.5, 2.2 * k, ht[2], 1.0);
            p.px(top[0] - 1.0, cy - 1.0, ht[3]);
            p.glow(top[0], cy, 16.0 * pulse, ht[2], 0.5 * k * self.light);
            p.glow(top[0], cy, 34.0, c[5], 0.2 * k * self.light);
        }
        let e = t - OPEN + 0.12;
        if e > 0.0 && e < 0.16 {
            sparkle(p, top[0], top[1] - 3.0, 10.0 * (1.0 - e / 0.16), ht[3], ht[2], 0.6);
        }
        for q in &self.flying {
            draw_leaf(p, q.x, q.y, 6.0, 2.2, q.a, q.fl, &[pt[0], pt[1], pt[2], pt[3]], js::min(1.0, q.life / 0.3));
        }
        for q in &self.glyphs {
            let k = (t - q.t0) / q.life;
            cross(p, q.x + js::sin(k * 5.0 + q.seed) * 2.0, q.y - k * 24.0, q.l, c, js::sin(PI * k), js::sin(k * 14.0 + q.seed) > 0.8);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
