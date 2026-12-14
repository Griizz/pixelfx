// The open-sided star, the spark cone off the surface, the chips, dust and smoke are adapted from Sprite Fusion's
// open-source impact (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{spike_len, spikes, star, star_r, stone, Spike, SpikeOpts, Stone, SOOT};
use pixelfx::core::bounds::{dust, grit, halo_reach, reach, smoke, spark, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Bullet impact",
        desc: "A bullet hits a wall on the right: a hot half-star, sparks sprayed back in a cone, a puff of grit, chips that fall and bounce, a pock mark cooling to soot.",
        tags: &["impact", "bullet", "gun", "wall", "sparks", "debris", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffe26b", "#fff3a6", "#ffffff"], "stone": "#5b5079", "height": 24, "spikes": 9, "sparks": 18, "chips": 8, "grit": 9, "cracks": 3, "flash_glow": 1, "sparks_glow": 1, "debris_glow": 1, "seed": 6 }"##,
        controls: &[
            Control { key: "height", label: "Impact height", group: "Flash", help: "How high up the wall the bullet lands.", kind: ControlKind::Num { min: 10.0, max: 50.0, step: 1.0 } },
            Control { key: "spikes", label: "Star points", group: "Flash", help: "Points of the hot half-star.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control::glow("flash_glow", "Flash"),
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks sprayed back off the wall in a cone.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "chips", label: "Wall chips", group: "Debris", help: "Chips knocked off the wall that fall and bounce.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "grit", label: "Grit puff", group: "Debris", help: "Specks of grit dust puffed off.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "cracks", label: "Pock cracks", group: "Debris", help: "Hairline cracks round the pock mark.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Spark palette", group: "Colour", help: "Spark and flare colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Wall colour", group: "Colour", help: "Colour of the wall chips and dust.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const D: f64 = 1.4;
// the wall's face looks left (N); the bullet came in level, a touch downward
const N: f64 = PI;
const IN: f64 = 0.08;
// the star's spikes, drawn in two beats of (scale, thickness) round a heart of `STAR_HEART`
const SPIKES: SpikeOpts = SpikeOpts { len: [7.0, 10.5], w: [1.6, 2.1], fwd: 1.8, back: 0.4, jag: 1.0, jit: 0.18 };
const STAR_BEATS: [(f64, f64); 2] = [(1.0, 1.0), (1.25, 0.55)];
const STAR_HEART: f64 = 2.2;
// the light on the wall that outlasts the star (x offset, radius), the light grazing the wall's face (half length,
// radius), the half ring
const LIGHT: (f64, f64) = (-4.0, 40.0);
const POP_LINE: (f64, f64) = (16.0, 4.0);
const RING: (f64, f64) = (5.0, 12.0);
// the pock mark holds its rim and cracks (at most 2.2 + 4.5 + 1 out); the pixels the star with its ring and the pock
// mark can put inside one block of the halo's cells
const POCK_R: f64 = 8.0;
const STAR_PX: f64 = 150.0;
const POCK_PX: f64 = 30.0;
// sparks leave at `b ± SPARK_SPREAD`; chips at `N + CHIP_FAN` with a push up; grit puffs at `N ± GRIT_FAN`
const SPARK_V: [f64; 2] = [170.0, 450.0];
const SPARK_SPREAD: f64 = 0.8;
const SPARK_LIFT: f64 = 30.0;
const SPARK_LIFE: [f64; 2] = [0.12, 0.4];
const CHIP_FAN: [f64; 2] = [-0.8, 0.6];
const CHIP_V: [f64; 2] = [60.0, 190.0];
const CHIP_LIFT: [f64; 2] = [20.0, 70.0];
const CHIP_LIFE: [f64; 2] = [0.9, 1.3];
const CHIP_SPREAD: f64 = 1.0;
const GRIT_FAN: f64 = 1.1;
const GRIT_V: [f64; 2] = [15.0, 60.0];
const GRIT_SPREAD: f64 = 1.5;
const GRIT_LIFE: [f64; 2] = [0.3, 0.55];
const GRIT_SIZE: [f64; 2] = [1.2, 2.3];
const WISP_VX: [f64; 2] = [-10.0, -4.0];
const WISP_VY: [f64; 2] = [-16.0, -8.0];
const WISP_LIFE: [f64; 2] = [0.8, 1.2];
const WISP_SIZE: [f64; 2] = [1.8, 2.4];

// the star, the glows and lights where it hits, the half ring and the pock mark, and the sparks, chips, grit and
// smoke it throws; only the height of the hit moves them
fn extent(o: &Opts) -> Extent {
    let c = -o.num("height");
    let b = PI - IN;
    let (fg, sg, dg) = (o.num("flash_glow"), o.num("sparks_glow"), o.num("debris_glow"));
    let pock = reach(0.0, c, POCK_R);
    let mut flash = reach(0.0, c, RING.0 + RING.1);
    for (sc, th) in STAR_BEATS {
        flash = flash.union(Extent::point(0.0, c).grow(star_r(spike_len(&SPIKES), SPIKES.w[1], sc, th, STAR_HEART)));
    }
    let mut e = pock.union(halo_reach(pock, POCK_PX, dg)).union(flash).union(halo_reach(flash, STAR_PX, fg));
    e = e.union(reach(LIGHT.0, c, LIGHT.1));
    e = e.union(Extent::new(POP_LINE.1 + 0.5 - 1.0, POP_LINE.0 + POP_LINE.1 + 0.5 - c, POP_LINE.1 + 0.5 + 1.0, POP_LINE.0 + POP_LINE.1 + 0.5 + c));
    let sparks = Fly::at(-1.0, c, SPARK_LIFE[1]).polar([b - SPARK_SPREAD, b + SPARK_SPREAD], SPARK_V).push([0.0; 2], [-SPARK_LIFT; 2]);
    let chips = Fly::at(-1.0, c, CHIP_LIFE[1]).y(-CHIP_SPREAD, CHIP_SPREAD).polar([N + CHIP_FAN[0], N + CHIP_FAN[1]], CHIP_V).push([0.0; 2], [-CHIP_LIFT[1], -CHIP_LIFT[0]]);
    let puff = Fly::at(-2.0, c, GRIT_LIFE[1]).y(-GRIT_SPREAD, GRIT_SPREAD).polar([N - GRIT_FAN, N + GRIT_FAN], GRIT_V);
    let wisp = Fly::at(-4.0, c, WISP_LIFE[1]).speed(WISP_VX, WISP_VY);
    let sparks = spark(&sparks, 0.0);
    e.union(sparks).union(halo_reach(sparks, 3.0, sg)).union(grit(&chips, 0.0, 2.0)).union(dust(&puff, GRIT_SIZE[1])).union(smoke(&wisp, WISP_SIZE[1], false))
}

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
    fg: f64,
    dg: f64,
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
    let mut sp = spikes(&r, o.num("spikes") as usize, b, SPIKES);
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

    // the light on the wall outlasts the star that lit it
    let fg = o.num("flash_glow");
    lights.add(x + LIGHT.0, y, LIGHT.1, c[4], 0.6 * fg, 0.22);
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    // sparks bounce back off the wall in a cone
    for i in 0..o.num("sparks") as usize {
        let a = b + r.range(-1.0, 1.0) * SPARK_SPREAD;
        let v = r.range(SPARK_V[0], SPARK_V[1]);
        let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
        let delay = if i > 13 { r.range(0.01, 0.04) } else { 0.0 };
        ps.spawn(P::SPARK, x - 1.0, y, js::cos(a) * v, js::sin(a) * v - SPARK_LIFT, life, WHITE, 1.0, delay, 0);
    }
    // chips of the wall: flung out, falling, bouncing once and settling
    for i in 0..o.num("chips") as usize {
        let a = N + r.range(CHIP_FAN[0], CHIP_FAN[1]);
        let v = r.range(CHIP_V[0], CHIP_V[1]);
        let py = y + r.range(-CHIP_SPREAD, CHIP_SPREAD);
        let vy = js::sin(a) * v - r.range(CHIP_LIFT[0], CHIP_LIFT[1]);
        let life = r.range(CHIP_LIFE[0], CHIP_LIFE[1]);
        let col = r.pick(&[st.light, st.body, st.body, st.lip]);
        ps.spawn(P::GRIT, x - 1.0, py, js::cos(a) * v, vy, life, col, if i < 3 { 2.0 } else { 1.0 }, 0.0, 0);
    }
    // a puff of grit dust and a wisp of smoke drifting off
    for _ in 0..o.num("grit") as usize {
        let a = N + r.range(-GRIT_FAN, GRIT_FAN);
        let v = r.range(GRIT_V[0], GRIT_V[1]);
        let py = y + r.range(-GRIT_SPREAD, GRIT_SPREAD);
        let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
        let col = if r.chance(0.5) { st.dust } else { mix(st.dust, WHITE, 0.25) };
        let size = r.range(GRIT_SIZE[0], GRIT_SIZE[1]);
        ps.spawn(P::DUST, x - 2.0, py, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
    }
    let vx = r.range(WISP_VX[0], WISP_VX[1]);
    let vy = r.range(WISP_VY[0], WISP_VY[1]);
    let life = r.range(WISP_LIFE[0], WISP_LIFE[1]);
    let size = r.range(WISP_SIZE[0], WISP_SIZE[1]);
    ps.spawn(P::SMOKE, x - 4.0, y, vx, vy, life, st.dust, size, 0.05, 0);
    Box::new(BulletImpact { c, st, x, y, ps, lights, fg, dg: o.num("debris_glow"), sp, rim, cracks, t: 0.0 })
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
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, st, x, y, t) = (&self.c, &self.st, self.x, self.y, self.t);
        p.on(Layer::Back);
        // the pock mark: white-hot, cooling through the ramp to a dark rim, fading at the very end
        let heat = js::pow(clamp01(1.0 - t / 0.9), 1.3);
        let fade = 1.0 - smooth(D - 0.45, D - 0.1, t);
        if fade > 0.0 {
            p.glowing(self.dg * heat, |p| {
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
            });
        }
        p.on(Layer::Base);
        // a half ring opening away from the wall
        let u = (t - 0.03) / 0.18;
        if (0.0..1.0).contains(&u) {
            let r = RING.0 + RING.1 * ease::out_cubic(u);
            let col = if u < 0.3 { c[5] } else if u < 0.6 { c[4] } else { c[3] };
            let n = (r * TAU * 1.3).ceil();
            let mut j = 0.0;
            p.glowing(self.fg, |p| {
                while j < n {
                    let g = (j / n) * TAU;
                    if open(g) {
                        p.dot(x + js::cos(g) * r, y + js::sin(g) * r, col, 1.15 - u);
                    }
                    j += 1.0;
                }
            });
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        p.glowing(self.fg, |p| {
            if t < 0.03 {
                star(p, x, y, &self.sp, STAR_BEATS[0].0, STAR_BEATS[0].1, [c[2], c[5], c[4], WHITE], 1.0, STAR_HEART);
            } else if t < 0.06 {
                star(p, x, y, &self.sp, STAR_BEATS[1].0, STAR_BEATS[1].1, [c[1], c[4], c[3], c[5]], 1.0, STAR_HEART);
            }
        });
        let pop = js::exp(-t / 0.045);
        if pop > 0.02 {
            p.glow_line(x + 1.0, y - POP_LINE.0, x + 1.0, y + POP_LINE.0, POP_LINE.1, c[4], 0.4 * pop * self.fg); // light grazing the wall's face
        }
        self.lights.draw(p);
    }
}
