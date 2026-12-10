// The flame tongues, embers and thin smoke are
// adapted from Sprite Fusion's open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{color_at, ember, shape, smoke, tnoise, tongue, travel, LAYERS};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Burning",
        desc: "Burning over time: small flames lick from four hot spots, trailing sparks and thin smoke; every 0.6 s they flare, the body flashes white then orange, scorch marks spread.",
        tags: &["status", "fire", "burn", "dot", "debuff", "loop"],
        size: [72.0, 80.0],
        origin: [36.0, 70.0],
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
            "seed": 3
        }"##,
        controls: &[
            Control { key: "hair", label: "Hair flames", group: "Flames", help: "Tongues of flame licking from the head.", kind: ControlKind::Count { min: 1, max: 5 } },
            Control { key: "shoulder", label: "Shoulder flames", group: "Flames", help: "Tongues of flame on the shoulder.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "side", label: "Side flames", group: "Flames", help: "Tongues of flame at each side of the body.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "flame_h", label: "Flame height", group: "Flames", help: "How tall the flames grow.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "wind", label: "Wind", group: "Flames", help: "Sideways push on flames, embers and smoke; negative blows left.", kind: ControlKind::Num { min: -30.0, max: 30.0, step: 1.0 } },
            Control { key: "puffs", label: "Smoke puffs", group: "Smoke", help: "Thin smoke puffs drifting off the hot spots.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Sparks streaming up and away.", kind: ControlKind::Count { min: 1, max: 40 } },
            Control { key: "burst", label: "Flare sparks", group: "Sparks", help: "Sparks thrown off every spot on each flare.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "scorch", label: "Scorch size", group: "Scorch", help: "Size of the scorch marks charred onto the clothes.", kind: ControlKind::Num { min: 0.0, max: 1.6, step: 0.1 } },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Flame ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "char", label: "Scorch colours", group: "Colour", help: "Charred cloth ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "smoke", label: "Smoke colour", group: "Colour", help: "Colour of the smoke.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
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
    let defs = [(hair, -1.0, f.hair, 4.5 * f.height), (shoulder, 1.0, f.shoulder, 4.0 * f.height), (at(0.62, -1.0), -1.0, f.side, 3.5 * f.height), (at(0.6, 1.0), 1.0, f.side, 3.5 * f.height)];
    let list: Vec<Spot> = defs
        .iter()
        .enumerate()
        .map(|(i, &(at, _side, n, sh))| Spot {
            x: a.x + at[0] + 0.5,
            y: a.y + at[1] + 1.5,
            tongues: (0..n)
                .map(|j| {
                    let dx = (j as f64 - (n as f64 - 1.0) / 2.0) * 1.6 + r.range(-0.4, 0.4);
                    let hh = sh * r.range(0.8, 1.2);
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
    // warm flicker on the floor
    let l = mix(f[3], f[4], 0.5);
    p.shade(-30.0, -3.0, 30.0, 7.0, |x, y, out| {
        let d = js::hypot(x / 26.0, (y - 0.5) / 4.5);
        if d < 1.0 {
            out.l = l;
            out.k = (0.16 + 0.22 * fl) * flick * (1.0 - d) * (1.0 - d);
        }
        0
    });
    // thin smoke drifting up and away from each spot
    let smoke_c = mix(o.color("smoke"), f[6], 0.2);
    let seed = o.num("seed");
    let wind = o.num("wind");
    let (list, _) = spots(a, seed, &fire(o));
    p.on(Layer::Front);
    cycle(t, D, o.num("puffs") as usize, seed + 4.0, |r: &Rng| r.range(0.8, 1.2), |age, life, r, i| {
        let sp = &list[i % list.len()];
        let x = sp.x + travel(wind * 0.6, wind * 0.5, 0.8, age) + js::sin(age * 4.0 + i as f64) * 1.2;
        let y = sp.y - 3.0 - travel(18.0, 6.0, 1.0, age);
        smoke(p, x, y, r.range(1.1, 1.9), age / life, smoke_c, 0.9, 0);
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
                p.dot(x - 0.5, y - 0.5, if d < r * 0.5 { ch[0] } else { ch[1] }, fade * 1.1);
            }
        }
        p.glow(sc.x, sc.y, 6.0, f[4], 0.3 * fade);
    }
    // the hot spots: little tongues licking up, flaring on the tick
    for sp in &list {
        for tg in &sp.tongues {
            let h = tg.h * (0.85 + 0.25 * tnoise(t, D, 5.0, tg.n, 0.0)) * (1.0 + 1.6 * fl);
            tongue(p, sp.x + tg.dx, sp.y, h, 1.1 + 0.3 * fl, wind * 0.08 * h / 4.0 + tnoise(t, D, 3.0, tg.n + 9.0, 0.0) * 0.8, &f, t, D, tg.n, &LAYERS);
        }
        p.glow(sp.x, sp.y - 2.0, 9.0 + 6.0 * fl, f[4], 0.22 + 0.35 * fl);
    }
    // sparks streaming up and away
    p.on(Layer::Front);
    cycle(t, D, o.num("embers") as usize, seed + 6.0, |r: &Rng| r.range(0.5, 0.9), |age, life, r, i| {
        let sp = &list[i % list.len()];
        let x0 = sp.x + r.range(-1.5, 1.5);
        let x = x0 + travel(wind + r.range(-10.0, 6.0), wind * 0.6, 1.2, age) + js::sin(age * 9.0 + i as f64) * 1.2 * age;
        let y = sp.y - 2.0 + travel(-r.range(25.0, 55.0), -18.0, 1.4, age);
        ember(p, x, y, age / life, &[f[1], f[3], f[5]], age + i as f64, 1.0);
    });
    // the tick throws a burst of sparks off every spot
    if ph < 0.3 {
        for (k, sp) in list.iter().enumerate() {
            for j in 0..o.num("burst") as usize {
                let an = -PI / 2.0 + (rand!(k, j, tick) - 0.5) * 2.2;
                let v = 50.0 + 50.0 * rand!(k, j, 2);
                let x = sp.x + js::cos(an) * travel(v, 0.0, 3.0, ph);
                let y = sp.y - 2.0 + js::sin(an) * travel(v, 0.0, 3.0, ph) + 60.0 * ph * ph;
                p.px(x, y, if ph < 0.12 { f[1] } else { f[3] });
                p.light(x, y, f[3], 0.4 * (1.0 - ph / 0.3));
            }
        }
    }
}
