//! The layered ball, its tapering wake and the zap to the floor with stars where it lands follow Sprite Fusion's
//! open-source energy orb and bolt (https://www.spritefusion.com/pixel-art-vfx/energy),
//! MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, flight, spark, stroke, zigzag, StrokeOpts, FLOOR0};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ball lightning",
        desc: "A crackling ball of plasma drifts on a wandering loop, spitting arcs off its skin and leaving a wake of fading motes, and zaps the floor when it dips low.",
        tags: &["lightning", "electric", "plasma", "orb", "wisp", "ambient", "loop"],
        size: [136.0, 104.0],
        origin: [68.0, 92.0],
        duration: 4.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "size": 5.2, "roam": 38, "wake": 14, "motes": 40, "arcs": 2, "arc_len": 1, "glow": 0.3, "floor_sparks": 14, "seed": 9 }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        controls: &[
            Control { key: "size", label: "Ball size", group: "Ball", help: "Radius of the plasma ball.", kind: ControlKind::Num { min: 3.0, max: 9.0, step: 0.2 } },
            Control { key: "glow", label: "Ball glow", group: "Ball", help: "Strength of the glow round the ball.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "roam", label: "Roaming width", group: "Ball", help: "How far the ball wanders from side to side.", kind: ControlKind::Num { min: 15.0, max: 48.0, step: 1.0 } },
            Control { key: "arcs", label: "Skin arcs", group: "Arcs", help: "Arcs of lightning spat off the ball's skin.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "arc_len", label: "Arc length", group: "Arcs", help: "How long the skin arcs are.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control { key: "wake", label: "Wake length", group: "Wake", help: "Length of the tapering wake behind the ball.", kind: ControlKind::Count { min: 4, max: 24 } },
            Control { key: "motes", label: "Wake motes", group: "Wake", help: "Fading motes left in the ball's wake.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "floor_sparks", label: "Floor sparks", group: "Zap", help: "Sparks thrown up where the ball zaps the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

// Front holds only the floor sparks; with none it goes unused
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("floor_sparks") > 0.0 {
        &[Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Base, Layer::Light]
    }
}

const FPS: f64 = 30.0;
const N: f64 = 120.0;
const P: f64 = 4.0;
const ZAP: f64 = 62.0;
// where the ball is: a closed, wandering path that dips toward the floor once a loop
fn at(t: f64, w: f64) -> [f64; 2] {
    let a = (t / P) * TAU;
    [w * js::sin(a) + 9.0 * js::sin(2.0 * a + 1.0), -42.0 + 13.0 * js::sin(2.0 * a + 0.4) + 6.0 * js::sin(3.0 * a + 0.5)]
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.ramp("sparks");
    let seed = o.num("seed");
    let (roam, size, wake_n, arcs, arc_len, glow) = (o.num("roam"), o.num("size"), o.num("wake") as i32, o.num("arcs"), o.num("arc_len"), o.num("glow"));
    let f = (t * FPS + 1e-6).floor() % N;
    let r = rng!(seed, 1, f);
    let [x, y] = at(t, roam);
    // light under the ball on the floor, stronger as it comes low
    p.glow(x, -2.0, 30.0, c[3], 0.12 + 0.3 * clamp01((y + 60.0) / 40.0));
    // the wake
    let mut i = wake_n;
    while i >= 1 {
        let fi = i as f64;
        let [wx, wy] = at(t - fi * 0.034, roam);
        let u = fi / wake_n as f64;
        let rr = 3.0 * (1.0 - u) + 0.3;
        if !(u > 0.6 && (fi + f) % 2.0 != 0.0) {
            p.circle(wx, wy, rr + 0.8, if u < 0.35 { c[3] } else { c[2] }, 1.0);
            p.circle(wx, wy, rr, if u < 0.35 { c[6] } else if u < 0.7 { c[5] } else { c[4] }, 1.0);
            p.glow(wx, wy, 7.0 * (1.0 - u) + 3.0, c[4], 0.25 * (1.0 - u));
        }
        i -= 1;
    }
    cycle(t, P, o.num("motes") as usize, seed + 5.0, |g: &Rng| g.range(0.5, 1.0), |age, life, q, _| {
        let born = t - age;
        let [bx, by] = at(born, roam);
        let k = 1.0 - age / life;
        let a = q.range(0.0, TAU);
        let sp = q.range(4.0, 14.0);
        let mx = bx + js::cos(a) * sp * age + q.range(-3.0, 3.0);
        let my = by + js::sin(a) * sp * age + 6.0 * age + q.range(-3.0, 3.0);
        if k > 0.25 || f % 2.0 != 0.0 {
            p.px(mx, my, if k > 0.6 { c[6] } else if k > 0.3 { c[4] } else { c[3] });
        }
        p.glow(mx, my, 3.0, c[4], 0.3 * k);
    });
    // the ball
    let r0 = size + 0.6 * js::sin(t * 9.0) + 0.4 * r.range(-1.0, 1.0);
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
        let l = r.range(1.5, 4.0);
        p.line(
            x + js::cos(a) * (r0 + 1.0),
            y + js::sin(a) * (r0 + 1.0),
            x + js::cos(a) * (r0 + 1.0 + l),
            y + js::sin(a) * (r0 + 1.0 + l),
            if i % 2 != 0 { c[5] } else { c[4] },
            1.0,
        );
    }
    p.glow(x, y, 30.0, c[4], glow);
    p.glow(x, y, 9.0, c[6], 0.1);
    // arcs spat off its skin, re-struck every frame (the bound draws from r on every check)
    let mut i = 0.0;
    loop {
        let lim = arcs + if r.next() < 0.4 { 1.0 } else { 0.0 };
        if i >= lim {
            break;
        }
        let a = r.range(0.0, TAU);
        let l = r.range(5.0, 11.0) * arc_len;
        let x0 = x + js::cos(a) * (r0 + 1.0);
        let y0 = y + js::sin(a) * (r0 + 1.0);
        let b = a + r.range(-0.7, 0.7);
        let bolt = zigzag(&r, x0, y0, x0 + js::cos(b) * l, y0 + js::sin(b) * l, 0.4, 0.3, 1.0, 0.0);
        let k = r.range(0.4, 0.7);
        crackle(p, &bolt, k, &c, 0.25, 1.0);
        i += 1.0;
    }
    // once a loop, low over the floor, it zaps down
    let za = f - ZAP;
    let [zx, _] = at(ZAP / FPS, roam);
    let gx = zx + rng!(seed, 3).range(-10.0, 10.0);
    if (0.0..4.0).contains(&za) {
        let k = [1.0, 0.6, 0.9, 0.4][za as usize];
        let bolt = zigzag(&rng!(seed, 4, f), x, y + r0, gx, 0.0, 0.28, 0.4, 1.0, 0.0);
        stroke(p, &bolt, k, &c, 0.7, &StrokeOpts { hero: za == 0.0, ..StrokeOpts::default() });
        p.circle(gx, -1.0, 2.5 * k + 1.0, c[5], 1.0);
        p.px(gx, -1.0, WHITE);
        p.glow(gx, -4.0, 34.0, c[4], 0.6 * k);
    }
    let sa = (((t - ZAP / FPS) % P) + P) % P;
    for j in 0..o.num("floor_sparks") as usize {
        let q = rng!(seed, 7, j);
        let life = q.range(0.25, 0.55);
        if sa >= life {
            continue;
        }
        let a = -PI / 2.0 + q.range(-1.3, 1.3);
        let sp = q.range(50.0, 170.0);
        let [sx, sy, vx, vy] = flight(gx, -1.0, js::cos(a) * sp, js::sin(a) * sp, sa, &FLOOR0);
        spark(p, sx, sy, vx, vy, 1.0 - sa / life, &s);
    }
}
