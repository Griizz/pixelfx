// The banded fog (a baked tiling noise, warped, cut into a few translucent tones with Bayer edges, a lit crest
// wherever a band's top meets thinner fog) is adapted from Sprite Fusion's open-source fog
// (https://www.spritefusion.com/pixel-art-vfx/fog), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bayer, field, rows, sample};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fog",
        desc: "Slow banks of moonlit fog at three depths drift past each other, crests catching the light, while thin streaks of mist slide by in front.",
        tags: &["weather", "fog", "mist", "haze", "night", "ambient", "loop"],
        size: [320.0, 180.0],
        origin: [160.0, 170.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#14121e", "#24213a", "#363250", "#4f4a6c", "#6d688b", "#918cab", "#bdb8d4", "#ece8f6"],
            "far": true,
            "mid": true,
            "near": true,
            "density": 1,
            "turbulence": 1,
            "breathing": 1,
            "streaks": 1,
            "moonlight": 1,
            "seed": 5
        }"##,
        layers: &[Layer::Front, Layer::Light],
        steps: &[("density", Step::Num(0.05)), ("turbulence", Step::Num(0.05)), ("breathing", Step::Num(0.1)), ("streaks", Step::Num(0.05)), ("moonlight", Step::Num(0.05))],
        controls: &[
            Control { key: "far", label: "Far bank", group: "Banks", help: "Show the far bank of fog.", kind: ControlKind::Flag },
            Control { key: "mid", label: "Middle bank", group: "Banks", help: "Show the middle bank of fog.", kind: ControlKind::Flag },
            Control { key: "near", label: "Near bank", group: "Banks", help: "Show the near bank of fog.", kind: ControlKind::Flag },
            Control { key: "density", label: "Density", group: "Banks", help: "How thick and opaque the fog is.", kind: ControlKind::Num { min: 0.3, max: 2.0, step: 0.05 } },
            Control { key: "turbulence", label: "Turbulence", group: "Banks", help: "How much the fog is warped into blobs and swirls.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "breathing", label: "Breathing", group: "Banks", help: "How much the tops of the banks rise and fall.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "streaks", label: "Mist streaks", group: "Mist", help: "Thin streaks of mist sliding past in front.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "moonlight", label: "Moonlight", group: "Light", help: "How brightly the crests and dense fog catch the moon.", kind: ControlKind::Num { min: 0.2, max: 3.0, step: 0.05 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Ramp of the fog, dark to moonlit.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 12.0;
const W: usize = 320;
const T: [f64; 3] = [0.3, 0.5, 0.7];
const BW: f64 = 0.06;
// far to near: where each bank's top thins out (top..base), how far down it reaches, noise scale, tiles a loop,
// how opaque, tones [thin, body, dense], crest tone
struct Bank {
    top: f64,
    base: f64,
    bot: f64,
    sx: f64,
    sy: f64,
    lap: f64,
    alpha: f64,
    tone: [usize; 3],
    crest: usize,
    warp: f64,
    crest_from: usize,
}
const BANKS: [Bank; 3] = [
    Bank { top: -84.0, base: -40.0, bot: -20.0, sx: 1.6, sy: 2.2, lap: 1.0, alpha: 0.24, tone: [2, 3, 4], crest: 5, warp: 16.0, crest_from: 3 },
    Bank { top: -62.0, base: -24.0, bot: -2.0, sx: 1.0667, sy: 2.5, lap: 1.0, alpha: 0.3, tone: [2, 3, 4], crest: 5, warp: 22.0, crest_from: 2 },
    Bank { top: -42.0, base: -8.0, bot: 10.0, sx: 0.8, sy: 2.8, lap: 1.0, alpha: 0.36, tone: [2, 3, 5], crest: 6, warp: 28.0, crest_from: 1 },
];

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    p.on(Layer::Front);
    if o.flag("far") {
        bank(p, t, s, &c, 0, o);
    }
    if o.flag("mid") {
        bank(p, t, s, &c, 1, o);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    p.on(Layer::Front);
    if o.flag("near") {
        bank(p, t, s, &c, 2, o);
    }
    streaks(p, t, s, &c, true, o);
}

fn bank(p: &mut Painter, t: f64, s: f64, c: &[u32], n: usize, o: &Opts) {
    let (dn, tb, ba, ml) = (o.num("density"), o.num("turbulence"), o.num("breathing"), o.num("moonlight") as f32);
    let b = &BANKS[n];
    let nf = n as f64;
    let f = field(s * 7.0 + nf, 256, 128, &[4, 8, 16, 32]);
    let g = field(s * 7.0 + 11.0, 256, 128, &[4, 8, 16]);
    let drift = (256.0 * b.lap * t) / D;
    let boil = (128.0 * t) / D;
    // Float32Arrays in JS
    let mut prev1 = [0.0f32; W];
    let mut prev2 = [0.0f32; W];
    let mut br = [0.0f32; W];
    let mut warp = [0.0f32; W];
    let tones = b.tone.map(|i| c[i]);
    let crest = mix(c[b.crest], WHITE, 0.12 + 0.08 * nf);
    // the fog breathes: its top rises and falls a little along its length
    for (i, v) in br.iter_mut().enumerate() {
        *v = (2.0 * ba * js::sin((TAU * t) / D + (i as f64 - 160.0) * 0.006 + nf * 1.7)) as f32;
    }
    rows(p, &EFFECT.meta, b.top - 2.0, b.bot, |y, r| {
        let prof = smooth(b.top, b.base, y) * (1.0 - smooth(b.bot - (if b.bot < 10.0 { 14.0 } else { 4.0 }), b.bot + 1.0, y));
        let mut i = 0;
        while i < W {
            let v = (sample(&g, i as f64 * 0.35 + nf * 70.0, y * 0.5 + boil) - 0.5) as f32;
            warp[i] = v;
            warp[i + 1] = v;
            i += 2;
        }
        for i in 0..W {
            let x = i as f64 - 160.0 + 0.5;
            let w = warp[i] as f64;
            // the noise is pushed hard and clamped so it, not the height, shapes the fog: blobs, not stripes
            let nn = clamp((sample(&f, x * b.sx + drift + w * b.warp * tb, (y + br[i] as f64) * b.sy + w * 8.0 * tb) - 0.5) * 2.6 + 0.5, 0.0, 1.0) - 0.5;
            let fv = if prof <= 0.01 { 0.0 } else { (prof * 0.72 + nn * 0.95) * (0.6 + 0.5 * prof) };
            let above = prev2[i] as f64;
            prev2[i] = prev1[i];
            prev1[i] = fv as f32;
            if fv <= T[0] {
                continue;
            }
            let th = bayer(i as f64, y) * BW;
            let band = if fv > T[2] + th {
                2
            } else if fv > T[1] + th {
                1
            } else {
                0
            };
            let solid = if fv > T[2] {
                2
            } else if fv > T[1] {
                1
            } else {
                0
            };
            // a lit crest, one pixel thick, where this band's top meets thinner fog
            if solid >= b.crest_from && above < T[solid] {
                r.c[i] = crest;
                r.a[i] = (b.alpha * dn * 0.95) as f32;
                r.l[i] = c[6];
                r.k[i] = 0.07 * ml;
            } else {
                // dense fog scatters the most moonlight: it's the brightest part, with a little glow
                r.c[i] = tones[band];
                r.a[i] = (b.alpha * dn * (0.55 + 0.25 * band as f64)) as f32;
                if band == 2 {
                    r.l[i] = c[5];
                    r.k[i] = (0.03 + 0.02 * nf) as f32 * ml;
                }
            }
            r.b[i] = 1;
        }
    });
}

// thin streaks of mist sliding by faster than the banks, a few behind the near bank and a few in front
fn streaks(p: &mut Painter, t: f64, s: f64, c: &[u32], front: bool, o: &Opts) {
    let (st, ml) = (o.num("streaks"), o.num("moonlight") as f32);
    // one tile a loop: the back streaks slide at 43 px/s, the front ones at 53
    let ff = if front { 1.0 } else { 0.0 };
    let f = field(s * 7.0 + 20.0 + ff, 256, 128, &[4, 8, 16, 32]);
    let drift = (256.0 * t) / D;
    let sx = if front { 0.4 } else { 0.5 };
    let y0 = if front { -40.0 } else { -96.0 };
    let y1 = if front { 6.0 } else { -30.0 };
    rows(p, &EFFECT.meta, y0, y1, |y, r| {
        let env = smooth(y0, y0 + 10.0, y) * (1.0 - smooth(y1 - 10.0, y1, y));
        for i in 0..W {
            let x = i as f64 - 160.0 + 0.5;
            let s = (sample(&f, x * sx + drift, y * 6.5 + 30.0) - 0.64) * 3.0 * env * st;
            if s <= 0.05 {
                continue;
            }
            r.c[i] = if s > 0.35 { c[5] } else { c[4] };
            r.a[i] = js::min(0.4, s) as f32;
            r.b[i] = 1;
            r.l[i] = c[5];
            r.k[i] = (s * 0.05) as f32 * ml;
        }
    });
}
