// The flame-puff, smoke and spark recipe and the floor ring are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), and the tongue from its fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, ember_box, ember_r, fire_chain, flame_tongue, hot_first, neg, sim_draw, tongue_box, Layers, Span, BACK_LAYERS, LAYERS};
use pixelfx::core::bounds::{self, ellipse_reach, glow_radius, halo_reach, reach as reach_at, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 3.9;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fire ring",
        desc: "A white flash at the feet, then flames race outward along the floor in a ring, flaring as the front passes and burning down behind it over a smouldering scorch.",
        tags: &["fire", "ring", "nova", "aoe", "spell", "ground", "one-shot"],
        canvas: reach!(extent),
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
            "ring_glow": 1,
            "flames_glow": 1,
            "sparks_glow": 1,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "reach", label: "Ring radius", group: "Ring", help: "How far the flames race out.", kind: ControlKind::Num { min: 40.0, max: 104.0, step: 2.0 } },
            Control { key: "spacing", label: "Flame spacing", group: "Ring", help: "Gap between neighbouring flames; smaller is denser.", kind: ControlKind::Num { min: 5.0, max: 14.0, step: 0.5 } },
            Control::glow("ring_glow", "Ring"),
            Control { key: "flame", label: "Flame height", group: "Flames", help: "How tall each flame stands.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "burn", label: "Burn time", group: "Flames", help: "How long the flames keep burning behind the front.", kind: ControlKind::Num { min: 0.4, max: 1.5, step: 0.05 } },
            Control { key: "puffs", label: "Flame puffs", group: "Flames", help: "Puffs of fire shed off the burning ring.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("flames_glow", "Flames"),
            Control { key: "sparks", label: "Flash sparks", group: "Sparks", help: "Sparks thrown up by the flash at the feet.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
        ],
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
// the flames: rings from `SITE_R0` out every `SITE_STEP`, a flame wanders `SITE_JIT` off its ring, starts at an angle of
// `SITE_A` of its slot; its height and width (range, then base and share by how far out); rises with an overshoot,
// flickers by `FLICKER`, now and then stands taller by `TALL`, leans by `LEAN` (noise, off the middle), thins by `FADE_W`
const SITE_R0: f64 = 10.0;
const SITE_STEP: f64 = 9.0;
const SITE_JIT: f64 = 3.0;
const SITE_A: Span = [0.15, 0.85];
const SITE_H: Span = [9.0, 15.0];
const SITE_HQ: (f64, f64) = (0.6, 0.55);
const SITE_W: Span = [1.8, 2.7];
const SITE_WQ: (f64, f64) = (0.75, 0.3);
const RISE_S: f64 = 2.0;
// the highest the rise overshoots to: `out_back_s` with `RISE_S` peaks at 1.1317
const RISE_MAX: f64 = 1.14;
const FLICKER: (f64, f64) = (0.85, 0.15);
const TALL: (f64, f64) = (0.5, 0.55);
const LEAN: (f64, f64) = (1.5, 0.02);
const FADE_W: (f64, f64) = (0.6, 0.4);
const TONGUE: (f64, f64) = (0.5, 1.1);
// the ring band: ahead of the front, thinnest, widest
const BAND: (f64, f64, f64) = (1.5, 1.5, 6.0);
// the charge: streaks spiral in (start distance, life, start height rule: `.0` at most, `.1` + `.2` x the sideways spread,
// the point they aim at); fire lifts off the feet (x, sideways speed, rise speed, life, size, height)
const STREAK_D: Span = [26.0, 54.0];
const STREAK_LIFE: Span = [0.18, 0.26];
const STREAK_Y: (f64, f64, f64) = (-2.0, -6.0, 0.45);
const STREAK_AIM: f64 = -4.0;
const LIFT_X: Span = [-4.0, 4.0];
const LIFT_VX: Span = [-8.0, 8.0];
const LIFT_VY: Span = [20.0, 40.0];
const LIFT_LIFE: Span = [0.12, 0.24];
const LIFT_SIZE: Span = [1.0, 2.2];
const LIFT_Y: f64 = -1.0;
// the flash's sparks: speed, upward throw, how flat they fly, life, where they leave (across, height)
const SPARK_V: Span = [80.0, 220.0];
const SPARK_UP: Span = [40.0, 120.0];
const SPARK_FLAT: f64 = 0.4;
const SPARK_LIFE: Span = [0.2, 0.5];
const SPARK_X: f64 = 3.0;
const SPARK_Y: f64 = -2.0;
// fire shed off the ring: how long it may have burned, puffs (sideways speed, rise speed, life, size, where on a flame), embers
const PUFF_VX: Span = [-5.0, 5.0];
const PUFF_VY: Span = [20.0, 40.0];
const PUFF_LIFE: Span = [0.2, 0.4];
const PUFF_SIZE: Span = [1.2, 2.4];
const PUFF_RISE: f64 = 0.6;
const EMBER_CHANCE: f64 = 0.12;
const EMBER_VX: Span = [-15.0, 15.0];
const EMBER_VY: Span = [30.0, 70.0];
const EMBER_LIFE: Span = [0.6, 1.3];
const EMBER_RISE: f64 = 0.5;
// the pixels of the ring's band and flash, of the flames, and of the sparks, that can sit in one block of the halo's cells
const RING_PX: f64 = 150.0;
const FLAME_PX: f64 = 250.0;
const SPARK_PX: f64 = 150.0;
// the light with no drawn source: the heat building at the feet (height, radius, growth, strength), the flash's two
// ellipses (width, height, width, height), the room light of the flash (height, radius, strength)
const CHARGE_GLOW: (f64, f64, f64, f64) = (-3.0, 8.0, 22.0, 0.6);
const FLASH: (f64, f64, f64, f64) = (14.0, 4.0, 9.0, 2.6);
const BIG_GLOW: (f64, f64, f64) = (-6.0, 92.0, 0.3);

// everything the ring does, over the floor ellipse it sweeps (`reach` wide, `SY` as tall) and a flame's height above it
fn extent(o: &Opts) -> Extent {
    let (reach, flame, rg) = (o.num("reach"), o.num("flame"), o.num("ring_glow"));
    let on = |key: &str| o.num(key) > 0.0;
    let rr = reach + SITE_JIT;
    let floor = ellipse_reach(0.0, 0.0, rr, rr * SY);
    let site_h = SITE_H[1] * flame * (SITE_HQ.0 + SITE_HQ.1);
    let tall = site_h * RISE_MAX * (FLICKER.0 + FLICKER.1) * (1.0 + TALL.0 * (1.0 - TALL.1));
    let tongue = tongue_box(0.0, 0.0, tall, SITE_W[1] * (SITE_WQ.0 + SITE_WQ.1), LEAN.0 + LEAN.1 * rr, TONGUE.0, TONGUE.1);
    let mut e = floor.plus(tongue);
    // what throws light: the ring (scorch, band at the front, the flash and the charge), the flames, the sparks
    let (mut ring, mut sparks) = (Extent::ZERO, Extent::ZERO);
    let flames = floor.plus(tongue);
    // the scorch and the band at the front
    ring = ring.union(ellipse_reach(0.0, 0.0, reach + BAND.0 + 1.0, (reach + BAND.0) * SY + 1.0));
    e = e.union(ring);
    // the charge: streaks spiralling in, fire at the feet, the glow and the flash
    let sy = [STREAK_Y.1 - STREAK_Y.2 * STREAK_D[1], STREAK_Y.0];
    let streaks = Extent::new(STREAK_D[1], -sy[0], STREAK_D[1], -sy[1]).grow(8.0);
    let lift = fire_chain(LIFT_X, [LIFT_Y; 2], LIFT_VX, neg(LIFT_VY), LIFT_LIFE[1], LIFT_SIZE[1], None);
    let flash = ellipse_reach(0.0, -1.0, FLASH.0, FLASH.1);
    e = e.union(streaks).union(lift).union(flash);
    ring = ring.union(streaks).union(flash);
    e = e.union(reach_at(0.0, CHARGE_GLOW.0, glow_radius(CHARGE_GLOW.1 + CHARGE_GLOW.2, CHARGE_GLOW.3 * rg)));
    e = e.union(reach_at(0.0, BIG_GLOW.0, glow_radius(BIG_GLOW.1, BIG_GLOW.2 * rg)));
    if on("sparks") {
        let f = Fly::at(0.0, SPARK_Y, SPARK_LIFE[1]).x(-SPARK_X, SPARK_X).speed([-SPARK_V[1], SPARK_V[1]], [-SPARK_V[1] * SPARK_FLAT - SPARK_UP[1], SPARK_V[1] * SPARK_FLAT - SPARK_UP[0]]);
        sparks = bounds::spark(&f, 0.0);
        e = e.union(sparks);
    }
    if on("puffs") {
        let (xs_, ys_) = ([-rr - 1.0, rr + 1.0], [-rr * SY - PUFF_RISE * site_h, rr * SY]);
        e = e.union(fire_chain(xs_, ys_, PUFF_VX, neg(PUFF_VY), PUFF_LIFE[1], PUFF_SIZE[1], Some(false)));
        let ys_ = [-rr * SY - EMBER_RISE * site_h, rr * SY];
        e = e.union(ember_box([-rr, rr], ys_, EMBER_VX, neg(EMBER_VY), EMBER_LIFE[1]).grow(ember_r()));
    }
    e.union(halo_reach(ring, RING_PX, rg)).union(halo_reach(flames, FLAME_PX, o.num("flames_glow"))).union(halo_reach(sparks, SPARK_PX, o.num("sparks_glow")))
}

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
    glow: u32,
    // how strongly the ring and the flames light what is round them
    ring_glow: f64,
    flames_glow: f64,
    soot: u32,
    soot2: u32,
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
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![h[1], h[2], h[4], h[5]]), ..Default::default() });
    let (ring_glow, flames_glow) = (o.num("ring_glow"), o.num("flames_glow"));
    ps.glow[P::STREAK as usize] = ring_glow;
    ps.glow[P::FIRE as usize] = flames_glow;
    ps.glow[P::EMBER as usize] = flames_glow;
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let mut fr = FireRing { h, reach, r, s, ps, glow, ring_glow, flames_glow, soot: hex("#0d0a12"), soot2: hex("#17121d"), sites: Vec::new(), t: 0.0, burst: false };
    // the flames: rings of tongues on the floor, each lit as the front reaches it, flaring then burning down
    let mut sites = Vec::new();
    let rg = &fr.r;
    let mut rad = SITE_R0;
    while rad <= reach {
        let per = TAU * ((rad * rad + js::pow(rad * SY, 2.0)) / 2.0).sqrt();
        let n = js::max(5.0, js::round(per / spacing));
        let mut k = 0.0;
        while k < n {
            let a = ((k + between(rg, SITE_A)) / n) * TAU;
            let rr = rad + rg.range(-SITE_JIT, SITE_JIT);
            let q = js::min(1.0, rr / reach);
            let t0 = fr.reached_at(rr) + rg.range(0.0, 0.04);
            let life = (0.3 + 1.0 * q * q) * burn * rg.range(0.85, 1.2);
            let hh = between(rg, SITE_H) * flame * (SITE_HQ.0 + SITE_HQ.1 * q);
            let w = between(rg, SITE_W) * (SITE_WQ.0 + SITE_WQ.1 * q);
            let nn = rg.int(0.0, 1e5);
            sites.push(Site { x: js::cos(a) * rr, y: js::sin(a) * rr * SY, back: js::sin(a) < 0.0, t0, life, h: hh, w, n: nn });
            k += 1.0;
        }
        rad += SITE_STEP;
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
            let rise = ease::out_back_s(clamp01(age / 0.08), RISE_S);
            let fade = 1.0 - js::pow(js::max(0.0, (u - 0.1) / 0.9), 1.3);
            let h = s.h * rise * fade * (FLICKER.0 + FLICKER.1 * noise(t * 3.3, s.n)) * (1.0 + TALL.0 * js::max(0.0, noise(t * 2.6, s.n + 70.0) - TALL.1));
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
            flame_tongue(p, s.x, s.y, h, s.w * (FADE_W.0 + FADE_W.1 * fade), nz(2.2, s.n + 40.0, 0.0) * LEAN.0 - s.x * LEAN.1, &nz, s.n, &self.h, l, TONGUE.0, TONGUE.1);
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
                    } else {
                        // the soot is dark: it throws no light
                        p.glowing(0.0, |p| p.blend(x, y, if hh < 0.5 { self.soot } else { self.soot2 }, js::min(1.0, since * 3.0) * (0.55 - (d / self.reach) * 0.25) * end));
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
        band(p, 0.0, 0.0, self.front(t) + BAND.0, SY, js::max(BAND.1, BAND.2 * (1.0 - k)), if k < 0.75 { 1.0 } else { (1.0 - k) / 0.25 }, &[h[6], h[4], h[2], h[1]], |g| (js::sin(g) < 0.0) == back, k < 0.12);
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
            let d = between(r, STREAK_D);
            let tl = between(r, STREAK_LIFE);
            let v = (d * 3.0) / (js::exp(3.0 * tl) - 1.0);
            let x = js::cos(a) * d;
            let y = js::min(STREAK_Y.0, STREAK_Y.1 + js::sin(a) * d * STREAK_Y.2);
            let hl = js::hypot(x, y - STREAK_AIM);
            let l = if hl == 0.0 || hl.is_nan() { 1.0 } else { hl };
            let col = if r.chance(0.5) { h[2] } else { h[3] };
            self.ps.spawn(P::STREAK, x, y, (-x / l) * v, ((STREAK_AIM - y) / l) * v, tl, col, 1.0, 0.0, 0);
        }
        if t < CHARGE && r.chance(0.5 * dt * 60.0 * (t / CHARGE)) {
            let x = between(r, LIFT_X);
            let vx = between(r, LIFT_VX);
            let vy = -between(r, LIFT_VY);
            let life = between(r, LIFT_LIFE);
            let size = between(r, LIFT_SIZE);
            self.ps.spawn(P::FIRE, x, LIFT_Y, vx, vy, life, 0, size, 0.0, 0);
        }
        if !self.burst && t >= CHARGE {
            self.burst = true;
            for _ in 0..sparks {
                let a = r.range(0.0, TAU);
                let sp = between(r, SPARK_V);
                let vy = js::sin(a) * sp * SPARK_FLAT - between(r, SPARK_UP);
                let life = between(r, SPARK_LIFE);
                self.ps.spawn(P::SPARK, js::cos(a) * SPARK_X, SPARK_Y, js::cos(a) * sp, vy, life, WHITE, 1.0, 0.0, 0);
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
                let vx = between(r, PUFF_VX);
                let vy = -between(r, PUFF_VY);
                let life = between(r, PUFF_LIFE);
                let size = between(r, PUFF_SIZE);
                let flag = if r.chance(0.5) { PF::SMOKES | bk } else { bk };
                self.ps.spawn(P::FIRE, x, s.y - s.h * PUFF_RISE, vx, vy, life, 0, size, 0.0, flag);
                if r.chance(EMBER_CHANCE) {
                    let vx = between(r, EMBER_VX);
                    let vy = -between(r, EMBER_VY);
                    let life = between(r, EMBER_LIFE);
                    self.ps.spawn(P::EMBER, s.x, s.y - s.h * EMBER_RISE, vx, vy, life, h[3], 1.0, 0.0, bk);
                }
            }
        }
        self.ps.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (rg, fg) = (self.ring_glow, self.flames_glow);
        p.glowing(1.0, |p| {
            p.glowing(rg, |p| {
                self.scorch(p);
                self.ring(p, true);
            });
            p.glowing(fg, |p| self.flames(p, true));
            sim_draw(p, &mut self.ps, &self.h, Some(Pass::Back));
        });
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (rg, fg) = (self.ring_glow, self.flames_glow);
        let (t, glow) = (self.t, self.glow);
        p.glowing(1.0, |p| {
            p.glowing(rg, |p| self.ring(p, false));
            p.glowing(fg, |p| self.flames(p, false));
            sim_draw(p, &mut self.ps, &self.h, Some(Pass::Front));
        });
        // the white flash as the charge goes
        if (CHARGE..CHARGE + 0.1).contains(&t) {
            let (k, h) = (1.0 - (t - CHARGE) / 0.1, &self.h);
            p.glowing(rg, |p| {
                p.ellipse(0.0, -1.0, FLASH.0 * (0.6 + 0.4 * k), FLASH.1, h[2], 1.0);
                p.ellipse(0.0, -1.0, FLASH.2 * (0.6 + 0.4 * k), FLASH.3, if k > 0.5 { WHITE } else { h[1] }, 1.0);
            });
        }
        // the light with no drawn source: the heat building at the feet, the room light of the flash
        if t < CHARGE {
            p.glow(0.0, CHARGE_GLOW.0, CHARGE_GLOW.1 + CHARGE_GLOW.2 * (t / CHARGE), glow, CHARGE_GLOW.3 * rg * (t / CHARGE));
        }
        let k = smooth(CHARGE - 0.05, CHARGE, t) * (1.0 - smooth(CHARGE + SPREAD * 0.5, CHARGE + SPREAD + 1.2, t));
        if k > 0.0 {
            p.glow(0.0, BIG_GLOW.0, BIG_GLOW.1, glow, BIG_GLOW.2 * rg * k);
        }
    }
}
