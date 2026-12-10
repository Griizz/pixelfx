// The twinkles (spinning glints at the tips, motes shed as it turns) follow Sprite Fusion's open-source sparkle
// (https://www.spritefusion.com/pixel-art-vfx/sparkle), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{glint, rect, screen_meta, Clip, H, W};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.2;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "Star iris",
        desc: "A five-point star iris spins shut on the middle of the screen, its gold rim lit and its tips twinkling and shedding motes; it closes on a glint and spins open again from a flash.",
        tags: ["iris", "star", "gold", "wipe"],
        duration: D,
        // palette: PAL.gold
        options: r##"{ "color": "#0b0a10", "seed": 1, "palette": ["#1e1206", "#4a2c08", "#86520c", "#c48412", "#f0b424", "#ffe066", "#fff6c4", "#ffffff"], "focus": [160, 96], "points": 5, "pinch": 0.46, "turns": 1.6, "rim": 4, "motes": 0.35, "sparks": 24, "twinkle": 1, "glow": 1 }"##,
        controls: &[
            Control { key: "points", label: "Star points", group: "Star", help: "How many points the star has.", kind: ControlKind::Count { min: 3, max: 9 } },
            Control { key: "pinch", label: "Pinch", group: "Star", help: "How deep the notches between the points are; low is spikier.", kind: ControlKind::Num { min: 0.25, max: 0.85, step: 0.01 } },
            Control { key: "turns", label: "Spin", group: "Star", help: "How many turns it spins while closing and opening.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "rim", label: "Rim width", group: "Star", help: "Width of the gold rim.", kind: ControlKind::Num { min: 2.0, max: 8.0, step: 1.0 } },
            Control { key: "motes", label: "Tip motes", group: "Sparkle", help: "How often the tips shed motes as it turns.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "sparks", label: "Pop sparks", group: "Sparkle", help: "Stars thrown out when it opens.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "twinkle", label: "Tip twinkle", group: "Sparkle", help: "Size of the glints on the tips.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the light on the rim and in the star.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "color", label: "Cover colour", group: "Colour", help: "Colour of the dark that covers the screen.", kind: ControlKind::Color },
            Control { key: "palette", label: "Gold palette", group: "Colour", help: "Star and rim colours, dark to bright.", kind: ControlKind::Palette },
        ],
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CLOSE: f64 = 0.98;
const OPEN0: f64 = 1.16;
const OPEN1: f64 = 2.0;
const RMAX: f64 = 430.0;

// the star at t: its outer radius and its turn
fn star_at(t: f64, turns: f64) -> (f64, f64) {
    if t < CLOSE {
        return (RMAX * js::pow(1.0 - ease::in_out_quad(t / CLOSE), 1.3), -PI / 2.0 + ease::in_out_cubic(t / CLOSE) * turns * TAU);
    }
    if t < OPEN0 {
        return (0.0, 0.0);
    }
    let u = clamp01((t - OPEN0) / (OPEN1 - OPEN0));
    (RMAX * js::pow(ease::in_out_cubic(u), 1.15), -PI / 2.0 - ease::in_out_cubic(u) * turns * TAU)
}

fn points(fx: f64, fy: f64, r: f64, a: f64, n: usize, inner: f64) -> Vec<[f64; 2]> {
    (0..2 * n)
        .map(|i| {
            let rr = if i % 2 != 0 { r * inner } else { r };
            let an = a + (i as f64 * PI) / n as f64;
            [fx + js::cos(an) * rr, fy + js::sin(an) * rr]
        })
        .collect()
}

struct StarIris {
    c: Vec<u32>,
    ink: u32,
    r: Rng,
    fx: f64,
    fy: f64,
    ps: Particles,
    lights: Lights,
    t: f64,
    shut: bool,
    opened: bool,
    prev_a: f64,
    end: f64,
    n: usize,
    inner: f64,
    turns: f64,
    rw: f64,
    motes: f64,
    sparks: usize,
    tw: f64,
    gl: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let ink = o.color("color");
    let r = Rng::new(o.num("seed"));
    let focus = o.nums("focus");
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), ..Default::default() });
    let (n, turns) = (o.num("points") as usize, o.num("turns"));
    Box::new(StarIris {
        c,
        ink,
        r,
        fx: focus[0],
        fy: focus[1],
        ps,
        lights: Lights::new(),
        t: 0.0,
        shut: false,
        opened: false,
        prev_a: star_at(0.0, turns).1,
        end: D - 0.05,
        n,
        inner: o.num("pinch"),
        turns,
        rw: o.num("rim"),
        motes: o.num("motes"),
        sparks: o.num("sparks") as usize,
        tw: o.num("twinkle"),
        gl: o.num("glow"),
    })
}

impl Sim for StarIris {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, rg, fx, fy) = (&self.c, &self.r, self.fx, self.fy);
        let (sr, sa) = star_at(t, self.turns);
        let pts = points(fx, fy, sr, sa, self.n, self.inner);
        let spin = (sa - self.prev_a) / dt;
        // the tips shed gold motes as the star turns, flung off along their path
        if sr > 2.0 {
            let mut i = 0;
            while i < 2 * self.n {
                let [x, y] = pts[i];
                if x < 0.0 || y < 0.0 || x >= W || y >= H || !rg.chance(self.motes) {
                    i += 2;
                    continue;
                }
                let an = sa + (i as f64 * PI) / self.n as f64;
                let v = spin * sr * 0.25;
                let k = if rg.chance(0.6) { P::STAR } else { P::MOTE };
                let life = js::min(rg.range(0.25, 0.55), self.end - t);
                let col = if rg.chance(0.5) { c[6] } else { c[5] };
                let size = rg.range(0.6, 1.8);
                self.ps.spawn(k, x, y, -js::sin(an) * v + js::cos(an) * 20.0, js::cos(an) * v + js::sin(an) * 20.0, life, col, size, 0.0, 0);
                i += 2;
            }
        }
        if !self.shut && t >= CLOSE {
            self.shut = true;
            self.lights.add(fx, fy, 60.0, c[5], 0.7, 0.3);
        }
        if !self.opened && t >= OPEN0 {
            self.opened = true;
            self.lights.add(fx, fy, 120.0, c[5], 0.7, 0.4);
            self.lights.add(fx, fy, 40.0, WHITE, 0.8, 0.12);
            for _ in 0..self.sparks {
                let a = rg.range(0.0, TAU);
                let v = rg.range(60.0, 200.0);
                let life = rg.range(0.3, 0.6);
                let col = if rg.chance(0.5) { WHITE } else { c[6] };
                let size = rg.range(0.6, 2.0);
                self.ps.spawn(P::STAR, fx, fy, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
            }
        }
        self.prev_a = sa;
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn draw(&mut self, p0: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let (c, ink, t, fx, fy) = (&self.c, self.ink, self.t, self.fx, self.fy);
        let (n2, rw, tw, gl) = (2 * self.n, self.rw, self.tw, self.gl);
        let clip = Clip::to(p0);
        let (sr, sa) = star_at(t, self.turns);
        if (CLOSE..OPEN0).contains(&t) {
            rect(p0, 0.0, 0.0, W, H, ink);
        } else if sr < RMAX - 2.0 {
            let pts = points(fx, fy, sr, sa, self.n, self.inner);
            // the dark outside the star, row by row: the star's spans are where the outline crossings pair up
            let mut y = 0.0;
            while y < H {
                let yc = y + 0.5;
                let mut xs: Vec<f64> = Vec::new();
                let mut j = n2 - 1;
                for i in 0..n2 {
                    let [xi, yi] = pts[i];
                    let [xj, yj] = pts[j];
                    j = i;
                    if (yi > yc) != (yj > yc) {
                        xs.push(xi + ((yc - yi) * (xj - xi)) / (yj - yi));
                    }
                }
                xs.sort_by(|a, b| (a - b).partial_cmp(&0.0).unwrap());
                let mut x = 0.0;
                let mut k = 0;
                while k + 1 < xs.len() {
                    let a = clamp(js::round(xs[k]), 0.0, W);
                    if a > x {
                        rect(p0, x, y, a - x, 1.0, ink);
                    }
                    x = js::max(x, clamp(js::round(xs[k + 1]), 0.0, W));
                    k += 2;
                }
                if x < W {
                    rect(p0, x, y, W - x, 1.0, ink);
                }
                y += 1.0;
            }
            clip.run(p0, |p| {
                // the gold rim: along each edge, out into the dark, white where it faces the light
                let mut j = n2 - 1;
                for i in 0..n2 {
                    let [ax, ay] = pts[j];
                    let [bx, by] = pts[i];
                    j = i;
                    let l = js::hypot(bx - ax, by - ay);
                    if l < 0.5 {
                        continue;
                    }
                    let ux = (bx - ax) / l;
                    let uy = (by - ay) / l;
                    let nx = -uy;
                    let ny = ux; // outward for this winding
                    let lit = nx * -0.6 + ny * -0.8 > 0.1;
                    let mut sx = 0.0;
                    while sx <= l {
                        let x0 = ax + ux * sx;
                        let y0 = ay + uy * sx;
                        if !(x0 < -rw || y0 < -rw || x0 > W + rw || y0 > H + rw) {
                            let mut d = 0.0;
                            while d < rw {
                                let col = if d < 1.0 {
                                    if lit {
                                        WHITE
                                    } else {
                                        c[6]
                                    }
                                } else if d < 2.0 {
                                    c[5]
                                } else if d < 3.0 {
                                    c[4]
                                } else {
                                    c[3]
                                };
                                p.px(x0 + nx * d, y0 + ny * d, col);
                                d += 0.5;
                            }
                            if sx % 2.0 == 0.0 {
                                p.light(x0, y0, c[5], 0.5 * gl);
                            }
                        }
                        sx += 0.5;
                    }
                }
                // twinkles on the tips, and light pooling in the star as it closes
                let mut i = 0;
                while i < n2 {
                    let [x, y] = pts[i];
                    if !(x < 2.0 || y < 2.0 || x > W - 2.0 || y > H - 2.0) {
                        let fi = i as f64;
                        glint(p, x, y, (5.0 + 3.0 * js::sin(t * 13.0 + fi)) * tw, t * 2.0 + fi, c[6], c[5], 1.0);
                    }
                    i += 2;
                }
                if sr < 140.0 {
                    p.glow(fx, fy, sr * 0.7 + 8.0, c[5], 0.35 * gl * (1.0 - sr / 140.0));
                }
            });
        }
        let (ps, lights) = (&self.ps, &self.lights);
        clip.run(p0, |p| {
            // shutting: a glint where it closed; opening: a flash
            let u = t - CLOSE;
            if u > -0.05 && u < 0.2 {
                glint(p, fx, fy, 14.0 * (1.0 - u.abs() / 0.2), u * 4.0, c[6], c[5], 1.0);
            }
            let v = t - OPEN0;
            if (0.0..0.16).contains(&v) {
                glint(p, fx, fy, 18.0 * (1.0 - v / 0.16), 0.3 - v * 5.0, c[6], c[5], 1.0);
                p.glow(fx, fy, 50.0, WHITE, 0.5 * (1.0 - v / 0.16));
            }
            ps.draw(p, None);
            lights.draw(p);
        });
    }
}
