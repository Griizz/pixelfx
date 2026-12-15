// The breakup (the outline flickering on, a white hero frame, the body bursting into bits of light) follows
// Sprite Fusion's open-source blink (https://www.spritefusion.com/pixel-art-vfx/movement), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::bounds::{halo_reach, rect, spark, twinkle, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const ORIGIN: [f64; 2] = [64.0, 128.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Warp out",
        desc: "The hero's outline flickers on, they flash white and break into light from the head down, streaming up a beam that lifts off the floor and pinches shut.",
        tags: &["scifi", "teleport", "warp", "beam", "despawn", "leave", "one-shot"],
        canvas: reach!(extent),
        duration: 2.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#0b1030", "#152a63", "#1d4f9e", "#2582d2", "#36b9ee", "#8ae8ff", "#d4fbff", "#ffffff"],
            "gather": 0.7,
            "width": 9,
            "pull": 560,
            "burst": 1,
            "flash_stars": 14,
            "sparks": 22,
            "stars": 16,
            "charge_glow": 1,
            "beam_glow": 1,
            "lift_off_glow": 1,
            "seed": 4
        }"##,
        steps: &[("gather", Step::Num(0.05)), ("pull", Step::Num(20.0)), ("burst", Step::Num(0.05))],
        controls: &[
            Control { key: "gather", label: "Charge motes", group: "Charge", help: "How often motes gather onto the hero while the outline flickers on.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "flash_stars", label: "Flash stars", group: "Charge", help: "Stars thrown off by the white flash.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("charge_glow", "Charge"),
            Control { key: "burst", label: "Break-up burst", group: "Beam", help: "How hard the body's bits burst outward before the beam takes them.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.05 } },
            Control { key: "pull", label: "Beam pull", group: "Beam", help: "How fast the beam hauls the bits upward.", kind: ControlKind::Num { min: 200.0, max: 1200.0, step: 20.0 } },
            Control { key: "width", label: "Beam width", group: "Beam", help: "Half width of the beam at its widest.", kind: ControlKind::Num { min: 4.0, max: 16.0, step: 1.0 } },
            Control::glow("beam_glow", "Beam"),
            Control { key: "sparks", label: "Lift-off sparks", group: "Lift-off", help: "Sparks thrown off the floor as the beam lifts away.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "stars", label: "Lift-off stars", group: "Lift-off", help: "Stars drifting up the beam as it lifts away.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("lift_off_glow", "Lift-off"),
            Control { key: "palette", label: "Beam colours", group: "Colour", help: "Ramp of the beam's light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

// what is spawned: ranges of start x and y (up), vx, vy (up), life and size
struct Burst {
    x: [f64; 2],
    y: [f64; 2],
    vx: [f64; 2],
    vy: [f64; 2],
    life: [f64; 2],
    size: [f64; 2],
}
// charging streaks (distance, life, where they aim, flattening), the flash's stars, the body's break-up (x speed per
// px from the middle, y speed per px from the waist, jitter, lift, where the waist is), its spring to the middle
// (pull, drag), where it is let go at the sky, the lift-off's sparks (angle either side of straight up, speed, x, life)
// and stars
const CHARGE: ([f64; 2], [f64; 2], f64, f64) = ([26.0, 48.0], [0.16, 0.26], -19.0, 0.8);
const FLASH_STARS: Burst = Burst { x: [-14.0, 14.0], y: [2.0, 40.0], vx: [-20.0, 20.0], vy: [10.0, 40.0], life: [0.3, 0.6], size: [0.8, 1.8] };
const BREAK: ([f64; 2], [f64; 2], f64, [f64; 2], f64) = ([1.5, 4.0], [0.5, 1.5], 10.0, [10.0, 40.0], 19.0);
const SPRING: [f64; 2] = [14.0, 3.0];
const END: f64 = 2.0;
const LIFT_SPARK: (f64, [f64; 2], f64, [f64; 2]) = (1.4, [80.0, 220.0], 3.0, [0.2, 0.55]);
const LIFT_STARS: Burst = Burst { x: [-10.0, 10.0], y: [4.0, 70.0], vx: [-6.0, 6.0], vy: [10.0, 30.0], life: [0.5, 0.95], size: [0.6, 1.6] };
// the foot ring (from, to, how flat), the flash's glint, the longest a bit's streak gets, a streak's trail
const FOOT_RING: [f64; 2] = [30.0, 14.0];
const FLAT: f64 = 0.16;
// the pixels that can sit within one block of the halo's cells: the beam's walls, the body held and flashing, the
// outline and the flash's glint, the bits climbing the beam, a streak, a spark, a star
const BEAM_PX: f64 = 150.0;
const BODY_PX: f64 = 120.0;
const FLASH_PX: f64 = 40.0;
const BITS_PX: f64 = 100.0;
const BIT_PX: f64 = 6.0;
const FLASH_ARM: f64 = 10.0;
const STREAK_MAX: f64 = 8.0;
const STREAK_REACH: f64 = 8.0;

// the beam and the light along it, the foot ring, the body and its outline, the charge, the bits of the body (they let
// go to a burst, which a spring draws back to the middle while the beam hauls them up, and are gone at the sky),
// and what the flash and the lift-off throw
fn extent(o: &Opts) -> Extent {
    let a = o.actor().expect("warp-out needs an actor");
    let (wmax, pull, burst) = (o.num("width"), o.num("pull"), o.num("burst"));
    let (cg, bg, lg) = (o.num("charge_glow"), o.num("beam_glow"), o.num("lift_off_glow"));
    let lit = |src: Extent, px: f64, k: f64| src.union(halo_reach(src, px, k));
    let mut e = lit(rect([-wmax - 2.0, wmax + 2.0], [TOP - 1.0, 0.0]).grow(1.0), BEAM_PX, bg);
    e = e.union(rect([-FOOT_RING[0], FOOT_RING[0]], [-FLAT * FOOT_RING[0], FLAT * FOOT_RING[0]]).grow(1.0));
    e = e.union(lit(rect([0.0, 0.0], [-20.0, -20.0]).grow(FLASH_ARM + 1.0), FLASH_PX, cg));
    // the outline and the held body, white in the flash
    let body = rect([a.x - 1.0, a.x + a.w + 1.0], [a.y - 1.0, a.y + a.h + 1.0]).grow(1.0);
    e = e.union(lit(body, BODY_PX, cg));
    let mut ex = Extent::ZERO;
    if o.num("gather") > 0.0 {
        let (rx, ry) = (CHARGE.0[1], CHARGE.0[1] * CHARGE.3);
        ex = ex.union(lit(rect([-rx, rx], [CHARGE.2 - ry, CHARGE.2 + ry]).grow(STREAK_REACH), BIT_PX, cg));
    }
    if o.num("flash_stars") > 0.0 {
        let f = Fly::over(FLASH_STARS.x, [-FLASH_STARS.y[1], -FLASH_STARS.y[0]], FLASH_STARS.vx, [-FLASH_STARS.vy[1], -FLASH_STARS.vy[0]], FLASH_STARS.life[1]);
        ex = ex.union(lit(twinkle(&f, FLASH_STARS.size[1]), BIT_PX, cg));
    }
    if o.num("sparks") > 0.0 {
        let f = Fly::over([-LIFT_SPARK.2, LIFT_SPARK.2], [-1.0, -1.0], [0.0; 2], [0.0; 2], LIFT_SPARK.3[1]).polar([-PI / 2.0 - LIFT_SPARK.0, -PI / 2.0 + LIFT_SPARK.0], LIFT_SPARK.1);
        ex = ex.union(lit(spark(&f, 0.0), BIT_PX, lg));
    }
    if o.num("stars") > 0.0 {
        let f = Fly::over(LIFT_STARS.x, [-LIFT_STARS.y[1], -LIFT_STARS.y[0]], LIFT_STARS.vx, [-LIFT_STARS.vy[1], -LIFT_STARS.vy[0]], LIFT_STARS.life[1]);
        ex = ex.union(lit(twinkle(&f, LIFT_STARS.size[1]), BIT_PX, lg));
    }
    // a bit starts in the body, flies off at most `v0` out and `vy0` down; the spring's energy (14 x² + vx²) only falls
    // (10% for the sim's steps), the beam's pull stops a fall, and a bit that reaches the sky is gone
    let (xo, yo) = ((a.x.abs()).max((a.x + a.w).abs()) + 0.5, a.y + a.h);
    let vx0 = xo * BREAK.0[1] * burst + BREAK.2;
    let reach = (xo * xo + vx0 * vx0 / SPRING[0]).sqrt() * 1.1;
    let vy0 = ((yo + BREAK.4) * BREAK.1[1] * burst - BREAK.3[0]).max(0.0);
    let fall = yo + vy0 * vy0 / (2.0 * pull) + 1.0;
    ex = ex.union(lit(rect([-reach - 1.0, reach + 1.0], [TOP + END, fall + STREAK_MAX]).grow(1.0), BITS_PX, bg));
    e.union(ex)
}

pub fn act() -> Act {
    let set = pose! { turn: 1, crouch: 3, fx: -9, fy: -15, bx: 10, by: -15, ffx: -3, fbx: 4 };
    let raised = pose! { ..set.clone(), crouch: 0, fx: -11, fy: -29, bx: 12, by: -29 };
    Act {
        on_body: true,
        follow: Some(0.0),
        poses: Some(vec![key(-0.3, READY.clone()), key(0.1, set), key_how(0.42, raised.clone(), "snap"), key(2.6, raised)]),
        ..Act::DEFAULT
    }
}

// the beats: it charges, flashes white, breaks up into the beam, the beam lifts away
const FLASH: f64 = 0.42;
const BREAK0: f64 = 0.5;
const BREAK1: f64 = 1.1;
const LIFT: f64 = 1.3;
const GONE: f64 = 1.62;
const TOP: f64 = -ORIGIN[1];

pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if t < FLASH { 1.0 } else { 0.0 }
}

struct BitPx {
    x: f64,
    y: f64,
    y0: f64,
    vx: f64,
    vy: f64,
    tr: f64,
    c: u32,
    free: bool,
    j: f64,
    rim: bool,
}

struct WarpOut {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    pl: Particles,
    bits: Vec<BitPx>,
    edge: Vec<[f64; 2]>,
    t: f64,
    flashed: bool,
    lifted: bool,
    gather: f64,
    wmax: f64,
    pull: f64,
    burst: f64,
    n_flash: usize,
    n_spark: usize,
    n_star: usize,
    cg: f64,
    bg: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let a = o.actor().expect("warp-out needs an actor");
    let mk = |g: &[u8], v: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), ..Default::default() });
        for &k in g {
            ps.glow[k as usize] = v;
        }
        ps
    };
    // the charge's and the flash's, and the lift-off's, each lit by its own glow
    let ps = mk(&[P::STREAK, P::STAR], o.num("charge_glow"));
    let pl = mk(&[P::SPARK, P::STAR], o.num("lift_off_glow"));
    // the body: every pixel, its own color, whether it's on the edge, when it lets go (head first)
    let m = &*a.mask;
    let pixels = a.pixels.as_deref().expect("warp-out needs actor pixels");
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && x < m.w as i64 && y < m.h as i64 && m.data[y as usize * m.w + x as usize] != 0;
    let mut bits = Vec::new();
    let mut edge = Vec::new();
    for my in -1..=m.h as i64 {
        for mx in -1..=m.w as i64 {
            if on(mx, my) {
                let x = a.x + mx as f64;
                let y = a.y + my as f64;
                let tr = BREAK0 + (my as f64 / a.h) * (BREAK1 - BREAK0 - 0.12) + r.range(0.0, 0.12);
                let rim = !on(mx - 1, my) || !on(mx + 1, my) || !on(mx, my - 1) || !on(mx, my + 1);
                let px = pixels[my as usize * m.w + mx as usize];
                let col = if px != 0 { px } else { c[3] };
                let j = r.next();
                bits.push(BitPx { x, y, y0: y, vx: 0.0, vy: 0.0, tr, c: col, free: false, j, rim });
            } else if on(mx - 1, my) || on(mx + 1, my) || on(mx, my - 1) || on(mx, my + 1) {
                edge.push([a.x + mx as f64, a.y + my as f64]);
            }
        }
    }
    Box::new(WarpOut {
        c,
        r,
        ps,
        pl,
        bits,
        edge,
        t: 0.0,
        flashed: false,
        lifted: false,
        gather: o.num("gather"),
        wmax: o.num("width"),
        pull: o.num("pull"),
        burst: o.num("burst"),
        n_flash: o.num("flash_stars") as usize,
        n_spark: o.num("sparks") as usize,
        n_star: o.num("stars") as usize,
        cg: o.num("charge_glow"),
        bg: o.num("beam_glow"),
    })
}

impl WarpOut {
    // the beam's half width and how far its foot has lifted off the floor
    fn width(&self) -> f64 {
        let t = self.t;
        if t < BREAK0 {
            0.0
        } else if t < LIFT {
            2.0 + (self.wmax - 2.0) * ease::out_cubic(clamp01((t - BREAK0) / 0.35))
        } else {
            lerp(self.wmax, 0.6, ease::in_cubic(clamp01((t - LIFT) / (GONE - LIFT))))
        }
    }
    fn foot(&self) -> f64 {
        let t = self.t;
        if t < LIFT {
            0.0
        } else {
            lerp(0.0, TOP, ease::in_quad(clamp01((t - LIFT) / (GONE - LIFT))))
        }
    }
}

impl Sim for WarpOut {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (r, c) = (&self.r, &self.c);
        // charging: motes gather to the body, the floor target closes in
        if t < FLASH - 0.05 && r.chance(self.gather) {
            let a = r.range(0.0, TAU);
            let d = r.range(CHARGE.0[0], CHARGE.0[1]);
            let tt = r.range(CHARGE.1[0], CHARGE.1[1]);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let cy = CHARGE.2;
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, js::cos(a) * d, cy + js::sin(a) * d * CHARGE.3, -js::cos(a) * v, -js::sin(a) * v * CHARGE.3, tt, col, 1.0, 0.0, 0);
        }
        if t >= FLASH && !self.flashed {
            self.flashed = true;
            for _ in 0..self.n_flash {
                let x = r.range(FLASH_STARS.x[0], FLASH_STARS.x[1]);
                let y = -r.range(FLASH_STARS.y[0], FLASH_STARS.y[1]);
                let vx = r.range(FLASH_STARS.vx[0], FLASH_STARS.vx[1]);
                let vy = -r.range(FLASH_STARS.vy[0], FLASH_STARS.vy[1]);
                let life = r.range(FLASH_STARS.life[0], FLASH_STARS.life[1]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let sz = r.range(FLASH_STARS.size[0], FLASH_STARS.size[1]);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, col, sz, 0.0, 0);
            }
        }
        // the body lets go bit by bit: a little burst outward, then hauled up the beam, drawn in to its middle
        let mut i = self.bits.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.bits[i];
            if t < b.tr {
                continue;
            }
            if !b.free {
                b.free = true;
                let ox = b.x + 0.5;
                let oy = b.y + BREAK.4;
                b.vx = ox * r.range(BREAK.0[0], BREAK.0[1]) * self.burst + r.range(-BREAK.2, BREAK.2);
                b.vy = oy * r.range(BREAK.1[0], BREAK.1[1]) * self.burst - r.range(BREAK.3[0], BREAK.3[1]);
            }
            b.vy -= self.pull * dt;
            b.vx += (-(b.x + 0.5) * SPRING[0] - b.vx * SPRING[1]) * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            if b.y < TOP + END {
                self.bits.remove(i);
            }
        }
        if t >= LIFT && !self.lifted {
            self.lifted = true;
            for _ in 0..self.n_spark {
                let a = -PI / 2.0 + r.range(-LIFT_SPARK.0, LIFT_SPARK.0);
                let sp = r.range(LIFT_SPARK.1[0], LIFT_SPARK.1[1]);
                let x = r.range(-LIFT_SPARK.2, LIFT_SPARK.2);
                let life = r.range(LIFT_SPARK.3[0], LIFT_SPARK.3[1]);
                self.pl.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.n_star {
                let x = r.range(LIFT_STARS.x[0], LIFT_STARS.x[1]);
                let y = -r.range(LIFT_STARS.y[0], LIFT_STARS.y[1]);
                let vx = r.range(LIFT_STARS.vx[0], LIFT_STARS.vx[1]);
                let vy = -r.range(LIFT_STARS.vy[0], LIFT_STARS.vy[1]);
                let life = r.range(LIFT_STARS.life[0], LIFT_STARS.life[1]);
                let col = if r.chance(0.4) { WHITE } else { c[6] };
                let sz = r.range(LIFT_STARS.size[0], LIFT_STARS.size[1]);
                let dl = r.range(0.0, 0.3);
                self.pl.spawn(P::STAR, x, y, vx, vy, life, col, sz, dl, 0);
            }
        }
        self.ps.update(dt);
        self.pl.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        // the floor target: a ring closing in on the feet, then the beam's foot glowing
        let k = clamp01(t / FLASH);
        let fade = 1.0 - smooth(LIFT, LIFT + 0.6, t);
        if fade > 0.0 {
            band(p, 0.0, 0.0, lerp(FOOT_RING[0], FOOT_RING[1], ease::out_cubic(k)), FLAT, 1.5, (0.4 + 0.6 * k) * fade, &[c[3], c[4], c[5], c[6]], |g| js::sin(g) < 0.0, false);
        }
        p.on(Layer::Base);
        // the beam: thin bright walls, a glassy inside, from its foot to the sky
        let w = self.width();
        let f = self.foot();
        if w > 0.3 && t < GONE {
            // the walls throw light; the glassy inside does not
            p.glowing(self.bg, |p| {
            let mut y = TOP.floor();
            while y < f {
                if y >= f && t >= LIFT {
                    break;
                }
                let mut x = (-w).floor() - 1.0;
                while x <= w.ceil() {
                    let q = (x + 0.5).abs() / w;
                    if q <= 1.0 + 1.0 / w {
                        if w < 2.2 {
                            p.px(x, y, if q < 0.7 { WHITE } else { c[6] });
                        } else if q > 1.0 {
                            p.dot(x, y, c[4], 0.5);
                        } else if q > 1.0 - 1.2 / w {
                            p.px(x, y, c[6]);
                        } else {
                            p.glowing(0.0, |p| p.blend(x + 0.5, y + 0.5, c[5], 0.12 + 0.25 * q * q));
                        }
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
            });
        }
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Back));
            self.pl.draw(p, Some(Pass::Back));
        });
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let k = clamp01(t / FLASH);
        let fade = 1.0 - smooth(LIFT, LIFT + 0.6, t);
        p.glowing(1.0, |p| {
        if fade > 0.0 {
            p.glowing(0.0, |p| band(p, 0.0, 0.0, lerp(FOOT_RING[0], FOOT_RING[1], ease::out_cubic(k)), FLAT, 1.5, (0.4 + 0.6 * k) * fade, &[c[3], c[5], c[6], WHITE], |g| js::sin(g) >= 0.0, false));
        }
        // charging: the outline flickers on round the hero, denser as it builds
        if t < FLASH {
            let fr = (t * 24.0).floor();
            p.glowing(self.cg, |p| {
                for &[x, y] in &self.edge {
                    if rand!(x, y, fr) < 0.25 + 0.7 * k {
                        p.px(x, y, if k > 0.7 && rand!(x, y, fr, 1) < 0.5 { WHITE } else { c[5] });
                    }
                }
            });
        }
        // the body, still held together: white in the flash, then cooling to the beam's color as it waits its turn
        for b in &self.bits {
            if b.free || t < FLASH {
                continue;
            }
            // white in the flash, then light with the body's own shading under it, a bright rim, a rolling scanline
            let a = t - FLASH;
            let scan = ((b.y + (t * 40.0).floor()) % 4.0 + 4.0) % 4.0 == 0.0;
            let col = if a < 0.07 {
                WHITE
            } else if a < 0.16 || b.rim {
                c[6]
            } else {
                mix(b.c, if scan { c[6] } else { c[5] }, if scan { 0.6 } else { 0.45 })
            };
            p.glowing(self.cg, |p| p.px(b.x, b.y, if b.tr - t < 0.06 { WHITE } else { col }));
        }
        // the bits on their way up: streaks, longer the faster they go, cooling as they climb
        for b in &self.bits {
            if !b.free {
                continue;
            }
            let sp = b.vy.abs();
            let l = js::min(STREAK_MAX, sp * 0.02);
            let u = clamp01((b.y - TOP) / (b.y0 - TOP));
            let head = if u > 0.75 {
                WHITE
            } else if u > 0.4 {
                c[6]
            } else {
                c[5]
            };
            // one in three draws a streak, the rest a single spark, so the stream reads as light, not static
            p.glowing(self.bg, |p| {
                if l >= 1.0 && b.j < 0.33 {
                    p.line(b.x, b.y, b.x - b.vx * 0.01, b.y + l, |s: f64| if s < 0.25 { head } else if s < 0.6 { c[5] } else { c[3] }, 1.0);
                } else if b.j < 0.75 || u > 0.6 {
                    p.px(b.x, b.y, if b.j > 0.9 { WHITE } else { head });
                }
            });
        }
        if (FLASH..FLASH + 0.12).contains(&t) {
            p.glowing(self.cg, |p| sparkle(p, 0.0, -20.0, FLASH_ARM * (1.0 - (t - FLASH) / 0.12), c[6], c[5], 0.0));
        }
        });
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Front));
            self.pl.draw(p, Some(Pass::Front));
        });
    }
}

