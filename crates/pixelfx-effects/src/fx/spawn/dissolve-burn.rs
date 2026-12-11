// The flames that cool into smoke, the embers and the smouldering glow are adapted from Sprite Fusion's
// open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{body_of, flames, Body};
use pixelfx::core::bounds::{cell_box, ember, flake, glow_radius, glow_reach, grit, reach, smoke, spark, sweep, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.6;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Dissolve burn",
        desc: "An ember seam lights at the feet and climbs the body: above it the body scorches and smoulders, at it flames lick up, below it there's only falling ash, embers and smoke.",
        tags: &["spawn", "death", "burn", "fire", "ash", "dissolve", "embers", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a0e08", "#5a1a0c", "#a8320f", "#e8601a", "#ff9a2e", "#ffd25a", "#fff3c0", "#ffffff"],
            "ash": ["#2a2428", "#4a4248", "#6e6670"],
            "burn": 1.9,
            "ashfall": 0.2,
            "embers": 0.12,
            "flames": 0.14,
            "smoke": 0.04,
            "seam_flames": 0.5,
            "seam_smoke": 0.34,
            "seam_embers": 0.15,
            "tongues": 6,
            "ignite_sparks": 10,
            "seed": 16
        }"##,
        controls: &[
            Control { key: "burn", label: "Burn time", group: "Timing", help: "Seconds the seam takes to climb the body.", kind: ControlKind::Num { min: 0.8, max: 1.9, step: 0.05 } },
            Control { key: "tongues", label: "Flame tongues", group: "Seam", help: "Tall flames licking up from the seam.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "seam_flames", label: "Seam fire", group: "Seam", help: "Chance per frame of a fire puff at the seam.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "seam_smoke", label: "Seam smoke", group: "Seam", help: "Chance per frame of a smoke puff at the seam.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.01 } },
            Control { key: "seam_embers", label: "Seam embers", group: "Seam", help: "Chance per frame of an ember thrown from the seam.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.05 } },
            Control { key: "ignite_sparks", label: "Ignition sparks", group: "Seam", help: "Sparks thrown out when the feet catch.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "ashfall", label: "Ash", group: "Burnt pixels", help: "Share of burnt pixels that fall as ash and flakes.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "embers", label: "Embers", group: "Burnt pixels", help: "Share of burnt pixels that fly off as embers.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.02 } },
            Control { key: "flames", label: "Flame puffs", group: "Burnt pixels", help: "Share of burnt pixels that flare into flames.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.02 } },
            Control { key: "smoke", label: "Smoke", group: "Burnt pixels", help: "Share of burnt pixels that rise as smoke.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.02 } },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Flame and ember ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "ash", label: "Ash colours", group: "Colour", help: "Colours of ash and smoke.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let writhe = pose! { turn: 1, crouch: 2, fx: -13, fy: -35, bx: 13, by: -26, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.16, READY.clone()),
            key(0.4, pose! { turn: 1, crouch: 2, fx: -9, fy: -22, bx: 10, by: -22, ffx: -3, fbx: 4 }),
            key(0.8, writhe.clone()),
            key(1.2, pose! { ..writhe, lean: 2, fy: -26, by: -36 }),
            key(1.6, pose! { ..writhe, lean: -2, fy: -36, by: -26 }),
            key(2.1, pose! { ..writhe, crouch: 5, lean: 2, fx: -8, fy: -38, bx: 9, by: -38 }),
            key(3.6, pose! { ..writhe, crouch: 6, lean: 2, fx: -8, fy: -36, bx: 9, by: -36 }),
        ]),
        ..Act::DEFAULT
    }
}

const IGNITE: f64 = 0.15;

pub fn actor_alpha(_t: f64, _o: &Opts) -> f64 {
    0.0
}

struct Tongue {
    x: f64,
    h: f64,
    s: f64,
}

// what reaches: the back glow, the tongues (spread along the seam, each as tall as grown), the seam's line and
// glows, the light at the ignition and its sparks, and what the burnt body sheds: grit and flakes, embers, flames
// (that may cool into smoke) and smoke, and the same from the seam
const BACK_GLOW: (f64, f64) = (30.0, 0.3);
const TONGUE_X0: f64 = -9.0;
const TONGUE_DX: f64 = 3.6;
const TONGUE_JIT: f64 = 1.5;
const TONGUE_H0: f64 = 6.0;
const TONGUE_HV: f64 = 6.0;
const TONGUE_HALF: f64 = 1.8;
const TONGUE_WOBBLE: f64 = 0.4;
const TONGUE_SWAY: f64 = 1.6;
const TONGUE_GROW: [f64; 2] = [0.6, 0.6];
const SEAM_LINE: (f64, f64, f64) = (11.0, 9.0, 0.45);
const SEAM_GLOW: (f64, f64, f64) = (6.0, 56.0, 0.38);
const SEAM_CORE: (f64, f64, f64) = (2.0, 18.0, 0.28);
const LIGHT: (f64, f64, f64) = (-4.0, 34.0, 0.8);
const IGNITE_X: f64 = 8.0;
const IGNITE_VX: f64 = 80.0;
const IGNITE_UP: [f64; 2] = [40.0, 150.0];
const IGNITE_LIFE: f64 = 0.5;
const GRIT_VX: f64 = 12.0;
const GRIT_VY: [f64; 2] = [-20.0, 0.0];
const GRIT_LIFE: [f64; 2] = [0.6, 1.2];
const FLAKE_VX: f64 = 10.0;
const FLAKE_VY: [f64; 2] = [-8.0, 4.0];
const FLAKE_LIFE: f64 = 1.5;
const EMBER_VX: f64 = 12.0;
const EMBER_UP: [f64; 2] = [15.0, 45.0];
const EMBER_LIFE: f64 = 1.4;
const EMBER_SIZE: [f64; 2] = [1.0, 1.6];
const FIRE_VX: f64 = 6.0;
const FIRE_UP: [f64; 2] = [14.0, 30.0];
const FIRE_LIFE: f64 = 0.42;
const FIRE_SIZE: f64 = 2.2;
const SMOKE_VX: f64 = 5.0;
const SMOKE_UP: [f64; 2] = [14.0, 26.0];
const SMOKE_LIFE: f64 = 2.0;
const SMOKE_SIZE: f64 = 3.4;
const SEAM_SMOKE_X: f64 = 7.0;
const SEAM_SMOKE_VX: f64 = 6.0;
const SEAM_SMOKE_UP: [f64; 2] = [16.0, 30.0];
const SEAM_SMOKE_LIFE: f64 = 2.4;
const SEAM_SMOKE_SIZE: f64 = 4.2;
const SEAM_FIRE_X: f64 = 9.0;
const SEAM_FIRE_VX: f64 = 6.0;
const SEAM_FIRE_UP: [f64; 2] = [18.0, 34.0];
const SEAM_FIRE_LIFE: f64 = 0.36;
const SEAM_FIRE_SIZE: f64 = 2.4;
const SEAM_EMBER_X: f64 = 9.0;
const SEAM_EMBER_VX: f64 = 15.0;
const SEAM_EMBER_UP: [f64; 2] = [30.0, 70.0];
const SEAM_EMBER_LIFE: f64 = 1.6;

fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (x, y, low) = ([a.x, a.x + a.w], [a.y, a.y + a.h], a.y + a.h);
    let mut e = cell_box(a.x, a.y, a.x + a.w, low).union(glow_reach(0.0, -1.0, BACK_GLOW.0, BACK_GLOW.1)).union(glow_reach(0.0, LIGHT.0, LIGHT.1, LIGHT.2));
    // the seam stays on the body's height
    e = e.union(sweep(reach(0.0, 0.0, glow_radius(SEAM_LINE.1, SEAM_LINE.2)), [-SEAM_LINE.0, SEAM_LINE.0], y));
    e = e.union(sweep(glow_reach(0.0, 0.0, SEAM_GLOW.1, SEAM_GLOW.2), [0.0; 2], [a.y - SEAM_GLOW.0, low - SEAM_GLOW.0]));
    e = e.union(sweep(glow_reach(0.0, 0.0, SEAM_CORE.1, SEAM_CORE.2), [0.0; 2], [a.y - SEAM_CORE.0, low - SEAM_CORE.0]));
    // tongues stand in the body, as tall as the tallest grown
    let n = o.num("tongues");
    let (lo, hi) = (js::max(TONGUE_X0, a.x), js::min(TONGUE_X0 + (n - 1.0) * TONGUE_DX + TONGUE_JIT, a.x + a.w));
    if n > 0.0 && lo <= hi {
        let tall = (TONGUE_H0 + TONGUE_HV) * (TONGUE_GROW[0] + TONGUE_GROW[1]);
        e = e.union(sweep(Extent::ZERO.grow(TONGUE_HALF + TONGUE_WOBBLE + TONGUE_SWAY + 1.0), [lo, hi], [a.y + 1.0 - tall, low + 1.0]));
    }
    if o.num("ignite_sparks") > 0.0 {
        e = e.union(spark(&Fly::over([-IGNITE_X, IGNITE_X], [-1.0; 2], [-IGNITE_VX, IGNITE_VX], [-IGNITE_UP[1], -IGNITE_UP[0]], IGNITE_LIFE), 0.0));
    }
    // what the burnt body sheds, from any of its cells
    let up = |u: [f64; 2]| [-u[1], -u[0]];
    if o.num("ashfall") > 0.0 {
        if low > -7.0 {
            e = e.union(grit(&Fly::over(x, [js::max(a.y, -7.0), low], [-GRIT_VX, GRIT_VX], GRIT_VY, GRIT_LIFE[1]), 0.0, 1.0));
        }
        if a.y <= -7.0 {
            e = e.union(flake(&Fly::over(x, [a.y, js::min(low, -7.0)], [-FLAKE_VX, FLAKE_VX], FLAKE_VY, FLAKE_LIFE)));
        }
    }
    if o.num("embers") > 0.0 {
        e = e.union(ember(&Fly::over(x, y, [-EMBER_VX, EMBER_VX], up(EMBER_UP), EMBER_LIFE), EMBER_SIZE[1]));
    }
    if o.num("flames") > 0.0 {
        e = e.union(flames(Fly::over(x, y, [-FIRE_VX, FIRE_VX], up(FIRE_UP), FIRE_LIFE), FIRE_SIZE));
    }
    if o.num("smoke") > 0.0 {
        e = e.union(smoke(&Fly::over(x, [a.y - 2.0, low - 2.0], [-SMOKE_VX, SMOKE_VX], up(SMOKE_UP), SMOKE_LIFE), SMOKE_SIZE, false));
    }
    // and the seam, which climbs the body
    let seam = [a.y, low];
    if o.num("seam_smoke") > 0.0 {
        e = e.union(smoke(&Fly::over([-SEAM_SMOKE_X, SEAM_SMOKE_X], [a.y - 5.0, low - 5.0], [-SEAM_SMOKE_VX, SEAM_SMOKE_VX], up(SEAM_SMOKE_UP), SEAM_SMOKE_LIFE), SEAM_SMOKE_SIZE, false));
    }
    if o.num("seam_flames") > 0.0 {
        e = e.union(flames(Fly::over([-SEAM_FIRE_X, SEAM_FIRE_X], seam, [-SEAM_FIRE_VX, SEAM_FIRE_VX], up(SEAM_FIRE_UP), SEAM_FIRE_LIFE), SEAM_FIRE_SIZE));
    }
    if o.num("seam_embers") > 0.0 {
        e = e.union(ember(&Fly::over([-SEAM_EMBER_X, SEAM_EMBER_X], seam, [-SEAM_EMBER_VX, SEAM_EMBER_VX], up(SEAM_EMBER_UP), SEAM_EMBER_LIFE), 1.4));
    }
    e
}

struct Burn {
    c: Vec<u32>,
    a: Vec<u32>,
    chr: [u32; 3],
    r: Rng,
    body: Body,
    ps: Particles,
    lights: Lights,
    tongues: Vec<Tongue>,
    burn: f64,
    share: [f64; 4],
    seam: [f64; 3],
    sparks: usize,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let a = fit(&o.ramp("ash"), 3);
    let r = Rng::new(o.num("seed"));
    let mut body = body_of(o.actor().unwrap(), &c);
    let h = body.h;
    for b in &mut body.list {
        b.key = (h - 1.0 - b.my) / h + 0.08 * (rand!(b.mx, b.my, 3) - 0.5) + 0.06 * noise(b.mx * 0.35, 4.0) - (if b.edge { 0.02 } else { 0.0 });
        b.gone = false;
    }
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    let tongues = (0..o.num("tongues") as usize)
        .map(|i| {
            let i = i as f64;
            Tongue { x: TONGUE_X0 + i * TONGUE_DX + rand!(i, 1) * TONGUE_JIT, h: TONGUE_H0 + rand!(i, 2) * TONGUE_HV, s: i * 13.0 }
        })
        .collect();
    let share = [o.num("ashfall"), o.num("embers"), o.num("flames"), o.num("smoke")];
    let share = [share[0], share[0] + share[1], share[0] + share[1] + share[2], share[0] + share[1] + share[2] + share[3]];
    let seam = [o.num("seam_flames"), o.num("seam_smoke"), o.num("seam_embers")];
    Box::new(Burn { c, a, chr: [hex("#100908"), hex("#22130e"), hex("#3a2016")], r, body, ps, lights: Lights::new(), tongues, burn: o.num("burn"), share, seam, sparks: o.num("ignite_sparks") as usize, t: 0.0 })
}

fn front(t: f64, burn: f64) -> f64 {
    -0.04 + 1.1 * ease::in_out_sine(clamp01((t - IGNITE) / burn))
}

fn tongue(p: &mut Painter, c: &[u32], t: f64, x: f64, y: f64, h: f64, n: f64) {
    for (lw, lh, col) in [(1.0, 1.0, c[3]), (0.7, 0.8, c[4]), (0.45, 0.6, c[5]), (0.25, 0.35, c[6])] {
        let hh = h * lh;
        let mut r = 0.0;
        while r <= hh {
            let u = r / js::max(1.0, hh);
            let half = TONGUE_HALF * lw * js::pow(1.0 - u, 0.9) + noise(t * 9.0 + r * 0.5, n) * TONGUE_WOBBLE;
            let cxr = x + noise(t * 4.0 + r * 0.25, n + 7.0) * u * TONGUE_SWAY;
            if half < 0.3 {
                r += 1.0;
                continue;
            }
            let mut px = js::round(cxr - half);
            while px <= js::round(cxr + half) {
                p.px(px, js::round(y - r), col);
                px += 1.0;
            }
            r += 1.0;
        }
    }
}

impl Sim for Burn {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, a, r) = (&self.c, &self.a, &self.r);
        let left = |lo: f64, hi: f64| js::max(0.05, js::min(r.range(lo, hi), DUR - 0.1 - t));
        let f = front(t, self.burn);
        let (share, seam) = (self.share, self.seam);
        let ps = &mut self.ps;
        for b in &mut self.body.list {
            if b.gone || b.key >= f {
                continue;
            }
            b.gone = true;
            let rv = r.next();
            if rv < share[0] {
                if b.y > -7.0 {
                    ps.spawn(P::GRIT, b.x, b.y, r.range(-GRIT_VX, GRIT_VX), r.range(GRIT_VY[0], GRIT_VY[1]), left(GRIT_LIFE[0], GRIT_LIFE[1]), r.pick(a), 1.0, 0.0, 0);
                } else {
                    ps.spawn(P::FLAKE, b.x, b.y, r.range(-FLAKE_VX, FLAKE_VX), r.range(FLAKE_VY[0], FLAKE_VY[1]), left(0.5, js::min(FLAKE_LIFE, -b.y / 18.0)), r.pick(a), if r.chance(0.2) { 1.4 } else { 1.0 }, 0.0, 0);
                }
            } else if rv < share[1] {
                ps.spawn(P::EMBER, b.x, b.y, r.range(-EMBER_VX, EMBER_VX), -r.range(EMBER_UP[0], EMBER_UP[1]), left(0.6, EMBER_LIFE), c[5], r.range(EMBER_SIZE[0], EMBER_SIZE[1]), 0.0, 0);
            } else if rv < share[2] {
                ps.spawn(P::FIRE, b.x, b.y, r.range(-FIRE_VX, FIRE_VX), -r.range(FIRE_UP[0], FIRE_UP[1]), r.range(0.2, FIRE_LIFE), 0, r.range(1.2, FIRE_SIZE), 0.0, if r.chance(0.5) { PF::SMOKES } else { 0 });
            } else if rv < share[3] {
                ps.spawn(P::SMOKE, b.x, b.y - 2.0, r.range(-SMOKE_VX, SMOKE_VX), -r.range(SMOKE_UP[0], SMOKE_UP[1]), left(1.2, SMOKE_LIFE), mix(a[1], c[1], 0.3), r.range(2.0, SMOKE_SIZE), 0.0, 0);
            }
        }
        if t >= IGNITE && t - dt < IGNITE {
            self.lights.add(0.0, LIGHT.0, LIGHT.1, c[4], LIGHT.2, 0.4);
            for _ in 0..self.sparks {
                ps.spawn(P::SPARK, r.range(-IGNITE_X, IGNITE_X), -1.0, r.range(-IGNITE_VX, IGNITE_VX), -r.range(IGNITE_UP[0], IGNITE_UP[1]), r.range(0.2, IGNITE_LIFE), WHITE, 1.0, 0.0, 0);
            }
        }
        if f > 0.0 && f < 1.02 {
            let fy = self.body.y + (1.0 - clamp01(f)) * self.body.h;
            if r.chance(seam[1]) {
                ps.spawn(P::SMOKE, r.range(-SEAM_SMOKE_X, SEAM_SMOKE_X), fy - 5.0, r.range(-SEAM_SMOKE_VX, SEAM_SMOKE_VX), -r.range(SEAM_SMOKE_UP[0], SEAM_SMOKE_UP[1]), left(1.4, SEAM_SMOKE_LIFE), mix(a[1], c[3], 0.35), r.range(2.6, SEAM_SMOKE_SIZE), 0.0, 0);
            }
            if r.chance(seam[0]) {
                ps.spawn(P::FIRE, r.range(-SEAM_FIRE_X, SEAM_FIRE_X), fy, r.range(-SEAM_FIRE_VX, SEAM_FIRE_VX), -r.range(SEAM_FIRE_UP[0], SEAM_FIRE_UP[1]), r.range(0.18, SEAM_FIRE_LIFE), 0, r.range(1.2, SEAM_FIRE_SIZE), 0.0, if r.chance(0.35) { PF::SMOKES } else { 0 });
            }
            if r.chance(seam[2]) {
                ps.spawn(P::EMBER, r.range(-SEAM_EMBER_X, SEAM_EMBER_X), fy, r.range(-SEAM_EMBER_VX, SEAM_EMBER_VX), -r.range(SEAM_EMBER_UP[0], SEAM_EMBER_UP[1]), left(0.8, SEAM_EMBER_LIFE), c[5], 1.4, 0.0, 0);
            }
        }
        ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let k = smooth(0.0, IGNITE + 0.2, t) * (1.0 - smooth(IGNITE + self.burn * 0.6, IGNITE + self.burn + 0.4, t));
        if k > 0.0 {
            p.glow(0.0, -1.0, BACK_GLOW.0, self.c[4], BACK_GLOW.1 * k);
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c, chr) = (self.t, &self.c, &self.chr);
        let body = &self.body;
        let f = front(t, self.burn);
        let fr = (t * 30.0).floor();
        for b in &body.list {
            if b.gone {
                continue;
            }
            let d = b.key - f;
            let col = if d < 0.025 {
                if rand!(b.mx, b.my, fr) < 0.35 { WHITE } else { c[6] }
            } else if d < 0.05 {
                if rand!(b.mx, b.my, fr + 7.0) < 0.5 { c[5] } else { c[4] }
            } else if d < 0.11 {
                if rand!(b.mx, b.my, 13) < 0.15 && rand!(b.mx, fr, 2) < 0.6 {
                    c[3]
                } else {
                    chr[if d < 0.075 { 0 } else { 1 }]
                }
            } else if d < 0.16 {
                mix(b.c, chr[2], 0.6)
            } else if d < 0.26 {
                mix(b.c, c[2], 0.18)
            } else {
                b.c
            };
            p.px(b.x, b.y, col);
        }
        if f > -0.02 && f < 1.05 {
            let hh = body.h;
            let fy = body.y + (1.0 - clamp01(f)) * hh;
            let k = 1.0 - smooth(0.95, 1.05, f);
            for g in &self.tongues {
                let row = js::round(fy - body.y);
                let mx = js::round(g.x - body.x);
                if !body.on(mx, js::min(hh - 1.0, js::max(0.0, row))) {
                    continue;
                }
                let h = g.h * k * (TONGUE_GROW[0] + TONGUE_GROW[1] * (noise(t * 2.6 + g.s, g.s) * 0.5 + 0.5)) * smooth(-0.02, 0.06, f);
                if h >= 1.0 {
                    tongue(p, c, t, g.x, fy + 1.0, h, g.s);
                }
            }
            let fl = 0.85 + 0.15 * noise(t * 11.0, 9.0);
            p.glow_line(-SEAM_LINE.0, fy, SEAM_LINE.0, fy, SEAM_LINE.1, c[4], SEAM_LINE.2 * k);
            p.glow(0.0, fy - SEAM_GLOW.0, SEAM_GLOW.1, c[4], SEAM_GLOW.2 * k * fl);
            p.glow(0.0, fy - SEAM_CORE.0, SEAM_CORE.1, c[5], SEAM_CORE.2 * k * fl);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
