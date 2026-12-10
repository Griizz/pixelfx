// The pop (a white disc, a fast ring, sparks bursting, short arcs crawling the area as it dies away) follows
// Sprite Fusion's open-source lightning impact (https://www.spritefusion.com/pixel-art-vfx/lightning),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::stroke_arc;
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "EMP blast",
        desc: "A disc charge ticks, pops white, and a bubble of rolling scanlines swells out with arcs crawling its skin; it strobes, tears and shorts out into falling dead pixels.",
        tags: &["scifi", "emp", "pulse", "shockwave", "electric", "grenade", "glitch", "one-shot"],
        size: [152.0, 116.0],
        origin: [76.0, 84.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0d0820", "#1c1658", "#2d2aa0", "#3f55e8", "#5a8eff", "#9cc4ff", "#dceaff", "#ffffff"],
            "fringe": "#ff5ad8",
            "radius": 56,
            "tears": 2,
            "bolts": 7,
            "sparks": 60,
            "arcs": 1,
            "dead": 70,
            "seed": 33
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("arcs", Step::Num(0.1))],
        controls: &[
            Control { key: "radius", label: "Radius", group: "Bubble", help: "How far the bubble swells.", kind: ControlKind::Num { min: 24.0, max: 60.0, step: 1.0 } },
            Control { key: "tears", label: "Scanline tears", group: "Bubble", help: "Rows torn sideways across the bubble each frame.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "arcs", label: "Skin arcs", group: "Arcs", help: "How often arcs crawl over the bubble's skin.", kind: ControlKind::Num { min: 0.2, max: 3.0, step: 0.1 } },
            Control { key: "bolts", label: "Discharge bolts", group: "Pop", help: "Thick arcs in the star that bursts from the pop.", kind: ControlKind::Count { min: 2, max: 14 } },
            Control { key: "sparks", label: "Pop sparks", group: "Pop", help: "Sparks thrown out by the pop.", kind: ControlKind::Count { min: 0, max: 160 } },
            Control { key: "dead", label: "Dead pixels", group: "Short-out", help: "Pixels that fall away when the bubble shorts out.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Ramp of the charge, dark to white.", kind: ControlKind::Palette },
            Control { key: "fringe", label: "Fringe colour", group: "Colour", help: "Colour of the split edge round the bubble.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// the beats: it ticks, pops, the bubble swells and holds, strobes, breaks
const POP: f64 = 0.42;
const GROW: f64 = 0.32;
const STROBE: f64 = 1.25;
const BREAK: f64 = 1.58;

struct Arc {
    t: f64,
    pts: Vec<[f64; 2]>,
    life: f64,
}
struct Dead {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    s: f64,
    c: u32,
    ph: f64,
}

struct Emp {
    c: Vec<u32>,
    fringe: u32,
    rm: f64,
    seed: f64,
    r: Rng,
    ps: Particles,
    lights: Lights,
    arcs: Vec<Arc>,
    dead: Vec<Dead>,
    t: f64,
    popped: bool,
    broke: bool,
    next_arc: f64,
    star: Vec<Vec<[f64; 2]>>,
    star_at: f64,
    tears: f64,
    bolts: usize,
    sparks: usize,
    arc_rate: f64,
    n_dead: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
        haze: Some(c[5]),
        ..Default::default()
    });
    Box::new(Emp {
        c,
        fringe: o.color("fringe"),
        rm: o.num("radius"),
        seed: o.num("seed"),
        r,
        ps,
        lights: Lights::new(),
        arcs: Vec::new(),
        dead: Vec::new(),
        t: 0.0,
        popped: false,
        broke: false,
        next_arc: 0.0,
        star: Vec::new(),
        star_at: -1.0,
        tears: o.num("tears"),
        bolts: o.num("bolts") as usize,
        sparks: o.num("sparks") as usize,
        arc_rate: o.num("arcs"),
        n_dead: o.num("dead") as usize,
    })
}

impl Emp {
    fn radius(&self) -> f64 {
        let t = self.t;
        if t < POP {
            0.0
        } else {
            self.rm * (0.12 + 0.88 * ease::out_expo(clamp01((t - POP) / GROW))) * (1.0 + 0.04 * clamp01((t - POP - GROW) / 0.8))
        }
    }
    // which frames the bubble cuts out in while it fails
    fn off(&self) -> bool {
        let t = self.t;
        t > STROBE && t < BREAK && rand!(self.seed, (t * 30.0).floor()) < 0.2 + 0.5 * ((t - STROBE) / (BREAK - STROBE))
    }
    // the charge: a mote of light just off the floor, swelling, blinking faster, crackling
    fn charge(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if t >= POP {
            return;
        }
        let k = t / POP;
        let r = 1.0 + 3.2 * k * k;
        let tick = js::sin(TAU * (2.0 * t + 10.0 * t * t)) > 0.0;
        p.circle(0.0, -7.0, r + 1.0, c[4], 1.0);
        p.circle(0.0, -7.0, r, if tick { WHITE } else { c[6] }, 1.0);
        let f = (t * 30.0).floor();
        let rr = Rng::new(self.seed * 97.0 + f);
        let mut i = 0.0;
        while i < 1.0 + (k * 3.0).floor() {
            let a = rr.range(0.0, TAU);
            let l = r + 2.0 + rr.range(2.0, 6.0) * k;
            let path = bolt(&rr, js::cos(a) * r, -7.0 + js::sin(a) * r, js::cos(a) * l, -7.0 + js::sin(a) * l, 0.4, 2.0);
            stroke_arc(p, &path, &[c[2], c[5], c[4]], 0.7, 0.5);
            i += 1.0;
        }
        p.glow(0.0, -7.0, 8.0 + 16.0 * k, c[4], 0.4 + 0.5 * k * (if tick { 1.0 } else { 0.6 }));
    }
    // the bubble: thin glass, brighter toward its rim, interference lines rolling down it, tears across it
    fn bubble(&self, p: &mut Painter, near: bool) {
        let (t, c, seed, ff) = (self.t, &self.c, self.seed, self.fringe);
        let r = self.radius();
        if r <= 1.0 || t >= BREAK || self.off() {
            return;
        }
        let age = t - POP;
        let slot = (t * 30.0).floor();
        let roll = age * 40.0;
        let ry = r * 0.16;
        // the tears: a few rows this frame shifted sideways and burning bright (a Map: a later row replaces an earlier)
        let mut tears: Vec<(f64, f64)> = Vec::new();
        let mut i = 0.0;
        while i < self.tears + if t > STROBE { 4.0 } else { 0.0 } {
            let key = (-rand!(seed, slot, i) * r).floor();
            let val = (if rand!(seed, slot, i, 1) < 0.5 { -1.0 } else { 1.0 }) * (2.0 + (rand!(seed, slot, i, 2) * 4.0).floor());
            if let Some(e) = tears.iter_mut().find(|e| e.0 == key) {
                e.1 = val;
            } else {
                tears.push((key, val));
            }
            i += 1.0;
        }
        let mut y = (-r).floor();
        while y <= ry.ceil() {
            let shift = tears.iter().find(|e| e.0 == y).map_or(0.0, |e| e.1);
            let mut x = (-r).floor();
            while x <= r.ceil() {
                let sx = x - shift;
                let d = js::hypot(sx + 0.5, if y < 0.0 { y + 0.5 } else { 0.0 }) / r;
                // a split edge just outside the rim, as if the signal's colors had slipped
                if d > 1.0 {
                    if near && y < 0.0 && d < 1.0 + 1.4 / r && (x + y) % 2.0 == 0.0 {
                        p.px(x, y, ff);
                    }
                    x += 1.0;
                    continue;
                }
                // the dome above the floor, the floor disc below it only as its rim
                if y >= 0.0 {
                    let e = js::hypot((sx + 0.5) / r, (y + 0.5) / ry);
                    if !(e > 1.0 || e < 0.92 || (y > 0.0) != near) {
                        p.px(x, y, if e > 0.97 { c[6] } else { c[4] });
                    }
                    x += 1.0;
                    continue;
                }
                if !near {
                    x += 1.0;
                    continue;
                }
                let rim = js::pow(d, 6.0);
                let line = (((y - roll) % 4.0) + 4.0) % 4.0 < 1.0;
                let band = (((y - roll * 0.5) % 22.0) + 22.0) % 22.0 < 4.0;
                if d > 0.965 {
                    p.px(x, y, if shift != 0.0 || (-y > r * 0.55 && sx < 0.0) { WHITE } else { c[6] });
                } else if d > 0.93 {
                    p.px(x, y, c[4]);
                } else if shift != 0.0 {
                    p.px(x, y, if sx.abs() > r * 0.8 { ff } else if (js::i32(x) & 1) != 0 { c[6] } else { c[5] });
                } else {
                    p.blend(
                        x + 0.5,
                        y + 0.5,
                        if line && band {
                            c[6]
                        } else if line {
                            c[5]
                        } else if band {
                            c[4]
                        } else {
                            c[3]
                        },
                        0.06 + 0.42 * rim + (if line { 0.14 + 0.24 * rim } else { 0.0 }) + (if band { 0.16 } else { 0.0 }),
                    );
                }
                x += 1.0;
            }
            if shift != 0.0 && near {
                p.glow_line(-r, y, r, y, 4.0, c[5], 0.3);
            }
            y += 1.0;
        }
        if near {
            let mut a = 0.15;
            while a < PI - 0.1 {
                p.glow(js::cos(a) * r, -js::sin(a) * r, 8.0, c[4], 0.12);
                a += 0.35;
            }
            // junk blocks flicker on inside it
            for i in 0..3 {
                let i = i as f64;
                let k = rand!(seed, slot, i, 7);
                if k > 0.5 {
                    continue;
                }
                let a = rand!(seed, slot, i, 8) * PI;
                let d = rand!(seed, slot, i, 9) * r * 0.85;
                let bx = js::round(js::cos(a) * d);
                let by = js::round(-js::sin(a) * d);
                p.rect(bx, by, 2.0 + (k * 8.0).floor(), 1.0 + (k * 4.0).floor(), if k < 0.2 { WHITE } else { c[5] }, 1.0);
            }
        }
    }
}

impl Sim for Emp {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (r, c, seed) = (&self.r, &self.c, self.seed);
        // charging: energy streaks in to the puck
        if t < POP - 0.05 && r.chance(0.6) {
            let a = r.range(-PI, 0.0);
            let d = r.range(16.0, 40.0);
            let tt = r.range(0.14, 0.22);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, js::cos(a) * d, -5.0 + js::sin(a) * d * 0.7, -js::cos(a) * v, -js::sin(a) * v * 0.7, tt, col, 1.0, 0.0, 0);
        }
        // the discharge: a star of thick arcs out of the pop, jittering each frame as it shrinks
        let sa = t - POP;
        let sf = (t * 30.0).floor();
        if (0.0..0.26).contains(&sa) && sf != self.star_at {
            self.star_at = sf;
            let len = if sa < 0.05 { ease::out_back_s(sa / 0.05, 2.0) } else { 1.0 - (sa - 0.05) / 0.26 };
            self.star.clear();
            for i in 0..self.bolts {
                let fi = i as f64;
                let a = -PI + (fi / (self.bolts as f64 - 1.0)) * PI + rand!(seed, fi, 3) * 0.3 - 0.15 + r.range(-0.1, 0.1);
                let l = (20.0 + 16.0 * rand!(seed, fi, 5)) * js::max(0.15, len);
                self.star.push(bolt(r, 0.0, -7.0, js::cos(a) * l, js::min(-1.0, -7.0 + js::sin(a) * l), 0.28, 4.0));
            }
        }
        if sa >= 0.26 {
            self.star.clear();
        }
        if t >= POP && !self.popped {
            self.popped = true;
            for _ in 0..16 {
                let a = r.range(-PI, 0.0);
                let sp = r.range(50.0, 150.0);
                let life = r.range(0.3, 0.6);
                let col = r.pick(&[WHITE, c[6], c[5]]);
                self.ps.spawn(P::MOTE, 0.0, -7.0, js::cos(a) * sp, js::sin(a) * sp, life, col, 0.8, 0.0, 0);
            }
            self.lights.add(0.0, -20.0, 72.0, c[4], 0.9, 0.5);
            self.lights.add(0.0, -7.0, 30.0, WHITE, 0.9, 0.12);
            for _ in 0..self.sparks {
                let a = r.range(-PI, 0.0);
                let sp = r.range(90.0, 220.0);
                let life = r.range(0.2, 0.6);
                self.ps.spawn(P::SPARK, 0.0, -7.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..6 {
                let x = r.range(-3.0, 3.0);
                let vx = r.range(-12.0, 12.0);
                let vy = -r.range(10.0, 24.0);
                let life = r.range(1.0, 1.6);
                let sz = r.range(2.5, 4.0);
                let dl = r.range(0.05, 0.3);
                self.ps.spawn(P::SMOKE, x, -4.0, vx, vy, life, hex("#3c3a52"), sz, dl, 0);
            }
        }
        // arcs crawl over the bubble's skin, faster as it fails
        if self.popped && !self.broke && t >= self.next_arc {
            self.next_arc = t + (if t > STROBE { r.range(0.02, 0.05) } else { r.range(0.05, 0.11) }) / self.arc_rate;
            let rad = self.radius();
            let a0 = r.range(0.1, PI - 0.1);
            let a1 = a0 + r.sign() * r.range(0.25, 0.6);
            let rr = rad * r.range(0.92, 1.0);
            let pts = bolt(r, js::cos(a0) * rr, -js::sin(a0) * rr, js::cos(a1) * rr, -js::max(0.05, js::sin(a1)) * rr, 0.3, 4.0);
            let life = r.range(0.05, 0.1);
            self.arcs.push(Arc { t, pts, life });
            if r.chance(0.35) {
                let vx = r.range(-80.0, 80.0);
                let vy = r.range(-90.0, 10.0);
                let life = r.range(0.15, 0.3);
                self.ps.spawn(P::SPARK, js::cos(a1) * rr, -js::max(0.05, js::sin(a1)) * rr, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if t >= BREAK && !self.broke {
            self.broke = true;
            // it shorts out: the skin bursts into dead pixels, a last crackle, the charge smokes
            let rad = self.radius();
            self.lights.add(0.0, -rad * 0.4, rad * 1.3, c[5], 0.8, 0.3);
            for _ in 0..self.n_dead {
                let a = r.range(0.05, PI - 0.05);
                let d = rad * r.range(0.6, 1.0);
                let vx = js::cos(a) * r.range(5.0, 25.0);
                let vy = -r.range(0.0, 20.0);
                let life = r.range(0.4, 1.0);
                let s = if r.chance(0.3) { 2.0 } else { 1.0 };
                let col = r.pick(&[WHITE, c[6], c[5], c[4]]);
                let ph = r.range(0.0, 9.0);
                self.dead.push(Dead { x: js::cos(a) * d, y: -js::sin(a) * d, vx, vy, life, s, c: col, ph });
            }
            for _ in 0..6 {
                let a0 = r.range(0.1, PI - 0.1);
                let a1 = a0 + r.range(-0.5, 0.5);
                let pts = bolt(r, js::cos(a0) * rad, -js::sin(a0) * rad, js::cos(a1) * rad * 0.6, -js::max(0.05, js::sin(a1)) * rad * 0.6, 0.35, 4.0);
                self.arcs.push(Arc { t, pts, life: 0.1 });
            }
            for _ in 0..8 {
                let x = r.range(-3.0, 3.0);
                let vx = r.range(-6.0, 6.0);
                let vy = -r.range(8.0, 18.0);
                let life = r.range(0.8, 1.2);
                let sz = r.range(2.0, 3.4);
                let dl = r.range(0.0, 0.35);
                self.ps.spawn(P::SMOKE, x, -4.0, vx, vy, life, hex("#2f2c3c"), sz, dl, 0);
            }
        }
        // the dead charge fizzes now and then
        if self.broke && t < DUR - 0.8 && r.chance(0.05) {
            let x = r.range(-3.0, 3.0);
            let vx = r.range(-60.0, 60.0);
            let vy = -r.range(40.0, 120.0);
            let life = r.range(0.15, 0.3);
            self.ps.spawn(P::SPARK, x, -3.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
        }
        let mut i = self.arcs.len();
        while i > 0 {
            i -= 1;
            if t - self.arcs[i].t > self.arcs[i].life {
                self.arcs.remove(i);
            }
        }
        let mut i = self.dead.len();
        while i > 0 {
            i -= 1;
            self.dead[i].life -= dt;
            if self.dead[i].life <= 0.0 {
                self.dead.remove(i);
                continue;
            }
            let d = &mut self.dead[i];
            d.vy += 60.0 * dt;
            d.x += d.vx * dt;
            d.y = js::min(-1.0, d.y + d.vy * dt);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.bubble(p, false);
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        self.charge(p);
        self.bubble(p, true);
        // the pop: a white disc, a ring racing out ahead of the bubble, a flare
        let a = t - POP;
        if (0.0..0.06).contains(&a) {
            p.circle(0.0, -7.0, 12.0 * (1.0 - a / 0.06) + 3.0, c[6], 1.0);
            p.circle(0.0, -7.0, 9.0 * (1.0 - a / 0.06) + 1.0, WHITE, 1.0);
        }
        if (0.0..0.4).contains(&a) {
            let k = a / 0.4;
            let rr = 6.0 + (self.rm + 14.0) * ease::out_cubic(k);
            band(p, 0.0, 0.0, rr, 0.16, js::max(1.0, 3.0 * (1.0 - k)), 1.2 - k, &[c[3], c[5], c[6], WHITE], |_| true, k < 0.3);
        }
        if (0.0..0.16).contains(&a) {
            sparkle(p, 0.0, -7.0, 10.0 * (1.0 - a / 0.16), c[6], c[5], 0.6);
        }
        for b in &self.star {
            stroke_arc(p, b, &[c[3], c[6], c[5]], 1.0 - (t - POP) / 0.3, 1.3);
        }
        for ar in &self.arcs {
            stroke_arc(p, &ar.pts, &[c[2], c[5], c[4]], 1.0 - (t - ar.t) / (ar.life + 0.03), 0.8);
        }
        // dead pixels: drifting down, blinking, going out
        for d in &self.dead {
            if js::sin(t * 40.0 + d.ph) < -0.3 && d.life < 0.6 {
                continue;
            }
            p.rect(d.x, d.y, d.s, d.s, if d.life > 0.5 { d.c } else { c[3] }, 1.0);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
