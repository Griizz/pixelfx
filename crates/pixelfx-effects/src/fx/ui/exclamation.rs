use super::lib_::actor_box;
use pixelfx::core::bounds::{box_reach, halo_reach, ray_reach, reach, sweep, twinkle, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Exclamation",
        desc: "A bold ! springs up off the hero's head, stretching as it shoots up and squashing as it lands; surprise ticks flick out, it wobbles, then pops away.",
        tags: &["ui", "alert", "surprise", "emote", "character", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a1405", "#6a2e06", "#b85a0a", "#f08c14", "#ffc23a", "#ffe580", "#fff6c8", "#ffffff"],
            "height": 45,
            "wobble": 0.28,
            "ticks": 3,
            "tick_len": 1,
            "burst": 8,
            "pop": 7,
            "mark_glow": 1,
            "sparkles_glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "height", label: "Height above head", group: "Mark", help: "How high the mark rests above the head, in pixels.", kind: ControlKind::Num { min: 35.0, max: 60.0, step: 1.0 } },
            Control { key: "wobble", label: "Wobble", group: "Mark", help: "How much the mark wobbles after it lands.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control::glow("mark_glow", "Mark"),
            Control { key: "ticks", label: "Surprise ticks", group: "Ticks", help: "Ticks flicking out on each side.", kind: ControlKind::Count { min: 0, max: 5 } },
            Control { key: "tick_len", label: "Tick length", group: "Ticks", help: "How long the ticks are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "burst", label: "Launch stars", group: "Sparkles", help: "Stars as the mark leaves the head.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "pop", label: "Pop stars", group: "Sparkles", help: "Stars as the mark pops away.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("sparkles_glow", "Sparkles"),
            Control { key: "palette", label: "Colours", group: "Colour", help: "Mark and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let startled = pose! { turn: 1, y: -5, crouch: -1, fx: -14, fy: -34, bx: 15, by: -34, ffx: -3, ffy: -6, fbx: 4, fby: -6 };
    let settled = pose! { turn: 1, fx: -10, fy: -23, bx: 11, by: -23, ffx: -3, fbx: 4 };
    Act {
        poses: Some(vec![
            key(-0.08, READY.clone()),
            key_how(0.0, startled.clone(), "snap"),
            key_how(0.14, pose! { ..startled, y: 0, crouch: 4, ffy: -4, fby: -4, fy: -26, by: -26 }, "in"),
            key(0.3, settled.clone()),
            key(1.1, settled),
            key(1.4, READY.clone()),
        ]),
        dust: vec![Dust { t: 0.14, x: 0.0, n: Some(4.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

const DUR: f64 = 1.4;
const HEAD: f64 = -40.0;
const POP: f64 = 1.1;
// what reaches: the mark's shade box (left, top, right, bottom round its foot), its spring (stiffness, damping, launch
// speed), its glow (radius, strength, extra on the pop), the sparkle and the middle of the mark above its foot; the
// ticks' orbit (start, swell, each side's angle step, first angle, long and short beat lengths); the launch burst
// (spread, speed, spawn) and the pop's stars (speed, spawn spread)
const BANG_BOX: [f64; 4] = [16.0, 34.0, 16.0, 6.0];
const SPRING: [f64; 3] = [900.0, 14.0, -420.0];
// the glow of the mark is this much stronger on the pop
const POP_GLOW: f64 = 0.86;
// the most pixels that sit within one block of the halo's cells: the mark, a star
const MARK_PX: f64 = 200.0;
const STAR_PX: f64 = 17.0;
const MARK_MID: f64 = 13.0;
const SPARKLE: [f64; 3] = [-3.0, 22.0, 3.5];
const TICKS: [f64; 4] = [14.0, 7.0, 0.42, 0.55];
const TICK_LEN: [f64; 2] = [6.0, 4.5];
const BURST: [f64; 5] = [1.3, 40.0, 90.0, 4.0, 2.0];
const POP_STARS: [f64; 4] = [30.0, 60.0, 5.0, 9.0];

// the actor, the mark (its box, glow and sparkle) over the height its spring takes its foot to, the ticks round the
// head where it rests and the stars of the launch and the pop
fn extent(o: &Opts) -> Extent {
    let rest = -o.num("height");
    // the foot's spring, stepped as `update` steps it at its slowest
    let (mut y, mut vy, mut lo, mut hi) = (HEAD, SPRING[2], HEAD, HEAD);
    for _ in 0..(POP / SIM_STEP).ceil() as usize {
        vy += (-(y - rest) * SPRING[0] - vy * SPRING[1]) * SIM_STEP;
        y += vy * SIM_STEP;
        (lo, hi) = (lo.min(y), hi.max(y));
    }
    let mark = box_reach(-BANG_BOX[0], -BANG_BOX[1], BANG_BOX[2], BANG_BOX[3]).union(reach(SPARKLE[0], -SPARKLE[1], 4.0 + 2.0 * js::round(SPARKLE[2])));
    let (mg, sg) = (o.num("mark_glow"), o.num("sparkles_glow"));
    let mark = sweep(mark, [0.0, 0.0], [lo, hi]);
    let mut e = mark.union(halo_reach(mark, MARK_PX, mg));
    if let Some(a) = o.actor() {
        e = e.union(actor_box(a));
    }
    let ticks = o.num("ticks");
    if ticks > 0.0 {
        let long = if ticks > 1.0 { 1.0 } else { 0.75 };
        let span = TICKS[3] + (ticks - 1.0) * TICKS[2];
        let r = (0..=64).map(|i| i as f64 / 64.0).map(|u| TICKS[0] + TICKS[1] * ease::out_cubic(u) + TICK_LEN[0].max(TICK_LEN[1]) * o.num("tick_len") * js::sin(u * PI) * long).fold(0.0, f64::max);
        e = e.union(ray_reach(0.0, rest - MARK_MID, [-PI / 2.0 - span, -PI / 2.0 + span], r, 0.5));
    }
    if o.num("burst") > 0.0 {
        let s = twinkle(&Fly::at(0.0, HEAD - BURST[4], 0.4).x(-BURST[3], BURST[3]).polar([-PI / 2.0 - BURST[0], -PI / 2.0 + BURST[0]], [BURST[1], BURST[2]]), 1.3);
        e = e.union(s).union(halo_reach(s, STAR_PX, sg));
    }
    if o.num("pop") > 0.0 {
        let s = twinkle(&Fly::at(0.0, rest - MARK_MID, 0.35).x(-POP_STARS[2], POP_STARS[2]).y(-POP_STARS[3], POP_STARS[3]).polar([0.0, TAU], [POP_STARS[0], POP_STARS[1]]), 1.4);
        e = e.union(s).union(halo_reach(s, STAR_PX, sg));
    }
    e
}

// the mark: a bar that tapers to its foot and a round dot, with a dark outline, lit down its left side,
// turned by a about its foot
#[allow(clippy::too_many_arguments)]
fn bang(p: &mut Painter, c: &[u32], x: f64, y: f64, sx: f64, sy: f64, a: f64, white: bool) {
    let ca = js::cos(a);
    let sa = js::sin(a);
    let hw = |v: f64| 2.3 + (-v - 10.0) * 0.09;
    let in_bar = |u: f64, v: f64| v > -24.0 && v < -9.5 && u.abs() < hw(v);
    let in_dot = |u: f64, v: f64| js::hypot(u, v + 3.6) < 3.3;
    let inside = |u: f64, v: f64| in_bar(u, v) || in_dot(u, v);
    p.shade(x - BANG_BOX[0], y - BANG_BOX[1], x + BANG_BOX[2], y + BANG_BOX[3], |px, py, _o| {
        let dx = px - x;
        let dy = py - y;
        let u = (dx * ca + dy * sa) / sx;
        let v = (-dx * sa + dy * ca) / sy;
        let ex = 1.0 / sx;
        let ey = 1.0 / sy;
        if !inside(u, v) {
            return if inside(u - ex, v) || inside(u + ex, v) || inside(u, v - ey) || inside(u, v + ey) { c[0] } else { 0 };
        }
        if white {
            return WHITE;
        }
        if in_dot(u, v) {
            return if js::hypot(u + 1.2, v + 4.8) < 1.2 {
                WHITE
            } else if u + v + 3.6 < -0.5 {
                c[6]
            } else if u + v + 3.6 < 1.5 {
                c[5]
            } else {
                c[4]
            };
        }
        let w = hw(v);
        let q = (u + w) / (2.0 * w);
        if q < 0.28 {
            return if v < -20.0 { WHITE } else { c[7] };
        }
        if q > 0.74 {
            return c[4];
        }
        if v < -18.0 {
            c[6]
        } else {
            c[5]
        }
    });
}

// the mark's foot: shot up off the head with a spring, so it overshoots and settles
struct Mark {
    y: f64,
    vy: f64,
    sq: f64,
    landed: bool,
}

struct Exclamation {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    mark_glow: f64,
    m: Mark,
    t: f64,
    popped: bool,
    sprung: bool,
    rest: f64,
    wobble: f64,
    ticks: usize,
    tick_len: f64,
    burst: usize,
    pop: usize,
}

const END: f64 = DUR - 0.05;

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    ps.glow[P::STAR as usize] = o.num("sparkles_glow");
    Box::new(Exclamation {
        c,
        r,
        ps,
        mark_glow: o.num("mark_glow"),
        m: Mark { y: HEAD, vy: SPRING[2], sq: 0.0, landed: false },
        t: 0.0,
        popped: false,
        sprung: false,
        rest: -o.num("height"),
        wobble: o.num("wobble"),
        ticks: o.num("ticks") as usize,
        tick_len: o.num("tick_len"),
        burst: o.num("burst") as usize,
        pop: o.num("pop") as usize,
    })
}

impl Sim for Exclamation {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        let t = self.t;
        let m = &mut self.m;
        if t < POP {
            // a stiff spring pulls it to its rest above the head
            m.vy += (-(m.y - self.rest) * SPRING[0] - m.vy * SPRING[1]) * dt;
            m.y += m.vy * dt;
            if !m.landed && m.vy > 0.0 {
                m.landed = true;
                m.sq = 1.0;
            }
        }
        m.sq = js::max(0.0, m.sq - dt / 0.12);
        // it leaves the head with a little burst of light
        if !self.sprung && t >= 0.04 {
            self.sprung = true;
            for i in 0..self.burst {
                let an = -PI / 2.0 + r.range(-BURST[0], BURST[0]);
                let sp = r.range(BURST[1], BURST[2]);
                let x = r.range(-BURST[3], BURST[3]);
                let life = r.range(0.2, 0.4);
                let col = r.pick(&[c[7], c[6], c[5]]);
                self.ps.spawn(P::STAR, x, HEAD - BURST[4], js::cos(an) * sp, js::sin(an) * sp, life, col, if i % 3 != 0 { 0.6 } else { 1.3 }, 0.0, 0);
            }
        }
        if !self.popped && t >= POP + 0.05 {
            self.popped = true;
            for i in 0..self.pop {
                let an = (i as f64 / self.pop as f64) * TAU + r.range(-0.2, 0.2);
                let sp = r.range(POP_STARS[0], POP_STARS[1]);
                let life = js::min(r.range(0.2, 0.35), END - t);
                let col = r.pick(&[c[7], c[6], c[5]]);
                self.ps.spawn(P::STAR, js::cos(an) * POP_STARS[2], self.rest - MARK_MID + js::sin(an) * POP_STARS[3], js::cos(an) * sp, js::sin(an) * sp, life, col, if i % 3 != 0 { 0.6 } else { 1.4 }, 0.0, 0);
            }
        }
        self.ps.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, k, m) = (&self.c, self.t, &self.m);
        // surprise ticks: three flick out each side on the spring, and again on a second beat
        for (t0, len) in [(0.04, TICK_LEN[0]), (0.48, TICK_LEN[1])] {
            let u = (k - t0) / 0.24;
            if u <= 0.0 || u >= 1.0 {
                continue;
            }
            for s in [-1.0, 1.0] {
                for i in 0..self.ticks {
                    let an = -PI / 2.0 + s * (TICKS[3] + i as f64 * TICKS[2]);
                    let r0 = TICKS[0] + TICKS[1] * ease::out_cubic(u);
                    let l = len * self.tick_len * js::sin(u * PI) * (if i == 1 { 1.0 } else { 0.75 });
                    let cx = 0.0;
                    let cy = self.rest - MARK_MID;
                    let ca = js::cos(an);
                    let sa = js::sin(an);
                    if l < 0.8 {
                        continue;
                    }
                    p.line(cx + ca * r0, cy + sa * r0, cx + ca * (r0 + l), cy + sa * (r0 + l), |q: f64| if q < 0.5 { WHITE } else { c[5] }, 1.0);
                }
            }
        }
        // the mark: stretched while it shoots up, squashed as it lands, wobbling, white on the pop
        let pu = (k - POP) / 0.06;
        if pu < 1.0 {
            let speed = js::min(1.0, m.vy.abs() / 420.0);
            let up = if m.vy < 0.0 { speed } else { 0.0 };
            let mut sx = 1.0 - 0.3 * up + 0.3 * m.sq;
            let mut sy = 1.0 + 0.45 * up - 0.28 * m.sq;
            if k < 0.05 {
                sx *= k / 0.05;
                sy *= k / 0.05;
            }
            if pu > 0.0 {
                sx = 1.0 + 0.3 * pu;
                sy = sx;
            }
            let wob = self.wobble * js::exp(-k * 4.0) * js::sin(k * 26.0);
            let white = k < 0.06 || pu > 0.0;
            p.glowing(self.mark_glow * (1.0 + if white { POP_GLOW } else { 0.0 }), |p| {
                if sx > 0.1 {
                    bang(p, c, 0.0, m.y, sx, sy, wob, white);
                }
                if k > 0.6 && k < 0.85 {
                    sparkle(p, SPARKLE[0], m.y - SPARKLE[1], SPARKLE[2] * js::sin(((k - 0.6) / 0.25) * PI), c[7], c[6], 0.0);
                }
            });
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
    }
}
