// The fire puffs, sparks and embers are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cull, draft, draw_ps, fade_edges, fire_ramp, glow_dome, haze, pool, Column, ColumnOpts, DraftOpts, Plume, PlumeOpts, PlumeShape};
use pixelfx::core::js;
use pixelfx::core::*;

const SIZE: [f64; 2] = [400.0, 320.0];
const ORIGIN: [f64; 2] = [200.0, 284.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Nuke",
        desc: "A blinding white frame, then a fireball lifts on a thin stem into a wide rolling cap that glows from inside; a white skirt flashes and a dust surge sweeps the floor.",
        tags: &["explosion", "nuke", "mushroom", "cloud", "big", "ground", "one-shot"],
        size: SIZE,
        origin: ORIGIN,
        duration: 9.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"], "dust": "#8a7466", "cap": 50, "stem": 84, "veil": 72, "skirt": 110, "fire": 26, "sparks": 90, "embers": 50, "surge": 120, "grit": 40, "seed": 5 }"##,
        controls: &[
            Control { key: "cap", label: "Cap puffs", group: "Cloud", help: "Puffs that roll in the mushroom cap.", kind: ControlKind::Count { min: 20, max: 90 } },
            Control { key: "stem", label: "Stem puffs", group: "Cloud", help: "Puffs feeding the thin stem.", kind: ControlKind::Count { min: 20, max: 160 } },
            Control { key: "veil", label: "Veil puffs", group: "Cloud", help: "Condensation veil arching over the cap.", kind: ControlKind::Count { min: 0, max: 140 } },
            Control { key: "skirt", label: "Skirt puffs", group: "Cloud", help: "Condensation bell flaring round the stem.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "fire", label: "Fire puffs", group: "Blast", help: "Fire puffs in the first fireball.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "sparks", label: "Spark count", group: "Sparks", help: "Sparks thrown out by the blast.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "embers", label: "Ember count", group: "Sparks", help: "Glowing embers that rise and drift.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "surge", label: "Dust surge", group: "Debris", help: "Dust racing out along the floor.", kind: ControlKind::Count { min: 30, max: 240 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Grit thrown up in a fan.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "dust", label: "Dust colour", group: "Colour", help: "Colour of the dust and stem.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const FLASH: f64 = 0.05;
const LIFT: f64 = 0.07;
const SKIRT: [f64; 2] = [0.55, 1.75];
const W: f64 = SIZE[0];
const H: f64 = SIZE[1];
const OX: f64 = ORIGIN[0];
const OY: f64 = ORIGIN[1];
const X0: f64 = -OX + 3.0;
const X1: f64 = W - OX - 3.0;
const Y0: f64 = -OY + 3.0;
const Y1: f64 = H - OY - 3.0;

struct Veil {
    a: f64,
    s: f64,
    w: f64,
    e: f64,
    dx: f64,
    dy: f64,
}
struct Skirt {
    ph: f64,
    v: f64,
    s: f64,
    w: f64,
    e: f64,
    dx: f64,
    dy: f64,
}

struct Nuke {
    f: Vec<u32>,
    fr: Vec<u32>,
    cap: Vec<u32>,
    dust: u32,
    dusts: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    plume: Plume,
    column: Column,
    veil: Vec<Veil>,
    skirt: Vec<Skirt>,
    t: f64,
    boomed: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let fr = fire_ramp(&f);
    let r = Rng::new(o.num("seed"));
    let dust = o.color("dust");
    let dusts = vec![mix(dust, WHITE, 0.22), dust, mix(dust, hex("#3a3040"), 0.35), mix(dust, hex("#2a2330"), 0.6), mix(dust, hex("#1c1720"), 0.8)];
    // the cap's smoke: a lit crescent, two mid tones, a dark underside, the darkest hollow
    let cap = ramp(&["#a0918c", "#7c6f6e", "#5f5458", "#40373f", "#271f27"]);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    // a wide, flat cap rolling like a torus: lobes go up the middle, out over the top and curl under at the rim
    let plume = Plume::new(
        r.clone(),
        PlumeOpts {
            x: 0.0,
            y: -26.0,
            rise: 152.0,
            tau: 1.7,
            drift: 3.0,
            tube: [14.0, 26.0],
            ring: [4.0, 46.0],
            grow: 1.6,
            n: o.num("cap"),
            size: [9.5, 14.5],
            swell: 0.45,
            spin: 2.4,
            spin_tau: 2.4,
            heat: 1.25,
            cool: 0.42,
            under: 0.6,
            tilt: 0.16,
            squash: 0.48,
            fade: [6.0, 8.3],
            spread: 26.0,
            style: 1.0,
            inner: true,
            hollow: true,
            fray: Some([4.0, 1.6, 6.4]),
            ..PlumeOpts::DEFAULT
        },
    );
    // a thin stem that keeps feeding the cap, then breaks up from the bottom
    let column = Column::new(r.clone(), ColumnOpts { w: 3.5, foot: 22.0, speed: 125.0, size: [5.5, 7.0], n: o.num("stem"), sway: 1.4, style: 1.0, ..ColumnOpts::DEFAULT });
    // the condensation skirt: a veil arching over the cap and a bell flaring round the stem
    let n_veil = o.num("veil") as i64;
    let veil = (0..n_veil)
        .map(|i| {
            let a = -PI * ((i as f64 + r.range(0.2, 0.8)) / n_veil as f64);
            let s = r.range(6.0, 10.0);
            let w = r.range(0.97, 1.06);
            let e = r.range(0.6, 1.3);
            let dx = r.range(-1.0, 1.0);
            let dy = r.range(-1.0, 0.2);
            Veil { a, s, w, e, dx, dy }
        })
        .collect();
    let skirt = (0..o.num("skirt") as i64)
        .map(|_| {
            let ph = r.range(0.0, TAU);
            let v = r.range(0.0, 1.0);
            let s = r.range(5.0, 9.0);
            let w = r.range(0.9, 1.06);
            let e = r.range(0.6, 1.3);
            let dx = r.range(-1.0, 1.0);
            let dy = r.range(-1.0, 0.4);
            Skirt { ph, v, s, w, e, dx, dy }
        })
        .collect();
    Box::new(Nuke { f, fr, cap, dust, dusts, r, ps, lights: Lights::new(), plume, column, veil, skirt, t: 0.0, boomed: false })
}

impl Nuke {
    fn top(&self) -> f64 {
        let s = self.plume.shape();
        s.y + s.tube * 0.3
    }
    fn boom(&mut self, o: &Opts) {
        let n = |k: &str| o.num(k) as i64;
        let (r, f, dust) = (&self.r, &self.f, self.dust);
        let ps = &mut self.ps;
        self.lights.add(0.0, -60.0, 150.0, f[4], 0.7, 1.6);
        // the fireball's first fire, sparks and embers
        for _ in 0..n("fire") {
            let a = r.range(-PI, 0.0);
            let d = r.range(4.0, 22.0);
            let sp = r.range(40.0, 160.0);
            let life = r.range(0.6, 1.1);
            let sz = r.range(7.0, 12.0);
            let fl = if r.chance(0.5) { PF::SMOKES | PF::BIG } else { 0 };
            ps.spawn(P::FIRE, js::cos(a) * d, -26.0 + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * 0.7 - 30.0, life, 0, sz, 0.0, fl);
        }
        for _ in 0..n("sparks") {
            let a = r.range(-PI - 0.3, 0.3);
            let sp = r.range(200.0, 420.0);
            let life = r.range(0.3, 0.8);
            ps.spawn(P::SPARK, js::cos(a) * 18.0, -26.0 + js::sin(a) * 18.0, js::cos(a) * sp, js::sin(a) * sp - 60.0, life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..n("embers") {
            let a = r.range(-PI, 0.0);
            let sp = r.range(30.0, 140.0);
            let life = r.range(1.6, 3.4);
            ps.spawn(P::EMBER, js::cos(a) * 20.0, -26.0 + js::sin(a) * 20.0, js::cos(a) * sp, js::sin(a) * sp - 60.0, life, f[3], 1.0, 0.0, 0);
        }
        // the base surge: dust thrown out along the floor in every direction, racing to the edges; a slower ring behind
        let surge = n("surge");
        for i in 0..surge {
            let slow = i >= surge - 28;
            let a = r.range(0.0, TAU);
            let c = js::cos(a);
            let s = js::sin(a);
            let sp = if slow { r.range(110.0, 200.0) } else { r.range(240.0, 440.0) };
            let y = s * 14.0 * 0.16 - r.range(1.0, 3.0);
            let vy = s * sp * (if s > 0.0 { 0.06 } else { 0.14 }) - r.range(0.0, if slow { 6.0 } else { 3.0 });
            let life = r.range(1.8, 3.0);
            let sz = if slow { r.range(8.0, 11.0) } else { r.range(5.0, 9.0) };
            let dl = r.range(0.05, 0.2);
            ps.spawn(P::SMOKE, c * 14.0, y, c * sp, vy, life, dust, sz, dl, 0);
        }
        for _ in 0..n("grit") {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * 0.7;
            let sp = r.range(150.0, 380.0) * (1.0 - 0.4 * u.abs());
            let life = r.range(1.2, 2.0);
            let col = r.pick(&self.dusts[..3]);
            let sz = if r.chance(0.4) { 2.0 } else { 1.0 };
            ps.spawn(P::GRIT, u * 12.0, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
    }
}

impl Sim for Nuke {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.boomed && t >= LIFT {
            self.boomed = true;
            self.boom(o);
        }
        if t >= LIFT {
            let (r, cap) = (&self.r, &self.cap);
            let ps = &mut self.ps;
            let mut on_fray = |x: f64, y: f64, rr: f64, ux: f64, uy: f64| {
                let vx = ux * r.range(10.0, 26.0);
                let vy = uy * r.range(4.0, 12.0) - r.range(2.0, 8.0);
                let life = r.range(1.0, 1.7);
                let col = cap[r.int(0.0, 1.0) as usize];
                let sz = rr * r.range(0.3, 0.45);
                ps.spawn(P::SMOKE, x, y, vx, vy, life, col, sz, 0.0, 0);
            };
            self.plume.update(dt, Some(&mut on_fray));
        }
        let s = self.plume.shape();
        let hot = self.plume.hot();
        let top = self.top();
        self.column.update(dt, top, if t > 0.35 && t < 4.9 { 1.0 } else { 0.0 });
        let (r, f) = (&self.r, &self.f);
        // afterwinds: dust drawn in along the floor and up the stem
        if t > 0.9 && t < 4.6 && r.chance(9.0 * dt) {
            let sg = r.sign();
            let x = sg * r.range(50.0, 160.0);
            let y = -r.range(2.0, 6.0);
            let vx = -sg * r.range(20.0, 45.0);
            let vy = -r.range(0.0, 6.0);
            let life = r.range(1.2, 1.8);
            let sz = r.range(5.0, 8.0);
            self.ps.spawn(P::VAPOUR, x, y, vx, vy, life, self.dusts[1], sz, 0.0, 0);
        }
        if t > 0.3 && t < 3.4 && r.chance(14.0 * hot * dt) {
            let a = r.range(0.0, TAU);
            let vx = js::cos(a) * r.range(30.0, 80.0);
            let vy = -r.range(10.0, 50.0);
            let life = r.range(1.4, 2.6);
            self.ps.spawn(P::EMBER, s.x + js::cos(a) * (s.ring + s.tube), s.y + js::sin(a) * s.tube * 0.5, vx, vy, life, f[3], 1.0, 0.0, 0);
        }
        draft(&mut self.ps, dt, DraftOpts { x: 0.0, top: s.y + s.tube * 0.3, w: 9.0, up: 160.0, pull: 120.0, low: 14.0, reach: 170.0, k: 1.0 - smooth(4.4, 5.4, t), ..DraftOpts::DEFAULT });
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 34.0, Y1);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        if t < FLASH {
            return;
        }
        let (f, fr, cap, dusts) = (&self.f, &self.fr, &self.cap, &self.dusts);
        let s = self.plume.shape();
        // the ground shock: a ring racing out along the floor ahead of the dust (far half)
        let k = (t - LIFT) / 0.8;
        if k > 0.0 && k < 1.0 {
            p.on(Layer::Back);
            band(p, 0.0, 0.5, 196.0 * ease::out_cubic(k), 0.16, js::max(1.0, 5.0 * (1.0 - k)), 1.15 - k, &[dusts[2], dusts[0], f[5], f[7]], |g| js::sin(g) < 0.0, false);
        }
        draw_ps(p, &mut self.ps, Pass::Back, fr);
        p.on(Layer::Back);
        skirt_draw(p, t, &s, &self.veil, &self.skirt, true);
        p.on(Layer::Base);
        self.plume.draw(p, fr, cap, None);
        // the dark hollow under the cap where the stem goes in, its heart still warm while the inside glows
        let e = self.plume.ember();
        let gone = smooth(self.plume.o.fade[0], self.plume.o.fade[1] - 0.6, t - LIFT);
        if gone < 1.0 {
            let hy = s.y + s.tube * 0.42;
            let rx = s.ring * 0.7 + 5.0;
            let ry = s.tube * 0.28 + 2.0;
            haze(
                p,
                0.0,
                hy,
                rx,
                ry,
                |d| if d < 0.55 * e { mix(cap[4], fr[if d < 0.3 * e { 5 } else { 6 }], 0.75 * e) } else { cap[4] },
                |d| (if d < 0.6 { 0.8 } else if d < 0.85 { 0.5 } else { 0.22 }) * (1.0 - gone),
            );
        }
        let top = self.top();
        self.column.draw(p, top, fr, dusts, clamp01(1.0 - t / 1.8), e * 0.8);
        p.on(Layer::Front);
        skirt_draw(p, t, &s, &self.veil, &self.skirt, false);
        pool(p, 0.0, 1.0, 140.0, 16.0, f[3], 0.3 * self.plume.hot());
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (f, dusts) = (&self.f, &self.dusts);
        // the blinding frame: a white-hot core in a wash of white light that fades out before the canvas edges
        if t < FLASH {
            wash(p, 0.0, -40.0, WHITE, 1.6);
            p.circle(0.0, -40.0, 64.0, WHITE, 1.0);
            return;
        }
        let k = (t - LIFT) / 0.8;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, 196.0 * ease::out_cubic(k), 0.16, js::max(1.0, 5.0 * (1.0 - k)), 1.15 - k, &[dusts[2], dusts[0], f[5], f[7]], |g| js::sin(g) >= 0.0, false);
        }
        // out of the white: a crisp white-hot sphere, cooling into the fireball
        let fk = (t - FLASH) / 0.13;
        if fk < 1.0 {
            let r = 22.0 + 8.0 * fk;
            p.circle(0.0, -26.0, r + 1.5, f[2], 1.0);
            p.circle(0.0, -26.0, r, if fk < 0.5 { f[6] } else { f[5] }, 1.0);
            p.circle(0.0, -26.0, r * 0.62, if fk < 0.5 { WHITE } else { f[6] }, 1.0);
        }
        draw_ps(p, &mut self.ps, Pass::Front, &self.fr);
        // the shock in the air: a thin bright shell racing out from the fireball, cut off by the floor and the canvas
        let u = (t - FLASH) / 0.7;
        if u < 1.0 {
            let r = 30.0 + 250.0 * ease::out_cubic(u);
            let cy = -26.0;
            let out = |a: f64| cy + js::sin(a) * r > 0.0 || (js::cos(a) * r).abs() > OX - 3.0 || cy + js::sin(a) * r < 3.0 - OY;
            p.ring(0.0, cy, r, js::max(1.0, 2.5 * (1.0 - u)), if u < 0.3 { WHITE } else { f[6] }, |_v: f64, a: f64| if out(a) { 0.0 } else { 1.1 - u });
            glow_dome(p, 0.0, cy, r, 7.0, f[5], 0.3 * (1.0 - u), [3.0 - OX, 3.0 - OY, W - OX - 4.0, 0.0]);
        }
        // the light of it: everything washed white, falling away fast, then the fireball's own warm light
        let w = js::exp(-(t - FLASH) / 0.13);
        if w > 0.02 {
            wash(p, 0.0, -40.0, WHITE, 0.9 * w);
        }
        self.lights.draw(p);
    }
}

// light over most of the canvas, brightest near (cx, cy), falling to nothing just inside the canvas edges so it
// never shows the canvas as a box
fn wash(p: &mut Painter, cx: f64, cy: f64, c: u32, k: f64) {
    let rx = js::min(OX + cx, W - OX - cx) - 4.0;
    let up = OY + cy - 4.0;
    let down = H - OY - cy - 4.0;
    p.shade(-OX, -OY, W - OX - 1.0, H - OY - 1.0, |x, y, out| {
        let d = js::hypot((x - cx) / rx, (y - cy) / (if y < cy { up } else { down }));
        out.l = c;
        out.k = k * (1.0 - smooth(0.0, 1.0, d));
        0
    });
}

// the condensation skirt: a white veil that flashes over the cap and a bell that flares round the stem, edged with a
// crisp white rim, then evaporates into wisps that drift apart and thin; far half behind the cloud, near in front
fn skirt_draw(p: &mut Painter, t: f64, s: &PlumeShape, veil: &[Veil], skirt: &[Skirt], back: bool) {
    let u = (t - SKIRT[0]) / (SKIRT[1] - SKIRT[0]);
    if u <= 0.0 || u >= 1.0 {
        return;
    }
    let a = js::min(1.0, u / 0.06) * js::pow(1.0 - u, 1.5) * 0.6;
    let cap_r = (s.ring + s.tube) * 1.1;
    let y0 = s.y + s.tube * 0.3;
    let y1 = s.y * 0.55;
    if !back {
        for q in veil {
            let ev = u * u * q.e;
            let r = cap_r * q.w * (1.0 + ev * 0.2);
            p.disc(js::cos(q.a) * r + q.dx * ev * 10.0, s.y + js::sin(q.a) * (s.tube * 1.15 + 6.0) * q.w + q.dy * ev * 8.0, q.s * (1.0 - 0.5 * u), WHITE, a * 0.38);
        }
    }
    for q in skirt {
        let z = js::sin(q.ph);
        if (z < 0.0) != back {
            continue;
        }
        let r = lerp(cap_r * 0.82, 13.0, js::pow(q.v, 0.6)) * q.w;
        let ev = u * u * q.e;
        let x = js::cos(q.ph) * r * (1.0 + ev * 0.25) + q.dx * ev * 10.0;
        let y = lerp(y0, y1, q.v) + z * r * 0.18 + q.dy * ev * 8.0;
        p.disc(x, y, q.s * (1.0 - 0.55 * u), WHITE, a * (if back { 0.3 } else { 0.55 }) * (1.0 - q.v * 0.3));
    }
    // the bell's crisp lower edge, dithering away as it evaporates
    if u < 0.7 {
        let r = 13.0 * 1.25;
        let k = 1.0 - u / 0.7;
        for i in 0..64 {
            let g = (i as f64 / 64.0) * TAU;
            let z = js::sin(g);
            if (z < 0.0) != back {
                continue;
            }
            p.dot(js::cos(g) * r * (1.0 + u * 0.6), y1 + 2.0 + z * r * 0.22, WHITE, k * (if back { 0.6 } else { 1.0 }));
        }
    }
}
