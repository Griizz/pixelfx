// The tongue, lick, flame-puff, smoke, ember and spark recipe is adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, burn, burn_reach, drift, ember, floor_light, floor_light_reach, hot_first, looped, neg, spark, widen, BurnOpts, NoiseFor, Span, TongueDef, SPARK_R};
use pixelfx::core::bounds::{self, box_reach, halo_reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Brazier",
        desc: "An iron bowl on a tripod heaped with glowing coals and a big roaring fire, sparks and embers streaming up off it, light on the iron and the floor.",
        tags: &["fire", "brazier", "prop", "light", "sparks", "ambient", "loop"],
        canvas: reach!(extent),
        duration: 3.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "iron": ["#0b0910", "#1c1924", "#302c3a", "#4c4658", "#78708a"],
            "height": 32,
            "spread": 7,
            "puffs": 8,
            "licks": 4,
            "smoke": 14,
            "embers": 10,
            "sparks": 60,
            "flames_glow": 1,
            "sparks_glow": 1,
            "wind": 3,
            "seed": 8
        }"##,
        controls: &[
            Control { key: "height", label: "Flame height", group: "Flames", help: "How tall the fire stands above the bowl.", kind: ControlKind::Num { min: 12.0, max: 60.0, step: 1.0 } },
            Control { key: "spread", label: "Flame width", group: "Flames", help: "How wide the fire spreads across the bowl.", kind: ControlKind::Num { min: 3.0, max: 12.0, step: 0.5 } },
            Control { key: "puffs", label: "Flame puffs", group: "Flames", help: "Burning puffs shed from the flame tips.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "licks", label: "Flame licks", group: "Flames", help: "Little tongues torn off the tips.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("flames_glow", "Flames"),
            Control { key: "smoke", label: "Smoke density", group: "Smoke", help: "How much smoke rises off the fire.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "wind", label: "Wind", group: "Smoke", help: "Sideways drift of the smoke.", kind: ControlKind::Num { min: -10.0, max: 10.0, step: 0.5 } },
            Control { key: "embers", label: "Ember density", group: "Sparks", help: "Glowing embers drifting up.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Spark streams", group: "Sparks", help: "Sparks streaming up in the draught.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "iron", label: "Iron palette", group: "Colour", help: "Colours of the bowl and tripod, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 3.0;
const NL: NoiseFor = NoiseFor(D);
const RIM: f64 = -25.0;
const RX: f64 = 15.0;
const RY: f64 = 3.0;
// the fire: [x, y from the rim, height share, half-width, back row?]
const TONGUES: [TongueDef; 11] = [
    [-7.0, -1.5, 0.5, 2.0, 1.0],
    [7.2, -1.5, 0.55, 2.0, 1.0],
    [-3.0, -2.5, 0.84, 2.2, 1.0],
    [3.3, -2.5, 0.86, 2.2, 1.0],
    [-11.5, 0.5, 0.2, 1.5, 0.0],
    [11.5, 0.5, 0.22, 1.5, 0.0],
    [-8.3, 0.0, 0.34, 2.0, 0.0],
    [8.5, 0.0, 0.38, 2.0, 0.0],
    [-4.7, -0.5, 0.6, 2.8, 0.0],
    [4.9, -0.5, 0.64, 2.8, 0.0],
    [0.0, -1.0, 1.0, 3.6, 0.0],
];
// the tripod: its legs and feet
const STAND: [f64; 4] = [-15.0, -17.0, 15.0, 1.0];
// the floor light (x, y, rx, ry, strength), the light the fire throws on the floor with no drawn source
const FLOOR: (f64, f64, f64, f64, f64) = (0.0, 0.5, 40.0, 7.0, 0.32);
// the sparks: where they start (x, rise above the rim), speed, life, drift (wind, rise, drag x, y), the wobble's rate and reach
const SPARK_X: f64 = 8.0;
const SPARK_Y: Span = [4.0, 18.0];
const SPARK_VX: Span = [10.0, 40.0];
const SPARK_VY: Span = [70.0, 150.0];
const SPARK_LIFE: Span = [0.7, 1.7];
const SPARK_PULL: (f64, f64, f64) = (-22.0, 1.9, 1.9);
const SPARK_WAVE: Span = [1.8, 3.2];
const SPARK_WANDER: Span = [3.0, 8.0];
// the pixels of the sparks that can sit in one block of the halo's cells: a streak's length, one for each spark alight
const SPARK_PX: f64 = 10.0;

// the tripod: two legs splayed out and one coming at us, curled feet, a ring holding them together
fn stand(p: &mut Painter, i: &[u32], h: &[u32], fl: f64) {
    let leg = |p: &mut Painter, x0: f64, y0: f64, x1: f64, y1: f64| {
        p.line(x0, y0, x1, y1, i[0], 1.0);
        p.line(x0 + 1.0, y0, x1 + 1.0, y1, i[2], 1.0);
        p.line(x0 + 2.0, y0, x1 + 2.0, y1, i[0], 1.0);
    };
    // the ring: its far half behind the front leg
    p.ellipse(0.0, -9.0, 9.0, 1.8, |d: f64, _: f64| if d > 0.6 { i[2] } else { 0 }, 1.0);
    leg(p, -6.0, -17.0, -12.0, -1.0);
    leg(p, 4.0, -17.0, 10.0, -1.0);
    p.rect(-14.0, -1.0, 5.0, 1.0, i[2], 1.0);
    p.rect(-15.0, 0.0, 6.0, 1.0, i[0], 1.0);
    p.px(-15.0, -1.0, i[3]);
    p.rect(9.0, -1.0, 5.0, 1.0, i[2], 1.0);
    p.rect(9.0, 0.0, 6.0, 1.0, i[0], 1.0);
    p.px(13.0, -1.0, i[3]);
    p.rect(-1.0, -16.0, 3.0, 15.0, i[0], 1.0);
    p.rect(0.0, -16.0, 1.0, 15.0, mix(i[3], h[4], 0.15 * fl), 1.0);
    p.rect(-2.0, -1.0, 5.0, 1.0, i[2], 1.0);
    p.rect(-2.0, 0.0, 5.0, 1.0, i[0], 1.0);
    p.ellipse(
        0.0,
        -9.0,
        9.0,
        1.8,
        |d: f64, a: f64| {
            if js::sin(a) > 0.0 && d > 0.55 {
                if d > 0.85 {
                    i[0]
                } else {
                    i[3]
                }
            } else {
                0
            }
        },
        1.0,
    );
}

// the bowl, front half: a band of rivets under a rim lit by the fire, rounding down to a dark belly
fn bowl(p: &mut Painter, i: &[u32], h: &[u32], fl: f64) {
    p.shade(-RX - 1.0, RIM - 1.0, RX + 1.0, RIM + 9.0, |x, y, _| {
        let v = (y - RIM) / 9.0;
        let hw = RX * js::max(0.0, 1.0 - v * v * 0.9).sqrt() - (if v > 0.5 { (v - 0.5) * 6.0 } else { 0.0 });
        if x.abs() > hw + 0.5 || y < RIM {
            return 0;
        }
        if x.abs() > hw - 0.5 || v > 0.92 {
            return i[0];
        }
        if y < RIM + 1.0 {
            return mix(i[3], h[4], 0.5 * fl);
        }
        if y < RIM + 2.0 {
            return i[2];
        }
        if y < RIM + 3.0 {
            return if js::round(x) % 4.0 == 0.0 { mix(i[4], h[4], 0.25 * fl) } else { i[0] };
        }
        if x < -RX * 0.45 {
            i[2]
        } else if x < RX * 0.25 {
            i[1]
        } else {
            i[0]
        }
    });
}

// coals heaped in the bowl, showing over the rim, breathing in the heat
// `lit`: only the glowing lumps, which light what is round them; otherwise the whole heap
fn coals(p: &mut Painter, i: &[u32], h: &[u32], t: f64, s: f64, lit: bool) {
    p.shade(-RX, RIM - 6.0, RX, RIM + 1.0, |x, y, _| {
        // a mound: highest in the middle, standing proud of the rim
        let top = RIM - 1.0 - 4.0 * js::max(0.0, 1.0 - js::pow(x / (RX - 1.0), 2.0));
        if y < top || y > RIM + 0.5 || x.abs() > RX - 0.5 {
            return 0;
        }
        let lump = rand!(((x + y.floor() * 1.5) / 3.0).floor(), (y / 2.0).floor(), s + 20.0);
        let edge = y < top + 1.0;
        // the gaps between lumps stay dark; the lumps breathe, hottest deep in the heap
        if rand!(x.floor(), y.floor(), s + 21.0) < 0.16 || (edge && lump < 0.3) {
            return if lit { 0 } else { i[0] };
        }
        let g = (0.5 + 0.5 * js::sin((t / D) * PI * 4.0 + lump * 40.0)) * (if edge { 0.7 } else { 1.0 });
        if g > 0.72 {
            h[2]
        } else if g > 0.5 {
            h[3]
        } else if g > 0.3 {
            h[4]
        } else if g > 0.15 {
            h[5]
        } else {
            h[6]
        }
    });
}

struct Spk {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    a: f64,
    w: f64,
    m: f64,
    big: bool,
}

// the fire's settings from the options; `h` the palette
fn burn_opts<'a>(o: &Opts, h: &'a [u32]) -> BurnOpts<'a> {
    let mut bo = BurnOpts::new(h, D, NL, o.num("seed"), o.num("height"));
    bo.x = 0.0;
    bo.y = RIM;
    bo.lean = 0.1;
    bo.spread = o.num("spread");
    bo.puffs = o.num("puffs");
    bo.licks = o.num("licks");
    bo.smoke = o.num("smoke");
    bo.smoke_size = 3.0;
    bo.smoke_life = [1.6, 2.4];
    bo.embers = o.num("embers");
    bo.glow = o.num("flames_glow");
    bo.wind = o.num("wind");
    bo
}

// the tripod, the bowl with its coals, the fire, the sparks streaming off it and the light
fn extent(o: &Opts) -> Extent {
    let (fg, sg) = (o.num("flames_glow"), o.num("sparks_glow"));
    let mut e = [STAND, [-RX - 1.0, RIM - 1.0, RX + 1.0, RIM + 9.0], [-RX, RIM - 6.0, RX, RIM + 1.0]].into_iter().map(|r| box_reach(r[0], r[1], r[2], r[3])).fold(burn_reach(&TONGUES, &burn_opts(o, &[])), Extent::union);
    e = e.union(floor_light_reach(FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, FLOOR.4 * fg));
    if o.num("sparks") > 0.0 {
        let b = bounds::drift(&Fly::over([-SPARK_X, SPARK_X], [RIM - SPARK_Y[1], RIM - SPARK_Y[0]], [-SPARK_VX[1], SPARK_VX[1]], neg(SPARK_VY), SPARK_LIFE[1]), [0.0; 2], [SPARK_PULL.0; 2], SPARK_PULL.1, SPARK_PULL.2);
        let sparks = widen(b, 2.0 * SPARK_WANDER[1], 0.0).grow(SPARK_R);
        e = e.union(sparks).union(halo_reach(sparks, SPARK_PX * o.num("sparks") * SPARK_LIFE[1] / D, sg));
    }
    e
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let i = fit(&o.ramp("iron"), 5);
    let s = o.num("seed");
    let fl = 0.74 + 0.16 * NL.at(t, 7.3, s + 1.0, 0.0) + 0.1 * NL.at(t, 19.0, s + 2.0, 0.0);
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let sparks = [h[1], h[2], h[4], h[5]];
    let emb = [h[1], h[2], h[4], h[6]];
    floor_light(p, FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, glow, FLOOR.4 * fl * o.num("flames_glow"));
    stand(p, &i, &h, fl);
    // the back of the rim, behind the fire
    p.ellipse(
        0.0,
        RIM,
        RX,
        RY,
        |d: f64, a: f64| {
            if js::sin(a) < 0.0 && d > 0.7 {
                if d > 0.88 {
                    i[0]
                } else {
                    mix(i[3], h[4], 0.3 * fl)
                }
            } else {
                0
            }
        },
        1.0,
    );
    let mut mid = |p: &mut Painter, _fl: f64| {
        // the bowl is dark; only the coals' lumps light what is round them
        coals(p, &i, &h, t, s, true);
        p.glowing(0.0, |p| {
            coals(p, &i, &h, t, s, false);
            bowl(p, &i, &h, fl);
        });
    };
    let mut bo = burn_opts(o, &h);
    bo.mid = Some(&mut mid);
    burn(p, t, &TONGUES, bo);
    // sparks streaming up in the draught: fast streaks that slow, wander and cool to embers high above
    p.glowing(o.num("sparks_glow"), |p| looped(
        t,
        D,
        o.num("sparks") as usize,
        s + 600.0,
        |r, _| {
            let side = r.range(-1.0, 1.0);
            let x = side * SPARK_X;
            let y = RIM - between(r, SPARK_Y);
            let vx = side * between(r, SPARK_VX);
            let vy = -between(r, SPARK_VY);
            let life = between(r, SPARK_LIFE);
            let a = r.range(0.0, 6.3);
            let w = between(r, SPARK_WAVE);
            let m = between(r, SPARK_WANDER);
            let big = r.chance(0.12);
            Spk { x, y, vx, vy, life, a, w, m, big }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, vx, vy] = drift(q.x, q.y, q.vx, q.vy, age, 0.0, SPARK_PULL.0, SPARK_PULL.1, SPARK_PULL.2);
            let k = 1.0 - age / q.life;
            // they bend and wander as the draught slows them
            let wob = q.m * (js::sin(age * q.w + q.a) - js::sin(q.a)) * js::min(1.0, age * 1.5);
            let wv = q.m * q.w * js::cos(age * q.w + q.a) * js::min(1.0, age * 1.5);
            if js::hypot(vx + wv, vy) > 40.0 {
                spark(p, x + wob, y, vx + wv, vy, k, &sparks);
            } else {
                ember(p, x + wob, y, k, if q.big { 2.0 } else { 1.0 }, &emb, age * 40.0 + q.a);
            }
        },
    ));
}
