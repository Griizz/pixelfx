use pixelfx::core::bounds::{glow_radius, glow_reach, rect};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Glitch",
        desc: "The hero's signal breaks up in bursts: an RGB split, slices torn sideways, rows smeared out, junk blocks and dead pixels, then snaps back clean.",
        tags: &["scifi", "glitch", "digital", "corrupt", "hologram", "status", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#14101f", "#3b1f5c", "#ff2e63", "#ff7aa8", "#2ef2ff", "#b4fbff", "#ffffff"],
            "intensity": 1,
            "split": 3,
            "tears": 4,
            "shift": 16,
            "slips": 0.07,
            "interlace": 0.3,
            "roll": 0.15,
            "scan": 2,
            "junk": 5,
            "dead": 10,
            "seed": 7
        }"##,
        steps: &[("intensity", Step::Num(0.05)), ("slips", Step::Num(0.01)), ("interlace", Step::Num(0.05)), ("roll", Step::Num(0.05))],
        controls: &[
            Control { key: "intensity", label: "Burst strength", group: "Bursts", help: "Scales how hard every burst corrupts the signal.", kind: ControlKind::Num { min: 0.2, max: 2.0, step: 0.05 } },
            Control { key: "split", label: "Colour split", group: "Split", help: "How far the red and cyan ghosts pull apart.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "tears", label: "Torn slices", group: "Tears", help: "How many slices tear sideways in a burst.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "shift", label: "Tear distance", group: "Tears", help: "How far torn slices slide sideways.", kind: ControlKind::Count { min: 2, max: 40 } },
            Control { key: "slips", label: "Calm slips", group: "Tears", help: "Chance that a lone row slips while the signal is calm.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.01 } },
            Control { key: "interlace", label: "Interlace", group: "Signal", help: "Chance that a burst drops every other row.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "roll", label: "Vertical roll", group: "Signal", help: "Chance that a burst rolls the picture upward.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "scan", label: "Scan bars", group: "Signal", help: "Faint bars rolling down the body each loop.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "junk", label: "Junk blocks", group: "Debris", help: "Blocks of junk pixels round the body in a burst.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "dead", label: "Dead pixels", group: "Debris", help: "Dead pixels thrown off by each burst.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Ramp with the red and cyan ghosts and the cold light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let a = pose! { turn: 0.3, lean: 3, crouch: 1, fx: 13, fy: -31, bx: 6, by: -14, hx: 1 };
    let b = pose! { turn: 1.2, lean: -3, crouch: 0, fx: -9, fy: -14, bx: 14, by: -31, hx: -1 };
    let fine = pose! {};
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, fine.clone()),
            key_how(0.3, a.clone(), "snap"),
            key_how(0.37, b.clone(), "snap"),
            key_how(0.44, a.clone(), "snap"),
            key_how(0.53, fine.clone(), "snap"),
            key_how(1.1, b.clone(), "snap"),
            key_how(1.23, fine.clone(), "snap"),
            key_how(1.7, a.clone(), "snap"),
            key_how(1.8, pose! { ..b.clone(), crouch: 3 }, "snap"),
            key_how(1.9, a.clone(), "snap"),
            key_how(2.0, b, "snap"),
            key_how(2.07, fine.clone(), "snap"),
            key(2.4, fine),
        ]),
        ..Act::DEFAULT
    }
}

const FPS: f64 = 30.0;
// the bursts: [first frame, last frame, how hard]
const BURSTS: [[f64; 3]; 3] = [[9.0, 16.0, 0.8], [33.0, 37.0, 0.5], [51.0, 62.0, 1.0]];

// the effect draws the hero itself, clean or broken
pub fn actor_alpha(_t: f64, _o: &Opts) -> f64 {
    0.0
}

// how far a torn row smears (least, and what chance adds), the rolled picture (least, and what chance adds), the junk
// blocks (pad round the body, width, height, each: least and what chance adds), the dead pixels (life, speed, rise),
// the lights (first frame: radius, strength; the split's: radius, strength, reach per split pixel) and the scan bar
// (how far off the body it starts, how near the body it shows, its glow's width and strength)
const SMEAR: [f64; 2] = [4.0, 10.0];
const ROLL: [f64; 2] = [2.0, 2.0];
const JUNK_PAD: f64 = 6.0;
const JUNK_W: [f64; 2] = [2.0, 9.0];
const JUNK_H: [f64; 2] = [1.0, 3.0];
const DEAD_LIFE: [f64; 2] = [4.0, 6.0];
const DEAD_V: [f64; 2] = [1.0, 2.0];
const DEAD_RISE: f64 = 0.5;
const BURST_GLOW: [f64; 2] = [26.0, 0.4];
const SPLIT_GLOW: [f64; 3] = [18.0, 0.18, 4.0];
const SCAN_PAD: f64 = 6.0;
const SCAN_NEAR: f64 = 3.0;
const SCAN_GLOW: [f64; 2] = [4.0, 0.12];

// the body, torn sideways and split into ghosts (rounded up), a torn row's smear, the rolled picture (up), the junk
// blocks round it, the dead pixels it throws and the lights, at the hardest burst
fn extent(o: &Opts) -> Extent {
    let a = o.actor().expect("glitch needs an actor");
    let k = BURSTS.iter().fold(0.0, |m, b| js::max(m, b[2])) * o.num("intensity");
    let split = js::round(1.0 + o.num("split") * k);
    let dx = js::round(0.5 * o.num("shift") * k) + 1.0;
    let (cx, cy) = (a.x + a.w / 2.0, a.y + a.h / 2.0);
    let body = rect([a.x, a.x + a.w], [a.y, a.y + a.h]);
    let mut e = body.plus(rect([-(dx + split), dx + split], [-(ROLL[0] + ROLL[1]), 0.0]));
    if o.num("tears") > 0.0 || o.num("slips") > 0.0 {
        e = e.union(body.plus(rect([-(dx + SMEAR[0] + SMEAR[1]), dx + SMEAR[0] + SMEAR[1]], [0.0; 2])).grow(1.0));
    }
    e = e.union(rect([a.x - JUNK_PAD, a.x + a.w + JUNK_PAD + JUNK_W[0] + JUNK_W[1]], [a.y, a.y + a.h + JUNK_H[0] + JUNK_H[1]]));
    if o.num("dead") > 0.0 {
        let life = DEAD_LIFE[0] + DEAD_LIFE[1];
        e = e.union(body.plus(rect([-life * (DEAD_V[0] + DEAD_V[1]), life * (DEAD_V[0] + DEAD_V[1])], [-life * DEAD_RISE, 0.0])).grow(1.0));
    }
    e.union(glow_reach(cx, cy, BURST_GLOW[0], BURST_GLOW[1]))
        .union(glow_reach(cx - split * SPLIT_GLOW[2], cy, SPLIT_GLOW[0], SPLIT_GLOW[1] * k))
        .union(glow_reach(cx + split * SPLIT_GLOW[2], cy, SPLIT_GLOW[0], SPLIT_GLOW[1] * k))
        .union(rect([a.x - 2.0, a.x + a.w + 2.0], [a.y - SCAN_NEAR, a.y + a.h + SCAN_NEAR]).grow(glow_radius(SCAN_GLOW[0], SCAN_GLOW[1]) + 1.0))
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let nf = js::round(D * FPS);
    let c = fit(&o.ramp("palette"), 7);
    let a = o.actor().expect("glitch needs an actor");
    let s = o.num("seed");
    let (red, cyan) = (c[2], c[4]);
    let f = (t * FPS + 1e-6).floor() % nf;
    let burst = BURSTS.iter().find(|b| f >= b[0] && f <= b[1]);
    let intensity = o.num("intensity");
    let k = burst.map_or(0.0, |b| b[2]) * intensity;
    let (split_w, tear_n, shift, junk_n, dead_n) = (o.num("split"), o.num("tears"), o.num("shift"), o.num("junk"), o.num("dead"));
    let (aw, ah) = (a.mask.w, a.mask.h);
    let data = &a.mask.data;
    let pixels = a.pixels.as_deref().expect("glitch needs actor pixels");
    // what this frame's corruption is
    let split = if burst.is_some() { js::round(1.0 + rand!(s, f, 1) * split_w * k) * (if rand!(s, f, 2) < 0.5 { -1.0 } else { 1.0 }) } else { 0.0 };
    let mut tears: Vec<[f64; 4]> = Vec::new();
    if burst.is_some() {
        let mut i = 0.0;
        while i < 1.0 + (rand!(s, f, 3) * tear_n * k).floor() {
            tears.push([a.y + (rand!(s, f, 4, i) * a.h).floor(), 1.0 + (rand!(s, f, 5, i) * 5.0).floor(), js::round((rand!(s, f, 6, i) - 0.5) * shift * k), rand!(s, f, 7, i)]);
            i += 1.0;
        }
    }
    // a lone row slips now and then even when it's calm
    if burst.is_none() && rand!(s, f, 8) < o.num("slips") {
        tears.push([a.y + (rand!(s, f, 9) * a.h).floor(), 1.0, if rand!(s, f, 10) < 0.5 { -2.0 } else { 2.0 }, 1.0]);
    }
    let interlace = burst.is_some() && rand!(s, f, 11) < o.num("interlace");
    let roll = if burst.is_some() && rand!(s, f, 12) < o.num("roll") { -ROLL[0] - (rand!(s, f, 13) * ROLL[1]).floor() } else { 0.0 };
    let poster = burst.is_some() && rand!(s, f, 14) < 0.15 * k;
    let tear_at = |y: f64| -> Option<(f64, f64)> {
        for tr in &tears {
            if y >= tr[0] && y < tr[0] + tr[1] {
                return Some((tr[2], tr[3]));
            }
        }
        None
    };
    // the calm signal: a faint bar rolling down the body
    let bar = a.y + ((t / D) * o.num("scan") * (a.h + 2.0 * SCAN_PAD)) % (a.h + 2.0 * SCAN_PAD) - SCAN_PAD;

    // the split: the red and cyan ghosts first, offset either side
    if split != 0.0 {
        for my in 0..ah {
            for mx in 0..aw {
                if data[my * aw + mx] == 0 {
                    continue;
                }
                let (myf, mxf) = (my as f64, mx as f64);
                let y = a.y + myf + roll;
                let dx = tear_at(a.y + myf).map_or(0.0, |t| t.0);
                p.px(a.x + mxf + dx - split, y, red);
                p.px(a.x + mxf + dx + split, y, cyan);
            }
        }
    }
    // the body itself, row by row: torn, interlaced, rolled, posterised, tinted where the bar passes
    for my in 0..ah {
        let myf = my as f64;
        let ry = a.y + myf;
        let y = ry + roll;
        if interlace && (my & 1) != 0 {
            continue;
        }
        let tr = tear_at(ry);
        let dx = tr.map_or(0.0, |t| t.0);
        let tint = match tr {
            Some((_, tn)) if tn < 0.35 => {
                if tn < 0.18 { red } else { cyan }
            }
            _ => 0,
        };
        let near = (ry - bar).abs();
        for mx in 0..aw {
            let cc = pixels[my * aw + mx];
            if cc == 0 {
                continue;
            }
            let col = if poster {
                if luma(cc) > 0.32 { c[5] } else { c[1] }
            } else if tint != 0 {
                mix(cc, tint, 0.6)
            } else if near < 1.0 {
                mix(cc, c[5], 0.35)
            } else {
                cc
            };
            p.px(a.x + mx as f64 + dx, y, col);
        }
        // a torn row smears its edge pixel out sideways, fading
        if tr.is_some() && dx.abs() > 2.0 && rand!(s, f, ry) < 0.6 {
            let right = dx > 0.0;
            let found = if right { (0..aw).position(|i| data[my * aw + aw - 1 - i] != 0) } else { (0..aw).position(|i| data[my * aw + i] != 0) };
            if let Some(idx) = found {
                let mx = if right { aw - 1 - idx } else { idx };
                let cc = pixels[my * aw + mx];
                let l = SMEAR[0] + (rand!(s, f, ry, 1) * SMEAR[1]).floor();
                let mut i = 1.0;
                while i <= l {
                    p.dot(a.x + mx as f64 + dx + if right { i } else { -i }, y, cc, 1.0 - i / (l + 1.0));
                    i += 1.0;
                }
            }
        }
    }
    // a roll leaves the top slice repeated at the bottom
    if roll != 0.0 {
        let mut my = 0.0;
        while my < -roll {
            for mx in 0..aw {
                let cc = pixels[my as usize * aw + mx];
                if cc != 0 && ((mx + my as usize) & 1) != 0 {
                    p.px(a.x + mx as f64, a.y + a.h + roll + my, mix(cc, c[1], 0.5));
                }
            }
            my += 1.0;
        }
    }
    // junk blocks round the body
    if burst.is_some() {
        let mut i = 0.0;
        while i < 2.0 + (rand!(s, f, 20) * junk_n * k).floor() {
            let w = JUNK_W[0] + (rand!(s, f, 21, i) * JUNK_W[1]).floor();
            let h = JUNK_H[0] + (rand!(s, f, 22, i) * JUNK_H[1]).floor();
            let x = a.x - JUNK_PAD + (rand!(s, f, 23, i) * (a.w + 2.0 * JUNK_PAD)).floor();
            let y = a.y + (rand!(s, f, 24, i) * a.h).floor();
            let cc = [WHITE, red, cyan, c[5], c[3]][(rand!(s, f, 25, i) * 5.0).floor() as usize];
            if rand!(s, f, 26, i) < 0.4 {
                let mut yy = 0.0;
                while yy < h {
                    let mut xx = 0.0;
                    while xx < w {
                        p.px(x + xx, y + yy, if (js::i32(xx + yy) & 1) != 0 { cc } else { c[0] });
                        xx += 1.0;
                    }
                    yy += 1.0;
                }
            } else {
                p.rect(x, y, w, h, cc, 1.0);
            }
            i += 1.0;
        }
    }
    // dead pixels thrown off by a burst, drifting and blinking out
    for &[ba, bb, kk] in &BURSTS {
        let age = (f - ba + nf) % nf;
        if age > bb - ba + 8.0 {
            continue;
        }
        let mut i = 0.0;
        while i < dead_n * kk * intensity {
            let life = DEAD_LIFE[0] + (rand!(s, ba, i) * DEAD_LIFE[1]).floor();
            let at = (rand!(s, ba, i, 1) * (bb - ba + 1.0)).floor();
            let q = age - at;
            if !(q < 0.0 || q > life || (q > life / 2.0 && (js::i32(q) & 1) != 0)) {
                let x0 = a.x + rand!(s, ba, i, 2) * a.w;
                let y0 = a.y + rand!(s, ba, i, 3) * a.h;
                let side = if rand!(s, ba, i, 4) < 0.5 { -1.0 } else { 1.0 };
                p.px(x0 + side * q * (DEAD_V[0] + rand!(s, ba, i, 5) * DEAD_V[1]), y0 - q * DEAD_RISE, [WHITE, red, cyan][(i as usize) % 3]);
            }
            i += 1.0;
        }
    }
    // light: a cold flicker in the bursts, the split's colors glowing at its edges
    if let Some(b) = burst {
        if f == b[0] {
            p.glow(a.x + a.w / 2.0, a.y + a.h / 2.0, BURST_GLOW[0], c[5], BURST_GLOW[1]);
        }
        p.glow(a.x + a.w / 2.0 - split * SPLIT_GLOW[2], a.y + a.h / 2.0, SPLIT_GLOW[0], red, SPLIT_GLOW[1] * k);
        p.glow(a.x + a.w / 2.0 + split * SPLIT_GLOW[2], a.y + a.h / 2.0, SPLIT_GLOW[0], cyan, SPLIT_GLOW[1] * k);
    }
    if (bar - (a.y + a.h / 2.0)).abs() < a.h / 2.0 + SCAN_NEAR {
        p.glow_line(a.x - 2.0, bar, a.x + a.w + 2.0, bar, SCAN_GLOW[0], c[4], SCAN_GLOW[1]);
    }
}
