// The specks of white, cyan and magenta a body breaks into follow Sprite Fusion's open-source blink
// (https://www.spritefusion.com/pixel-art-vfx/movement), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{rect, screen_meta, Clip, H, W};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "Glitch wipe",
        desc: "Torn bands of black stutter across the screen, freezing and jerking back, their ragged edges split into magenta and cyan ghosts spitting data slivers; then they tear on through.",
        tags: ["glitch", "digital", "rgb", "bands", "wipe"],
        duration: 1.8,
        // palette: PAL.cyber
        options: r##"{ "color": "#0b0a10", "seed": 1, "palette": ["#041418", "#08303a", "#0c5260", "#108088", "#18b4b0", "#4ce8d8", "#b4fff0", "#ffffff"], "split": "#ff2d6f", "thickness": 1, "freeze": 0.22, "jerk": 0.12, "slip": 0.12, "ragged": 6, "specks": 0.55, "slivers": 4, "blocks": 0.35, "glow": 1 }"##,
        controls: &[
            Control { key: "thickness", label: "Band thickness", group: "Bands", help: "Scales how thick the torn bands are.", kind: ControlKind::Num { min: 0.5, max: 2.5, step: 0.1 } },
            Control { key: "freeze", label: "Freeze chance", group: "Stutter", help: "Chance that a tick holds the last position.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "jerk", label: "Jerk back", group: "Stutter", help: "How far a band jerks back and forth.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.01 } },
            Control { key: "slip", label: "Slip chance", group: "Stutter", help: "Chance a moving band slips sideways on a tick.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "ragged", label: "Ragged edge", group: "Edge", help: "How torn each row of the edge is, in pixels.", kind: ControlKind::Num { min: 0.0, max: 16.0, step: 1.0 } },
            Control { key: "specks", label: "Specks", group: "Edge", help: "Density of the specks crackling round the edge.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "slivers", label: "Data slivers", group: "Edge", help: "Slivers of light spat off each edge.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "blocks", label: "Broken tiles", group: "Edge", help: "Chance of a corrupted tile outline near an edge.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the glow along the torn edges.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "color", label: "Band colour", group: "Colour", help: "Colour of the torn bands.", kind: ControlKind::Color },
            Control { key: "split", label: "Ghost colour", group: "Colour", help: "Colour of the split ghost beside each edge.", kind: ControlKind::Color },
            Control { key: "palette", label: "Glitch palette", group: "Colour", help: "Cyan ghost and speck colours, dark to bright.", kind: ControlKind::Palette },
        ],
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const TICK: f64 = 1.0 / 18.0;
const IN0: f64 = 0.03;
const IN1: f64 = 0.78;
const OUT0: f64 = 0.98;
const OUT1: f64 = 1.66;

struct Band {
    i: f64,
    y: f64,
    h: f64,
    dir: f64,
    off: f64,
    t0: f64,
    t1: f64,
    o0: f64,
    o1: f64,
}

// the bands: torn strips of different thickness. Neighbours move together in chunks (their timing follows a
// smooth noise down the screen), mostly left to right, now and then one from the other side
// (JS caches them per seed; they are a pure function of the seed)
fn bands(seed: f64, th: f64) -> Vec<Band> {
    let mut out = Vec::new();
    let mut y = 0.0;
    let mut i = 0.0;
    while y < H {
        let r = rand!(i, seed);
        let h = js::min(
            H - y,
            if r < 0.4 {
                (5.0 + (rand!(i, seed + 1.0) * 6.0).floor()) * th
            } else if r < 0.85 {
                (10.0 + (rand!(i, seed + 1.0) * 10.0).floor()) * th
            } else {
                (20.0 + (rand!(i, seed + 1.0) * 12.0).floor()) * th
            },
        );
        let a = clamp01(0.5 + 0.55 * noise(y / 40.0, seed + 9.0) + (rand!(i, seed + 2.0) - 0.5) * 0.25);
        let b = clamp01(0.5 + 0.55 * noise(y / 40.0, seed + 19.0) + (rand!(i, seed + 3.0) - 0.5) * 0.25);
        let span = 0.32 + rand!(i, seed + 6.0) * 0.12;
        out.push(Band {
            i,
            y,
            h,
            dir: if rand!(i, seed + 4.0) < 0.82 { 1.0 } else { -1.0 },
            off: rand!(i, seed + 5.0),
            t0: IN0 + a * (IN1 - IN0 - span),
            t1: IN0 + a * (IN1 - IN0 - span) + span,
            o0: OUT0 + b * (OUT1 - OUT0 - span),
            o1: OUT0 + b * (OUT1 - OUT0 - span) + span,
        });
        y += h;
        i += 1.0;
    }
    out
}

// how far a band has torn at t: it moves only on ticks, by uneven jumps, sometimes freezing, sometimes
// jerking back a little, but it always starts at 0 and ends at 1
fn tear(b: &Band, t: f64, t0: f64, t1: f64, salt: f64, freeze: f64, jerk: f64) -> f64 {
    if t <= t0 {
        return 0.0;
    }
    if t >= t1 {
        return 1.0;
    }
    let mut n = ((t + b.off * TICK) / TICK).floor();
    while n > 0.0 && rand!(n, b.i, salt) < freeze {
        n -= 1.0; // frozen ticks hold the last position
    }
    let tq = n * TICK - b.off * TICK;
    let u = clamp01((tq - t0) / (t1 - t0));
    clamp01(ease::in_out_quad(u) + (rand!(n, b.i, salt + 1.0) - 0.6) * jerk * js::sin(PI * u))
}

pub fn draw(p0: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ink = o.color("color");
    let red = o.color("split");
    let clip = Clip::to(p0);
    let bs = bands(o.num("seed"), o.num("thickness"));
    let (freeze, jerk, slip_p, rag) = (o.num("freeze"), o.num("jerk"), o.num("slip"), o.num("ragged"));
    let (specks, slivers, blocks, gl) = (o.num("specks"), o.num("slivers") as usize, o.num("blocks"), o.num("glow"));
    let fr = (t / TICK).floor();
    let out = t >= OUT0;
    for b in &bs {
        let k = if out { tear(b, t, b.o0, b.o1, 7.0, freeze, jerk) } else { tear(b, t, b.t0, b.t1, 3.0, freeze, jerk) };
        if (!out && k <= 0.0) || (out && k >= 1.0) {
            continue;
        }
        let moving = k > 0.0 && k < 1.0;
        let slip = if moving && rand!(fr, b.i, 11) < slip_p { js::round((rand!(fr, b.i, 12) - 0.5) * 18.0) } else { 0.0 };
        // the edge advances along +fwd; in, the black is behind it; out, the black is ahead of it
        let fwd = b.dir;
        let e = (if b.dir > 0.0 { k * W } else { W - k * W }) + slip;
        let mut y = b.y;
        while y < b.y + b.h {
            // a ragged edge: each row torn a little ahead or behind, re-torn every tick
            let jag = if moving { js::round((rand!(fr, y, 14) - 0.5) * rag + (rand!(js::i32(fr) >> 1, b.i, 15) - 0.5) * rag) } else { 0.0 };
            let ex = clamp(js::round(e + jag), 0.0, W);
            let behind = (fwd > 0.0) != out; // is the black on the low-x side of the edge?
            if behind {
                if ex > 0.0 {
                    rect(p0, 0.0, y, ex, 1.0, ink);
                }
            } else if ex < W {
                rect(p0, ex, y, W - ex, 1.0, ink);
            }
            if !moving {
                y += 1.0;
                continue;
            }
            // the torn edge: a white line, a magenta ghost on the open side and a cyan ghost in the black
            let e1 = if behind { ex - 1.0 } else { ex };
            let side = if behind { 1.0 } else { -1.0 };
            let sp = 2.0 + ((b.i + fr) % 3.0);
            clip.run(p0, |p| {
                p.px(e1, y, WHITE);
                p.px(e1 + side * sp, y, red);
                p.px(e1 + side * (sp + 1.0), y, red);
                p.px(e1 - side * (sp + 1.0), y, c[5]);
                p.px(e1 - side * (sp + 2.0), y, c[4]);
                p.light(e1, y, WHITE, 0.45 * gl);
                p.light(e1 + side * (sp + 1.0), y, red, 0.5 * gl);
                p.light(e1 + side * (sp + 3.0), y, red, 0.22 * gl);
                p.light(e1 - side * (sp + 1.0), y, c[5], 0.45 * gl);
                p.light(e1 - side * (sp + 3.0), y, c[5], 0.22 * gl);
            });
            y += 1.0;
        }
        if !moving {
            continue;
        }
        let ex = clamp(js::round(e), 0.0, W);
        let open = if (fwd > 0.0) != out { 1.0 } else { -1.0 };
        clip.run(p0, |p| {
            // the edge glows, and a cloud of specks crackles round it, thickest close in
            p.glow(ex, b.y + b.h / 2.0, b.h * 0.7 + 7.0, if js::i32(b.i) & 1 != 0 { red } else { c[5] }, 0.28 * gl);
            let mut s = 0.0;
            while s < b.h {
                if rand!(fr, b.i, 100.0 + s) <= specks {
                    let x = ex + open * js::round(js::pow(rand!(fr, b.i, 200.0 + s), 2.0) * 22.0 - 4.0);
                    let y = b.y + (rand!(fr, b.i, 300.0 + s) * b.h).floor();
                    p.px(x, y, [WHITE, c[6], c[5], red][(rand!(fr, b.i, 400.0 + s) * 4.0).floor() as usize]);
                }
                s += 1.0;
            }
            // data slivers spit off the edge: dashes of light out over the picture and glitches back in the black
            for s in 0..slivers {
                let s = s as f64;
                if rand!(fr, b.i, 20.0 + s) > 0.5 {
                    continue;
                }
                let len = 2.0 + (js::pow(rand!(fr, b.i, 30.0 + s), 2.0) * 60.0).floor();
                let ahead = rand!(fr, b.i, 40.0 + s) < 0.6;
                let d = (js::pow(rand!(fr, b.i, 50.0 + s), 1.5) * 70.0).floor() + 4.0;
                let y = b.y + (rand!(fr, b.i, 60.0 + s) * b.h).floor();
                let x = if ahead {
                    if open > 0.0 {
                        ex + d
                    } else {
                        ex - d - len
                    }
                } else if open > 0.0 {
                    ex - d - len
                } else {
                    ex + d
                };
                let col = [WHITE, c[6], c[5], red][(rand!(fr, b.i, 70.0 + s) * 4.0).floor() as usize];
                p.rect(x, y, len, 1.0, col, 1.0);
                let mut q = 0.0;
                while q < len {
                    p.light(x + q, y, col, 0.35);
                    q += 3.0;
                }
            }
            // a corrupted block or two: the outline of a broken tile near the edge
            if b.h >= 8.0 && rand!(fr, b.i, 80) < blocks {
                let bw = 6.0 + (rand!(fr, b.i, 81) * 10.0).floor();
                let bh = 3.0 + (rand!(fr, b.i, 82) * js::min(6.0, b.h - 3.0)).floor();
                let x = ex + open * (rand!(fr, b.i, 83) * 24.0 - 4.0).floor() - (if open < 0.0 { bw } else { 0.0 });
                let y = b.y + (rand!(fr, b.i, 84) * (b.h - bh)).floor();
                let col = if rand!(fr, b.i, 85) < 0.5 { c[5] } else { red };
                p.rect(x, y, bw, 1.0, col, 1.0);
                p.rect(x, y + bh - 1.0, bw, 1.0, col, 1.0);
                p.rect(x, y, 1.0, bh, col, 1.0);
                p.rect(x + bw - 1.0, y, 1.0, bh, col, 1.0);
                let mut q = 0.0;
                while q < bw {
                    p.light(x + q, y, col, 0.25);
                    q += 2.0;
                }
            }
        });
    }
    // while it's all black, the signal still spits now and then
    if t > IN1 && t < OUT0 + 0.05 {
        clip.run(p0, |p| {
            for s in 0..3 {
                let sf = s as f64;
                if rand!(fr, sf, 90) > 0.4 {
                    continue;
                }
                let y = (rand!(fr, sf, 91) * H).floor();
                let x = (rand!(fr, sf, 92) * W).floor();
                let len = 3.0 + (js::pow(rand!(fr, sf, 93), 2.0) * 40.0).floor();
                p.rect(x, y, len, 1.0, if s == 0 { c[4] } else if s == 1 { c[3] } else { red }, 1.0);
            }
        });
    }
}
