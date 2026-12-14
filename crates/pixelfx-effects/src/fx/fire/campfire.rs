// The tongue, lick, flame-puff, smoke and ember recipe is adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{
    between, drift, ember, ember_r, fire_puff, flame_tongue, flight, floor_light, floor_light_reach, hot_first, hull, lick, lick_r, looped, neg, plus, puff_r, smoke_puff, smoke_r, spark, spark_at, times, tongue_reach, widen, xs, ys,
    Layers, NoiseFor, Span, TongueSet, BACK_LAYERS, EMBER_BIG, EMBER_PULL, EMBER_SIZE, EMBER_SWAY, EMBER_VX, EMBER_VY, H_SWING, LAYERS, LEAP, LICK_ENV, LICK_LIFE, LICK_LIFT, LICK_SIZE, LICK_VX, LICK_VY, PLUME_PULL, SHED_ENV, SHED_FIRE, SHED_OX, SHED_OY, SHED_PULL, SHED_SIZE,
    SHED_SL, SHED_SMOKE, SHED_SMOKES, SHED_SMOKE_PULL, SHED_VX, SHED_VY, SPARK_R, SWEEP, TIP, TONGUE_JIT, WOB,
};
use pixelfx::core::bounds::{self, box_reach, halo_reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Campfire",
        desc: "Crossed logs on a bed of coals and a lively fire: tongues that lick and leap, popping sparks, embers drifting up, smoke curling off, a warm pool of light.",
        tags: &["fire", "campfire", "prop", "light", "smoke", "ambient", "loop"],
        canvas: reach!(extent),
        duration: 3.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "wood": ["#0e080a", "#24130f", "#3b2216", "#5a3520", "#8a5a34", "#b9884f"],
            "height": 22,
            "puffs": 24,
            "licks": 12,
            "wood_flames": 90,
            "smoke": 48,
            "wind": 4,
            "embers": 36,
            "pops": 4,
            "flames_glow": 1,
            "sparks_glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "height", label: "Flame height", group: "Flames", help: "How tall the fire stands.", kind: ControlKind::Num { min: 8.0, max: 40.0, step: 1.0 } },
            Control { key: "puffs", label: "Flame puffs", group: "Flames", help: "Burning puffs shed from each flame tip.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "licks", label: "Flame licks", group: "Flames", help: "Little tongues torn off each tip.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "wood_flames", label: "Log flames", group: "Flames", help: "Flames licking up off the burning wood.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control::glow("flames_glow", "Flames"),
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Smoke curling off the top.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "wind", label: "Wind", group: "Smoke", help: "Sideways drift of the smoke.", kind: ControlKind::Num { min: -12.0, max: 12.0, step: 0.5 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers carried up by the heat.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "pops", label: "Spark pops", group: "Sparks", help: "Cracks that throw a fistful of sparks.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "wood", label: "Wood palette", group: "Colour", help: "Colours of the logs, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 3.0;
const NL: NoiseFor = NoiseFor(D);

// the logs, near end first: they cross in an X over the coals
const LOGS: [[f64; 5]; 2] = [[-19.0, 2.0, 15.0, -12.0, 3.4], [19.0, 2.0, -15.0, -12.0, 3.4]];
const CROSS: f64 = 0.56; // the crossing, as a share of each log's length
// big tongues keep more orange and a smaller white heart, so the light doesn't wash them out
const BIG_LAYERS: Layers = &[[1.0, 1.0, 6.0], [0.8, 0.9, 5.0], [0.62, 0.78, 4.0], [0.44, 0.6, 3.0], [0.26, 0.4, 1.0], [0.12, 0.22, 0.0]];

// the fire: [x, base, height (share of o.height), half-width, back row?]
const TONGUES: [[f64; 5]; 11] = [
    [-7.5, -7.0, 0.42, 1.8, 1.0],
    [7.5, -7.0, 0.46, 1.8, 1.0],
    [-3.0, -9.0, 0.78, 2.0, 1.0],
    [3.2, -9.0, 0.82, 2.0, 1.0],
    [-12.0, -3.0, 0.14, 1.3, 0.0],
    [12.5, -3.0, 0.16, 1.3, 0.0],
    [-9.5, -4.5, 0.3, 1.9, 0.0],
    [9.5, -4.5, 0.34, 1.9, 0.0],
    [-5.0, -6.0, 0.6, 2.6, 0.0],
    [5.2, -6.0, 0.66, 2.6, 0.0],
    [0.0, -7.0, 1.0, 3.4, 0.0],
];

// the fire's own numbers: how its tongues are set up, the plume, the puffs, flames off the wood, the pops, the embers
const LEAN: f64 = 0.12;
const TONGUE_DX: f64 = 0.4;
const TONGUE_BASE: f64 = 3.0;
const TONGUE_H: Span = [0.92, 1.08];
const TONGUE_W: Span = [0.9, 1.1];
const PLUME_X: Span = [-5.0, 5.0];
const PLUME_LIFE: Span = [2.0, 2.9];
const PLUME_SIZE: Span = [2.4, 3.8];
const PLUME_SWAY: (f64, f64) = (2.0, 3.0);
const PLUME_Y: (f64, Span) = (0.8, [0.0, 8.0]);
const PLUME_VX: Span = [-2.0, 2.0];
const PLUME_VY: Span = [10.0, 17.0];
// the smoke the shed puffs turn into drifts with this wind
const SHED_WIND: f64 = 2.0;
// flames licking up off the logs
const WOOD_X: Span = [-10.0, 10.0];
const WOOD_Y: Span = [3.0, 8.0];
const WOOD_VX: Span = [-5.0, 5.0];
const WOOD_VY: Span = [20.0, 40.0];
const WOOD_LIFE: Span = [0.16, 0.3];
const WOOD_SIZE: Span = [1.0, 1.8];
// a pop: where it cracks, how many sparks (n from..to), its flash (length), the sparks'
// aim off straight up, speed, life, and their fall (accel, drag)
const POP_X: Span = [-9.0, 9.0];
const POP_Y: Span = [4.0, 9.0];
const POP_N: Span = [3.0, 5.0];
const POP_LIFE: f64 = 0.7;
const POP_FLASH: f64 = 0.08;
const POP_AIM: f64 = 0.8;
const POP_SPEED: Span = [110.0, 220.0];
const POP_SPARK_LIFE: Span = [0.25, 0.6];
const POP_FALL: (f64, f64) = (427.0, 2.2);
const EMBER_X: Span = [-7.0, 7.0];
const EMBER_Y: Span = [8.0, 18.0];
const EMBER_LIFE: Span = [1.1, 2.5];
// the pixels of the flames, and of the sparks and embers, that can sit in one block of the halo's cells
const FLAME_PX: f64 = 300.0;
const SPARK_PX: f64 = 60.0;
// the pool of light on the floor, which has no drawn source
const FLOOR: (f64, f64, f64, f64, f64) = (0.0, 0.5, 48.0, 8.0, 0.3);
const COALS: [f64; 4] = [-15.0, -3.0, 15.0, 2.0];

// the box a log is drawn in
fn log_rect(l: &[f64; 5]) -> [f64; 4] {
    let [x0, y0, x1, y1, r] = *l;
    [js::min(x0, x1) - r - 1.0, js::min(y0, y1) - r - 1.0, js::max(x0, x1) + r + 1.0, js::max(y0, y1) + r + 1.0]
}

// a log from its near end (x0, y0) to its far end, radius r, drawn between u0 and u1 along it; `lit` draws only the
// embers breathing in its cracks, which light what is round them
#[allow(clippy::too_many_arguments)]
fn log(p: &mut Painter, l: &[f64; 5], w: &[u32], h: &[u32], u0: f64, u1: f64, t: f64, s: f64, lit: bool) {
    let [x0, y0, x1, y1, r] = *l;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = js::hypot(dx, dy);
    let ax = dx / len;
    let ay = dy / len;
    let mut nx = -ay;
    let mut ny = ax;
    if ny < 0.0 {
        nx = -nx;
        ny = -ny;
    }
    let rim = 1.0 - 1.05 / r;
    let [sx0, sy0, sx1, sy1] = log_rect(l);
    p.shade(sx0, sy0, sx1, sy1, |x, y, _| {
        let along = (x - x0) * ax + (y - y0) * ay;
        let u = along / len;
        let sd = ((x - x0) * nx + (y - y0) * ny) / r;
        if u < u0 || u > u1 || sd.abs() > 1.0 {
            return 0;
        }
        let burn = clamp01(1.2 - x.abs() / 8.0);
        let lane = js::round(sd * r * 0.85);
        let run = rand!((along / 3.0).floor(), lane, s);
        if lit && (sd.abs() > rim || along > len - 1.0 || !(burn > 0.35 && lane < 2.0 && run < 0.55 && lane > -2.0)) {
            return 0;
        }
        if sd.abs() > rim || along > len - 1.0 {
            return if sd < 0.0 && burn > 0.4 { h[7] } else { w[0] };
        }
        if burn > 0.35 && lane < 2.0 {
            // charred: black, with embers breathing in the cracks along the grain
            if run < 0.55 && lane > -2.0 {
                let g = 0.5 + 0.5 * js::sin((t / D) * PI * 6.0 + rand!((along / 2.0).floor(), lane, s + 1.0) * 6.3);
                return if g > 0.72 {
                    h[3]
                } else if g > 0.4 {
                    h[4]
                } else {
                    h[5]
                };
            }
            return if lane < -1.0 { w[1] } else { w[0] };
        }
        if lane <= -2.0 {
            return if run < 0.25 { w[2] } else { mix(w[3], h[4], 0.45 * burn) };
        }
        if lane == -1.0 {
            return if run < 0.45 { w[1] } else { w[2] };
        }
        if lane == 0.0 {
            return if run < 0.2 { w[1] } else { w[2] };
        }
        if run < 0.4 {
            w[0]
        } else {
            w[1]
        }
    });
    // the near end's cut face: a dark rim, pale sapwood, growth rings round a dark heart
    if u0 <= 0.0 && !lit {
        p.ellipse(
            x0,
            y0,
            r * 0.62,
            r + 0.2,
            |d: f64, _: f64| {
                if d > 0.78 {
                    w[0]
                } else if d > 0.56 {
                    w[5]
                } else if d > 0.32 {
                    w[4]
                } else {
                    w[3]
                }
            },
            1.0,
        );
    }
}

// the bed of coals under the logs: coals that breathe in the heat, grey ash round the rim
// `lit` draws only the coals that glow, which light what is round them
fn coals(p: &mut Painter, w: &[u32], h: &[u32], ash: &[u32; 3], t: f64, s: f64, lit: bool) {
    p.shade(COALS[0], COALS[1], COALS[2], COALS[3], |x, y, _| {
        let dx = x / 14.0;
        let dy = (y + 0.3) / 2.2;
        let d = dx * dx + dy * dy;
        if d > 1.0 {
            return 0;
        }
        let hh = rand!((x / 2.0).floor(), y.floor(), s + 20.0);
        if lit && ((d > 0.55 && hh < 0.55) || hh <= 0.5) {
            return 0;
        }
        if d > 0.55 && hh < 0.55 {
            return ash[if hh < 0.15 {
                2
            } else if hh < 0.32 {
                1
            } else {
                0
            }];
        }
        if hh > 0.5 {
            let g = (0.5 + 0.5 * js::sin((t / D) * PI * 4.0 + hh * 40.0)) * (1.1 - d);
            return if g > 0.7 {
                h[2]
            } else if g > 0.5 {
                h[3]
            } else if g > 0.3 {
                h[4]
            } else {
                h[5]
            };
        }
        if hh > 0.3 {
            w[1]
        } else {
            w[0]
        }
    });
}

struct Tongue {
    dx: f64,
    y: f64,
    h: f64,
    w: f64,
    back: bool,
    env: f64,
    n: f64,
}

struct Fire {
    tt: Vec<Tongue>,
    s: f64,
}
impl Fire {
    fn fla(&self, tt: f64) -> f64 {
        0.74 + 0.16 * NL.at(tt, 7.3, self.s + 1.0, 0.0) + 0.1 * NL.at(tt, 19.0, self.s + 2.0, 0.0)
    }
    fn lean(&self, tt: f64) -> f64 {
        NL.at(tt, 0.67, self.s + 90.0, 0.0) * LEAN
    }
    fn height(&self, i: usize, tt: f64) -> f64 {
        let Tongue { h, n, .. } = self.tt[i];
        let leap = js::max(0.0, NL.at(tt, 2.6, n + 70.0, 0.0) - LEAP.0) * LEAP.1;
        (h + H_SWING * h * NL.at(tt, 3.3, n, 0.0) + h * leap) * (0.9 + 0.1 * self.fla(tt))
    }
    fn sweep(&self, i: usize, tt: f64, h: f64) -> f64 {
        NL.at(tt, 2.2, self.tt[i].n + 40.0, 0.0) * (1.0 + h * SWEEP.0) + self.lean(tt) * h * SWEEP.1 - clamp(self.tt[i].dx * SWEEP.2, -SWEEP.3, SWEEP.3)
    }
    fn tip(&self, i: usize, tt: f64) -> [f64; 3] {
        let h = self.height(i, tt);
        [self.tt[i].dx + self.sweep(i, tt, h) * TIP.0, self.tt[i].y - h * TIP.1 + TIP.2, h]
    }
    fn tongue_at(&self, p: &mut Painter, i: usize, t: f64, hh: &[u32]) {
        let nf = |rate: f64, seed: f64, off: f64| NL.at(t, rate, seed, off);
        let tg = &self.tt[i];
        let h = self.height(i, t);
        let layers = if tg.back { BACK_LAYERS } else if tg.w > 2.2 { BIG_LAYERS } else { LAYERS };
        flame_tongue(p, tg.dx, tg.y, h, tg.w, self.sweep(i, t, h), &nf, tg.n, hh, layers, TONGUE_JIT, WOB.0 + h * WOB.1);
    }
}

struct Plume {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    s: f64,
}
struct Shed {
    i: usize,
    fire: f64,
    sl: f64,
    ox: f64,
    oy: f64,
    vx: f64,
    vy: f64,
    s: f64,
    f: f64,
    life: f64,
}
struct Flame {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    s: f64,
    f: f64,
}
struct Lk {
    i: usize,
    vx: f64,
    vy: f64,
    s: f64,
    life: f64,
}
struct Pop {
    x: f64,
    y: f64,
    n: f64,
    seed: f64,
    life: f64,
}
struct Emb {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    s: f64,
    a: f64,
    b: f64,
}

// the logs, the coals, the fire and everything it sheds, and the light round it
fn extent(o: &Opts) -> Extent {
    let (hc, fg, sg) = (o.num("height"), o.num("flames_glow"), o.num("sparks_glow"));
    let set = TongueSet { hc, base: TONGUE_BASE, dx_jit: TONGUE_DX, h_hi: TONGUE_H[1], w_hi: TONGUE_W[1], lean: LEAN };
    let on = |key: &str| o.num(key) > 0.0;
    let mut e = LOGS.iter().map(log_rect).map(|r| box_reach(r[0], r[1], r[2], r[3])).fold(box_reach(COALS[0], COALS[1], COALS[2], COALS[3]), Extent::union);
    let (mut tip_x, mut tip_y, mut env) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN], 0.0f64);
    // what throws light: the flames (and the glowing logs and coals under them), the sparks and embers
    let (mut flames, mut sparks) = (box_reach(COALS[0], COALS[1], COALS[2], COALS[3]), Extent::ZERO);
    for def in &TONGUES {
        let t = tongue_reach(0.0, 0.0, def, &set);
        e = e.union(t.drawn);
        flames = flames.union(t.drawn);
        (tip_x, tip_y, env) = (hull(tip_x, t.tip_x), hull(tip_y, t.tip_y), env.max(t.env));
    }
    let up = |s: Span| neg(s);
    if on("smoke") {
        let y = -hc * PLUME_Y.0;
        let b = bounds::drift(&Fly::over(PLUME_X, [y - PLUME_Y.1[1], y - PLUME_Y.1[0]], PLUME_VX, up(PLUME_VY), PLUME_LIFE[1]), [o.num("wind"); 2], [PLUME_PULL.0; 2], PLUME_PULL.1, PLUME_PULL.2);
        e = e.union(widen(b, PLUME_SWAY.0 + PLUME_SWAY.1 * PLUME_LIFE[1], 0.0).grow(smoke_r(PLUME_SIZE[1], false)));
    }
    let tip = (tip_x, tip_y);
    if on("puffs") {
        let size = SHED_SIZE[1] * (SHED_ENV.0 + SHED_ENV.1 * env);
        let fire = bounds::drift(&Fly::over(plus(tip.0, SHED_OX), plus(tip.1, SHED_OY), SHED_VX, up(SHED_VY), SHED_FIRE[1]), [0.0; 2], [SHED_PULL.0; 2], SHED_PULL.1, SHED_PULL.2);
        e = e.union(fire.grow(puff_r(size)));
        flames = flames.union(fire.grow(puff_r(size)));
        let vy = [up(SHED_VY)[0] * SHED_SMOKE.0 + SHED_SMOKE.1, SHED_SMOKE.1];
        let smoke = bounds::drift(&Fly::over(xs(&fire), ys(&fire), times(SHED_VX, SHED_SMOKE.0), vy, SHED_SL[1]), [SHED_WIND; 2], [SHED_SMOKE_PULL.0; 2], SHED_SMOKE_PULL.1, SHED_SMOKE_PULL.2);
        e = e.union(smoke.grow(smoke_r(size * SHED_SMOKE.2, false)));
    }
    if on("wood_flames") {
        let b = flight(WOOD_X, up(WOOD_Y), WOOD_VX, up(WOOD_VY), WOOD_LIFE[1], SHED_PULL);
        e = e.union(b.grow(puff_r(WOOD_SIZE[1])));
        flames = flames.union(b.grow(puff_r(WOOD_SIZE[1])));
    }
    if on("licks") {
        let b = bounds::drift(&Fly::over(tip.0, plus(tip.1, [-LICK_LIFT; 2]), LICK_VX, up(LICK_VY), LICK_LIFE), [0.0; 2], [0.0; 2], 0.0, 0.0);
        e = e.union(b.grow(lick_r(LICK_SIZE[1] * (LICK_ENV.0 + LICK_ENV.1 * env))));
        flames = flames.union(b.grow(lick_r(LICK_SIZE[1] * (LICK_ENV.0 + LICK_ENV.1 * env))));
    }
    if on("pops") {
        let (aim, sp) = (POP_AIM, POP_SPEED[1]);
        let b = bounds::drift(&Fly::over(POP_X, up(POP_Y), [-sp * js::sin(aim), sp * js::sin(aim)], [-sp, -POP_SPEED[0] * js::cos(aim)], POP_SPARK_LIFE[1]), [0.0; 2], [POP_FALL.0; 2], POP_FALL.1, POP_FALL.1);
        // they bounce off the floor
        sparks = sparks.union(Extent { b: b.b.min(0.0), ..b }.grow(SPARK_R));
    }
    if on("embers") {
        let b = bounds::drift(&Fly::over(EMBER_X, up(EMBER_Y), EMBER_VX, up(EMBER_VY), EMBER_LIFE[1]), [0.0; 2], [EMBER_PULL.0; 2], EMBER_PULL.1, EMBER_PULL.2);
        sparks = sparks.union(widen(b, 2.0 * EMBER_SWAY.0, 2.0 * EMBER_SWAY.1).grow(ember_r()));
    }
    e = e.union(sparks).union(halo_reach(flames, FLAME_PX, fg)).union(halo_reach(sparks, SPARK_PX, sg));
    e.union(floor_light_reach(FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, FLOOR.4 * fg))
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let hh = hot_first(&f);
    let w = fit(&o.ramp("wood"), 6);
    let s = o.num("seed");
    let r = Rng::new(s);
    let hc = o.num("height");
    let smoke1 = hex("#5b5566");
    let ash = [hex("#2a2530"), hex("#4a4350"), hex("#6b6270")];
    let glow = mix(mix(hh[3], hh[4], 0.5), WHITE, 0.25);
    let (fg, sg) = (o.num("flames_glow"), o.num("sparks_glow"));
    let smoke = mix(smoke1, hh[6], 0.25);
    let sparks = [hh[1], hh[2], hh[4], hh[5]];
    let emb = [hh[1], hh[2], hh[4], hh[6]];

    let tt: Vec<Tongue> = TONGUES
        .iter()
        .enumerate()
        .map(|(i, &[dx, y, h, wd, back])| {
            let dx = dx + r.range(-TONGUE_DX, TONGUE_DX);
            let h2 = TONGUE_BASE + hc * h * between(&r, TONGUE_H);
            let w2 = wd * between(&r, TONGUE_W);
            Tongue { dx, y, h: h2, w: w2, back: back != 0.0, env: h, n: (s * 7.0 + i as f64) * 13.0 }
        })
        .collect();
    let fire = Fire { tt, s };
    let fl = fire.fla(t);
    let n_t = fire.tt.len();

    // smoke curling off the top, behind everything
    looped(
        t,
        D,
        o.num("smoke") as usize,
        s + 300.0,
        |r, _| {
            let x = between(r, PLUME_X);
            let y = -hc * PLUME_Y.0 - between(r, PLUME_Y.1);
            let vx = between(r, PLUME_VX);
            let vy = -between(r, PLUME_VY);
            let life = between(r, PLUME_LIFE);
            let sz = between(r, PLUME_SIZE);
            Plume { x, y, vx, vy, life, s: sz }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, o.num("wind"), PLUME_PULL.0, PLUME_PULL.1, PLUME_PULL.2);
            smoke_puff(p, x + NL.at(t - age, 0.8, s + 60.0, 0.0) * (PLUME_SWAY.0 + PLUME_SWAY.1 * age), y, 1.0 - age / q.life, q.s, smoke, false, 1.0);
        },
    );
    // flame puffs shed from the tips: they burn out above the fire, some into smoke
    let mut puffs: Vec<[f64; 5]> = Vec::new();
    looped(
        t,
        D,
        n_t * o.num("puffs") as usize,
        s + 200.0,
        |r, j| {
            let i = j % n_t;
            let fi = between(r, SHED_FIRE);
            let smokes = r.chance(SHED_SMOKES);
            let sl = between(r, SHED_SL);
            let ox = between(r, SHED_OX);
            let oy = between(r, SHED_OY);
            let vx = between(r, SHED_VX);
            let vy = -between(r, SHED_VY);
            let sz = between(r, SHED_SIZE) * (SHED_ENV.0 + SHED_ENV.1 * fire.tt[i].env);
            let ff = r.next();
            Shed { i, fire: fi, sl, ox, oy, vx, vy, s: sz, f: ff, life: fi + (if smokes { SHED_SL[1] } else { 0.0 }) }
        },
        |q| q.life,
        |q, age, _| {
            let [tx, ty, _] = fire.tip(q.i, t - age);
            let [x, y, vx, vy] = drift(tx + q.ox, ty + q.oy, q.vx, q.vy, js::min(age, q.fire), 0.0, SHED_PULL.0, SHED_PULL.1, SHED_PULL.2);
            if age < q.fire {
                puffs.push([x, y, 1.0 - age / q.fire, q.s, q.f]);
                return;
            }
            if age - q.fire > q.sl {
                return;
            }
            let [sx, sy, _, _] = drift(x, y, vx * SHED_SMOKE.0, vy * SHED_SMOKE.0 + SHED_SMOKE.1, age - q.fire, SHED_WIND, SHED_SMOKE_PULL.0, SHED_SMOKE_PULL.1, SHED_SMOKE_PULL.2);
            smoke_puff(p, sx, sy, 1.0 - (age - q.fire) / q.sl, q.s * SHED_SMOKE.2, 0, false, 1.0);
        },
    );

    // the coals and logs are dark but for the embers in them, which light what is round them like the flames
    p.glowing(0.0, |p| {
        coals(p, &w, &hh, &ash, t, s, false);
        for l in &LOGS {
            log(p, l, &w, &hh, CROSS, 1.0, t, s + 11.0, false);
        }
    });
    p.glowing(fg, |p| {
        coals(p, &w, &hh, &ash, t, s, true);
        for l in &LOGS {
            log(p, l, &w, &hh, CROSS, 1.0, t, s + 11.0, true);
        }
        for i in 0..n_t {
            if fire.tt[i].back {
                fire.tongue_at(p, i, t, &hh);
            }
        }
    });
    // flames licking up off the burning wood
    p.glowing(fg, |p| looped(
        t,
        D,
        o.num("wood_flames") as usize,
        s + 210.0,
        |r, _| {
            let x = between(r, WOOD_X);
            let y = -between(r, WOOD_Y);
            let vx = between(r, WOOD_VX);
            let vy = -between(r, WOOD_VY);
            let life = between(r, WOOD_LIFE);
            let sz = between(r, WOOD_SIZE);
            let ff = r.next();
            Flame { x, y, vx, vy, life, s: sz, f: ff }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, 0.0, SHED_PULL.0, SHED_PULL.1, SHED_PULL.2);
            fire_puff(p, x, y, 1.0 - age / q.life, q.s, q.f, &hh, 0.0, -1.0);
        },
    ));
    p.glowing(fg, |p| {
        for i in 0..n_t {
            if !fire.tt[i].back {
                fire.tongue_at(p, i, t, &hh);
            }
        }
    });
    // licks torn off the tips, rising and shrinking
    p.glowing(fg, |p| looped(
        t,
        D,
        n_t * o.num("licks") as usize,
        s + 220.0,
        |r, j| {
            let vx = between(r, LICK_VX);
            let vy = -between(r, LICK_VY);
            let sz = between(r, LICK_SIZE) * (LICK_ENV.0 + LICK_ENV.1 * fire.tt[j % n_t].env);
            Lk { i: j % n_t, vx, vy, s: sz, life: LICK_LIFE }
        },
        |q| q.life,
        |q, age, _| {
            let [tx, ty, _] = fire.tip(q.i, t - age);
            lick(p, tx + q.vx * age, ty - LICK_LIFT + q.vy * age, 1.0 - age / q.life, q.s, &hh);
        },
    ));
    p.glowing(fg, |p| {
        for &[x, y, k, sz, ff] in &puffs {
            fire_puff(p, x, y, k, sz, ff, &hh, 0.0, -1.0);
        }
    });
    p.glowing(0.0, |p| {
        for l in &LOGS {
            log(p, l, &w, &hh, 0.0, CROSS, t, s + 11.0, false);
        }
    });
    p.glowing(fg, |p| {
        for l in &LOGS {
            log(p, l, &w, &hh, 0.0, CROSS, t, s + 11.0, true);
        }
    });

    // pops: a crack, a flash, and a fistful of sparks thrown up out of the wood that bounce on the floor
    p.glowing(sg, |p| looped(
        t,
        D,
        o.num("pops") as usize,
        s + 400.0,
        |r, _| {
            let x = between(r, POP_X);
            let y = -between(r, POP_Y);
            let n = r.int(POP_N[0], POP_N[1]);
            let seed = r.int(0.0, 1e6);
            Pop { x, y, n, seed, life: POP_LIFE }
        },
        |q| q.life,
        |q, age, _| {
            if age < POP_FLASH {
                p.px(q.x, q.y, WHITE);
            }
            let r = Rng::new(q.seed);
            let mut j = 0.0;
            while j < q.n {
                j += 1.0;
                let a = -PI / 2.0 + r.range(-POP_AIM, POP_AIM);
                let sp = between(&r, POP_SPEED);
                let life = between(&r, POP_SPARK_LIFE);
                if age >= life {
                    continue;
                }
                let [x, y, vx, vy] = spark_at(q.x, q.y, js::cos(a) * sp, js::sin(a) * sp, age, 0.0, POP_FALL.0, POP_FALL.1);
                spark(p, x, y, vx, vy, 1.0 - age / life, &sparks);
            }
        },
    ));
    // embers carried up by the heat, wandering and cooling
    p.glowing(sg, |p| looped(
        t,
        D,
        o.num("embers") as usize,
        s + 500.0,
        |r, _| {
            let x = between(r, EMBER_X);
            let y = -between(r, EMBER_Y);
            let vx = between(r, EMBER_VX);
            let vy = -between(r, EMBER_VY);
            let life = between(r, EMBER_LIFE);
            let sz = if r.chance(EMBER_BIG) { 2.0 } else { between(r, EMBER_SIZE) };
            let a = r.range(0.0, 6.3);
            let b = r.range(0.0, 6.3);
            Emb { x, y, vx, vy, life, s: sz, a, b }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, 0.0, EMBER_PULL.0, EMBER_PULL.1, EMBER_PULL.2);
            ember(p, x + EMBER_SWAY.0 * (js::sin(age * 2.3 + q.a) - js::sin(q.a)), y + EMBER_SWAY.1 * (js::sin(age * 3.0 + q.b) - js::sin(q.b)), 1.0 - age / q.life, q.s, &emb, age * 40.0 + q.a);
        },
    ));

    // a pool of light on the floor, which has no drawn source: the fire lights the rest itself
    floor_light(p, FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, glow, FLOOR.4 * fg * fl);
}
