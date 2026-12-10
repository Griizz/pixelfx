// The glancing star, the tracer that streaks off, the skid on the surface and the spark spray are adapted from
// Sprite Fusion's open-source impact (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{spikes, star, stone, Spike, SpikeOpts, Stone, SOOT};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ricochet",
        desc: "A tracer streaks down onto the floor, glances off with a white-hot star and skips away at an angle, leaving a glowing skid while sparks skitter along the ground.",
        tags: &["impact", "ricochet", "bullet", "tracer", "sparks", "ground", "directional", "one-shot"],
        size: [232.0, 84.0],
        origin: [64.0, 60.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffe26b", "#fff3a6", "#ffffff"], "stone": "#5b5079", "spikes": 9, "sparks": 18, "grit": 7, "dust": 4, "seed": 8 }"##,
        controls: &[
            Control { key: "spikes", label: "Star points", group: "Flash", help: "Points of the glancing star.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks skittering along the floor.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Grit kicked up off the floor.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "dust", label: "Dust scuff", group: "Debris", help: "Puffs of dust scuffed up.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "palette", label: "Spark palette", group: "Colour", help: "Tracer and spark colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Floor colour", group: "Colour", help: "Colour of the grit and dust.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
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
    p.glow(hx, hy, 9.0, c[4], 0.6 * k);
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
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[2]]), ..Default::default() });
    let lights = Lights::new();
    // the star leans hard along the way out, and barely digs into the floor
    let mut sp = spikes(&r, o.num("spikes") as usize, OUT, SpikeOpts { len: [6.0, 9.0], w: [1.4, 1.9], fwd: 2.6, back: 0.6, ..SpikeOpts::default() });
    for s in sp.iter_mut() {
        if js::sin(s.a) > 0.2 {
            s.len *= 0.3;
        }
        if js::sin(s.a - OUT).abs() > 0.6 {
            s.len *= 0.65;
        }
    }
    Box::new(Ricochet { c, st, r, ps, lights, sp, t: 0.0, hit: false })
}

impl Sim for Ricochet {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        if !self.hit && self.t >= HIT {
            self.hit = true;
            let (c, st, r) = (&self.c, &self.st, &self.r);
            self.lights.add(0.0, -2.0, 44.0, c[4], 0.65, 0.25);
            self.lights.add(0.0, -1.0, 14.0, WHITE, 0.6, 0.06);
            // sparks skitter on along the floor, skipping, and a few spray higher
            for i in 0..o.num("sparks") as usize {
                let low = i < 12;
                let a = OUT + (if low { r.range(-0.22, 0.12) } else { r.range(-0.7, 0.25) });
                let v = r.range(260.0, 520.0) * (if low { 1.0 } else { 0.7 });
                let x = r.range(-1.0, 2.0);
                let life = r.range(0.15, 0.42) * (if low { 1.3 } else { 1.0 });
                let delay = if low { r.range(0.0, 0.05) } else { 0.0 };
                self.ps.spawn(P::SPARK, x, -1.0, js::cos(a) * v, js::sin(a) * v, life, WHITE, 1.0, delay, 0);
            }
            // grit kicked up and a scuff of dust
            for i in 0..o.num("grit") as usize {
                let a = -PI / 2.0 + r.range(-0.2, 0.9);
                let v = r.range(60.0, 170.0);
                let x = r.range(0.0, 4.0);
                let life = r.range(0.6, 0.95);
                let col = r.pick(&[st.light, st.body, st.lip]);
                self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * v, js::sin(a) * v, life, col, if i < 2 { 2.0 } else { 1.0 }, 0.0, 0);
            }
            for _ in 0..o.num("dust") as usize {
                let x = r.range(0.0, 8.0);
                let vx = r.range(20.0, 70.0);
                let vy = -r.range(4.0, 16.0);
                let life = r.range(0.25, 0.45);
                let col = mix(st.dust, WHITE, r.range(0.1, 0.3));
                let size = r.range(1.2, 2.0);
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
        let (c, t) = (&self.c, self.t);
        // the skid: a gouge along the floor that glows where the round dragged, cooling from its far end
        let u = t - HIT;
        if u >= 0.0 {
            let heat = js::pow(clamp01(1.0 - u / 0.85), 1.2);
            let fade = 1.0 - smooth(D - 0.4, D - 0.05, t);
            let l = 12.0 * js::min(1.0, u / 0.03);
            let mut x = -3.0;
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
            if heat > 0.0 {
                p.glow_line(-3.0, 0.0, l, 0.0, 5.0, c[3], 0.45 * heat);
            }
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        self.ps.draw(p, Some(Pass::Front));
        if t < HIT {
            // incoming: the tracer races down to the floor
            let d = (HIT - t) * SPEED;
            tracer(p, -js::cos(IN) * d, -js::sin(IN) * d, IN, 22.0, c, 1.0);
        } else {
            let u = t - HIT;
            // glancing off: a stretched star, then the round skips away, its tail stretching out behind it
            if u < 0.03 {
                star(p, 0.0, -1.0, &self.sp, 1.0, 1.0, [c[2], c[5], c[4], WHITE], 1.0, 2.0);
            } else if u < 0.06 {
                star(p, 0.0, -1.0, &self.sp, 1.25, 0.55, [c[1], c[4], c[3], c[5]], 1.0, 2.0);
            }
            if u < 0.2 {
                let head = 4.0 + u * SPEED;
                let k = 1.0 - u / 0.2;
                tracer(p, js::cos(OUT) * head, -1.0 + js::sin(OUT) * head, OUT, js::min(head - 2.0, 18.0 + u * 200.0), c, k);
            }
            // a thin half ring hugging the floor, swelling and cooling
            let g = (u - 0.02) / 0.2;
            if (0.0..1.0).contains(&g) {
                let r = 5.0 + 12.0 * (1.0 - js::pow(1.0 - g, 3.0));
                let col = if g < 0.3 { c[5] } else if g < 0.6 { c[4] } else { c[3] };
                let n = (r * PI * 1.3).ceil();
                let mut j = 0.0;
                while j <= n {
                    let a = -PI + (j / n) * PI;
                    p.dot(js::cos(a) * r, -1.0 + js::sin(a) * r, col, 1.15 - g);
                    j += 1.0;
                }
            }
            let pop = js::exp(-u / 0.045);
            if pop > 0.02 {
                p.glow(0.0, -2.0, 22.0, c[3], 0.75 * pop);
                p.glow(0.0, -1.0, 8.0, WHITE, 0.5 * pop);
            }
        }
        self.lights.draw(p);
    }
}
