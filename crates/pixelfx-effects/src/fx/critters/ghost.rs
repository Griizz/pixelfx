use super::lib_::{shadow, shift, Cells, Grid};
use pixelfx::core::bounds::{halo_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ghost",
        desc: "A sheet ghost bobs over the floor: its scalloped hem ripples and trails its drift, little arms flutter, it glances about and blinks, motes trickle off its hem.",
        tags: &["critter", "ghost", "spirit", "undead", "spooky", "float", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#10142a", "#232c52", "#3e4f86", "#6b84bb", "#a3b8e2", "#d8e4ff", "#ffffff"], "hover": 14, "drift": 4, "bob": 3, "motes": 12, "body_glow": 1, "motes_glow": 1, "seed": 1 }"##,
        controls: &[
            Control { key: "hover", label: "Hover height", group: "Body", help: "How high the ghost floats above the floor.", kind: ControlKind::Num { min: 4.0, max: 36.0, step: 1.0 } },
            Control { key: "drift", label: "Drift", group: "Body", help: "How far it drifts side to side.", kind: ControlKind::Num { min: 0.0, max: 12.0, step: 0.5 } },
            Control { key: "bob", label: "Bobbing", group: "Body", help: "How far it bobs up and down.", kind: ControlKind::Num { min: 0.0, max: 8.0, step: 0.5 } },
            Control::glow("body_glow", "Body"),
            Control { key: "motes", label: "Hem motes", group: "Motes", help: "Motes trickling off the hem.", kind: ControlKind::Count { min: 1, max: 30 } },
            Control::glow("motes_glow", "Motes"),
            Control { key: "palette", label: "Sheet palette", group: "Colour", help: "Sheet colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.4;
const R: f64 = 10.5;
const CELLS: Cells = Cells::new(-20.0, -40.0, 40, 46);
// the tag of the dark face, which doesn't shine; the sheet's pixels and a mote's that can sit in one block of the halo's
// cells, and the share of the motes alive at once; the glows on the floor span FLOOR_SPAN
const FACE: f64 = 1.0;
const BODY_PX: f64 = 1000.0;
const MOTE_PX: f64 = 1.3;
const MOTE_ALIVE: f64 = 0.6;
const FLOOR_SPAN: f64 = 24.0;
const FLOOR_GLOW: f64 = 16.0;
// the motes: x spread and sway, their sink a second (a range) less a pull of MOTE_PULL a second squared, life
const MOTE_X: f64 = 10.0;
const MOTE_SWAY: f64 = 2.4;
const MOTE_SINK: [f64; 2] = [5.0, 11.0];
const MOTE_PULL: f64 = 3.0;
const MOTE_LIFE: [f64; 2] = [1.0, 1.7];

// the sheet and its cold light and the glows on the floor where the drift and bob take them; the motes that trickle off
// the hem from anywhere on that path, and theirs
fn extent(o: &Opts) -> Extent {
    let (hover, drift, bob) = (o.num("hover"), o.num("drift"), o.num("bob"));
    let (px, py) = ([-drift, drift], [-hover - bob, -hover + bob]);
    let near = sweep(CELLS.extent(), [js::round(px[0]), js::round(px[1])], [js::round(py[0]), js::round(py[1])]);
    let cold = halo_reach(near, BODY_PX, o.num("body_glow"));
    let floor = rect([-FLOOR_SPAN - drift, FLOOR_SPAN + drift], [-1.0, -1.0]).grow(FLOOR_GLOW + 0.5);
    // how far a mote has sunk after `a` seconds, and the most it ever has over its life
    let sunk = |sink: f64, a: f64| sink * a - MOTE_PULL * a * a;
    let life = MOTE_LIFE[1];
    let peak = |sink: f64| sunk(sink, js::min(sink / (2.0 * MOTE_PULL), life));
    let (lo, hi) = (js::min(0.0, sunk(MOTE_SINK[0], life)), peak(MOTE_SINK[1]));
    let motes = rect([px[0] - MOTE_X - MOTE_SWAY, px[1] + MOTE_X + MOTE_SWAY], [py[0] + 1.5 + lo, py[1] + 1.5 + hi]).grow(1.5);
    near.union(cold).union(floor).union(motes).union(halo_reach(motes, MOTE_PX * MOTE_ALIVE * o.num("motes"), o.num("motes_glow")))
}

struct At {
    x: f64,
    y: f64,
}
// where the ghost is: a lazy drift side to side and a bob, both looping
fn at(t: f64, hover: f64, drift: f64, bob: f64) -> At {
    let a = (t / D) * TAU;
    At { x: drift * js::sin(a), y: -hover - bob * js::sin(2.0 * a + 0.8) }
}

// the sheet's half-width h px above the hem: a dome over a body that flares toward the hem
fn half_w(h: f64) -> f64 {
    let top = 2.0 * R + 9.0;
    if h > top || h < -1.0 {
        return -1.0;
    }
    if h > top - R {
        return js::max(0.0, R * R - js::pow(h - (top - R), 2.0)).sqrt();
    }
    lerp(R + 2.2, R, js::pow(h / (top - R), 0.7))
}

const NL: f64 = 4.0;
const HW: f64 = R + 2.2;
const LW: f64 = (2.0 * HW) / NL;
const TOP: f64 = 2.0 * R + 9.0;

struct Lobe {
    u: f64,
    d: f64,
}
struct Sheet {
    ph: f64,
    lag_x: f64,
}
impl Sheet {
    // the lower sheet trails behind the head as it drifts
    fn off(&self, h: f64) -> f64 {
        self.lag_x * js::pow(1.0 - clamp01(h / TOP), 1.4)
    }
    // four rounded lobes along the hem, lifting one after another in a ripple
    fn lobe(&self, x: f64) -> Lobe {
        let j = clamp(((x + HW) / LW).floor(), 0.0, NL - 1.0);
        let c = -HW + (j + 0.5) * LW;
        let u = (x - c) / (LW / 2.0);
        Lobe { u, d: (2.2 + 1.1 * js::sin(self.ph - j * 1.5)) * js::max(0.0, 1.0 - u * u).sqrt() }
    }
    fn inside(&self, x: f64, y: f64) -> bool {
        let h = -y;
        let xx = x - self.off(h);
        if h < 0.0 && -h > self.lobe(xx).d {
            return false;
        }
        let hw = half_w(js::max(0.0, h));
        hw >= 0.0 && xx.abs() <= hw
    }
    // little arms: rounded nubs that flutter
    fn arm(&self, x: f64, y: f64) -> bool {
        for s in [-1.0, 1.0] {
            let ax = s * (R + 1.2) + self.off(13.0);
            let ay = -13.0 + 1.6 * js::sin(self.ph + s * 1.3);
            if js::pow((x - ax) / 3.0, 2.0) + js::pow((y - ay) / 2.2, 2.0) <= 1.0 {
                return true;
            }
        }
        false
    }
    fn any(&self, x: f64, y: f64) -> bool {
        self.inside(x, y) || self.arm(x, y)
    }
}

fn sheet(g: &mut Grid, c: &[u32], t: f64, lag_x: f64) {
    g.clear();
    let sh = Sheet { ph: (t / D) * TAU * 2.0, lag_x };
    let ph = sh.ph;
    let lx = -9.0;
    let ly = -TOP - 1.0;
    let lit = |x: f64, y: f64, k: f64| sh.any(lx + (x - lx) / k, ly + (y - ly) / k);
    g.shade(-19.0, -TOP - 2.0, 19.0, 5.0, |x, y, o2| {
        if !sh.any(x, y) {
            return 0;
        }
        let h = -y;
        let xx = x - sh.off(h);
        let mut i: usize = if lit(x, y, 0.62) { 5 } else { 4 };
        if !sh.any(x + 2.4, y + 1.8) {
            i = 3;
        }
        if !sh.any(x + 1.2, y + 1.0) && xx > 2.0 {
            i = 2;
        }
        // the gloss: a thin bright arc just inside the top-left of the dome
        if h > TOP - R - 2.0 && xx < 1.0 && !sh.any(x - 1.5, y - 1.5) && sh.any(x - 0.6, y - 0.6) {
            i = 6;
        }
        // the hem: each lobe darker underneath and to its right, a crease where two lobes meet
        if h < 1.0 {
            let l = sh.lobe(xx);
            if l.u > 0.1 || -h > l.d - 1.2 {
                i = i.min(3);
            }
        }
        // folds: short creases running down into the notches between the lobes, lit on their left
        if (-0.5..7.0).contains(&h) {
            for j in 1..4 {
                let fj = j as f64;
                let cx = -HW + fj * LW + 0.6 * js::sin(ph - fj);
                let w = (7.0 - h) * 0.09;
                if (xx - cx).abs() <= w + 0.3 {
                    i = i.min(3);
                } else if cx - xx > w + 0.3 && cx - xx < w + 1.3 && i == 4 {
                    i = 5;
                }
            }
        }
        o2.a = if h < 2.0 { 0.86 } else { 0.95 };
        c[i]
    });
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let hover = o.num("hover");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let (drift, bob, gl) = (o.num("drift"), o.num("bob"), o.num("motes_glow"));
    let s = at(t, hover, drift, bob);
    let lag_x = at(t - 0.3, hover, drift, bob).x - s.x;
    let mut g = CELLS.grid();
    sheet(&mut g, &c, t, lag_x);
    let top = TOP;
    // the face: two eyes that glance about and blink, a little mouth that oohs
    let wt = wrap(t, D);
    let look = if wt < 0.7 {
        0.0
    } else if wt < 1.3 {
        1.0
    } else if wt < 1.9 {
        -1.0
    } else {
        0.0
    };
    let blink = wt > 1.95 && wt < 2.03;
    let ey = -top + R - 1.0;
    let mo = 0.5 + 0.5 * js::sin((t / D) * TAU * 2.0);
    for sd in [-1.0, 1.0] {
        let ex = sd * 4.0 - (if sd > 0.0 { 1.0 } else { 0.0 }) + look;
        if blink {
            g.set(ex, ey + 2.0, c[1], 1.0, FACE);
            g.set(ex + 1.0, ey + 2.0, c[1], 1.0, FACE);
        } else {
            for k in 0..4 {
                let k = k as f64;
                g.set(ex, ey + k, c[0], 1.0, FACE);
                g.set(ex + 1.0, ey + k, c[0], 1.0, FACE);
            }
            g.set(ex + (if look < 0.0 { 0.0 } else { 1.0 }), ey, c[2], 1.0, FACE);
        }
    }
    let my = ey + 6.0;
    g.set(look - 1.0, my, c[1], 1.0, FACE);
    g.set(look, my, c[1], 1.0, FACE);
    if mo > 0.4 {
        g.set(look - 1.0, my + 1.0, c[0], 1.0, FACE);
        g.set(look, my + 1.0, c[0], 1.0, FACE);
    }
    g.outline(|_: f64, _: f64, _: f64, ny: f64| if ny > 0.0 { c[2] } else { c[1] }, 0.95);
    g.draw_lit(p, 1.0, s.x, s.y, o.num("body_glow"), |tag| tag != FACE as u8);
    p.on(Layer::Front);
    // motes trickle off the hem and fade as they sink and drift
    cycle(t, D, o.num("motes") as usize, seed * 3.0 + 1.0, |r: &Rng| r.range(MOTE_LIFE[0], MOTE_LIFE[1]), |age, l, r, i| {
        let fi = i as f64;
        let s0 = at(wrap(t - age, D), hover, drift, bob);
        let k = age / l;
        let x0 = s0.x + r.range(-MOTE_X, MOTE_X);
        let y0 = s0.y + 1.5;
        let x = x0 + js::sin(age * 2.2 + fi) * MOTE_SWAY;
        let y = y0 + r.range(MOTE_SINK[0], MOTE_SINK[1]) * age - MOTE_PULL * age * age;
        let a = js::min(1.0, k * 6.0) * js::min(1.0, (1.0 - k) * 2.2);
        let tw = 0.6 + 0.4 * js::sin(age * 8.0 + fi * 1.7);
        let tail = r.chance(0.3);
        p.glowing(gl * tw, |p| {
            p.dot(x, y, if tw > 0.8 { c[6] } else { c[5] }, a);
            if tail {
                p.dot(x, y - 1.0, c[4], a * 0.7);
            }
        });
    });
}

pub fn draw_back(p: &mut Painter, time: f64, o: &Opts) {
    let t = shift(time, D, o.num("seed"));
    let c = fit(&o.ramp("palette"), 7);
    let s = at(t, o.num("hover"), o.num("drift"), o.num("bob"));
    let hgt = clamp01((-s.y - 8.0) / 16.0);
    // its shadow on the floor, and the floor lit cold under it
    shadow(p, s.x, 0.0, 11.0 - 3.0 * hgt, 1.6, c[0], 0.55 - 0.2 * hgt);
    let mut x = -FLOOR_SPAN;
    while x <= FLOOR_SPAN {
        p.glow(s.x + x, -1.0, FLOOR_GLOW, c[4], 0.14 * o.num("body_glow") * (1.0 - f64::abs(x) / 34.0) * (1.0 - 0.4 * hgt));
        x += 6.0;
    }
}
