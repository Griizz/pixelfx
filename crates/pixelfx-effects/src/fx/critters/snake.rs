use super::lib_::{shadow, shift, Cells, Grid, Swarm};
use pixelfx::core::bounds::{flown, halo_reach, rect};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Snake",
        desc: "A snake slithers along the floor, head raised: humps rise and roll back down its patterned body to the tail, dust puffs where it touches down, its forked tongue flicks.",
        tags: &["critter", "snake", "reptile", "ground", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#081410", "#123a1e", "#1d5e2a", "#2f8a36", "#5cb848", "#a8e070", "#e8ffc0"],
            "belly": ["#4a3a14", "#b08a34", "#f0d878"],
            "length": 70,
            "hump": 7,
            "tongue": 7,
            "dust": 26,
            "head_glow": 1,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "length", label: "Body length", group: "Body", help: "How long the snake is behind its head.", kind: ControlKind::Num { min: 40.0, max: 74.0, step: 1.0 } },
            Control { key: "hump", label: "Hump height", group: "Body", help: "How high the humps rise as they roll back.", kind: ControlKind::Num { min: 0.0, max: 12.0, step: 0.5 } },
            Control { key: "tongue", label: "Tongue length", group: "Head", help: "How far the forked tongue flicks out.", kind: ControlKind::Num { min: 0.0, max: 12.0, step: 0.5 } },
            Control::glow("head_glow", "Head"),
            Control { key: "dust", label: "Floor dust", group: "Dust", help: "Dust scuffed up where each hump touches down.", kind: ControlKind::Count { min: 1, max: 60 } },
            Control { key: "palette", label: "Scale palette", group: "Colour", help: "Scale colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "belly", label: "Belly palette", group: "Colour", help: "Belly colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.4;
const HEAD: f64 = 30.0;
const K: f64 = TAU / 30.0;
const W: f64 = (TAU * 2.0) / D;
const CELLS: Cells = Cells::new(-44.0, -24.0, 88, 26);
// the head bobs BOB; the tongue leaves TONGUE_AT (past the head, height) and wiggles WIG; dust leaves the body up to
// DUST_X off its column, drifts back DUST_DRIFT and up DUST_RISE a second, for DUST_LIFE, as big as DUST_SIZE, from
// DUST_U px behind the head to DUST_TAIL short of the tail
const BOB: f64 = 0.8;
const TONGUE_AT: [f64; 2] = [7.5, -8.2];
const WIG: f64 = 0.6;
const DUST_X: f64 = 2.0;
const DUST_DRIFT: [f64; 2] = [6.0, 16.0];
const DUST_RISE: [f64; 2] = [3.0, 8.0];
const DUST_LIFE: [f64; 2] = [0.6, 1.1];
const DUST_SIZE: [f64; 2] = [1.8, 3.4];
const DUST_U: f64 = 18.0;
const DUST_TAIL: f64 = 10.0;
// the head's centre is HEAD_UP above the floor and its box 4 either side
const HEAD_UP: f64 = 9.5;
// the tag of the yellow of its eye, the part of the head that shines (two pixels)
const EYE: f64 = 2.0;

// the body in its grid (no longer than the snake) and as high and low as its columns get, the head, the tongue, the
// dust it scuffs and the shadow beneath
fn extent(o: &Opts) -> Extent {
    let (len, tongue, amp) = (o.num("length"), o.num("tongue"), o.num("hump"));
    let body = CELLS.extent();
    // every column's rows run `r` either side of its centre, `r` thickened by the slope; scan the humps over the loop
    let (mut up, mut down) = (0.0f64, 0.0f64);
    for i in 0..240 {
        let t = D * i as f64 / 240.0;
        let mut u = 2.0;
        while u <= len {
            let (r0, h) = (radius(u, len), lift(u, t, amp, len));
            let slope = lift(u + 0.5, t, amp, len) - lift(u - 0.5, t, amp, len);
            let r = r0 * (1.0 + slope * slope).sqrt();
            let cy = -r0 - h + if u < 12.0 { BOB } else { 0.0 };
            up = up.max(r - cy);
            down = down.max(cy + r);
            u += 0.5;
        }
    }
    // a row more for the rounding and one for the outline, one for the steps between the samples
    let (up, down) = ((up + 3.0).max(HEAD_UP + BOB + 4.0 + 1.0), down + 3.0);
    let mut e = Extent { l: body.l.min(len - HEAD + 2.0), t: body.t.min(up), b: body.b.min(down), ..body };
    // the tongue is a line and a fork a pixel past it
    e = e.union(rect([HEAD + TONGUE_AT[0], HEAD + TONGUE_AT[0] + tongue + 2.0], [TONGUE_AT[1] - BOB - WIG - 1.0, TONGUE_AT[1] + BOB + WIG + 1.0]).grow(1.0));
    let dust = flown([HEAD - (len - DUST_TAIL) - DUST_X, HEAD - DUST_U + DUST_X], [-0.5; 2], [-DUST_DRIFT[1], -DUST_DRIFT[0]], [-DUST_RISE[1], -DUST_RISE[0]], 0.0, 0.0, DUST_LIFE[1]);
    e = e.union(dust.grow(DUST_SIZE[1] * 1.6 * 1.05 + 0.5));
    // the yellow of its eye: two pixels, which bob with the head
    let eye = rect([HEAD + 2.0, HEAD + 5.0], [-HEAD_UP - BOB - 3.0, -HEAD_UP + BOB]);
    e = e.union(halo_reach(eye, 2.0, o.num("head_glow")));
    // the shadow: an ellipse 2.2 + 0.4 r wide under each column, 5 under the head
    e.union(rect([HEAD - len - 4.0, HEAD + 7.5], [-1.4, 1.0]).grow(0.5))
}

// the body's centre height u px behind the head: humps rolling back toward the tail, the neck raised to the head
fn lift(u: f64, t: f64, amp: f64, len: f64) -> f64 {
    let wave = js::pow(js::max(0.0, js::sin(K * u - W * t)), 0.85);
    let env = smooth(8.0, 18.0, u) * (1.0 - smooth(len - 14.0, len - 2.0, u));
    let neck = if u < 12.0 { 6.0 * js::pow(1.0 - u / 12.0, 2.0) } else { 0.0 };
    amp * wave * env + neck
}
fn radius(u: f64, len: f64) -> f64 {
    if u < 6.0 {
        3.3
    } else {
        lerp(3.4, 0.6, js::pow((u - 6.0) / (len - 6.0), 1.3))
    }
}
// the head's bob with the rhythm, and the tongue's flicks: two bursts of three a loop
fn bob(t: f64) -> f64 {
    BOB * js::sin(W * t)
}
fn tongue(t: f64) -> f64 {
    for t0 in [0.3, 1.5] {
        let k = (t - t0) / 0.5;
        if (0.0..1.0).contains(&k) {
            return js::pow(js::max(0.0, js::sin(k * PI * 3.0)), 0.6);
        }
    }
    0.0
}

fn snake(g: &mut Grid, c: &[u32], b: &[u32], t: f64, amp: f64, len: f64) {
    g.clear();
    let hb = bob(t);
    // the body, column by column from the tail to the neck
    let mut u = len;
    while u >= 2.0 {
        let x = HEAD - u;
        let r0 = radius(u, len);
        let cy = -r0 - lift(u, t, amp, len) + (if u < 12.0 { hb * (1.0 - u / 12.0) } else { 0.0 });
        let hump = lift(u, t, amp, len);
        // keep the body as thick across its slope as along the floor
        let slope = lift(u + 0.5, t, amp, len) - lift(u - 0.5, t, amp, len);
        let r = r0 * (1.0 + slope * slope).sqrt();
        let mut y = (cy - r).floor();
        let ye = (cy + r).ceil();
        while y <= ye {
            let v = (y + 0.5 - cy) / r;
            if v.abs() <= 1.0 {
                let mut col = if v < -0.5 {
                    c[4]
                } else if v < 0.1 {
                    c[3]
                } else if v < 0.45 {
                    c[2]
                } else if v < 0.8 {
                    b[1]
                } else {
                    b[0]
                };
                let dm = (((u + 2.0) % 7.0) - 3.5).abs() / 3.5 + (v + 0.25).abs() / 0.55;
                if dm < 0.85 && v < 0.35 && u > 4.0 {
                    col = if dm < 0.5 { c[1] } else { c[2] };
                }
                if v < -0.62 && hump > 4.5 && dm >= 0.85 {
                    col = if hump > 6.0 { c[6] } else { c[5] };
                }
                if v > 0.45 && v < 0.8 && u.floor() % 3.0 == 0.0 {
                    col = b[2];
                }
                g.set(x, y, col, 1.0, 0.0);
            }
            y += 1.0;
        }
        u -= 0.5;
    }
    // the head: a blunt wedge raised off the floor, lit on top, an eye with a slit pupil, a nostril, a mouth line
    let hx = HEAD + 2.0;
    let hy = -HEAD_UP + hb;
    g.shade(hx - 5.0, hy - 4.0, hx + 6.0, hy + 4.0, |x, y, _| {
        let dx = (x - hx) / (if x > hx { 5.6 } else { 4.6 });
        let dy = (y - hy) / (3.6 - js::max(0.0, x - hx) * 0.18);
        if dx * dx + dy * dy > 1.0 {
            return 0;
        }
        if dy > 0.55 {
            return b[1];
        }
        if dy < -0.3 {
            if dx < 0.3 {
                c[5]
            } else {
                c[4]
            }
        } else {
            c[3]
        }
    });
    g.line(hx - 1.0, hy + 1.5, hx + 5.0, hy + 1.2, c[1], 1.0);
    g.set(hx + 1.0, hy - 2.0, c[0], 1.0, 0.0);
    g.set(hx + 2.0, hy - 2.0, b[2], 1.0, EYE);
    g.set(hx + 1.0, hy - 1.0, b[2], 1.0, EYE);
    g.set(hx + 2.0, hy - 1.0, c[0], 1.0, 0.0);
    g.set(hx + 1.0, hy - 3.0, c[6], 1.0, 0.0);
    g.set(hx + 5.0, hy - 1.0, c[1], 1.0, 0.0);
    g.outline(c[0], 1.0);
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let tongue_c = hex("#e8304a");
    let dust = hex("#8a7f92");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let b = fit(&o.ramp("belly"), 3);
    let hb = bob(t);
    // the tongue darts out, forked, and flicks back
    let e = tongue(t);
    let tx = HEAD + TONGUE_AT[0];
    let ty = TONGUE_AT[1] + hb;
    if e > 0.05 {
        let l = o.num("tongue") * e;
        let wig = js::sin(t * 60.0) * WIG * e;
        p.line(tx, ty, tx + l, ty + wig, tongue_c, 1.0);
        if l > 3.0 {
            p.px(tx + l + 1.0, ty + wig - 1.0, tongue_c);
            p.px(tx + l + 1.0, ty + wig + 1.0, tongue_c);
        }
    }
    let mut g = CELLS.grid();
    let (amp, len) = (o.num("hump"), o.num("length"));
    snake(&mut g, &c, &b, t, amp, len);
    g.draw_lit(p, 1.0, 0.0, 0.0, o.num("head_glow"), |tag| tag == EYE as u8);
    // dust scuffed along the floor where each hump presses back down, drifting off low and thin
    let mut sw = Swarm::new();
    sw.begin(t);
    cycle(t, D, o.num("dust") as usize, seed * 7.0 + 1.0, |r: &Rng| r.range(DUST_LIFE[0], DUST_LIFE[1]), |age, l, r, _| {
        let born = wrap(t - age, D);
        let m = r.int(0.0, 2.0);
        let u = (PI + W * born + m * TAU) / K;
        if u < DUST_U || u > len - DUST_TAIL {
            return;
        }
        let x = HEAD - u + r.range(-DUST_X, DUST_X) - r.range(DUST_DRIFT[0], DUST_DRIFT[1]) * age;
        let y = -0.5 - age * r.range(DUST_RISE[0], DUST_RISE[1]);
        let size = r.range(DUST_SIZE[0], DUST_SIZE[1]);
        sw.add(P::SMOKE, x, y, 0.0, 0.0, age, l, dust, size, 0, 0.0);
    });
    sw.draw(p, None);
}

pub fn draw_back(p: &mut Painter, time: f64, o: &Opts) {
    let t = shift(time, D, o.num("seed"));
    let c = fit(&o.ramp("palette"), 7);
    // a shadow along its length, softer under the humps
    let (amp, len) = (o.num("hump"), o.num("length"));
    let mut u = 2.0;
    while u <= len {
        let h = lift(u, t, amp, len);
        let r = radius(u, len);
        shadow(p, HEAD - u, -0.2, 2.2 + r * 0.4, 1.2, c[0], 0.5 * (1.0 - clamp01(h / 10.0)) + 0.1);
        u += 2.0;
    }
    shadow(p, HEAD + 2.0, -0.2, 5.0, 1.2, c[0], 0.35);
}
