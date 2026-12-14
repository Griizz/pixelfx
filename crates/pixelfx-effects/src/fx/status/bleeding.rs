// The beads, drops, drying splats and crowns are
// adapted from Sprite Fusion's open-source blood (https://www.spritefusion.com/pixel-art-vfx/blood),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, shape, travel, travel_span};
use pixelfx::core::bounds::{halo_reach, rect};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Bleeding",
        desc: "Bleeding out: beads swell at three wounds, run, let go and fall to spatter into a glossy pool that ripples; each heartbeat spurts a little and flashes the body red.",
        tags: &["status", "bleed", "blood", "dot", "debuff", "wound", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#350711", "#5e0c1b", "#931327", "#c71e33", "#f2384a", "#ff8a7a"],
            "drips_left": 3,
            "drips_chest": 2,
            "drips_right": 2,
            "spurt": 7,
            "flash": 0.26,
            "pool": 6.5,
            "wounds_glow": 1,
            "pool_glow": 1,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "drips_left", label: "Left wound drips", group: "Wounds", help: "Drops falling from the wound on the left arm per cycle.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "drips_chest", label: "Chest wound drips", group: "Wounds", help: "Drops falling from the chest wound per cycle.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "drips_right", label: "Right wound drips", group: "Wounds", help: "Drops falling from the wound on the right arm per cycle.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control::glow("wounds_glow", "Wounds"),
            Control { key: "spurt", label: "Heartbeat spurt", group: "Heartbeat", help: "Droplets squeezed out of the first wound on each beat.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "flash", label: "Heartbeat flash", group: "Heartbeat", help: "How red the body flashes on each beat.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "pool", label: "Pool width", group: "Pool", help: "Half-width of the blood pool, in pixels.", kind: ControlKind::Num { min: 3.0, max: 9.0, step: 0.5 } },
            Control::glow("pool_glow", "Pool"),
            Control { key: "palette", label: "Blood colours", group: "Colour", help: "Blood ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let clutch = pose! { turn: 0.7, crouch: 3, lean: 2, fx: 2, fy: -21, bx: 8, by: -14, ffx: 3, fbx: -3 };
    let beat = pose! { ..clutch, crouch: 5, lean: 4, hy: 1 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, beat.clone()),
            key(0.18, clutch.clone()),
            key(1.2, clutch.clone()),
            key_how(1.2, beat.clone(), "snap"),
            key(1.38, clutch.clone()),
            key(2.4, clutch),
            key_how(2.4, beat, "snap"),
        ]),
        ..Act::DEFAULT
    }
}

const BEAT: f64 = D / 2.0;
const G: f64 = 900.0;
// the drop's tail, the splat's half-width (big, small) and its crown of droplets: launch speed 18 + 24 r across, 40 + 40 r up
const DROP_TAIL: f64 = 5.0;
const SPLAT_HW: (f64, f64) = (2.2, 1.4);
const CROWN_AGE: f64 = 0.4;
const CROWN_VX: (f64, f64) = (18.0, 24.0);
const CROWN_VY: (f64, f64) = (40.0, 40.0);
// the heartbeat's spurt: launch 18 + 42 r across, 15 + 50 r up, with its own gravity and drag per axis, for half a beat
const SPURT_LIFE: f64 = 0.5;
const SPURT_VX: (f64, f64) = (18.0, 42.0);
const SPURT_VY: (f64, f64) = (15.0, 50.0);
const SPURT_G: f64 = G * 0.8;
const SPURT_DRAG: (f64, f64) = (1.2, 0.6);
const SPURT_TAIL: f64 = 0.02;
// the pool's light swells from `POOL_K.0` to 1 with the beat; the pixels that can sit within one block of the halo's
// cells: the pool's rows, and the wounds' gashes and runs
const POOL_K: (f64, f64) = (0.6, 0.4);
const POOL_PX: f64 = 4.0;
const WOUND_PX: f64 = 3.0;
// the arm wounds sit on these rows (parts of the body's height)
const WOUND_ROWS: [f64; 2] = [0.57, 0.6];

// the body (it flashes), the wounds on its arms and chest with their beads, drops, splats and spurt, and the pool
// under them: the wounds sit across the body, from its middle down to 0.62 of its height
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let rx = o.num("pool");
    let wx = [a.x, a.x + a.w + 1.0];
    let wy = [a.y + 0.5 * a.h - 1.0, a.y + 0.62 * a.h + 1.0];
    let vy = CROWN_VY.0 + CROWN_VY.1;
    // a crown droplet leaves the ground at `vx` and counts only while above it
    let crown = (CROWN_VX.0 + CROWN_VX.1) * js::min(CROWN_AGE, 2.0 * vy / G);
    let hang = (SPLAT_HW.0 + 2.0).max(crown + 1.0);
    let apex = vy * vy / (2.0 * G) + 2.0;
    // the spurt leaves the first wound (on the left arm's edge, so in the left half) to the left, and is drawn only
    // while it is above the floor: as long as the highest launch stays up
    let top = a.y + js::round(a.h * WOUND_ROWS[0]);
    let v = -(SPURT_VY.0 + SPURT_VY.1);
    let aloft = (0..=240).map(|i| SPURT_LIFE * i as f64 / 240.0).filter(|&t| top + travel(v, SPURT_G, SPURT_DRAG.1, t) < -1.0).fold(0.0, f64::max);
    let sx = travel_span([-(SPURT_VX.0 + SPURT_VX.1), 0.0], 0.0, SPURT_DRAG.0, aloft);
    let sy = travel_span([v, -SPURT_VY.0], SPURT_G, SPURT_DRAG.1, aloft);
    // the pool is centred between the first and last wound
    let px = [a.x + a.w / 4.0, a.x + a.w * 3.0 / 4.0];
    let pool = (rx + 2.0).max(4.0);
    let wounds = rect([wx[0] - 1.0, wx[1] + 2.0], [wy[0] - 1.0, 3.0]);
    let pool_box = rect([px[0] - 1.0 - pool, px[1] - 1.0 + pool], [-1.0, 2.0]);
    actor_box(a)
        .union(wounds)
        .union(rect([wx[0] - hang, wx[1] + hang], [-1.0 - apex, 1.0]))
        .union(rect([wx[0] + sx[0] - 1.0, a.x + a.w / 2.0 + 1.0], [top + sy[0] - 1.0, 0.0]))
        .union(pool_box)
        .union(halo_reach(pool_box, POOL_PX, o.num("pool_glow")))
        .union(halo_reach(wounds, WOUND_PX, o.num("wounds_glow")))
}

struct Wound {
    x: f64,
    mx: f64,
    y0: f64,
    yb: f64,
    drops: f64,
    phase: f64,
    side: f64,
}

// the wounds: two on the edges of the arms and one on the front of the body (JS caches them per mask)
fn wounds(a: &Actor, d: [f64; 3]) -> Vec<Wound> {
    let s = shape(a);
    let (h, w) = (s.h, s.w);
    let make = |[mx, my]: [f64; 2], drops: f64, phase: f64| {
        let mut run = 1.0;
        while run < 3.0 && s.on(mx, my + run + 1.0) {
            run += 1.0;
        }
        Wound { x: a.x + mx + 0.5, mx, y0: a.y + my, yb: a.y + my + run + 1.0, drops, phase, side: if mx < w / 2.0 { -1.0 } else { 1.0 } }
    };
    let edge = |q: f64, side: f64| {
        let my = js::round(h * q);
        let [l, r] = s.rows[my as usize];
        [if side < 0.0 { l + 1.0 } else { r - 1.0 }, my]
    };
    let front = s
        .body
        .iter()
        .find(|&&[x, y]| y > h * 0.5 && y < h * 0.62 && x > w * 0.55 && x < w * 0.75 && s.on(x, y + 3.0))
        .copied()
        .unwrap_or_else(|| edge(0.55, 1.0));
    vec![make(edge(WOUND_ROWS[0], -1.0), d[0], 0.0), make(front, d[1], 0.35), make(edge(WOUND_ROWS[1], 1.0), d[2], 0.7)]
}

fn drips(o: &Opts) -> [f64; 3] {
    [o.num("drips_left"), o.num("drips_chest"), o.num("drips_right")]
}

// a drop in flight: a bead with a tail when it is fast (Hugo's drop)
fn drop(p: &mut Painter, c: &[u32], x: f64, y: f64, v: f64, s: f64) {
    let tail = js::min(DROP_TAIL, v * 0.012);
    if tail >= 1.0 {
        p.line(x, y - tail, x, y - 1.0, if s >= 2.0 { c[3] } else { c[2] }, 1.0);
    }
    if s >= 2.0 {
        p.px(x, y, c[5]);
        p.px(x + 1.0, y, c[4]);
        p.px(x, y + 1.0, c[3]);
        p.px(x + 1.0, y + 1.0, c[2]);
    } else {
        p.px(x, y, c[4]);
    }
}

// a splat where a drop lands: it spreads, throws a crown of droplets, then dries darker and fades
#[allow(clippy::too_many_arguments)]
fn splat(p: &mut Painter, c: &[u32], x: f64, ground: f64, age: f64, big: bool, seed: f64) {
    let life = D * 0.85;
    if age < 0.0 || age > life {
        return;
    }
    let spread = smooth(0.0, 0.1, age);
    let hw = (if big { SPLAT_HW.0 } else { SPLAT_HW.1 }) * (0.5 + 0.5 * spread);
    let fade = 1.0 - smooth(life - 0.5, life, age);
    let dry: usize = if age < 0.35 {
        4
    } else if age < 1.0 {
        3
    } else {
        2
    };
    let mut xx = (x - hw).floor();
    while xx <= (x + hw).ceil() {
        p.dot(xx, ground - 1.0, if (xx + 0.5 - x).abs() > hw * 0.75 { c[dry - 1] } else { c[dry] }, fade);
        xx += 1.0;
    }
    if age < 0.3 {
        p.px(x - 0.5, ground - 1.0, c[5]);
    }
    // the crown
    if age < CROWN_AGE {
        for j in 0..(if big { 3 } else { 2 }) {
            let vx = (if j % 2 != 0 { 1.0 } else { -1.0 }) * (CROWN_VX.0 + CROWN_VX.1 * rand!(seed, j, 1));
            let vy = -(CROWN_VY.0 + CROWN_VY.1 * rand!(seed, j, 2));
            let tt = age;
            let dx = vx * tt;
            let dy = vy * tt + 0.5 * G * tt * tt;
            if dy <= 0.0 {
                p.px(x + dx, ground - 1.0 + dy, if j != 0 { c[3] } else { c[4] });
            }
        }
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 6);
    let a = o.actor().unwrap();
    let w = wounds(a, drips(o));
    // the pool under the lowest wounds: dark and glossy
    let px = (w[0].x + w[2].x) / 2.0 - 1.0;
    let rx = o.num("pool");
    let beat = js::exp(-((((t % BEAT) + BEAT) % BEAT) / 0.25));
    p.glowing(o.num("pool_glow") * (POOL_K.0 + POOL_K.1 * beat), |p| {
        let mut x = (px - rx - 1.0).floor();
        while x <= px + rx + 1.0 {
            let q = (x + 0.5 - px).abs() / rx;
            if q <= 1.1 {
                p.px(x, -1.0, if q > 0.85 { c[2] } else { c[1] });
                if q < 0.8 {
                    p.px(x, 0.0, if q < 0.5 { c[1] } else { c[0] });
                }
                if q < 0.45 {
                    p.px(x, 1.0, c[0]);
                }
            }
            x += 1.0;
        }
        p.px(px - 2.0, -1.0, c[4]);
        p.px(px - 1.0, -1.0, c[3]);
        p.px(px + 3.0, -1.0, c[3]);
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 6);
    let a = o.actor().unwrap();
    let ws = wounds(a, drips(o));
    let s = shape(a);
    // each heartbeat flashes the body red for a moment
    let ph = ((t % BEAT) + BEAT) % BEAT;
    let hurt = js::max(0.0, 1.0 - ph / 0.12);
    if hurt > 0.0 {
        for &[mx, my] in &s.body {
            p.blend(a.x + mx, a.y + my, c[4], o.num("flash") * hurt);
        }
    }
    for w in &ws {
        p.on(Layer::Base);
        // the wound, a dark gash with a wet lip, and the blood running down from it: it throws light on the beat
        p.glowing(o.num("wounds_glow") * hurt, |p| {
            p.px(w.x, w.y0 - 1.0, c[1]);
            p.px(w.x - w.side, w.y0 - 1.0, c[0]);
            p.px(w.x - w.side, w.y0, c[2]);
            let mut y = w.y0;
            while y < w.yb {
                p.px(w.x, y, if y == w.y0 { c[4] } else if y >= w.yb - 1.0 { c[3] } else { c[2] });
                y += 1.0;
            }
        });
        // drops: a bead swells, sags, lets go, falls, splats
        let period = D / w.drops;
        let mut k = 0.0;
        while k < w.drops {
            let born = w.phase * period + k * period;
            let age = (((t - born) % D) + D) % D;
            let swell = period * 0.62;
            let big = (k + w.mx) % 2.0 == 0.0;
            let fall_h = js::max(1.0, -1.0 - w.yb);
            let fall = ((2.0 * fall_h) / G).sqrt();
            let ground = 0.0;
            if age < swell {
                p.on(Layer::Base);
                // a bead gathers at the end of the run, sags and stretches
                let u = age / swell;
                let len = if u < 0.35 {
                    1.0
                } else if u < 0.75 {
                    2.0
                } else {
                    3.0
                };
                let mut j = 0.0;
                while j < len {
                    p.px(w.x, w.yb + j, if j == len - 1.0 { c[2] } else { c[3] });
                    j += 1.0;
                }
                if len == 3.0 {
                    p.px(w.x - 1.0, w.yb + 2.0, c[1]);
                }
                p.px(w.x, w.yb + len - 2.0, if u > 0.5 { c[5] } else { c[4] });
            } else if age < swell + fall {
                p.on(Layer::Base);
                let f = age - swell;
                let y = w.yb + 2.0 + 0.5 * G * f * f;
                drop(p, &c, w.x, y, G * f, if big { 2.0 } else { 1.0 });
            } else {
                p.on(Layer::Back);
                splat(p, &c, w.x, ground, age - swell - fall, big, w.mx * 31.0 + k);
            }
            k += 1.0;
        }
    }
    // the heartbeat squeezes a little spurt from the first wound: droplets streak out and fall
    let w = &ws[0];
    p.on(Layer::Base);
    if ph < SPURT_LIFE {
        for j in 0..o.num("spurt") as usize {
            let vx = w.side * (SPURT_VX.0 + SPURT_VX.1 * rand!(j, 7));
            let vy = -(SPURT_VY.0 + SPURT_VY.1 * rand!(j, 8));
            let tt = ph - j as f64 * 0.012;
            if tt <= 0.0 {
                continue;
            }
            let x = w.x + travel(vx, 0.0, SPURT_DRAG.0, tt);
            let y = w.y0 + travel(vy, SPURT_G, SPURT_DRAG.1, tt);
            let x2 = w.x + travel(vx, 0.0, SPURT_DRAG.0, tt - SPURT_TAIL);
            let y2 = w.y0 + travel(vy, SPURT_G, SPURT_DRAG.1, tt - SPURT_TAIL);
            if y >= -1.0 {
                continue;
            }
            p.line(x2, y2, x, y, if j % 3 != 0 { c[3] } else { c[2] }, 1.0);
            p.px(x, y, if j % 2 != 0 { c[5] } else { c[4] });
        }
    }
}
