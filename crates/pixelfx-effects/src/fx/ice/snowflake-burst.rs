// The pop recipe (a gathering, a white flash with a ring and flares, twinkling motes that linger and fade) is
// adapted from Sprite Fusion's open-source sparkle (https://www.spritefusion.com/pixel-art-vfx/sparkle),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{end_by, flake_design, snowflake, FlakeDesign, FlakeOpts};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 3.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Snowflake burst",
        desc: "A cold pop: frost gathers and flashes white in a ring, then crisp six-armed snowflakes spin out, slow, twinkle and drift down to settle and melt.",
        tags: &["ice", "snow", "snowflake", "burst", "magic", "one-shot"],
        size: [140.0, 120.0],
        origin: [70.0, 106.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "count": 9, "size": 1, "spread": 1, "fall": 26, "ring": 34, "motes": 22, "snow": 18, "twinkles": 12, "seed": 8 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        controls: &[
            Control { key: "count", label: "Snowflakes", group: "Snowflakes", help: "Big six-armed snowflakes spun out by the burst.", kind: ControlKind::Count { min: 5, max: 16 } },
            Control { key: "size", label: "Flake size", group: "Snowflakes", help: "How big the snowflakes are.", kind: ControlKind::Num { min: 0.6, max: 1.3, step: 0.05 } },
            Control { key: "spread", label: "Burst width", group: "Snowflakes", help: "How far sideways the snowflakes are thrown.", kind: ControlKind::Num { min: 0.6, max: 1.3, step: 0.05 } },
            Control { key: "fall", label: "Drift speed", group: "Snowflakes", help: "How fast the snowflakes drift down.", kind: ControlKind::Num { min: 24.0, max: 60.0, step: 1.0 } },
            Control { key: "ring", label: "Pop ring reach", group: "Pop", help: "How wide the ring of the pop spreads.", kind: ControlKind::Num { min: 15.0, max: 45.0, step: 1.0 } },
            Control { key: "motes", label: "Pop motes", group: "Pop", help: "Motes thrown out by the pop.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "snow", label: "Snow flurry", group: "Pop", help: "Flakes of snow thrown up by the pop.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "twinkles", label: "Twinkles", group: "Pop", help: "Twinkles left hanging round the pop.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const POP: f64 = 0.16;
const CY: f64 = -48.0;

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
    lights: Lights,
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
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let mut flakes = Vec::new();
    const SIZES: [u8; 9] = [2, 0, 1, 0, 2, 0, 1, 0, 1];
    let (count, size, spread) = (o.num("count"), o.num("size"), o.num("spread"));
    let mut i = 0.0;
    while i < count {
        let z = SIZES[(i as usize) % SIZES.len()];
        let rr = if z == 2 { r.range(9.5, 11.5) } else if z == 1 { r.range(6.0, 7.5) } else { r.range(3.0, 4.5) };
        let a = (i / count) * TAU + r.range(-0.3, 0.3) + 0.4;
        let sp = r.range(80.0, 120.0) * (1.4 - rr / 14.0);
        flakes.push(Flake {
            x: 0.0,
            y: CY,
            vx: js::cos(a) * sp * spread,
            vy: js::sin(a) * sp * 0.85 - 20.0,
            r: rr * size,
            rot: r.range(0.0, TAU),
            w0: r.sign() * r.range(7.0, 12.0),
            w1: r.sign() * r.range(0.4, 1.0),
            d: flake_design(&r),
            life: r.range(2.1, 2.8),
            age: 0.0,
            ph: r.range(0.0, TAU),
            tw: r.range(0.5, 0.85),
            tw0: r.range(0.15, 0.6),
            rest: false,
            popped: false,
        });
        i += 1.0;
    }
    Box::new(Burst { c, r, ps, lights: Lights::new(), flakes, t: 0.0, popped: false, fall: o.num("fall"), ring: o.num("ring"), motes: o.num("motes") as usize, snow: o.num("snow") as usize, twinkles: o.num("twinkles") as usize })
}

impl Sim for Burst {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (t, fall, motes, snow, twinkles) = (self.t, self.fall, self.motes, self.snow, self.twinkles);
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        if t < POP - 0.03 && r.chance(0.8) {
            let a = r.range(0.0, TAU);
            let d = r.range(22.0, 44.0);
            let tt = r.range(0.12, 0.16);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            ps.spawn(P::STREAK, js::cos(a) * d, CY + js::sin(a) * d, -js::cos(a) * v, -js::sin(a) * v, tt, if r.chance(0.5) { c[6] } else { c[5] }, 1.0, 0.0, 0);
        }
        if !self.popped && t >= POP {
            self.popped = true;
            self.lights.add(0.0, CY, 44.0, WHITE, 0.8, 0.1);
            self.lights.add(0.0, CY, 72.0, c[4], 0.5, 0.6);
            for _ in 0..motes {
                let a = r.range(0.0, TAU);
                let sp = r.range(80.0, 150.0);
                ps.spawn(P::MOTE, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp, r.range(0.25, 0.5), if r.chance(0.5) { c[6] } else { c[5] }, r.range(0.6, 1.0), 0.0, 0);
            }
            for _ in 0..snow {
                let a = r.range(-PI, 0.2);
                let sp = r.range(30.0, 110.0);
                ps.spawn(P::FLAKE, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp, r.range(1.0, 1.6), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.5), 0.0, 0);
            }
            for _ in 0..twinkles {
                let a = r.range(0.0, TAU);
                let d = r.range(10.0, 44.0);
                ps.spawn(P::STAR, js::cos(a) * d, CY + js::sin(a) * d * 0.85, 0.0, r.range(2.0, 6.0), r.range(0.3, 0.6), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.8, 2.2), r.range(0.08, 1.6), 0);
            }
        }
        if self.popped {
            for f in &mut self.flakes {
                f.age += dt;
                if f.age >= f.life {
                    continue;
                }
                if !f.rest {
                    f.vx -= f.vx * 2.8 * dt;
                    f.vy -= f.vy * 2.8 * dt - fall * dt;
                    f.x += f.vx * dt + js::sin(t * 1.8 + f.ph) * 5.0 * dt;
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
                        ps.spawn(P::STAR, f.x + r.range(-2.0, 2.0), f.y + r.range(-2.0, 2.0), r.range(-6.0, 6.0), -r.range(2.0, 8.0), r.range(0.2, 0.4), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.8, 1.6), 0.0, 0);
                    }
                }
            }
        }
        ps.update(dt);
        self.lights.update(dt);
        end_by(t, D, &mut [ps]);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        if t < POP {
            let k = t / POP;
            snowflake(p, 0.0, CY, 1.0 + 3.2 * k * k, t * 20.0, &self.flakes[0].d, c, &FlakeOpts { hot: k, ..FlakeOpts::default() });
            p.glow(0.0, CY, 8.0 + 14.0 * k, c[5], 0.3 + 0.4 * k);
        }
        let q = t - POP;
        if (0.0..0.4).contains(&q) {
            if q < 0.07 {
                p.circle(0.0, CY, 6.0 * (1.0 - q / 0.07) + 1.0, WHITE, 1.0);
            }
            flare(p, 0.0, CY, 28.0 * js::pow(js::max(0.0, 1.0 - q / 0.26), 1.5), 1.0 - q / 0.26, c);
            let e = ease::out_cubic(q / 0.4);
            let r = 5.0 + self.ring * e;
            p.ring(0.0, CY, r, js::max(1.0, 2.4 * (1.0 - e)), if q < 0.08 { WHITE } else if q < 0.2 { c[6] } else { c[5] }, 1.15 - e);
            p.glow_ring(0.0, CY, r, 5.0, c[5], 0.4 * (1.0 - e));
        }
        if self.popped {
            p.glow(0.0, CY, 46.0, c[4], 0.3 * (1.0 - smooth(POP, POP + 1.6, t)));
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
                    p.px(f.x + i, -1.0, if i.abs() == l { c[5] } else if i == 0.0 { WHITE } else { c[6] });
                    i += 1.0;
                }
                p.glow(f.x, -1.0, 3.0 + l, c[4], 0.3);
                continue;
            }
            p.on(Layer::Base);
            snowflake(p, f.x, f.y, r, f.rot, &f.d, c, &FlakeOpts { hot: js::max(tw, 1.0 - clamp01(f.age / 0.12)), ..FlakeOpts::default() });
            p.glow(f.x, f.y, 6.0 + r * 1.4, c[4], 0.12);
            if tw > 0.5 {
                flare(p, f.x, f.y, (3.0 + r * 0.7) * tw, tw, c);
            }
        }
        p.on(Layer::Base);
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
