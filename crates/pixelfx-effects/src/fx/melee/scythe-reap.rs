// The crescent and trace recipe is adapted from Sprite Fusion's open-source slash, and the vapour from his
// ice and poison (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{band, between, glow_along, lit, neg, on_swing, smear, sparkle_over, travel, xs, ys, Span, Swing, OUT_BACK_PEAK};
use pixelfx::core::bounds::{self, drift, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Scythe reap",
        desc: "A slow, huge dark crescent reaps round the front with a pale ghostly edge; it hangs, then tears away from the tail into curling wisps and cold vapour.",
        tags: &["melee", "scythe", "reap", "dark", "ghost", "death", "slash", "combat", "one-shot"],
        geometry,
        duration: 2.1,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#07040c", "#140a22", "#24113a", "#3b1d58", "#5a3a82", "#7fd6c0", "#d8fff2", "#ffffff"],
            "radius": 52,
            "width": 21,
            "arc": 3.5,
            "glow": 0.3,
            "glint": 9,
            "mist": 0.5,
            "wisp_gap": 0.022,
            "puffs": 0.5,
            "twinkles": 0.2,
            "seed": 13
        }"##,
        controls: &[
            Control { key: "radius", label: "Scythe radius", group: "Blade", help: "How wide the reaping curve is, in pixels.", kind: ControlKind::Num { min: 36.0, max: 58.0, step: 1.0 } },
            Control { key: "width", label: "Blade width", group: "Blade", help: "How thick the dark crescent is.", kind: ControlKind::Num { min: 10.0, max: 28.0, step: 0.5 } },
            Control { key: "arc", label: "Reap arc", group: "Blade", help: "How far round the front the blade reaps, in radians.", kind: ControlKind::Num { min: 2.5, max: 3.8, step: 0.05 } },
            Control { key: "glow", label: "Ghost glow", group: "Blade", help: "Strength of the pale light along the blade.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "glint", label: "Tip glint", group: "Blade", help: "Size of the cold glint where the blade stops, in pixels.", kind: ControlKind::Num { min: 0.0, max: 14.0, step: 0.5 } },
            Control { key: "wisp_gap", label: "Wisp spacing", group: "Tearing", help: "How far apart wisps peel off the tail: smaller is denser.", kind: ControlKind::Num { min: 0.01, max: 0.06, step: 0.002 } },
            Control { key: "puffs", label: "Vapour puffs", group: "Tearing", help: "How often a cold puff leaves with each wisp.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "twinkles", label: "Twinkles", group: "Tearing", help: "How often a pale speck leaves with each wisp.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "mist", label: "Edge mist", group: "Tearing", help: "How much vapour the edge sheds as it goes.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "palette", label: "Ghost colours", group: "Colour", help: "Ramp for the blade and mist, dark to pale.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    // the butt rests on the floor in one hand; both hands take it out to the right, and he turns with it round the front
    let rest = pose! { ..READY, weapon: "scythe", x: 2, sa: -1.5, fx: 11, fy: -22, bx: 7, by: -16 };
    let out = pose! { ..rest, two: true, crouch: 4, lean: 4, fx: 17, fy: -27, sa: -0.45, ffx: 11, fbx: -8 };
    let end = pose! { ..rest, two: true, x: 0, yaw: 3.14, crouch: 6, lean: 4, fx: 15, fy: -24, sa: 0.3, ffx: 11, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(66.0) }],
        poses: Some(vec![
            key(-0.56, rest.clone()),
            key(-0.26, out.clone()),
            key(0.08, pose! { ..out, crouch: 5 }),
            key(0.2, pose! { ..out, yaw: 0.8, crouch: 5, lean: 3, fx: 16, fy: -23, sa: 0.1, ghost: 1 }),
            key(0.3, pose! { ..out, x: 1, yaw: 1.9, crouch: 6, lean: 3, fx: 15, fy: -23, sa: 0.2, ghost: 1 }),
            key(0.42, end.clone()),
            key(0.92, pose! { ..end, crouch: 5 }),
            key(1.3, pose! { ..rest, x: 1, yaw: 1.4, crouch: 4 }),
            key(1.7, rest),
        ]),
        hits: vec![Hit { t: 0.14, stop: Some(0.12), shake: Some(0.16), amp: Some(2.0), push: Some(2.4), straw: Some(20.0), skin: Skin::Is("shadow"), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.3, x: 2.0, n: Some(6.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

const WIND: f64 = 0.08;
const SWEEP: f64 = 0.34;
const HANG: f64 = 0.14;
const TEAR: f64 = 0.55;
const T0: f64 = WIND;
const T1: f64 = WIND + SWEEP;
const T2: f64 = T1 + HANG;
const T3: f64 = T2 + TEAR;
fn head(t: f64) -> f64 {
    ease::in_out_sine(clamp01((t - T0) / SWEEP))
}

// the reap: its middle, how flat it is, how far it lifts into a cone, its turn and where it starts; the light along the
// blade (how far in, radius); the glints at the blade's point (how far in, strength, arm at the start and strength)
const AT: [f64; 2] = [8.0, -33.0];
const SY: f64 = 0.6;
const K: f64 = 0.1;
const ROT: f64 = 0.08;
const A0: f64 = -0.5;
const RIDE: (f64, f64) = (2.0, 14.0);
const TIP_IN: f64 = 3.0;
const START_GLINT: (f64, f64) = (6.0, 0.45);
const END_GLINT_K: f64 = 0.55;
// the cold gathering on the blade before it moves: how far off its point, speed, life, size
const WIND_IN: f64 = 4.0;
const WIND_X: Span = [-14.0, 14.0];
const WIND_Y: Span = [-8.0, 8.0];
const WIND_VX: Span = [-10.0, 10.0];
const WIND_VY: Span = [-6.0, 6.0];
const WIND_LIFE: Span = [0.3, 0.5];
const WIND_SIZE: Span = [1.5, 2.5];
// the vapour off the edge: how far along its sweep it starts, how fast it goes along it, how fast it rises, life, size
const MIST_AT: Span = [0.75, 1.0];
const MIST_ALONG: f64 = 20.0;
const MIST_RISE: Span = [4.0, 14.0];
const MIST_LIFE: Span = [0.5, 0.9];
const MIST_SIZE: Span = [2.0, 3.5];
// the wisps peeling off the tail: how far in from the edge they start, speed across and up, life, and how they move (lift,
// sway, drag across and up, their glow)
const WISP_IN: Span = [0.0, 8.0];
const WISP_VX: Span = [-12.0, 12.0];
const WISP_VY: Span = [8.0, 26.0];
const WISP_LIFE: Span = [0.5, 0.9];
const WISP_LIFT: f64 = 30.0;
const WISP_SWAY: f64 = 120.0;
const WISP_DRAG: (f64, f64) = (2.0, 1.2);
const WISP_GLOW: (f64, f64) = (5.0, 0.25);
// the puffs that leave with a wisp (speed across and up, life, size) and the twinkles (how far off, life, size, rise)
const PUFF_VX: Span = [-10.0, 10.0];
const PUFF_VY: Span = [6.0, 18.0];
const PUFF_LIFE: Span = [0.55, 0.85];
const PUFF_SIZE: Span = [2.5, 4.5];
const TWINKLE_AT: Span = [-3.0, 3.0];
const TWINKLE_LIFE: Span = [0.25, 0.5];
const TWINKLE_SIZE: Span = [0.6, 1.6];
const TWINKLE_RISE: f64 = 6.0;

// a wide reap from out on the right, round the front of the fighter, to the left
fn reap(o: &Opts) -> Swing {
    Swing { cx: AT[0], cy: AT[1], r: o.num("radius"), sy: SY, k: K, rot: ROT, a0: A0, dir: 1.0, span: o.num("arc"), ..Swing::DEFAULT }
}

// vapour (it glows with a haze round it, up to a tenth of its size more than a plain dust puff)
fn vapour(f: &Fly, size: f64) -> Extent {
    bounds::dust(f, size).grow(0.1 * size)
}

// the blade and its glow, the glints at its point, and the vapour, wisps, puffs and twinkles off its tail and edge
fn geometry(o: &Opts) -> Geometry {
    let on = |key: &str| o.num(key) > 0.0;
    let a = reap(o);
    let w = o.num("width");
    let path = band(&a, [0.0, a.span], [a.r; 2]);
    let mut e = band(&a, [0.0, a.span], [a.r - w, a.r]).grow(0.5);
    e = e.union(lit(band(&a, [0.0, a.span], [a.r - RIDE.0; 2]), RIDE.1, o.num("glow")));
    let start = band(&a, [0.0; 2], [a.r - TIP_IN; 2]);
    e = e.union(sparkle_over(start, START_GLINT.0, START_GLINT.1));
    let end = band(&a, [a.span; 2], [a.r - TIP_IN; 2]);
    e = e.union(sparkle_over(end, o.num("glint") * OUT_BACK_PEAK, END_GLINT_K));
    let from = band(&a, [0.0; 2], [a.r - WIND_IN; 2]);
    let wind = Fly::over([xs(from)[0] + WIND_X[0], xs(from)[1] + WIND_X[1]], [ys(from)[0] + WIND_Y[0], ys(from)[1] + WIND_Y[1]], WIND_VX, WIND_VY, WIND_LIFE[1]);
    e = e.union(vapour(&wind, WIND_SIZE[1]));
    if on("mist") {
        let f = Fly::over(xs(path), ys(path), [-MIST_ALONG, MIST_ALONG], neg(MIST_RISE), MIST_LIFE[1]);
        e = e.union(vapour(&f, MIST_SIZE[1]));
    }
    let tail = band(&a, [0.0, a.span], [a.r - WISP_IN[1], a.r]);
    let wisps = Fly::over(xs(tail), ys(tail), WISP_VX, neg(WISP_VY), WISP_LIFE[1]);
    let thread = drift(&wisps, [-WISP_SWAY, WISP_SWAY], [-WISP_LIFT; 2], WISP_DRAG.0, WISP_DRAG.1);
    e = e.union(thread.grow(1.0));
    e = e.union(lit(thread, WISP_GLOW.0, WISP_GLOW.1));
    if on("puffs") {
        let f = Fly::over(xs(tail), ys(tail), PUFF_VX, neg(PUFF_VY), PUFF_LIFE[1]);
        e = e.union(vapour(&f, PUFF_SIZE[1]));
    }
    if on("twinkles") {
        let f = Fly::over([xs(tail)[0] + TWINKLE_AT[0], xs(tail)[1] + TWINKLE_AT[1]], [ys(tail)[0] + TWINKLE_AT[0], ys(tail)[1] + TWINKLE_AT[1]], [0.0; 2], [-TWINKLE_RISE; 2], TWINKLE_LIFE[1]);
        e = e.union(bounds::twinkle(&f, TWINKLE_SIZE[1]));
    }
    e.slack().geometry()
}

#[derive(Clone, Copy)]
struct Knobs {
    w: f64,
    glow: f64,
    glint: f64,
    mist: f64,
    gap: f64,
    puffs: f64,
    twinkles: f64,
}

struct Wisp {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    max: f64,
    seed: f64,
    pts: Vec<[f64; 2]>,
    far: bool,
}

struct ScytheReap {
    c: Vec<u32>,
    rg: Rng,
    ps: Particles,
    lights: Lights,
    a: Swing,
    wisps: Vec<Wisp>,
    t: f64,
    last_tear: f64,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), haze: Some(c[5]), ..Default::default() });
    // a wide reap from out on the right, round the front of the fighter, to the left
    let a = reap(o);
    let k = Knobs { w: o.num("width"), glow: o.num("glow"), glint: o.num("glint"), mist: o.num("mist"), gap: o.num("wisp_gap"), puffs: o.num("puffs"), twinkles: o.num("twinkles") };
    Box::new(ScytheReap { c, rg, ps, lights: Lights::new(), a, wisps: Vec::new(), t: 0.0, last_tear: 0.0, k })
}

impl ScytheReap {
    // how far the tear has eaten in from the tail (0..1 of the span)
    fn tear(&self) -> f64 {
        smooth(T2, T3, self.t)
    }
    fn blade(&self, p: &mut Painter, half: f64) {
        let (c, t, a, w0, glow) = (&self.c, self.t, &self.a, self.k.w, self.k.glow);
        let uu = a.span * head(t);
        let k = self.tear();
        if uu < 0.02 || k >= 1.0 {
            return;
        }
        let ramp: Vec<u32> = if half < 0.0 { vec![c[0], c[0], c[1], c[2], c[3], c[4], c[5], c[6]] } else { c.clone() };
        smear(
            p,
            a,
            0.0,
            uu,
            w0,
            |u, r, out, _| {
                let v = u / uu;
                let w = w0 * js::pow(js::sin(PI * js::pow(v, 1.7)), 0.55);
                if w < 0.5 {
                    return 0;
                }
                let q = (a.r - r) / w;
                if q < 0.0 || q > 1.0 {
                    return 0;
                }
                // torn away from the tail: a ragged front of per-pixel thresholds
                let n = rand!((u * 40.0).floor(), r.floor(), 7);
                if k > 0.0 && (u / a.span) < k * 1.2 - n * 0.2 {
                    return 0;
                }
                // a pale ghostly rim, a dark body that deepens inward, a faint lit seam
                let ci: usize = if q < 0.08 {
                    7
                } else if q < 0.16 {
                    6
                } else if q < 0.25 {
                    5
                } else if q < 0.4 {
                    4
                } else if q < 0.62 {
                    3
                } else {
                    2
                };
                out.c = ramp[if t > T1 && q < 0.2 { ci - 1 } else { ci }];
                out.a = js::min(1.0, v / 0.25);
                0
            },
            half,
            1.0,
        );
        glow_along(p, a, a.r - RIDE.0, js::max(0.0, k * 1.2 * a.span - 0.3), uu, RIDE.1, c[5], |u: f64| glow * (u / uu), half, 0.25);
    }
    fn threads(&self, p: &mut Painter, back: bool) {
        let c = &self.c;
        for w in &self.wisps {
            if w.far != back {
                continue;
            }
            let life = 1.0 - w.max / w.life;
            let len = w.pts.len();
            for i in 1..len {
                let f = i as f64 / len as f64;
                p.line(w.pts[i - 1][0], w.pts[i - 1][1], w.pts[i][0], w.pts[i][1], if f > 0.75 { c[6] } else if f > 0.4 { c[5] } else { c[3] }, life * (0.3 + 0.7 * f));
            }
            if life > 0.5 {
                p.glow(w.x, w.y, WISP_GLOW.0, c[5], WISP_GLOW.1 * life);
            }
        }
    }
}

impl Sim for ScytheReap {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let k = self.tear();
        let (rg, c, t, a, kn) = (&self.rg, &self.c, self.t, &self.a, self.k);
        // the cold gathers on the blade before it moves
        if t < WIND && rg.chance(0.5) {
            let [x, y] = on_swing(a, a.r - WIND_IN, 0.0);
            let px = x + between(rg, WIND_X);
            let py = y + between(rg, WIND_Y);
            let vx = between(rg, WIND_VX);
            let vy = between(rg, WIND_VY);
            let life = between(rg, WIND_LIFE);
            let size = between(rg, WIND_SIZE);
            self.ps.spawn(P::VAPOUR, px, py, vx, vy, life, c[5], size, 0.0, 0);
        }
        // the edge sheds a little vapour as it goes
        if t > T0 && t < T1 && rg.chance(kn.mist) {
            let tr = travel(a, a.span * head(t) * between(rg, MIST_AT));
            let vy = -between(rg, MIST_RISE);
            let life = between(rg, MIST_LIFE);
            let size = between(rg, MIST_SIZE);
            self.ps.spawn(P::VAPOUR, tr.x, tr.y, tr.dx * MIST_ALONG, vy, life, c[6], size, 0.0, if js::sin(tr.a) < 0.0 { PF::BACK } else { 0 });
        }
        // tearing away: wisps peel off where the crescent is coming apart
        let mut u = self.last_tear;
        while u < k * 1.15 {
            let uu = js::min(1.0, u) * a.span;
            let ar = Swing { r: a.r - between(rg, WISP_IN), ..a.clone() };
            let tr = travel(&ar, uu);
            let far = js::sin(tr.a) < 0.0;
            let vx = between(rg, WISP_VX);
            let vy = -between(rg, WISP_VY);
            let life = between(rg, WISP_LIFE);
            let seed = rg.range(0.0, 100.0);
            self.wisps.push(Wisp { x: tr.x, y: tr.y, vx, vy, life, max: 0.0, seed, pts: Vec::new(), far });
            if rg.chance(kn.puffs) {
                let vx = between(rg, PUFF_VX);
                let vy = -between(rg, PUFF_VY);
                let life = between(rg, PUFF_LIFE);
                let col = if rg.chance(0.5) { c[5] } else { c[4] };
                let size = between(rg, PUFF_SIZE);
                self.ps.spawn(P::VAPOUR, tr.x, tr.y, vx, vy, life, col, size, 0.0, if far { PF::BACK } else { 0 });
            }
            if rg.chance(kn.twinkles) {
                let px = tr.x + between(rg, TWINKLE_AT);
                let py = tr.y + between(rg, TWINKLE_AT);
                let life = between(rg, TWINKLE_LIFE);
                let col = if rg.chance(0.5) { c[6] } else { WHITE };
                let size = between(rg, TWINKLE_SIZE);
                self.ps.spawn(P::STAR, px, py, 0.0, -TWINKLE_RISE, life, col, size, 0.0, if far { PF::BACK } else { 0 });
            }
            u += kn.gap;
        }
        self.last_tear = js::max(self.last_tear, k * 1.15);
        // wisps rise, sway and curl, leaving a fading thread behind them
        self.wisps.retain_mut(|w| {
            w.max += dt;
            if w.max > w.life {
                return false;
            }
            w.vy -= WISP_LIFT * dt;
            w.vx += js::sin(w.max * 9.0 + w.seed) * WISP_SWAY * dt;
            w.vx -= w.vx * WISP_DRAG.0 * dt;
            w.vy -= w.vy * WISP_DRAG.1 * dt;
            w.x += w.vx * dt;
            w.y += w.vy * dt;
            w.pts.push([w.x, w.y]);
            if w.pts.len() > 14 {
                w.pts.remove(0);
            }
            true
        });
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.blade(p, -1.0);
        self.ps.draw(p, Some(Pass::Back));
        self.threads(p, true);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.blade(p, 1.0);
        let (c, t, a, kn) = (&self.c, self.t, &self.a, self.k);
        // the blade's point glints cold as it sets off and where it stops
        if t < WIND + 0.05 {
            let [x, y] = on_swing(a, a.r - TIP_IN, 0.0);
            sparkle(p, x, y, START_GLINT.0 * js::min(1.0, t / 0.04) * (1.0 - smooth(WIND - 0.02, WIND + 0.05, t)), c[6], c[5], START_GLINT.1);
        }
        let g = t - T1 + 0.06;
        if g > 0.0 && g < 0.3 {
            let [x, y] = on_swing(a, a.r - TIP_IN, a.span);
            sparkle(p, x, y, kn.glint * ease::out_back(js::min(1.0, g / 0.06)) * (1.0 - g / 0.3), c[6], c[5], END_GLINT_K);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.threads(p, false);
        self.lights.draw(p);
    }
}
