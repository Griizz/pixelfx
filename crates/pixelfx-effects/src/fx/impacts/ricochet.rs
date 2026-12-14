// The glancing star, the tracer that streaks off, the skid on the surface and the spark spray are adapted from
// Sprite Fusion's open-source impact (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{spike_len, spikes, star, star_r, stone, Spike, SpikeOpts, Stone, SOOT};
use pixelfx::core::bounds::{dust, grit, halo_reach, ray_reach, reach, spark, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ricochet",
        desc: "A tracer streaks down onto the floor, glances off with a white-hot star and skips away at an angle, leaving a glowing skid while sparks skitter along the ground.",
        tags: &["impact", "ricochet", "bullet", "tracer", "sparks", "ground", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffe26b", "#fff3a6", "#ffffff"], "stone": "#5b5079", "spikes": 9, "sparks": 18, "grit": 7, "dust": 4, "flash_glow": 1, "sparks_glow": 1, "seed": 8 }"##,
        controls: &[
            Control { key: "spikes", label: "Star points", group: "Flash", help: "Points of the glancing star.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control::glow("flash_glow", "Flash"),
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks skittering along the floor.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "grit", label: "Grit", group: "Debris", help: "Grit kicked up off the floor.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "dust", label: "Dust scuff", group: "Debris", help: "Puffs of dust scuffed up.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "palette", label: "Spark palette", group: "Colour", help: "Tracer and spark colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Floor colour", group: "Colour", help: "Colour of the grit and dust.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const D: f64 = 1.1;
// when it lands, how fast it flies, the angles in and out
const HIT: f64 = 0.05;
const SPEED: f64 = 760.0;
const IN: f64 = 0.32;
const OUT: f64 = -0.21;
// the tracer's tail coming in; the tail going out is `OUT_TAIL.0 + u * OUT_TAIL.1` for `OUT_SPAN` s
const IN_TAIL: f64 = 22.0;
const OUT_HEAD: f64 = 4.0;
const OUT_SPAN: f64 = 0.2;
const OUT_TAIL: (f64, f64) = (18.0, 200.0);
// the star's spikes, drawn in two beats of (scale, thickness); downward ones are cut to `STAR_DOWN`, those off the way out to `STAR_OFF`
const SPIKES: SpikeOpts = SpikeOpts { len: [6.0, 9.0], w: [1.4, 1.9], fwd: 2.6, back: 0.6, jag: 1.0, jit: 0.18 };
const STAR_BEATS: [(f64, f64); 2] = [(1.0, 1.0), (1.25, 0.55)];
const STAR_HEART: f64 = 2.0;
const STAR_DOWN: f64 = 0.3;
const STAR_OFF: f64 = 0.65;
// the half ring swells from `RING.0` by `RING.1`; the light on the floor that outlasts the star; the skid and the glow
// along it; the pixels the tracer, star, ring and skid can put inside one block of the halo's cells, and a spark
const RING: (f64, f64) = (5.0, 12.0);
const LIGHT: f64 = 44.0;
const SKID: (f64, f64, f64) = (-3.0, 12.0, 5.0);
const FLASH_PX: f64 = 150.0;
const SPARK_PX: f64 = 3.0;
// sparks: `LOW_SPARKS` skitter low, the rest spray; both leave `OUT + spread`
const LOW_SPARKS: usize = 12;
const LOW_SPREAD: [f64; 2] = [-0.22, 0.12];
const HIGH_SPREAD: [f64; 2] = [-0.7, 0.25];
const SPARK_V: [f64; 2] = [260.0, 520.0];
const HIGH_V: f64 = 0.7;
const SPARK_X: [f64; 2] = [-1.0, 2.0];
const SPARK_LIFE: [f64; 2] = [0.15, 0.42];
const LOW_LIFE: f64 = 1.3;
// grit and dust scuffed up at the hit
const GRIT_FAN: [f64; 2] = [-0.2, 0.9];
const GRIT_V: [f64; 2] = [60.0, 170.0];
const GRIT_X: [f64; 2] = [0.0, 4.0];
const GRIT_LIFE: [f64; 2] = [0.6, 0.95];
const DUST_X: [f64; 2] = [0.0, 8.0];
const DUST_VX: [f64; 2] = [20.0, 70.0];
const DUST_RISE: [f64; 2] = [4.0, 16.0];
const DUST_LIFE: [f64; 2] = [0.25, 0.45];
const DUST_SIZE: [f64; 2] = [1.2, 2.0];

// the tracer in and out, the star, ring, light and skid at the hit, and the sparks, grit and dust it throws; the
// glows move what they light
fn extent(o: &Opts) -> Extent {
    let (fg, sg) = (o.num("flash_glow"), o.num("sparks_glow"));
    let tail_in = HIT * SPEED + IN_TAIL;
    let head_out = OUT_HEAD + OUT_SPAN * SPEED;
    let mut flash = ray_reach(0.0, 0.0, [IN + PI, IN + PI], tail_in, 1.0);
    flash = flash.union(ray_reach(0.0, -1.0, [OUT, OUT], head_out, 1.0));
    for (sc, th) in STAR_BEATS {
        let r = star_r(spike_len(&SPIKES), SPIKES.w[1], sc, th, STAR_HEART);
        let down = star_r(spike_len(&SPIKES) * STAR_DOWN, SPIKES.w[1], sc, th, STAR_HEART);
        flash = flash.union(Extent::new(r, r + 1.0, r, down - 1.0));
    }
    flash = flash.union(reach(0.0, -1.0, RING.0 + RING.1)).union(Extent::new(-SKID.0, 1.0, SKID.1, 2.0));
    let e = flash.union(halo_reach(flash, FLASH_PX, fg)).union(reach(0.0, -2.0, LIGHT));
    let low = Fly::at(0.0, -1.0, SPARK_LIFE[1] * LOW_LIFE).x(SPARK_X[0], SPARK_X[1]).polar([OUT + LOW_SPREAD[0], OUT + LOW_SPREAD[1]], SPARK_V);
    let high = Fly::at(0.0, -1.0, SPARK_LIFE[1]).x(SPARK_X[0], SPARK_X[1]).polar([OUT + HIGH_SPREAD[0], OUT + HIGH_SPREAD[1]], [SPARK_V[0] * HIGH_V, SPARK_V[1] * HIGH_V]);
    let kick = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(GRIT_X[0], GRIT_X[1]).polar([-PI / 2.0 + GRIT_FAN[0], -PI / 2.0 + GRIT_FAN[1]], GRIT_V);
    let scuff = Fly::at(0.0, -1.0, DUST_LIFE[1]).x(DUST_X[0], DUST_X[1]).speed(DUST_VX, [-DUST_RISE[1], -DUST_RISE[0]]);
    let sparks = spark(&low, 0.0).union(spark(&high, 0.0));
    e.union(sparks).union(halo_reach(sparks, SPARK_PX, sg)).union(grit(&kick, 0.0, 2.0)).union(dust(&scuff, DUST_SIZE[1]))
}

// a tracer: a white head, a hot body cooling to a dim tail, from (hx, hy) back along angle a for L px
// JS default k = 1.
#[allow(clippy::too_many_arguments)]
fn tracer(p: &mut Painter, hx: f64, hy: f64, a: f64, l: f64, c: &[u32], k: f64) {
    let co = js::cos(a);
    let s = js::sin(a);
    let mut d = 0.0;
    while d <= l {
        let u = d / l;
        p.dot(hx - co * d, hy - s * d, if u < 0.12 { WHITE } else if u < 0.45 { c[5] } else if u < 0.75 { c[4] } else { c[2] }, if u < 0.45 { 1.0 } else { k * (1.25 - u) });
        d += 0.5;
    }
}

struct Ricochet {
    c: Vec<u32>,
    st: Stone,
    r: Rng,
    ps: Particles,
    lights: Lights,
    sp: Vec<Spike>,
    t: f64,
    hit: bool,
    fg: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[2]]), ..Default::default() });
    let lights = Lights::new();
    // the star leans hard along the way out, and barely digs into the floor
    let mut sp = spikes(&r, o.num("spikes") as usize, OUT, SPIKES);
    for s in sp.iter_mut() {
        if js::sin(s.a) > 0.2 {
            s.len *= STAR_DOWN;
        }
        if js::sin(s.a - OUT).abs() > 0.6 {
            s.len *= STAR_OFF;
        }
    }
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    Box::new(Ricochet { c, st, r, ps, lights, sp, t: 0.0, hit: false, fg: o.num("flash_glow") })
}

impl Sim for Ricochet {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        if !self.hit && self.t >= HIT {
            self.hit = true;
            let (c, st, r) = (&self.c, &self.st, &self.r);
            // the pool on the floor outlasts the star that lit it
            self.lights.add(0.0, -2.0, LIGHT, c[4], 0.65 * self.fg, 0.25);
            // sparks skitter on along the floor, skipping, and a few spray higher
            for i in 0..o.num("sparks") as usize {
                let low = i < LOW_SPARKS;
                let a = OUT + (if low { r.range(LOW_SPREAD[0], LOW_SPREAD[1]) } else { r.range(HIGH_SPREAD[0], HIGH_SPREAD[1]) });
                let v = r.range(SPARK_V[0], SPARK_V[1]) * (if low { 1.0 } else { HIGH_V });
                let x = r.range(SPARK_X[0], SPARK_X[1]);
                let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]) * (if low { LOW_LIFE } else { 1.0 });
                let delay = if low { r.range(0.0, 0.05) } else { 0.0 };
                self.ps.spawn(P::SPARK, x, -1.0, js::cos(a) * v, js::sin(a) * v, life, WHITE, 1.0, delay, 0);
            }
            // grit kicked up and a scuff of dust
            for i in 0..o.num("grit") as usize {
                let a = -PI / 2.0 + r.range(GRIT_FAN[0], GRIT_FAN[1]);
                let v = r.range(GRIT_V[0], GRIT_V[1]);
                let x = r.range(GRIT_X[0], GRIT_X[1]);
                let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
                let col = r.pick(&[st.light, st.body, st.lip]);
                self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * v, js::sin(a) * v, life, col, if i < 2 { 2.0 } else { 1.0 }, 0.0, 0);
            }
            for _ in 0..o.num("dust") as usize {
                let x = r.range(DUST_X[0], DUST_X[1]);
                let vx = r.range(DUST_VX[0], DUST_VX[1]);
                let vy = -r.range(DUST_RISE[0], DUST_RISE[1]);
                let life = r.range(DUST_LIFE[0], DUST_LIFE[1]);
                let col = mix(st.dust, WHITE, r.range(0.1, 0.3));
                let size = r.range(DUST_SIZE[0], DUST_SIZE[1]);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, col, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, fg) = (&self.c, self.t, self.fg);
        // the skid: a gouge along the floor that glows where the round dragged, cooling from its far end
        let u = t - HIT;
        if u >= 0.0 {
            p.glowing(fg * js::pow(clamp01(1.0 - u / 0.85), 1.2), |p| {
            let heat = js::pow(clamp01(1.0 - u / 0.85), 1.2);
            let fade = 1.0 - smooth(D - 0.4, D - 0.05, t);
            let l = SKID.1 * js::min(1.0, u / 0.03);
            let mut x = SKID.0;
            while x <= l {
                let q = (x + 3.0) / 15.0;
                let h = heat * (1.15 - q * 0.6);
                let col = if h > 0.8 {
                    WHITE
                } else if h > 0.55 {
                    c[5]
                } else if h > 0.35 {
                    c[4]
                } else if h > 0.18 {
                    c[3]
                } else if h > 0.08 {
                    c[2]
                } else {
                    SOOT
                };
                p.dot(x, 0.0, col, fade);
                if x > -2.0 && x < l - 2.0 && (js::i32(x) & 1) == 0 {
                    p.dot(x, 1.0, if h > 0.4 { c[3] } else { SOOT }, fade * 0.7);
                }
                x += 1.0;
            }
            });
        }
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, fg) = (&self.c, self.t, self.fg);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        if t < HIT {
            // incoming: the tracer races down to the floor
            let d = (HIT - t) * SPEED;
            p.glowing(fg, |p| tracer(p, -js::cos(IN) * d, -js::sin(IN) * d, IN, IN_TAIL, c, 1.0));
        } else {
            let u = t - HIT;
            // glancing off: a stretched star, then the round skips away, its tail stretching out behind it
            p.glowing(fg, |p| {
                if u < 0.03 {
                    star(p, 0.0, -1.0, &self.sp, STAR_BEATS[0].0, STAR_BEATS[0].1, [c[2], c[5], c[4], WHITE], 1.0, STAR_HEART);
                } else if u < 0.06 {
                    star(p, 0.0, -1.0, &self.sp, STAR_BEATS[1].0, STAR_BEATS[1].1, [c[1], c[4], c[3], c[5]], 1.0, STAR_HEART);
                }
            });
            if u < OUT_SPAN {
                let head = OUT_HEAD + u * SPEED;
                let k = 1.0 - u / OUT_SPAN;
                p.glowing(fg * k, |p| tracer(p, js::cos(OUT) * head, -1.0 + js::sin(OUT) * head, OUT, js::min(head - 2.0, OUT_TAIL.0 + u * OUT_TAIL.1), c, k));
            }
            // a thin half ring hugging the floor, swelling and cooling
            let g = (u - 0.02) / 0.2;
            if (0.0..1.0).contains(&g) {
                let r = RING.0 + RING.1 * (1.0 - js::pow(1.0 - g, 3.0));
                let col = if g < 0.3 { c[5] } else if g < 0.6 { c[4] } else { c[3] };
                let n = (r * PI * 1.3).ceil();
                p.glowing(fg * (1.0 - g), |p| {
                    let mut j = 0.0;
                    while j <= n {
                        let a = -PI + (j / n) * PI;
                        p.dot(js::cos(a) * r, -1.0 + js::sin(a) * r, col, 1.15 - g);
                        j += 1.0;
                    }
                });
            }
        }
        self.lights.draw(p);
    }
}
