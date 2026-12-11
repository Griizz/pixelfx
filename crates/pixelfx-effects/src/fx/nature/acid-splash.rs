// The drops that splat where they land are adapted from Sprite Fusion's open-source blood
// (https://www.spritefusion.com/pixel-art-vfx/blood), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{drops_reach, grid_launches, polar_launches, Drops, DROP_R};
use pixelfx::core::bounds::{box_reach, ellipse_reach, glow_reach, spark, Fly};
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.8;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Acid splash",
        desc: "A gob of acid bursts into a crown and spatters; it eats a glowing, smoking pit into the floor and boils down into it, spitting bright beads, pale steam curling off.",
        tags: &["nature", "acid", "poison", "splash", "liquid", "ground", "one-shot"],
        geometry,
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0e140a", "#1c3010", "#2c5214", "#457e18", "#6aae1c", "#a0dc2a", "#dcff6a", "#f8ffd0"],
            "drops": 26,
            "spikes": 13,
            "sparks": 10,
            "pit_width": 30,
            "pit_depth": 5,
            "sizzle": 0.3,
            "steam": 0.14,
            "seed": 6
        }"##,
        steps: &[("sizzle", Step::Num(0.02)), ("steam", Step::Num(0.02))],
        controls: &[
            Control { key: "drops", label: "Acid drops", group: "Splash", help: "Drops of acid thrown up by the impact.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "spikes", label: "Crown spikes", group: "Splash", help: "Spikes round the rim of the crown, each shedding a bead.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "sparks", label: "Sparks", group: "Splash", help: "Bright sparks flung up with the burst.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "pit_width", label: "Pit width", group: "Pit", help: "How wide the acid eats into the floor.", kind: ControlKind::Num { min: 12.0, max: 44.0, step: 1.0 } },
            Control { key: "pit_depth", label: "Pit depth", group: "Pit", help: "How deep the pit is etched.", kind: ControlKind::Num { min: 2.0, max: 10.0, step: 1.0 } },
            Control { key: "sizzle", label: "Sizzle", group: "Pit", help: "How often beads spit and pop on the boiling surface.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.02 } },
            Control { key: "steam", label: "Steam", group: "Steam", help: "How often curls of steam rise off the pit.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "palette", label: "Acid colours", group: "Colour", help: "Ramp of the acid, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const HIT: f64 = 0.3;
const Y0: f64 = -62.0;
const V0: f64 = 60.0;
const SPREAD: f64 = 0.4;
const DRY: f64 = 0.7;
const GONE: f64 = 2.2;

// the gob, the crown, the hero flash and the lights
const GOB_RX: f64 = 2.6;
const GOB_RY: f64 = 2.8;
const GOB_STRETCH: f64 = 0.0022;
const GOB_GLOW: (f64, f64) = (10.0, 0.45);
const CROWN_R: (f64, f64) = (4.0, 11.0);
const CROWN_H: f64 = 5.0;
const CROWN_RY: f64 = 0.3;
const CROWN_SHED: f64 = 0.09;
const SPIKE_JIT: f64 = 0.18;
const SPIKE_H: (f64, f64) = (4.0, 10.0);
const SPIKE_R: (f64, f64) = (0.85, 1.12);
const HERO: (f64, f64) = (6.0, 6.0);
const HERO_RY: f64 = 2.5;
const HERO_ARM: f64 = 8.0;
const POP_GLOW: (f64, f64) = (4.0, 0.4);
const FLASH: [f64; 3] = [-4.0, 28.0, 0.6];
const BLOOM: [f64; 3] = [-10.0, 56.0, 0.5];
// the pit: how far its width and its glows reach
const PIT_GROW: f64 = 1.02;
const PIT_GLOW: (f64, f64, f64, f64) = (1.4, 10.0, 0.3, -6.0);
const PIT_HEART: (f64, f64, f64) = (0.9, 0.2, 1.0);
const PIT_RIM: (f64, f64) = (8.0, 0.45);
const STAIN_GLOW: (f64, f64) = (5.0, 0.3);
// what the burst throws: drops, sparks and beads off the crown, the sizzle's spit, and the steam
const DROP_SPREAD: f64 = 1.35;
const DROP_SPEED: (f64, f64) = (60.0, 250.0);
const DROP_X: f64 = 3.0;
const BURST_Y: f64 = -2.0;
const SPARK_SPREAD: f64 = 1.2;
const SPARK_SPEED: (f64, f64) = (120.0, 260.0);
const SPARK_LIFE: (f64, f64) = (0.12, 0.3);
const BEAD_VX: (f64, f64) = (30.0, 80.0);
const BEAD_VY: (f64, f64) = (50.0, 130.0);
const SIZZLE_X: f64 = 0.85;
const SIZZLE_Y: (f64, f64) = (-3.6, -1.0);
const SIZZLE_VX: f64 = 40.0;
const SIZZLE_VY: (f64, f64) = (50.0, 110.0);
const STEAM_LIFE: (f64, f64) = (0.5, 0.9);
const STEAM_BIG: (f64, f64) = (1.3, 1.4);
const STEAM_RISE: (f64, f64) = (22.0, 32.0);
const STEAM_LEN: (f64, f64) = (5.0, 10.0);
const STEAM_AMP: (f64, f64) = (1.0, 2.5);
const STEAM_DRIFT: f64 = 4.0;
const STEAM_X: f64 = 10.0;
const STEAM_Y: (f64, f64) = (2.0, 6.0);

struct Wisp {
    x: f64,
    y: f64,
    t0: f64,
    life: f64,
    rise: f64,
    len: f64,
    amp: f64,
    k: f64,
    ph: f64,
    drift: f64,
}

// a curl of steam: thin, pale, quick, fading as it goes
fn wisp(p: &mut Painter, q: &Wisp, t: f64, col: u32) {
    let age = t - q.t0;
    let u = age / q.life;
    if u < 0.0 || u >= 1.0 {
        return;
    }
    let head = q.rise * age;
    let tail = js::max(0.0, head - q.len);
    let fade = smooth(0.0, 0.15, u) * (1.0 - smooth(0.4, 1.0, u));
    let mut h = tail;
    while h <= head {
        let s = (h - tail) / js::max(1.0, head - tail);
        let x = q.x + q.amp * js::sin(h * q.k + q.ph) * (0.2 + s) + q.drift * age;
        p.blend(x, q.y - h, col, fade * js::sin(PI * s) * 0.42);
        h += 0.5;
    }
}

fn steam(wisps: &mut Vec<Wisp>, r: &Rng, t: f64, x: f64, y: f64, big: bool) {
    let life = js::min(r.range(STEAM_LIFE.0, STEAM_LIFE.1) * (if big { STEAM_BIG.0 } else { 1.0 }), DUR - 0.05 - t);
    let rise = r.range(STEAM_RISE.0, STEAM_RISE.1);
    let len = r.range(STEAM_LEN.0, STEAM_LEN.1) * (if big { STEAM_BIG.1 } else { 1.0 });
    let amp = r.range(STEAM_AMP.0, STEAM_AMP.1);
    let k = r.range(0.35, 0.6);
    let ph = r.range(0.0, TAU);
    let drift = r.range(-STEAM_DRIFT, STEAM_DRIFT);
    wisps.push(Wisp { x, y, t0: t, life, rise, len, amp, k, ph, drift });
}

struct Spike {
    a: f64,
    h: f64,
    r: f64,
    shed: bool,
}
struct Stain {
    x: f64,
    t0: f64,
    w: f64,
}
struct Pop {
    x: f64,
    y: f64,
    t0: f64,
}

struct AcidSplash {
    c: Vec<u32>,
    scorch: u32,
    burnt: u32,
    steam_c: u32,
    r: Rng,
    ps: Particles,
    drops: Drops,
    lights: Lights,
    stains: Vec<Stain>,
    wisps: Vec<Wisp>,
    pops: Vec<Pop>,
    spikes: Vec<Spike>,
    pit: Pit,
    n_drops: usize,
    n_sparks: usize,
    sizzle: f64,
    steam: f64,
    rag: Vec<f64>,
    t: f64,
    hit: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let scorch = mix(c[0], hex("#140f0c"), 0.6);
    let burnt = mix(c[1], hex("#2a1a10"), 0.6);
    let steam_c = mix(c[7], hex("#e8ece6"), 0.75);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), ..Default::default() });
    let drops = Drops::new(Some(Box::new(|_| 0.0)));
    let n_spikes = o.num("spikes") as usize;
    let spikes = (0..n_spikes)
        .map(|i| {
            let a = (i as f64 / n_spikes as f64) * TAU + r.range(-SPIKE_JIT, SPIKE_JIT);
            let h = r.range(SPIKE_H.0, SPIKE_H.1);
            let rr = r.range(SPIKE_R.0, SPIKE_R.1);
            Spike { a, h, r: rr, shed: false }
        })
        .collect();
    let seed = o.num("seed");
    let rag = (0..80).map(|i| rand!(i, seed, 5) - 0.5).collect();
    let pit = Pit { w: o.num("pit_width"), depth: o.num("pit_depth") };
    Box::new(AcidSplash { c, scorch, burnt, steam_c, r, ps, drops, lights: Lights::new(), stains: Vec::new(), wisps: Vec::new(), pops: Vec::new(), spikes, rag, pit, n_drops: o.num("drops") as usize, n_sparks: o.num("sparks") as usize, sizzle: o.num("sizzle"), steam: o.num("steam"), t: 0.0, hit: false })
}

// the pit it etches: wider as it spreads, deeper as it eats; the acid's level sinks into it as it boils away
#[derive(Clone, Copy)]
struct Pit {
    w: f64,
    depth: f64,
}
impl Pit {
    fn pw(self, t: f64) -> f64 {
        self.w * ease::out_cubic(clamp01((t - HIT) / SPREAD)) * 1.02
    }
    fn pit_d(self, t: f64) -> f64 {
        self.depth * ease::out_cubic(clamp01((t - HIT) / 1.1))
    }
    fn level(self, t: f64) -> f64 {
        if t < HIT {
            0.0
        } else {
            -1.6 + (self.depth + 1.6) * ease::in_quad(smooth(DRY, GONE, t))
        }
    }
    fn width(self, t: f64) -> f64 {
        let l = self.level(t);
        let w = self.pw(t);
        if l <= 0.0 {
            w
        } else {
            w * js::max(0.0, 1.0 - js::pow(l / js::max(0.1, self.pit_d(t)), 2.0)).sqrt()
        }
    }
}
fn heat(t: f64) -> f64 {
    smooth(HIT, HIT + 0.3, t) * (1.0 - smooth(GONE - 0.3, GONE + 0.25, t))
}
fn gob_y(t: f64) -> f64 {
    Y0 + V0 * t + 0.5 * 950.0 * t * t
}
fn crown_r(t: f64) -> f64 {
    CROWN_R.0 + CROWN_R.1 * ease::out_cubic(clamp01((t - HIT) / 0.16))
}
fn crown_h(t: f64) -> f64 {
    CROWN_H * js::sin(PI * clamp01((t - HIT) / 0.26))
}
fn spike_k(t: f64) -> f64 {
    let u = clamp01((t - HIT - 0.015) / 0.26);
    js::sin(PI * js::pow(u, 0.6))
}
fn tip_of(s: &Spike, t: f64) -> [f64; 4] {
    let r = crown_r(t) * s.r;
    let h = crown_h(t);
    let sn = js::sin(s.a);
    let sh = s.h * spike_k(t);
    let bx = js::cos(s.a) * r;
    let by = sn * r * CROWN_RY - h * (0.75 + 0.25 * sn.abs());
    [bx, by, bx + js::cos(s.a) * sh * 0.55, by - sh]
}

// where the crown's spikes have their bases and tips over `[t0, t1]`, whatever their angle, height and width: the
// cells they and their bead cover, and the tips alone, as `[x0, y0, x1, y1]`
fn tips(t0: f64, t1: f64) -> ([f64; 4], [f64; 4]) {
    let (mut all, mut tip) = ([f64::MAX, f64::MAX, f64::MIN, f64::MIN], [f64::MAX, f64::MAX, f64::MIN, f64::MIN]);
    let see = |b: &mut [f64; 4], x: f64, y: f64| *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    for i in 0..=32 {
        let t = t0 + (t1 - t0) * i as f64 / 32.0;
        for k in 0..72 {
            for h in [SPIKE_H.0, SPIKE_H.1] {
                for r in [SPIKE_R.0, SPIKE_R.1] {
                    let [bx, by, tx, ty] = tip_of(&Spike { a: TAU * k as f64 / 72.0, h, r, shed: false }, t);
                    for [x, y] in [[bx, by], [bx + 1.0, by], [tx, ty - 1.0], [tx + 1.0, ty - 1.0]] {
                        see(&mut all, x, y);
                    }
                    see(&mut tip, tx, ty - 1.0);
                    see(&mut tip, tx + 1.0, ty - 1.0);
                }
            }
        }
    }
    (all, tip)
}

// the gob falling in, the crown and its beads, the drops, sparks and steam, the pit and its glow, and the lights
fn geometry(o: &Opts) -> Geometry {
    let (w, depth) = (o.num("pit_width") * PIT_GROW, o.num("pit_depth"));
    let gob = |t: f64| {
        let st = 1.0 + (V0 + 950.0 * t) * GOB_STRETCH;
        let (y, ry, rx) = (gob_y(t), GOB_RY * st, GOB_RX / st.sqrt());
        box_reach(-rx - 1.0, y - ry - 14.0, rx + 1.0, y + ry + 1.0).union(glow_reach(0.0, y, GOB_GLOW.0, GOB_GLOW.1))
    };
    let crown = CROWN_R.0 + CROWN_R.1;
    let mut e = gob(0.0).union(gob(HIT)).union(box_reach(-crown, -(CROWN_RY * crown + CROWN_H), crown, CROWN_RY * crown));
    e = e.union(ellipse_reach(0.0, -2.0, HERO.0 + HERO.1, HERO_RY)).union(glow_reach(0.0, -4.0, 4.0 + HERO_ARM * 2.0, 0.6));
    for [y, r, k] in [FLASH, BLOOM] {
        e = e.union(glow_reach(0.0, y, r, k));
    }
    // the pit, its acid and its glows
    e = e.union(box_reach(-(w + 2.0), -2.0, w + 2.0, depth + 2.5));
    e = e.union(glow_reach(w, -1.0, PIT_RIM.0, PIT_RIM.1)).union(glow_reach(-w, -1.0, PIT_RIM.0, PIT_RIM.1));
    e = e.union(glow_reach(0.0, PIT_GLOW.3, w * PIT_GLOW.0 + PIT_GLOW.1, PIT_GLOW.2));
    e = e.union(glow_reach(0.0, 1.0, w * PIT_HEART.0, PIT_HEART.1));
    // beads spitting off the surface, and the sparks of their pops
    let pop = SIZZLE_X * w;
    let mut thrown = Extent::ZERO;
    if o.num("sizzle") > 0.0 {
        e = e.union(box_reach(-pop, SIZZLE_Y.0, pop, depth).grow(3.5));
        let spit = grid_launches([-SIZZLE_VX, SIZZLE_VX], [-SIZZLE_VY.1, -SIZZLE_VY.0]);
        thrown = thrown.union(drops_reach([-pop, pop], [SIZZLE_Y.0, SIZZLE_Y.1], &spit, &[1.0], 0.0));
    }
    if o.num("drops") > 0.0 {
        let burst = polar_launches([-PI / 2.0 - DROP_SPREAD, -PI / 2.0 + DROP_SPREAD], [DROP_SPEED.0, DROP_SPEED.1]);
        thrown = thrown.union(drops_reach([-DROP_X, DROP_X], [BURST_Y; 2], &burst, &[1.0, 2.0], 0.0));
    }
    if o.num("spikes") > 0.0 {
        let (all, _) = tips(HIT, HIT + 0.27);
        e = e.union(box_reach(all[0], all[1], all[2], all[3]));
        // a bead leaves a tip with the side it is on
        let (_, shed) = tips(HIT + CROWN_SHED, HIT + CROWN_SHED + SIM_STEP);
        let right = grid_launches([BEAD_VX.0, BEAD_VX.1], [-BEAD_VY.1, -BEAD_VY.0]);
        let b = drops_reach([0.0, shed[2]], [shed[1], shed[3]], &right, &[1.0, 2.0], 0.0);
        thrown = thrown.union(b).union(Extent::new(b.r, b.t, b.l, b.b));
    }
    e = e.union(thrown);
    if o.num("sparks") > 0.0 {
        e = e.union(spark(&Fly::at(0.0, BURST_Y, SPARK_LIFE.1).polar([-PI / 2.0 - SPARK_SPREAD, -PI / 2.0 + SPARK_SPREAD], [SPARK_SPEED.0, SPARK_SPEED.1]), 0.0));
    }
    // steam curls up off the burst, the landings and the pit
    let life = STEAM_LIFE.1 * STEAM_BIG.0;
    let sx = STEAM_X.max(thrown.l.max(thrown.r) - DROP_R).max(0.9 * w) + STEAM_AMP.1 * 1.2 + STEAM_DRIFT * life;
    e = e.union(box_reach(-sx, -(STEAM_Y.1 + STEAM_RISE.1 * life), sx, 0.0));
    e.slack().geometry()
}

impl AcidSplash {
    fn depth(&self, x: f64) -> f64 {
        let t = self.t;
        let w = self.pit.pw(t);
        let d = x.abs() / js::max(1.0, w);
        if d >= 1.0 {
            return -1.0;
        }
        let k = (js::round(x) + 200.0) % 80.0;
        let rag = if k >= 0.0 { self.rag[k as usize] } else { f64::NAN };
        self.pit.pit_d(t) * (1.0 - d * d).sqrt() + rag * 0.9
    }

    // the crown: a thin cup wall rising round the impact, a bright rim, spikes off the rim with beads on their tips
    fn crown(&self, p: &mut Painter, back: bool) {
        let (c, t) = (&self.c, self.t);
        if t < HIT || t > HIT + 0.27 {
            return;
        }
        let r = crown_r(t);
        let h = crown_h(t);
        let ry = r * CROWN_RY;
        let mut x = (-r).floor();
        while x <= r.ceil() {
            let cc = (x + 0.5) / r;
            if cc.abs() > 1.0 {
                x += 1.0;
                continue;
            }
            let e = (1.0 - cc * cc).sqrt();
            let yb = (if back { -ry } else { ry }) * e;
            let hh = h * (0.75 + 0.25 * e);
            let mut y = (yb - hh).floor();
            while y <= js::round(yb) {
                let rim = y == (yb - hh).floor();
                if rim {
                    p.px(x, y, if back { c[5] } else if cc < 0.1 { c[7] } else { c[6] });
                } else {
                    p.blend(x, y, c[(if cc < -0.25 { 5 } else if cc > 0.45 { 3 } else { 4 }) - (if back { 1 } else { 0 })], if back { 0.55 } else { 0.7 });
                }
                y += 1.0;
            }
            x += 1.0;
        }
        for s in &self.spikes {
            if (js::sin(s.a) < 0.0) != back {
                continue;
            }
            let [bx, by, tx, ty] = tip_of(s, t);
            p.line(bx, by, tx, ty, if back { c[4] } else { c[6] }, 1.0);
            p.line(bx + 1.0, by, (bx + tx) / 2.0 + 0.5, (by + ty) / 2.0, if back { c[3] } else { c[5] }, 1.0);
            if !s.shed {
                p.px(tx, ty - 1.0, if back { c[5] } else { c[7] });
                p.px(tx + 1.0, ty - 1.0, c[5]);
            }
        }
    }
}

impl Sim for AcidSplash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let pit = self.pit;
        let c = self.c.clone();
        let r = self.r.clone();
        let f = js::min(1.0, dt * 120.0);
        if !self.hit && t >= HIT {
            self.hit = true;
            self.lights.add(0.0, FLASH[0], FLASH[1], WHITE, FLASH[2], 0.08);
            self.lights.add(0.0, BLOOM[0], BLOOM[1], c[5], BLOOM[2], 0.6);
            for _ in 0..self.n_drops {
                let a = -PI / 2.0 + r.range(-DROP_SPREAD, DROP_SPREAD);
                let sp = r.range(DROP_SPEED.0, DROP_SPEED.1);
                let x = r.range(-DROP_X, DROP_X);
                let s = if r.chance(0.3) { 2.0 } else { 1.0 };
                self.drops.add(x, BURST_Y, js::cos(a) * sp, js::sin(a) * sp, s, 0.0);
            }
            for _ in 0..self.n_sparks {
                let a = -PI / 2.0 + r.range(-SPARK_SPREAD, SPARK_SPREAD);
                let sp = r.range(SPARK_SPEED.0, SPARK_SPEED.1);
                let life = r.range(SPARK_LIFE.0, SPARK_LIFE.1);
                self.ps.spawn(P::SPARK, 0.0, BURST_Y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..5 {
                let x = r.range(-STEAM_X, STEAM_X);
                let y = -r.range(STEAM_Y.0, STEAM_Y.1);
                steam(&mut self.wisps, &r, t, x, y, true);
            }
        }
        // beads break off the crown's spikes as they peak
        if self.hit {
            for s in self.spikes.iter_mut() {
                if !s.shed && t > HIT + CROWN_SHED {
                    s.shed = true;
                    let [_, _, tx, ty] = tip_of(s, t);
                    let vx = js::cos(s.a) * r.range(BEAD_VX.0, BEAD_VX.1);
                    let vy = -r.range(BEAD_VY.0, BEAD_VY.1);
                    let sz = if r.chance(0.4) { 2.0 } else { 1.0 };
                    self.drops.add(tx, ty - 1.0, vx, vy, sz, 0.0);
                }
            }
        }
        {
            let (stains, wisps) = (&mut self.stains, &mut self.wisps);
            self.drops.update(dt, |d, _g| {
                // a drop that lands eats a little spot into the floor and hisses
                if d.x.abs() > pit.pw(t) {
                    let w = d.s * 0.8 + r.range(0.3, 1.2);
                    stains.push(Stain { x: d.x, t0: t, w });
                }
                if t < GONE {
                    steam(wisps, &r, t, d.x, -1.0, false);
                }
            });
        }
        // the acid sizzles: tiny bright beads spit off it, pops flash on its surface, steam curls off it and the pit
        let lv = pit.level(t);
        let w2 = pit.width(t);
        if t > HIT + 0.15 && t < GONE && w2 > 2.0 {
            if r.chance(self.sizzle * f) {
                let x = r.range(-SIZZLE_X, SIZZLE_X) * w2;
                let y = js::min(lv, self.depth(x)) - 1.0;
                self.pops.push(Pop { x, y, t0: t });
                let mut j = 0.0;
                loop {
                    let lim = r.int(1.0, 3.0);
                    if !(j < lim) {
                        break;
                    }
                    let vx = r.range(-SIZZLE_VX, SIZZLE_VX);
                    let vy = -r.range(SIZZLE_VY.0, SIZZLE_VY.1);
                    self.drops.add(x, js::min(y - 1.0, -1.0), vx, vy, 1.0, 0.0);
                    j += 1.0;
                }
            }
            if r.chance(self.steam * f) {
                let x = r.range(-0.9, 0.9) * w2;
                let big = r.chance(0.25);
                steam(&mut self.wisps, &r, t, x, js::min(lv, 0.0) - 1.0, big);
            }
        }
        // the pit keeps smoking a while after the acid is gone
        if t > GONE - 0.2 && t < DUR - 0.5 && r.chance(0.08 * f) {
            let x = r.range(-0.7, 0.7) * pit.pw(t);
            steam(&mut self.wisps, &r, t, x, 0.0, false);
        }
        self.pops.retain(|q| !(t - q.t0 > 0.1));
        self.wisps.retain(|q| !(t - q.t0 > q.life));
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let fade = 1.0 - smooth(DUR - 0.6, DUR - 0.08, t);
        let hk = heat(t);
        let w = self.pit.pw(t);
        let lv = self.pit.level(t);
        // spatter spots etched round it
        for s in &self.stains {
            let age = t - s.t0;
            let k = 1.0 - smooth(1.0, 1.8, age);
            let col = if age < 0.15 {
                c[7]
            } else if age < 0.5 {
                c[6]
            } else if age < 0.9 {
                c[4]
            } else {
                self.burnt
            };
            let mut x = (s.x - s.w).floor();
            while x <= (s.x + s.w).ceil() {
                p.dot(x, 0.0, if (x - s.x).abs() < s.w * 0.5 { self.scorch } else { col }, k * fade);
                x += 1.0;
            }
            if age < 0.5 {
                p.glow(s.x, -1.0, STAIN_GLOW.0, c[5], STAIN_GLOW.1 * (1.0 - age / 0.5));
            }
        }
        self.crown(p, true);
        if t > HIT && w > 1.0 {
            // the pit: an etched bowl in the floor
            let mut x = (-w).floor() - 1.0;
            while x <= w.ceil() + 1.0 {
                let dp = self.depth(x + 0.5);
                if dp < 0.0 {
                    x += 1.0;
                    continue;
                }
                let bottom = js::max(0.0, js::round(dp));
                let edge = (x + 0.5).abs() / w > 0.88;
                let mut y = 0.0;
                while y <= bottom {
                    p.dot(x, y, if y == bottom { if hk > 0.5 { c[6] } else if hk > 0.15 { c[4] } else { self.burnt } } else { self.scorch }, fade);
                    y += 1.0;
                }
                p.dot(x, bottom + 1.0, if hk > 0.5 { c[5] } else if hk > 0.15 { c[3] } else { self.scorch }, fade * 0.8);
                if edge {
                    p.dot(x, -1.0, if hk > 0.4 { c[7] } else if hk > 0.1 { c[5] } else { self.burnt }, fade);
                }
                x += 1.0;
            }
            for sd in [-1.0, 1.0] {
                p.glow(sd * w, -1.0, PIT_RIM.0, c[6], PIT_RIM.1 * hk);
            }
            // the acid in it: a bright skin shimmering on top, darker as it deepens, sinking as it boils off
            if t < GONE {
                let mut x = (-w).floor();
                while x <= w.ceil() {
                    let dp = self.depth(x + 0.5);
                    if dp < 0.0 {
                        x += 1.0;
                        continue;
                    }
                    let d = (x + 0.5).abs() / w;
                    let dome = if lv < 0.0 { js::round(lv * js::max(0.0, 1.0 - d * d).sqrt()) } else { js::round(lv) };
                    let bottom = js::round(dp);
                    if dome > bottom {
                        x += 1.0;
                        continue;
                    }
                    let n = noise(x * 0.25 - t * 2.4, 3.0) + noise(x * 0.1 + t * 1.4, 5.0) * 0.6;
                    let mut y = dome;
                    while y <= bottom {
                        let col = if y == dome {
                            if n > 0.7 {
                                c[7]
                            } else {
                                c[6]
                            }
                        } else if y == dome + 1.0 {
                            if n > 0.2 {
                                c[5]
                            } else {
                                c[4]
                            }
                        } else if y >= bottom {
                            c[3]
                        } else {
                            c[4]
                        };
                        p.px(x, y, col);
                        y += 1.0;
                    }
                    x += 1.0;
                }
            }
            p.glow(0.0, PIT_GLOW.3, w * PIT_GLOW.0 + PIT_GLOW.1, c[4], PIT_GLOW.2 * hk * (0.85 + 0.15 * js::sin(t * 9.0)));
            p.glow(0.0, 1.0, w * PIT_HEART.0, c[6], PIT_HEART.1 * hk);
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // the gob: a teardrop stretched by its fall, lit on its upper left, a trail of droplets above it
        if t < HIT {
            let y = gob_y(t);
            let v = V0 + 950.0 * t;
            let st = 1.0 + v * GOB_STRETCH;
            let rx = GOB_RX / st.sqrt();
            let ry = GOB_RY * st;
            p.shade(-rx - 1.0, y - ry - 4.0, rx + 1.0, y + ry + 1.0, |x, yy, out| {
                let dx = x / rx;
                let dy = (yy - y) / ry;
                let tail = dy < 0.0 && x.abs() < rx * (1.0 + dy * 0.9) + 0.4 && dy > -1.7;
                let d = dx * dx + dy * dy;
                if d > 1.25 && !tail {
                    return 0;
                }
                out.c = if d > 1.0 && !tail {
                    c[2]
                } else if dx < -0.2 && dy < -0.1 {
                    c[7]
                } else if dy > 0.45 {
                    c[4]
                } else {
                    c[5]
                };
                0
            });
            p.px(-1.0, y - ry * 0.3, WHITE);
            for i in 1..=3 {
                let i = i as f64;
                p.dot(0.0, y - ry - 2.0 - i * 4.0, c[5], 1.0 - i * 0.25);
            }
            p.glow(0.0, y, GOB_GLOW.0, c[5], GOB_GLOW.1);
        }
        self.crown(p, false);
        // the hero frame: a white burst where it lands
        let e = t - HIT;
        if (0.0..0.07).contains(&e) {
            let k = 1.0 - e / 0.07;
            p.ellipse(0.0, -2.0, HERO.0 + HERO.1 * (1.0 - k), HERO_RY, if k > 0.5 { WHITE } else { c[7] }, 1.0);
            sparkle(p, 0.0, -4.0, HERO_ARM * k, c[7], c[6], 0.6);
        }
        // sizzle: tiny star flashes where beads spit off the surface
        for q in &self.pops {
            let k = (t - q.t0) / 0.1;
            p.px(q.x, q.y, WHITE);
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, -1.0]] {
                p.dot(q.x + dx * (1.0 + k * 2.0), q.y + dy * (1.0 + k * 2.0), c[7], 1.0 - k);
            }
            p.glow(q.x, q.y, POP_GLOW.0, c[6], POP_GLOW.1 * (1.0 - k));
        }
        p.on(Layer::Front);
        for q in &self.wisps {
            wisp(p, q, t, self.steam_c);
        }
        p.on(Layer::Base);
        self.drops.draw(p, c);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
