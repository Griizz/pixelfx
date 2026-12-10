use super::lib_::{FeatherAdd, Feathers};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Feather burst",
        desc: "A white puff pops and throws feathers that brake hard, then rock from side to side as they sink and fade, with down drifting after them.",
        tags: &["holy", "feather", "burst", "poof", "angel", "bird", "one-shot"],
        size: [160.0, 160.0],
        origin: [80.0, 60.0],
        duration: 3.0,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#4a4560", "#7a7494", "#aaa5c2", "#d6d3e6", "#f4f3fa", "#ffffff"], "glow": "#fff0c0", "feathers": 20, "small_feathers": 10, "down": 26, "glints": 10, "puff": 11, "throw": 1, "feather_size": 1, "sink": 1, "seed": 4 }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        controls: &[
            Control { key: "feathers", label: "Feathers", group: "Feathers", help: "Large feathers thrown out of the pop.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "small_feathers", label: "Small feathers", group: "Feathers", help: "Smaller, slower feathers drifting behind.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "feather_size", label: "Feather size", group: "Feathers", help: "How big the feathers are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "throw", label: "Throw", group: "Feathers", help: "How hard the feathers are thrown out.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "sink", label: "Sink speed", group: "Feathers", help: "How fast the feathers sink as they rock.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "down", label: "Down", group: "Puff", help: "Flakes of down drifting after the feathers.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "puff", label: "Puff lobes", group: "Puff", help: "Soft lobes of the white puff.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "glints", label: "Glints", group: "Puff", help: "Stars of light thrown out with the pop.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Feather colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Glow", group: "Colour", help: "Colour of the warm light of the pop.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// Front holds only the puffs; with none it goes unused
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("puff") > 0.0 {
        &[Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Base, Layer::Light]
    }
}

struct Lobe {
    x: f64,
    y: f64,
    r0: f64,
    r1: f64,
    life: f64,
}

struct FeatherBurst {
    f: Vec<u32>,
    g: u32,
    r: Rng,
    ps: Particles,
    lights: Lights,
    loose: Feathers,
    lobes: Vec<Lobe>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 6);
    let g = o.color("glow");
    let r = Rng::new(o.num("seed"));
    let (throw, size, sink) = (o.num("throw"), o.num("feather_size"), o.num("sink"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| f64::INFINITY)), sparks: Some(vec![WHITE, f[4], f[3], f[2]]), ..Default::default() });
    let mut lights = Lights::new();
    let mut loose = Feathers::new(r.clone(), 1e6);
    // the puff: soft lobes thrown out from the pop, swelling and thinning
    let n_lobes = o.num("puff") as usize;
    let lobes = (0..n_lobes)
        .map(|i| {
            let a = (i as f64 / n_lobes as f64) * TAU + r.range(-0.25, 0.25);
            let d = r.range(5.0, 14.0);
            let (r0, r1, life) = (r.range(2.5, 4.0), r.range(6.0, 9.5), r.range(0.45, 0.8));
            Lobe { x: js::cos(a) * d, y: js::sin(a) * d * 0.8, r0, r1, life }
        })
        .collect();
    let n_feathers = o.num("feathers") as usize;
    for i in 0..n_feathers {
        let a = (i as f64 / n_feathers as f64) * TAU + r.range(-0.15, 0.15);
        let sp = r.range(110.0, 230.0) * throw;
        let up = if js::sin(a) < 0.0 { 0.7 } else { 0.9 };
        loose.add(FeatherAdd {
            x: js::cos(a) * 3.0,
            y: js::sin(a) * 3.0,
            vx: Some(js::cos(a) * sp),
            vy: Some(js::sin(a) * sp * up - 20.0),
            a: Some(a + r.range(-0.5, 0.5)),
            len: Some(r.range(10.0, 14.0) * size),
            wid: Some(r.range(2.6, 3.4) * size),
            life: r.range(1.9, 2.6),
            delay: Some(r.range(0.0, 0.03)),
            sink: Some(r.range(26.0, 38.0) * sink),
            amp: Some(r.range(8.0, 13.0)),
            ..Default::default()
        });
    }
    // small feathers and down, slower
    for _ in 0..o.num("small_feathers") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(50.0, 130.0) * throw;
        loose.add(FeatherAdd {
            x: 0.0,
            y: 0.0,
            vx: Some(js::cos(a) * sp),
            vy: Some(js::sin(a) * sp - 20.0),
            a: Some(r.range(0.0, TAU)),
            len: Some(r.range(6.0, 8.0) * size),
            wid: Some(r.range(1.8, 2.2) * size),
            life: r.range(1.6, 2.4),
            back: Some(true),
            sink: Some(r.range(18.0, 28.0) * sink),
            ..Default::default()
        });
    }
    for _ in 0..o.num("down") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(30.0, 140.0);
        let (x, y) = (r.range(-3.0, 3.0), r.range(-3.0, 3.0));
        let life = r.range(1.4, 2.6);
        let col = if r.chance(0.6) { WHITE } else { f[4] };
        let size = r.range(0.6, 1.6);
        ps.spawn(P::FLAKE, x, y, js::cos(a) * sp, js::sin(a) * sp - 15.0, life, col, size, 0.0, 0);
    }
    for _ in 0..o.num("glints") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(60.0, 160.0);
        let life = r.range(0.3, 0.6);
        let col = if r.chance(0.5) { WHITE } else { g };
        let size = r.range(0.8, 2.2);
        ps.spawn(P::STAR, 0.0, 0.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
    }
    lights.add(0.0, 0.0, 50.0, g, 0.75, 0.45);
    lights.add(0.0, 0.0, 20.0, WHITE, 0.7, 0.1);
    Box::new(FeatherBurst { f, g, r, ps, lights, loose, lobes, t: 0.0 })
}

impl FeatherBurst {
    fn puff(&self, p: &mut Painter) {
        let (f, t) = (&self.f, self.t);
        for l in &self.lobes {
            let u = t / l.life;
            if u >= 1.0 {
                continue;
            }
            let e = ease::out_cubic(u);
            let x = l.x * (0.4 + e * 1.3);
            let y = l.y * (0.4 + e * 1.3) - u * 5.0;
            let r = (l.r0 + (l.r1 - l.r0) * ease::out_cubic(js::min(1.0, u * 3.0))) * (1.0 - ease::in_quad(u));
            if r < 0.6 {
                continue;
            }
            p.circle(x, y, r + 0.8, f[2], 1.0);
            p.circle(
                x,
                y,
                r,
                |d: f64, a: f64| {
                    if d > 0.55 && js::sin(a + 0.8) > 0.3 {
                        f[3]
                    } else if d < 0.45 && js::sin(a + 0.8) < -0.2 {
                        WHITE
                    } else {
                        f[4]
                    }
                },
                1.0,
            );
        }
    }
}

impl Sim for FeatherBurst {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (r, t, g) = (&self.r, self.t, self.g);
        // feathers catch the light as they turn
        if t > 0.3 && t < 2.2 && self.loose.count() != 0 && r.chance(0.14) {
            let q = r.pick(&self.loose.list);
            if q.delay <= 0.0 {
                let x = q.x + r.range(-2.0, 2.0);
                let y = q.y + r.range(-1.0, 1.0);
                let life = r.range(0.2, 0.4);
                let col = if r.chance(0.5) { WHITE } else { g };
                let size = r.range(1.0, 2.2);
                self.ps.spawn(P::STAR, x, y, 0.0, 0.0, life, col, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.loose.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.on(Layer::Base);
        self.loose.draw(p, &self.f, Some(Pass::Back));
        self.ps.draw(p, Some(Pass::Back));
        p.on(Layer::Front);
        self.puff(p);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, g, t) = (&self.f, self.g, self.t);
        // the pop: a white flash and a ring of air
        if t < 0.07 {
            p.circle(0.0, 0.0, 9.0 * (1.0 - t / 0.14), WHITE, 1.0);
        }
        if t < 0.25 {
            let u = t / 0.25;
            let c = |v: f64, _: f64| if v > 0.5 { WHITE } else { mix(f[4], g, 0.4) };
            p.ring(0.0, 0.0, 6.0 + 24.0 * ease::out_cubic(u), js::max(1.0, 2.5 * (1.0 - u)), c, 1.1 - u);
        }
        if t < 0.2 {
            sparkle(p, 0.0, 0.0, 10.0 * (1.0 - t / 0.2), WHITE, g, 0.6);
        }
        // the burst's warmth lingers a moment
        p.glow(0.0, 4.0, 46.0, g, 0.28 * (1.0 - smooth(0.0, 1.3, t)));
        self.loose.draw(p, f, Some(Pass::Front));
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
