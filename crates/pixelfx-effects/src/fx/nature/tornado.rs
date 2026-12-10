use super::lib_::{draw_leaf, draw_rock, stone_shape};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Tornado",
        desc: "A snaking funnel of spinning wind bands under a flared, churning top that flickers with lightning; leaves and debris whirl round it front and back, dust boils at its foot.",
        tags: &["nature", "wind", "tornado", "storm", "hazard", "ground", "loop"],
        size: [196.0, 168.0],
        origin: [98.0, 152.0],
        duration: DUR,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#141221", "#231f33", "#36314a", "#4d4762", "#68617d", "#8a839e", "#b3adc4", "#e2def0"],
            "dust": ["#2a2018", "#4e3e2e", "#76624a", "#a08a6a", "#cbb894"],
            "leaves": ["#4a200c", "#a8541c", "#e8962e", "#ffd27a", "#123818", "#2f7a2a", "#6cb83a", "#c8f070"],
            "height": 112,
            "width": 1,
            "sway": 1,
            "bands": 58,
            "debris": 24,
            "dust_n": 40,
            "lightning": 1,
            "seed": 4
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("width", Step::Num(0.05)), ("sway", Step::Num(0.05)), ("lightning", Step::Num(0.05))],
        controls: &[
            Control { key: "height", label: "Height", group: "Funnel", help: "How tall the funnel stands.", kind: ControlKind::Num { min: 60.0, max: 140.0, step: 1.0 } },
            Control { key: "width", label: "Width", group: "Funnel", help: "How wide the funnel is, flare included.", kind: ControlKind::Num { min: 0.5, max: 1.1, step: 0.05 } },
            Control { key: "sway", label: "Snaking", group: "Funnel", help: "How far the funnel snakes from side to side.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control { key: "bands", label: "Wind bands", group: "Funnel", help: "Streaks of wind wrapped round the funnel.", kind: ControlKind::Count { min: 10, max: 100 } },
            Control { key: "palette", label: "Wind colours", group: "Funnel", help: "Ramp of the wind, dark to bright.", kind: ControlKind::Palette },
            Control { key: "debris", label: "Debris", group: "Debris", help: "Leaves, twigs and pebbles whirling round it.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "leaves", label: "Leaf colours", group: "Debris", help: "Autumn and green leaf ramps, four colours each.", kind: ControlKind::Palette },
            Control { key: "dust_n", label: "Dust", group: "Dust", help: "Dust boiling round the foot.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "dust", label: "Dust colours", group: "Dust", help: "Ramp of the dust at the foot.", kind: ControlKind::Palette },
            Control { key: "lightning", label: "Lightning", group: "Light", help: "How strongly the crown flickers with lightning.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const SY: f64 = 0.28;

// the funnel at time t: its axis snakes (a wave running up it), its radius flares at the top
#[derive(Clone, Copy)]
struct Geo {
    fh: f64,
    ph: f64,
    fat: f64,
    sway: f64,
    bands: usize,
    bits: usize,
    dust: usize,
    lightning: f64,
}
impl Geo {
    fn ax(&self, u: f64) -> f64 {
        let ph = self.ph;
        (8.5 * js::sin(ph - 2.6 * u) * (0.2 + 0.8 * u) + 3.0 * js::sin(2.0 * ph + 1.3 - 4.5 * u) * u) * self.sway
    }
    fn rad(&self, u: f64) -> f64 {
        (3.0 + 20.0 * js::pow(u, 1.5) + 17.0 * js::pow(smooth(0.78, 1.0, u), 2.0)) * self.fat
    }
}
fn geo(o: &Opts, t: f64) -> Geo {
    Geo {
        fh: o.num("height"),
        ph: (TAU * t) / DUR,
        fat: o.num("width"),
        sway: o.num("sway"),
        bands: o.num("bands") as usize,
        bits: o.num("debris") as usize,
        dust: o.num("dust_n") as usize,
        lightning: o.num("lightning"),
    }
}

// the body: a translucent column
fn body(p: &mut Painter, c: &[u32], dst: &[u32], g: Geo, t: f64, seed: f64) {
    let fh = g.fh;
    let mut y = -fh.ceil() + 2.0;
    while y <= 0.0 {
        let u = -y / fh;
        let cx = g.ax(u);
        let r = g.rad(u);
        let k = 2.0 + if rand!(y, seed) < 0.35 { 1.0 } else { 0.0 };
        let rot = (TAU * k * t) / DUR;
        let fade = js::min(1.0, u * 8.0 + 0.25) * (1.0 - smooth(0.9, 1.02, u));
        let mut x = (cx - r).floor();
        let x1 = (cx + r).ceil();
        while x <= x1 {
            let cc = (x + 0.5 - cx) / r;
            if cc.abs() > 1.0 {
                x += 1.0;
                continue;
            }
            let n = tile_noise(((js::acos(cc) + rot) * 6.0) / TAU, y * 0.34, 6.0, 0.0, seed);
            let v = -cc * 0.55 + 0.15 + n * 0.55;
            let mut col = if v > 0.6 {
                c[6]
            } else if v > 0.28 {
                c[5]
            } else if v > -0.05 {
                c[4]
            } else if v > -0.4 {
                c[3]
            } else {
                c[2]
            };
            if u < 0.3 {
                col = mix(col, dst[if v > 0.3 { 3 } else if v > -0.2 { 2 } else { 1 }], 0.7 * (1.0 - u / 0.3));
            }
            p.blend(x, y, col, (0.14 + 0.36 * (1.0 - cc * cc).sqrt()) * fade);
            x += 1.0;
        }
        y += 1.0;
    }
}

// wind bands: 1 px streaks wrapped round the funnel
fn bands(p: &mut Painter, c: &[u32], g: Geo, t: f64, seed: f64, back: bool) {
    let fh = g.fh;
    for j in 0..g.bands {
        let r = rng!(seed, j);
        let u = (j as f64 + r.range(0.1, 0.9)) / g.bands as f64;
        let k_ = r.int(2.0, 4.0);
        let span = r.range(0.7, 2.1);
        let lvl = r.next();
        let cx = g.ax(u);
        let rad = g.rad(u) * r.range(1.0, 1.1);
        let y0 = -u * fh;
        let head = r.range(0.0, TAU) + (TAU * k_ * t) / DUR;
        if u > 0.97 {
            continue;
        }
        let mut s = 0.0;
        while s <= span {
            let th = head - s;
            let sn = js::sin(th);
            if (sn > 0.0) != back {
                let k = s / span;
                let x = cx + rad * js::cos(th);
                let y = y0 + rad * SY * sn;
                let lit = js::cos(th) < 0.2;
                let mut i: i64 = if lvl < 0.18 {
                    2
                } else if k < 0.15 && lvl > 0.55 {
                    7
                } else if k < 0.45 {
                    if lit {
                        6
                    } else {
                        5
                    }
                } else if lit {
                    5
                } else {
                    4
                };
                if back {
                    i = std::cmp::max(1, i - 2);
                }
                if k < 0.5 {
                    p.dot(x, y, c[i as usize], 1.0);
                } else {
                    p.blend(x, y, c[i as usize], 2.0 * (1.0 - k));
                }
            }
            s += 0.5 / js::max(2.0, rad);
        }
        if !back && lvl > 0.6 && js::sin(head) > 0.0 {
            let hx = cx + rad * js::cos(head);
            let hy = y0 + rad * SY * js::sin(head);
            p.dot(hx, hy, WHITE, 1.0);
            p.glow(hx, hy, 5.0, c[6], 0.3);
        }
    }
}

// a soft flattened puff: rx wide, ry tall, blended
#[allow(clippy::too_many_arguments)]
fn blob(p: &mut Painter, cx: f64, cy: f64, rx: f64, ry: f64, c: u32, a: f64) {
    let mut y = (cy - ry).floor();
    while y <= (cy + ry).ceil() {
        let mut x = (cx - rx).floor();
        while x <= (cx + rx).ceil() {
            let dx = (x + 0.5 - cx) / rx;
            let dy = (y + 0.5 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                p.blend(x, y, c, a);
            }
            x += 1.0;
        }
        y += 1.0;
    }
}

// the flared top
#[allow(clippy::too_many_arguments)]
fn crown(p: &mut Painter, c: &[u32], g: Geo, t: f64, seed: f64, back: bool, flash: f64) {
    let fh = g.fh;
    let cx = g.ax(1.0);
    let r = g.rad(1.0);
    let l = |col: u32| mix(col, c[7], flash * 0.6);
    let y0 = -fh - 3.0;
    if back {
        blob(p, cx, y0 + 1.0, r * 0.85, 6.0, c[1], 0.6);
        blob(p, cx - 4.0, y0 - 3.0, r * 0.6, 3.5, l(c[3]), 0.45);
    }
    for j in 0..16 {
        let rg = rng!(seed, j);
        let rr = r * rg.range(0.4, 1.15);
        let k_ = rg.int(1.0, 2.0);
        let span = rg.range(1.4, 2.8);
        let head = rg.range(0.0, TAU) + (TAU * k_ * t) / DUR;
        let th0 = rg.range(3.2, 6.0);
        let lift = rg.range(-4.0, 3.0) - (1.0 - rr / (r * 1.15)) * 5.0;
        let mut s2 = 0.0;
        while s2 <= span {
            let th = head - s2;
            let sn = js::sin(th);
            if (sn > 0.0) != back {
                let k = s2 / span;
                let th2 = th0 * js::sin(PI * js::pow(1.0 - k, 0.7));
                let x = cx + rr * js::cos(th);
                let y = y0 + lift + rr * SY * sn;
                let tt = js::max(1.0, js::round(th2));
                let d = if back { 1 } else { 0 };
                let lit = js::cos(th) < 0.3;
                let mut i = 0.0;
                while i < tt {
                    let col = if i == 0.0 {
                        l(c[(if lit { 6 } else { 5 }) - d])
                    } else if i == tt - 1.0 && tt > 2.0 {
                        c[1]
                    } else {
                        l(c[(if i == 1.0 { 4 } else { 3 }) - d])
                    };
                    p.blend(x, y - tt / 2.0 + i, col, (0.55 + 0.35 * (1.0 - k)) * (if back { 0.75 } else { 1.0 }));
                    i += 1.0;
                }
            }
            s2 += 0.6 / rr;
        }
    }
}

// leaves, twigs and pebbles spiralling up round it and flung off the top
#[allow(clippy::too_many_arguments)]
fn debris(p: &mut Painter, l: &[u32], g: Geo, t: f64, seed: f64, back: bool, s: &[u32]) {
    let fh = g.fh;
    cycle(t, DUR, g.bits, seed, |q: &Rng| q.range(1.3, 1.95), |age, life, r, _| {
        let k = age / life;
        let sk = r.range(0.15, 0.3);
        let q = clamp01((k - sk) / (1.0 - sk));
        let u = lerp(0.03, 0.98, js::pow(q, 0.85));
        let th = r.range(0.0, TAU) + r.range(2.0, 3.2) * TAU * k;
        let sn = js::sin(th);
        if (sn > 0.0) == back {
            return;
        }
        let fling = smooth(0.78, 1.0, q);
        let inward = 1.0 - smooth(0.0, sk, k);
        let far = r.range(26.0, 44.0);
        let rr = lerp(js::min(68.0, g.rad(u) * (1.12 + fling * 1.1) + r.range(2.0, 7.0)), far, inward);
        let x = g.ax(u) + rr * js::cos(th);
        let y = js::min(-1.0, -u * fh + rr * SY * sn - fling * 8.0);
        let a = js::min(1.0, k * 8.0) * (1.0 - smooth(0.85, 1.0, k));
        let kind = r.next();
        let spin = r.range(-14.0, 14.0) * age;
        let dk = if back { 1 } else { 0 };
        if kind < 0.62 {
            let o = if r.next() < 0.5 { 0 } else { 4 };
            let pal = [l[o], l[o + 1], l[o + 2 - dk], l[o + 3 - dk]];
            let len = r.range(6.0, 9.0);
            let wid = r.range(1.8, 2.6);
            let fl = age * r.range(5.0, 10.0);
            draw_leaf(p, x, y, len, wid, spin, fl, &pal, a);
        } else if kind < 0.8 {
            let ca = js::cos(spin) * 2.5;
            let sa = js::sin(spin) * 2.5;
            p.line(x - ca, y - sa, x + ca, y + sa, if back { l[0] } else { l[1] }, a);
            p.dot(x + ca, y + sa, l[2], a);
        } else {
            let sz = r.range(1.6, 2.6);
            let pts = stone_shape(r, Some(5.0));
            draw_rock(p, x, y, sz, spin, &pts, s, a, false);
        }
    });
}

// at its foot: dust boiling round and out, grit hopping, scuffs swept round the floor
fn skirt(p: &mut Painter, d: &[u32], g: Geo, t: f64, seed: f64, back: bool) {
    let cx0 = g.ax(0.0);
    cycle(t, DUR, g.dust, seed, |q: &Rng| q.range(0.7, 1.3), |age, life, r, _| {
        let k = age / life;
        let th = r.range(0.0, TAU) + r.range(5.0, 9.0) * age;
        let sn = js::sin(th);
        if (sn > 0.0) == back {
            return;
        }
        let rr = 4.0 + k * r.range(14.0, 28.0);
        let x = cx0 + rr * js::cos(th);
        let y = -1.5 - k * r.range(4.0, 16.0) + rr * 0.3 * sn;
        let s = r.range(3.0, 6.0) * (0.6 + 0.8 * k);
        let a = js::min(1.0, k * 6.0) * (1.0 - k) * 0.6;
        p.disc(x, y + s * 0.2, s, d[if back { 1 } else { 2 }], a);
        p.disc(x - s * 0.2, y - s * 0.3, s * 0.55, d[if back { 2 } else { 3 }], a * 0.8);
    });
    if back {
        return;
    }
    cycle(t, DUR, 16, seed + 7.0, |q: &Rng| q.range(0.35, 0.6), |age, life, r, _| {
        let th = r.range(0.0, TAU);
        let v = r.range(25.0, 55.0);
        let x = cx0 + js::cos(th) * (4.0 + v * age);
        let y = js::sin(th) * 2.0 - r.range(40.0, 80.0) * age + 260.0 * age * age;
        if y < 0.5 {
            p.dot(x, js::min(0.0, y), if r.next() < 0.5 { d[3] } else { d[4] }, 1.0 - age / life);
        }
    });
    for j in 0..7 {
        let r = rng!(seed + 3.0, j);
        let rr = r.range(12.0, 28.0);
        let th0 = r.range(0.0, TAU) + (TAU * 3.0 * t) / DUR;
        let span = r.range(0.5, 1.1);
        let mut s = 0.0;
        while s < span {
            let th = th0 - s;
            p.dot(cx0 + rr * js::cos(th), 0.5 + rr * 0.18 * js::sin(th), d[if s < span * 0.4 { 3 } else { 2 }], 1.0 - s / span);
            s += 0.6 / rr;
        }
    }
}

// once a loop the crown lights up from inside
fn flash_at(t: f64) -> f64 {
    let q = t / DUR;
    js::max(0.0, 1.0 - (q - 0.62).abs() / 0.025) + 0.6 * js::max(0.0, 1.0 - (q - 0.69).abs() / 0.015)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let d = fit(&o.ramp("dust"), 5);
    let g = geo(o, t);
    let f = flash_at(t) * g.lightning;
    let seed = o.num("seed");
    skirt(p, &d, g, t, seed * 5.0 + 1.0, true);
    crown(p, &c, g, t, seed * 7.0 + 2.0, true, f);
    bands(p, &c, g, t, seed * 3.0 + 5.0, true);
    debris(p, &fit(&o.ramp("leaves"), 8), g, t, seed * 11.0 + 3.0, true, &c);
    p.on(Layer::Base);
    body(p, &c, &d, g, t, seed);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let d = fit(&o.ramp("dust"), 5);
    let g = geo(o, t);
    let f = flash_at(t) * g.lightning;
    let cx = g.ax(1.0);
    let seed = o.num("seed");
    bands(p, &c, g, t, seed * 3.0 + 5.0, false);
    crown(p, &c, g, t, seed * 7.0 + 2.0, false, f);
    p.on(Layer::Front);
    skirt(p, &d, g, t, seed * 5.0 + 1.0, false);
    p.on(Layer::Base);
    debris(p, &fit(&o.ramp("leaves"), 8), g, t, seed * 11.0 + 3.0, false, &c);
    // light: a soft pale column, a cold pool at its foot, the crown's lightning
    p.glow_line(g.ax(0.1), -g.fh * 0.1, cx, -g.fh * 0.9, 26.0, c[5], 0.08);
    p.glow(g.ax(0.0), -2.0, 30.0, d[3], 0.12);
    if f > 0.05 {
        let r = rng!(seed, 99, (t / DUR * 7.0).floor());
        let path = bolt(&r, cx - 18.0, -g.fh - 6.0, cx + 16.0, -g.fh + 2.0, 0.3, 3.0);
        p.polyline(&path, if f > 0.6 { WHITE } else { c[7] }, js::min(1.0, f * 1.5));
        p.glow(cx, -g.fh - 2.0, 70.0, c[7], 0.45 * f);
    }
}
