use super::lib_::{shift, Cells, Grid};
use pixelfx::core::bounds::{halo_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Bat",
        desc: "A bat flaps in four snappy wing frames along a figure-eight, its body lifting on each downbeat, moonlight on its wing bones, red eyes glowing and glinting.",
        tags: &["critter", "bat", "night", "flying", "spooky", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{ "palette": ["#0c0912", "#1f1629", "#382645", "#5b3f66", "#866089", "#b88fb0", "#e8cfe0"], "eyes": ["#8a1020", "#ff3b30", "#ffb04a", "#fff0c0"], "flaps": 6, "sweep": 22, "bob": 7, "trail": 16, "dust": 9, "eyes_glow": 1, "dust_glow": 1, "seed": 1 }"##,
        controls: &[
            Control { key: "flaps", label: "Wingbeats", group: "Flight", help: "Wingbeats in one loop; more is a faster flutter.", kind: ControlKind::Count { min: 2, max: 12 } },
            Control { key: "sweep", label: "Flight width", group: "Flight", help: "How wide the figure-eight swings.", kind: ControlKind::Num { min: 0.0, max: 34.0, step: 1.0 } },
            Control { key: "bob", label: "Flight height", group: "Flight", help: "How far it rises and dips along the eight.", kind: ControlKind::Num { min: 0.0, max: 16.0, step: 0.5 } },
            Control { key: "trail", label: "Eye trail", group: "Eyes", help: "Length of the red light streak behind its eyes.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("eyes_glow", "Eyes"),
            Control { key: "dust", label: "Moon dust", group: "Air", help: "Specks of moonlit dust in the air.", kind: ControlKind::Count { min: 1, max: 30 } },
            Control::glow("dust_glow", "Air"),
            Control { key: "palette", label: "Fur palette", group: "Colour", help: "Fur and wing colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "eyes", label: "Eye colours", group: "Colour", help: "Eye colours, dim to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 2.4;
const CELLS: Cells = Cells::new(-24.0, -22.0, 48, 40);
fn grid() -> Grid {
    CELLS.grid()
}
// the eyes sit this far either side of the body; their trail is this wide
const EYE_X: f64 = 1.5;
const TRAIL_W: f64 = 2.6;
// the eyes' pixels and the glint round them (the most that can sit in one block of the halo's cells); the dust spreads
// +-DUST in x and y, sways and drifts a px/s in DUST_DRIFT over its life
const EYES_PX: f64 = 14.0;
const DUST: [f64; 2] = [50.0, 34.0];
const DUST_SWAY: f64 = 3.0;
const DUST_DRIFT: [f64; 2] = [-2.0, 3.0];

// the body wherever the flight takes it, the light the eyes throw, their trail and the dust
fn extent(o: &Opts) -> Extent {
    let (sw, bob) = (o.num("sweep"), o.num("bob"));
    // the echo on the downbeat sits a lift further than the body
    let echo = 2.0 * FRAMES[2].lift - FRAMES[1].lift;
    let (lo, hi) = FRAMES.iter().map(|f| f.lift).chain([echo]).fold((0.0f64, 0.0f64), |(a, b), l| (a.min(l), b.max(l)));
    let (x, y) = ([-js::round(sw), js::round(sw)], [js::round(-bob + lo), js::round(bob + hi)]);
    let mut e = sweep(CELLS.extent(), x, y);
    e = e.union(halo_reach(sweep(rect([6.0, 5.0], [5.5, 3.5]), x, y), EYES_PX, o.num("eyes_glow")));
    if o.num("trail") >= 2.0 {
        e = e.union(rect([-sw - EYE_X, sw + EYE_X], [-bob - 0.5, bob - 0.5]).grow(TRAIL_W + 0.5));
    }
    let drift = [DUST_DRIFT[0] * D, DUST_DRIFT[1] * D];
    let dust = rect([-DUST[0] - DUST_SWAY, DUST[0] + DUST_SWAY], [-DUST[1] + drift[0], DUST[1] + drift[1]]).grow(0.5);
    e.union(dust).union(halo_reach(dust, o.num("dust"), o.num("dust_glow")))
}
// the four wing frames for the right wing: arm angle and length, three fingers' angles and lengths, the lift
struct Frame {
    arm: f64,
    al: f64,
    f: [f64; 3],
    fl: [f64; 3],
    lift: f64,
}
const FRAMES: [Frame; 4] = [
    Frame { arm: -58.0, al: 8.0, f: [-112.0, -76.0, -38.0], fl: [9.0, 11.0, 9.0], lift: 1.0 },
    Frame { arm: -18.0, al: 9.0, f: [-40.0, -12.0, 16.0], fl: [10.0, 11.0, 9.0], lift: 0.0 },
    Frame { arm: 28.0, al: 8.0, f: [50.0, 72.0, 94.0], fl: [9.0, 10.0, 8.0], lift: -2.0 },
    Frame { arm: -42.0, al: 6.0, f: [-66.0, -38.0, -10.0], fl: [7.0, 8.0, 6.0], lift: -1.0 },
];
fn rad(d: f64) -> f64 {
    (d * PI) / 180.0
}

struct At {
    x: f64,
    y: f64,
}
// figure-eight flight, and which wing frame it's on
fn at(t: f64, sw: f64, bob: f64) -> At {
    let a = (t / D) * TAU;
    At { x: sw * js::sin(a), y: bob * js::sin(2.0 * a) }
}
fn frame_at(t: f64, flaps: f64) -> usize {
    ((wrap((t / D) * flaps, 1.0) * 4.0).floor() % 4.0) as usize
}

struct Wing {
    sh: [f64; 2],
    wr: [f64; 2],
    tips: [[f64; 2]; 3],
    poly: Vec<[f64; 2]>,
}
fn wing_pts(f: &Frame, s: f64) -> Wing {
    let sh = [s * 2.5, -2.0];
    let ar = rad(f.arm);
    let wr = [sh[0] + s * js::cos(ar) * f.al, sh[1] + js::sin(ar) * f.al];
    let tips: [[f64; 2]; 3] = std::array::from_fn(|i| {
        let d = f.f[i];
        [wr[0] + s * js::cos(rad(d)) * f.fl[i], wr[1] + js::sin(rad(d)) * f.fl[i]]
    });
    let pull = |a: [f64; 2], b: [f64; 2], k: f64| [lerp((a[0] + b[0]) / 2.0, wr[0], k), lerp((a[1] + b[1]) / 2.0, wr[1], k)];
    let hip = [s * 2.0, 3.5];
    let poly = vec![sh, wr, tips[0], pull(tips[0], tips[1], 0.22), tips[1], pull(tips[1], tips[2], 0.22), tips[2], pull(tips[2], hip, 0.38), hip];
    Wing { sh, wr, tips, poly }
}

fn bat(g: &mut Grid, c: &[u32], e: &[u32], f: &Frame) {
    g.clear();
    // wings: a membrane, darker near the body, lit along the leading edge; finger bones over it
    for s in [-1.0, 1.0] {
        let w = wing_pts(f, s);
        let lead = |x: f64, y: f64| {
            let [ax, ay] = w.wr;
            let [bx, by] = w.tips[0];
            let dx = bx - ax;
            let dy = by - ay;
            let h = js::hypot(dx, dy);
            let l = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
            (((x - ax) * dy - (y - ay) * dx) / l).abs()
        };
        g.poly(
            &w.poly,
            |x: f64, y: f64| {
                let near = js::hypot(x - w.sh[0], y - w.sh[1]);
                if lead(x, y) < 1.2 && f.arm < 20.0 {
                    return c[3];
                }
                if near < 4.5 {
                    c[1]
                } else {
                    c[2]
                }
            },
            1.0,
        );
        g.line(w.sh[0], w.sh[1], w.wr[0], w.wr[1], c[4], 1.0);
        for tip in w.tips {
            g.line(w.wr[0], w.wr[1], tip[0], tip[1], |u: f64| if u < 0.6 { c[4] } else { c[3] }, 1.0);
        }
        g.set(w.wr[0], w.wr[1] - 1.0, c[5], 1.0, 0.0);
    }
    // the body: fur lit top-left, a paler belly, big ears with pink insides
    g.ellipse(
        0.0,
        0.5,
        3.8,
        4.8,
        |nx: f64, ny: f64| {
            if nx * -0.6 + ny * -0.8 > 0.45 {
                c[4]
            } else if nx * 0.6 + ny * 0.8 > 0.55 {
                c[2]
            } else if ny > 0.1 && nx.abs() < 0.5 {
                c[4]
            } else {
                c[3]
            }
        },
        1.0,
    );
    for s in [-1.0, 1.0] {
        g.poly(&[[s * 0.6, -3.5], [s * 3.6, -9.5], [s * 3.8, -3.0]], if s < 0.0 { c[4] } else { c[3] }, 1.0);
        g.line(s * 2.6, -4.0, s * 3.2, -7.5, c[5], 1.0);
    }
    // eyes, a snout, two fangs, tucked feet
    g.set(-2.0, -1.0, e[1], 1.0, 0.0);
    g.set(1.0, -1.0, e[1], 1.0, 0.0);
    g.set(-1.0, 0.0, c[1], 1.0, 0.0);
    g.set(0.0, 0.0, c[1], 1.0, 0.0);
    g.set(-1.0, 1.0, c[6], 1.0, 0.0);
    g.set(0.0, 1.0, c[6], 1.0, 0.0);
    g.set(-2.0, 5.0, c[3], 1.0, 0.0);
    g.set(1.0, 5.0, c[3], 1.0, 0.0);
    g.outline(c[0], 1.0);
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let e = fit(&o.ramp("eyes"), 4);
    let (sw, bob, flaps, trail, gl) = (o.num("sweep"), o.num("bob"), o.num("flaps"), o.num("trail"), o.num("eyes_glow"));
    let dg = o.num("dust_glow");
    let s = at(t, sw, bob);
    let fi = frame_at(t, flaps);
    let f = &FRAMES[fi];
    let x = js::round(s.x);
    let y = js::round(s.y + f.lift);
    // its glowing eyes leave a fading streak of red light along its flight
    for k in 2..=trail as i64 {
        let k = k as f64;
        let a = at(t - (k - 1.0) * 0.022, sw, bob);
        let b2 = at(t - k * 0.022, sw, bob);
        let u = 1.0 - k / (trail + 1.0);
        for ex in [-EYE_X, EYE_X] {
            p.glow_line(a.x + ex, a.y - 0.5, b2.x + ex, b2.y - 0.5, TRAIL_W, e[1], 0.16 * u * gl);
        }
    }
    p.on(Layer::Front);
    // moonlit dust drifting in the night air
    cycle(t, D, o.num("dust") as usize, seed * 11.0 + 1.0, D, |age, l, r, _| {
        let x = r.range(-DUST[0], DUST[0]) + js::sin(age * 1.1 + r.next() * 6.0) * DUST_SWAY;
        let y = r.range(-DUST[1], DUST[1]) + age * r.range(DUST_DRIFT[0], DUST_DRIFT[1]);
        let tw = js::sin(age * 2.6 + r.next() * 6.0);
        let a = js::min_n(&[1.0, age * 2.0, (l - age) * 2.0]) * (0.4 + 0.5 * tw);
        p.glowing(if tw > 0.5 { dg } else { 0.0 }, |p| p.dot(x, y, if tw > 0.7 { c[6] } else { c[5] }, a));
    });
    p.on(Layer::Base);
    let mut g = grid();
    // on the downbeat the wings leave a see-through echo of where they just were
    if fi == 2 {
        bat(&mut g, &c, &e, &FRAMES[1]);
        g.recolor(|_, _, col, _, _| mix(col, c[4], 0.35));
        g.a.fill(0.35);
        g.draw(p, 1.0, x, y - FRAMES[1].lift + f.lift);
    }
    bat(&mut g, &c, &e, f);
    g.draw(p, 1.0, x, y);
    // moonlight catches the top of the head and wings
    p.glow(x - 3.0, y - 6.0, 10.0, c[5], 0.12);
    // the eyes glow, and glint now and then
    p.glowing(gl, |p| {
        p.dot(x - 2.0, y - 1.0, e[1], 1.0);
        p.dot(x + 1.0, y - 1.0, e[1], 1.0);
        for g0 in [0.3, 1.5] {
            let k = (wrap(t - g0, D)) / 0.24;
            if k < 1.0 {
                sparkle(p, x - 2.0, y - 1.0, 1.0 + 2.5 * js::sin(PI * k), e[3], e[2], 0.0);
            }
        }
    });
}
