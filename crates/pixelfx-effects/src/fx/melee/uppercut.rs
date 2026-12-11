// The crescent recipe is adapted from Sprite Fusion's open-source slash, and the star from his impact
// (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{band, between, lit, on_swing, slash, slash_end, slash_reach, star, xs, ys, Span, Spike, Swing, SLASH_END_IN};
use pixelfx::core::bounds::{self, rect, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Uppercut",
        desc: "A crescent rises from the floor past the face, and at the top a comic impact star bursts: bold outline, hot core, burst lines, twinkles and sparks.",
        tags: &["melee", "uppercut", "punch", "rising", "launcher", "comic", "combat", "directional", "one-shot"],
        geometry,
        duration: 0.85,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#3a1408", "#7a2a10", "#c4501a", "#f08a2a", "#ffc94a", "#fff2a8", "#ffffff"],
            "outline": "#2a0a08",
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "radius": 27,
            "width": 13,
            "star": 1,
            "spikes": 10,
            "bursts": 8,
            "ring": 17,
            "glow": 0.45,
            "burst_sparks": 16,
            "twinkles": 6,
            "seed": 11
        }"##,
        controls: &[
            Control { key: "radius", label: "Swing radius", group: "Crescent", help: "How wide the rising curve is, in pixels.", kind: ControlKind::Num { min: 18.0, max: 34.0, step: 1.0 } },
            Control { key: "width", label: "Crescent width", group: "Crescent", help: "How thick the crescent is.", kind: ControlKind::Num { min: 7.0, max: 18.0, step: 0.5 } },
            Control { key: "star", label: "Star size", group: "Impact star", help: "How large the comic star bursts.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "spikes", label: "Star points", group: "Impact star", help: "Points on the impact star.", kind: ControlKind::Count { min: 4, max: 16 } },
            Control { key: "bursts", label: "Burst lines", group: "Impact star", help: "Short lines bursting round the star.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "ring", label: "Ring reach", group: "Impact star", help: "How far the ring round the star spreads, in pixels.", kind: ControlKind::Num { min: 8.0, max: 28.0, step: 1.0 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light on the crescent and star.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.01 } },
            Control { key: "burst_sparks", label: "Sparks", group: "Sparks", help: "Sparks thrown up from the impact.", kind: ControlKind::Count { min: 1, max: 32 } },
            Control { key: "twinkles", label: "Twinkles", group: "Sparks", help: "Twinkles left round the star.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "palette", label: "Punch colours", group: "Colour", help: "Ramp for the crescent and star, dark to light.", kind: ControlKind::Palette },
            Control { key: "outline", label: "Star outline", group: "Colour", help: "Colour of the star's bold outline.", kind: ControlKind::Color },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the flung sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let fists = pose! { ..READY, fx: 12, fy: -25, bx: 9, by: -27, crouch: 3, lean: 1 };
    let coil = pose! { ..fists, crouch: 7, lean: 3, fx: 8, fy: -11, bx: 8, by: -27, ffx: 10, fbx: -9 };
    let top = pose! { ..fists, x: 1, y: -11, crouch: -1, lean: 2, fx: 12, fy: -42, bx: -6, by: -21, ffx: 8, ffy: -8, fbx: -3, fby: -2, toeB: true, ghost: 1 };
    Act {
        targets: vec![TargetDef { x: Some(44.0) }],
        poses: Some(vec![
            key(-0.42, fists.clone()),
            key(-0.16, coil.clone()),
            key(0.0, pose! { ..coil, crouch: 8 }),
            key_how(0.03, pose! { ..fists, y: -4, crouch: 1, lean: 4, fx: 18, fy: -27, bx: -5, by: -23, ffx: 9, fbx: -7, toeB: true, ghost: 1 }, "snap"),
            key_how(0.076, top.clone(), "snap"),
            key(0.3, pose! { ..top, y: -13, ghost: PV::Undef }),
            key_how(0.56, pose! { ..top, y: 0, crouch: 2, fx: 13, fy: -31, ffx: 7, ffy: -6, fbx: -5, fby: -5, ghost: PV::Undef }, "in"),
            key_how(0.6, pose! { ..fists, y: 0, crouch: 7, lean: 3, fx: 12, fy: -14, bx: -6, by: -16, ffx: 10, fbx: -9 }, "snap"),
            key(0.98, fists),
        ]),
        hits: vec![Hit { t: 0.076, stop: Some(0.13), shake: Some(0.18), amp: Some(2.0), push: Some(-2.6), straw: Some(18.0), y: Some(-34.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.03, x: 8.0, n: Some(6.0), dir: None, c: None }, Dust { t: 0.6, x: 0.0, n: Some(6.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

struct Burst {
    a: f64,
    r0: f64,
    l: f64,
}

#[derive(Clone, Copy)]
struct Knobs {
    sparks: usize,
    twinkles: usize,
    star: f64,
    ring: f64,
    glow: f64,
}

struct Uppercut {
    c: Vec<u32>,
    ink: u32,
    rg: Rng,
    ps: Particles,
    lights: Lights,
    a: Swing,
    sx: f64,
    sy: f64,
    hit_t: f64,
    spikes: Vec<Spike>,
    bursts: Vec<Burst>,
    t: f64,
    hit: bool,
    kicked: bool,
    k: Knobs,
}

// the crescent: its middle, where it starts, and how far round it goes; the speed lines beside it (the share of the radius
// they stand out by, then a fixed offset, where they start, their length) and how far they rise
const AT: [f64; 2] = [8.0, -25.0];
const A0: f64 = 1.08;
const SPAN: f64 = 2.5;
const LINES: [[f64; 4]; 3] = [[1.0, 7.0, -16.0, 18.0], [1.0, 11.0, -30.0, 12.0], [0.0, -4.0, -40.0, 10.0]];
const LINE_RISE: f64 = 30.0;
// the light riding the crescent (how far in, radius); where the star sits past the crescent's end
const RIDE: (f64, f64) = (5.0, 34.0);
const HIT: [f64; 2] = [3.0, -5.0];
// the dust off the floor: across, speed, rise, life, size
const KICK_AT: f64 = 18.0;
const KICK_X: Span = [-4.0, 4.0];
const KICK_V: Span = [-30.0, 30.0];
const KICK_RISE: Span = [5.0, 20.0];
const KICK_LIFE: Span = [0.3, 0.55];
const KICK_SIZE: Span = [1.5, 2.6];
// the star's points: how far each turns off its place, the length of the odd and even ones and how much longer they grow,
// their widths; how far the star overshoots as it pops, and how much bigger its outline is
const SPIKE_TURN: Span = [-0.12, 0.12];
const SPIKE_LEN: (f64, f64) = (7.0, 13.0);
const SPIKE_GROW: Span = [0.0, 4.0];
const SPIKE_W: (f64, f64) = (2.2, 3.0);
const STAR_POP: f64 = 1.2;
const STAR_RIM: f64 = 1.12;
const STAR_LIGHT: f64 = 30.0;
// the burst lines: how far each turns off its place, how far out they start and how much further they fly, length
const BURST_TURN: Span = [-0.15, 0.15];
const BURST_AT: Span = [15.0, 18.0];
const BURST_OUT: f64 = 10.0;
const BURST_LEN: Span = [5.0, 9.0];
// the ring's start radius; the lights at the hit (radius, strength); the sparks (aim spread, speed, life); the twinkles
// (distance, life, size, speed, lift)
const RING_AT: f64 = 7.0;
const HIT_LIGHT: [(f64, f64); 2] = [(56.0, 0.6), (18.0, 0.7)];
const SPARK_AIM: f64 = 1.6;
const SPARK_V: Span = [120.0, 320.0];
const SPARK_LIFE: Span = [0.15, 0.45];
const TWINKLE_D: Span = [14.0, 24.0];
const TWINKLE_LIFE: Span = [0.25, 0.5];
const TWINKLE_SIZE: Span = [1.4, 2.6];
const TWINKLE_V: f64 = 20.0;
const TWINKLE_LIFT: f64 = 10.0;

// up from the floor in front, bowing forward past the face, to the top
fn swing(o: &Opts) -> Swing {
    Swing { cx: AT[0], cy: AT[1], r: o.num("radius"), sy: 1.0, rot: 0.0, a0: A0, dir: -1.0, span: SPAN, w: o.num("width"), t0: 0.02, sweep: 0.07, hold: 0.05, trail: 0.22, ..Swing::DEFAULT }
}

// the crescent, the lines and light beside it, the star with its ring, burst lines and lights, and what flies off it
fn geometry(o: &Opts) -> Geometry {
    let on = |key: &str| o.num(key) > 0.0;
    let a = swing(o);
    let mut e = slash_reach(&a);
    for [share, off, y0, l] in LINES {
        let x = a.cx + a.r * share + off;
        e = e.union(rect([x, x], [y0 - LINE_RISE, y0 + l]).grow(1.0));
    }
    e = e.union(lit(band(&a, [0.0, a.span], [a.r - RIDE.0; 2]), RIDE.1, o.num("glow")));
    let end = Swing { r: a.r - SLASH_END_IN * a.w, ..a.clone() };
    let top = band(&end, [a.span; 2], [end.r; 2]);
    let (hx, hy) = ([xs(top)[0] + HIT[0], xs(top)[1] + HIT[0]], [ys(top)[0] + HIT[1], ys(top)[1] + HIT[1]]);
    let hit = rect(hx, hy);
    let sc = STAR_POP * o.num("star");
    let (len, w) = (SPIKE_LEN.1 + SPIKE_GROW[1], SPIKE_W.1);
    e = e.union(hit.grow(STAR_RIM * sc * len + w + 1.5));
    e = e.union(lit(hit, STAR_LIGHT, o.num("glow")));
    for (r, k) in HIT_LIGHT {
        e = e.union(lit(hit, r, k));
    }
    e = e.union(hit.grow(RING_AT + o.num("ring") + 1.0));
    if on("bursts") {
        e = e.union(hit.grow(BURST_AT[1] + BURST_OUT + BURST_LEN[1] + 1.0));
    }
    if on("burst_sparks") {
        e = e.union(super::lib_::spark_reach(hx, hy, [-PI / 2.0 - SPARK_AIM, -PI / 2.0 + SPARK_AIM], SPARK_V, [0.0; 2], SPARK_LIFE[1]));
    }
    if on("twinkles") {
        let f = Fly::over(
            [hx[0] - TWINKLE_D[1], hx[1] + TWINKLE_D[1]],
            [hy[0] - TWINKLE_D[1], hy[1] + TWINKLE_D[1]],
            [-TWINKLE_V, TWINKLE_V],
            [-TWINKLE_V - TWINKLE_LIFT, TWINKLE_V - TWINKLE_LIFT],
            TWINKLE_LIFE[1],
        );
        e = e.union(bounds::twinkle(&f, TWINKLE_SIZE[1]));
    }
    let kick = Fly::over([KICK_AT + KICK_X[0], KICK_AT + KICK_X[1]], [-1.0, -1.0], KICK_V, [-KICK_RISE[1], -KICK_RISE[0]], KICK_LIFE[1]);
    e = e.union(bounds::dust(&kick, KICK_SIZE[1]));
    e.slack().geometry()
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let ink = o.color("outline");
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let a = Swing { ramp: c.clone(), ..swing(o) };
    let top = slash_end(&a);
    let (sx, sy, hit_t) = (top.x + HIT[0], top.y + HIT[1], a.t0 + a.sweep * 0.8);
    let (ns, nb) = (o.num("spikes") as usize, o.num("bursts") as usize);
    let spikes = (0..ns)
        .map(|i| {
            let an = (i as f64 / ns as f64) * TAU + between(&rg, SPIKE_TURN) - PI / 2.0;
            let len = (if i % 2 != 0 { SPIKE_LEN.0 } else { SPIKE_LEN.1 }) + between(&rg, SPIKE_GROW);
            Spike { a: an, len, w: if i % 2 != 0 { SPIKE_W.0 } else { SPIKE_W.1 } }
        })
        .collect();
    let bursts = (0..nb)
        .map(|i| {
            let an = (i as f64 / nb as f64) * TAU + 0.2 + between(&rg, BURST_TURN);
            let r0 = between(&rg, BURST_AT);
            let l = between(&rg, BURST_LEN);
            Burst { a: an, r0, l }
        })
        .collect();
    let k = Knobs { sparks: o.num("burst_sparks") as usize, twinkles: o.num("twinkles") as usize, star: o.num("star"), ring: o.num("ring"), glow: o.num("glow") };
    Box::new(Uppercut { c, ink, rg, ps, lights: Lights::new(), a, sx, sy, hit_t, spikes, bursts, t: 0.0, hit: false, kicked: false, k })
}

impl Sim for Uppercut {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, c, t, sx, sy) = (&self.rg, &self.c, self.t, self.sx, self.sy);
        if !self.kicked {
            self.kicked = true;
            // the fist comes up off the floor
            for _ in 0..4 {
                let x = KICK_AT + between(rg, KICK_X);
                let vx = between(rg, KICK_V);
                let vy = -between(rg, KICK_RISE);
                let life = between(rg, KICK_LIFE);
                let size = between(rg, KICK_SIZE);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, hex("#6a6080"), size, 0.0, 0);
            }
        }
        if !self.hit && t >= self.hit_t {
            self.hit = true;
            self.lights.add(sx, sy, HIT_LIGHT[0].0, c[4], HIT_LIGHT[0].1, 0.4);
            self.lights.add(sx, sy, HIT_LIGHT[1].0, WHITE, HIT_LIGHT[1].1, 0.08);
            for _ in 0..self.k.sparks {
                let a = -PI / 2.0 + rg.range(-SPARK_AIM, SPARK_AIM);
                let sp = between(rg, SPARK_V);
                let life = between(rg, SPARK_LIFE);
                self.ps.spawn(P::SPARK, sx, sy, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.k.twinkles {
                let a = rg.range(0.0, TAU);
                let d = between(rg, TWINKLE_D);
                let life = between(rg, TWINKLE_LIFE);
                let col = if rg.chance(0.5) { c[5] } else { WHITE };
                let size = between(rg, TWINKLE_SIZE);
                let delay = rg.range(0.04, 0.18);
                self.ps.spawn(P::STAR, sx + js::cos(a) * d, sy + js::sin(a) * d, js::cos(a) * TWINKLE_V, js::sin(a) * TWINKLE_V - TWINKLE_LIFT, life, col, size, delay, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, a, sx, sy, ink) = (&self.c, self.t, &self.a, self.sx, self.sy, self.ink);
        slash(p, a, t, 0.0);
        // speed lines rising beside the crescent while it goes up
        let u = t - a.t0;
        if u > 0.0 && u < 0.16 {
            for [share, off, y0, l] in LINES {
                let dx = a.cx + a.r * share + off;
                let k = u / 0.16;
                let y = y0 - LINE_RISE * k;
                let mut d = 0.0;
                while d < l {
                    p.dot(dx, y + d, if d < 3.0 { WHITE } else if d < l * 0.5 { c[5] } else { c[3] }, (1.0 - d / l) * (1.0 - k));
                    d += 1.0;
                }
            }
        }
        if u > 0.0 && u < a.sweep + 0.06 {
            let [x, y] = on_swing(a, a.r - RIDE.0, a.span * ease::out_expo(clamp01(u / a.sweep)));
            p.glow(x, y, RIDE.1, c[3], self.k.glow * (1.0 - u / (a.sweep + 0.06)));
        }
        // the comic star: pops past full size, holds, then shrinks away turning, with burst lines round it
        let q = t - self.hit_t;
        if (0.0..0.36).contains(&q) {
            let pop = ease::out_back_s(clamp01(q / 0.05), 2.6);
            let out = 1.0 - smooth(0.16, 0.36, q);
            let sc = pop * self.k.star * (0.35 + 0.65 * out);
            let turn = q * 1.2;
            let sp: Vec<Spike> = self.spikes.iter().map(|s| Spike { a: s.a + turn, ..*s }).collect();
            if sc > 0.08 {
                star(p, sx, sy, &sp, sc * STAR_RIM, 1.0, ink, ink, ink, ink);
                star(p, sx, sy, &sp, sc, 1.0, if q < 0.05 { WHITE } else { c[6] }, c[4], c[3], c[2]);
            }
            p.glow(sx, sy, STAR_LIGHT, c[4], self.k.glow * out);
        }
        if (0.02..0.24).contains(&q) {
            // a ring bursts out round the star, white to orange, breaking into dots
            let k = (q - 0.02) / 0.22;
            let r = RING_AT + self.k.ring * ease::out_cubic(k);
            let th = js::max(1.0, 2.2 * (1.0 - k));
            let col = if k < 0.25 {
                WHITE
            } else if k < 0.5 {
                c[5]
            } else if k < 0.75 {
                c[4]
            } else {
                c[3]
            };
            let mut an = 0.0;
            while an < TAU {
                let mut o = 0.0;
                while o < th {
                    p.dot(sx + js::cos(an) * (r - o), sy + js::sin(an) * (r - o), col, 1.15 - k);
                    o += 0.5;
                }
                an += 0.6 / r;
            }
        }
        if (0.02..0.2).contains(&q) {
            let k = (q - 0.02) / 0.18;
            for b in &self.bursts {
                let r0 = b.r0 + BURST_OUT * ease::out_cubic(k);
                let ca = js::cos(b.a);
                let sa = js::sin(b.a);
                p.line(sx + ca * r0, sy + sa * r0, sx + ca * (r0 + b.l * (1.0 - k)), sy + sa * (r0 + b.l * (1.0 - k)), if k < 0.4 { WHITE } else { c[5] }, 1.1 - k);
            }
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
