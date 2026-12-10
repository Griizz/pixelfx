// The glints and the twinkling pixel dust follow Sprite Fusion's open-source sparkle
// (https://www.spritefusion.com/pixel-art-vfx/sparkle), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{glint, rect, screen_meta, Clip, H, W};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "Pixel dissolve",
        desc: "Clumps of blocks wink in, each drawn in a white outline that fills black and cools, with glints; then they wink out, outlines collapsing, the last small ones sparkling away.",
        tags: ["dissolve", "pixel", "blocks", "glint"],
        duration: 2.2,
        // palette: PAL.neon
        options: r##"{ "color": "#0b0a10", "seed": 1, "palette": ["#1a0516", "#3d0a33", "#701560", "#b0228f", "#f53cd1", "#ff86e6", "#ffd2f6", "#ffffff"], "cell": 20, "wink": 0.17, "clump": 64, "glints": 1, "dust": 1, "glow": 1 }"##,
        controls: &[
            Control { key: "cell", label: "Cell size", group: "Blocks", help: "Size of the biggest blocks in pixels; smaller ones are quarters of it.", kind: ControlKind::Num { min: 12.0, max: 40.0, step: 4.0 } },
            Control { key: "clump", label: "Clump size", group: "Blocks", help: "How big the patches are that blocks gather in.", kind: ControlKind::Num { min: 24.0, max: 160.0, step: 4.0 } },
            Control { key: "wink", label: "Wink time", group: "Timing", help: "How long each block takes to wink in or out, in seconds.", kind: ControlKind::Num { min: 0.08, max: 0.4, step: 0.01 } },
            Control { key: "glints", label: "Glints", group: "Sparkle", help: "How many blocks throw a glint.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "dust", label: "Pixel dust", group: "Sparkle", help: "How much pixel dust flickers round the blocks.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "glow", label: "Glow strength", group: "Sparkle", help: "Strength of the glow round each block.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "color", label: "Block colour", group: "Colour", help: "Colour the blocks fill with.", kind: ControlKind::Color },
            Control { key: "palette", label: "Neon palette", group: "Colour", help: "Rim and glint colours, dark to bright.", kind: ControlKind::Palette },
        ],
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const IN0: f64 = 0.04;
const IN1: f64 = 0.8;
const OUT0: f64 = 1.12;
const OUT1: f64 = 1.85;

struct Block {
    x: f64,
    y: f64,
    s: f64,
    tin: f64,
    tout: f64,
    glint: bool,
    gx: f64,
    gy: f64,
    spin: f64,
    l: f64,
}

// the blocks: 20 px cells, some whole, some in quarters, some in sixteenths. Each winks in and out at its own
// time read off a clumpy field, so they gather in growing patches: small ones scatter first, big ones fill in
// (JS caches them per seed; they are a pure function of the seed)
fn layout(seed: f64, cell: f64, clump: f64, glints: f64) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut cy = 0.0;
    while cy < H / cell {
        let mut cx = 0.0;
        while cx < W / cell {
            let h = rand!(cx, cy, seed);
            let n = if h < 0.32 {
                1.0
            } else if h < 0.74 {
                2.0
            } else {
                4.0
            };
            let s = cell / n;
            let mut j = 0.0;
            while j < n {
                let mut i = 0.0;
                while i < n {
                    blocks.push(Block { x: cx * cell + i * s, y: cy * cell + j * s, s, tin: 0.0, tout: 0.0, glint: false, gx: 0.0, gy: 0.0, spin: 0.0, l: 0.0 });
                    i += 1.0;
                }
                j += 1.0;
            }
            cx += 1.0;
        }
        cy += 1.0;
    }
    let rank = |v: Vec<f64>| -> Vec<f32> {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|&a, &b| (v[a] - v[b]).partial_cmp(&0.0).unwrap());
        let mut out = vec![0f32; v.len()];
        for (k, &i) in idx.iter().enumerate() {
            out[i] = (k as f64 / (v.len() - 1) as f64) as f32;
        }
        out
    };
    let at = |b: &Block, sd: f64| fbm((b.x + b.s / 2.0) / clump, (b.y + b.s / 2.0) / clump, sd, 3.0);
    let uin = rank(
        blocks
            .iter()
            .map(|b| at(b, seed) + 0.22 * rand!(b.x, b.y, seed + 1.0) + (if b.s == cell { 0.12 } else if b.s == cell / 4.0 { -0.08 } else { 0.0 }))
            .collect(),
    );
    let uout = rank(
        blocks
            .iter()
            .map(|b| at(b, seed + 7.0) + 0.22 * rand!(b.x, b.y, seed + 2.0) + (if b.s == cell { -0.14 } else if b.s == cell / 4.0 { 0.1 } else { 0.0 }))
            .collect(),
    );
    for (i, b) in blocks.iter_mut().enumerate() {
        b.tin = IN0 + uin[i] as f64 * (IN1 - IN0);
        b.tout = OUT0 + uout[i] as f64 * (OUT1 - OUT0);
        b.glint = rand!(b.x, b.y, seed + 3.0) < (if b.s >= cell / 2.0 { 0.32 * glints } else { 0.1 * glints });
        b.gx = b.x + (if rand!(b.x, b.y, seed + 4.0) < 0.5 { 0.0 } else { b.s });
        b.gy = b.y + (if rand!(b.x, b.y, seed + 5.0) < 0.5 { 0.0 } else { b.s });
        b.spin = (rand!(b.x, b.y, seed + 6.0) - 0.5) * 3.0;
        // now and then a big block throws a hero glint
        b.l = if b.s == cell && rand!(b.x, b.y, seed + 8.0) < 0.45 { 9.0 + 6.0 * rand!(b.x, b.y, seed + 9.0) } else { 2.5 + b.s * 0.32 };
    }
    blocks
}

// a mote of pixel dust: a lone pixel, or now and then a little cross
fn mote(p: &mut Painter, x: f64, y: f64, c: u32, cross: bool) {
    p.px(x, y, c);
    if cross {
        for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
            p.px(x + dx, y + dy, c);
        }
    }
}

// a square block, filled, with a 1 px rim (0: none)
fn square(p: &mut Painter, x: f64, y: f64, s: f64, fill: u32, rim: u32) {
    let xx = js::round(x);
    let yy = js::round(y);
    let ss = js::max(1.0, js::round(s));
    if fill != 0 {
        rect(p, xx, yy, ss, ss, fill);
    }
    if rim != 0 && ss > 2.0 {
        rect(p, xx, yy, ss, 1.0, rim);
        rect(p, xx, yy + ss - 1.0, ss, 1.0, rim);
        rect(p, xx, yy, 1.0, ss, rim);
        rect(p, xx + ss - 1.0, yy, 1.0, ss, rim);
    }
}

const CROSS5: [[f64; 2]; 5] = [[0.0, 0.0], [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];

pub fn draw(p0: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ink = o.color("color");
    let clip = Clip::to(p0);
    let (pp, gl, dust) = (o.num("wink"), o.num("glow"), o.num("dust"));
    let blocks = layout(o.num("seed"), o.num("cell"), o.num("clump"), o.num("glints"));
    let mut glints: Vec<(usize, f64, f64)> = Vec::new();
    let frame = (t * 15.0).floor();
    for (n, b) in blocks.iter().enumerate() {
        let ki = (t - b.tin) / pp;
        let ko = (t - b.tout) / pp;
        let (x, y, s) = (b.x, b.y, b.s);
        let cx = x + s / 2.0;
        let cy = y + s / 2.0;
        if ki < 0.0 || ko >= 1.6 {
            continue;
        }
        if ko < 0.0 {
            if ki >= 1.0 {
                square(p0, x, y, s, ink, 0);
            } else {
                // winking in: a white outline swells to the block, it fills with black, its rim cools down the ramp
                let g = if ki < 0.35 { 0.35 + 0.65 * ease::out_back(ki / 0.35) } else { 1.0 };
                let h = s * g;
                let rim = if ki < 0.45 {
                    WHITE
                } else if ki < 0.6 {
                    c[6]
                } else if ki < 0.75 {
                    c[5]
                } else if ki < 0.9 {
                    c[4]
                } else {
                    c[3]
                };
                clip.run(p0, |p| {
                    square(p, cx - h / 2.0, cy - h / 2.0, h, if ki > 0.2 { ink } else { 0 }, rim);
                    if ki < 0.3 && s >= 10.0 {
                        for [dx, dy] in CROSS5 {
                            p.px(cx - 0.5 + dx, cy - 0.5 + dy, if dx != 0.0 || dy != 0.0 { c[6] } else { WHITE });
                        }
                    }
                    p.glow(cx, cy, s * 0.8 + 4.0, c[5], 0.45 * gl * (1.0 - ki));
                });
            }
            if b.glint && ki > 0.15 && ki < 1.6 {
                glints.push((n, (ki - 0.15) / 1.45, 1.0));
            }
            // pixel dust flickers round the fresh block
            if ki < 1.4 && rand!(frame, n, 9) < 0.35 * dust {
                let mx = x + rand!(frame, n, 10) * (s + 6.0) - 3.0;
                let my = y + rand!(frame, n, 11) * (s + 6.0) - 3.0;
                let col = if rand!(frame, n, 12) < 0.5 { WHITE } else { c[6] };
                let cross = rand!(frame, n, 17) < 0.25;
                clip.run(p0, |p| mote(p, mx, my, col, cross));
            }
        } else {
            if ko < 0.35 {
                // winking out: its rim lights up...
                let q = ko / 0.35;
                square(p0, x, y, s, ink, if q < 0.4 { c[4] } else if q < 0.75 { c[5] } else { c[6] });
                clip.run(p0, |p| p.glow(cx, cy, s * 0.8 + 3.0, c[4], 0.35 * gl * q));
            } else if ko < 0.75 {
                // ...the black drops away and the white outline collapses into its heart
                let q = (ko - 0.35) / 0.4;
                let h = s * (1.0 - ease::in_quad(q) * 0.85);
                clip.run(p0, |p| {
                    square(p, cx - h / 2.0, cy - h / 2.0, h, 0, if q < 0.5 { WHITE } else { c[6] });
                    p.glow(cx, cy, s * 0.8 + 4.0, c[5], 0.45 * gl * (1.0 - q * 0.5));
                });
            } else if ko < 1.0 {
                let q = (ko - 0.75) / 0.25;
                clip.run(p0, |p| {
                    for [dx, dy] in CROSS5 {
                        let off = dx != 0.0 || dy != 0.0;
                        if !off || q < 0.5 {
                            p.px(cx - 0.5 + dx, cy - 0.5 + dy, if off { c[6] } else { WHITE });
                        }
                    }
                    p.glow(cx, cy, s * 0.5 + 3.0, c[5], 0.35 * gl * (1.0 - q));
                });
            }
            if b.glint && ko > 0.3 {
                glints.push((n, (ko - 0.3) / 1.3, -1.0));
            }
            if ko > 0.3 && ko < 1.5 && rand!(frame, n, 13) < 0.3 * dust {
                let mx = x + rand!(frame, n, 14) * (s + 6.0) - 3.0;
                let my = y + rand!(frame, n, 15) * (s + 6.0) - 3.0;
                let col = if rand!(frame, n, 16) < 0.5 { WHITE } else { c[6] };
                let cross = rand!(frame, n, 18) < 0.25;
                clip.run(p0, |p| mote(p, mx, my, col, cross));
            }
        }
    }
    // glints on top: a spinning star on a corner of the block, swelling and fading
    clip.run(p0, |p| {
        for &(bi, u, dir) in &glints {
            if u <= 0.0 || u >= 1.0 {
                continue;
            }
            let b = &blocks[bi];
            let l = b.l * js::pow(js::sin(PI * u), 0.7);
            glint(p, b.gx, b.gy, l, b.spin * u * dir + 0.4, c[5], c[4], 1.0);
            if b.l > 8.0 {
                p.glow(b.gx, b.gy, 18.0 + l, c[5], 0.25 * js::sin(PI * u));
            }
        }
    });
}
