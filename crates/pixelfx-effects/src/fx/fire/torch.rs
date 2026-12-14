// The tongue, lick, flame-puff, smoke and ember recipe is adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{burn, burn_reach, hot_first, BurnOpts, NoiseFor, TongueDef};
use pixelfx::core::bounds::box_reach;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Torch",
        desc: "A wall torch on an iron bracket: a licking flame leaping off a pitch-soaked wrap, licks and puffs torn off its tips, smoke, embers, a flickering light on the wall.",
        tags: &["fire", "torch", "prop", "light", "wall", "dungeon", "loop"],
        canvas: reach!(extent),
        duration: 2.0,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "wood": ["#0e080a", "#24130f", "#3b2216", "#5a3520", "#8a5a34", "#b9884f"],
            "iron": ["#0d0b12", "#1e1b26", "#363242", "#5b5566", "#8a8396"],
            "height": 20,
            "spread": 4,
            "puffs": 10,
            "licks": 5,
            "smoke": 7,
            "wind": 2,
            "embers": 7,
            "flames_glow": 1,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "height", label: "Flame height", group: "Flames", help: "How tall the flame leaps off the wrap.", kind: ControlKind::Num { min: 8.0, max: 36.0, step: 1.0 } },
            Control { key: "spread", label: "Flame width", group: "Flames", help: "How wide the flame spreads.", kind: ControlKind::Num { min: 2.0, max: 7.0, step: 0.5 } },
            Control { key: "puffs", label: "Flame puffs", group: "Flames", help: "Burning puffs shed from the flame tips.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "licks", label: "Flame licks", group: "Flames", help: "Little tongues torn off the tips.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "smoke", label: "Smoke density", group: "Smoke", help: "How much smoke rises off the torch.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "wind", label: "Wind", group: "Smoke", help: "Sideways drift of the smoke.", kind: ControlKind::Num { min: -10.0, max: 10.0, step: 0.5 } },
            Control { key: "embers", label: "Ember density", group: "Sparks", help: "Glowing embers drifting up.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("flames_glow", "Flames"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "wood", label: "Wood palette", group: "Colour", help: "Colours of the handle and wrap, dark to bright.", kind: ControlKind::Palette },
            Control { key: "iron", label: "Iron palette", group: "Colour", help: "Colours of the bracket, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 2.0;
const NL: NoiseFor = NoiseFor(D);
const BASE: f64 = -16.0;
// the flame: [x, y from the wrap's top, height share, half-width, back row?]
const TONGUES: [TongueDef; 5] = [
    [-1.9, -1.0, 0.74, 2.0, 1.0],
    [2.1, -1.0, 0.7, 2.0, 1.0],
    [-3.4, 0.5, 0.42, 1.6, 0.0],
    [3.6, 0.5, 0.46, 1.6, 0.0],
    [0.0, 0.0, 1.0, 2.9, 0.0],
];

// the bracket's plate, the handle, the ring round it and the wrap, as [x0, y0, x1, y1]
const PLATE: [f64; 4] = [-5.5, -5.5, 5.5, 11.5];
const HANDLE: [f64; 4] = [-3.0, -12.0, 3.0, 15.0];
const RING: [f64; 4] = [-3.0, -2.0, 4.0, 2.0];
const WRAP: [f64; 4] = [-6.0, BASE - 2.0, 6.0, -9.0];
// the bracket: a bevelled iron plate on the wall with two rivets, and a ring round the handle
fn plate(p: &mut Painter, i: &[u32], h: &[u32], fl: f64) {
    p.shade(PLATE[0], PLATE[1], PLATE[2], PLATE[3], |x, y, _| {
        if x < -5.0 || x > 5.0 || y < -5.0 || y > 11.0 {
            return i[0];
        }
        let rv = x.abs() < 0.6 && ((y + 3.5).abs() < 0.6 || (y - 9.5).abs() < 0.6);
        if rv {
            return mix(i[4], h[3], 0.35 * fl);
        }
        if y < -4.0 || x < -4.0 {
            return mix(i[3], h[4], 0.3 * fl);
        }
        if y > 10.0 || x > 4.0 {
            return i[1];
        }
        if y < 2.0 {
            i[2]
        } else {
            i[1]
        }
    });
}
fn handle(p: &mut Painter, w: &[u32]) {
    p.shade(HANDLE[0], HANDLE[1], HANDLE[2], HANDLE[3], |x, y, _| {
        let half = 1.3 + clamp01((14.0 - y) / 26.0) * 0.9;
        if x.abs() > half + 0.5 || y > 14.5 {
            return 0;
        }
        if x.abs() > half - 0.5 || y > 13.5 {
            return w[0];
        }
        let g = rand!((y / 3.0).floor(), js::round(x), 9);
        if x < -0.3 {
            if g < 0.3 {
                w[2]
            } else {
                w[4]
            }
        } else if g < 0.4 {
            w[1]
        } else {
            w[2]
        }
    });
}
fn ring(p: &mut Painter, i: &[u32], h: &[u32], fl: f64) {
    p.rect(RING[0], RING[1], RING[2] - RING[0], RING[3] - RING[1], i[0], 1.0);
    p.rect(-2.0, -1.0, 5.0, 1.0, mix(i[4], h[3], 0.3 * fl), 1.0);
    p.rect(-2.0, 0.0, 5.0, 1.0, i[2], 1.0);
}
// the head: rags bound with cord and soaked in pitch, flaring into a cup at the top, charred where it burns
// with embers breathing in the folds
fn wrap(p: &mut Painter, w: &[u32], i: &[u32], h: &[u32], t: f64, lit: bool) {
    p.shade(WRAP[0], WRAP[1], WRAP[2], WRAP[3], |x, y, _| {
        let v = (y - (BASE - 1.5)) / 7.5;
        let half = 4.6 - v * 1.9;
        if x.abs() > half + 0.5 || y < BASE - 1.5 || y > -9.5 {
            return 0;
        }
        let cord = (y - x * 0.6 + 40.0).floor() % 3.0 == 0.0;
        let hh = rand!(x.floor(), y.floor(), 31);
        let ember = !(x.abs() > half - 0.5 || y > -10.5) && v < 0.45 && hh < 0.42;
        if lit != ember {
            return 0;
        }
        if x.abs() > half - 0.5 || y > -10.5 {
            return w[0];
        }
        if v < 0.45 {
            if hh < 0.42 {
                let g = 0.5 + 0.5 * js::sin((t / D) * PI * 4.0 + hh * 40.0);
                return if g > 0.66 {
                    h[2]
                } else if g > 0.33 {
                    h[4]
                } else {
                    h[5]
                };
            }
            return if hh < 0.75 { w[0] } else { w[1] };
        }
        if cord {
            return i[2];
        }
        if x < -1.0 {
            w[3]
        } else if x < 1.5 {
            w[2]
        } else {
            w[1]
        }
    });
}

// what the fire and the light are set to by the options
fn burn_opts<'a>(o: &Opts, h: &'a [u32]) -> BurnOpts<'a> {
    let mut bo = BurnOpts::new(h, D, NL, o.num("seed"), o.num("height"));
    bo.x = 0.0;
    bo.y = BASE;
    bo.lean = 0.12;
    bo.spread = o.num("spread");
    bo.puffs = o.num("puffs");
    bo.licks = o.num("licks");
    bo.smoke = o.num("smoke");
    bo.smoke_size = 2.3;
    bo.smoke_life = [1.3, 2.1];
    bo.embers = o.num("embers");
    bo.glow = o.num("flames_glow");
    bo.wind = o.num("wind");
    bo
}

// the fire and its light on top of the bracket, handle and wrap
fn extent(o: &Opts) -> Extent {
    let fire = burn_reach(&TONGUES, &burn_opts(o, &[]));
    [PLATE, HANDLE, WRAP, RING].into_iter().map(|r| box_reach(r[0], r[1], r[2], r[3])).fold(fire, Extent::union)
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let w = fit(&o.ramp("wood"), 6);
    let i = fit(&o.ramp("iron"), 5);
    let s = o.num("seed");
    let fl0 = 0.74 + 0.16 * NL.at(t, 7.3, s + 1.0, 0.0) + 0.1 * NL.at(t, 19.0, s + 2.0, 0.0);
    plate(p, &i, &h, fl0);
    handle(p, &w);
    ring(p, &i, &h, fl0);
    // the wrap is dark except for the embers breathing in its folds, which light what is round them
    let mut mid = |p: &mut Painter, _fl: f64| {
        p.glowing(0.0, |p| wrap(p, &w, &i, &h, t, false));
        wrap(p, &w, &i, &h, t, true);
    };
    let mut bo = burn_opts(o, &h);
    bo.mid = Some(&mut mid);
    burn(p, t, &TONGUES, bo);
}
