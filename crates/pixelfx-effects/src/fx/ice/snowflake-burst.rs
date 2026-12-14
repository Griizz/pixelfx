// The pop recipe (a gathering, a white flash with a ring and flares, twinkling motes that linger and fade) is
// adapted from Sprite Fusion's open-source sparkle (https://www.spritefusion.com/pixel-art-vfx/sparkle),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{end_by, flake_design, flake_r, snowflake, FlakeDesign, FlakeOpts};
use pixelfx::core::bounds::{flake, flown, glow_reach, halo_reach, mote, reach, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 3.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Snowflake burst",
        desc: "A cold pop: frost gathers and flashes white in a ring, then crisp six-armed snowflakes spin out, slow, twinkle and drift down to settle and melt.",
        tags: &["ice", "snow", "snowflake", "burst", "magic", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "count": 9, "size": 1, "spread": 1, "fall": 26, "ring": 34, "motes": 22, "snow": 18, "twinkles": 12, "snowflakes_glow": 1, "pop_glow": 1, "seed": 8 }"##,
        controls: &[
            Control { key: "count", label: "Snowflakes", group: "Snowflakes", help: "Big six-armed snowflakes spun out by the burst.", kind: ControlKind::Count { min: 5, max: 16 } },
            Control { key: "size", label: "Flake size", group: "Snowflakes", help: "How big the snowflakes are.", kind: ControlKind::Num { min: 0.6, max: 1.3, step: 0.05 } },
            Control { key: "spread", label: "Burst width", group: "Snowflakes", help: "How far sideways the snowflakes are thrown.", kind: ControlKind::Num { min: 0.6, max: 1.3, step: 0.05 } },
            Control { key: "fall", label: "Drift speed", group: "Snowflakes", help: "How fast the snowflakes drift down.", kind: ControlKind::Num { min: 24.0, max: 60.0, step: 1.0 } },
            Control::glow("snowflakes_glow", "Snowflakes"),
            Control { key: "ring", label: "Pop ring reach", group: "Pop", help: "How wide the ring of the pop spreads.", kind: ControlKind::Num { min: 15.0, max: 45.0, step: 1.0 } },
            Control { key: "motes", label: "Pop motes", group: "Pop", help: "Motes thrown out by the pop.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "snow", label: "Snow flurry", group: "Pop", help: "Flakes of snow thrown up by the pop.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "twinkles", label: "Twinkles", group: "Pop", help: "Twinkles left hanging round the pop.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("pop_glow", "Pop"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const POP: f64 = 0.16;
const CY: f64 = -48.0;
// the big flakes, by size class (`SIZES`): radius range; their speed `FLAKE_V` scaled by `FLAKE_K.0 - r / FLAKE_K.1`,
// lifted by `LIFT` (`FLAKE_UP` of it up); life; the drift's drag and sway; the flare `FLARE_FLAKE.0 + r FLARE_FLAKE.1`
// and how long a resting flake lingers
const RR: [[f64; 2]; 3] = [[3.0, 4.5], [6.0, 7.5], [9.5, 11.5]];
const FLAKE_V: [f64; 2] = [80.0, 120.0];
const FLAKE_K: (f64, f64) = (1.4, 14.0);
const FLAKE_UP: f64 = 0.85;
const LIFT: f64 = 20.0;
const FLAKE_LIFE: [f64; 2] = [2.1, 2.8];
const FLAKE_DRAG: f64 = 2.8;
const SWAY: (f64, f64) = (5.0, 1.8);
const FLARE_FLAKE: (f64, f64) = (3.0, 0.7);
// the gathering: streaks start `GATHER_D` out and fall in over `GATHER_T`; the first flake grows to `GATHER_R`
// (`1 + GATHER_GROW k²` at most)
const GATHER_D: [f64; 2] = [22.0, 44.0];
const GATHER_T: [f64; 2] = [0.12, 0.16];
const GATHER_GROW: f64 = 3.2;
// the pop: a streak's line trails `STREAK_LINE` behind; the flash circle and the flare, the ring's radius from
// `RING_R` growing by the option, the haze over it all
const STREAK_LINE: f64 = 7.0;
const FLASH_R: f64 = 7.0;
const FLARE_POP: f64 = 28.0;
const RING_R: f64 = 5.0;
const RING_W: f64 = 2.4;
const HAZE: f64 = 46.0;
// the pixels of each light source that can sit within one block of the halo's cells: a big flake, the pop's flash,
// ring and motes
const SNOWFLAKES_PX: f64 = 150.0;
const POP_PX: f64 = 300.0;
// pop motes: speed, life, size; flurry: angle (from, to), speed, life, size; twinkles: ring of `TWINKLE_D` squashed
// to `TWINKLE_SQ`, drop, life, size; a dying flake's twinkles: scatter, drift, rise, life, size
const MOTE_V: [f64; 2] = [80.0, 150.0];
const MOTE_LIFE: [f64; 2] = [0.25, 0.5];
const MOTE_SIZE: [f64; 2] = [0.6, 1.0];
const SNOW_A: [f64; 2] = [-PI, 0.2];
const SNOW_V: [f64; 2] = [30.0, 110.0];
const SNOW_LIFE: [f64; 2] = [1.0, 1.6];
const TWINKLE_D: [f64; 2] = [10.0, 44.0];
const TWINKLE_SQ: f64 = 0.85;
const TWINKLE_VY: [f64; 2] = [2.0, 6.0];
const TWINKLE_LIFE: [f64; 2] = [0.3, 0.6];
const TWINKLE_SIZE: [f64; 2] = [0.8, 2.2];
const DYING_AT: f64 = 2.0;
const DYING_VX: f64 = 6.0;
const DYING_UP: [f64; 2] = [2.0, 8.0];
const DYING_LIFE: [f64; 2] = [0.2, 0.4];
const DYING_SIZE: [f64; 2] = [0.8, 1.6];

// the pop (flash, flare, ring, haze and the gathering streaks) round the burst's heart, what it throws (motes,
// flurry, twinkles), the big flakes flown on their drift by size class and the twinkles they shed; the flake size,
// width, drift and ring reach move them
fn extent(o: &Opts) -> Extent {
    let (size, spread, fall, ring) = (o.num("size"), o.num("spread"), o.num("fall"), o.num("ring"));
    let heart = [FLASH_R, FLARE_POP + 1.5, RING_R + ring + RING_W + 1.0, GATHER_D[1] + STREAK_LINE + 1.0, flake_r(1.0 + GATHER_GROW)];
    let pop = reach(0.0, CY, heart.into_iter().fold(0.0, js::max));
    // the haze over the pop has no source drawn there: a raw glow at the pop's strength
    let mut e = pop.union(glow_reach(0.0, CY, HAZE, 0.3 * o.num("pop_glow")));
    let motes = mote(&Fly::at(0.0, CY, MOTE_LIFE[1]).polar([0.0, TAU], MOTE_V), MOTE_SIZE[1]);
    let twinkles = twinkle(&Fly::at(0.0, CY, TWINKLE_LIFE[1]).x(-TWINKLE_D[1], TWINKLE_D[1]).y(-TWINKLE_D[1] * TWINKLE_SQ, TWINKLE_D[1] * TWINKLE_SQ).speed([0.0; 2], TWINKLE_VY), TWINKLE_SIZE[1]);
    e = e.union(motes).union(twinkles);
    e = e.union(flake(&Fly::at(0.0, CY, SNOW_LIFE[1]).polar(SNOW_A, SNOW_V)));
    let mut snowflakes = Extent::ZERO;
    let dying = twinkle(&Fly::at(0.0, 0.0, DYING_LIFE[1]).x(-DYING_AT, DYING_AT).y(-DYING_AT, DYING_AT).speed([-DYING_VX, DYING_VX], [-DYING_UP[1], -DYING_UP[0]]), DYING_SIZE[1]);
    for rr in RR {
        let r = rr[1] * size;
        let v = FLAKE_V[1] * (FLAKE_K.0 - rr[0] / FLAKE_K.1);
        let sway = SWAY.0 / SWAY.1 * 2.0;
        let f = flown([-sway, sway], [CY, CY], [-v * spread, v * spread], [-v * FLAKE_UP - LIFT, v * FLAKE_UP - LIFT], fall, FLAKE_DRAG, FLAKE_LIFE[1]);
        // a flake comes to rest at the floor
        let f = Extent::new(f.l, f.t, f.r, js::min(f.b, 2.0));
        let big = js::max(flake_r(r), FLARE_FLAKE.0 + FLARE_FLAKE.1 * r + 1.5) + 0.5;
        let lit = f.grow(big);
        snowflakes = snowflakes.union(lit);
        e = e.union(lit).union(Extent::new(f.l + dying.l, f.t + dying.t, f.r + dying.r, f.b + dying.b));
    }
    e = e.union(halo_reach(snowflakes, SNOWFLAKES_PX, o.num("snowflakes_glow")));
    e.union(halo_reach(pop.union(motes).union(twinkles), POP_PX, o.num("pop_glow")))
}

struct Flake {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r: f64,
    rot: f64,
    w0: f64,
    w1: f64,
    d: FlakeDesign,
    life: f64,
    age: f64,
    ph: f64,
    tw: f64,
    tw0: f64,
    rest: bool,
    popped: bool,
}

fn sz(f: &Flake) -> f64 {
    f.r * js::min(1.0, ease::out_back_s(clamp01(f.age / 0.18), 2.0)) * js::min(1.0, (f.life - f.age) / 0.35)
}

struct Burst {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    glow: [f64; 2],
    flakes: Vec<Flake>,
    t: f64,
    popped: bool,
    fall: f64,
    ring: f64,
    motes: usize,
    snow: usize,
    twinkles: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let glow = [o.num("snowflakes_glow"), o.num("pop_glow")];
    // everything the particles draw belongs to the pop
    for k in [P::STREAK, P::MOTE, P::STAR, P::VAPOUR] {
        ps.glow[k as usize] = glow[1];
    }
    let mut flakes = Vec::new();
    const SIZES: [u8; 9] = [2, 0, 1, 0, 2, 0, 1, 0, 1];
    let (count, size, spread) = (o.num("count"), o.num("size"), o.num("spread"));
    let mut i = 0.0;
    while i < count {
        let z = SIZES[(i as usize) % SIZES.len()];
        let rr = if z == 2 { r.range(RR[2][0], RR[2][1]) } else if z == 1 { r.range(RR[1][0], RR[1][1]) } else { r.range(RR[0][0], RR[0][1]) };
        let a = (i / count) * TAU + r.range(-0.3, 0.3) + 0.4;
        let sp = r.range(FLAKE_V[0], FLAKE_V[1]) * (FLAKE_K.0 - rr / FLAKE_K.1);
        flakes.push(Flake {
            x: 0.0,
            y: CY,
            vx: js::cos(a) * sp * spread,
            vy: js::sin(a) * sp * FLAKE_UP - LIFT,
            r: rr * size,
            rot: r.range(0.0, TAU),
            w0: r.sign() * r.range(7.0, 12.0),
            w1: r.sign() * r.range(0.4, 1.0),
            d: flake_design(&r),
            life: r.range(FLAKE_LIFE[0], FLAKE_LIFE[1]),
            age: 0.0,
            ph: r.range(0.0, TAU),
            tw: r.range(0.5, 0.85),
            tw0: r.range(0.15, 0.6),
            rest: false,
            popped: false,
        });
        i += 1.0;
    }
    Box::new(Burst { c, r, ps, glow, flakes, t: 0.0, popped: false, fall: o.num("fall"), ring: o.num("ring"), motes: o.num("motes") as usize, snow: o.num("snow") as usize, twinkles: o.num("twinkles") as usize })
}

impl Sim for Burst {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (t, fall, motes, snow, twinkles) = (self.t, self.fall, self.motes, self.snow, self.twinkles);
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        if t < POP - 0.03 && r.chance(0.8) {
            let a = r.range(0.0, TAU);
            let d = r.range(GATHER_D[0], GATHER_D[1]);
            let tt = r.range(GATHER_T[0], GATHER_T[1]);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            ps.spawn(P::STREAK, js::cos(a) * d, CY + js::sin(a) * d, -js::cos(a) * v, -js::sin(a) * v, tt, if r.chance(0.5) { c[6] } else { c[5] }, 1.0, 0.0, 0);
        }
        if !self.popped && t >= POP {
            self.popped = true;
            for _ in 0..motes {
                let a = r.range(0.0, TAU);
                let sp = r.range(MOTE_V[0], MOTE_V[1]);
                ps.spawn(P::MOTE, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp, r.range(MOTE_LIFE[0], MOTE_LIFE[1]), if r.chance(0.5) { c[6] } else { c[5] }, r.range(MOTE_SIZE[0], MOTE_SIZE[1]), 0.0, 0);
            }
            for _ in 0..snow {
                let a = r.range(SNOW_A[0], SNOW_A[1]);
                let sp = r.range(SNOW_V[0], SNOW_V[1]);
                ps.spawn(P::FLAKE, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp, r.range(SNOW_LIFE[0], SNOW_LIFE[1]), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.5), 0.0, 0);
            }
            for _ in 0..twinkles {
                let a = r.range(0.0, TAU);
                let d = r.range(TWINKLE_D[0], TWINKLE_D[1]);
                ps.spawn(P::STAR, js::cos(a) * d, CY + js::sin(a) * d * TWINKLE_SQ, 0.0, r.range(TWINKLE_VY[0], TWINKLE_VY[1]), r.range(TWINKLE_LIFE[0], TWINKLE_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(TWINKLE_SIZE[0], TWINKLE_SIZE[1]), r.range(0.08, 1.6), 0);
            }
        }
        if self.popped {
            for f in &mut self.flakes {
                f.age += dt;
                if f.age >= f.life {
                    continue;
                }
                if !f.rest {
                    f.vx -= f.vx * FLAKE_DRAG * dt;
                    f.vy -= f.vy * FLAKE_DRAG * dt - fall * dt;
                    f.x += f.vx * dt + js::sin(t * SWAY.1 + f.ph) * SWAY.0 * dt;
                    f.y += f.vy * dt;
                    f.rot += (f.w1 + (f.w0 - f.w1) * js::exp(-f.age * 2.5)) * dt;
                    if f.y > -sz(f) * 0.3 {
                        f.rest = true;
                        f.y = -1.0;
                        f.life = js::min(f.life, f.age + 0.6);
                    }
                }
                if !f.popped && f.life - f.age < 0.1 {
                    f.popped = true;
                    for _ in 0..2 {
                        ps.spawn(P::STAR, f.x + r.range(-DYING_AT, DYING_AT), f.y + r.range(-DYING_AT, DYING_AT), r.range(-DYING_VX, DYING_VX), -r.range(DYING_UP[0], DYING_UP[1]), r.range(DYING_LIFE[0], DYING_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(DYING_SIZE[0], DYING_SIZE[1]), 0.0, 0);
                    }
                }
            }
        }
        ps.update(dt);
        end_by(t, D, &mut [ps]);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        if t < POP {
            let k = t / POP;
            p.glowing(self.glow[1], |p| snowflake(p, 0.0, CY, 1.0 + GATHER_GROW * k * k, t * 20.0, &self.flakes[0].d, c, &FlakeOpts { hot: k, ..FlakeOpts::default() }));
        }
        let q = t - POP;
        if (0.0..0.4).contains(&q) {
            p.glowing(self.glow[1], |p| {
                if q < 0.07 {
                    p.circle(0.0, CY, (FLASH_R - 1.0) * (1.0 - q / 0.07) + 1.0, WHITE, 1.0);
                }
                flare(p, 0.0, CY, FLARE_POP * js::pow(js::max(0.0, 1.0 - q / 0.26), 1.5), 1.0 - q / 0.26, c);
                let e = ease::out_cubic(q / 0.4);
                let r = RING_R + self.ring * e;
                p.ring(0.0, CY, r, js::max(1.0, RING_W * (1.0 - e)), if q < 0.08 { WHITE } else if q < 0.2 { c[6] } else { c[5] }, 1.15 - e);
            });
        }
        if self.popped {
            // the haze over the pop has no source drawn there: it stays a glow, at the pop's strength
            p.glow(0.0, CY, HAZE, c[4], 0.3 * (1.0 - smooth(POP, POP + 1.6, t)) * self.glow[1]);
        }
        for f in &self.flakes {
            if !self.popped || f.age >= f.life {
                continue;
            }
            let r = sz(f);
            let tw = js::pow(js::max(0.0, js::sin(((f.age - f.tw0) / f.tw) * TAU)), 8.0) * (if f.age > f.tw0 { 1.0 } else { 0.0 });
            if f.rest {
                p.on(Layer::Back);
                let l = js::max(1.0, js::round(r * 1.2 * ((f.life - f.age) / 0.6)));
                let mut i = -l;
                while i <= l {
                    p.glowing(self.glow[0], |p| p.px(f.x + i, -1.0, if i.abs() == l { c[5] } else if i == 0.0 { WHITE } else { c[6] }));
                    i += 1.0;
                }
                continue;
            }
            p.on(Layer::Base);
            p.glowing(self.glow[0], |p| {
                snowflake(p, f.x, f.y, r, f.rot, &f.d, c, &FlakeOpts { hot: js::max(tw, 1.0 - clamp01(f.age / 0.12)), ..FlakeOpts::default() });
                if tw > 0.5 {
                    flare(p, f.x, f.y, (FLARE_FLAKE.0 + r * FLARE_FLAKE.1) * tw, tw, c);
                }
            });
        }
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, None));
    }
}
