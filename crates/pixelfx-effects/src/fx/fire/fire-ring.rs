// The flame-puff, smoke and spark recipe and the floor ring are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), and the tongue from its fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{flame_tongue, hot_first, sim_draw, Layers, BACK_LAYERS, LAYERS};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 3.9;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fire ring",
        desc: "A white flash at the feet, then flames race outward along the floor in a ring, flaring as the front passes and burning down behind it over a smouldering scorch.",
        tags: &["fire", "ring", "nova", "aoe", "spell", "ground", "one-shot"],
        size: [224.0, 128.0],
        origin: [112.0, 92.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "reach": 92,
            "spacing": 8.5,
            "flame": 1,
            "burn": 1,
            "puffs": 1,
            "sparks": 40,
            "glow": 1,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "reach", label: "Ring radius", group: "Ring", help: "How far the flames race out.", kind: ControlKind::Num { min: 40.0, max: 104.0, step: 2.0 } },
            Control { key: "spacing", label: "Flame spacing", group: "Ring", help: "Gap between neighbouring flames; smaller is denser.", kind: ControlKind::Num { min: 5.0, max: 14.0, step: 0.5 } },
            Control { key: "flame", label: "Flame height", group: "Flames", help: "How tall each flame stands.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "burn", label: "Burn time", group: "Flames", help: "How long the flames keep burning behind the front.", kind: ControlKind::Num { min: 0.4, max: 1.5, step: 0.05 } },
            Control { key: "puffs", label: "Flame puffs", group: "Flames", help: "Puffs of fire shed off the burning ring.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "sparks", label: "Flash sparks", group: "Sparks", help: "Sparks thrown up by the flash at the feet.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the firelight on the floor.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let high = pose! { turn: 1.15, crouch: 0, fx: -7, fy: -44, bx: 8, by: -44, ffx: -5, fbx: 6 };
    let slam = pose! { turn: 1.15, crouch: 8, lean: 3, fx: -9, fy: -8, bx: 11, by: -8, ffx: -8, fbx: 9 };
    let ease_ = pose! { turn: 1, crouch: 2, fx: -8, fy: -17, bx: 9, by: -17, ffx: -4, fbx: 5 };
    Act {
        targets: vec![TargetDef { x: Some(70.0) }],
        poses: Some(vec![
            key(-0.32, READY.clone()),
            key(0.02, high.clone()),
            key(0.27, pose! { ..high, y: -1 }),
            key_how(0.32, slam.clone(), "snap"),
            key(0.85, pose! { ..slam, crouch: 7 }),
            key(1.5, ease_),
            key(2.4, READY.clone()),
            key(3.9, READY.clone()),
        ]),
        hits: vec![
            Hit { t: 0.32, stop: Some(0.1), shake: Some(0.28), amp: Some(3.0), target: false, ..Hit::DEFAULT },
            Hit { t: 0.6, push: Some(1.2), straw: Some(10.0), y: Some(-8.0), skin: Skin::Is("char"), ..Hit::DEFAULT },
            Hit { t: 3.5, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: 0.32, x: 10.0, n: Some(6.0), dir: Some(1.0), c: None }, Dust { t: 0.32, x: -10.0, n: Some(6.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

const SY: f64 = 0.2;
const CHARGE: f64 = 0.32;
const SPREAD: f64 = 0.75;
// the dying flames: deep orange and red, no white heart
const EMBER_LAYERS: Layers = &[[1.0, 1.0, 7.0], [0.7, 0.8, 6.0], [0.4, 0.55, 5.0]];

struct Site {
    x: f64,
    y: f64,
    back: bool,
    t0: f64,
    life: f64,
    h: f64,
    w: f64,
    n: f64,
}

struct FireRing {
    h: Vec<u32>,
    reach: f64,
    r: Rng,
    s: f64,
    ps: Particles,
    lights: Lights,
    glow: u32,
    soot: u32,
    soot2: u32,
    warm: u32,
    sites: Vec<Site>,
    t: f64,
    burst: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let (reach, spacing, flame, burn) = (o.num("reach"), o.num("spacing"), o.num("flame"), o.num("burn"));
    let r = Rng::new(o.num("seed"));
    let s = o.num("seed") * 7.0;
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![h[1], h[2], h[4], h[5]]), ..Default::default() });
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let mut fr = FireRing { h, reach, r, s, ps, lights: Lights::new(), glow, soot: hex("#0d0a12"), soot2: hex("#17121d"), warm: rgb(255.0, 176.0, 96.0), sites: Vec::new(), t: 0.0, burst: false };
    // the flames: rings of tongues on the floor, each lit as the front reaches it, flaring then burning down
    let mut sites = Vec::new();
    let rg = &fr.r;
    let mut rad = 10.0;
    while rad <= reach {
        let per = TAU * ((rad * rad + js::pow(rad * SY, 2.0)) / 2.0).sqrt();
        let n = js::max(5.0, js::round(per / spacing));
        let mut k = 0.0;
        while k < n {
            let a = ((k + rg.range(0.15, 0.85)) / n) * TAU;
            let rr = rad + rg.range(-3.0, 3.0);
            let q = js::min(1.0, rr / reach);
            let t0 = fr.reached_at(rr) + rg.range(0.0, 0.04);
            let life = (0.3 + 1.0 * q * q) * burn * rg.range(0.85, 1.2);
            let hh = rg.range(9.0, 15.0) * flame * (0.6 + 0.55 * q);
            let w = rg.range(1.8, 2.7) * (0.75 + 0.3 * q);
            let nn = rg.int(0.0, 1e5);
            sites.push(Site { x: js::cos(a) * rr, y: js::sin(a) * rr * SY, back: js::sin(a) < 0.0, t0, life, h: hh, w, n: nn });
            k += 1.0;
        }
        rad += 9.0;
    }
    sites.sort_by(|a, b| (a.y - b.y).partial_cmp(&0.0).unwrap());
    fr.sites = sites;
    Box::new(fr)
}

impl FireRing {
    fn front(&self, t: f64) -> f64 {
        self.reach * ease::out_cubic(clamp01((t - CHARGE) / SPREAD))
    }
    fn reached_at(&self, d: f64) -> f64 {
        CHARGE + SPREAD * (1.0 - js::cbrt(1.0 - js::min(1.0, d / self.reach)))
    }
    fn flames(&self, p: &mut Painter, back: bool) {
        let t = self.t;
        let nz = |rate: f64, seed: f64, off: f64| noise(t * rate + off, seed);
        for s in &self.sites {
            if s.back != back {
                continue;
            }
            let age = t - s.t0;
            if age < 0.0 || age > s.life {
                continue;
            }
            let u = age / s.life;
            let rise = ease::out_back_s(clamp01(age / 0.08), 2.0);
            let fade = 1.0 - js::pow(js::max(0.0, (u - 0.1) / 0.9), 1.3);
            let h = s.h * rise * fade * (0.85 + 0.15 * noise(t * 3.3, s.n)) * (1.0 + 0.5 * js::max(0.0, noise(t * 2.6, s.n + 70.0) - 0.55));
            if h < 1.0 {
                continue;
            }
            // fresh flames white-hot, then cooling as they burn down; the far ones a step dimmer
            let l = if u < 0.3 {
                if back {
                    BACK_LAYERS
                } else {
                    LAYERS
                }
            } else if u < 0.65 {
                BACK_LAYERS
            } else {
                EMBER_LAYERS
            };
            flame_tongue(p, s.x, s.y, h, s.w * (0.6 + 0.4 * fade), nz(2.2, s.n + 40.0, 0.0) * 1.5 - s.x * 0.02, &nz, s.n, &self.h, l, 0.5, 1.1);
        }
    }
    // the scorch: a translucent stain of soot where the fire has crossed, sparse embers cooling in it
    fn scorch(&self, p: &mut Painter) {
        let (t, h) = (self.t, &self.h);
        let fr = self.front(t);
        let end = 1.0 - smooth(D - 1.2, D - 0.15, t);
        if fr < 1.0 || end <= 0.0 {
            return;
        }
        let mut y = (-fr * SY).floor();
        while y <= (fr * SY).ceil() {
            let mut x = (-fr).floor();
            while x <= fr.ceil() {
                let d = js::hypot(x + 0.5, (y + 0.5) / SY);
                if d <= fr {
                    let since = t - self.reached_at(d);
                    let hh = rand!(x, y, self.s);
                    let hot = 1.0 - since / (1.2 + hh * 0.9);
                    if hot > 0.0 && hh < 0.03 + 0.06 * hot {
                        p.px(
                            x,
                            y,
                            if hot > 0.7 {
                                h[3]
                            } else if hot > 0.45 {
                                h[4]
                            } else if hot > 0.2 {
                                h[5]
                            } else {
                                h[6]
                            },
                        );
                        p.light(x, y, h[4], 0.3 * hot);
                    } else {
                        p.blend(x, y, if hh < 0.5 { self.soot } else { self.soot2 }, js::min(1.0, since * 3.0) * (0.55 - (d / self.reach) * 0.25) * end);
                    }
                }
                x += 1.0;
            }
            y += 1.0;
        }
    }
    fn ring(&self, p: &mut Painter, back: bool) {
        let (t, h) = (self.t, &self.h);
        let k = (t - CHARGE) / (SPREAD + 0.1);
        if !(0.0..1.0).contains(&k) {
            return;
        }
        band(p, 0.0, 0.0, self.front(t) + 1.5, SY, js::max(1.5, 6.0 * (1.0 - k)), if k < 0.75 { 1.0 } else { (1.0 - k) / 0.25 }, &[h[6], h[4], h[2], h[1]], |g| (js::sin(g) < 0.0) == back, k < 0.12);
    }
}

impl Sim for FireRing {
    fn update(&mut self, dt: f64, o: &Opts) {
        let (puffs, sparks) = (o.num("puffs"), o.num("sparks") as i64);
        self.t += dt;
        let (r, h, t) = (&self.r, &self.h, self.t);
        // the charge: streaks of fire spiral in to the feet, heat building there
        if t < CHARGE - 0.05 && r.chance(0.9 * dt * 60.0) {
            let a = r.range(0.0, TAU);
            let d = r.range(26.0, 54.0);
            let tl = r.range(0.18, 0.26);
            let v = (d * 3.0) / (js::exp(3.0 * tl) - 1.0);
            let x = js::cos(a) * d;
            let y = js::min(-2.0, -6.0 + js::sin(a) * d * 0.45);
            let hl = js::hypot(x, y + 4.0);
            let l = if hl == 0.0 || hl.is_nan() { 1.0 } else { hl };
            let col = if r.chance(0.5) { h[2] } else { h[3] };
            self.ps.spawn(P::STREAK, x, y, (-x / l) * v, ((-4.0 - y) / l) * v, tl, col, 1.0, 0.0, 0);
        }
        if t < CHARGE && r.chance(0.5 * dt * 60.0 * (t / CHARGE)) {
            let x = r.range(-4.0, 4.0);
            let vx = r.range(-8.0, 8.0);
            let vy = -r.range(20.0, 40.0);
            let life = r.range(0.12, 0.24);
            let size = r.range(1.0, 2.2);
            self.ps.spawn(P::FIRE, x, -1.0, vx, vy, life, 0, size, 0.0, 0);
        }
        if !self.burst && t >= CHARGE {
            self.burst = true;
            self.lights.add(0.0, -18.0, 64.0, self.warm, 0.85, 0.5);
            self.lights.add(0.0, -6.0, 30.0, WHITE, 0.8, 0.08);
            for _ in 0..sparks {
                let a = r.range(0.0, TAU);
                let sp = r.range(80.0, 220.0);
                let vy = js::sin(a) * sp * 0.4 - r.range(40.0, 120.0);
                let life = r.range(0.2, 0.5);
                self.ps.spawn(P::SPARK, js::cos(a) * 3.0, -2.0, js::cos(a) * sp, vy, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // fire shed off the burning ring: puffs that rise and some cool into smoke, and embers
        if t > CHARGE && t < CHARGE + SPREAD + 1.2 {
            for _ in 0..3 {
                if !r.chance(0.75 * puffs * dt * 60.0) {
                    continue;
                }
                let s = &self.sites[r.pick_index(self.sites.len())];
                let age = t - s.t0;
                if age < 0.0 || age > s.life * 0.7 {
                    continue;
                }
                let bk = if s.back { PF::BACK } else { 0 };
                let x = s.x + r.range(-1.0, 1.0);
                let vx = r.range(-5.0, 5.0);
                let vy = -r.range(20.0, 40.0);
                let life = r.range(0.2, 0.4);
                let size = r.range(1.2, 2.4);
                let flag = if r.chance(0.5) { PF::SMOKES | bk } else { bk };
                self.ps.spawn(P::FIRE, x, s.y - s.h * 0.6, vx, vy, life, 0, size, 0.0, flag);
                if r.chance(0.12) {
                    let vx = r.range(-15.0, 15.0);
                    let vy = -r.range(30.0, 70.0);
                    let life = r.range(0.6, 1.3);
                    self.ps.spawn(P::EMBER, s.x, s.y - s.h * 0.5, vx, vy, life, h[3], 1.0, 0.0, bk);
                }
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let gl = o.num("glow");
        self.scorch(p);
        self.ring(p, true);
        self.flames(p, true);
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Back));
        // light on the floor running with the front
        let t = self.t;
        let fr = self.front(t);
        let k = if t < CHARGE { 0.0 } else { 1.0 - smooth(CHARGE + SPREAD, CHARGE + SPREAD + 1.4, t) };
        if k > 0.0 {
            for i in 0..16 {
                let g = (i as f64 / 16.0) * TAU;
                p.glow(js::cos(g) * fr, js::sin(g) * fr * SY - 3.0, 16.0, self.glow, 0.2 * gl * k);
            }
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let gl = o.num("glow");
        self.ring(p, false);
        self.flames(p, false);
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Front));
        let (t, h, glow) = (self.t, &self.h, self.glow);
        // the charge glowing at the feet, then the white flash as it goes
        if t < CHARGE {
            p.glow(0.0, -3.0, 8.0 + 22.0 * (t / CHARGE), glow, 0.6 * gl * (t / CHARGE));
        }
        if (CHARGE..CHARGE + 0.1).contains(&t) {
            let k = 1.0 - (t - CHARGE) / 0.1;
            p.ellipse(0.0, -1.0, 14.0 * (0.6 + 0.4 * k), 4.0, h[2], 1.0);
            p.ellipse(0.0, -1.0, 9.0 * (0.6 + 0.4 * k), 2.6, if k > 0.5 { WHITE } else { h[1] }, 1.0);
        }
        let k = smooth(CHARGE - 0.05, CHARGE, t) * (1.0 - smooth(CHARGE + SPREAD * 0.5, CHARGE + SPREAD + 1.2, t));
        if k > 0.0 {
            p.glow(0.0, -6.0, 92.0, glow, 0.3 * gl * k);
        }
        self.lights.draw(p);
    }
}
