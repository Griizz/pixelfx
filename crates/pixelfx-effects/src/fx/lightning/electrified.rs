//! Arcs leaping between points of the silhouette's edge, re-struck every other frame, grounding to the floor, and
//! the periodic jolt that throws sparks follow Sprite Fusion's open-source lightning crackle
//! (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, crackle_margin, flight, flight_reach, spark, zigzag, zigzag_fan, zigzag_reach, FLOOR0, SPARK_TRAIL};
use pixelfx::core::bounds::{glow_reach, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Electrified",
        desc: "Current runs through a character: arcs crawl over and leap across the body, sparks spit off, the body flares to an electric silhouette on each jolt, and the feet ground out.",
        tags: &["lightning", "electric", "status", "shock", "stun", "actor", "loop"],
        geometry,
        duration: 2.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "arcs": 2, "reach": 1, "ground": 1, "aura": 1, "jolt_sparks": 9, "idle_sparks": 8, "speed": 1, "seed": 5 }"##,
        controls: &[
            Control { key: "arcs", label: "Body arcs", group: "Arcs", help: "Arcs crawling over the body at any moment (jolts add two more).", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "reach", label: "Arc reach", group: "Arcs", help: "How far arcs leap away from the body.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control { key: "ground", label: "Foot grounding", group: "Arcs", help: "How often the feet ground out to the floor.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "aura", label: "Aura glow", group: "Glow", help: "Strength of the cold aura round the body.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "jolt_sparks", label: "Jolt sparks", group: "Sparks", help: "Sparks thrown off on each jolt.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "idle_sparks", label: "Idle sparks", group: "Sparks", help: "Sparks that spit off between jolts.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "speed", label: "Spark speed", group: "Sparks", help: "How fast the sparks fly.", kind: ControlKind::Num { min: 0.4, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let tense = pose! { turn: 0.9, crouch: 3, fx: -8, fy: -17, bx: 9, by: -17, ffx: -3, fbx: 4 };
    let jolt_a = pose! { turn: 1.1, crouch: 0, y: -1, fx: -13, fy: -36, bx: 13, by: -17, ffx: -4, fbx: 5 };
    let jolt_b = pose! { turn: 0.7, crouch: 1, y: -1, fx: -13, fy: -16, bx: 13, by: -36, ffx: -4, fbx: 5 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, tense.clone()),
            key_how(0.1, jolt_a.clone(), "snap"),
            key_how(0.17, jolt_b.clone(), "snap"),
            key_how(0.3, tense.clone(), "snap"),
            key(0.733, tense.clone()),
            key_how(0.733, jolt_b.clone(), "snap"),
            key_how(0.8, jolt_a.clone(), "snap"),
            key_how(0.93, tense.clone(), "snap"),
            key(1.367, tense.clone()),
            key_how(1.367, jolt_a, "snap"),
            key_how(1.45, jolt_b, "snap"),
            key_how(1.58, tense.clone(), "snap"),
            key(2.0, tense),
        ]),
        ..Act::DEFAULT
    }
}

const FPS: f64 = 30.0;
const N: f64 = 60.0;
const P: f64 = 2.0;
const JOLTS: [[f64; 2]; 3] = [[3.0, 1.0], [22.0, 0.7], [41.0, 0.9]];
// the aura: glow (y, radius), its strength on a jolt (times the jolt's) and between (base, flicker), the glow at the
// feet (y, radius, strength) and the one the jolt flares (y, radius, strength)
const AURA_GLOW: [f64; 2] = [-18.0, 30.0];
const AURA_JOLT: f64 = 0.55;
const AURA_IDLE: [f64; 2] = [0.16, 0.1];
const FOOT_GLOW: [f64; 3] = [-2.0, 22.0, 0.18];
const FLARE_GLOW: [f64; 3] = [-19.0, 26.0, 0.5];
// arcs: how far they leap off the edge (times `reach`), how close an edge point must be to catch one, how they stray
// and fork
const ARC_D: [f64; 2] = [6.0, 14.0];
const ARC_SNAP: f64 = 5.0;
const ARC_JAG: f64 = 0.42;
const ARC_FORKS: f64 = 0.35;
// the grounding arc: where it starts, how far it steps, how it strays and forks, its glow (radius, strength)
const FEET_X: [f64; 2] = [3.0, 8.0];
const FEET_STEP: [f64; 2] = [5.0, 12.0];
const FEET_JAG: f64 = 0.45;
const FEET_FORKS: f64 = 0.3;
const FEET_GLOW: [f64; 2] = [10.0, 0.35];
// sparks off a jolt and between jolts: life, speed (a jolt's times its strength), the lift they get
const JOLT_LIFE: [f64; 2] = [0.18, 0.4];
const JOLT_V: [f64; 2] = [60.0, 150.0];
const JOLT_LIFT: f64 = 30.0;
const IDLE_LIFE: [f64; 2] = [0.15, 0.3];
const IDLE_V: [f64; 2] = [50.0, 110.0];
const IDLE_LIFT: f64 = 20.0;

// the character with its aura, the arcs that leap off its edge, the grounding arc and the sparks it spits
fn geometry(o: &Opts) -> Geometry {
    let a = o.actor().unwrap();
    let (reach, speed, aura) = (o.num("reach"), o.num("speed"), o.num("aura"));
    let body = Extent::new(1.0 - a.x, 1.0 - a.y, a.x + a.w + 1.0, a.y + a.h + 1.0);
    let mut e = body.union(glow_reach(0.0, AURA_GLOW[0], AURA_GLOW[1], AURA_JOLT * aura.max(AURA_IDLE[0] + AURA_IDLE[1])));
    e = e.union(glow_reach(0.0, FOOT_GLOW[0], FOOT_GLOW[1], FOOT_GLOW[2])).union(glow_reach(0.0, FLARE_GLOW[0], FLARE_GLOW[1], FLARE_GLOW[2]));
    // an arc runs from an edge point up to `ARC_D * reach + ARC_SNAP` away
    let fan = zigzag_fan([-PI, PI], ARC_D[1] * reach + ARC_SNAP, ARC_JAG, true, 0.0);
    e = e.union(Extent::new(body.l + fan.l, body.t + fan.t, body.r + fan.r, body.b + fan.b).grow(crackle_margin(0.4) + 1.0));
    if o.num("ground") > 0.0 {
        for sg in [-1.0, 1.0] {
            let g = zigzag_reach(sg * FEET_X[0], -1.5, sg * (FEET_X[1] + FEET_STEP[1]), -0.5, FEET_JAG, true, 0.0);
            e = e.union(g.grow(crackle_margin(FEET_GLOW[1]).max(FEET_GLOW[0])));
        }
    }
    let (jolt, idle) = (o.num("jolt_sparks") >= 1.0, o.num("idle_sparks") >= 1.0);
    let from = |life: f64| Fly::at(a.x, a.y, life).x(0.0, a.w).y(0.0, a.h);
    if jolt {
        let f = from(JOLT_LIFE[1]).polar([-PI, PI], [0.0, JOLT_V[1] * speed]).push([0.0; 2], [-JOLT_LIFT; 2]);
        e = e.union(flight_reach(&f, &FLOOR0).grow(SPARK_TRAIL));
    }
    if idle {
        let f = from(IDLE_LIFE[1]).polar([-PI, PI], [0.0, IDLE_V[1] * speed]).push([0.0; 2], [-IDLE_LIFT; 2]);
        e = e.union(flight_reach(&f, &FLOOR0).grow(SPARK_TRAIL));
    }
    e.slack().geometry()
}

// the silhouette's edge pixels, in local space (JS caches it per mask)
fn edge_of(a: &Actor) -> Vec<[f64; 2]> {
    let m = &*a.mask;
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < m.w && (y as usize) < m.h && m.data[y as usize * m.w + x as usize] != 0;
    let mut e = Vec::new();
    for y in 0..m.h as i64 {
        for x in 0..m.w as i64 {
            if on(x, y) && (!on(x - 1, y) || !on(x + 1, y) || !on(x, y - 1) || !on(x, y + 1)) {
                e.push([a.x + x as f64 + 0.5, a.y + y as f64 + 0.5]);
            }
        }
    }
    e
}
/// (frames into the jolt, its strength)
fn jolt(f: f64) -> Option<(f64, f64)> {
    for [f0, k] in JOLTS {
        if f >= f0 && f < f0 + 3.0 {
            return Some((f - f0, k));
        }
    }
    None
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let a = o.actor().unwrap();
    let f = (t * FPS + 1e-6).floor() % N;
    let j = jolt(f);
    let r = rng!(o.num("seed"), 4, f);
    // a cold aura
    let col = if j.is_some() {
        c[4]
    } else if r.next() < 0.5 {
        c[2]
    } else {
        c[1]
    };
    p.outline(&a.mask, a.x, a.y, col, 1.0);
    let aura = o.num("aura");
    let k = match j {
        Some((_, jk)) => AURA_JOLT * jk * aura,
        None => (AURA_IDLE[0] + AURA_IDLE[1] * r.next()) * aura,
    };
    p.glow(0.0, AURA_GLOW[0], AURA_GLOW[1], c[3], k);
    p.glow(0.0, FOOT_GLOW[0], FOOT_GLOW[1], c[4], FOOT_GLOW[2]);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.ramp("sparks");
    let seed = o.num("seed");
    let (arcs, reach, ground, speed) = (o.num("arcs"), o.num("reach"), o.num("ground"), o.num("speed"));
    let a_ = o.actor().unwrap();
    let e = edge_of(a_);
    let f = (t * FPS + 1e-6).floor() % N;
    let j = jolt(f);
    // the jolt: the body flares to an electric silhouette
    if let Some((ja, jk)) = j {
        let lift = [1.1, 0.6, -0.2][ja as usize] * jk;
        let rmp = [c[1], c[2], c[3], c[4], c[5], c[6], c[7]];
        let px = a_.pixels.as_deref().unwrap();
        let w = a_.w as usize;
        for y in 0..a_.h as usize {
            for x in 0..w {
                let col = px[y * w + x];
                if col != 0 {
                    p.px(a_.x + x as f64, a_.y + y as f64, rmp[clamp(js::round(0.4 + luma(col) * 6.0 + lift), 0.0, 6.0) as usize]);
                }
            }
        }
        p.glow(0.0, FLARE_GLOW[0], FLARE_GLOW[1], c[5], FLARE_GLOW[2] * jk * (1.0 - ja / 3.0));
    }
    // arcs
    let fi = js::i32(f);
    let r = rng!(seed, 7, fi >> 1);
    let n = arcs + if j.is_some() { 2.0 } else { r.int(0.0, 1.0) };
    let mut i = 0.0;
    while i < n {
        let a = r.pick(&e);
        let ang = r.range(0.0, TAU);
        let d = r.range(ARC_D[0], ARC_D[1]) * reach;
        let mut b = [a[0] + js::cos(ang) * d, a[1] + js::sin(ang) * d];
        for _ in 0..10 {
            let cc = r.pick(&e);
            if js::hypot(cc[0] - b[0], cc[1] - b[1]) < ARC_SNAP && js::hypot(cc[0] - a[0], cc[1] - a[1]) > 4.0 {
                b = cc;
            }
        }
        let k = (if fi & 1 != 0 { 0.75 } else { 0.95 }) * r.range(0.6, 1.0);
        let bolt = zigzag(&rng!(seed, 8, f, i), a[0], a[1], b[0], b[1], ARC_JAG, ARC_FORKS, 1.0, 0.0);
        crackle(p, &bolt, k, &c, 0.4, 1.0);
        // the edge catches the light where an arc touches it
        for &[x, y] in &e {
            if js::hypot(x - a[0], y - a[1]) < 3.5 || js::hypot(x - b[0], y - b[1]) < 3.0 {
                p.px(x - 0.5, y - 0.5, c[5]);
            }
        }
        i += 1.0;
    }
    // the feet ground out to the floor now and then
    if r.next() < (if j.is_some() { 0.9 } else { 0.35 }) * ground {
        let sg = r.sign();
        let x0 = sg * r.range(FEET_X[0], FEET_X[1]);
        let x1 = x0 + sg * r.range(FEET_STEP[0], FEET_STEP[1]);
        let bolt = zigzag(&rng!(seed, 9, f), x0, -1.5, x1, -0.5, FEET_JAG, FEET_FORKS, 1.0, 0.0);
        crackle(p, &bolt, 0.7, &c, 0.35, 1.0);
        p.glow(x0, -1.0, FEET_GLOW[0], c[5], FEET_GLOW[1]);
    }
    // sparks
    for [f0, k] in JOLTS {
        let age = (((t - f0 / FPS) % P) + P) % P;
        for i in 0..o.num("jolt_sparks") as usize {
            let q = rng!(seed, 21, f0, i);
            let life = q.range(JOLT_LIFE[0], JOLT_LIFE[1]);
            if age >= life {
                continue;
            }
            let [x0, y0] = e[(q.next() * e.len() as f64).floor() as usize];
            let ang = js::atan2(y0 + 19.0, x0) + q.range(-0.7, 0.7);
            let sp = q.range(JOLT_V[0], JOLT_V[1]) * k * speed;
            let [x, y, vx, vy] = flight(x0, y0, js::cos(ang) * sp, js::sin(ang) * sp - JOLT_LIFT, age, &FLOOR0);
            spark(p, x, y, vx, vy, 1.0 - age / life, &s);
        }
    }
    cycle(t, P, o.num("idle_sparks") as usize, seed + 3.0, |g: &Rng| g.range(IDLE_LIFE[0], IDLE_LIFE[1]), |age, life, q, _| {
        let [x0, y0] = e[(q.next() * e.len() as f64).floor() as usize];
        let ang = js::atan2(y0 + 19.0, x0) + q.range(-0.6, 0.6);
        let sp = q.range(IDLE_V[0], IDLE_V[1]) * speed;
        let [x, y, vx, vy] = flight(x0, y0, js::cos(ang) * sp, js::sin(ang) * sp - IDLE_LIFT, age, &FLOOR0);
        spark(p, x, y, vx, vy, 1.0 - age / life, &s);
    });
}
