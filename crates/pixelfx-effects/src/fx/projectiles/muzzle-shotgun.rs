// The flash lobes, spark, smoke and casing recipes are adapted from Sprite Fusion's open-source
// muzzle-flash (https://www.spritefusion.com/pixel-art-vfx/muzzle-flash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{casing, casing_reach, cloud, corners, fan as spray, flash, lobe_reach, puffs_reach, CloudOpts, Lobe, Puffs, Smoke, SmokeAdd};
use pixelfx::core::bounds::{self, glow_reach, halo_reach, rect, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shotgun blast",
        desc: "A shotgun blast from a muzzle `height` px above the floor (the origin): a wide ragged fan of flame, pellet streaks, a heavy rolling smoke cloud, a red shell kicked out on the pump.",
        tags: &["projectile", "muzzle", "gun", "shotgun", "flash", "smoke", "casing", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: DURATION,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "smoke": ["#221e2a", "#36313f", "#4e4858", "#6a6474", "#888192", "#a8a1b1", "#c8c1cf"],
            "shell": ["#4a0f14", "#9a1e22", "#d8423a", "#8c5c1c", "#e9b54a"],
            "height": 26,
            "fan": 1.15,
            "pellets": 10,
            "pellet_spread": 0.13,
            "sparks": 16,
            "embers": 7,
            "smoke_puffs": 26,
            "eject": true,
            "flash_glow": 1,
            "pellets_glow": 1,
            "sparks_glow": 1,
            "shell_glow": 1,
            "seed": 5
        }"##,
        steps: &[("fan", Step::Num(0.05)), ("pellet_spread", Step::Num(0.01))],
        controls: &[
            Control { key: "height", label: "Muzzle height", group: "Gun", help: "How high the muzzle sits above the floor.", kind: ControlKind::Num { min: 10.0, max: 55.0, step: 1.0 } },
            Control { key: "fan", label: "Flame fan spread", group: "Flash", help: "How wide the ragged fan of flame opens.", kind: ControlKind::Num { min: 0.5, max: 1.8, step: 0.05 } },
            Control::glow("flash_glow", "Flash"),
            Control { key: "pellets", label: "Pellets", group: "Pellets", help: "Pellet streaks tearing away.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "pellet_spread", label: "Pellet spread", group: "Pellets", help: "How widely the pellets scatter, in radians.", kind: ControlKind::Num { min: 0.02, max: 0.25, step: 0.01 } },
            Control::glow("pellets_glow", "Pellets"),
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks and burning wad flung wide.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Slow embers drifting off.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "smoke_puffs", label: "Smoke puffs", group: "Smoke", help: "Puffs in the heavy cloud rolling out.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "eject", label: "Eject shell", group: "Shell", help: "Whether the pump kicks out a spent shell.", kind: ControlKind::Flag },
            Control { key: "shell", label: "Shell colours", group: "Shell", help: "Ramp of the hull and brass head.", kind: ControlKind::Palette },
            Control::glow("shell_glow", "Shell"),
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flash and sparks, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SIZE_W: f64 = 160.0;
const ORIGIN_X: f64 = 44.0;
const DURATION: f64 = 3.2;
const F1: f64 = 1.0 / 30.0;

// what reaches: the fan (the fireball, the tongues' offset, jitter, length and width, the side lobes, how much wider
// the cooler frames are), the pellets (speed, where they start, how far, the light on them), the sparks and embers
// (angle, speed, life), the gas (angle, speed, where, size, life, drag, rise; the six wisps' speed, size, life and
// curl), the shell (where it leaves, speed, gravity, floor) and the lights (their pop fades from
// `exp(-POP_AT / POP_TAU)`)
const MAIN: [f64; 3] = [0.5, 11.0, 3.6];
const COOL_WIDE: f64 = 1.25;
const TONGUE: [f64; 3] = [2.0, 0.12, 1.7];
const TONGUE_LEN: [f64; 4] = [17.0, 11.0, 1.4, 7.0];
const SIDE: [f64; 6] = [1.0, 1.6, 0.4, 5.0, 3.0, 1.2];
const PELLET_V: [f64; 2] = [900.0, 1150.0];
const PELLET_D0: [f64; 2] = [0.0, 4.0];
const PELLET_AT: [f64; 3] = [6.0, 4.0, 26.0];
const PELLET_LIFE: f64 = 0.2;
const SHOT_X: f64 = 4.0;
const SPARK_A: [f64; 2] = [-0.55, 0.55];
const SPARK_V: [f64; 2] = [180.0, 460.0];
const SPARK_PUSH: f64 = -20.0;
const SPARK_LIFE: [f64; 2] = [0.08, 0.3];
const EMBER_A: [f64; 2] = [-0.5, 0.3];
const EMBER_V: [f64; 2] = [70.0, 200.0];
const EMBER_LIFE: [f64; 2] = [0.4, 0.9];
const PUFF_A: [f64; 2] = [-0.45, 0.35];
const PUFF_V: [f64; 2] = [60.0, 230.0];
const PUFF_LIT: f64 = 1.15;
const PUFF_DIM: f64 = 0.8;
const PUFF_AT: [f64; 2] = [4.0, 4.0];
const PUFF_ROW: f64 = 1.5;
const PUFF_R1: [f64; 2] = [7.0, 12.5];
const PUFF_LIFE: [f64; 2] = [2.1, 2.9];
const PUFF_DRAG: [f64; 2] = [2.6, 3.6];
const PUFF_RISE: [f64; 2] = [9.0, 15.0];
const WISP_X: f64 = 2.0;
const WISP_VX: [f64; 2] = [15.0, 50.0];
const WISP_VY: [f64; 2] = [10.0, 25.0];
const WISP_R1: [f64; 2] = [4.0, 6.0];
const WISP_LIFE: [f64; 2] = [1.8, 2.4];
const WISP_DRAG: f64 = 2.0;
const WISP_RISE: f64 = 10.0;
const WISP_CURL: [f64; 2] = [1.5, 3.0];
const PUFF_ALPHA: [f64; 2] = [0.55, 0.72];
const PUFF_R0: [f64; 2] = [2.5, 3.5];
const PUFF_GROW: [f64; 2] = [1.8, 2.8];
const WISP_R0: f64 = 1.5;
const WISP_A: f64 = 0.5;
const SHELL_AT: f64 = -9.0;
const SHELL_T0: f64 = 0.42;
const SHELL_VX: [f64; 2] = [30.0, 55.0];
const SHELL_VY: [f64; 2] = [110.0, 150.0];
const SHELL_G: f64 = 850.0;
const SHELL_FLOOR: f64 = -1.0;
const SHELL_BOUNCE: f64 = 0.35;
const POP_AT: f64 = 0.008;
const POP_TAU: f64 = 0.05;
// (x, radius, strength): the floor in front of the muzzle, lit by the flash
const FLOOR_GLOW: [f64; 3] = [10.0, 30.0, 0.28];
// the most pixels that sit within one block of the halo's cells: the flash, the pellets, a spark's line, the shell
const FLASH_PX: f64 = 250.0;
const PELLET_PX: f64 = 60.0;
const SPARK_PX: f64 = 10.0;
const SHELL_PX: f64 = 6.0;

// the fan, the pellets (held to the old canvas's right edge), the sparks and embers, the smoke, the shell and the
// lights (at the pop's strongest)
fn extent(o: &Opts) -> Extent {
    let my = -o.num("height");
    let (spread, fg, pg, sg, hg) = (o.num("fan"), o.num("flash_glow"), o.num("pellets_glow"), o.num("sparks_glow"), o.num("shell_glow"));
    let right = SIZE_W - ORIGIN_X - 2.0;
    let (flat, s) = ([0.0; 2], 0.5 * spread.abs());
    let lobe = |off: f64, a: [f64; 2], len: f64, wid: f64| lobe_reach(0.0, my, flat, off, a, len, wid);
    // the cooler frames are shorter but wider
    let mut e = Extent::point(0.0, my).grow(3.0).union(lobe(MAIN[0], flat, MAIN[1], MAIN[2] * COOL_WIDE));
    e = e.union(lobe(TONGUE[0], [-s, s + TONGUE[1]], TONGUE_LEN[0] + TONGUE_LEN[1] + TONGUE_LEN[3], (TONGUE[2] + 1.0) * COOL_WIDE));
    let side = SIDE[1] + SIDE[2];
    for a in [[SIDE[1], side], [-side, -SIDE[1]]] {
        e = e.union(lobe(SIDE[0], a, SIDE[3] + SIDE[4], SIDE[5]));
    }
    e = e.union(halo_reach(e, FLASH_PX, fg));
    if o.num("pellets") > 0.0 {
        let spread = o.num("pellet_spread");
        let dy = right * js::sin(spread) / js::cos(spread);
        let pellets = rect([0.0, right], [my - dy, my + dy]).grow(1.0);
        e = e.union(pellets).union(halo_reach(pellets, PELLET_PX, pg));
    }
    if o.num("sparks") > 0.0 {
        let sparks = bounds::spark(&Fly::at(SHOT_X, my, SPARK_LIFE[1]).polar(SPARK_A, SPARK_V).push([0.0; 2], [SPARK_PUSH; 2]), 0.0);
        e = e.union(sparks).union(halo_reach(sparks, SPARK_PX, sg));
    }
    if o.num("embers") > 0.0 {
        let embers = bounds::ember(&Fly::at(SHOT_X, my, EMBER_LIFE[1]).polar(EMBER_A, EMBER_V), 1.0);
        e = e.union(embers).union(halo_reach(embers, 1.0, sg));
    }
    if o.num("smoke_puffs") > 0.0 {
        let gas = Puffs {
            x: [PUFF_AT[0], PUFF_AT[0] + PUFF_AT[1]],
            y: [my - PUFF_ROW, my + PUFF_ROW],
            launch: spray(PUFF_A, [PUFF_V[0] * PUFF_DIM, PUFF_V[1] * PUFF_LIT]),
            rise: PUFF_RISE,
            drag: PUFF_DRAG,
            curl: [0.0; 2],
            life: PUFF_LIFE[1],
            a: PUFF_ALPHA[1],
            r: [PUFF_R0[1], PUFF_R1[1], PUFF_GROW[1]],
        };
        e = e.union(puffs_reach(&gas));
    }
    let wisps = Puffs {
        x: [WISP_X; 2],
        y: [my; 2],
        launch: corners(WISP_VX, [-WISP_VY[1], -WISP_VY[0]]),
        rise: [WISP_RISE; 2],
        drag: [WISP_DRAG; 2],
        curl: [-WISP_CURL[1], -WISP_CURL[0]],
        life: WISP_LIFE[1],
        a: WISP_A,
        r: [WISP_R0, WISP_R1[1], SmokeAdd::DEFAULT.grow],
    };
    e = e.union(puffs_reach(&wisps));
    if o.flag("eject") {
        let shell = casing_reach(SHELL_AT, my, [-SHELL_VX[1], -SHELL_VX[0]], [-SHELL_VY[1], -SHELL_VY[0]], SHELL_G, SHELL_FLOOR, SHELL_BOUNCE, DURATION - 0.05 - SHELL_T0);
        e = e.union(shell).union(halo_reach(shell, SHELL_PX, hg));
    }
    e.union(glow_reach(FLOOR_GLOW[0], 0.0, FLOOR_GLOW[1], FLOOR_GLOW[2] * js::exp(-POP_AT / POP_TAU) * fg))
}

// the fan: a fat fireball at the muzzle and a spray of ragged tongues across the cone, each its own length
fn fan(r: &[f64], f: f64, spread: f64) -> Vec<Lobe> {
    let k = if f == 1.0 {
        1.0
    } else if f == 2.0 {
        0.82
    } else {
        0.55
    };
    let w = if f == 1.0 { 1.0 } else { COOL_WIDE };
    let mut l = vec![Lobe { off: MAIN[0], a: 0.0, len: MAIN[1] * k, wid: MAIN[2] * w, core: 0.5 }];
    for i in 0..9 {
        let u = i as f64 / 8.0 - 0.5;
        let a = u * spread + r[i * 3] * TONGUE[1];
        let len = (TONGUE_LEN[0] + TONGUE_LEN[1] * (1.0 - u.abs() * TONGUE_LEN[2]) + r[i * 3 + 1] * TONGUE_LEN[3]) * k;
        l.push(Lobe { off: TONGUE[0], a, len, wid: (TONGUE[2] + r[i * 3 + 2]) * w, core: if f == 1.0 { 0.32 } else { 0.0 } });
    }
    if f == 1.0 {
        for s in [-1.0, 1.0] {
            l.push(Lobe { off: SIDE[0], a: s * (SIDE[1] + r[27 + usize::from(s > 0.0)] * SIDE[2]), len: SIDE[3] + r[29] * SIDE[4], wid: SIDE[5], core: 0.0 });
        }
    }
    l
}

struct Pellet {
    a: f64,
    v: f64,
    d0: f64,
}

struct Shell {
    t0: f64,
    vx: f64,
    vy: f64,
    va: f64,
    a0: f64,
}

struct MuzzleShotgun {
    f: Vec<u32>,
    sm: Vec<u32>,
    sh: Vec<u32>,
    my: f64,
    ps: Particles,
    smoke: Smoke,
    right: f64,
    jit: Vec<f64>,
    pellets: Vec<Pellet>,
    shell: Shell,
    eject: bool,
    flash_glow: f64,
    pellets_glow: f64,
    shell_glow: f64,
    spread: f64,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let sm = fit(&o.ramp("smoke"), 7);
    let sh = fit(&o.ramp("shell"), 5);
    let my = -o.num("height");
    let (spread, eject) = (o.num("fan"), o.flag("eject"));
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[7], f[6], f[4], f[3]]), ..Default::default() });
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    ps.glow[P::EMBER as usize] = o.num("sparks_glow");
    let mut smoke = Smoke::new(r.clone());
    let right = SIZE_W - ORIGIN_X - 2.0;
    let jit: Vec<f64> = (0..32).map(|_| r.next()).collect();
    // pellets: a tight spray, gone off the canvas in a few frames, each dragging a hot streak
    let (pellet_spread, n_pellets) = (o.num("pellet_spread"), o.num("pellets") as usize);
    let pellets: Vec<Pellet> = (0..n_pellets).map(|_| Pellet { a: r.range(-pellet_spread, pellet_spread), v: r.range(PELLET_V[0], PELLET_V[1]), d0: r.range(PELLET_D0[0], PELLET_D0[1]) }).collect();
    // sparks and burning wad, flung wide
    for _ in 0..o.num("sparks") as usize {
        let a = r.range(SPARK_A[0], SPARK_A[1]);
        let sp = r.range(SPARK_V[0], SPARK_V[1]);
        let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
        ps.spawn(P::SPARK, SHOT_X, my, js::cos(a) * sp, js::sin(a) * sp + SPARK_PUSH, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..o.num("embers") as usize {
        let a = r.range(EMBER_A[0], EMBER_A[1]);
        let sp = r.range(EMBER_V[0], EMBER_V[1]);
        let life = r.range(EMBER_LIFE[0], EMBER_LIFE[1]);
        ps.spawn(P::EMBER, SHOT_X, my, js::cos(a) * sp, js::sin(a) * sp, life, f[5], 1.0, 0.0, 0);
    }
    // the smoke: a heavy shove of gas forward that slows, rolls, swells and lifts; the first of it lit by the blast
    let puffs = o.num("smoke_puffs") as usize;
    for i in 0..puffs {
        let a = r.range(PUFF_A[0], PUFF_A[1]);
        let sp = r.range(PUFF_V[0], PUFF_V[1]) * (if i < puffs * 8 / 26 { PUFF_LIT } else { PUFF_DIM });
        smoke.add(SmokeAdd {
            x: PUFF_AT[0] + r.range(0.0, PUFF_AT[1]),
            y: my + r.range(-PUFF_ROW, PUFF_ROW),
            vx: js::cos(a) * sp,
            vy: js::sin(a) * sp,
            r0: r.range(PUFF_R0[0], PUFF_R0[1]),
            r1: r.range(PUFF_R1[0], PUFF_R1[1]),
            life: r.range(PUFF_LIFE[0], PUFF_LIFE[1]),
            a: r.range(PUFF_ALPHA[0], PUFF_ALPHA[1]),
            b: r.range(0.9, 1.0),
            drag: r.range(PUFF_DRAG[0], PUFF_DRAG[1]),
            rise: r.range(PUFF_RISE[0], PUFF_RISE[1]),
            grow: r.range(PUFF_GROW[0], PUFF_GROW[1]),
            warm: 1.0,
            delay: r.range(0.0, 0.04),
            ..SmokeAdd::DEFAULT
        });
    }
    for i in 0..6 {
        smoke.add(SmokeAdd {
            x: WISP_X,
            y: my,
            vx: r.range(WISP_VX[0], WISP_VX[1]),
            vy: -r.range(WISP_VY[0], WISP_VY[1]),
            r0: WISP_R0,
            r1: r.range(WISP_R1[0], WISP_R1[1]),
            life: r.range(WISP_LIFE[0], WISP_LIFE[1]),
            a: WISP_A,
            b: 1.0,
            drag: WISP_DRAG,
            rise: WISP_RISE,
            curl: -r.range(WISP_CURL[0], WISP_CURL[1]),
            warm: 0.6,
            delay: 0.08 + i as f64 * 0.05,
            ..SmokeAdd::DEFAULT
        });
    }
    // the pump throws the spent shell a beat later
    let shell = Shell { t0: SHELL_T0, vx: -r.range(SHELL_VX[0], SHELL_VX[1]), vy: -r.range(SHELL_VY[0], SHELL_VY[1]), va: r.sign() * r.range(16.0, 24.0), a0: r.range(0.0, 6.28) };
    Box::new(MuzzleShotgun { f, sm, sh, my, ps, smoke, right, jit, pellets, shell, eject, flash_glow: o.num("flash_glow"), pellets_glow: o.num("pellets_glow"), shell_glow: o.num("shell_glow"), spread, t: 0.0 })
}

impl Sim for MuzzleShotgun {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        self.ps.update(dt);
        self.smoke.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, sm, sh, my, t) = (&self.f, &self.sm, &self.sh, self.my, self.t);
        let pop = js::exp(-(t + POP_AT) / POP_TAU);
        let mut list = self.smoke.puffs();
        for q in list.iter_mut() {
            q.w *= 0.25 + pop * 1.2;
        }
        let wr = [sm[0], mix(f[1], sm[1], 0.5), mix(f[2], sm[2], 0.4), f[3], f[4], f[5], f[7]];
        cloud(p, &list, sm, &wr, CloudOpts { dens: 1.4, max: 0.86, lit: 1.4, ..Default::default() });

        // the shell: red hull, brass head, tumbling up and back, bouncing, lying a moment
        let s = &self.shell;
        if self.eject && t > s.t0 && t < DURATION - 0.05 {
            let k = casing(SHELL_AT, my, s.vx, s.vy, s.va, t - s.t0, SHELL_G, SHELL_FLOOR, SHELL_BOUNCE, s.a0);
            let ca = js::cos(k.a);
            let sa = js::sin(k.a);
            let fade = clamp01((DURATION - 0.05 - t) / 0.3);
            let glint = k.hit >= 0.0 && k.hit < 0.07;
            p.glowing(if glint { self.shell_glow * (1.0 - k.hit / 0.07) } else { 0.0 }, |p| {
            let mut d = -1.5;
            while d <= 1.5 {
                let col = if d > 0.8 {
                    if d > 1.2 {
                        sh[4]
                    } else {
                        sh[3]
                    }
                } else if d > -0.6 {
                    sh[2]
                } else {
                    sh[1]
                };
                p.dot(k.x + ca * d, k.y + sa * d - 0.5, col, fade);
                d += 0.5;
            }
            let mut d = -1.0;
            while d <= 1.0 {
                p.dot(k.x + ca * d - sa, k.y + sa * d + ca - 0.5, if d > 0.6 { sh[3] } else { sh[0] }, fade);
                d += 0.5;
            }
            });
        }

        // the flash: a white-hot hero frame, then the fan cooling and spreading as the gas balloons
        if t < 3.0 * F1 {
            let fr = if t < F1 {
                1.0
            } else if t < 2.0 * F1 {
                2.0
            } else {
                3.0
            };
            let cols = if fr == 1.0 {
                [WHITE, f[7], f[6], f[3]]
            } else if fr == 2.0 {
                [f[7], f[6], f[4], f[2]]
            } else {
                [f[5], f[4], f[3], f[1]]
            };
            p.glowing(self.flash_glow, |p| flash(p, 0.0, my, 0.0, &fan(&self.jit, fr, self.spread), &cols, fr + 9.0));
        }
        // the pellets: hot heads with tails that cool to orange, clipped at the canvas edge
        if t < PELLET_LIFE {
            p.glowing(self.pellets_glow, |p| for q in &self.pellets {
                let head = PELLET_AT[0] + q.d0 + q.v * t;
                let tail = js::max(PELLET_AT[1], head - PELLET_AT[2]);
                let ca = js::cos(q.a);
                let sa = js::sin(q.a);
                let mut d = tail;
                while d <= head {
                    let x = ca * d;
                    if x > self.right {
                        break;
                    }
                    let u = (d - tail) / js::max(1.0, head - tail);
                    p.dot(x, my + sa * d, if u > 0.85 { WHITE } else if u > 0.5 { f[6] } else { f[4] }, if u > 0.3 { 1.0 } else { u / 0.3 });
                    d += 0.5;
                }
            });
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
        // the floor in front of the muzzle has no drawn source: it stays a raw light at the flash's strength
        p.glow(FLOOR_GLOW[0], 0.0, FLOOR_GLOW[1], f[4], FLOOR_GLOW[2] * pop * self.flash_glow);
    }
}
