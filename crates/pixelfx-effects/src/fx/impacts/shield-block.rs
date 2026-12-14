// Mapping a lattice onto a dome by longitude and latitude, the ripple measured over its surface, the rim light
// and the glancing sparks are adapted from Sprite Fusion's open-source shield
// (https://www.spritefusion.com/pixel-art-vfx/shield), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{spike_len, spikes, star, star_r, Spike, SpikeOpts};
use pixelfx::core::bounds::{halo_reach, reach, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shield block",
        desc: "A blow is caught on a half-dome of energy in front of the character: its diamond lattice flashes, a ripple runs over it, sparks glance off, then it blinks out cell by cell.",
        tags: &["impact", "block", "shield", "barrier", "energy", "ripple", "actor", "one-shot"],
        canvas: reach!(extent),
        duration: 1.1,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "grid": 3.4,
            "spikes": 8,
            "spray": 14,
            "motes": 1,
            "dome_glow": 1,
            "impact_glow": 1,
            "seed": 12
        }"##,
        controls: &[
            Control { key: "grid", label: "Lattice density", group: "Dome", help: "How fine the diamond lattice is.", kind: ControlKind::Num { min: 2.0, max: 6.0, step: 0.1 } },
            Control { key: "motes", label: "Motes", group: "Dome", help: "Motes of light lifting off as the cells blink out.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("dome_glow", "Dome"),
            Control { key: "spikes", label: "Impact star points", group: "Impact", help: "Points of the hot star where the blow lands.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control { key: "spray", label: "Glancing sparks", group: "Impact", help: "Sparks glancing off the dome.", kind: ControlKind::Count { min: 1, max: 40 } },
            Control::glow("impact_glow", "Impact"),
            Control { key: "palette", label: "Dome palette", group: "Colour", help: "Dome colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark palette", group: "Colour", help: "Colours of the spark and star, hot to cool.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let brace = pose! { ..READY, crouch: 4, lean: 2, fx: 13, fy: -28, bx: 6, by: -21, ffx: 9, fbx: -9 };
    Act {
        poses: Some(vec![
            key(-0.36, READY.clone()),
            key(-0.1, brace.clone()),
            key_how(0.0, pose! { ..brace, x: -3, crouch: 6, lean: -2, fx: 10, fy: -26 }, "snap"),
            key(0.18, pose! { ..brace, x: -4, crouch: 5, lean: 0 }),
            key(0.65, pose! { ..brace, x: -3 }),
            key(1.1, pose! { ..READY, x: 0 }),
        ]),
        hits: vec![Hit { t: 0.005, stop: Some(0.09), shake: Some(0.2), amp: Some(2.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.01, x: -10.0, n: Some(6.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

// the dome's flat face, its depth and height
const CX: f64 = 3.0;
const RX: f64 = 28.0;
const RY: f64 = 44.0;
// where the blow lands; when the dome starts to blink out
const HIT_LON: f64 = 1.18;
const HIT_LAT: f64 = 0.5;
const GONE: f64 = 0.5;
// the hit star's spikes, drawn in two beats of (scale, thickness); the light round the hit that outlasts the star; the
// pixels the dome, the star and a spark can put inside one block of the halo's cells
const SPIKES: SpikeOpts = SpikeOpts { len: [5.0, 8.0], w: [1.4, 1.9], fwd: 1.2, back: 0.3, jag: 1.0, jit: 0.18 };
const STAR_BEATS: [(f64, f64); 2] = [(1.0, 1.0), (1.25, 0.55)];
const STAR_HEART: f64 = 2.0;
const LIGHT: f64 = 40.0;
const DOME_PX: f64 = 1200.0;
const STAR_PX: f64 = 100.0;
const SPARK_PX: f64 = 3.0;
// glancing sparks leave the hit at `normal + spread`; motes lift off the dome between these longitudes and latitudes
const SPRAY_SPREAD: [f64; 2] = [-1.2, 0.9];
const SPRAY_V: [f64; 2] = [130.0, 300.0];
const SPRAY_LIFT: f64 = 30.0;
const SPRAY_LIFE: [f64; 2] = [0.15, 0.42];
const MOTE_LON: [f64; 2] = [0.0, PI / 2.0];
const MOTE_LAT: [f64; 2] = [0.05, 1.4];
const MOTE_VX: [f64; 2] = [-10.0, 10.0];
const MOTE_RISE: [f64; 2] = [10.0, 40.0];
const MOTE_LIFE: [f64; 2] = [0.2, 0.36];
const MOTE_SIZE: [f64; 2] = [0.6, 1.4];

// the dome and what leaves it: the cells of its lattice, its floor line, the star where the blow lands, the light
// round it and the sparks and motes it throws; the glows move what they light
fn extent(o: &Opts) -> Extent {
    let (dg, ig) = (o.num("dome_glow"), o.num("impact_glow"));
    let [hx, hy] = on_dome(HIT_LON, HIT_LAT);
    let dome = Extent::new(-CX, RY + 1.0, CX + RX + 2.0, 1.0);
    let mut star = Extent::ZERO;
    for (sc, th) in STAR_BEATS {
        star = star.union(Extent::point(hx, hy).grow(star_r(spike_len(&SPIKES), SPIKES.w[1], sc, th, STAR_HEART)));
    }
    let mut e = dome.union(halo_reach(dome, DOME_PX, dg)).union(star).union(halo_reach(star, STAR_PX, ig)).union(reach(hx, hy, LIGHT));
    let na = normal();
    let spray = spark(&Fly::at(hx + 1.0, hy, SPRAY_LIFE[1]).polar([na + SPRAY_SPREAD[0], na + SPRAY_SPREAD[1]], SPRAY_V).push([0.0; 2], [-SPRAY_LIFT; 2]), 0.0);
    let motes = twinkle(&Fly::at(CX, 0.0, MOTE_LIFE[1]).x(0.0, RX).y(-RY, 0.0).speed(MOTE_VX, [-MOTE_RISE[1], -MOTE_RISE[0]]), MOTE_SIZE[1]);
    e = e.union(spray).union(halo_reach(spray, SPARK_PX, ig)).union(motes);
    e.union(halo_reach(motes, SPARK_PX, dg))
}

// the outward normal of the dome where the blow lands, roughly
fn normal() -> f64 {
    js::atan2(-js::sin(HIT_LAT) / RY, (js::cos(HIT_LAT) * js::sin(HIT_LON)) / RX)
}

// a point on the dome's surface (lon round from facing us, lat up from the floor) to local space
fn on_dome(lon: f64, lat: f64) -> [f64; 2] {
    [CX + RX * js::cos(lat) * js::sin(lon), -RY * js::sin(lat)]
}

struct ShieldBlock {
    c: Vec<u32>,
    s: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    hx: f64,
    hy: f64,
    sp: Vec<Spike>,
    grid: f64,
    dg: f64,
    ig: f64,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let s = fit(&o.ramp("sparks"), 4);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(s.clone()), ..Default::default() });
    let mut lights = Lights::new();
    let [hx, hy] = on_dome(HIT_LON, HIT_LAT);
    let sp = spikes(&r, o.num("spikes") as usize, 0.2, SPIKES);

    // the light round the hit outlasts the star that lit it
    let (dg, ig) = (o.num("dome_glow"), o.num("impact_glow"));
    lights.add(hx, hy, LIGHT, s[1], 0.7 * ig, 0.2);
    ps.glow[P::SPARK as usize] = ig;
    ps.glow[P::STAR as usize] = dg;
    // sparks glance off the dome: out and along its surface, mostly upward
    let na = normal();
    for i in 0..o.num("spray") as usize {
        let a = na + r.range(SPRAY_SPREAD[0], SPRAY_SPREAD[1]);
        let v = r.range(SPRAY_V[0], SPRAY_V[1]);
        let life = r.range(SPRAY_LIFE[0], SPRAY_LIFE[1]);
        let delay = if i > 10 { r.range(0.01, 0.04) } else { 0.0 };
        ps.spawn(P::SPARK, hx + 1.0, hy, js::cos(a) * v, js::sin(a) * v - SPRAY_LIFT, life, WHITE, 1.0, delay, 0);
    }
    Box::new(ShieldBlock { c, s, r, ps, lights, hx, hy, sp, grid: o.num("grid"), dg, ig, t: 0.0 })
}

impl ShieldBlock {
    // the dome, front (back = false) or the far side seen through it (back = true)
    fn dome(&self, p: &mut Painter, back: bool) {
        let (c, t) = (&self.c, self.t);
        let fade = 1.0 - smooth(GONE + 0.35, GONE + 0.55, t);
        if fade <= 0.0 {
            return;
        }
        p.glowing(1.0, |p| {
            let mut y = -RY - 1.0;
            while y < 0.0 {
                let mut x = CX;
                while x <= CX + RX + 1.0 {
                    self.dome_px(p, back, x, y, fade, c, t);
                    x += 1.0;
                }
                y += 1.0;
            }
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn dome_px(&self, p: &mut Painter, back: bool, x: f64, y: f64, fade: f64, c: &[u32], t: f64) {
        let u = (x + 0.5 - CX) / RX;
        let v = -(y + 0.5) / RY;
        let q = u * u + v * v;
        if q > 1.0 || u < 0.0 || v < 0.0 {
            return;
        }
        let z = (1.0 - q).sqrt() * (if back { -1.0 } else { 1.0 });
        let lon = js::atan2(u, z);
        let lat = js::asin(clamp01(v));
        // the lattice, and which cell this is: each cell keeps its own clock for blinking out
        let a = (lon + lat) * self.grid;
        let b = (lon - lat) * self.grid;
        let fa = a - a.floor();
        let fb = b - b.floor();
        let cell = rand!(a.floor(), b.floor(), 31);
        let line = js::min_n(&[fa, 1.0 - fa, fb, 1.0 - fb]) < 0.13;
        let gone = GONE + cell * 0.35;
        if t > gone {
            return;
        }
        // how far over the surface from the blow, and the two ripples running out from it
        let d = js::acos(clamp(js::cos(lat) * js::cos(HIT_LAT) * js::cos(lon - HIT_LON) + js::sin(lat) * js::sin(HIT_LAT), -1.0, 1.0));
        let mut hit = 0.0;
        for [t0, k0] in [[0.0, 1.0], [0.12, 0.55]] {
            let k = t - t0;
            let front = k * 3.6;
            if k < 0.0 || k > 0.55 {
                continue;
            }
            if (d - front).abs() < 0.2 {
                hit = js::max(hit, k0 * (1.0 - k / 0.55));
            } else if d < front {
                hit = js::max(hit, 0.3 * k0 * (1.0 - k / 0.55));
            }
        }
        let rim = 1.0 - z.abs();
        let flash = t < 0.05;
        let blink = t > gone - 0.06;
        let sheen = ((((lat * 0.8 - lon * 0.3 - t * 1.6) % 1.0 + 1.0) % 1.0) - 0.5).abs() < 0.05;
        if back {
            if line {
                p.dot(x, y, c[3], 0.5 * fade);
            }
            return;
        }
        // the lattice lights up where the blow lands, and the whole dome with the flash
        p.glowing(self.dg * (0.2 + 0.5 * hit + 0.35 * js::exp(-t / 0.08)), |p| {
        if q > 0.9 {
            p.dot(x, y, if flash || hit > 0.5 { WHITE } else { c[6] }, fade);
        } else if line {
            let col = if flash || blink || hit > 0.5 {
                WHITE
            } else if hit > 0.2 || sheen {
                c[6]
            } else if rim > 0.7 {
                c[5]
            } else if rim > 0.35 {
                c[4]
            } else {
                c[3]
            };
            p.dot(x, y, col, fade);
        } else {
            p.blend(x, y, if flash || hit > 0.35 { c[6] } else { c[3] }, fade * js::min(0.85, (if flash { 0.35 } else { 0.1 + 0.25 * rim * rim }) + hit * 0.65));
        }
        });
    }
}

impl Sim for ShieldBlock {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let r = &self.r;
        // as cells blink out, little motes of light lift off
        if t > GONE && t < GONE + 0.38 && r.chance(0.5 * o.num("motes")) {
            let lon = r.range(MOTE_LON[0], MOTE_LON[1]);
            let lat = r.range(MOTE_LAT[0], MOTE_LAT[1]);
            let [x, y] = on_dome(lon, lat);
            let vx = r.range(MOTE_VX[0], MOTE_VX[1]);
            let vy = -r.range(MOTE_RISE[0], MOTE_RISE[1]);
            let life = r.range(MOTE_LIFE[0], MOTE_LIFE[1]);
            let col = if r.chance(0.5) { self.c[6] } else { self.c[5] };
            let size = r.range(MOTE_SIZE[0], MOTE_SIZE[1]);
            self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.dome(p, true);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.dome(p, false);
        let (c, s, t) = (&self.c, &self.s, self.t);
        // where the dome meets the floor
        let fade = 1.0 - smooth(GONE + 0.3, GONE + 0.55, t);
        if fade > 0.0 {
            let mut x = CX;
            while x <= CX + RX {
                p.dot(x, 0.0, if t < 0.05 { WHITE } else { c[5] }, fade * (0.6 + 0.4 * ((x - CX) / RX)));
                x += 1.0;
            }
        }
        // the blow: a hot star where it lands, then the sparks glancing off
        p.glowing(self.ig, |p| {
            if t < 0.03 {
                star(p, self.hx, self.hy, &self.sp, STAR_BEATS[0].0, STAR_BEATS[0].1, [s[3], s[0], s[1], WHITE], 1.0, STAR_HEART);
            } else if t < 0.06 {
                star(p, self.hx, self.hy, &self.sp, STAR_BEATS[1].0, STAR_BEATS[1].1, [s[3], s[1], s[2], s[0]], 1.0, STAR_HEART);
            }
        });
        p.glowing(1.0, |p| self.ps.draw(p, None));
        self.lights.draw(p);
    }
}
