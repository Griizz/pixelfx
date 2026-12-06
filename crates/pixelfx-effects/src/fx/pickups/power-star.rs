// The rays and the white-hearted glints follow Sprite Fusion's open-source sparkle
// (https://www.spritefusion.com/pixel-art-vfx/sparkle), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, glint, Offscreen};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.6;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Power star",
        desc: "A fat bevelled star rocks side to side and swells on each beat, rays of light turning slowly behind it, sparks spinning off its points.",
        tags: &["pickup", "star", "power-up", "invincible", "bonus", "loop"],
        size: [88.0, 84.0],
        origin: [44.0, 76.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#2a1604", "#5e3208", "#a05c0c", "#e09414", "#ffc626", "#ffe866", "#fff8c4", "#ffffff"], "seed": 9 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const HOVER: f64 = 25.0;
const RO: f64 = 11.5;
const RI: f64 = 5.2;
const BEATS: [f64; 2] = [0.25, 0.75];
const RAYS: usize = 10;

fn la() -> f64 {
    js::atan2(-0.8, -0.6)
}

// a beat: it swells fast and settles slowly
fn swell(ph: f64) -> f64 {
    let mut s = 0.0;
    for b in BEATS {
        let u = (((ph - b) % 1.0) + 1.0) % 1.0;
        s += js::exp(-u * 14.0) * (if 1.0 - u * 2.5 > 0.0 { 1.0 } else { 0.0 });
    }
    s
}

// the star: five arms, each with a ridge down its middle, the two halves catching the light differently
fn star(p: &mut Painter, c: &[u32], cx: f64, cy: f64, rot: f64, sc: f64) {
    let la = la();
    let mut l = Offscreen::new(44, 44);
    l.begin(cx.floor() - 21.0, cy.floor() - 21.0);
    l.fill(cx.floor() - 21.0, cy.floor() - 21.0, cx.floor() + 20.0, cy.floor() + 20.0, |px, py| {
        let dx = (px - cx) / sc;
        let dy = (py - cy) / sc;
        let r = js::hypot(dx, dy);
        if r > RO + 0.5 {
            return 0;
        }
        let mut a = js::atan2(dy, dx) - rot + PI / 2.0;
        a = ((a % TAU) + TAU) % TAU;
        let k = (a / (PI / 5.0)).floor();
        let half = k % 2.0;
        let tip = ((k / 2.0).floor() + half) * ((2.0 * PI) / 5.0);
        let hs = if half != 0.0 { -1.0 } else { 1.0 };
        // inside the edge from this arm's tip to the inner corner beside it
        let ta = tip - PI / 2.0 + rot;
        let ia = ta + hs * (PI / 5.0);
        let tx = js::cos(ta) * RO;
        let ty = js::sin(ta) * RO;
        let ix = js::cos(ia) * RI;
        let iy = js::sin(ia) * RI;
        let ex = ix - tx;
        let ey = iy - ty;
        let side = (dx - tx) * ey - (dy - ty) * ex;
        let cside = -tx * ey + ty * ex;
        if side * cside < 0.0 {
            return 0;
        }
        // the facet slopes down from the ridge towards the inner corner: light it by that direction
        let n = ta + hs * (PI / 2.0);
        let lt = js::cos(n - la);
        let ridge = js::sin(js::atan2(dy, dx) - ta).abs() * r < 0.6;
        if r < 1.2 {
            return WHITE;
        }
        let to_light = js::cos(ta - la);
        if ridge {
            return if to_light > 0.3 {
                WHITE
            } else if to_light > -0.4 {
                c[6]
            } else {
                c[5]
            };
        }
        c[if lt > 0.6 {
            6
        } else if lt > 0.15 {
            5
        } else if lt > -0.35 {
            4
        } else if lt > -0.75 {
            3
        } else {
            2
        }]
    });
    l.outline(hex("#1a0e04"), false).draw(p, 0.0, 0.0, 1.0, None);
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let y = -HOVER - 1.5 * js::sin(ph * TAU * 2.0);
    let sw = swell(ph);
    blob_shadow(p, 0.0, 9.0 + 2.0 * sw, 0.7, 0.0);
    p.on(Layer::Base);
    // rays turning behind it: long and short by turns, one ray's width a loop, swelling with the beat
    let spin = ph * ((TAU / RAYS as f64) * 2.0);
    for i in 0..RAYS {
        let a = spin + (i as f64 * TAU) / RAYS as f64;
        let len = (if i % 2 != 0 { 22.0 } else { 34.0 }) * (1.0 + 0.18 * sw);
        let ca = js::cos(a);
        let sa = js::sin(a);
        let w = if i % 2 != 0 { 0.06 } else { 0.09 };
        p.shade(-len - 2.0, y - len - 2.0, len + 2.0, y + len + 2.0, |x, yy, out| {
            let rx = x;
            let ry = yy - y;
            let d = rx * ca + ry * sa;
            if !(8.0..=len).contains(&d) {
                return 0;
            }
            let q = (rx * sa - ry * ca).abs();
            let hw = 0.5 + d * w;
            if q > hw + 1.5 {
                return 0;
            }
            out.l = if q < hw * 0.5 { c[6] } else { c[5] };
            out.k = (0.32 + 0.22 * sw) * (if q < hw { 1.0 } else { 1.0 - (q - hw) / 1.5 }) * js::pow(1.0 - d / len, 1.2) * js::min(1.0, (d - 8.0) / 4.0);
            0
        });
        // a fine bright line down each long ray (clipped at the floor)
        if i % 2 == 0 {
            let d0 = RO + 3.0;
            let d1 = js::min(len * 0.88, if sa > 0.05 { (-2.0 - y) / sa } else { f64::INFINITY });
            if d1 > d0 {
                p.line(
                    ca * d0,
                    y + sa * d0,
                    ca * d1,
                    y + sa * d1,
                    |u: f64| if u < 0.35 { c[6] } else { c[5] },
                    |u: f64| (if u < 0.5 { 1.0 } else { 1.6 - u * 1.4 }) * (0.75 + 0.35 * sw),
                );
            }
        }
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let ph = t / D;
    let y = -HOVER - 1.5 * js::sin(ph * TAU * 2.0);
    let sw = swell(ph);
    let rot = 0.22 * js::sin(ph * TAU);
    let sc = 1.0 + 0.13 * sw;
    p.glow_ring(0.0, y, RO * sc + 3.0, 13.0, c[4], 0.32 + 0.25 * sw);
    p.glow(0.0, y, 6.0, c[6], 0.12 + 0.2 * sw);
    star(p, &c, 0.0, y, rot, sc);
    // on each beat a spark spins off every point
    p.on(Layer::Front);
    for b in BEATS {
        let age = ((((ph - b) % 1.0) + 1.0) % 1.0) * D;
        if age > 0.45 {
            continue;
        }
        for i in 0..5 {
            let a = rot + (i as f64 * TAU) / 5.0 - PI / 2.0;
            let sp = 70.0 + rand!(i, b * 10.0, 3) * 30.0;
            let tan = 35.0;
            let vx = js::cos(a) * sp - js::sin(a) * tan;
            let vy = js::sin(a) * sp + js::cos(a) * tan;
            let [x, yy] = fly(js::cos(a) * RO * sc, y + js::sin(a) * RO * sc, vx, vy, age, 60.0, 4.0);
            let k = 1.0 - age / 0.45;
            let col = if k > 0.5 { WHITE } else { c[6] };
            glint(p, x, yy, js::round(2.0 * k), col, 0.45 * k, scale(col, 0.8));
        }
    }
    // specks of light winking round it, and small stars popping one after another
    p.on(Layer::Base);
    let f = (ph * 24.0).floor();
    for i in 0..18 {
        let fi = i as f64;
        if rand!(f + fi * 3.0, i, seed) > 0.32 {
            continue;
        }
        let a = rand!(i, 1, seed) * TAU;
        let d = 13.0 + rand!(i, 2, seed) * 20.0;
        let sy = y + js::sin(a) * d * 0.85;
        if sy < -2.0 {
            p.px(js::cos(a) * d, sy, if rand!(f, i, 5) < 0.5 { WHITE } else { c[6] });
        }
    }
    for i in 0..4 {
        let fi = i as f64;
        let life = 0.3;
        let age = (((t - ((fi + 0.3) / 4.0) * D) % D) + D) % D;
        if age > life {
            continue;
        }
        let a = rand!(i, 7, seed) * TAU;
        let d = 15.0 + rand!(i, 8, seed) * 12.0;
        let k = js::sin((age / life) * PI);
        let col = if i % 2 != 0 { c[6] } else { WHITE };
        glint(p, js::cos(a) * d, y + js::sin(a) * d * 0.85, js::round(2.5 * k), col, 0.4 * k, scale(col, 0.8));
    }
    // a glint on the top arm now and then
    let g = ((ph + 0.1) % 0.5) / 0.5;
    if g < 0.14 {
        glint(p, -2.0 + rot * 4.0, y - 6.0, 3.0 * js::sin((g / 0.14) * PI), WHITE, 0.5, scale(WHITE, 0.8));
    }
}
