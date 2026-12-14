use super::lib_::{back_peak, oval, plus, sparkle_reach};
use pixelfx::core::bounds::{ellipse_reach, ember, halo_reach, mote, reach, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Healing ring",
        desc: "A seed of green light sinks into the floor and a soft ring rolls out from it; the floor glows where it passes and plus signs sprout and float up.",
        tags: &["holy", "heal", "aoe", "ring", "plus", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: 2.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: GREEN
        options: r##"{ "palette": ["#0e2a24", "#14472f", "#1d6e3a", "#2f9a45", "#5cc654", "#a0e46c", "#dcffb4", "#ffffff"], "reach": 104, "roll": 1, "ring_width": 7, "ring_lights": 14, "ring_glow": 1, "plus": 26, "plus_size": 1, "rise": 1, "plus_signs_glow": 1, "burst_stars": 16, "seed_glow": 1, "seed": 6 }"##,
        controls: &[
            Control { key: "reach", label: "Ring reach", group: "Ring", help: "How far the ring rolls out.", kind: ControlKind::Num { min: 40.0, max: 120.0, step: 1.0 } },
            Control { key: "roll", label: "Roll time", group: "Ring", help: "Seconds the ring takes to roll out.", kind: ControlKind::Num { min: 0.6, max: 1.2, step: 0.05 } },
            Control { key: "ring_width", label: "Ring width", group: "Ring", help: "Thickness of the rolling ring.", kind: ControlKind::Num { min: 2.0, max: 12.0, step: 0.5 } },
            Control { key: "ring_lights", label: "Ring lights", group: "Ring", help: "Little lights riding round with the ring.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("ring_glow", "Ring"),
            Control { key: "plus", label: "Plus signs", group: "Plus signs", help: "Plus signs that sprout and float up.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "plus_size", label: "Plus size", group: "Plus signs", help: "How big the plus signs are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "rise", label: "Rise height", group: "Plus signs", help: "How high the plus signs float.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control::glow("plus_signs_glow", "Plus signs"),
            Control { key: "burst_stars", label: "Seed stars", group: "Seed", help: "Stars thrown up as the seed lets go.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("seed_glow", "Seed"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SY: f64 = 0.2;
const SEED: f64 = 0.3;
// plus signs rise `RISE`, sway `SWAY`, are up to `PLUS_L` long (before the pop's overshoot and the plus size); the
// ring's crest blades stand `CREST.0 + CREST.1` high; the light the ring's wash throws on the floor, which no pixel
// carries; the pixels that can sit within one block of the halo's cells: the ring, the plus signs, the seed with its
// flare and jet, a streak, a mote or a star
const RISE: [f64; 2] = [18.0, 34.0];
const SWAY: f64 = 1.5;
const PLUS_L: f64 = 4.0;
const POP_S: f64 = 2.6;
const SPROUT_ARM: f64 = 3.0;
const WASH: f64 = 0.32;
const RING_PX: f64 = 300.0;
const PLUS_PX: f64 = 40.0;
const SEED_PX: f64 = 80.0;
const BIT_PX: f64 = 6.0;
const CREST: [f64; 2] = [1.0, 4.0];
const RIDER_ARM: f64 = 3.0;
// the seed: sparkle arm `SEED_ARM.0 + SEED_ARM.1`, flare `FLARE`, at y -3; the gather of streaks from `GATHER` out and
// `GATHER_LIFT` up; the jet rises `JET` (floor, rise, drift), `JET_W` wide, ends in a sparkle of `JET_ARM`
const SEED_ARM: [f64; 2] = [2.0, 4.0];
const FLARE: f64 = 22.0;
const GATHER: [f64; 2] = [24.0, 48.0];
const GATHER_LIFT: [f64; 2] = [1.0, 8.0];
const JET: [f64; 3] = [4.0, 46.0, 10.0];
const JET_W: f64 = 3.4;
const JET_ARM: [f64; 2] = [1.0, 4.0];
// the jet of motes (x, y, vx, vy, life, size), the stars thrown up (speed, life, size), the dew where plus signs break
// the floor (x, vx, vy, life, size) and rising off it (vx, vy, life)
const SPURT_X: f64 = 2.0;
const SPURT_Y: [f64; 2] = [2.0, 10.0];
const SPURT_VX: f64 = 25.0;
const SPURT_VY: [f64; 2] = [80.0, 170.0];
const SPURT_LIFE: [f64; 2] = [0.3, 0.6];
const SPURT_SIZE: [f64; 2] = [0.6, 1.0];
const STAR_V: [f64; 2] = [40.0, 120.0];
const STAR_LIFE: [f64; 2] = [0.4, 0.8];
const STAR_SIZE: [f64; 2] = [0.6, 2.0];
const DEW_X: f64 = 3.0;
const DEW_VX: f64 = 10.0;
const DEW_VY: [f64; 2] = [15.0, 40.0];
const DEW_LIFE: [f64; 2] = [0.3, 0.6];
const DEW_SIZE: [f64; 2] = [0.5, 1.2];
const MIST_VX: f64 = 5.0;
const MIST_VY: [f64; 2] = [10.0, 30.0];
const MIST_LIFE: [f64; 2] = [0.5, 1.0];

// the ring at its widest (its band, crest and riders), the plus signs sprouting anywhere within it and the dew they
// splash, the mist off the floor, the seed with its gather, flare and jet, the stars, and what throws light of them;
// the reach and the ring's width, the rise and the plus size move them
fn extent(o: &Opts) -> Extent {
    let (reach_o, ring_w, rise_k, plus_size) = (o.num("reach"), o.num("ring_width"), o.num("rise"), o.num("plus_size"));
    let ring = ellipse_reach(0.0, 0.0, reach_o + ring_w, (reach_o + ring_w) * SY);
    let (rg, pg, sg) = (o.num("ring_glow"), o.num("plus_signs_glow"), o.num("seed_glow"));
    let lit = |src: Extent, px: f64, k: f64| src.union(halo_reach(src, px, k));
    let crest = Extent::new(0.0, CREST[0] + CREST[1], 0.0, 0.0);
    let rim = |e: Extent, m: Extent| Extent::new(e.l + m.l, e.t + m.t, e.r + m.r, e.b + m.b);
    let mut e = lit(rim(ellipse_reach(0.0, 0.0, reach_o + ring_w, (reach_o + ring_w) * SY), crest).union(ring), RING_PX, rg);
    e = e.union(rim(ellipse_reach(0.0, 0.0, reach_o, reach_o * SY), reach(0.0, 0.0, RIDER_ARM * 2.0 + 4.0)));
    let l = js::round(PLUS_L * back_peak(POP_S) * plus_size);
    let g = js::max(l + 1.0, js::round(SPROUT_ARM) + 1.0) + 0.5;
    let (sx, sy) = (reach_o + SWAY + g, reach_o * SY);
    e = e.union(lit(Extent::new(sx, sy + 2.0 + RISE[1] * rise_k + g, sx, sy - 2.0 + g), PLUS_PX, pg));
    let dew = Fly::at(0.0, -1.0, DEW_LIFE[1]).x(-reach_o - DEW_X, reach_o + DEW_X).y(-reach_o * SY, reach_o * SY).speed([-DEW_VX, DEW_VX], [-DEW_VY[1], -DEW_VY[0]]);
    e = e.union(lit(twinkle(&dew, DEW_SIZE[1]), BIT_PX, pg));
    let mist = Fly::at(0.0, -1.0, MIST_LIFE[1]).x(-reach_o, reach_o).y(-reach_o * SY, reach_o * SY).speed([-MIST_VX, MIST_VX], [-MIST_VY[1], -MIST_VY[0]]);
    e = e.union(lit(ember(&mist, 1.0), BIT_PX, rg));
    e = e.union(lit(sparkle_reach(0.0, -3.0, SEED_ARM[0] + SEED_ARM[1]).union(reach(0.0, -3.0, FLARE)), SEED_PX, sg));
    let gather = Extent::new(GATHER[1], GATHER[1] * SY + GATHER_LIFT[1], GATHER[1], GATHER[1] * SY).grow(7.5);
    let jet = Extent::new(JET_W + 0.5, JET[0] + JET[1] + JET[2] + js::max(1.0, js::round(JET_ARM[0] + JET_ARM[1])) + 1.5, JET_W + 0.5, 2.5);
    e = e.union(lit(gather, BIT_PX, sg)).union(lit(jet, SEED_PX, sg));
    let spurt = Fly::at(0.0, 0.0, SPURT_LIFE[1]).x(-SPURT_X, SPURT_X).y(-SPURT_Y[1], -SPURT_Y[0]).speed([-SPURT_VX, SPURT_VX], [-SPURT_VY[1], -SPURT_VY[0]]);
    let stars = Fly::at(0.0, -3.0, STAR_LIFE[1]).speed([-STAR_V[1], STAR_V[1]], [-STAR_V[1], 0.0]);
    e.union(lit(mote(&spurt, SPURT_SIZE[1]).union(twinkle(&stars, STAR_SIZE[1])), BIT_PX, sg))
}

struct Site {
    x: f64,
    z: f64,
    t0: f64,
    rise: f64,
    life: f64,
    sway: f64,
    l: f64,
    thick: f64,
    popped: bool,
}
struct Rider {
    a: f64,
    w: f64,
}

struct HealAoe {
    c: Vec<u32>,
    reach: f64,
    r: Rng,
    ps: Particles,
    pp: Particles,
    pr: Particles,
    sites: Vec<Site>,
    riders: Vec<Rider>,
    t: f64,
    released: bool,
    roll: f64,
    ring_w: f64,
    rg: f64,
    pg: f64,
    sg: f64,
    plus_size: f64,
    burst: usize,
}

fn passed(d: f64, reach: f64, roll: f64) -> f64 {
    SEED + roll * (1.0 - js::cbrt(1.0 - js::min(0.999, d / reach)))
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let reach = o.num("reach");
    let roll = o.num("roll");
    let rise_k = o.num("rise");
    let r = Rng::new(o.num("seed"));
    let mk = |g: &[u8], v: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), ..Default::default() });
        for &k in g {
            ps.glow[k as usize] = v;
        }
        ps
    };
    let (rg, pg, sg) = (o.num("ring_glow"), o.num("plus_signs_glow"), o.num("seed_glow"));
    // the seed's, the dew of the plus signs' and the ring's mist, each lit by its own glow
    let ps = mk(&[P::STREAK, P::MOTE, P::STAR], sg);
    let pp = mk(&[P::STAR], pg);
    let pr = mk(&[P::EMBER], rg);
    // where plus signs sprout
    let sites = (0..o.num("plus") as usize)
        .map(|i| {
            let a = r.range(0.0, TAU);
            let d = reach * r.range(0.04, 0.92).sqrt();
            let big = i % 5 < 2;
            let t0 = passed(d, reach, roll) + r.range(0.0, 0.06);
            let rise = r.range(RISE[0], RISE[1]) * rise_k;
            let life = r.range(0.9, 1.3);
            let sway = r.range(0.0, TAU);
            Site {
                x: js::cos(a) * d,
                z: js::sin(a) * d,
                t0,
                rise,
                life,
                sway,
                l: if big {
                    3.0 + if i % 5 == 0 { 1.0 } else { 0.0 }
                } else if i % 5 == 2 {
                    1.0
                } else {
                    2.0
                },
                thick: if big { 3.0 } else { 1.0 },
                popped: false,
            }
        })
        .collect();
    // the rolling ring carries little lights round with it
    let n_riders = o.num("ring_lights") as usize;
    let riders = (0..n_riders)
        .map(|i| {
            let a = (i as f64 / n_riders as f64) * TAU + r.range(-0.2, 0.2);
            Rider { a, w: r.range(0.6, 1.1) * if i % 2 != 0 { 1.0 } else { -1.0 } }
        })
        .collect();
    Box::new(HealAoe { c, reach, r, ps, pp, pr, sites, riders, t: 0.0, released: false, roll, ring_w: o.num("ring_width"), rg, pg, sg, plus_size: o.num("plus_size"), burst: o.num("burst_stars") as usize })
}

impl HealAoe {
    fn front(&self, tt: f64) -> f64 {
        if tt < SEED {
            0.0
        } else {
            self.reach * ease::out_cubic(seg(tt, SEED, SEED + self.roll))
        }
    }

    fn wash(&self, p: &mut Painter) {
        let (c, t, reach) = (&self.c, self.t, self.reach);
        // the floor glows behind the front and fades after it
        let fr = self.front(t);
        if fr < 2.0 || t > 2.6 {
            return;
        }
        p.shade(-fr - 1.0, -fr * SY - 1.0, fr + 1.0, fr * SY + 1.0, |x, y, out| {
            let d = js::hypot(x, y / SY);
            if d > fr {
                return 0;
            }
            let age = t - passed(d, reach, self.roll);
            let k = js::exp(-age / 0.35) * smooth(fr, fr - 6.0, d) * (1.0 - smooth(1.4, 1.9, t));
            if k < 0.04 {
                return 0;
            }
            out.l = c[4];
            out.k = WASH * self.rg * k;
            0
        });
    }

    fn ring(&self, p: &mut Painter, back: bool) {
        let (c, t) = (&self.c, self.t);
        if t < SEED {
            return;
        }
        let u = seg(t, SEED, SEED + self.roll + 0.25);
        let fr = self.front(t);
        let k = if u < 0.7 { 1.0 } else { (1.0 - u) / 0.3 };
        if k <= 0.0 {
            return;
        }
        let keep_back = |g: f64| js::sin(g) < 0.0;
        let keep_front = |g: f64| js::sin(g) >= 0.0;
        band(p, 0.0, 0.0, fr, SY, js::max(2.0, self.ring_w * (1.0 - u * 0.7)), k, &c[2..], |g| if back { keep_back(g) } else { keep_front(g) }, t < SEED + 0.08);
        let keep: &dyn Fn(f64) -> bool = if back { &keep_back } else { &keep_front };
        oval(p, 0.0, 0.0, fr + 1.0, (fr + 1.0) * SY, |g: f64| if js::sin(g) > 0.3 { WHITE } else { c[6] }, k * if back { 0.7 } else { 1.0 }, Some(keep));
        // a crest of light blades flickers up along the front as it rolls
        let n = (fr * 0.9).ceil();
        let mut j = 0.0;
        while j < n {
            let g = (j / n) * TAU;
            let near = js::sin(g) >= 0.0;
            if !(near == back || rand!(j, (t * 20.0).floor()) > 0.45) {
                let x = js::cos(g) * fr;
                let y = js::sin(g) * fr * SY;
                let h = (1.0 + rand!(j, 7) * 4.0) * k * if near { 1.0 } else { 0.6 };
                let mut i = 1.0;
                while i <= h {
                    p.dot(x, y - i, if i > h - 1.0 { WHITE } else { c[6] }, k * (1.2 - i / (h + 1.0)));
                    i += 1.0;
                }
            }
            j += 1.0;
        }
        // lights riding round the ring as it rolls
        for rd in &self.riders {
            let g = rd.a + rd.w * (t - SEED) * 2.2;
            let near = js::sin(g) >= 0.0;
            if near == back {
                continue;
            }
            let x = js::cos(g) * fr;
            let y = js::sin(g) * fr * SY;
            if near {
                sparkle(p, x, y - 1.0, 2.0 + if js::sin(t * 9.0 + rd.a * 5.0) > 0.3 { 1.0 } else { 0.0 }, WHITE, c[6], 0.0);
            } else {
                p.dot(x, y, c[6], k);
            }
        }
    }

    fn sprouts(&self, p: &mut Painter, back: bool) {
        let (c, t) = (&self.c, self.t);
        for s in &self.sites {
            let a = t - s.t0;
            if a < 0.0 || a > s.life || (s.z < 0.0) != back {
                continue;
            }
            let u = a / s.life;
            let h = s.rise * ease::out_cubic(u);
            let x = s.x + js::sin(a * 4.0 + s.sway) * SWAY * u;
            let y = s.z * SY - 2.0 - h;
            let pop = ease::out_back_s(clamp01(a / 0.12), 2.6);
            let end = s.life - 0.15;
            let l = js::max(1.0, js::round(s.l * pop * self.plus_size - if back { 1.0 } else { 0.0 }));
            if a < 0.04 {
                sparkle(p, x, y, 3.0, WHITE, c[6], 0.0);
            } else if a < end {
                plus(
                    p,
                    x,
                    y,
                    l,
                    if back && l < 3.0 { 1.0 } else { s.thick },
                    if back { &c[0..7] } else { c },
                    if back { 0.8 } else { 1.0 },
                    !back && js::sin(a * 12.0 + s.sway * 3.0) > 0.8,
                );
            } else {
                let v = (a - end) / 0.15;
                for [dx, dy] in [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]] {
                    p.dot(x + dx * (2.0 + v * 5.0), y + dy * (2.0 + v * 5.0) - v * 2.0, if v < 0.4 { WHITE } else { c[6] }, 1.0 - v);
                }
            }
            // a thread of light still ties it to the floor while it rises
            if u < 0.5 {
                let mut j = 1.0;
                while j < h * (1.0 - u * 2.0) {
                    p.dot(s.x, s.z * SY - 2.0 - h + j + 3.0, c[5], (1.0 - j / h) * (1.0 - u * 2.0) * if back { 0.5 } else { 0.8 });
                    j += 1.5;
                }
            }
        }
    }
}

impl Sim for HealAoe {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let fr = self.front(self.t);
        let (c, r, t) = (&self.c, &self.r, self.t);
        // the seed gathers
        if t < SEED - 0.04 && r.chance(0.7) {
            let a = r.range(0.0, TAU);
            let d = r.range(GATHER[0], GATHER[1]);
            let x = js::cos(a) * d;
            let y = js::sin(a) * d * SY - r.range(GATHER_LIFT[0], GATHER_LIFT[1]);
            let tt = r.range(0.16, 0.24);
            let mut l = js::hypot(x, y + 3.0);
            if l == 0.0 || l.is_nan() {
                l = 1.0;
            }
            let v = (l * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, x, y, (-x / l) * v, ((-3.0 - y) / l) * v, tt, col, 1.0, 0.0, 0);
        }
        if !self.released && t >= SEED {
            self.released = true;
            for _ in 0..10 {
                let x = r.range(-SPURT_X, SPURT_X);
                let y = -r.range(SPURT_Y[0], SPURT_Y[1]);
                let vx = r.range(-SPURT_VX, SPURT_VX);
                let vy = -r.range(SPURT_VY[0], SPURT_VY[1]);
                let life = r.range(SPURT_LIFE[0], SPURT_LIFE[1]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(SPURT_SIZE[0], SPURT_SIZE[1]);
                self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            for _ in 0..self.burst {
                let a = r.range(PI * 1.05, PI * 1.95);
                let sp = r.range(STAR_V[0], STAR_V[1]);
                let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                self.ps.spawn(P::STAR, 0.0, -3.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
        }
        for s in &mut self.sites {
            if !s.popped && t >= s.t0 {
                s.popped = true;
                // a splash of dew where each one breaks the floor
                for _ in 0..3 {
                    let x = s.x + r.range(-DEW_X, DEW_X);
                    let vx = r.range(-DEW_VX, DEW_VX);
                    let vy = -r.range(DEW_VY[0], DEW_VY[1]);
                    let life = r.range(DEW_LIFE[0], DEW_LIFE[1]);
                    let col = if r.chance(0.5) { WHITE } else { c[6] };
                    let size = r.range(DEW_SIZE[0], DEW_SIZE[1]);
                    self.pp.spawn(P::STAR, x, s.z * SY - 1.0, vx, vy, life, col, size, 0.0, if s.z < 0.0 { 4 } else { 0 });
                }
            }
        }
        // dew rising off the glowing floor behind the ring
        if t > SEED + 0.1 && t < 1.9 && r.chance(0.35) {
            let a = r.range(0.0, TAU);
            let d = fr * r.next().sqrt();
            let vx = r.range(-MIST_VX, MIST_VX);
            let vy = -r.range(MIST_VY[0], MIST_VY[1]);
            let life = r.range(MIST_LIFE[0], MIST_LIFE[1]);
            self.pr.spawn(P::EMBER, js::cos(a) * d, js::sin(a) * d * SY - 1.0, vx, vy, life, c[5], 1.0, 0.0, if js::sin(a) < 0.0 { 4 } else { 0 });
        }
        self.ps.update(dt);
        self.pp.update(dt);
        self.pr.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.wash(p);
        p.on(Layer::Back);
        p.glowing(self.rg, |p| self.ring(p, true));
        p.on(Layer::Base);
        p.glowing(self.pg, |p| self.sprouts(p, true));
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Back));
            self.pp.draw(p, Some(Pass::Back));
            self.pr.draw(p, Some(Pass::Back));
        });
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.glowing(self.rg, |p| self.ring(p, false));
        let (c, t) = (&self.c, self.t);
        // the seed
        if t < SEED {
            let k = t / SEED;
            p.glowing(self.sg * (0.3 + 0.7 * k), |p| sparkle(p, 0.0, -3.0, SEED_ARM[0] + SEED_ARM[1] * k * k, WHITE, c[6], 0.0));
        } else if t < SEED + 0.2 {
            p.glowing(self.sg, |p| flare(p, 0.0, -3.0, FLARE * js::pow(1.0 - (t - SEED) / 0.2, 1.5), 1.0 - (t - SEED) / 0.2, &c[3..]));
        }
        // as it lets go, a jet of light leaps out of the floor
        let g = seg(t, SEED, SEED + 0.5);
        if g > 0.0 && g < 1.0 {
            let top = -JET[0] - JET[1] * ease::out_cubic(js::min(1.0, g * 2.2)) - JET[2] * g;
            let bot = -2.0 - 50.0 * ease::in_quad(seg(g, 0.35, 1.0));
            let w = 1.0 + 2.4 * (1.0 - g);
            if bot - top > 2.0 {
                p.glowing(self.sg, |p| {
                    p.beam(0.0, bot, 0.0, top, w * 2.0, |u: f64, v: f64| if v < 0.45 { WHITE } else if u > 0.8 { c[5] } else { c[6] }, 1.0);
                    sparkle(p, 0.0, top, JET_ARM[1] * (1.0 - g) + JET_ARM[0], WHITE, c[6], 0.0);
                });
            }
        }
        p.glowing(self.pg, |p| self.sprouts(p, false));
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Front));
            self.pp.draw(p, Some(Pass::Front));
            self.pr.draw(p, Some(Pass::Front));
        });
    }
}
