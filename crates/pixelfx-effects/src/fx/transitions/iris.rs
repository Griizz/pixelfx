// The motes drifting in the light and the glints follow Sprite Fusion's open-source holy-light and sparkle
// (https://www.spritefusion.com/pixel-art-vfx/sparkle), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{glint, rect, screen_meta, Clip, H, W};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.2;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "Iris",
        desc: "A lit iris closes onto a warm spotlight where dust drifts, holds as its rim twinkles, snaps shut into a glint, then pops open from a flash with a white-hot rim throwing sparks.",
        tags: ["iris", "circle", "spotlight", "wipe"],
        duration: D,
        options: r##"{ "color": "#0b0a10", "seed": 1, "palette": ["#1c140c", "#3b2a18", "#6e5233", "#a8875a", "#d9bd8a", "#f3e2bd", "#fff7e8", "#ffffff"], "focus": [160, 100], "spot": 24, "rim": 5, "depth": 16, "dust": 0.25, "twinkle": 0.3, "sparks": 40, "glow": 1 }"##,
        controls: &[
            Control { key: "spot", label: "Spotlight radius", group: "Iris", help: "Radius of the spotlight the iris holds on.", kind: ControlKind::Num { min: 8.0, max: 70.0, step: 1.0 } },
            Control { key: "rim", label: "Rim width", group: "Iris", help: "Width of the lit rim.", kind: ControlKind::Num { min: 2.0, max: 12.0, step: 1.0 } },
            Control { key: "depth", label: "Inner light depth", group: "Light", help: "How far the light reaches in from the rim.", kind: ControlKind::Num { min: 0.0, max: 40.0, step: 1.0 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the light on the rim and in the spotlight.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "dust", label: "Dust", group: "Sparkle", help: "How often dust drifts up through the spotlight.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "twinkle", label: "Rim twinkles", group: "Sparkle", help: "How often the rim twinkles while it holds.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "sparks", label: "Pop sparks", group: "Sparkle", help: "Sparks thrown out when it pops open.", kind: ControlKind::Count { min: 1, max: 120 } },
            Control { key: "color", label: "Cover colour", group: "Colour", help: "Colour of the dark that covers the screen.", kind: ControlKind::Color },
            Control { key: "palette", label: "Spotlight palette", group: "Colour", help: "Light and rim colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CLOSE: f64 = 0.62;
const SNAP: f64 = 0.9;
const SHUT: f64 = 0.99;
const POP: f64 = 1.2;
const OPEN: f64 = 1.75;

struct Iris {
    c: Vec<u32>,
    ink: u32,
    r: Rng,
    fx: f64,
    fy: f64,
    r0: f64,
    ps: Particles,
    lights: Lights,
    t: f64,
    shut: bool,
    popped: bool,
    prev_r: f64,
    end: f64,
    rs: f64,
    rw: f64,
    glo: f64,
    gl: f64,
    dust: f64,
    twinkle: f64,
    sparks: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let ink = o.color("color");
    let r = Rng::new(o.num("seed"));
    let focus = o.nums("focus");
    let (fx, fy) = (focus[0], focus[1]);
    let r0 = js::max_n(&[[0.0, 0.0], [W, 0.0], [0.0, H], [W, H]].map(|[x, y]| js::hypot(x - fx, y - fy))) + o.num("rim") + 2.0;
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), ..Default::default() });
    Box::new(Iris {
        c,
        ink,
        r,
        fx,
        fy,
        r0,
        ps,
        lights: Lights::new(),
        t: 0.0,
        shut: false,
        popped: false,
        prev_r: r0,
        end: D - 0.05,
        rs: o.num("spot"),
        rw: o.num("rim"),
        glo: o.num("depth"),
        gl: o.num("glow"),
        dust: o.num("dust"),
        twinkle: o.num("twinkle"),
        sparks: o.num("sparks") as usize,
    })
}

impl Iris {
    // the hole's radius: closing, breathing on the spotlight, snapping shut; then popping open
    fn radius(&self, t: f64) -> f64 {
        let r0 = self.r0;
        if t < CLOSE {
            self.rs + (r0 - self.rs) * (1.0 - ease::in_out_cubic(t / CLOSE))
        } else if t < SNAP {
            self.rs + js::sin((t - CLOSE) * 22.0) * 0.8 * (1.0 - (t - CLOSE) / (SNAP - CLOSE))
        } else if t < SHUT {
            self.rs * (1.0 - ease::in_cubic((t - SNAP) / (SHUT - SNAP)))
        } else if t < POP {
            0.0
        } else {
            r0 * ease::out_quart(clamp01((t - POP) / (OPEN - POP)))
        }
    }
}

impl Sim for Iris {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let r = self.radius(t);
        let (c, rg, fx, fy) = (&self.c, &self.r, self.fx, self.fy);
        // dust drifts up through the spotlight while it holds
        if t > CLOSE - 0.25 && t < SNAP && rg.chance(self.dust) {
            let a = rg.range(0.0, TAU);
            let d = rg.next().sqrt() * r * 0.9;
            let vx = rg.range(-6.0, 6.0);
            let vy = -rg.range(4.0, 14.0);
            let life = rg.range(0.4, 0.8);
            self.ps.spawn(P::EMBER, fx + js::cos(a) * d, fy + js::sin(a) * d, vx, vy, life, 0, 1.0, 0.0, 0);
        }
        // the rim twinkles as it holds
        if t > CLOSE - 0.1 && t < SNAP && rg.chance(self.twinkle) {
            let a = rg.range(0.0, TAU);
            let life = rg.range(0.2, 0.4);
            let col = if rg.chance(0.5) { WHITE } else { c[6] };
            let size = rg.range(1.0, 2.4);
            self.ps.spawn(P::STAR, fx + js::cos(a) * (r + 1.0), fy + js::sin(a) * (r + 1.0), 0.0, 0.0, life, col, size, 0.0, 0);
        }
        if !self.shut && t >= SHUT {
            self.shut = true;
            self.lights.add(fx, fy, 50.0, c[5], 0.7, 0.3);
        }
        if !self.popped && t >= POP {
            // pop: a white flash, sparks thrown out of the opening
            self.popped = true;
            self.lights.add(fx, fy, 140.0, c[5], 0.7, 0.45);
            self.lights.add(fx, fy, 50.0, WHITE, 0.9, 0.12);
            for _ in 0..self.sparks {
                let a = rg.range(0.0, TAU);
                let v = rg.range(150.0, 420.0);
                let life = rg.range(0.2, 0.5);
                self.ps.spawn(P::SPARK, fx + js::cos(a) * 3.0, fy + js::sin(a) * 3.0, js::cos(a) * v, js::sin(a) * v, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // as the rim races out it sheds glinting motes that fly on and fade
        if t > POP && t < OPEN - 0.1 {
            let vr = (r - self.prev_r) / dt;
            for _ in 0..2 {
                if !rg.chance(0.6) {
                    continue;
                }
                let a = rg.range(0.0, TAU);
                let x = fx + js::cos(a) * r;
                let y = fy + js::sin(a) * r;
                if x < 0.0 || y < 0.0 || x >= W || y >= H {
                    continue;
                }
                let life = js::min(rg.range(0.2, 0.45), self.end - t);
                let col = if rg.chance(0.5) { c[6] } else { c[5] };
                self.ps.spawn(P::MOTE, x, y, js::cos(a) * vr * 0.35, js::sin(a) * vr * 0.35, life, col, 0.7, 0.0, 0);
            }
        }
        self.prev_r = r;
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn draw(&mut self, p0: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let (c, ink, t, fx, fy) = (&self.c, self.ink, self.t, self.fx, self.fy);
        let (rw0, glo, gl) = (self.rw, self.glo, self.gl);
        let clip = Clip::to(p0);
        let r = self.radius(t);
        // the rim's heat: warm while it closes, white-hot as it pops, cooling as it opens
        let hot = if t >= POP {
            1.0 - smooth(POP, OPEN, t)
        } else if t < SNAP {
            0.45 + 0.25 * smooth(CLOSE - 0.2, CLOSE, t)
        } else {
            0.7
        };
        let rw = rw0 + (if t >= POP { 3.0 * hot } else { 0.0 });
        if t < OPEN + 0.05 && !((SHUT..POP).contains(&t) && r <= 0.0) {
            let mut y = 0.0;
            while y < H {
                let dy = y + 0.5 - fy;
                let xo = js::max(0.0, js::pow(r + rw, 2.0) - dy * dy).sqrt();
                if xo <= 0.0 {
                    rect(p0, 0.0, y, W, 1.0, ink);
                    y += 1.0;
                    continue;
                }
                let a0 = clamp((fx - xo).floor(), 0.0, W);
                let b1 = clamp((fx + xo).ceil(), 0.0, W);
                if a0 > 0.0 {
                    rect(p0, 0.0, y, a0, 1.0, ink);
                }
                if b1 < W {
                    rect(p0, b1, y, W - b1, 1.0, ink);
                }
                // the rim band and the light just inside it
                let g = if r > glo { js::max(0.0, js::pow(r - glo, 2.0) - dy * dy).sqrt() } else { 0.0 };
                let mut x = a0;
                while x < b1 {
                    let dx = x + 0.5 - fx;
                    if dx.abs() < g {
                        x += 1.0;
                        continue;
                    }
                    let d = js::hypot(dx, dy) - r;
                    if d >= 0.0 {
                        // a bevel lit from the top left: bright there, a step darker round the far side
                        let q = d / rw;
                        let lit = 0.5 - 0.5 * (dx * 0.7 + dy * 0.7) / (r + d + 0.01);
                        let h = hot * (0.55 + 0.6 * lit);
                        let col = if q >= 1.0 {
                            ink
                        } else if q < 0.2 {
                            if h > 0.5 {
                                WHITE
                            } else if h > 0.3 {
                                c[6]
                            } else {
                                c[5]
                            }
                        } else if q < 0.4 {
                            if h > 0.38 {
                                c[6]
                            } else {
                                c[5]
                            }
                        } else if q < 0.65 {
                            if h > 0.3 {
                                c[5]
                            } else {
                                c[4]
                            }
                        } else if q < 0.85 {
                            c[3]
                        } else {
                            c[2]
                        };
                        p0.px(x, y, col);
                        if q < 0.5 {
                            p0.light(x, y, c[5], 0.45 * gl * h * (1.0 - q * 2.0));
                        }
                    } else if d > -glo {
                        p0.light(x, y, c[5], (0.18 + 0.3 * hot) * gl * js::pow(1.0 + d / glo, 2.0));
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
        } else if (SHUT..POP).contains(&t) {
            rect(p0, 0.0, 0.0, W, H, ink);
        }
        let (ps, lights) = (&self.ps, &self.lights);
        clip.run(p0, |p| {
            // the spotlight's pool of light, gathering as the iris closes, hottest at its heart
            if r > 0.0 && r < 80.0 && t < SHUT {
                let k = 1.0 - r / 80.0;
                p.glow(fx, fy, r * 1.15 + 6.0, c[5], (0.18 + 0.32 * k) * gl);
                p.glow(fx, fy, r * 0.6 + 3.0, c[6], 0.25 * gl * k);
            }
            // light catches the iris as it turns: a glint runs once round the rim while it closes
            if t > 0.08 && t < SNAP {
                let a = -2.4 + ((t - 0.08) / (SNAP - 0.08)) * TAU;
                let gx = fx + js::cos(a) * (r + 1.0);
                let gy = fy + js::sin(a) * (r + 1.0);
                if gx > 2.0 && gy > 2.0 && gx < W - 2.0 && gy < H - 2.0 {
                    glint(p, gx, gy, 7.0 + 3.0 * js::sin(t * 9.0), t * 3.0, c[6], c[5], 0.9);
                }
            }
            // snapping shut: the light collapses into a glint that lingers in the dark
            let s = t - SHUT;
            if s > -0.06 && s < 0.22 {
                glint(p, fx, fy, 14.0 * (1.0 - (s + 0.01).abs() / 0.23), s * 4.0, c[6], c[5], 1.0);
            }
            // popping open: a flash at the heart
            let u = t - POP;
            if (0.0..0.18).contains(&u) {
                glint(p, fx, fy, 20.0 * (1.0 - u / 0.18), 0.4 - u * 3.0, c[6], c[5], 1.0);
                p.glow(fx, fy, 60.0, WHITE, 0.6 * (1.0 - u / 0.18));
            }
            ps.draw(p, None);
            lights.draw(p);
        });
    }
}
