// The pop (a white disc, a fast ring, sparks bursting, short arcs crawling the area as it dies away) follows
// Sprite Fusion's open-source lightning impact (https://www.spritefusion.com/pixel-art-vfx/lightning),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{arc_grow, bolt_dev, stroke_arc};
use pixelfx::core::bounds::{ellipse_reach, glow_reach, halo_reach, mote, rect, reach, smoke, spark, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "EMP blast",
        desc: "A disc charge ticks, pops white, and a bubble of rolling scanlines swells out with arcs crawling its skin; it strobes, tears and shorts out into falling dead pixels.",
        tags: &["scifi", "emp", "pulse", "shockwave", "electric", "grenade", "glitch", "one-shot"],
        canvas: reach!(extent),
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
            "bubble_glow": 1,
            "arcs_glow": 1,
            "pop_glow": 1,
            "short_out_glow": 1,
            "seed": 33
        }"##,
        steps: &[("arcs", Step::Num(0.1))],
        controls: &[
            Control { key: "radius", label: "Radius", group: "Bubble", help: "How far the bubble swells.", kind: ControlKind::Num { min: 24.0, max: 60.0, step: 1.0 } },
            Control { key: "tears", label: "Scanline tears", group: "Bubble", help: "Rows torn sideways across the bubble each frame.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control::glow("bubble_glow", "Bubble"),
            Control { key: "arcs", label: "Skin arcs", group: "Arcs", help: "How often arcs crawl over the bubble's skin.", kind: ControlKind::Num { min: 0.2, max: 3.0, step: 0.1 } },
            Control::glow("arcs_glow", "Arcs"),
            Control { key: "bolts", label: "Discharge bolts", group: "Pop", help: "Thick arcs in the star that bursts from the pop.", kind: ControlKind::Count { min: 2, max: 14 } },
            Control { key: "sparks", label: "Pop sparks", group: "Pop", help: "Sparks thrown out by the pop.", kind: ControlKind::Count { min: 0, max: 160 } },
            Control::glow("pop_glow", "Pop"),
            Control { key: "dead", label: "Dead pixels", group: "Short-out", help: "Pixels that fall away when the bubble shorts out.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control::glow("short_out_glow", "Short-out"),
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

// where the charge, the pop and the sparks start, and how far the bubble keeps swelling after it has grown
const HEART_Y: f64 = -7.0;
const SWELL: f64 = 0.04;
// the floor ellipse's squash, in the bubble and in the shock ring
const FLAT: f64 = 0.16;
// the charge: a disc that swells to 1 + CHARGE_GROW, arcs from its rim (a gap and a length out)
const CHARGE_GROW: f64 = 3.2;
const CHARGE_GAP: f64 = 2.0;
const CHARGE_LEN: [f64; 2] = [2.0, 6.0];
const CHARGE_JAG: f64 = 0.4;
const CHARGE_DEPTH: f64 = 2.0;
const CHARGE_ARC: [f64; 2] = [0.5, 0.7];
// the streaks that rush in: how far out, how flat their ring, where it is centred, how long their trail
const STREAK_D: [f64; 2] = [16.0, 40.0];
const STREAK_SQUASH: f64 = 0.7;
const STREAK_Y: f64 = -5.0;
const STREAK_TRAIL: f64 = 7.0;
// the pop: a disc (radius at the start, at the end), the shock ring (start, past the bubble, thickness), the flare
const POP_DISC: [f64; 2] = [12.0, 3.0];
const SHOCK: [f64; 3] = [6.0, 14.0, 3.0];
const FLARE_ARM: f64 = 10.0;
// the discharge: bolt length (least, and what chance adds), its peak overshoot, jag, depth, weight
const STAR_LEN: [f64; 2] = [20.0, 16.0];
const STAR_PEAK: f64 = 1.14;
const STAR_JAG: f64 = 0.28;
const STAR_DEPTH: f64 = 4.0;
const STAR_W: f64 = 1.3;
// the arcs on the skin and the crackle at the break
const SKIN_JAG: f64 = 0.3;
const CRACKLE_JAG: f64 = 0.35;
const ARC_DEPTH: f64 = 4.0;
const ARC_W: f64 = 0.8;
const SKIN_SPAN: f64 = 0.6;
const CRACKLE_IN: f64 = 0.6;
// particles of the pop: motes and sparks (speed, life), the skin's sparks (vx, vy, life), the fizz
const MOTE_V: [f64; 2] = [50.0, 150.0];
const MOTE_LIFE: [f64; 2] = [0.3, 0.6];
const SPARK_V: [f64; 2] = [90.0, 220.0];
const SPARK_LIFE: [f64; 2] = [0.2, 0.6];
const SKIN_SPARK: ([f64; 2], [f64; 2], [f64; 2]) = ([-80.0, 80.0], [-90.0, 10.0], [0.15, 0.3]);
const FIZZ_Y: f64 = -3.0;
const FIZZ: ([f64; 2], [f64; 2], [f64; 2]) = ([-60.0, 60.0], [40.0, 120.0], [0.15, 0.3]);
// the smoke: x spread, vx spread, rise, life, size, and the smoke's y
struct Plume {
    x: f64,
    vx: f64,
    rise: [f64; 2],
    life: [f64; 2],
    size: [f64; 2],
}
const POP_PLUME: Plume = Plume { x: 3.0, vx: 12.0, rise: [10.0, 24.0], life: [1.0, 1.6], size: [2.5, 4.0] };
const BREAK_PLUME: Plume = Plume { x: 3.0, vx: 6.0, rise: [8.0, 18.0], life: [0.8, 1.2], size: [2.0, 3.4] };
const PLUME_Y: f64 = -4.0;
// the dead pixels: where on the bubble, speed, rise, life, gravity, size
const DEAD_D: f64 = 0.6;
const DEAD_V: [f64; 2] = [5.0, 25.0];
const DEAD_RISE: f64 = 20.0;
const DEAD_LIFE: [f64; 2] = [0.4, 1.0];
const DEAD_G: f64 = 60.0;
const DEAD_SIZE: f64 = 2.0;
// the light of the break, which has no drawn source (y and radius times the bubble's, strength)
const BREAK_LIGHT: [f64; 3] = [0.4, 1.3, 0.8];

// the charge, the pop (a disc, the ring, the flare, the bolts), the bubble and its tears, the arcs on its skin and
// the crackle at the break (a bolt strays at most `bolt_dev` from its chord), the pop's sparks and motes, the
// smoke, the dead pixels, the break's light and what throws light (the charge, bubble, pop, arcs and dead pixels)
// and where it reaches; the pixels that can sit within one block of the halo's cells: a spark's line, a mote, an
// arc's body, the rim, the pop's disc
const SPARK_PX: f64 = 10.0;
const MOTE_PX: f64 = 4.0;
const ARC_PX: f64 = 30.0;
const RIM_PX: f64 = 400.0;
const POP_PX: f64 = 500.0;
const DEAD_PX: f64 = 6.0;
fn extent(o: &Opts) -> Extent {
    let rm = o.num("radius");
    let (bg, ag, pg, sg) = (o.num("bubble_glow"), o.num("arcs_glow"), o.num("pop_glow"), o.num("short_out_glow"));
    let rb = rm * (1.0 + SWELL);
    let bubble = rect([-rb, rb], [-rb, 0.0]);
    let charge_far = 1.0 + CHARGE_GROW + CHARGE_GAP + CHARGE_LEN[1];
    let star = (STAR_LEN[0] + STAR_LEN[1]) * STAR_PEAK;
    let rr = SHOCK[0] + rm + SHOCK[1];
    let skin = bubble.grow(bolt_dev(SKIN_SPAN * rb, SKIN_JAG, ARC_DEPTH) + arc_grow(ARC_W));
    let crackle = bubble.grow(bolt_dev((1.0 - CRACKLE_IN + CRACKLE_IN * 0.5) * rb, CRACKLE_JAG, ARC_DEPTH) + arc_grow(ARC_W));
    let charge = Extent::point(0.0, HEART_Y).grow(charge_far + bolt_dev(CHARGE_GAP + CHARGE_LEN[1], CHARGE_JAG, CHARGE_DEPTH) + arc_grow(CHARGE_ARC[0]));
    let streaks = rect([-STREAK_D[1], STREAK_D[1]], [STREAK_Y - STREAK_D[1] * STREAK_SQUASH, STREAK_Y]).grow(STREAK_TRAIL + 1.0);
    let rim = rect([-rb, rb], [-rb, FLAT * rb]).grow(2.0);
    let star_box = rect([-star, star], [HEART_Y - star, -1.0]).grow(bolt_dev(star, STAR_JAG, STAR_DEPTH) + arc_grow(STAR_W));
    let pop_disc = reach(0.0, HEART_Y, POP_DISC[0] + POP_DISC[1]).union(reach(0.0, HEART_Y, FLARE_ARM));
    let ring = ellipse_reach(0.0, 0.0, rr, FLAT * rr).grow(1.0);
    let spark_pop = spark(&Fly::at(0.0, HEART_Y, SPARK_LIFE[1]).polar([-PI, 0.0], SPARK_V), 0.0);
    let spark_skin = spark(&Fly::over([-rb, rb], [-rb, 0.0], SKIN_SPARK.0, SKIN_SPARK.1, SKIN_SPARK.2[1]), 0.0);
    let spark_fizz = spark(&Fly::over([-3.0, 3.0], [FIZZ_Y; 2], FIZZ.0, [-FIZZ.1[1], -FIZZ.1[0]], FIZZ.2[1]), 0.0);
    let motes = mote(&Fly::at(0.0, HEART_Y, MOTE_LIFE[1]).polar([-PI, 0.0], MOTE_V), 0.8);
    let plume = |p: &Plume, big: bool| smoke(&Fly::over([-p.x, p.x], [PLUME_Y; 2], [-p.vx, p.vx], [-p.rise[1], -p.rise[0]], p.life[1]), p.size[1], big);
    let fall = DEAD_RISE * DEAD_RISE / (2.0 * DEAD_G) + 0.5;
    let dead = rect([-(rb + DEAD_V[1]), rb + DEAD_V[1]], [-(rb + fall), -1.0]).grow(DEAD_SIZE + 1.0);
    Extent::point(0.0, HEART_Y)
        .grow(1.0 + CHARGE_GROW + 1.0)
        .union(charge)
        .union(halo_reach(charge, ARC_PX, bg))
        .union(streaks)
        .union(halo_reach(streaks, SPARK_PX, bg))
        .union(rim)
        .union(halo_reach(rim, RIM_PX, bg))
        .union(pop_disc)
        .union(halo_reach(pop_disc, POP_PX, pg))
        .union(ring)
        .union(halo_reach(ring, RIM_PX, pg))
        .union(star_box)
        .union(halo_reach(star_box, ARC_PX, pg))
        .union(skin)
        .union(halo_reach(skin, ARC_PX, ag))
        .union(crackle)
        .union(halo_reach(crackle, ARC_PX, ag))
        .union(motes)
        .union(halo_reach(motes, MOTE_PX, pg))
        .union(spark_pop)
        .union(halo_reach(spark_pop, SPARK_PX, pg))
        .union(spark_skin)
        .union(halo_reach(spark_skin, SPARK_PX, pg))
        .union(spark_fizz)
        .union(halo_reach(spark_fizz, SPARK_PX, pg))
        .union(plume(&POP_PLUME, false))
        .union(plume(&BREAK_PLUME, false))
        .union(dead)
        .union(halo_reach(dead, DEAD_PX, sg))
        .union(glow_reach(0.0, -rb * BREAK_LIGHT[0], rb * BREAK_LIGHT[1], BREAK_LIGHT[2] * sg))
}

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
    short_out_glow: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
        haze: Some(c[5]),
        ..Default::default()
    });
    // the charge's streaks are the bubble's, the pop's sparks and motes the pop's
    ps.glow[P::STREAK as usize] = o.num("bubble_glow");
    for k in [P::SPARK, P::MOTE] {
        ps.glow[k as usize] = o.num("pop_glow");
    }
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
        short_out_glow: o.num("short_out_glow"),
    })
}

impl Emp {
    fn radius(&self) -> f64 {
        let t = self.t;
        if t < POP {
            0.0
        } else {
            self.rm * (0.12 + 0.88 * ease::out_expo(clamp01((t - POP) / GROW))) * (1.0 + SWELL * clamp01((t - POP - GROW) / 0.8))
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
        let r = 1.0 + CHARGE_GROW * k * k;
        let tick = js::sin(TAU * (2.0 * t + 10.0 * t * t)) > 0.0;
        p.circle(0.0, HEART_Y, r + 1.0, c[4], 1.0);
        p.circle(0.0, HEART_Y, r, if tick { WHITE } else { c[6] }, 1.0);
        let f = (t * 30.0).floor();
        let rr = Rng::new(self.seed * 97.0 + f);
        let mut i = 0.0;
        while i < 1.0 + (k * 3.0).floor() {
            let a = rr.range(0.0, TAU);
            let l = r + CHARGE_GAP + rr.range(CHARGE_LEN[0], CHARGE_LEN[1]) * k;
            let path = bolt(&rr, js::cos(a) * r, HEART_Y + js::sin(a) * r, js::cos(a) * l, HEART_Y + js::sin(a) * l, CHARGE_JAG, CHARGE_DEPTH);
            stroke_arc(p, &path, &[c[2], c[5]], CHARGE_ARC[1], CHARGE_ARC[0]);
            i += 1.0;
        }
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
            y += 1.0;
        }
        if near {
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
            let d = r.range(STREAK_D[0], STREAK_D[1]);
            let tt = r.range(0.14, 0.22);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, js::cos(a) * d, STREAK_Y + js::sin(a) * d * STREAK_SQUASH, -js::cos(a) * v, -js::sin(a) * v * STREAK_SQUASH, tt, col, 1.0, 0.0, 0);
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
                let l = (STAR_LEN[0] + STAR_LEN[1] * rand!(seed, fi, 5)) * js::max(0.15, len);
                self.star.push(bolt(r, 0.0, HEART_Y, js::cos(a) * l, js::min(-1.0, HEART_Y + js::sin(a) * l), STAR_JAG, STAR_DEPTH));
            }
        }
        if sa >= 0.26 {
            self.star.clear();
        }
        if t >= POP && !self.popped {
            self.popped = true;
            for _ in 0..16 {
                let a = r.range(-PI, 0.0);
                let sp = r.range(MOTE_V[0], MOTE_V[1]);
                let life = r.range(MOTE_LIFE[0], MOTE_LIFE[1]);
                let col = r.pick(&[WHITE, c[6], c[5]]);
                self.ps.spawn(P::MOTE, 0.0, HEART_Y, js::cos(a) * sp, js::sin(a) * sp, life, col, 0.8, 0.0, 0);
            }
            for _ in 0..self.sparks {
                let a = r.range(-PI, 0.0);
                let sp = r.range(SPARK_V[0], SPARK_V[1]);
                let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                self.ps.spawn(P::SPARK, 0.0, HEART_Y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..6 {
                let x = r.range(-POP_PLUME.x, POP_PLUME.x);
                let vx = r.range(-POP_PLUME.vx, POP_PLUME.vx);
                let vy = -r.range(POP_PLUME.rise[0], POP_PLUME.rise[1]);
                let life = r.range(POP_PLUME.life[0], POP_PLUME.life[1]);
                let sz = r.range(POP_PLUME.size[0], POP_PLUME.size[1]);
                let dl = r.range(0.05, 0.3);
                self.ps.spawn(P::SMOKE, x, PLUME_Y, vx, vy, life, hex("#3c3a52"), sz, dl, 0);
            }
        }
        // arcs crawl over the bubble's skin, faster as it fails
        if self.popped && !self.broke && t >= self.next_arc {
            self.next_arc = t + (if t > STROBE { r.range(0.02, 0.05) } else { r.range(0.05, 0.11) }) / self.arc_rate;
            let rad = self.radius();
            let a0 = r.range(0.1, PI - 0.1);
            let a1 = a0 + r.sign() * r.range(0.25, SKIN_SPAN);
            let rr = rad * r.range(0.92, 1.0);
            let pts = bolt(r, js::cos(a0) * rr, -js::sin(a0) * rr, js::cos(a1) * rr, -js::max(0.05, js::sin(a1)) * rr, SKIN_JAG, ARC_DEPTH);
            let life = r.range(0.05, 0.1);
            self.arcs.push(Arc { t, pts, life });
            if r.chance(0.35) {
                let vx = r.range(SKIN_SPARK.0[0], SKIN_SPARK.0[1]);
                let vy = r.range(SKIN_SPARK.1[0], SKIN_SPARK.1[1]);
                let life = r.range(SKIN_SPARK.2[0], SKIN_SPARK.2[1]);
                self.ps.spawn(P::SPARK, js::cos(a1) * rr, -js::max(0.05, js::sin(a1)) * rr, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if t >= BREAK && !self.broke {
            self.broke = true;
            // it shorts out: the skin bursts into dead pixels, a last crackle, the charge smokes
            let rad = self.radius();
            // the break's light has no drawn source: a raw glow at the short-out's strength
            self.lights.add(0.0, -rad * BREAK_LIGHT[0], rad * BREAK_LIGHT[1], c[5], BREAK_LIGHT[2] * self.short_out_glow, 0.3);
            for _ in 0..self.n_dead {
                let a = r.range(0.05, PI - 0.05);
                let d = rad * r.range(DEAD_D, 1.0);
                let vx = js::cos(a) * r.range(DEAD_V[0], DEAD_V[1]);
                let vy = -r.range(0.0, DEAD_RISE);
                let life = r.range(DEAD_LIFE[0], DEAD_LIFE[1]);
                let s = if r.chance(0.3) { 2.0 } else { 1.0 };
                let col = r.pick(&[WHITE, c[6], c[5], c[4]]);
                let ph = r.range(0.0, 9.0);
                self.dead.push(Dead { x: js::cos(a) * d, y: -js::sin(a) * d, vx, vy, life, s, c: col, ph });
            }
            for _ in 0..6 {
                let a0 = r.range(0.1, PI - 0.1);
                let a1 = a0 + r.range(-0.5, 0.5);
                let pts = bolt(r, js::cos(a0) * rad, -js::sin(a0) * rad, js::cos(a1) * rad * CRACKLE_IN, -js::max(0.05, js::sin(a1)) * rad * CRACKLE_IN, CRACKLE_JAG, ARC_DEPTH);
                self.arcs.push(Arc { t, pts, life: 0.1 });
            }
            for _ in 0..8 {
                let x = r.range(-BREAK_PLUME.x, BREAK_PLUME.x);
                let vx = r.range(-BREAK_PLUME.vx, BREAK_PLUME.vx);
                let vy = -r.range(BREAK_PLUME.rise[0], BREAK_PLUME.rise[1]);
                let life = r.range(BREAK_PLUME.life[0], BREAK_PLUME.life[1]);
                let sz = r.range(BREAK_PLUME.size[0], BREAK_PLUME.size[1]);
                let dl = r.range(0.0, 0.35);
                self.ps.spawn(P::SMOKE, x, PLUME_Y, vx, vy, life, hex("#2f2c3c"), sz, dl, 0);
            }
        }
        // the dead charge fizzes now and then
        if self.broke && t < DUR - 0.8 && r.chance(0.05) {
            let x = r.range(-3.0, 3.0);
            let vx = r.range(-FIZZ.0[1], FIZZ.0[1]);
            let vy = -r.range(FIZZ.1[0], FIZZ.1[1]);
            let life = r.range(FIZZ.2[0], FIZZ.2[1]);
            self.ps.spawn(P::SPARK, x, FIZZ_Y, vx, vy, life, WHITE, 1.0, 0.0, 0);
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
            d.vy += DEAD_G * dt;
            d.x += d.vx * dt;
            d.y = js::min(-1.0, d.y + d.vy * dt);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        p.glowing(o.num("bubble_glow"), |p| self.bubble(p, false));
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (t, c) = (self.t, &self.c);
        p.glowing(o.num("bubble_glow"), |p| {
            self.charge(p);
            self.bubble(p, true);
        });
        // the pop: a white disc, a ring racing out ahead of the bubble, a flare, the star of bolts
        let a = t - POP;
        p.glowing(o.num("pop_glow"), |p| {
        if (0.0..0.06).contains(&a) {
            p.circle(0.0, HEART_Y, POP_DISC[0] * (1.0 - a / 0.06) + POP_DISC[1], c[6], 1.0);
            p.circle(0.0, HEART_Y, 9.0 * (1.0 - a / 0.06) + 1.0, WHITE, 1.0);
        }
        if (0.0..0.4).contains(&a) {
            let k = a / 0.4;
            let rr = SHOCK[0] + (self.rm + SHOCK[1]) * ease::out_cubic(k);
            band(p, 0.0, 0.0, rr, FLAT, js::max(1.0, SHOCK[2] * (1.0 - k)), 1.2 - k, &[c[3], c[5], c[6], WHITE], |_| true, k < 0.3);
        }
        if (0.0..0.16).contains(&a) {
            sparkle(p, 0.0, HEART_Y, FLARE_ARM * (1.0 - a / 0.16), c[6], c[5], 0.0);
        }
        for b in &self.star {
            stroke_arc(p, b, &[c[3], c[6]], 1.0 - (t - POP) / 0.3, STAR_W);
        }
        });
        p.glowing(o.num("arcs_glow"), |p| {
            for ar in &self.arcs {
                stroke_arc(p, &ar.pts, &[c[2], c[5]], 1.0 - (t - ar.t) / (ar.life + 0.03), ARC_W);
            }
        });
        // dead pixels: drifting down, blinking, going out
        p.glowing(o.num("short_out_glow"), |p| {
            for d in &self.dead {
                if js::sin(t * 40.0 + d.ph) < -0.3 && d.life < 0.6 {
                    continue;
                }
                p.rect(d.x, d.y, d.s, d.s, if d.life > 0.5 { d.c } else { c[3] }, 1.0);
            }
        });
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        self.lights.draw(p);
    }
}
