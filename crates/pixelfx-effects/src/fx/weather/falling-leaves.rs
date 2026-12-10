// The falling leaf (a pendulum swing that speeds through the bottom of each arc, a tilt that follows it, a flip
// by squashing across, a rest on the ground, a litter of fallen leaves) is adapted from Sprite Fusion's
// open-source falling leaves (https://www.spritefusion.com/pixel-art-vfx/falling-leaves), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{clip, rows, trips, Clip};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Falling leaves",
        desc: "Autumn leaves swing down through the air, tilting and flipping to show their pale backs, ride a gust, land flat in the litter and fade.",
        tags: &["weather", "leaves", "autumn", "fall", "wind", "nature", "ambient", "loop"],
        size: [320.0, 180.0],
        origin: [160.0, 170.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#4a1d0c", "#8a3a14", "#c8621e", "#f0982e", "#ffcf72", "#fff0c4"],
            "reds": ["#40101a", "#7c1c22", "#b8302a", "#e85a3c", "#ff9a72", "#ffd8c4"],
            "golds": ["#3e300c", "#7a5c14", "#b8901e", "#e8c23a", "#fff09a", "#fffbe0"],
            "leaves": 62,
            "litter": 64,
            "size": 1,
            "swing": 1,
            "breeze": 1,
            "dusk": 1,
            "seed": 8
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        steps: &[("size", Step::Num(0.05)), ("swing", Step::Num(0.05)), ("breeze", Step::Num(0.05)), ("dusk", Step::Num(0.05))],
        controls: &[
            Control { key: "leaves", label: "Falling leaves", group: "Leaves", help: "How many leaves are in the air.", kind: ControlKind::Count { min: 0, max: 160 } },
            Control { key: "size", label: "Leaf size", group: "Leaves", help: "How big each leaf is.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control { key: "swing", label: "Swing", group: "Leaves", help: "How wide the leaves swing from side to side.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "litter", label: "Leaf litter", group: "Ground", help: "Fallen leaves lying on the ground.", kind: ControlKind::Count { min: 0, max: 160 } },
            Control { key: "breeze", label: "Gust", group: "Wind", help: "How hard the gust pushes the leaves sideways.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "dusk", label: "Dusk haze", group: "Sky", help: "How strongly the warm dusk haze tints the sky.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Orange leaves", group: "Colour", help: "Ramp of the orange leaves.", kind: ControlKind::Palette },
            Control { key: "reds", label: "Red leaves", group: "Colour", help: "Ramp of the red leaves.", kind: ControlKind::Palette },
            Control { key: "golds", label: "Gold leaves", group: "Colour", help: "Ramp of the golden leaves.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 10.0;
const FLOOR: f64 = 1.0;
fn gust(t: f64, br: f64) -> f64 {
    16.0 * br * js::sin((TAU * t) / D - 1.2) + 5.0 * br * js::sin((TAU * 3.0 * t) / D)
}
// ∫|cos| from the start of a swing: speeds up through the bottom of each arc, so the drop does too
fn hc(th: f64) -> f64 {
    let k = ((th + PI / 2.0) / PI).floor();
    2.0 * k + 1.0 + js::sin(th - k * PI)
}

// a leaf's outline in its own frame: u along it (-1 stem .. 1 tip), v across; 0 inside, > 1 outside
fn shape_at(shape: usize, u: f64, v: f64) -> f64 {
    match shape {
        // a beech: a long oval, pointed tip
        0 => {
            if u.abs() >= 1.0 {
                9.0
            } else {
                (v * v) / (0.36 * (1.0 - u * u) * (1.15 - 0.3 * u))
            }
        }
        // a maple: five lobes
        1 => {
            let r = js::hypot(u, v * 1.1);
            let a = js::atan2(v, u);
            r / (0.62 + 0.38 * js::pow(js::cos(2.5 * a).abs(), 1.5))
        }
        // a willow: long and thin
        _ => {
            if u.abs() >= 1.0 {
                9.0
            } else {
                (v * v) / (0.16 * (1.0 - u * u))
            }
        }
    }
}

fn ramps(o: &Opts) -> [Vec<u32>; 3] {
    [fit(&o.ramp("palette"), 6), fit(&o.ramp("reds"), 6), fit(&o.ramp("golds"), 6)]
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let r3 = ramps(o);
    let c = &r3[0];
    let dusk = o.num("dusk");
    // a faint dusk haze, warmer low down, that keeps the sky's stars out of the leaves' way
    let top = hex("#0e0a12");
    let low = mix(hex("#140c14"), c[0], 0.3);
    p.on(Layer::Front);
    rows(p, &EFFECT.meta, -170.0, 9.0, |y, r| {
        let k = (y + 170.0) / 180.0;
        let cc = mix(top, low, k * k);
        r.c.fill(cc);
        r.a.fill(((0.32 + 0.1 * k) * dusk) as f32);
        r.b.fill(1);
    });
    let mut q = clip(p, &EFFECT.meta);
    q.p.on(Layer::Back);
    litter(&mut q, s, &r3, o.num("litter") as usize);
    q.p.on(Layer::Base);
    leaves(&mut q, t, s, &r3, false, o);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let mut q = clip(p, &EFFECT.meta);
    leaves(&mut q, t, o.num("seed"), &ramps(o), true, o);
}

fn leaves(q: &mut Clip, t: f64, s: f64, r3: &[Vec<u32>; 3], front: bool, o: &Opts) {
    let (br, sz, sw) = (o.num("breeze"), o.num("size"), o.num("swing"));
    trips(t, D, o.num("leaves") as usize, s * 19.0, 2.0, 3.0, |u, k, m, i| {
        let j = wrap(k, m);
        let r = |n: f64| rand!(s * 19.0, i, j, n);
        let near = r(1.0) < 0.35;
        if near != front {
            return;
        }
        let dur = D / m;
        let air = 0.72;
        let tf = dur * air;
        let a = js::min(u * dur, tf);
        let rest = u * dur - tf;
        let w = 1.7 + r(2.0) * 1.2;
        let ph0 = r(3.0) * TAU;
        let amp = ((if near { 14.0 } else { 8.0 }) + r(4.0) * 10.0) * sw;
        let x0 = -180.0 + r(5.0) * 340.0;
        let y0 = -186.0;
        // the drop speed that lands it on the floor just as its time in the air runs out
        let path = |aa: f64| 0.45 * aa + (0.9 * (hc(w * aa + ph0) - hc(ph0))) / w;
        let vy = (FLOOR - y0) / path(tf);
        let born = t - u * dur;
        let x_at = |aa: f64| x0 + 7.0 * aa + js::sin(w * aa + ph0) * amp + (gust(born + aa, br) - gust(born, br)) * (if near { 1.0 } else { 0.7 });
        let size = ((if near { 5.8 } else { 4.2 }) + r(6.0) * 1.6) * sz;
        let shape = (r(7.0) * 3.0).floor() as usize;
        let col = &r3[(r(8.0) * 3.0).floor() as usize];
        if rest > 0.0 {
            // lying flat in the litter, fading
            let fade = 1.0 - rest / (dur - tf);
            leaf(q, x_at(tf), FLOOR - 1.0, size, (r(9.0) - 0.5) * 0.5, 0.42, shape, col, fade);
            return;
        }
        let x = x_at(a);
        let y = y0 + vy * path(a);
        let tilt = js::cos(w * a + ph0) * 0.75 + (if near { 0.0 } else { 0.3 });
        let flip = js::cos(r(10.0) * TAU + a * (if r(11.0) < 0.3 { 5.0 } else { 1.2 }));
        leaf(q, x, y, size, tilt, flip, shape, col, 1.0);
        // a leaf turned full face to the light catches it for a moment
        if flip > 0.86 {
            let kk = (flip - 0.86) / 0.14;
            let hx = x - js::cos(tilt) * size * 0.3;
            let hy = y - js::sin(tilt) * size * 0.3 - 1.0;
            q.px(hx, hy, col[5]);
            q.glow(hx, hy, 5.0 + size * 0.5, col[4], 0.22 * kk);
        }
    });
}

// a leaf, ready to shade: squashed across by `flip` (the sign says which face shows), tilted, outlined, a midrib
// down the middle, the face lit on one side; the back face is paler and duller
struct Leaf {
    x: f64,
    y: f64,
    fs: f64,
    c: f64,
    s: f64,
    l: f64,
    wd: f64,
    ext: f64,
    shape: usize,
    face: [u32; 3],
    rim: u32,
    vein: u32,
    a: f64,
}
impl Leaf {
    #[allow(clippy::too_many_arguments)]
    fn new(x: f64, y: f64, size: f64, ang: f64, flip: f64, shape: usize, col: &[u32], a: f64) -> Leaf {
        // like a card turning: never thinner than a third, and the back shows only past edge-on
        let back = flip < -0.25;
        let fs = 0.35 + 0.65 * flip.abs();
        let c = js::cos(ang);
        let s = js::sin(ang);
        let l = size;
        let wd = size * 0.9;
        let ext = l + 1.5;
        let face = if back {
            [mix(col[1], hex("#9c8a78"), 0.2), mix(col[2], hex("#c8b49c"), 0.22), mix(col[3], hex("#e0d0b8"), 0.22)]
        } else {
            [col[2], col[3], col[4]]
        };
        let rim = col[0];
        let vein = if back { mix(col[2], hex("#e8dcc8"), 0.5) } else { col[1] };
        Leaf { x, y, fs, c, s, l, wd, ext, shape, face, rim, vein, a }
    }
    fn at(&self, px: f64, py: f64, out_c: &mut u32, out_a: &mut f64) {
        let dx = px - self.x;
        let dy = py - self.y;
        let lu = (dx * self.c + dy * self.s) / self.l;
        let lv = (-dx * self.s + dy * self.c) / (self.wd * self.fs);
        let d = shape_at(self.shape, lu, lv);
        if lu < -1.25 || lu > 1.1 {
            return;
        }
        // the stem pokes out past the base
        if lu < -0.92 && (lv * self.wd * self.fs).abs() < 0.5 {
            *out_c = self.rim;
            *out_a = self.a;
            return;
        }
        if d > 1.32 {
            return;
        }
        *out_a = self.a;
        *out_c = if d > 1.0 {
            self.rim
        } else if (lv * self.wd * self.fs).abs() < 0.45 && lu > -0.9 && lu < 0.75 {
            self.vein
        } else if lv < -0.15 {
            self.face[2]
        } else if lv < 0.35 {
            self.face[1]
        } else {
            self.face[0]
        };
    }
}
#[allow(clippy::too_many_arguments)]
fn leaf(q: &mut Clip, x: f64, y: f64, size: f64, ang: f64, flip: f64, shape: usize, col: &[u32], a: f64) {
    let lf = Leaf::new(x, y, size, ang, flip, shape, col, a);
    let ext = lf.ext;
    q.shade(x - ext, y - ext, x + ext, y + ext, |px, py, out| {
        lf.at(px, py, &mut out.c, &mut out.a);
        0
    });
}

// fallen leaves lying in a band along the floor, overlapping. They never move (JS shades them once per seed and
// palette into a recording and replays it: recomputed here with the recorder's own loop)
fn litter(q: &mut Clip, s: f64, r3: &[Vec<u32>; 3], n: usize) {
    let mut px: Vec<(f64, f64, u32, f64)> = Vec::new();
    for i in 0..n {
        let x = -164.0 + rand!(s, i, 91) * 328.0;
        let y = FLOOR - 2.0 + (rand!(s, i, 92) * 4.0).floor() * 2.0;
        let col = &r3[(rand!(s, i, 93) * 3.0).floor() as usize];
        let cols: Vec<u32> = col.iter().map(|&cc| mix(cc, col[0], 0.12)).collect();
        let lf = Leaf::new(
            x,
            y,
            3.6 + rand!(s, i, 94) * 1.8,
            (rand!(s, i, 95) - 0.5) * 0.7,
            0.45 + rand!(s, i, 96) * 0.25,
            (rand!(s, i, 97) * 3.0).floor() as usize,
            &cols,
            1.0,
        );
        let e = lf.ext;
        let (x0, y0, x1, y1) = (x - e, y - e, x + e, y + e);
        let mut yy = y0.floor();
        while yy <= y1.ceil() {
            let mut xx = x0.floor();
            while xx <= x1.ceil() {
                let mut oc = 0;
                let mut oa = 1.0;
                lf.at(xx + 0.5, yy + 0.5, &mut oc, &mut oa);
                if oc != 0 {
                    px.push((xx + 0.5, yy + 0.5, oc, oa));
                }
                xx += 1.0;
            }
            yy += 1.0;
        }
    }
    for (x, y, cc, a) in px {
        q.dot(x, y, cc, a);
    }
}

// the air leaves draw on Base and Light, the litter on Back, the dusk haze on Front
fn layers(o: &Opts) -> &'static [Layer] {
    match (o.num("leaves") > 0.0, o.num("litter") > 0.0, o.num("dusk") > 0.0) {
        (true, true, true) => &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        (true, true, false) => &[Layer::Back, Layer::Base, Layer::Light],
        (true, false, true) => &[Layer::Base, Layer::Front, Layer::Light],
        (true, false, false) => &[Layer::Base, Layer::Light],
        (false, true, true) => &[Layer::Back, Layer::Front],
        (false, true, false) => &[Layer::Back],
        (false, false, true) => &[Layer::Front],
        (false, false, false) => &[],
    }
}
