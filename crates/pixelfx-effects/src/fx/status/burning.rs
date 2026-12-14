// The flame tongues, embers and thin smoke are
// adapted from Sprite Fusion's open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, color_at, ember, ember_reach, shape, smoke, smoke_reach, tnoise, tongue, tongue_reach, travel, travel_span, LAYERS};
use pixelfx::core::bounds::{ellipse_reach, halo_reach, rect, sweep, times, trig_range};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Burning",
        desc: "Burning over time: small flames lick from four hot spots, trailing sparks and thin smoke; every 0.6 s they flare, the body flashes white then orange, scorch marks spread.",
        tags: &["status", "fire", "burn", "dot", "debuff", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "char": ["#120c0a", "#2a1a14", "#4a2c1c"],
            "smoke": "#5b5566",
            "hair": 3,
            "shoulder": 2,
            "side": 2,
            "flame_h": 1,
            "wind": -14,
            "puffs": 16,
            "embers": 20,
            "burst": 4,
            "scorch": 1,
            "flames_glow": 1,
            "sparks_glow": 1,
            "scorch_glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "hair", label: "Hair flames", group: "Flames", help: "Tongues of flame licking from the head.", kind: ControlKind::Count { min: 1, max: 5 } },
            Control { key: "shoulder", label: "Shoulder flames", group: "Flames", help: "Tongues of flame on the shoulder.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "side", label: "Side flames", group: "Flames", help: "Tongues of flame at each side of the body.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "flame_h", label: "Flame height", group: "Flames", help: "How tall the flames grow.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "wind", label: "Wind", group: "Flames", help: "Sideways push on flames, embers and smoke; negative blows left.", kind: ControlKind::Num { min: -30.0, max: 30.0, step: 1.0 } },
            Control::glow("flames_glow", "Flames"),
            Control { key: "puffs", label: "Smoke puffs", group: "Smoke", help: "Thin smoke puffs drifting off the hot spots.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Sparks streaming up and away.", kind: ControlKind::Count { min: 1, max: 40 } },
            Control { key: "burst", label: "Flare sparks", group: "Sparks", help: "Sparks thrown off every spot on each flare.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "scorch", label: "Scorch size", group: "Scorch", help: "Size of the scorch marks charred onto the clothes.", kind: ControlKind::Num { min: 0.0, max: 1.6, step: 0.1 } },
            Control::glow("scorch_glow", "Scorch"),
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Flame ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "char", label: "Scorch colours", group: "Colour", help: "Charred cloth ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "smoke", label: "Smoke colour", group: "Colour", help: "Colour of the smoke.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let a = pose! { turn: 1, crouch: 2, lean: 2, fx: -13, fy: -38, bx: 12, by: -17, ffx: -3, ffy: -7, fbx: 5 };
    let b = pose! { turn: 0.9, crouch: 3, lean: -2, fx: -12, fy: -17, bx: 13, by: -38, ffx: -4, fbx: 4, fby: -7 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, a.clone()),
            key_how(0.15, b.clone(), "snap"),
            key_how(0.3, a.clone(), "snap"),
            key_how(0.45, b.clone(), "snap"),
            key_how(0.6, a.clone(), "snap"),
            key_how(0.75, b.clone(), "snap"),
            key_how(0.9, a.clone(), "snap"),
            key_how(1.05, b, "snap"),
            key_how(1.2, a, "snap"),
        ]),
        ..Act::DEFAULT
    }
}

// a tongue stands `TONGUE_H` tall (hair, shoulder, sides) times the flame height, 0.8 to 1.2 of it, licking
// `TONGUE_LICK.0 +- .1` and flaring `FLARE_GROW` more on the tick; `TONGUE_W.0 + .1 * flare` wide, leaning with the wind
const TONGUE_H: [f64; 3] = [4.5, 4.0, 3.5];
const TONGUE_JITTER: (f64, f64) = (0.8, 1.2);
const TONGUE_LICK: (f64, f64) = (0.85, 0.25);
const FLARE_GROW: f64 = 1.6;
const TONGUE_W: (f64, f64) = (1.1, 0.3);
const TONGUE_GAP: f64 = 1.6;
const TONGUE_SPREAD: f64 = 0.4;
const LEAN: f64 = 0.08;
const LEAN_WOBBLE: f64 = 0.8;
// the emitting pixels that size the halo's reach (fitted to `check --extremes`): a tongue (per unit of flame height), a charred
// patch's glowing rim, and an ember or a burst spark in flight
const TONGUE_PX: f64 = 7.0;
const SCORCH_PX: f64 = 16.0;
const BURST_PX: f64 = 1.6;
const EMBER_PX: f64 = 0.25;
// the floor's warm flicker: an ellipse of these radii at 0.5
const FLOOR: (f64, f64, f64) = (26.0, 4.5, 0.5);
// smoke puffs: life, size, drift (wind times `.0`, push `.1` times wind, drag `.2`), sway, rise (speed, push, drag), lift
const PUFF_LIFE: (f64, f64) = (0.8, 1.2);
const PUFF_SIZE: (f64, f64) = (1.1, 1.9);
const PUFF_DRIFT: (f64, f64, f64) = (0.6, 0.5, 0.8);
const PUFF_SWAY: f64 = 1.2;
const PUFF_RISE: (f64, f64, f64) = (18.0, 6.0, 1.0);
const PUFF_LIFT: f64 = 3.0;
// embers: life, start spread, launch across (added to the wind), wind push and drag, sway, launch up, push, drag
const EMBER_LIFE: (f64, f64) = (0.5, 0.9);
const EMBER_X0: f64 = 1.5;
const EMBER_VX: (f64, f64) = (-10.0, 6.0);
const EMBER_WIND: (f64, f64) = (0.6, 1.2);
const EMBER_SWAY: f64 = 1.2;
const EMBER_VY: (f64, f64) = (25.0, 55.0);
const EMBER_LIFT: (f64, f64) = (-18.0, 1.4);
// the flare's spark burst: for `BURST_TIME`, fanned `BURST_FAN` about straight up, at 50 + 50 r with drag, falling
const BURST_TIME: f64 = 0.3;
const BURST_FAN: f64 = 2.2;
const BURST_V: (f64, f64) = (50.0, 50.0);
const BURST_DRAG: f64 = 3.0;
const BURST_FALL: f64 = 60.0;

// the body (it flashes and scorches), the floor flicker, the tongues, glow, smoke, embers and burst sparks at the
// hot spots (across the body, from its top to 0.62 of its height)
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let f = fire(o);
    let wind = o.num("wind");
    let spot_x = [a.x, a.x + a.w];
    let spot_y = [a.y + 1.5, a.y + 0.62 * a.h + 2.0];
    let spot = |e: Extent, x: [f64; 2], y: [f64; 2]| sweep(e, [spot_x[0] + x[0], spot_x[1] + x[1]], [spot_y[0] + y[0], spot_y[1] + y[1]]);
    // tongues: the tallest, widest and most leaning, spread over the most of them
    let tall = TONGUE_H.iter().cloned().fold(0.0, f64::max) * f.height * TONGUE_JITTER.1 * (TONGUE_LICK.0 + TONGUE_LICK.1) * (1.0 + FLARE_GROW);
    let lean = wind.abs() * LEAN * tall / 4.0 + LEAN_WOBBLE;
    let spread = (f.hair.max(f.shoulder).max(f.side) as f64 - 1.0) / 2.0 * TONGUE_GAP + TONGUE_SPREAD;
    let tongues = spot(tongue_reach(tall, TONGUE_W.0 + TONGUE_W.1, lean), [-spread, spread], [0.0; 2]);
    let tongue_px = (f.hair + f.shoulder + 2 * f.side) as f64 * TONGUE_PX * f.height;
    // smoke: it drifts with the wind and rises, from `PUFF_LIFT` above the spot
    let (px, py) = (travel_span([wind * PUFF_DRIFT.0; 2], wind * PUFF_DRIFT.1, PUFF_DRIFT.2, PUFF_LIFE.1), travel_span([PUFF_RISE.0; 2], PUFF_RISE.1, PUFF_RISE.2, PUFF_LIFE.1));
    let puffs = spot(smoke_reach(0.0, 0.0, PUFF_SIZE.1), [px[0] - PUFF_SWAY, px[1] + PUFF_SWAY], [-PUFF_LIFT - py[1], -PUFF_LIFT - py[0]]);
    // embers: up and away, swaying a little more as they age
    let ex = travel_span([wind + EMBER_VX.0, wind + EMBER_VX.1], wind * EMBER_WIND.0, EMBER_WIND.1, EMBER_LIFE.1);
    let ey = travel_span([-EMBER_VY.1, -EMBER_VY.0], EMBER_LIFT.0, EMBER_LIFT.1, EMBER_LIFE.1);
    let sway = EMBER_X0 + EMBER_SWAY * EMBER_LIFE.1;
    let embers = spot(ember_reach(0.0, 0.0), [ex[0] - sway, ex[1] + sway], [-2.0 + ey[0], -2.0 + ey[1]]);
    // sparks: fanned about straight up, falling `BURST_FALL` ph^2
    let (c, s) = trig_range([-PI / 2.0 - BURST_FAN / 2.0, -PI / 2.0 + BURST_FAN / 2.0]);
    let fan = travel_span([BURST_V.0, BURST_V.0 + BURST_V.1], 0.0, BURST_DRAG, BURST_TIME);
    let (bx, by) = (times(c, fan), times(s, fan));
    let burst = spot(rect([-1.0, 1.0], [-1.0, 1.0]), [bx[0], bx[1]], [-2.0 + by[0], -2.0 + by[1] + BURST_FALL * BURST_TIME * BURST_TIME + 1.0]);
    let sparks_px = o.num("burst") * BURST_PX + o.num("embers") * EMBER_PX;
    actor_box(a)
        .union(ellipse_reach(0.0, FLOOR.2, FLOOR.0, FLOOR.1))
        .union(tongues)
        .union(halo_reach(tongues, tongue_px, o.num("flames_glow")))
        .union(puffs)
        .union(embers)
        .union(burst)
        .union(halo_reach(embers.union(burst), sparks_px, o.num("sparks_glow")))
        .union(halo_reach(actor_box(a), SCORCH_PX * f.scorch, o.num("scorch_glow")))
}

const TICK: f64 = 0.6;
fn since(t: f64) -> f64 {
    ((t % TICK) + TICK) % TICK
}
fn flare_k(t: f64) -> f64 {
    js::exp(-since(t) / 0.12)
}
/// The stand-in is hidden for the one white frame of each tick (the effect draws the body then).
pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if since(t) < 0.034 {
        0.0
    } else {
        1.0
    }
}

struct Fire {
    hair: usize,
    shoulder: usize,
    side: usize,
    height: f64,
    scorch: f64,
}
fn fire(o: &Opts) -> Fire {
    Fire { hair: o.num("hair") as usize, shoulder: o.num("shoulder") as usize, side: o.num("side") as usize, height: o.num("flame_h"), scorch: o.num("scorch") }
}

struct Tongue {
    dx: f64,
    h: f64,
    n: f64,
}
struct Spot {
    x: f64,
    y: f64,
    tongues: Vec<Tongue>,
}
struct Scorch {
    x: f64,
    y: f64,
    r: f64,
}

// the hot spots on the outline and scorch spots near them per tick (JS caches them per mask and seed)
fn spots(a: &Actor, seed: f64, f: &Fire) -> (Vec<Spot>, Vec<Vec<Scorch>>) {
    let s = shape(a);
    let (h, w) = (s.h, s.w);
    let r = Rng::new(seed * 13.0 + 5.0);
    let at = |q: f64, side: f64| {
        let my = js::round(h * q);
        let [l, rr] = s.rows[my as usize];
        [if side < 0.0 { l } else { rr }, my]
    };
    let mut hair: Vec<[f64; 2]> = s.up.iter().filter(|p| p[0] < w * 0.42).copied().collect();
    hair.sort_by(|p, q| {
        let d = p[1] - q[1];
        let d = if d != 0.0 { d } else { p[0] - q[0] };
        d.partial_cmp(&0.0).unwrap()
    });
    let hair = hair[0];
    let mut sh: Vec<[f64; 2]> = s.up.iter().filter(|&&[x, y]| x > w / 2.0 && y > h * 0.4 && y < h * 0.62).copied().collect();
    sh.sort_by(|p, q| (p[1] - q[1]).partial_cmp(&0.0).unwrap());
    let shoulder = sh.first().copied().unwrap_or_else(|| at(0.5, 1.0));
    let defs = [(hair, -1.0, f.hair, TONGUE_H[0] * f.height), (shoulder, 1.0, f.shoulder, TONGUE_H[1] * f.height), (at(0.62, -1.0), -1.0, f.side, TONGUE_H[2] * f.height), (at(0.6, 1.0), 1.0, f.side, TONGUE_H[2] * f.height)];
    let list: Vec<Spot> = defs
        .iter()
        .enumerate()
        .map(|(i, &(at, _side, n, sh))| Spot {
            x: a.x + at[0] + 0.5,
            y: a.y + at[1] + 1.5,
            tongues: (0..n)
                .map(|j| {
                    let dx = (j as f64 - (n as f64 - 1.0) / 2.0) * TONGUE_GAP + r.range(-TONGUE_SPREAD, TONGUE_SPREAD);
                    let hh = sh * r.range(TONGUE_JITTER.0, TONGUE_JITTER.1);
                    Tongue { dx, h: hh, n: (i * 17 + j * 5) as f64 + seed }
                })
                .collect(),
        })
        .collect();
    // scorch marks: each tick chars two patches on the clothes near the spots
    let lum = |x: f64, y: f64| luma(color_at(a, x, y));
    let scorch = (0..2)
        .map(|tick| {
            (0..2)
                .map(|k| {
                    let sp = &list[(tick * 2 + k + 1) % list.len()];
                    let mut cand: Vec<[f64; 2]> = s
                        .body
                        .iter()
                        .filter(|&&[x, y]| js::hypot(a.x + x + 0.5 - sp.x, a.y + y + 0.5 - sp.y) < 9.0 && y > h * 0.42 && lum(x, y) > 0.3 && lum(x, y) < 0.6)
                        .copied()
                        .collect();
                    if cand.is_empty() {
                        cand = s.body.iter().filter(|p| p[1] > h * 0.45).copied().collect();
                    }
                    let [x, y] = cand[(r.next() * cand.len() as f64).floor() as usize];
                    Scorch { x: a.x + x + 0.5, y: a.y + y + 0.5, r: r.range(3.2, 4.4) * f.scorch }
                })
                .collect()
        })
        .collect();
    (list, scorch)
}

fn reversed(mut v: Vec<u32>) -> Vec<u32> {
    v.reverse();
    v
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let f = reversed(fit(&o.ramp("palette"), 9));
    let a = o.actor().unwrap();
    let fl = flare_k(t);
    let flick = 0.8 + 0.2 * tnoise(t, D, 7.5, 3.0, 0.0);
    // warm flicker on the floor (a light with no pixels of its own, so the flames' glow scales it)
    let flames = o.num("flames_glow");
    let l = mix(f[3], f[4], 0.5);
    p.shade(-30.0, -3.0, 30.0, 7.0, |x, y, out| {
        let d = js::hypot(x / FLOOR.0, (y - FLOOR.2) / FLOOR.1);
        if d < 1.0 {
            out.l = l;
            out.k = (0.16 + 0.22 * fl) * flick * (1.0 - d) * (1.0 - d) * flames;
        }
        0
    });
    // thin smoke drifting up and away from each spot
    let smoke_c = mix(o.color("smoke"), f[6], 0.2);
    let seed = o.num("seed");
    let wind = o.num("wind");
    let (list, _) = spots(a, seed, &fire(o));
    p.on(Layer::Front);
    cycle(t, D, o.num("puffs") as usize, seed + 4.0, |r: &Rng| r.range(PUFF_LIFE.0, PUFF_LIFE.1), |age, life, r, i| {
        let sp = &list[i % list.len()];
        let x = sp.x + travel(wind * PUFF_DRIFT.0, wind * PUFF_DRIFT.1, PUFF_DRIFT.2, age) + js::sin(age * 4.0 + i as f64) * PUFF_SWAY;
        let y = sp.y - PUFF_LIFT - travel(PUFF_RISE.0, PUFF_RISE.1, PUFF_RISE.2, age);
        smoke(p, x, y, r.range(PUFF_SIZE.0, PUFF_SIZE.1), age / life, smoke_c, 0.9, 0);
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = reversed(fit(&o.ramp("palette"), 9));
    let ch = fit(&o.ramp("char"), 3);
    let a = o.actor().unwrap();
    let s = shape(a);
    let seed = o.num("seed");
    let wind = o.num("wind");
    let (list, scorch) = spots(a, seed, &fire(o));
    let ph = since(t);
    let tick = (t / TICK).floor() % 2.0;
    let fl = flare_k(t);
    // the tick: the body's own pixels flash white for a frame, then orange, fading
    if ph < 0.034 {
        for &[mx, my] in &s.body {
            p.px(a.x + mx, a.y + my, WHITE);
        }
    } else if ph < 0.22 {
        let k = 1.0 - (ph - 0.034) / 0.186;
        for &[mx, my] in &s.body {
            p.blend(a.x + mx, a.y + my, f[4], 0.55 * k);
        }
    }
    // scorch marks spreading over the clothes from this tick
    // (the burning rim of a patch throws light, the char inside it does not)
    p.glowing(o.num("scorch_glow"), |p| {
        for sc in &scorch[tick as usize] {
            let grow = clamp(ph / 0.14, 0.0, 1.0);
            let fade = 1.0 - clamp((ph - 0.25) / 0.33, 0.0, 1.0);
            let r = sc.r * (0.4 + 0.6 * grow);
            if fade <= 0.0 {
                continue;
            }
            for &[mx, my] in &s.body {
                let x = a.x + mx + 0.5;
                let y = a.y + my + 0.5;
                let d = js::hypot(x - sc.x, (y - sc.y) * 1.2) + rand!(mx, my, 7) * 0.9;
                if d > r {
                    continue;
                }
                let edge = d > r - 1.0;
                if edge {
                    p.dot(x - 0.5, y - 0.5, if rand!(mx, my, (t * 20.0).floor()) < 0.5 { f[3] } else { f[4] }, fade * 1.2);
                } else {
                    p.glowing(0.0, |p| p.dot(x - 0.5, y - 0.5, if d < r * 0.5 { ch[0] } else { ch[1] }, fade * 1.1));
                }
            }
        }
    });
    // the hot spots: little tongues licking up, flaring on the tick
    p.glowing(o.num("flames_glow"), |p| {
        for sp in &list {
            for tg in &sp.tongues {
                let h = tg.h * (TONGUE_LICK.0 + TONGUE_LICK.1 * tnoise(t, D, 5.0, tg.n, 0.0)) * (1.0 + FLARE_GROW * fl);
                tongue(p, sp.x + tg.dx, sp.y, h, TONGUE_W.0 + TONGUE_W.1 * fl, wind * LEAN * h / 4.0 + tnoise(t, D, 3.0, tg.n + 9.0, 0.0) * LEAN_WOBBLE, &f, t, D, tg.n, &LAYERS);
            }
        }
    });
    // sparks streaming up and away
    p.on(Layer::Front);
    p.glowing(o.num("sparks_glow"), |p| {
        cycle(t, D, o.num("embers") as usize, seed + 6.0, |r: &Rng| r.range(EMBER_LIFE.0, EMBER_LIFE.1), |age, life, r, i| {
            let sp = &list[i % list.len()];
            let x0 = sp.x + r.range(-EMBER_X0, EMBER_X0);
            let x = x0 + travel(wind + r.range(EMBER_VX.0, EMBER_VX.1), wind * EMBER_WIND.0, EMBER_WIND.1, age) + js::sin(age * 9.0 + i as f64) * EMBER_SWAY * age;
            let y = sp.y - 2.0 + travel(-r.range(EMBER_VY.0, EMBER_VY.1), EMBER_LIFT.0, EMBER_LIFT.1, age);
            ember(p, x, y, age / life, &[f[1], f[3], f[5]], age + i as f64);
        });
        // the tick throws a burst of sparks off every spot
        if ph < BURST_TIME {
            for (k, sp) in list.iter().enumerate() {
                for j in 0..o.num("burst") as usize {
                    let an = -PI / 2.0 + (rand!(k, j, tick) - 0.5) * BURST_FAN;
                    let v = BURST_V.0 + BURST_V.1 * rand!(k, j, 2);
                    let x = sp.x + js::cos(an) * travel(v, 0.0, BURST_DRAG, ph);
                    let y = sp.y - 2.0 + js::sin(an) * travel(v, 0.0, BURST_DRAG, ph) + BURST_FALL * ph * ph;
                    p.px(x, y, if ph < 0.12 { f[1] } else { f[3] });
                }
            }
        }
    });
}
