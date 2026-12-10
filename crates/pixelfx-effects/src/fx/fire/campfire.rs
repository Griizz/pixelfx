// The tongue, lick, flame-puff, smoke and ember recipe is adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{drift, ember, fire_puff, flame_tongue, floor_light, hot_first, lick, looped, smoke_puff, spark, spark_at, Layers, NoiseFor, BACK_LAYERS, LAYERS};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Campfire",
        desc: "Crossed logs on a bed of coals and a lively fire: tongues that lick and leap, popping sparks, embers drifting up, smoke curling off, a warm pool of light.",
        tags: &["fire", "campfire", "prop", "light", "smoke", "ambient", "loop"],
        size: [128.0, 128.0],
        origin: [64.0, 112.0],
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
            "glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "height", label: "Flame height", group: "Flames", help: "How tall the fire stands.", kind: ControlKind::Num { min: 8.0, max: 40.0, step: 1.0 } },
            Control { key: "puffs", label: "Flame puffs", group: "Flames", help: "Burning puffs shed from each flame tip.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "licks", label: "Flame licks", group: "Flames", help: "Little tongues torn off each tip.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "wood_flames", label: "Log flames", group: "Flames", help: "Flames licking up off the burning wood.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Smoke curling off the top.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "wind", label: "Wind", group: "Smoke", help: "Sideways drift of the smoke.", kind: ControlKind::Num { min: -12.0, max: 12.0, step: 0.5 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers carried up by the heat.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "pops", label: "Spark pops", group: "Sparks", help: "Cracks that throw a fistful of sparks.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the warm light round the fire.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "wood", label: "Wood palette", group: "Colour", help: "Colours of the logs, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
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

// a log from its near end (x0, y0) to its far end, radius r, drawn between u0 and u1 along it
#[allow(clippy::too_many_arguments)]
fn log(p: &mut Painter, l: &[f64; 5], w: &[u32], h: &[u32], u0: f64, u1: f64, t: f64, s: f64) {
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
    p.shade(js::min(x0, x1) - r - 1.0, js::min(y0, y1) - r - 1.0, js::max(x0, x1) + r + 1.0, js::max(y0, y1) + r + 1.0, |x, y, out| {
        let along = (x - x0) * ax + (y - y0) * ay;
        let u = along / len;
        let sd = ((x - x0) * nx + (y - y0) * ny) / r;
        if u < u0 || u > u1 || sd.abs() > 1.0 {
            return 0;
        }
        let burn = clamp01(1.2 - x.abs() / 8.0);
        let lane = js::round(sd * r * 0.85);
        let run = rand!((along / 3.0).floor(), lane, s);
        if sd.abs() > rim || along > len - 1.0 {
            return if sd < 0.0 && burn > 0.4 { h[7] } else { w[0] };
        }
        if burn > 0.35 && lane < 2.0 {
            // charred: black, with embers breathing in the cracks along the grain
            if run < 0.55 && lane > -2.0 {
                let g = 0.5 + 0.5 * js::sin((t / D) * PI * 6.0 + rand!((along / 2.0).floor(), lane, s + 1.0) * 6.3);
                out.k = 0.3 * burn * g;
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
    if u0 <= 0.0 {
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
fn coals(p: &mut Painter, w: &[u32], h: &[u32], ash: &[u32; 3], t: f64, s: f64) {
    p.shade(-15.0, -3.0, 15.0, 2.0, |x, y, out| {
        let dx = x / 14.0;
        let dy = (y + 0.3) / 2.2;
        let d = dx * dx + dy * dy;
        if d > 1.0 {
            return 0;
        }
        let hh = rand!((x / 2.0).floor(), y.floor(), s + 20.0);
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
            out.k = 0.35 * g;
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
        NL.at(tt, 0.67, self.s + 90.0, 0.0) * 0.12
    }
    fn height(&self, i: usize, tt: f64) -> f64 {
        let Tongue { h, n, .. } = self.tt[i];
        let leap = js::max(0.0, NL.at(tt, 2.6, n + 70.0, 0.0) - 0.55) * 1.4;
        (h + 0.25 * h * NL.at(tt, 3.3, n, 0.0) + h * leap) * (0.9 + 0.1 * self.fla(tt))
    }
    fn sweep(&self, i: usize, tt: f64, h: f64) -> f64 {
        NL.at(tt, 2.2, self.tt[i].n + 40.0, 0.0) * (1.0 + h * 0.08) + self.lean(tt) * h * 0.9 - clamp(self.tt[i].dx * 0.3, -2.5, 2.5)
    }
    fn tip(&self, i: usize, tt: f64) -> [f64; 3] {
        let h = self.height(i, tt);
        [self.tt[i].dx + self.sweep(i, tt, h) * 0.85, self.tt[i].y - h * 0.88 + 3.0, h]
    }
    fn tongue_at(&self, p: &mut Painter, i: usize, t: f64, hh: &[u32]) {
        let nf = |rate: f64, seed: f64, off: f64| NL.at(t, rate, seed, off);
        let tg = &self.tt[i];
        let h = self.height(i, t);
        let layers = if tg.back { BACK_LAYERS } else if tg.w > 2.2 { BIG_LAYERS } else { LAYERS };
        flame_tongue(p, tg.dx, tg.y, h, tg.w, self.sweep(i, t, h), &nf, tg.n, hh, layers, 0.5, 1.1 + h * 0.04);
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
    let smoke = mix(smoke1, hh[6], 0.25);
    let sparks = [hh[1], hh[2], hh[4], hh[5]];
    let emb = [hh[1], hh[2], hh[4], hh[6]];

    let tt: Vec<Tongue> = TONGUES
        .iter()
        .enumerate()
        .map(|(i, &[dx, y, h, wd, back])| {
            let dx = dx + r.range(-0.4, 0.4);
            let h2 = 3.0 + hc * h * r.range(0.92, 1.08);
            let w2 = wd * r.range(0.9, 1.1);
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
            let x = r.range(-5.0, 5.0);
            let y = -hc * 0.8 - r.range(0.0, 8.0);
            let vx = r.range(-2.0, 2.0);
            let vy = -r.range(10.0, 17.0);
            let life = r.range(2.0, 2.9);
            let sz = r.range(2.4, 3.8);
            Plume { x, y, vx, vy, life, s: sz }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, o.num("wind"), -20.0, 1.6, 1.0);
            smoke_puff(p, x + NL.at(t - age, 0.8, s + 60.0, 0.0) * (2.0 + 3.0 * age), y, 1.0 - age / q.life, q.s, smoke, false, 1.0);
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
            let fi = r.range(0.14, 0.3);
            let smokes = r.chance(0.45);
            let sl = r.range(0.8, 1.4);
            let ox = r.range(-1.0, 1.0);
            let oy = r.range(0.0, 4.0);
            let vx = r.range(-4.0, 4.0);
            let vy = -r.range(15.0, 30.0);
            let sz = r.range(0.8, 1.6) * (0.8 + 0.6 * fire.tt[i].env);
            let ff = r.next();
            Shed { i, fire: fi, sl, ox, oy, vx, vy, s: sz, f: ff, life: fi + (if smokes { 1.4 } else { 0.0 }) }
        },
        |q| q.life,
        |q, age, _| {
            let [tx, ty, _] = fire.tip(q.i, t - age);
            let [x, y, vx, vy] = drift(tx + q.ox, ty + q.oy, q.vx, q.vy, js::min(age, q.fire), 0.0, -95.0, 5.0, 3.2);
            if age < q.fire {
                puffs.push([x, y, 1.0 - age / q.fire, q.s, q.f]);
                return;
            }
            if age - q.fire > q.sl {
                return;
            }
            let [sx, sy, _, _] = drift(x, y, vx * 0.6, vy * 0.6 - 6.0, age - q.fire, 2.0, -16.0, 1.6, 1.2);
            smoke_puff(p, sx, sy, 1.0 - (age - q.fire) / q.sl, q.s * 0.7, 0, false, 1.0);
        },
    );

    coals(p, &w, &hh, &ash, t, s);
    for l in &LOGS {
        log(p, l, &w, &hh, CROSS, 1.0, t, s + 11.0);
    }
    for i in 0..n_t {
        if fire.tt[i].back {
            fire.tongue_at(p, i, t, &hh);
        }
    }
    // flames licking up off the burning wood
    looped(
        t,
        D,
        o.num("wood_flames") as usize,
        s + 210.0,
        |r, _| {
            let x = r.range(-10.0, 10.0);
            let y = -r.range(3.0, 8.0);
            let vx = r.range(-5.0, 5.0);
            let vy = -r.range(20.0, 40.0);
            let life = r.range(0.16, 0.3);
            let sz = r.range(1.0, 1.8);
            let ff = r.next();
            Flame { x, y, vx, vy, life, s: sz, f: ff }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, 0.0, -95.0, 5.0, 3.2);
            fire_puff(p, x, y, 1.0 - age / q.life, q.s, q.f, &hh, 0.18, 0.0, -1.0);
        },
    );
    for i in 0..n_t {
        if !fire.tt[i].back {
            fire.tongue_at(p, i, t, &hh);
        }
    }
    // licks torn off the tips, rising and shrinking
    looped(
        t,
        D,
        n_t * o.num("licks") as usize,
        s + 220.0,
        |r, j| {
            let vx = r.range(-3.0, 3.0);
            let vy = -r.range(12.0, 22.0);
            let sz = r.range(0.9, 1.6) * (0.8 + 0.5 * fire.tt[j % n_t].env);
            Lk { i: j % n_t, vx, vy, s: sz, life: 0.26 }
        },
        |q| q.life,
        |q, age, _| {
            let [tx, ty, _] = fire.tip(q.i, t - age);
            lick(p, tx + q.vx * age, ty - 2.0 + q.vy * age, 1.0 - age / q.life, q.s, &hh);
        },
    );
    for &[x, y, k, sz, ff] in &puffs {
        fire_puff(p, x, y, k, sz, ff, &hh, 0.18, 0.0, -1.0);
    }
    for l in &LOGS {
        log(p, l, &w, &hh, 0.0, CROSS, t, s + 11.0);
    }

    // pops: a crack, a flash, and a fistful of sparks thrown up out of the wood that bounce on the floor
    looped(
        t,
        D,
        o.num("pops") as usize,
        s + 400.0,
        |r, _| {
            let x = r.range(-9.0, 9.0);
            let y = -r.range(4.0, 9.0);
            let n = r.int(3.0, 5.0);
            let seed = r.int(0.0, 1e6);
            Pop { x, y, n, seed, life: 0.7 }
        },
        |q| q.life,
        |q, age, _| {
            if age < 0.08 {
                p.px(q.x, q.y, WHITE);
                p.glow(q.x, q.y, 12.0, hh[1], 0.7 * (1.0 - age / 0.08));
            }
            let r = Rng::new(q.seed);
            let mut j = 0.0;
            while j < q.n {
                j += 1.0;
                let a = -PI / 2.0 + r.range(-0.8, 0.8);
                let sp = r.range(110.0, 220.0);
                let life = r.range(0.25, 0.6);
                if age >= life {
                    continue;
                }
                let [x, y, vx, vy] = spark_at(q.x, q.y, js::cos(a) * sp, js::sin(a) * sp, age, 0.0, 427.0, 2.2);
                spark(p, x, y, vx, vy, 1.0 - age / life, &sparks);
            }
        },
    );
    // embers carried up by the heat, wandering and cooling
    looped(
        t,
        D,
        o.num("embers") as usize,
        s + 500.0,
        |r, _| {
            let x = r.range(-7.0, 7.0);
            let y = -r.range(8.0, 18.0);
            let vx = r.range(-15.0, 15.0);
            let vy = -r.range(25.0, 60.0);
            let life = r.range(1.1, 2.5);
            let sz = if r.chance(0.15) { 2.0 } else { r.range(1.0, 1.6) };
            let a = r.range(0.0, 6.3);
            let b = r.range(0.0, 6.3);
            Emb { x, y, vx, vy, life, s: sz, a, b }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, 0.0, -30.0, 1.6, 1.6);
            ember(p, x + 7.0 * (js::sin(age * 2.3 + q.a) - js::sin(q.a)), y + 2.0 * (js::sin(age * 3.0 + q.b) - js::sin(q.b)), 1.0 - age / q.life, q.s, &emb, age * 40.0 + q.a);
        },
    );

    // light: a big warm room light, a hot heart, a pool on the floor, all breathing with the flames
    let gl = o.num("glow");
    let br = 0.92 + 0.08 * NL.at(t, 0.67, s + 3.0, 0.0);
    let lx = fire.lean(t) * 12.0;
    p.glow(lx, -8.0, 74.0 * br * (0.9 + 0.1 * fl), glow, 0.3 * gl * fl);
    for [x, y, k] in [[-6.0, -17.0, 0.85], [0.0, -21.0, 1.0], [6.0, -17.0, 0.85]] {
        p.glow(x + lx, y, 46.0 * br, glow, 0.3 * gl * k * fl);
        p.glow(x * 0.6, y + 13.0, 15.0, hh[2], 0.16 * gl * k * fl);
    }
    p.glow(0.0, -3.0, 9.0, hh[0], 0.16 * gl * fl);
    floor_light(p, 0.0, 0.5, 48.0, 8.0, glow, 0.3 * gl * fl);
}
