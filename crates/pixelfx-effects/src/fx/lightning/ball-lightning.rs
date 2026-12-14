//! The layered ball, its tapering wake and the zap to the floor with stars where it lands follow Sprite Fusion's
//! open-source energy orb and bolt (https://www.spritefusion.com/pixel-art-vfx/energy),
//! MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, flight, flight_reach, spark, stroke, stroke_margin, zigzag, zigzag_fan, zigzag_reach, StrokeOpts, CRACKLE_MARGIN, FLOOR0, SPARK_TRAIL};
use pixelfx::core::bounds::{glow_reach, halo_reach, reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ball lightning",
        desc: "A crackling ball of plasma drifts on a wandering loop, spitting arcs off its skin and leaving a wake of fading motes, and zaps the floor when it dips low.",
        tags: &["lightning", "electric", "plasma", "orb", "wisp", "ambient", "loop"],
        canvas: reach!(extent),
        duration: 4.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "size": 5.2, "roam": 38, "wake": 14, "motes": 40, "arcs": 2, "arc_len": 1, "ball_glow": 1, "arcs_glow": 1, "wake_glow": 1, "zap_glow": 1, "floor_sparks": 14, "seed": 9 }"##,
        controls: &[
            Control { key: "size", label: "Ball size", group: "Ball", help: "Radius of the plasma ball.", kind: ControlKind::Num { min: 3.0, max: 9.0, step: 0.2 } },
            Control { key: "roam", label: "Roaming width", group: "Ball", help: "How far the ball wanders from side to side.", kind: ControlKind::Num { min: 15.0, max: 48.0, step: 1.0 } },
            Control::glow("ball_glow", "Ball"),
            Control { key: "arcs", label: "Skin arcs", group: "Arcs", help: "Arcs of lightning spat off the ball's skin.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "arc_len", label: "Arc length", group: "Arcs", help: "How long the skin arcs are.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control::glow("arcs_glow", "Arcs"),
            Control { key: "wake", label: "Wake length", group: "Wake", help: "Length of the tapering wake behind the ball.", kind: ControlKind::Count { min: 4, max: 24 } },
            Control { key: "motes", label: "Wake motes", group: "Wake", help: "Fading motes left in the ball's wake.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control::glow("wake_glow", "Wake"),
            Control { key: "floor_sparks", label: "Floor sparks", group: "Zap", help: "Sparks thrown up where the ball zaps the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("zap_glow", "Zap"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const FPS: f64 = 30.0;
const N: f64 = 120.0;
const P: f64 = 4.0;
const ZAP: f64 = 62.0;
// the path: sideways swing (times roam) and its second harmonic, height and its two swings
const PATH_X2: f64 = 9.0;
const PATH_Y: [f64; 3] = [-42.0, 13.0, 6.0];
// where the ball is: a closed, wandering path that dips toward the floor once a loop
fn at(t: f64, w: f64) -> [f64; 2] {
    let a = (t / P) * TAU;
    [w * js::sin(a) + PATH_X2 * js::sin(2.0 * a + 1.0), PATH_Y[0] + PATH_Y[1] * js::sin(2.0 * a + 0.4) + PATH_Y[2] * js::sin(3.0 * a + 0.5)]
}
// the ball wobbles by this much (a sine and a jitter); rays leave its skin this long
const WOBBLE: [f64; 2] = [0.6, 0.4];
const RAY_L: [f64; 2] = [1.5, 4.0];
// the light on the floor under the ball (no drawn source: it stays a raw glow)
const FLOOR_GLOW: f64 = 30.0;
// the pixels each group can put inside one block of the halo's cells: the ball and its rays, a skin arc (times the
// arcs), the wake's dots (plus a mote each), the zap's bolt and landing (plus ten a floor spark)
const BALL_PX: f64 = 160.0;
const ARC_PX: f64 = 40.0;
const WAKE_PX: f64 = 100.0;
const ZAP_PX: f64 = 300.0;
const SPARK_PX: f64 = 10.0;
// the wake: the biggest dot
const WAKE_R: f64 = 3.0;
// wake motes: speed, how far they sink and their jitter
const MOTE_SP: [f64; 2] = [4.0, 14.0];
const MOTE_FALL: f64 = 6.0;
const MOTE_JIT: f64 = 3.0;
// skin arcs: length (times the option), how they stray and fork, how far they turn off the radius
const ARC_L: [f64; 2] = [5.0, 11.0];
const ARC_JAG: f64 = 0.4;
const ARC_FORKS: f64 = 0.3;
const ARC_TURN: f64 = 0.7;
// the zap: how far it lands from where the ball was, how it strays, the ball where it lands
const ZAP_JIT: f64 = 10.0;
const ZAP_JAG: f64 = 0.28;
const ZAP_FORKS: f64 = 0.4;
const ZAP_BALL: f64 = 2.5;
// floor sparks: life, spread round up, speed
const SPARK_LIFE: [f64; 2] = [0.25, 0.55];
const SPARK_SPREAD: f64 = 1.3;
const SPARK_V: [f64; 2] = [50.0, 170.0];

// the ball's path with everything it carries, the zap and the sparks
fn extent(o: &Opts) -> Extent {
    let (roam, size, arc_len) = (o.num("roam"), o.num("size"), o.num("arc_len"));
    let (ball_k, arcs_k, wake_k, zap_k) = (o.num("ball_glow"), o.num("arcs_glow"), o.num("wake_glow"), o.num("zap_glow"));
    let r0 = size + WOBBLE[0] + WOBBLE[1];
    // what hangs off the ball, from its centre: the ball and its rays, and the skin arcs
    let skin = r0 + 1.0;
    let mut b = halo_reach(reach(0.0, 0.0, skin + RAY_L[1]), BALL_PX, ball_k);
    if o.num("arcs") >= 1.0 {
        let fan = zigzag_fan([-PI, PI], ARC_L[1] * arc_len, ARC_JAG, true, 0.0).grow(CRACKLE_MARGIN);
        for [dx, dy] in [[-skin, -skin], [-skin, skin], [skin, -skin], [skin, skin]] {
            b = b.union(halo_reach(fan.translate(dx, dy), ARC_PX * (o.num("arcs") + 1.0), arcs_k));
        }
    }
    // the wake and the motes lie behind it on the same path
    let motes = o.num("motes");
    let mut wake = reach(0.0, 0.0, WAKE_R + 0.8);
    if motes >= 1.0 {
        let far = MOTE_SP[1] + MOTE_JIT + 0.5;
        wake = wake.union(Extent::new(far, far, far, far + MOTE_FALL));
    }
    b = b.union(halo_reach(wake, WAKE_PX + motes, wake_k));
    // the centre swings over this box
    let (cx, cy) = (roam + PATH_X2, [PATH_Y[0] - PATH_Y[1] - PATH_Y[2], PATH_Y[0] + PATH_Y[1] + PATH_Y[2]]);
    let mut e = Extent::ZERO;
    for x in [-cx, cx] {
        for y in cy {
            e = e.union(b.translate(x, y)).union(glow_reach(x, -2.0, FLOOR_GLOW, (0.12 + 0.3) * ball_k));
        }
    }
    // the zap leaves the ball over four frames and lands within `ZAP_JIT` of where the loop's ball is at frame `ZAP`
    let a = at(ZAP / FPS, roam);
    let gx = [a[0] - ZAP_JIT, a[0] + ZAP_JIT];
    let mut zap = Extent::ZERO;
    for i in 0..=8 {
        let [x, y] = at((ZAP + i as f64 / 2.0) / FPS, roam);
        for g in gx {
            zap = zap.union(zigzag_reach(x, y + r0, g, 0.0, ZAP_JAG, true, 0.0).grow(stroke_margin(0.7, 0.0)));
        }
    }
    for g in gx {
        zap = zap.union(reach(g, -1.0, ZAP_BALL + 1.0));
    }
    if o.num("floor_sparks") >= 1.0 {
        let from = Fly::at(0.0, -1.0, SPARK_LIFE[1]).x(gx[0], gx[1]);
        zap = zap.union(flight_reach(&from.polar([-PI / 2.0 - SPARK_SPREAD, -PI / 2.0 + SPARK_SPREAD], SPARK_V), &FLOOR0).grow(SPARK_TRAIL));
    }
    e.union(halo_reach(zap, ZAP_PX + SPARK_PX * o.num("floor_sparks"), zap_k))
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.ramp("sparks");
    let seed = o.num("seed");
    let (roam, size, wake_n, arcs, arc_len, glow) = (o.num("roam"), o.num("size"), o.num("wake") as i32, o.num("arcs"), o.num("arc_len"), o.num("ball_glow"));
    let (arcs_glow, wake_glow, zap_glow) = (o.num("arcs_glow"), o.num("wake_glow"), o.num("zap_glow"));
    let f = (t * FPS + 1e-6).floor() % N;
    let r = rng!(seed, 1, f);
    let [x, y] = at(t, roam);
    // light under the ball on the floor, stronger as it comes low
    p.glow(x, -2.0, FLOOR_GLOW, c[3], (0.12 + 0.3 * clamp01((y + 60.0) / 40.0)) * glow);
    // the wake
    p.glowing(wake_glow, |p| {
    let mut i = wake_n;
    while i >= 1 {
        let fi = i as f64;
        let [wx, wy] = at(t - fi * 0.034, roam);
        let u = fi / wake_n as f64;
        let rr = WAKE_R * (1.0 - u) + 0.3;
        if !(u > 0.6 && (fi + f) % 2.0 != 0.0) {
            p.circle(wx, wy, rr + 0.8, if u < 0.35 { c[3] } else { c[2] }, 1.0);
            p.circle(wx, wy, rr, if u < 0.35 { c[6] } else if u < 0.7 { c[5] } else { c[4] }, 1.0);
        }
        i -= 1;
    }
    cycle(t, P, o.num("motes") as usize, seed + 5.0, |g: &Rng| g.range(0.5, 1.0), |age, life, q, _| {
        let born = t - age;
        let [bx, by] = at(born, roam);
        let k = 1.0 - age / life;
        let a = q.range(0.0, TAU);
        let sp = q.range(MOTE_SP[0], MOTE_SP[1]);
        let mx = bx + js::cos(a) * sp * age + q.range(-MOTE_JIT, MOTE_JIT);
        let my = by + js::sin(a) * sp * age + MOTE_FALL * age + q.range(-MOTE_JIT, MOTE_JIT);
        if k > 0.25 || f % 2.0 != 0.0 {
            p.px(mx, my, if k > 0.6 { c[6] } else if k > 0.3 { c[4] } else { c[3] });
        }
    });
    });
    // the ball
    let r0 = size + WOBBLE[0] * js::sin(t * 9.0) + WOBBLE[1] * r.range(-1.0, 1.0);
    p.glowing(glow, |p| {
    p.circle(x, y, r0 + 1.3, c[2], 1.0);
    p.circle(x, y, r0, c[4], 1.0);
    p.circle(x - 0.4, y - 0.4, r0 * 0.72, c[5], 1.0);
    for i in 0..3 {
        let fi = i as f64;
        let a = t * (5.0 + fi * 2.3) + fi * 2.1;
        let d = r0 * 0.6;
        p.circle(x + js::cos(a) * d, y + js::sin(a) * d * 0.8, 1.2, if i != 0 { c[6] } else { WHITE }, 1.0);
    }
    p.circle(x - 0.6, y - 0.6, r0 * 0.32, WHITE, 1.0);
    for i in 0..8 {
        if r.next() < 0.35 {
            continue;
        }
        let a = (i as f64 / 8.0) * TAU + t * 2.0 + r.range(-0.2, 0.2);
        let l = r.range(RAY_L[0], RAY_L[1]);
        p.line(
            x + js::cos(a) * (r0 + 1.0),
            y + js::sin(a) * (r0 + 1.0),
            x + js::cos(a) * (r0 + 1.0 + l),
            y + js::sin(a) * (r0 + 1.0 + l),
            if i % 2 != 0 { c[5] } else { c[4] },
            1.0,
        );
    }
    });
    // arcs spat off its skin, re-struck every frame (the bound draws from r on every check)
    p.glowing(arcs_glow, |p| {
    let mut i = 0.0;
    loop {
        let lim = arcs + if r.next() < 0.4 { 1.0 } else { 0.0 };
        if i >= lim {
            break;
        }
        let a = r.range(0.0, TAU);
        let l = r.range(ARC_L[0], ARC_L[1]) * arc_len;
        let x0 = x + js::cos(a) * (r0 + 1.0);
        let y0 = y + js::sin(a) * (r0 + 1.0);
        let b = a + r.range(-ARC_TURN, ARC_TURN);
        let bolt = zigzag(&r, x0, y0, x0 + js::cos(b) * l, y0 + js::sin(b) * l, ARC_JAG, ARC_FORKS, 1.0, 0.0);
        let k = r.range(0.4, 0.7);
        crackle(p, &bolt, k, &c, 1.0);
        i += 1.0;
    }
    });
    // once a loop, low over the floor, it zaps down
    let za = f - ZAP;
    let [zx, _] = at(ZAP / FPS, roam);
    let gx = zx + rng!(seed, 3).range(-ZAP_JIT, ZAP_JIT);
    if (0.0..4.0).contains(&za) {
        let k = [1.0, 0.6, 0.9, 0.4][za as usize];
        let bolt = zigzag(&rng!(seed, 4, f), x, y + r0, gx, 0.0, ZAP_JAG, ZAP_FORKS, 1.0, 0.0);
        p.glowing(zap_glow * k, |p| {
            stroke(p, &bolt, k, &c, 0.7, &StrokeOpts { hero: za == 0.0, ..StrokeOpts::default() });
            p.circle(gx, -1.0, ZAP_BALL * k + 1.0, c[5], 1.0);
            p.px(gx, -1.0, WHITE);
        });
    }
    let sa = (((t - ZAP / FPS) % P) + P) % P;
    for j in 0..o.num("floor_sparks") as usize {
        let q = rng!(seed, 7, j);
        let life = q.range(SPARK_LIFE[0], SPARK_LIFE[1]);
        if sa >= life {
            continue;
        }
        let a = -PI / 2.0 + q.range(-SPARK_SPREAD, SPARK_SPREAD);
        let sp = q.range(SPARK_V[0], SPARK_V[1]);
        let [sx, sy, vx, vy] = flight(gx, -1.0, js::cos(a) * sp, js::sin(a) * sp, sa, &FLOOR0);
        p.glowing(zap_glow, |p| spark(p, sx, sy, vx, vy, 1.0 - sa / life, &s));
    }
}
