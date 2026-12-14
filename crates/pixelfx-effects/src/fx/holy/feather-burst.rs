use super::lib_::{feather_path, loose_feather, sparkle_reach, FeatherAdd, Feathers, FEATHER_AMP};
use pixelfx::core::bounds::{flake, glow_reach, halo_reach, reach, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Feather burst",
        desc: "A white puff pops and throws feathers that brake hard, then rock from side to side as they sink and fade, with down drifting after them.",
        tags: &["holy", "feather", "burst", "poof", "angel", "bird", "one-shot"],
        canvas: reach!(extent),
        duration: 3.0,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#4a4560", "#7a7494", "#aaa5c2", "#d6d3e6", "#f4f3fa", "#ffffff"], "glow": "#fff0c0", "feathers": 20, "small_feathers": 10, "down": 26, "glints": 10, "puff": 11, "throw": 1, "feather_size": 1, "sink": 1, "feathers_glow": 1, "puff_glow": 1, "seed": 4 }"##,
        controls: &[
            Control { key: "feathers", label: "Feathers", group: "Feathers", help: "Large feathers thrown out of the pop.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "small_feathers", label: "Small feathers", group: "Feathers", help: "Smaller, slower feathers drifting behind.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "feather_size", label: "Feather size", group: "Feathers", help: "How big the feathers are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "throw", label: "Throw", group: "Feathers", help: "How hard the feathers are thrown out.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "sink", label: "Sink speed", group: "Feathers", help: "How fast the feathers sink as they rock.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control::glow("feathers_glow", "Feathers"),
            Control { key: "down", label: "Down", group: "Puff", help: "Flakes of down drifting after the feathers.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "puff", label: "Puff lobes", group: "Puff", help: "Soft lobes of the white puff.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "glints", label: "Glints", group: "Puff", help: "Stars of light thrown out with the pop.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("puff_glow", "Puff"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Feather colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Glow", group: "Colour", help: "Colour of the warm light of the pop.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// the puff's lobes sit `LOBE_D` out (flattened to `LOBE_SY`), swell out by `LOBE_SPREAD.0 + LOBE_SPREAD.1` as they
// go, rise `LOBE_RISE`, grow to `LOBE_R1` (`LOBE_R0` at first) and live `LOBE_LIFE`; each is drawn `LOBE_RIM` wider
const LOBE_D: [f64; 2] = [5.0, 14.0];
const LOBE_SY: f64 = 0.8;
const LOBE_R0: [f64; 2] = [2.5, 4.0];
const LOBE_R1: [f64; 2] = [6.0, 9.5];
const LOBE_LIFE: [f64; 2] = [0.45, 0.8];
const LOBE_SPREAD: [f64; 2] = [0.4, 1.3];
const LOBE_RISE: f64 = 5.0;
const LOBE_RIM: f64 = 0.8;
// big feathers leave `BIG_AT` off the pop at `BIG_V` (a throw), `UP` of it going up or down, and a lift of `LIFT`
// px/s on every feather, live `BIG_LIFE`, are `BIG_LEN` long, sink `BIG_SINK` and swing `BIG_AMP`; the small ones
const BIG_AT: f64 = 3.0;
const BIG_V: [f64; 2] = [110.0, 230.0];
const UP: [f64; 2] = [0.7, 0.9];
const LIFT: f64 = -20.0;
const BIG_LIFE: [f64; 2] = [1.9, 2.6];
const BIG_LEN: [f64; 2] = [10.0, 14.0];
const BIG_SINK: [f64; 2] = [26.0, 38.0];
const BIG_AMP: [f64; 2] = [8.0, 13.0];
const SMALL_V: [f64; 2] = [50.0, 130.0];
const SMALL_LIFE: [f64; 2] = [1.6, 2.4];
const SMALL_LEN: [f64; 2] = [6.0, 8.0];
const SMALL_SINK: [f64; 2] = [18.0, 28.0];
// the down: flakes `DOWN_AT` off the pop at `DOWN_V` and a lift of `DOWN_LIFT`; the glints thrown at `GLINT_V`; the
// stars on the feathers `STAR_OFF` (x, y) off one and living `STAR_LIFE`
const DOWN_AT: f64 = 3.0;
const DOWN_V: [f64; 2] = [30.0, 140.0];
const DOWN_LIFT: f64 = -15.0;
const DOWN_LIFE: [f64; 2] = [1.4, 2.6];
const DOWN_SIZE: [f64; 2] = [0.6, 1.6];
const GLINT_V: [f64; 2] = [60.0, 160.0];
const GLINT_LIFE: [f64; 2] = [0.3, 0.6];
const GLINT_SIZE: [f64; 2] = [0.8, 2.2];
const STAR_OFF: [f64; 2] = [2.0, 1.0];
const STAR_LIFE: [f64; 2] = [0.2, 0.4];
const STAR_SIZE: [f64; 2] = [1.0, 2.2];
// the pop: a flash of `FLASH`, a ring that grows from `RING_R.0` by `RING_R.1`, a sparkle of `FLASH_ARM`, and the warmth
// that lingers after it (y, radius, strength), which no pixel carries; the pixels that can sit within one block of the
// halo's cells: the feathers, the flash and ring, the sparkle, a star
const FLASH: f64 = 9.0;
const RING_R: [f64; 2] = [6.0, 24.0];
const FLASH_ARM: f64 = 10.0;
const WARM: [f64; 3] = [4.0, 46.0, 0.28];
const FEATHER_PX: f64 = 100.0;
const POP_PX: f64 = 120.0;
const ARM_PX: f64 = 20.0;
const STAR_PX: f64 = 6.0;

// the pop and its warmth, the puff, the feathers (thrown, rocking and sinking, with the stars that catch the light on
// them), the down and the glints; the throw, the feather size and the sink move them
fn extent(o: &Opts) -> Extent {
    let (throw, size, sink) = (o.num("throw"), o.num("feather_size"), o.num("sink"));
    let big_v = BIG_V[1] * throw;
    let big = Fly::at(0.0, 0.0, BIG_LIFE[1]).x(-BIG_AT, BIG_AT).y(-BIG_AT, BIG_AT).speed([-big_v, big_v], [-big_v * UP[0] + LIFT, big_v * UP[1] + LIFT]);
    let small_v = SMALL_V[1] * throw;
    let small = Fly::at(0.0, 0.0, SMALL_LIFE[1]).speed([-small_v, small_v], [-small_v + LIFT, small_v + LIFT]);
    let (big_sink, small_sink) = ([BIG_SINK[0] * sink, BIG_SINK[1] * sink], [SMALL_SINK[0] * sink, SMALL_SINK[1] * sink]);
    let (fg, pg) = (o.num("feathers_glow"), o.num("puff_glow"));
    let lit = |src: Extent, px: f64, k: f64| src.union(halo_reach(src, px, k));
    let vanes = loose_feather(&big, big_sink, BIG_AMP, BIG_LEN[1] * size).union(loose_feather(&small, small_sink, FEATHER_AMP, SMALL_LEN[1] * size));
    let mut e = lit(vanes, FEATHER_PX, fg);
    let stars = Fly::at(0.0, 0.0, STAR_LIFE[1]).x(-STAR_OFF[0], STAR_OFF[0]).y(-STAR_OFF[1], STAR_OFF[1]);
    e = e.union(lit(feather_path(&big, big_sink, BIG_AMP).union(feather_path(&small, small_sink, FEATHER_AMP)).plus(twinkle(&stars, STAR_SIZE[1])), STAR_PX, fg));
    let down = Fly::at(0.0, 0.0, DOWN_LIFE[1]).x(-DOWN_AT, DOWN_AT).y(-DOWN_AT, DOWN_AT).speed([-DOWN_V[1], DOWN_V[1]], [-DOWN_V[1] + DOWN_LIFT, DOWN_V[1] + DOWN_LIFT]);
    let glints = Fly::at(0.0, 0.0, GLINT_LIFE[1]).speed([-GLINT_V[1], GLINT_V[1]], [-GLINT_V[1], GLINT_V[1]]);
    e = e.union(flake(&down)).union(lit(twinkle(&glints, GLINT_SIZE[1]), STAR_PX, pg));
    let out = LOBE_D[1] * (LOBE_SPREAD[0] + LOBE_SPREAD[1]) + LOBE_R1[1] + LOBE_RIM + 0.5;
    e = e.union(Extent::new(out, out * LOBE_SY + LOBE_RISE, out, out * LOBE_SY));
    e = e.union(reach(0.0, 0.0, FLASH)).union(lit(reach(0.0, 0.0, RING_R[0] + RING_R[1] + 1.0), POP_PX, pg)).union(lit(sparkle_reach(0.0, 0.0, FLASH_ARM), ARM_PX, pg));
    e.union(glow_reach(0.0, WARM[0], WARM[1], WARM[2] * pg))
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
    pf: Particles,
    fg: f64,
    pg: f64,
    loose: Feathers,
    lobes: Vec<Lobe>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 6);
    let g = o.color("glow");
    let r = Rng::new(o.num("seed"));
    let (throw, size, sink) = (o.num("throw"), o.num("feather_size"), o.num("sink"));
    let (fg, pg) = (o.num("feathers_glow"), o.num("puff_glow"));
    let mk = |v: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| f64::INFINITY)), sparks: Some(vec![WHITE, f[4], f[3], f[2]]), ..Default::default() });
        ps.glow[P::STAR as usize] = v;
        ps
    };
    // the glints thrown out with the pop (puff), and the stars on the feathers
    let mut ps = mk(pg);
    let pf = mk(fg);
    let mut loose = Feathers::new(r.clone(), 1e6);
    // the puff: soft lobes thrown out from the pop, swelling and thinning
    let n_lobes = o.num("puff") as usize;
    let lobes = (0..n_lobes)
        .map(|i| {
            let a = (i as f64 / n_lobes as f64) * TAU + r.range(-0.25, 0.25);
            let d = r.range(LOBE_D[0], LOBE_D[1]);
            let (r0, r1, life) = (r.range(LOBE_R0[0], LOBE_R0[1]), r.range(LOBE_R1[0], LOBE_R1[1]), r.range(LOBE_LIFE[0], LOBE_LIFE[1]));
            Lobe { x: js::cos(a) * d, y: js::sin(a) * d * LOBE_SY, r0, r1, life }
        })
        .collect();
    let n_feathers = o.num("feathers") as usize;
    for i in 0..n_feathers {
        let a = (i as f64 / n_feathers as f64) * TAU + r.range(-0.15, 0.15);
        let sp = r.range(BIG_V[0], BIG_V[1]) * throw;
        let up = if js::sin(a) < 0.0 { UP[0] } else { UP[1] };
        loose.add(FeatherAdd {
            x: js::cos(a) * BIG_AT,
            y: js::sin(a) * BIG_AT,
            vx: Some(js::cos(a) * sp),
            vy: Some(js::sin(a) * sp * up + LIFT),
            a: Some(a + r.range(-0.5, 0.5)),
            len: Some(r.range(BIG_LEN[0], BIG_LEN[1]) * size),
            wid: Some(r.range(2.6, 3.4) * size),
            life: r.range(BIG_LIFE[0], BIG_LIFE[1]),
            delay: Some(r.range(0.0, 0.03)),
            sink: Some(r.range(BIG_SINK[0], BIG_SINK[1]) * sink),
            amp: Some(r.range(BIG_AMP[0], BIG_AMP[1])),
            ..Default::default()
        });
    }
    // small feathers and down, slower
    for _ in 0..o.num("small_feathers") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(SMALL_V[0], SMALL_V[1]) * throw;
        loose.add(FeatherAdd {
            x: 0.0,
            y: 0.0,
            vx: Some(js::cos(a) * sp),
            vy: Some(js::sin(a) * sp + LIFT),
            a: Some(r.range(0.0, TAU)),
            len: Some(r.range(SMALL_LEN[0], SMALL_LEN[1]) * size),
            wid: Some(r.range(1.8, 2.2) * size),
            life: r.range(SMALL_LIFE[0], SMALL_LIFE[1]),
            back: Some(true),
            sink: Some(r.range(SMALL_SINK[0], SMALL_SINK[1]) * sink),
            ..Default::default()
        });
    }
    for _ in 0..o.num("down") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(DOWN_V[0], DOWN_V[1]);
        let (x, y) = (r.range(-DOWN_AT, DOWN_AT), r.range(-DOWN_AT, DOWN_AT));
        let life = r.range(DOWN_LIFE[0], DOWN_LIFE[1]);
        let col = if r.chance(0.6) { WHITE } else { f[4] };
        let size = r.range(DOWN_SIZE[0], DOWN_SIZE[1]);
        ps.spawn(P::FLAKE, x, y, js::cos(a) * sp, js::sin(a) * sp + DOWN_LIFT, life, col, size, 0.0, 0);
    }
    for _ in 0..o.num("glints") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(GLINT_V[0], GLINT_V[1]);
        let life = r.range(GLINT_LIFE[0], GLINT_LIFE[1]);
        let col = if r.chance(0.5) { WHITE } else { g };
        let size = r.range(GLINT_SIZE[0], GLINT_SIZE[1]);
        ps.spawn(P::STAR, 0.0, 0.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
    }
    Box::new(FeatherBurst { f, g, r, ps, pf, fg, pg, loose, lobes, t: 0.0 })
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
            let x = l.x * (LOBE_SPREAD[0] + e * LOBE_SPREAD[1]);
            let y = l.y * (LOBE_SPREAD[0] + e * LOBE_SPREAD[1]) - u * LOBE_RISE;
            let r = (l.r0 + (l.r1 - l.r0) * ease::out_cubic(js::min(1.0, u * 3.0))) * (1.0 - ease::in_quad(u));
            if r < 0.6 {
                continue;
            }
            p.circle(x, y, r + LOBE_RIM, f[2], 1.0);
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
                let x = q.x + r.range(-STAR_OFF[0], STAR_OFF[0]);
                let y = q.y + r.range(-STAR_OFF[1], STAR_OFF[1]);
                let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                let col = if r.chance(0.5) { WHITE } else { g };
                let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                self.pf.spawn(P::STAR, x, y, 0.0, 0.0, life, col, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.pf.update(dt);
        self.loose.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.on(Layer::Base);
        p.glowing(self.fg, |p| self.loose.draw(p, &self.f, Some(Pass::Back)));
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Back));
            self.pf.draw(p, Some(Pass::Back));
        });
        p.on(Layer::Front);
        self.puff(p);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, g, t) = (&self.f, self.g, self.t);
        // the pop: a white flash and a ring of air
        p.glowing(self.pg, |p| {
            if t < 0.07 {
                p.circle(0.0, 0.0, FLASH * (1.0 - t / 0.14), WHITE, 1.0);
            }
            if t < 0.25 {
                let u = t / 0.25;
                let c = |v: f64, _: f64| if v > 0.5 { WHITE } else { mix(f[4], g, 0.4) };
                p.ring(0.0, 0.0, RING_R[0] + RING_R[1] * ease::out_cubic(u), js::max(1.0, 2.5 * (1.0 - u)), c, 1.1 - u);
            }
            if t < 0.2 {
                sparkle(p, 0.0, 0.0, FLASH_ARM * (1.0 - t / 0.2), WHITE, g, 0.0);
            }
        });
        // the burst's warmth lingers a moment, after the flash that made it has gone
        p.glow(0.0, WARM[0], WARM[1], g, WARM[2] * self.pg * (1.0 - smooth(0.0, 1.3, t)));
        p.glowing(self.fg, |p| self.loose.draw(p, f, Some(Pass::Front)));
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Front));
            self.pf.draw(p, Some(Pass::Front));
        });
    }
}
