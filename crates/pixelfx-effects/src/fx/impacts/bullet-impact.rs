// The open-sided star, the spark cone off the surface, the chips, dust and smoke are adapted from Sprite Fusion's
// open-source impact (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{spikes, star, stone, Spike, SpikeOpts, Stone, SOOT};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Bullet impact",
        desc: "A bullet hits a wall on the right: a hot half-star, sparks sprayed back in a cone, a puff of grit, chips that fall and bounce, a pock mark cooling to soot.",
        tags: &["impact", "bullet", "gun", "wall", "sparks", "debris", "directional", "one-shot"],
        size: [152.0, 100.0],
        origin: [116.0, 84.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffe26b", "#fff3a6", "#ffffff"], "stone": "#5b5079", "height": 24, "spikes": 9, "sparks": 18, "chips": 8, "grit": 9, "cracks": 3, "seed": 6 }"##,
        controls: &[
            Control { key: "height", label: "Impact height", group: "Flash", help: "How high up the wall the bullet lands.", kind: ControlKind::Num { min: 10.0, max: 50.0, step: 1.0 } },
            Control { key: "spikes", label: "Star points", group: "Flash", help: "Points of the hot half-star.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks sprayed back off the wall in a cone.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "chips", label: "Wall chips", group: "Debris", help: "Chips knocked off the wall that fall and bounce.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "grit", label: "Grit puff", group: "Debris", help: "Specks of grit dust puffed off.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "cracks", label: "Pock cracks", group: "Debris", help: "Hairline cracks round the pock mark.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "palette", label: "Spark palette", group: "Colour", help: "Spark and flare colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Wall colour", group: "Colour", help: "Colour of the wall chips and dust.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const D: f64 = 1.4;
// the wall's face looks left (N); the bullet came in level, a touch downward
const N: f64 = PI;
const IN: f64 = 0.08;

fn open(a: f64) -> bool {
    js::cos(a - N) > -0.25
}

struct BulletImpact {
    c: Vec<u32>,
    st: Stone,
    x: f64,
    y: f64,
    ps: Particles,
    lights: Lights,
    sp: Vec<Spike>,
    rim: Vec<[f64; 3]>,
    cracks: Vec<[f64; 4]>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    let (x, y) = (0.0, -o.num("height"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[2]]), ..Default::default() });
    let mut lights = Lights::new();
    let b = PI - IN;
    let mut sp = spikes(&r, o.num("spikes") as usize, b, SpikeOpts { len: [7.0, 10.5], w: [1.6, 2.1], fwd: 1.8, back: 0.4, ..SpikeOpts::default() });
    for s in sp.iter_mut() {
        if js::cos(s.a - N) < -0.2 {
            s.len *= 0.3;
        }
    }
    // the pock mark: a ragged hole with a rim that glows and cools
    let seed = o.num("seed");
    let mut rim = Vec::new();
    for yy in -2..=2 {
        for xx in 0..=3 {
            let (xf, yf) = (xx as f64, yy as f64);
            let d = js::hypot((xf - 1.0) / 1.6, yf / 2.1) + rand!(xf, yf, seed) * 0.35;
            if d < 0.75 {
                rim.push([xf, yf, 0.0]);
            } else if d < 1.25 {
                rim.push([xf, yf, 1.0]);
            }
        }
    }
    let cracks: Vec<[f64; 4]> = (0..o.num("cracks") as usize)
        .map(|_| {
            let a = r.range(-1.2, 1.2);
            let l = r.range(2.0, 4.5);
            [js::cos(a) * 2.2 + 1.0, js::sin(a) * 2.2, js::cos(a) * (2.2 + l) + 1.0, js::sin(a) * (2.2 + l)]
        })
        .collect();

    lights.add(x - 4.0, y, 40.0, c[4], 0.6, 0.22);
    lights.add(x - 2.0, y, 14.0, WHITE, 0.6, 0.06);
    // sparks bounce back off the wall in a cone
    for i in 0..o.num("sparks") as usize {
        let a = b + r.range(-1.0, 1.0) * 0.8;
        let v = r.range(170.0, 450.0);
        let life = r.range(0.12, 0.4);
        let delay = if i > 13 { r.range(0.01, 0.04) } else { 0.0 };
        ps.spawn(P::SPARK, x - 1.0, y, js::cos(a) * v, js::sin(a) * v - 30.0, life, WHITE, 1.0, delay, 0);
    }
    // chips of the wall: flung out, falling, bouncing once and settling
    for i in 0..o.num("chips") as usize {
        let a = N + r.range(-0.8, 0.6);
        let v = r.range(60.0, 190.0);
        let py = y + r.range(-1.0, 1.0);
        let vy = js::sin(a) * v - r.range(20.0, 70.0);
        let life = r.range(0.9, 1.3);
        let col = r.pick(&[st.light, st.body, st.body, st.lip]);
        ps.spawn(P::GRIT, x - 1.0, py, js::cos(a) * v, vy, life, col, if i < 3 { 2.0 } else { 1.0 }, 0.0, 0);
    }
    // a puff of grit dust and a wisp of smoke drifting off
    for _ in 0..o.num("grit") as usize {
        let a = N + r.range(-1.1, 1.1);
        let v = r.range(15.0, 60.0);
        let py = y + r.range(-1.5, 1.5);
        let life = r.range(0.3, 0.55);
        let col = if r.chance(0.5) { st.dust } else { mix(st.dust, WHITE, 0.25) };
        let size = r.range(1.2, 2.3);
        ps.spawn(P::DUST, x - 2.0, py, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
    }
    let vx = r.range(-10.0, -4.0);
    let vy = r.range(-16.0, -8.0);
    let life = r.range(0.8, 1.2);
    let size = r.range(1.8, 2.4);
    ps.spawn(P::SMOKE, x - 4.0, y, vx, vy, life, st.dust, size, 0.05, 0);
    Box::new(BulletImpact { c, st, x, y, ps, lights, sp, rim, cracks, t: 0.0 })
}

impl Sim for BulletImpact {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, st, x, y, t) = (&self.c, &self.st, self.x, self.y, self.t);
        p.on(Layer::Back);
        // the pock mark: white-hot, cooling through the ramp to a dark rim, fading at the very end
        let heat = js::pow(clamp01(1.0 - t / 0.9), 1.3);
        let fade = 1.0 - smooth(D - 0.45, D - 0.1, t);
        if fade > 0.0 {
            for &[x0, y0, x1, y1] in &self.cracks {
                p.line(x + x0, y + y0, x + x1, y + y1, if heat > 0.5 { c[3] } else { st.shade }, fade * (if heat > 0.5 { 1.0 } else { 0.85 }));
            }
            for &[rx, ry, k] in &self.rim {
                let h = heat * (if k != 0.0 { 0.85 } else { 1.15 });
                let col = if k == 0.0 && h < 0.75 {
                    SOOT
                } else if h > 0.85 {
                    WHITE
                } else if h > 0.6 {
                    c[5]
                } else if h > 0.4 {
                    c[4]
                } else if h > 0.22 {
                    c[3]
                } else if h > 0.1 {
                    c[2]
                } else {
                    st.shade
                };
                p.dot(x + rx, y + ry, col, fade);
            }
            if heat > 0.0 {
                p.glow(x + 1.0, y, 6.0 + 6.0 * heat, c[3], 0.5 * heat);
            }
        }
        p.on(Layer::Base);
        // a half ring opening away from the wall
        let u = (t - 0.03) / 0.18;
        if (0.0..1.0).contains(&u) {
            let r = 5.0 + 12.0 * ease::out_cubic(u);
            let col = if u < 0.3 { c[5] } else if u < 0.6 { c[4] } else { c[3] };
            let n = (r * TAU * 1.3).ceil();
            let mut j = 0.0;
            while j < n {
                let g = (j / n) * TAU;
                if open(g) {
                    p.dot(x + js::cos(g) * r, y + js::sin(g) * r, col, 1.15 - u);
                }
                j += 1.0;
            }
        }
        self.ps.draw(p, Some(Pass::Front));
        if t < 0.03 {
            star(p, x, y, &self.sp, 1.0, 1.0, [c[2], c[5], c[4], WHITE], 1.0, 2.2);
        } else if t < 0.06 {
            star(p, x, y, &self.sp, 1.25, 0.55, [c[1], c[4], c[3], c[5]], 1.0, 2.2);
        }
        let pop = js::exp(-t / 0.045);
        if pop > 0.02 {
            p.glow(x - 2.0, y, 22.0, c[3], 0.6 * pop);
            p.glow(x - 1.0, y, 8.0, WHITE, 0.5 * pop);
            p.glow_line(x + 1.0, y - 16.0, x + 1.0, y + 16.0, 4.0, c[4], 0.4 * pop); // light grazing the wall's face
        }
        self.lights.draw(p);
    }
}
