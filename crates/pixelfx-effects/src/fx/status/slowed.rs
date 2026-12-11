use super::lib_::{actor_box, shape};
use pixelfx::core::bounds::{self, glow_radius, glow_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Slowed",
        desc: "Dragged through time: a glassy clock dial behind the head ticks round in heavy steps, flashing with each, while drops sink in slow motion and spread slow rings.",
        tags: &["status", "slow", "time", "clock", "debuff", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#081a24", "#0e3446", "#165a6e", "#2a8a9a", "#52bcc4", "#9ee6e0", "#e2fff8", "#ffffff"],
            "ticks": 4,
            "dial": 18,
            "drops": 6,
            "drag": 2,
            "film": 0.08,
            "seed": 7
        }"##,
        controls: &[
            Control { key: "ticks", label: "Ticks per loop", group: "Clock", help: "How many heavy steps the hand takes per cycle.", kind: ControlKind::Count { min: 2, max: 8 } },
            Control { key: "dial", label: "Dial size", group: "Clock", help: "Radius of the clock dial, in pixels.", kind: ControlKind::Num { min: 10.0, max: 20.0, step: 1.0 } },
            Control { key: "drops", label: "Slow drops", group: "Drops", help: "Drops sinking in slow motion.", kind: ControlKind::Count { min: 2, max: 12 } },
            Control { key: "drag", label: "Time drag", group: "Body", help: "How far the body's after-image lags behind on each tick.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.5 } },
            Control { key: "film", label: "Cold film", group: "Body", help: "How strongly a cold film of time covers the body.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.02 } },
            Control { key: "palette", label: "Time colours", group: "Colour", help: "Teal ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let s1 = pose! { turn: 0.3, lean: 3, crouch: 3, ffx: 11, ffy: -5, fbx: -9, fby: -5, toeB: true, fx: -5, fy: -19, bx: 11, by: -26 };
    let s2 = pose! { turn: 0.3, lean: 3, crouch: 3, ffx: -9, ffy: -5, toeF: true, fbx: 11, fby: -5, fx: 13, fy: -26, bx: -4, by: -19 };
    Act { on_body: true, poses: Some(vec![key(0.0, s1.clone()), key(1.2, s2), key(2.4, s1)]), ..Act::DEFAULT }
}

// the dial hangs `DIAL_Y` below the head's top; its face glow (over the radius, strength, flash swell), rim glow
// (width, strength, flash swell), and the flash ring (out past the rim, out more as it fades; glow width, strength);
// the after-image trails `LAG_X` behind the body
const DIAL_Y: f64 = 3.0;
const FACE_GLOW: (f64, f64, f64) = (8.0, 0.14, 0.2);
const RIM_GLOW: (f64, f64, f64) = (3.0, 0.12, 0.35);
const FLASH: (f64, f64) = (2.0, 10.0);
const FLASH_GLOW: (f64, f64) = (3.0, 0.3);
const LAG_X: f64 = 1.0;
// drops: across, start height down from the head, glow (radius, strength); the ring they spread on the floor: radius
// (start, spread) and glow (over the radius, strength)
const DROP_X: (f64, f64) = (10.0, 17.0);
const DROP_Y: (f64, f64) = (6.0, 22.0);
const DROP_GLOW: (f64, f64) = (4.0, 0.3);
const SPREAD: (f64, f64) = (1.0, 7.0);
const SPREAD_GLOW: (f64, f64) = (4.0, 0.12);

// the dial behind the head with its glows and flash ring, the body's after-image, and drops sinking by the body to
// spread rings on the floor
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let rad = o.num("dial");
    let cy = a.y + DIAL_Y;
    let flash = rad + FLASH.0 + FLASH.1 + glow_radius(FLASH_GLOW.0, FLASH_GLOW.1);
    let dial = bounds::reach(0.0, cy, flash.max(rad + 1.0))
        .union(glow_reach(0.0, cy, rad + FACE_GLOW.0, FACE_GLOW.1 + FACE_GLOW.2))
        .union(bounds::reach(0.0, cy, rad + glow_radius(RIM_GLOW.0, RIM_GLOW.1 + RIM_GLOW.2)));
    let x = [-DROP_X.1 - 1.0, DROP_X.1];
    let ring = rect([-SPREAD.0 - SPREAD.1, SPREAD.0 + SPREAD.1], [-1.5, -0.5]).grow(1.0).union(glow_reach(0.0, -1.0, SPREAD_GLOW.0 + SPREAD.0 + SPREAD.1, SPREAD_GLOW.1));
    actor_box(a)
        .union(dial)
        .union(sweep(actor_box(a), [-LAG_X - js::round(o.num("drag")), -LAG_X], [0.0; 2]))
        .union(sweep(glow_reach(0.0, 0.0, DROP_GLOW.0, DROP_GLOW.1), x, [a.y + DROP_Y.0, 0.0]))
        .union(rect(x, [a.y + DROP_Y.0 - 1.0, 0.0]).grow(1.0))
        .union(sweep(ring, [-DROP_X.1, DROP_X.1], [0.0; 2]))
}

struct Hand {
    ang: f64,
    flash: f64,
}

// the hand's angle: it waits, pulls back a little, snaps a quarter turn, overshoots and settles
fn hand(t: f64, ticks: f64) -> Hand {
    let step = D / ticks;
    let k = (t / step).floor();
    let ph = (t - k * step) / step;
    let base = -PI / 2.0 + (k * TAU) / ticks;
    let q = TAU / ticks;
    if ph < 0.62 {
        return Hand { ang: base, flash: 0.0 };
    }
    if ph < 0.72 {
        return Hand { ang: base - 0.1 * js::sin(((ph - 0.62) / 0.1) * PI * 0.5), flash: 0.0 };
    }
    let s = (ph - 0.72) / 0.28;
    let snap = ease::out_back_s(clamp(s / 0.35, 0.0, 1.0), 2.2);
    let wob = js::exp(-s * 6.0) * js::sin(s * 22.0) * 0.05;
    Hand { ang: base - 0.1 * (1.0 - clamp(s / 0.2, 0.0, 1.0)) + q * snap + wob, flash: js::exp(-s * 5.0) }
}
// the flash of the last tick, still fading after the hand has settled
fn afterglow(t: f64, ticks: f64) -> f64 {
    let step = D / ticks;
    let s = (((t - step * 0.72) % step) + step) % step;
    js::exp(-s * 4.0)
}

fn dial(p: &mut Painter, c: &[u32], cx: f64, cy: f64, t: f64, rad: f64, ticks: f64) {
    let h = hand(t, ticks);
    let fl = js::max(h.flash, afterglow(t, ticks));
    // a glassy face, lit from the top left
    p.disc(cx, cy, rad - 1.0, c[2], 0.2);
    p.disc(cx - rad * 0.25, cy - rad * 0.3, rad * 0.5, c[4], 0.08);
    // the rim: a dark edge, a bright band, a thin inner line
    p.ring(cx, cy, rad + 1.0, 1.0, c[0], 1.0);
    let (c4, c5, c6, c7) = (c[4], c[5], c[6], c[7]);
    p.ring(
        cx,
        cy,
        rad,
        2.0,
        |v: f64, ang: f64| {
            if js::sin(ang + 0.8) < -0.3 {
                if fl > 0.4 {
                    c7
                } else {
                    c6
                }
            } else if v > 0.5 {
                c5
            } else {
                c4
            }
        },
        1.0,
    );
    p.ring(cx, cy, rad - 3.5, 1.0, c[3], 0.6);
    // the minute dots, then the hour marks, the quarters longer and brighter
    for i in 0..60 {
        if i % 5 == 0 {
            continue;
        }
        let a = (i as f64 / 60.0) * TAU;
        p.dot(cx + js::cos(a) * (rad - 2.6), cy + js::sin(a) * (rad - 2.6), c[4], 0.8);
    }
    for i in 0..12 {
        let a = (i as f64 / 12.0) * TAU;
        let big = i % 3 == 0;
        let r0 = rad - 2.5;
        let r1 = rad - if big { 6.0 } else { 4.5 };
        let co = js::cos(a);
        let s = js::sin(a);
        p.line(cx + co * r0, cy + s * r0, cx + co * r1, cy + s * r1, if big { c[6] } else { c[5] }, 1.0);
    }
    // the hands: a short one that only shudders, a long heavy one that ticks
    let shud = h.flash * js::sin(t * 60.0) * 0.06;
    let ha = -PI / 2.0 + 2.2 + shud;
    p.beam(cx, cy, cx + js::cos(ha) * rad * 0.5, cy + js::sin(ha) * rad * 0.5, 2.2, c[5], 1.0);
    let tx = cx + js::cos(h.ang) * (rad - 4.0);
    let ty = cy + js::sin(h.ang) * (rad - 4.0);
    p.beam(cx, cy, tx, ty, 2.4, |u: f64, _: f64| if u > 0.8 { c7 } else { c6 }, 1.0);
    p.circle(cx, cy, 2.0, c[6], 1.0);
    p.px(cx, cy, c[1]);
    // light: the face glows, the rim flares as each tick lands, a ripple runs out from it
    p.glow(cx, cy, rad + FACE_GLOW.0, c[4], FACE_GLOW.1 + FACE_GLOW.2 * fl);
    p.glow_ring(cx, cy, rad, RIM_GLOW.0, c[5], RIM_GLOW.1 + RIM_GLOW.2 * fl);
    p.glow(tx, ty, 5.0, c[6], 0.3 + 0.3 * h.flash);
    if h.flash > 0.02 {
        let s = 1.0 - h.flash;
        p.ring(cx, cy, rad + FLASH.0 + FLASH.1 * s, 1.0, c[5], h.flash);
        p.glow_ring(cx, cy, rad + FLASH.0 + FLASH.1 * s, FLASH_GLOW.0, c[4], FLASH_GLOW.1 * h.flash);
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let a = o.actor().unwrap();
    p.on(Layer::Base);
    let ticks = o.num("ticks");
    dial(p, &c, 0.0, a.y + DIAL_Y, t, o.num("dial"), ticks);
    // the body lags behind itself: an after-image of its outline, dragged a step back after every tick
    let lag = afterglow(t, ticks);
    if lag > 0.05 {
        p.outline(&a.mask, a.x - LAG_X - js::round(o.num("drag") * lag), a.y, c[5], 0.55 * lag);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let a = o.actor().unwrap();
    let s = shape(a);
    let ticks = o.num("ticks");
    let fl = js::max(hand(t, ticks).flash, afterglow(t, ticks));
    let film = o.num("film");
    // a cold film of time over the body, thickening with each tick
    for &[mx, my] in &s.body {
        p.blend(a.x + mx, a.y + my, c[5], film + 0.12 * fl);
    }
    // drops sinking in slow motion, ghosts trailing them, slow rings where they reach the floor
    cycle(t, D, o.num("drops") as usize, o.num("seed") + 3.0, |r: &Rng| r.range(1.6, 2.2), |age, life, r, _| {
        let side = if r.next() < 0.5 { -1.0 } else { 1.0 };
        let x = side * r.range(DROP_X.0, DROP_X.1);
        let y0 = a.y + r.range(DROP_Y.0, DROP_Y.1);
        let v0 = r.range(18.0, 30.0);
        let k = 1.1;
        let y_at = |g: f64| y0 + (v0 * (1.0 - js::exp(-k * g))) / k + 4.0 * g;
        let y = y_at(age);
        let u = age / life;
        if y < -1.0 {
            p.on(Layer::Base);
            for [lag, al] in [[0.22, 0.35], [0.11, 0.6]] {
                if age > lag {
                    p.dot(x, y_at(age - lag), c[4], al);
                }
            }
            p.px(x, y - 1.0, c[5]);
            p.px(x, y, c[6]);
            p.px(x, y + 1.0, c[5]);
            p.px(x - 1.0, y + 1.0, c[4]);
            p.px(x - 1.0, y, c[7]);
            p.glow(x, y, DROP_GLOW.0, c[5], DROP_GLOW.1 * (1.0 - u));
        } else {
            p.on(Layer::Back);
            // it reached the floor: a slow ring spreads and fades
            let mut g = age;
            while g > 0.0 && y_at(g) >= -1.0 {
                g -= 0.02;
            }
            let s = clamp((age - g) / 0.9, 0.0, 1.0);
            if s < 1.0 {
                // two crests running apart along the floor, a faint far edge behind them
                let rx = SPREAD.0 + SPREAD.1 * s.sqrt();
                let col = if s < 0.3 { c[6] } else { c[5] };
                for sd in [-1.0, 1.0] {
                    p.line(x + sd * rx, -0.5, x + sd * (rx - 1.5), -0.5, col, (1.0 - s) * 1.2);
                }
                let mut dx = -rx + 2.0;
                while dx <= rx - 2.0 {
                    p.dot(x + dx, -1.5, c[4], (1.0 - s) * 0.5 * (1.0 - dx.abs() / rx));
                    dx += 1.0;
                }
                p.glow(x, -1.0, SPREAD_GLOW.0 + rx, c[4], SPREAD_GLOW.1 * (1.0 - s));
            }
        }
    });
}
