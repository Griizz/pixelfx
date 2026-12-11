// The crescent shading, cooling ramp, dotted trace, glint and spark recipe is adapted from Sprite Fusion's
// open-source slash (https://www.spritefusion.com/pixel-art-vfx/slash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{band, between, glow_along, heading, lit, neg, on_swing, smear, sparkle_over, trace, travel, xs, ys, Span, Swing, OUT_BACK_PEAK};
use pixelfx::core::bounds::{self, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spin slash",
        desc: "The blade whirls once round the waist on a tilted plane, behind the body and back in front; the closed ring flares white, dissolves into a dotted trace and throws sparks.",
        tags: &["melee", "slash", "spin", "sword", "aoe", "combat", "one-shot"],
        geometry,
        duration: 0.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#16224a", "#1f4a86", "#2a7fc0", "#48b8ec", "#9fe2ff", "#e2f7ff", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "radius": 46,
            "width": 16,
            "squash": 0.27,
            "swell": 6,
            "glow": 1,
            "shave_gap": 0.3,
            "edge_sparks": 9,
            "ring_sparks": 16,
            "twinkles": 6,
            "glint": 10,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "radius", label: "Ring radius", group: "Ring", help: "How wide the whirl is round the waist, in pixels.", kind: ControlKind::Num { min: 30.0, max: 56.0, step: 1.0 } },
            Control { key: "width", label: "Ring width", group: "Ring", help: "How thick the whirling edge is.", kind: ControlKind::Num { min: 8.0, max: 22.0, step: 0.5 } },
            Control { key: "squash", label: "Ring squash", group: "Ring", help: "How flat the ring is seen from the side.", kind: ControlKind::Num { min: 0.15, max: 0.5, step: 0.01 } },
            Control { key: "swell", label: "Ring swell", group: "Ring", help: "How far the closed ring swells outward, in pixels.", kind: ControlKind::Num { min: 0.0, max: 14.0, step: 0.5 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "How strongly light rides the edge and ring.", kind: ControlKind::Num { min: 0.0, max: 1.8, step: 0.05 } },
            Control { key: "glint", label: "Closing glint", group: "Light", help: "Size of the star glint where the ring closes, in pixels.", kind: ControlKind::Num { min: 0.0, max: 16.0, step: 0.5 } },
            Control { key: "shave_gap", label: "Shaving spacing", group: "Sparks", help: "Spacing of shavings peeled off the edge: smaller is denser.", kind: ControlKind::Num { min: 0.15, max: 1.2, step: 0.05 } },
            Control { key: "edge_sparks", label: "Edge sparks", group: "Sparks", help: "Sparks thrown off where the edge closes.", kind: ControlKind::Count { min: 1, max: 18 } },
            Control { key: "ring_sparks", label: "Ring sparks", group: "Sparks", help: "Sparks flung from all round the ring.", kind: ControlKind::Count { min: 1, max: 32 } },
            Control { key: "twinkles", label: "Twinkles", group: "Sparks", help: "Twinkles left hanging on the ring.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "palette", label: "Blade colours", group: "Colour", help: "Ramp for the whirl, dark to light.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the flung sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let stance = pose! { ..READY, weapon: "sword", fx: 12, fy: -21, sa: -0.85 };
    // he really turns: forward, away from us, facing back, towards us, and round to the front
    let wound = pose! { ..stance, crouch: 6, lean: -2, yaw: 1.1, fx: 13, fy: -20, sa: 0.3, bx: 6, by: -24, ffx: 8, fbx: -8 };
    let wide = pose! { ..stance, crouch: 5, lean: 3, fx: 21, fy: -21, sa: 0.05, bx: -9, by: -23, ffx: 11, fbx: -11 };
    Act {
        targets: vec![TargetDef { x: Some(60.0) }],
        poses: Some(vec![
            key(-0.46, stance.clone()),
            key(-0.2, wound.clone()),
            key(-0.02, pose! { ..wound, crouch: 7, yaw: 1.3 }),
            key_how(0.0, pose! { ..wide, sa: -0.1, ghost: 1 }, "snap"),
            key_how(0.05, pose! { ..wide, yaw: -1.57, ghost: 1 }, "snap"),
            key_how(0.09, pose! { ..wide, yaw: -3.14, ghost: 1 }, "snap"),
            key_how(0.13, pose! { ..wide, yaw: -4.71, ghost: 1 }, "snap"),
            key_how(0.17, wide.clone(), "snap"),
            key(0.56, pose! { ..wide, crouch: 4, lean: 2 }),
            key(0.92, stance),
        ]),
        hits: vec![Hit { t: 0.17, stop: Some(0.12), shake: Some(0.16), amp: Some(2.0), push: Some(2.4), straw: Some(16.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.0, x: 0.0, n: Some(6.0), dir: None, c: None }, Dust { t: 0.17, x: 12.0, n: Some(6.0), dir: Some(1.0), c: None }],
        ..Act::DEFAULT
    }
}

const SW: f64 = 0.17; // the edge goes once round
const FLARE: f64 = 0.3; // the closed ring flares and dissolves
// fraction of the turn the edge has made
fn turn(t: f64) -> f64 {
    1.0 - js::pow(1.0 - clamp01(t / SW), 1.6)
}
// when the edge passed fraction f
fn passed_at(f: f64) -> f64 {
    SW * (1.0 - js::pow(1.0 - clamp01(f), 1.0 / 1.6))
}

const WE: f64 = 5.0;
// the whirl: its middle, its turn, where it starts, how far its plane lifts, the echo's share of the radius and lift; the
// light along the edge (how far in, radius, strength near and far); the ring that closes (its thickest, its light's
// strength, how far in its trace and glow sit)
const AT: [f64; 2] = [0.0, -17.0];
const ROT: f64 = -0.1;
const A0: f64 = 0.5;
const K: f64 = 0.15;
const ECHO: (f64, f64) = (0.8, 0.1);
const EDGE_GLOW: (f64, f64, f64, f64) = (5.0, 14.0, 0.3, 0.2);
const RING_TH: f64 = 9.0;
const RING_GLOW: f64 = 0.32;
const RING_IN: (f64, f64) = (2.0, 0.5);
// the shavings off the edge (speed, how much of the radial push, how much of the tangent's rise, lift, life, size)
const SHAVE_V: Span = [40.0, 120.0];
const SHAVE_RADIAL: f64 = 0.35;
const SHAVE_DY: f64 = 0.6;
const SHAVE_LIFT: Span = [5.0, 30.0];
const SHAVE_LIFE: Span = [0.22, 0.45];
const SHAVE_SIZE: f64 = 0.55;
// the light where it closes (down, radius, strength); the sparks off the closing edge (aim, speed, lift, life) and round the
// ring (speed, lift, life); the twinkles (how far in and out of the edge, rise, life, size)
const LIGHT: (f64, f64, f64) = (4.0, 90.0, 0.4);
const EDGE_AIM: Span = [-0.45, 0.35];
const EDGE_V: Span = [160.0, 360.0];
const EDGE_LIFT: Span = [20.0, 70.0];
const EDGE_LIFE: Span = [0.14, 0.36];
const RING_V: Span = [110.0, 260.0];
const RING_LIFT: Span = [20.0, 80.0];
const RING_LIFE: Span = [0.12, 0.32];
const TWINKLE_R: Span = [-1.0, 3.0];
const TWINKLE_RISE: Span = [2.0, 8.0];
const TWINKLE_LIFE: Span = [0.25, 0.5];
const TWINKLE_SIZE: Span = [1.2, 2.6];
// the glints (how far in off the edge, strength at the start with its arm, strength where it closes) and the light on the
// head (how far in, radius and strength near and far)
const GLINT_IN: f64 = 3.0;
const START_GLINT: (f64, f64) = (7.0, 0.5);
const END_GLINT_K: f64 = 0.6;
const HEAD_GLOW: (f64, f64, f64, f64, f64) = (5.0, 38.0, 0.5, 26.0, 0.3);

// the spin starts front-right, goes up the right side, behind the body, down the left and back across the front, with a
// thinner echo just inside, a beat behind
fn rings(o: &Opts) -> (Swing, Swing) {
    let a = Swing { cx: AT[0], cy: AT[1], r: o.num("radius"), sy: o.num("squash"), rot: ROT, a0: A0, dir: -1.0, k: K, ..Swing::DEFAULT };
    let e = Swing { r: a.r * ECHO.0, k: ECHO.1, ..a.clone() };
    (a, e)
}

// the whirling edge and its echo, the ring that closes, and the shavings, sparks and twinkles it throws off
fn geometry(o: &Opts) -> Geometry {
    let on = |key: &str| o.num(key) > 0.0;
    let (a, echo) = rings(o);
    let all = [0.0, TAU];
    let path = band(&a, all, [a.r; 2]);
    let mut e = band(&a, all, [a.r - o.num("width"), a.r]).grow(0.5);
    e = e.union(band(&echo, all, [echo.r - WE, echo.r]).grow(0.5));
    let glow = o.num("glow");
    e = e.union(lit(band(&a, all, [a.r - EDGE_GLOW.0; 2]), EDGE_GLOW.1, EDGE_GLOW.2 * glow));
    let swell = o.num("swell");
    e = e.union(band(&a, all, [a.r - RING_TH, a.r + swell]).grow(0.5));
    e = e.union(lit(band(&a, all, [a.r - RING_IN.0, a.r + swell - RING_IN.0]), EDGE_GLOW.1, RING_GLOW * glow));
    e = e.union(band(&a, all, [a.r - RING_IN.1; 2]).grow(1.0));
    let push = SHAVE_V[1] * (1.0 + SHAVE_RADIAL);
    let f = Fly::over(xs(path), ys(path), [-push, push], [-SHAVE_V[1] * SHAVE_DY - SHAVE_LIFT[1], SHAVE_V[1] * SHAVE_DY - SHAVE_LIFT[0]], SHAVE_LIFE[1]);
    e = e.union(bounds::mote(&f, SHAVE_SIZE));
    e = e.union(lit(Extent::point(AT[0], AT[1] + LIGHT.0), LIGHT.1, LIGHT.2));
    if on("edge_sparks") {
        let end = band(&a, [TAU; 2], [a.r; 2]);
        let aim = heading(&a, [TAU; 2]);
        e = e.union(super::lib_::spark_reach(xs(end), ys(end), [aim[0] + EDGE_AIM[0], aim[1] + EDGE_AIM[1]], EDGE_V, EDGE_LIFT, EDGE_LIFE[1]));
    }
    if on("ring_sparks") {
        e = e.union(super::lib_::spark_reach(xs(path), ys(path), [0.0, TAU], RING_V, RING_LIFT, RING_LIFE[1]));
    }
    if on("twinkles") {
        let at = band(&a, all, [a.r + TWINKLE_R[0], a.r + TWINKLE_R[1]]);
        let f = Fly::over(xs(at), ys(at), [0.0; 2], neg(TWINKLE_RISE), TWINKLE_LIFE[1]);
        e = e.union(bounds::twinkle(&f, TWINKLE_SIZE[1]));
    }
    let start = band(&a, [0.0; 2], [a.r - GLINT_IN; 2]);
    e = e.union(sparkle_over(start, START_GLINT.0, START_GLINT.1));
    let end = band(&a, [TAU; 2], [a.r - GLINT_IN; 2]);
    e = e.union(sparkle_over(end, o.num("glint") * OUT_BACK_PEAK, END_GLINT_K));
    let head = band(&a, all, [a.r - HEAD_GLOW.0; 2]);
    e = e.union(lit(head, HEAD_GLOW.1, HEAD_GLOW.2 * glow));
    e = e.union(lit(head, HEAD_GLOW.3, HEAD_GLOW.4 * glow));
    e.slack().geometry()
}

#[derive(Clone, Copy)]
struct Knobs {
    w: f64,
    swell: f64,
    glow: f64,
    gap: f64,
    edge_sparks: usize,
    ring_sparks: usize,
    twinkles: usize,
    glint: f64,
}

struct SpinSlash {
    c: Vec<u32>,
    dim: Vec<u32>,
    rg: Rng,
    ps: Particles,
    lights: Lights,
    a: Swing,
    e: Swing,
    t: f64,
    closed: bool,
    last_u: f64,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let (a, e) = rings(o);
    // the far half sits deeper in the ramp
    let dim = vec![c[0], c[0], c[1], c[2], c[3], c[4], c[5]];
    let k = Knobs {
        w: o.num("width"),
        swell: o.num("swell"),
        glow: o.num("glow"),
        gap: o.num("shave_gap"),
        edge_sparks: o.num("edge_sparks") as usize,
        ring_sparks: o.num("ring_sparks") as usize,
        twinkles: o.num("twinkles") as usize,
        glint: o.num("glint"),
    };
    Box::new(SpinSlash { c, dim, rg, ps, lights: Lights::new(), a, e, t: 0.0, closed: false, last_u: 0.0, k })
}

impl SpinSlash {
    // the smear: thickest just behind the edge, thinning and cooling where the edge passed longer ago
    #[allow(clippy::too_many_arguments)]
    fn body(&self, p: &mut Painter, s: &Swing, w0: f64, lag: f64, half: f64, rim: bool) {
        let t = self.t;
        let uu = TAU * turn(t - lag);
        let ramp = if half < 0.0 { &self.dim } else { &self.c };
        let n = self.c.len();
        let nf = n as f64;
        if uu < 0.02 || t - lag > SW + 0.02 {
            return;
        }
        smear(
            p,
            s,
            0.0,
            uu,
            w0,
            |u, r, out, _| {
                let age = t - lag - passed_at(u / TAU);
                let lead = uu - u;
                let w = w0 * js::pow(clamp01(lead / 0.85), 0.5) * (0.3 + 0.7 * js::exp(-age / 0.075)) * js::pow(clamp01(u / 1.3), 0.7);
                if w < 0.45 {
                    return 0;
                }
                let q = (s.r - r) / w;
                if q < 0.0 || q > 1.0 {
                    return 0;
                }
                // white rim while fresh, then darker steps inward, with age and towards the tail
                let ci = if rim && q < 0.26 && age < 0.06 { 0.0 } else { js::round(q * (nf - 1.0) * 0.7 + age * 13.0 + (if rim { 0.4 } else { 1.4 })) };
                out.c = ramp[n - 1 - clamp(ci, 0.0, nf - 1.0) as usize];
                out.a = js::min(1.0, u / 1.1 + 0.2);
                0
            },
            half,
            1.0,
        );
    }

    fn ring(&self, p: &mut Painter, half: f64) {
        let (t, a, c, glow) = (self.t, &self.a, &self.c, self.k.glow);
        // the swept smear and its echo
        self.body(p, &self.e, WE, 0.025, half, false);
        self.body(p, a, self.k.w, 0.0, half, true);
        if t < SW + 0.04 {
            glow_along(p, a, a.r - EDGE_GLOW.0, 0.0, TAU * turn(t), EDGE_GLOW.1, c[3], |u: f64| (if half < 0.0 { EDGE_GLOW.3 } else { EDGE_GLOW.2 }) * glow * js::exp(-(t - passed_at(u / TAU)) / 0.08), half, 0.35);
        }
        if t < SW {
            return;
        }
        // closed: the ring flares white, swells a little, thins, cools and breaks into dots
        let f = (t - SW) / FLARE;
        let ramp = if half < 0.0 { &self.dim } else { &self.c };
        if f < 1.0 {
            let rr = a.r + self.k.swell * ease::out_cubic(f);
            let th = if f < 0.13 { RING_TH } else { js::max(1.0, 6.0 * js::pow(1.0 - f, 1.5) + 0.5) };
            let s = Swing { r: rr, ..a.clone() };
            let step: usize = if f < 0.13 {
                6
            } else if f < 0.3 {
                5
            } else if f < 0.55 {
                4
            } else {
                3
            };
            smear(
                p,
                &s,
                0.0,
                TAU,
                th,
                |_, r, out, _| {
                    let q = (rr - r) / th;
                    if q < 0.0 || q > 1.0 {
                        return 0;
                    }
                    out.c = if f < 0.13 {
                        if q < 0.6 {
                            WHITE
                        } else {
                            ramp[5]
                        }
                    } else if q < 0.45 {
                        ramp[step]
                    } else {
                        ramp[step - 1]
                    };
                    out.a = if f < 0.4 { 1.0 } else { 1.3 - f };
                    0
                },
                half,
                1.0,
            );
            glow_along(p, &s, rr - RING_IN.0, 0.0, TAU, EDGE_GLOW.1, c[4], RING_GLOW * glow * (1.0 - f) * (1.0 - f), half, 0.35);
        }
        // a dotted trace of the blade's path lingers where the ring was, fading
        let k = 1.0 - clamp01((t - SW - 0.06) / 0.4);
        if k > 0.0 {
            trace(p, a, a.r - RING_IN.1, 0.0, TAU, ramp[4], |u: f64| clamp01(k * 1.5 - rand!((u * 30.0).floor(), 5) * 0.8) * 0.95, half, 0.6);
        }
    }
}

impl Sim for SpinSlash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, c, t, a, k) = (&self.rg, &self.c, self.t, &self.a, self.k);
        let uu = TAU * turn(t);
        // shavings peel off the edge as it goes round, flung along its path
        if t < SW {
            let mut u = self.last_u;
            while u < uu {
                let tr = travel(a, u);
                let ox = tr.x - a.cx;
                let oy = tr.y - a.cy;
                let h = js::hypot(ox, oy);
                let l = if h == 0.0 || h.is_nan() { 1.0 } else { h };
                let sp = between(rg, SHAVE_V);
                let vy = tr.dy * sp * SHAVE_DY - between(rg, SHAVE_LIFT);
                let life = between(rg, SHAVE_LIFE);
                let col = c[4 + rg.int(0.0, 1.0) as usize];
                self.ps.spawn(P::MOTE, tr.x, tr.y, tr.dx * sp + (ox / l) * sp * SHAVE_RADIAL, vy, life, col, SHAVE_SIZE, 0.0, if js::sin(tr.a) < 0.0 { PF::BACK } else { 0 });
                u += k.gap;
            }
            self.last_u = uu;
        }
        if !self.closed && t >= SW {
            self.closed = true;
            self.lights.add(a.cx, a.cy + LIGHT.0, LIGHT.1, c[3], LIGHT.2, 0.4);
            // sparks off the edge where it closes, and all round the ring along its turn
            let end = travel(a, TAU);
            for _ in 0..k.edge_sparks {
                let an = js::atan2(end.dy, end.dx) + between(rg, EDGE_AIM);
                let sp = between(rg, EDGE_V);
                let vy = js::sin(an) * sp - between(rg, EDGE_LIFT);
                let life = between(rg, EDGE_LIFE);
                self.ps.spawn(P::SPARK, end.x, end.y, js::cos(an) * sp, vy, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..k.ring_sparks {
                let u = rg.range(0.0, TAU);
                let tr = travel(a, u);
                let sp = between(rg, RING_V);
                let vy = tr.dy * sp - between(rg, RING_LIFT);
                let life = between(rg, RING_LIFE);
                self.ps.spawn(P::SPARK, tr.x, tr.y, tr.dx * sp, vy, life, 0, 1.0, 0.0, if js::sin(tr.a) < 0.0 { PF::BACK } else { 0 });
            }
            // and twinkles left hanging on the ring
            for _ in 0..k.twinkles {
                let u = rg.range(0.0, TAU);
                let [x, y] = on_swing(a, a.r + between(rg, TWINKLE_R), u);
                let vy = -between(rg, TWINKLE_RISE);
                let life = between(rg, TWINKLE_LIFE);
                let col = if rg.chance(0.5) { c[5] } else { WHITE };
                let size = between(rg, TWINKLE_SIZE);
                let delay = rg.range(0.04, 0.16);
                self.ps.spawn(P::STAR, x, y, 0.0, vy, life, col, size, delay, if js::sin(a.a0 + a.dir * u) < 0.0 { PF::BACK } else { 0 });
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.ring(p, -1.0);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.ring(p, 1.0);
        let (c, t, a, k) = (&self.c, self.t, &self.a, self.k);
        // the blade catches the light as it sets off, and glints again where the ring closes
        if t < 0.06 {
            let [x, y] = on_swing(a, a.r - GLINT_IN, 0.0);
            sparkle(p, x, y, START_GLINT.0 * (1.0 - t / 0.06), c[5], c[3], START_GLINT.1);
        }
        let g = t - SW * 0.85;
        let tip = on_swing(a, a.r - GLINT_IN, TAU);
        if g > 0.0 && g < 0.24 {
            sparkle(p, tip[0], tip[1], k.glint * ease::out_back(js::min(1.0, g / 0.05)) * (1.0 - g / 0.24), c[5], c[3], END_GLINT_K);
        }
        // light rides the edge
        if t < SW + 0.05 {
            let uu = TAU * turn(t);
            let [x, y] = on_swing(a, a.r - HEAD_GLOW.0, uu);
            let far = js::sin(a.a0 + a.dir * uu) < 0.0;
            p.glow(x, y, if far { HEAD_GLOW.3 } else { HEAD_GLOW.1 }, c[3], (if far { HEAD_GLOW.4 } else { HEAD_GLOW.2 }) * k.glow * (1.0 - smooth(SW - 0.04, SW + 0.05, t)));
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
