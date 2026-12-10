use super::lib_::{color_at, eyes, shape, Shape};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.6;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Poisoned",
        desc: "Sick to the bone: green rolls up the body in waves, dark veins creep from a wound, toxic sweat drips and hisses; every 0.8 s it wobbles, blisters pop and a ring pulses out.",
        tags: &["status", "poison", "toxic", "dot", "debuff", "sick", "loop"],
        size: [72.0, 64.0],
        origin: [36.0, 54.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#0e1d14", "#173320", "#23552e", "#318232", "#55b92f", "#8eea3f", "#cfff63", "#f6ffc2"],
            "veins": "#2c1a3a",
            "vein_count": 4,
            "vein_len": 11,
            "blisters": 3,
            "spray": 6,
            "waves": 2,
            "tint": 0.22,
            "ring": 22,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "waves", label: "Green waves", group: "Sickness", help: "Waves of green rolling up the body per cycle.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "tint", label: "Green tint", group: "Sickness", help: "How green the body stays between waves.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "vein_count", label: "Veins", group: "Veins", help: "Dark veins creeping out of the wound.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "vein_len", label: "Vein length", group: "Veins", help: "How far the veins creep.", kind: ControlKind::Num { min: 6.0, max: 18.0, step: 1.0 } },
            Control { key: "blisters", label: "Blisters", group: "Blisters", help: "Blisters swelling on each beat.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "spray", label: "Pop spray", group: "Blisters", help: "Droplets thrown when a blister pops.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "ring", label: "Ring size", group: "Pulse", help: "How far the green ring pulses out across the floor, in pixels.", kind: ControlKind::Num { min: 10.0, max: 28.0, step: 1.0 } },
            Control { key: "palette", label: "Poison colours", group: "Colour", help: "Green ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "veins", label: "Vein colour", group: "Colour", help: "Colour of the veins.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let sick = pose! { turn: 0.8, crouch: 4, lean: 4, hy: 1, fx: 2, fy: -20, bx: 8, by: -14, ffx: 3, fbx: -3 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, pose! { ..sick, x: -1, crouch: 5, lean: 5 }),
            key(0.2, pose! { ..sick, x: 0 }),
            key(0.5, pose! { ..sick, x: 1 }),
            key(0.8, pose! { ..sick, x: 1, crouch: 5, lean: 5 }),
            key(1.0, pose! { ..sick, x: 0 }),
            key(1.3, pose! { ..sick, x: -1 }),
            key(1.6, pose! { ..sick, x: -1, crouch: 5, lean: 5 }),
        ]),
        ..Act::DEFAULT
    }
}

const TICK: f64 = 0.8;
const G: f64 = 760.0;
fn since(t: f64) -> f64 {
    ((t % TICK) + TICK) % TICK
}
/// The effect draws the whole (sick, swaying) body, so the stand-in is hidden throughout.
pub fn actor_alpha(_t: f64, _o: &Opts) -> f64 {
    0.0
}

struct Blister {
    x: f64,
    y: f64,
    r: f64,
}
struct Body {
    veins: Vec<Vec<[f64; 3]>>,
    wound: [f64; 2],
    blisters: Vec<Vec<Blister>>,
    sweat: Vec<[f64; 2]>,
}

#[allow(clippy::too_many_arguments)]
fn walk(r: &Rng, s: &Shape, veins: &mut Vec<Vec<[f64; 3]>>, mut x: f64, mut y: f64, mut ang: f64, len: f64, depth: f64) {
    let mut pts = Vec::new();
    let mut st = 0.0;
    while st < len {
        ang += r.range(-0.5, 0.5);
        x += js::cos(ang);
        y += js::sin(ang);
        if !s.on(js::round(x), js::round(y)) {
            break;
        }
        pts.push([js::round(x), js::round(y), st / len]);
        if depth < 2.0 && st > 2.0 && r.chance(0.16) {
            let sg = r.sign();
            walk(r, s, veins, x, y, ang + sg * r.range(0.6, 1.1), len * 0.55, depth + 1.0);
        }
        st += 1.0;
    }
    veins.push(pts);
}

// worked out once per character (JS caches it per mask and seed)
fn body(a: &Actor, seed: f64, o: &Opts) -> Body {
    let s = shape(a);
    let (h, w) = (s.h, s.w);
    let r = Rng::new(seed * 7.0 + 3.0);
    let [l, rr] = s.rows[js::round(h * 0.6) as usize];
    let wx = rr - 1.0;
    let wy = js::round(h * 0.6);
    let mut veins = Vec::new();
    let nv = o.num("vein_count") as usize;
    let vein_len = o.num("vein_len");
    for i in 0..nv {
        walk(&r, &s, &mut veins, wx, wy, PI + (i as f64 / nv as f64 - 0.45) * 2.2, vein_len, 0.0);
    }
    let lum = |x: f64, y: f64| luma(color_at(a, x, y));
    let skin: Vec<[f64; 2]> = s.body.iter().filter(|&&[x, y]| lum(x, y) > 0.55 && s.on(x - 1.0, y) && s.on(x + 1.0, y)).copied().collect();
    let pick = |list: &[[f64; 2]]| list[(r.next() * list.len() as f64).floor() as usize];
    let nb = o.num("blisters") as usize;
    let blisters = (0..2)
        .map(|_| {
            (0..nb)
                .map(|_| {
                    let cand: Vec<[f64; 2]> = s.body.iter().filter(|&&[x, y]| y > 4.0 && s.on(x - 1.0, y) && s.on(x + 1.0, y) && s.on(x, y - 1.0)).copied().collect();
                    let [x, y] = pick(&cand);
                    Blister { x, y, r: r.range(1.1, 1.8) }
                })
                .collect()
        })
        .collect();
    let mut sweat = Vec::new();
    for e in eyes(a) {
        sweat.push([if e.x0 < w / 2.0 { e.x0 - 1.0 } else { e.x1 + 1.0 }, e.y0 - 1.0]);
    }
    for side in [-1.0, 1.0] {
        let hand = s.body.iter().find(|&&[x, y]| y > h * 0.5 && y < h * 0.7 && (if side < 0.0 { x <= l + 1.0 } else { x >= rr - 1.0 }) && !s.on(x, y + 1.0));
        if let Some(&hd) = hand {
            sweat.push(hd);
        }
    }
    if sweat.is_empty() {
        sweat.push(pick(if !skin.is_empty() { &skin } else { &s.body }));
    }
    Body { veins, wound: [wx, wy], blisters, sweat }
}

// the sway: the body leans from the feet, the head moving most; on the tick, every row wobbles a pixel
fn offsets(t: f64, h: f64) -> impl Fn(f64) -> f64 {
    let lean = 1.3 * js::sin((t / D) * TAU);
    let ph = since(t);
    let wob = ph < 0.12;
    let w = if wob { js::sin((ph / 0.12) * PI) } else { 0.0 };
    move |my: f64| js::round(lean * (1.0 - my / h) + w * js::sin(my * 0.42 + ph * 40.0))
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let pc = fit(&o.ramp("palette"), 8);
    let ring = o.num("ring");
    let ph = since(t);
    // a green ring pulses out across the floor on the tick (far half), the floor glows sick
    let k = ph / 0.55;
    if k < 1.0 {
        band(p, 0.0, 0.0, 5.0 + ring * k.sqrt(), 0.18, js::max(1.0, 2.5 * (1.0 - k)), 1.0 - k, &[pc[3], pc[4], pc[5], pc[6]], |g| js::sin(g) < 0.0, false);
    }
    p.shade(-28.0, -3.0, 28.0, 6.0, |x, y, out| {
        let d = js::hypot(x / 24.0, (y - 0.5) / 4.0);
        if d < 1.0 {
            out.l = pc[4];
            out.k = (0.14 + 0.2 * js::exp(-ph / 0.2)) * (1.0 - d) * (1.0 - d);
        }
        0
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let pc = fit(&o.ramp("palette"), 8);
    let a = o.actor().unwrap();
    let s = shape(a);
    let h = s.h;
    let b = body(a, o.num("seed"), o);
    let off = offsets(t, h);
    let ph = since(t);
    let tick = (t / TICK).floor() % 2.0;
    let vein = o.color("veins");
    let (waves, tint, spray, ring) = (o.num("waves"), o.num("tint"), o.num("spray") as usize, o.num("ring"));
    // the body, swaying, its own colours sickened by green that rolls up it in waves
    for &[mx, my] in &s.body {
        let c = color_at(a, mx, my);
        let l = luma(c);
        let wave = 0.5 + 0.5 * js::sin(TAU * ((my / h) * 1.6 + (t / D) * waves));
        let sick = pc[clamp(1.0 + js::round(l * 6.2), 1.0, 7.0) as usize];
        let k = tint + 0.4 * wave * wave;
        p.px(a.x + mx + off(my), a.y + my, mix(c, if wave > 0.85 && l > 0.4 { mix(sick, pc[6], 0.3) } else { sick }, k));
    }
    // veins creeping out from the wound and drawing back
    let grow = smooth(0.0, D * 0.55, t) * (1.0 - smooth(D * 0.62, D, t)) * 1.15;
    for pts in &b.veins {
        for &[x, y, u] in pts {
            if u < grow {
                p.px(a.x + x + off(y), a.y + y, if u > grow - 0.12 { pc[2] } else { vein });
            }
        }
    }
    let [wx, wy] = b.wound;
    p.px(a.x + wx + off(wy), a.y + wy, pc[6]);
    p.px(a.x + wx + off(wy) - 1.0, a.y + wy, pc[3]);
    p.glow(a.x + wx, a.y + wy, 6.0, pc[5], 0.3);
    // blisters: on the tick they swell up out of the skin, shine, and pop
    for bl in &b.blisters[tick as usize] {
        let x = a.x + bl.x + off(bl.y);
        let y = a.y + bl.y;
        let grow2 = clamp(ph / 0.16, 0.0, 1.0);
        let pop = ph > 0.38;
        if !pop {
            let r = bl.r * grow2;
            p.circle(x, y, r + 0.6, pc[3], 1.0);
            p.circle(x - 0.2, y - 0.2, r, pc[5], 1.0);
            if r > 0.8 {
                p.px(x - 0.5, y - 0.8, WHITE);
            }
            p.glow(x, y, 4.0, pc[5], 0.3 * grow2);
        } else if ph < 0.56 {
            let k = (ph - 0.38) / 0.18;
            for j in 0..spray {
                let an = (j as f64 / spray as f64) * TAU + bl.x;
                let d = bl.r + 0.5 + k * 3.5;
                p.dot(x + js::cos(an) * d, y + js::sin(an) * d - k * 2.0, if j % 2 != 0 { pc[6] } else { pc[5] }, 1.2 - k);
            }
            p.glow(x, y, 6.0, pc[6], 0.4 * (1.0 - k));
        }
    }
    // toxic sweat: beads gather, run, fall and hiss on the floor
    for (i, &[sx, sy]) in b.sweat.iter().enumerate() {
        p.on(Layer::Base);
        let per = D / 2.0;
        let age = (((t - i as f64 * 0.37) % per) + per) % per;
        let gather = 0.35;
        let x = a.x + sx + 0.5 + off(sy);
        let y0 = a.y + sy;
        if age < gather {
            let k = age / gather;
            let run = js::round(k * 2.0);
            p.px(x, y0 + run, if k > 0.5 { pc[6] } else { pc[5] });
            if k > 0.5 {
                p.px(x, y0 + run - 1.0, pc[4]);
            }
            continue;
        }
        let f = age - gather;
        let fall_h = -1.0 - (y0 + 2.0);
        let tf = ((2.0 * js::max(1.0, fall_h)) / G).sqrt();
        if f < tf {
            let y = y0 + 2.0 + 0.5 * G * f * f;
            p.line(x, y - js::min(3.0, G * f * 0.012), x, y, pc[4], 1.0);
            p.px(x, y, pc[6]);
            continue;
        }
        let hh = f - tf;
        if hh > 0.4 {
            continue;
        }
        // the hiss: a green fleck spreads, a wisp of vapour curls up, sizzle sparks
        let k = hh / 0.4;
        p.on(Layer::Back);
        p.line(x - 1.0 - k * 2.0, -1.0, x + 1.0 + k * 2.0, -1.0, pc[if k < 0.4 { 6 } else { 4 }], 1.2 - k);
        p.on(Layer::Front);
        for j in 0..3 {
            let jf = j as f64;
            p.dot(x + (jf - 1.0) * (2.0 + 3.0 * k), -2.0 - jf % 2.0 - 5.0 * k * (1.0 - k), pc[6], 1.0 - k);
        }
        p.disc(x + js::sin(k * 6.0) * 1.5, -3.0 - k * 6.0, 1.0 + 1.5 * k, pc[5], 0.35 * (1.0 - k));
        p.glow(x, -1.5, 5.0, pc[5], 0.35 * (1.0 - k));
    }
    // the near half of the floor ring
    p.on(Layer::Back);
    let k = ph / 0.55;
    if k < 1.0 {
        band(p, 0.0, 0.0, 5.0 + ring * k.sqrt(), 0.18, js::max(1.0, 2.5 * (1.0 - k)), 1.0 - k, &[pc[3], pc[4], pc[5], pc[6]], |g| js::sin(g) >= 0.0, false);
    }
    // a sick light on the body, surging with the tick
    p.glow(0.0, a.y + h * 0.45, 26.0, pc[4], 0.14 + 0.2 * js::exp(-ph / 0.18));
}
