// The dust drifting in the light and the light squeezing through follow Sprite Fusion's open-source holy light
// (https://www.spritefusion.com/pixel-art-vfx/holy-light), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{glint, rect, screen_meta, Clip, H, HU, W};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "Blinds",
        desc: "Slats catch the light edge-on, then tilt shut top to bottom, lit rims glinting as warm light squeezes through the closing gaps with dust in it; then they tilt open and fade.",
        tags: ["blinds", "slats", "light", "wipe"],
        duration: D,
        options: r##"{ "color": "#0b0a10", "seed": 1, "palette": ["#1a120c", "#33241a", "#5a4030", "#8a6848", "#c09a6a", "#e8cc98", "#fff0cc", "#ffffff"], "slats": 12, "stagger": 0.038, "dust": 0.8, "shine": 1 }"##,
        controls: &[
            Control { key: "slats", label: "Slats", group: "Slats", help: "How many slats cover the screen.", kind: ControlKind::Count { min: 4, max: 16 } },
            Control { key: "stagger", label: "Stagger", group: "Timing", help: "Delay between one slat starting to tilt and the next, in seconds.", kind: ControlKind::Num { min: 0.0, max: 0.04, step: 0.002 } },
            Control { key: "dust", label: "Dust", group: "Light", help: "How often dust drifts into the light.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "shine", label: "Light strength", group: "Light", help: "Strength of the light on the rims and through the gaps.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "color", label: "Slat shadow", group: "Colour", help: "Colour of the dark undersides and the covered screen.", kind: ControlKind::Color },
            Control { key: "palette", label: "Light palette", group: "Colour", help: "Slat and light colours, dark to bright.", kind: ControlKind::Palette },
        ],
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SHUT0: f64 = 0.08;
const OPEN0: f64 = 1.02;
const TURN: f64 = 0.42;
const OSTEP: f64 = 0.03;
const OTURN: f64 = 0.4;
const FADE0: f64 = 1.72;
const FADE1: f64 = 1.94;

// how far slat i has turned: 0 edge-on, π/2 flat and shut (a little past while it settles)
fn angle(i: f64, t: f64, step: f64) -> f64 {
    if t < OPEN0 {
        return (PI / 2.0) * ease::out_back_s(clamp01((t - SHUT0 - i * step) / TURN), 1.6);
    }
    (PI / 2.0) * (1.0 - ease::in_out_cubic(clamp01((t - OPEN0 - i * OSTEP) / OTURN)))
}

struct Blinds {
    c: Vec<u32>,
    ink: u32,
    r: Rng,
    ps: Particles,
    t: f64,
    end: f64,
    n: usize,
    step: f64,
    lt: f64,
    dust: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let ink = o.color("color");
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), ..Default::default() });
    Box::new(Blinds { c, ink, r, ps, t: 0.0, end: D - 0.05, n: o.num("slats") as usize, step: o.num("stagger"), lt: o.num("shine"), dust: o.num("dust") })
}

impl Sim for Blinds {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (t, r) = (self.t, &self.r);
        // dust drifts in the light coming through
        if t < FADE0 && r.chance(self.dust) {
            let i = r.int(0.0, self.n as f64 - 1.0);
            let th = angle(i, t, self.step);
            if th > 0.2 && th < 1.45 {
                let x = r.range(0.0, W);
                let y = (i + 1.0) * (H / self.n as f64) + r.range(-2.0, 2.0);
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(2.0, 8.0);
                let life = js::min(r.range(0.5, 1.0), self.end - t);
                self.ps.spawn(P::EMBER, x, y, vx, vy, life, 0, 1.0, 0.0, 0);
            }
        }
        self.ps.update(dt);
    }

    fn draw(&mut self, p0: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let (c, ink, t) = (&self.c, self.ink, self.t);
        let (n, step, lt) = (self.n, self.step, self.lt);
        let sh = H / n as f64;
        let clip = Clip::to(p0);
        let mut open = [1u8; HU];
        for i in 0..n {
            let fi = i as f64;
            let h = js::max(1.0, (sh + 1.0) * js::sin(angle(fi, t, step)).abs());
            let yc = (fi + 0.5) * sh;
            let mut y = js::max(0.0, (yc - h / 2.0 - 0.5).ceil());
            while y <= js::min(H - 1.0, (yc + h / 2.0 - 0.5).floor()) {
                open[y as usize] = 0;
                y += 1.0;
            }
        }
        let open_at = |y: f64| (0.0..H).contains(&y) && open[y as usize] != 0;
        // the dust is behind the slats: it only shows (and only shines) in the gaps
        for q in &self.ps.list {
            let y = q.y.floor();
            let k = q.life / q.max;
            if q.delay > 0.0 || y < 0.0 || y >= H || !open_at(y) || q.x < 0.0 || q.x >= W {
                continue;
            }
            // some catch the light as little twinkling crosses
            let tw = (q.seed % 1.0) < 0.3 && js::sin(t * 14.0 + q.seed) > 0.0;
            p0.px(q.x, y, if tw || k > 0.5 { WHITE } else { c[5] });
            if tw {
                clip.run(p0, |p| {
                    for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                        if open_at(y + dy) {
                            p.px(q.x + dx, y + dy, c[6]);
                        }
                    }
                });
            }
            p0.light(q.x, y, c[6], (if tw { 0.7 } else { 0.4 }) * k);
        }
        let fade = 1.0 - clamp01((t - FADE0) / (FADE1 - FADE0));
        let appear = clamp01(t / SHUT0);
        for i in 0..n {
            let fi = i as f64;
            let th = angle(fi, t, step);
            let s = js::sin(th);
            let co = js::cos(th);
            let yc = (fi + 0.5) * sh;
            let h = js::max(1.0, (sh + 1.0) * s.abs());
            let y0 = js::max(0.0, (yc - h / 2.0 - 0.5).ceil());
            let y1 = js::min(H - 1.0, (yc + h / 2.0 - 0.5).floor());
            let under = th > PI / 2.0; // turned past flat: the shadowed underside shows
            // edge-on, the slat is just its lit edge: it brightens in at the start and fades out at the end
            if h < 2.5 {
                let k = js::min(appear, fade);
                if k <= 0.0 {
                    continue;
                }
                let yy = js::round(yc - 0.5);
                rect(p0, 0.0, yy, W, 1.0, if k > 0.66 { c[6] } else if k > 0.33 { c[4] } else { c[2] });
                if h >= 1.5 && yy + 1.0 < H {
                    rect(p0, 0.0, yy + 1.0, W, 1.0, if k > 0.5 { c[3] } else { c[1] });
                }
                let mut x = 0.0;
                while x < W {
                    p0.light(x, yy, c[5], 0.18 * lt * k);
                    x += 2.0;
                }
                continue;
            }
            // tilted: a lit top rim, a sheen, a face that darkens as it turns flat to us, a shadowed underside
            let lit = if under { 0.0 } else { co };
            let mut y = y0;
            while y <= y1 {
                // the face is lit from above: brightest just under the rim, falling away down it
                let r = y - y0;
                let last = y == y1;
                let v = r / js::max(1.0, y1 - y0);
                let f = lit * (1.0 - v * 0.8);
                let col = if r == 0.0 {
                    if lit > 0.55 {
                        WHITE
                    } else if lit > 0.3 {
                        c[6]
                    } else if lit > 0.12 {
                        c[4]
                    } else {
                        ink
                    }
                } else if r == 1.0 {
                    if lit > 0.45 {
                        c[5]
                    } else if lit > 0.2 {
                        c[3]
                    } else {
                        ink
                    }
                } else if last {
                    ink
                } else if f > 0.55 {
                    c[3]
                } else if f > 0.35 {
                    c[2]
                } else if f > 0.15 {
                    c[1]
                } else {
                    ink
                };
                rect(p0, 0.0, y, W, 1.0, col);
                if r == 0.0 && lit > 0.12 {
                    let mut x = 0.0;
                    while x < W {
                        p0.light(x, y, c[5], 0.35 * lt * lit);
                        x += 2.0;
                    }
                }
                y += 1.0;
            }
            // light squeezes through the gap under the slat, brighter as the gap narrows
            let gap = sh - h;
            if gap > 0.5 && th > 0.12 && !under {
                let k = (0.2 + 0.45 * js::pow(1.0 - gap / sh, 1.5)) * js::min(1.0, th / 0.4);
                let gy = y1 + 1.0;
                let mut y = gy;
                while y < js::min(H, gy + gap.ceil()) {
                    let v = (y - gy + 0.5) / gap;
                    let kk = k * (1.0 - (v - 0.5).abs() * 1.2);
                    if kk > 0.01 {
                        let mut x = 0.0;
                        while x < W {
                            p0.light(x, y, c[6], kk * lt);
                            p0.light(x, y, c[4], kk * 0.5 * lt);
                            x += 1.0;
                        }
                    }
                    y += 1.0;
                }
            }
            // a glint runs along the lit rim as the slat turns
            let u = if t < OPEN0 { clamp01((t - SHUT0 - fi * step) / TURN) } else { clamp01((t - OPEN0 - fi * OSTEP) / OTURN) };
            if lit > 0.3 && u > 0.05 && u < 0.95 {
                clip.run(p0, |p| glint(p, W * (if t < OPEN0 { u } else { 1.0 - u }), y0, 6.0 * js::sin(PI * u), u * 3.0, c[6], c[5], 1.0));
            }
        }
    }
}
