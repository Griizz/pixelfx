// The cut's tapered smear (white at the rim, cooling down the ramp with age), the dotted trace it leaves, the
// tip glint, the sparks off the end and the shavings flung off the line are adapted from Sprite Fusion's
// open-source slash (https://www.spritefusion.com/pixel-art-vfx/slash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{fill_convex, half_plane, rect, screen_meta, Clip, H, W};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.7;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "Slash wipe",
        desc: "A white-hot blade edge slices across the screen, light ahead of it and sparks spraying back over the cover; a second cut flashes through and the cover splits apart.",
        tags: ["slash", "blade", "cut", "sparks", "wipe"],
        duration: D,
        options: r##"{ "color": "#0b0a10", "seed": 2, "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#b8c9e8", "#e8f1ff", "#ffffff"], "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"], "spray": 0.035, "burst": 1, "halo": 18, "tip": 12, "shavings": 18, "split": 46, "apart": 1500, "glow": 1 }"##,
        controls: &[
            Control { key: "spray", label: "Spark bursts", group: "Blade", help: "How often the blade bites and throws a fountain of sparks.", kind: ControlKind::Num { min: 0.0, max: 0.12, step: 0.005 } },
            Control { key: "burst", label: "Burst size", group: "Blade", help: "Scales how many sparks each fountain throws.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "halo", label: "Light ahead", group: "Blade", help: "How far the light reaches ahead of the blade.", kind: ControlKind::Num { min: 4.0, max: 40.0, step: 1.0 } },
            Control { key: "glow", label: "Glow strength", group: "Blade", help: "Strength of the light along the blade and the seam.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "tip", label: "Cut sparks", group: "Second cut", help: "Sparks thrown from the end of the second cut.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "shavings", label: "Shavings", group: "Second cut", help: "Shavings flung off the length of the cut.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "split", label: "Split sparks", group: "Second cut", help: "Sparks that spray from the seam as the cover splits.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "apart", label: "Split speed", group: "Second cut", help: "How hard the halves fly apart.", kind: ControlKind::Num { min: 300.0, max: 4000.0, step: 100.0 } },
            Control { key: "color", label: "Cover colour", group: "Colour", help: "Colour of the cover that is cut.", kind: ControlKind::Color },
            Control { key: "palette", label: "Blade palette", group: "Colour", help: "Smear and light colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SL: f64 = 0.55;
const T0: f64 = 0.06;
const SWEEP: f64 = 0.62;
const E0: f64 = -(H / 2.0) * SL - 4.0;
const E1: f64 = W + (H / 2.0) * SL + 24.0;
const CUT: f64 = 0.84;
const CSW: f64 = 0.07;
const CHOLD: f64 = 0.05;
const CTRAIL: f64 = 0.12;
const SLIP: f64 = CUT + 0.12;
const SPLIT: f64 = CUT + CSW + CHOLD + CTRAIL;

fn cs() -> f64 {
    1.0 / js::hypot(1.0, SL)
}

// the blade edge: x where it crosses row y, and how fast it's moving
fn edge_at(t: f64) -> f64 {
    E0 + (E1 - E0) * ease::out_cubic(clamp01((t - T0) / SWEEP))
}
fn speed_at(t: f64) -> f64 {
    if t < T0 || t > T0 + SWEEP {
        0.0
    } else {
        ((E1 - E0) * 3.0 * js::pow(1.0 - (t - T0) / SWEEP, 2.0)) / SWEEP
    }
}
fn x_at(e: f64, y: f64) -> f64 {
    e + (H / 2.0 - y) * SL
}

struct Half {
    s: f64,
    pts: Vec<[f64; 2]>,
    mx: f64,
    my: f64,
    spin: f64,
}

struct Place {
    dx: f64,
    dy: f64,
    rot: f64,
    sep: f64,
}

struct SlashWipe {
    c: Vec<u32>,
    ink: u32,
    r: Rng,
    n: usize,
    ps: Particles,
    lights: Lights,
    ux: f64,
    uy: f64,
    nx: f64,
    ny: f64,
    a: [f64; 2],
    b: [f64; 2],
    lc: f64,
    halves: Vec<Half>,
    t: f64,
    acc: f64,
    entered: bool,
    tipped: bool,
    split: bool,
    end: f64,
    spray: f64,
    burst: f64,
    halo: f64,
    tip: usize,
    shavings: usize,
    split_n: usize,
    apart: f64,
    gl: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let ink = o.color("color");
    let r = Rng::new(o.num("seed"));
    let n = c.len();
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(o.ramp("sparks")), ..Default::default() });
    // the second cut: a "\\" through the middle, from where it enters the screen to where it leaves
    let th = r.range(0.42, 0.56);
    let ux = js::cos(th);
    let uy = js::sin(th);
    let nx = uy;
    let ny = -ux;
    let cx = W / 2.0 + r.range(-24.0, 24.0);
    let cy = H / 2.0 + r.range(-10.0, 10.0);
    // the halves overhang the screen a little, so slipping along the cut never uncovers an edge
    let area = [[-24.0, -24.0], [W + 24.0, -24.0], [W + 24.0, H + 24.0], [-24.0, H + 24.0]];
    let ends = [-1.0, 1.0].map(|s: f64| {
        // walk out along the cut until it leaves the screen
        let mut lo = 0.0;
        let mut hi = 400.0;
        for _ in 0..30 {
            let m = (lo + hi) / 2.0;
            let x = cx + s * ux * m;
            let y = cy + s * uy * m;
            if (0.0..=W).contains(&x) && (0.0..=H).contains(&y) {
                lo = m;
            } else {
                hi = m;
            }
        }
        [cx + s * ux * lo, cy + s * uy * lo]
    });
    let [a, b] = ends;
    let lc = js::hypot(b[0] - a[0], b[1] - a[1]);
    let halves = [1.0, -1.0]
        .iter()
        .map(|&s| {
            let pts = half_plane(&area, cx, cy, s * nx, s * ny);
            let mut mx = 0.0;
            let mut my = 0.0;
            let len = pts.len() as f64;
            for q in &pts {
                mx += q[0] / len;
                my += q[1] / len;
            }
            let spin = s * r.range(0.5, 0.9);
            Half { s, pts, mx, my, spin }
        })
        .collect();
    Box::new(SlashWipe {
        c,
        ink,
        r,
        n,
        ps,
        lights: Lights::new(),
        ux,
        uy,
        nx,
        ny,
        a,
        b,
        lc,
        halves,
        t: 0.0,
        acc: 0.0,
        entered: false,
        tipped: false,
        split: false,
        end: D - 0.05,
        spray: o.num("spray"),
        burst: o.num("burst"),
        halo: o.num("halo"),
        tip: o.num("tip") as usize,
        shavings: o.num("shavings") as usize,
        split_n: o.num("split") as usize,
        apart: o.num("apart"),
        gl: o.num("glow"),
    })
}

impl SlashWipe {
    // where a half of the cover is: it slips along the cut, then the halves fly apart, turning a little
    fn place_of(&self, hf: &Half) -> Place {
        let t = self.t;
        let slip = 5.0 * ease::out_cubic(clamp01((t - SLIP) / 0.12)) * (if hf.s > 0.0 { 1.0 } else { -0.4 });
        let u = js::max(0.0, t - SPLIT);
        let sep = 30.0 * u + 0.5 * self.apart * u * u;
        let rot = hf.spin * u * u;
        Place { dx: self.ux * slip + hf.s * self.nx * sep, dy: self.uy * slip + hf.s * self.ny * sep, rot, sep }
    }
}

fn moved(hf: &Half, pl: &Place, q: [f64; 2]) -> [f64; 2] {
    let c = js::cos(pl.rot);
    let s = js::sin(pl.rot);
    let lx = q[0] - hf.mx;
    let ly = q[1] - hf.my;
    [hf.mx + lx * c - ly * s + pl.dx, hf.my + lx * s + ly * c + pl.dy]
}

impl Sim for SlashWipe {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, rg, ux, uy, nx, ny, a, b) = (&self.c, &self.r, self.ux, self.uy, self.nx, self.ny, self.a, self.b);
        // the blade grinds through: sparks spray back over the cover, shavings flake off, light rides the edge
        let sp = speed_at(t);
        let e = edge_at(t);
        if !self.entered && t >= T0 {
            self.entered = true;
            self.lights.add(4.0, 4.0, 60.0, c[5], 0.6, 0.25);
        }
        // in bursts: each a fountain of sparks off one spot where the edge bites
        self.acc += sp * dt * self.spray;
        while self.acc > 1.0 {
            let y = rg.range(4.0, H - 4.0);
            let x = x_at(e, y) - 1.0;
            let a0 = PI + rg.range(-0.1, 0.6);
            let n = js::round(rg.int(5.0, 10.0) * self.burst);
            if !(x < 0.0 || x >= W) {
                let mut i = 0.0;
                while i < n {
                    let an = a0 + rg.range(-0.75, 0.75);
                    let v = rg.range(0.2, 1.0) * (140.0 + 0.22 * sp);
                    let yy = y + rg.range(-2.0, 2.0);
                    let life = rg.range(0.15, 0.4);
                    self.ps.spawn(P::SPARK, x, yy, js::cos(an) * v, js::sin(an) * v, life, WHITE, 1.0, 0.0, 0);
                    if rg.chance(0.4) {
                        let life = rg.range(0.2, 0.5);
                        let col = if rg.chance(0.5) { c[6] } else { c[5] };
                        self.ps.spawn(P::MOTE, x, y, js::cos(an) * v * 0.45, js::sin(an) * v * 0.45 - 20.0, life, col, 0.7, 0.0, 0);
                    }
                    i += 1.0;
                }
                let rr = rg.range(30.0, 46.0);
                self.lights.add(x, y, rr, c[5], 0.35, 0.14);
            }
            self.acc -= 1.0;
        }
        // the second cut lands: a glint at its end, sparks thrown on along it, shavings off its length
        if !self.tipped && t >= CUT + CSW {
            self.tipped = true;
            for _ in 0..self.tip {
                let an = js::atan2(uy, ux) + rg.range(-0.5, 0.5);
                let v = rg.range(150.0, 400.0);
                let life = rg.range(0.12, 0.35);
                self.ps.spawn(P::SPARK, b[0] - ux * 2.0, b[1] - uy * 2.0, js::cos(an) * v, js::sin(an) * v, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.shavings {
                let k = rg.range(0.1, 1.0);
                let x = a[0] + (b[0] - a[0]) * k;
                let y = a[1] + (b[1] - a[1]) * k;
                let s = rg.sign();
                let v = rg.range(30.0, 100.0);
                let life = rg.range(0.25, 0.55);
                let col = if rg.chance(0.5) { c[5] } else { c[4] };
                self.ps.spawn(P::MOTE, x, y, s * nx * v + ux * 20.0, s * ny * v - 10.0, life, col, 0.6, 0.0, 0);
            }
            for i in 0..5 {
                let fi = i as f64;
                self.lights.add(a[0] + (b[0] - a[0]) * (fi + 0.5) / 5.0, a[1] + (b[1] - a[1]) * (fi + 0.5) / 5.0, 46.0, c[5], 0.45, 0.3);
            }
        }
        // and the halves break apart: sparks spray out of the opening seam both ways
        if !self.split && t >= SPLIT {
            self.split = true;
            for _ in 0..self.split_n {
                let k = rg.range(0.0, 1.0);
                let x = a[0] + (b[0] - a[0]) * k;
                let y = a[1] + (b[1] - a[1]) * k;
                let s = rg.sign();
                let v = rg.range(80.0, 320.0);
                let an = js::atan2(s * ny, s * nx) + rg.range(-0.7, 0.7);
                let life = js::min(rg.range(0.15, 0.45), self.end - t);
                self.ps.spawn(P::SPARK, x, y, js::cos(an) * v, js::sin(an) * v, life, WHITE, 1.0, 0.0, 0);
            }
            for i in 0..6 {
                let fi = i as f64;
                self.lights.add(a[0] + (b[0] - a[0]) * (fi + 0.5) / 6.0, a[1] + (b[1] - a[1]) * (fi + 0.5) / 6.0, 56.0, c[5], 0.5, 0.35);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn draw(&mut self, p0: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let (c, ink, t, n) = (&self.c, self.ink, self.t, self.n);
        let (halo, gl) = (self.halo, self.gl);
        let (ux, uy, nx, ny, a_, b_, lc) = (self.ux, self.uy, self.nx, self.ny, self.a, self.b, self.lc);
        let clip = Clip::to(p0);
        let cs = cs();
        if t < CUT + CSW + CHOLD + 0.02 || t < SLIP {
            // the cover behind the blade, row by row: ink, then the smear cooling from the white-hot edge, light ahead
            let e = edge_at(t);
            let sp = speed_at(t);
            let ls = clamp(sp * 0.0065, 1.5, 8.0);
            let echo = clamp01(sp / 900.0) * 0.6;
            let mut y = 0.0;
            while y < H {
                let xe = x_at(e, y + 0.5);
                let ia = clamp((xe - (ls + 10.0) / cs).floor(), 0.0, W);
                let ib = clamp((xe + halo / cs).ceil(), 0.0, W);
                if ia > 0.0 {
                    rect(p0, 0.0, y, ia, 1.0, ink);
                }
                let mut x = ia;
                while x < ib {
                    let d = (xe - (x + 0.5)) * cs;
                    if d < 0.0 {
                        let u = 1.0 + d / halo;
                        p0.light(x, y, c[5], 0.32 * gl * u * u);
                        if d > -4.0 {
                            p0.light(x, y, WHITE, 0.3 * gl * js::pow(1.0 + d / 4.0, 2.0));
                        }
                        x += 1.0;
                        continue;
                    }
                    if d < 1.0 {
                        p0.px(x, y, WHITE);
                    } else if d < 2.0 {
                        p0.px(x, y, c[6]);
                    } else {
                        let q = (d - 2.0) / ls;
                        p0.px(x, y, if q < 0.3 { c[5] } else if q < 0.55 { c[4] } else if q < 0.8 { c[3] } else if q < 1.0 { c[2] } else { ink });
                        // a dotted trace a beat behind the edge, while it's moving fast
                        if echo > 0.0 && (d - ls - 7.0).abs() < 0.5 && (x + y) % 3.0 == 0.0 {
                            p0.dot(x, y, c[4], echo);
                        }
                    }
                    if d < ls + 2.0 {
                        p0.light(x, y, c[5], 0.3 * gl * (1.0 - d / (ls + 2.0)));
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
        }
        if t >= SLIP {
            // the two halves: dark, their cut edges white-hot and cooling to ice; light pours out of the seam
            let heat = 1.0 - clamp01((t - CUT - 0.05) / 0.5);
            for hf in &self.halves {
                let pl = self.place_of(hf);
                let pts: Vec<[f64; 2]> = hf.pts.iter().map(|&q| moved(hf, &pl, q)).collect();
                let a = moved(hf, &pl, a_);
                let b = moved(hf, &pl, b_);
                // the cut face of this half: white-hot at the edge, cooling and narrowing to an ice rim
                let co = js::cos(pl.rot);
                let sn = js::sin(pl.rot);
                let mx = hf.s * (nx * co - ny * sn);
                let my = hf.s * (nx * sn + ny * co);
                let rim = [
                    if heat > 0.55 {
                        WHITE
                    } else if heat > 0.25 {
                        c[6]
                    } else {
                        c[5]
                    },
                    if heat > 0.4 { c[6] } else { c[4] },
                    if heat > 0.3 { c[5] } else { c[3] },
                    if heat > 0.3 { c[4] } else { ink },
                ];
                let deep = clamp(1.0 + pl.sep * 0.5, 1.0, 4.0); // the cut face shows more as the halves part
                fill_convex(
                    p0,
                    &pts,
                    |p, x, y| {
                        let d = (x - a[0]) * mx + (y - a[1]) * my;
                        if d < deep {
                            if d < 2.0 {
                                p.light(x, y, c[5], 0.4 * gl * heat * (1.0 - d / 2.0));
                            }
                            return rim[js::max(0.0, d.floor()) as usize];
                        }
                        ink
                    },
                    1.0,
                );
                if heat > 0.0 {
                    clip.run(p0, |p| {
                        for i in 0..8 {
                            let k = (i as f64 + 0.5) / 8.0;
                            p.glow(a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, 12.0 + pl.sep * 0.15, c[5], 0.3 * gl * heat);
                        }
                    });
                }
            }
        }
        // the second cut: a smear that rips along the line, thickest just behind its head, white at its core,
        // cooling down the ramp, its tail dissolving; a dotted trace where it's gone; light riding its head
        let u = t - CUT;
        if (0.0..CSW + CHOLD + CTRAIL + 0.25).contains(&u) {
            let (a, b) = (a_, b_);
            let head = lc * ease::out_expo(clamp01(u / CSW));
            let tail = lc * smooth(CSW + CHOLD, CSW + CHOLD + CTRAIL, u);
            let age = clamp01(u / (CSW + CHOLD + CTRAIL));
            let wc = 3.6 * (1.0 - (tail / lc) * 0.55);
            let span = head - tail;
            let sn = nx.abs();
            if span > 1.0 && tail < lc - 1.0 && t < SPLIT {
                let mut y = 0.0;
                while y < H {
                    // the cut crosses row y at x0; the smear spans Wc either side of it, measured square to the cut
                    let x0 = a[0] + ((y + 0.5 - a[1]) * ux) / uy;
                    let hw = (wc + 1.0) / sn;
                    let mut x = js::max(0.0, (x0 - hw).floor());
                    while x < js::min(W, (x0 + hw).ceil()) {
                        let px = x + 0.5 - a[0];
                        let py = y + 0.5 - a[1];
                        let s = px * ux + py * uy;
                        let v = (s - tail) / span;
                        x += 1.0;
                        if !(0.0..=1.0).contains(&v) {
                            continue;
                        }
                        let w = wc * js::pow(js::sin(PI * js::pow(v, 2.2)), 0.6);
                        if w < 0.35 {
                            continue;
                        }
                        let q = (px * nx + py * ny).abs() / w;
                        if q > 1.0 {
                            continue;
                        }
                        let ci = if q < 0.34 && age < 0.5 { 0.0 } else { js::round(q * (n as f64 - 1.0) * 0.75 + age * 2.4 - v * 0.8 + 0.4) };
                        let xx = x - 1.0;
                        p0.dot(xx, y, c[n - 1 - clamp(ci, 0.0, n as f64 - 1.0) as usize], js::min(1.0, v / 0.4));
                        if q < 0.5 {
                            p0.light(xx, y, c[5], 0.4 * gl * (1.0 - age));
                        }
                    }
                    y += 1.0;
                }
            }
            clip.run(p0, |p| {
                // the trace it leaves behind, until the cover parts
                if tail > 2.0 && t < SPLIT {
                    let mut s = 0.0;
                    while s < tail {
                        p.dot(a[0] + ux * s, a[1] + uy * s, c[5], 0.7 * (0.4 + (0.6 * s) / lc));
                        s += 1.6;
                    }
                }
                if u < 0.3 {
                    let hx = a[0] + ux * head;
                    let hy = a[1] + uy * head;
                    p.glow(hx, hy, 46.0, c[4], 0.55 * (1.0 - u / 0.3));
                }
                let g = u - CSW * 0.6;
                if g > 0.0 && g < 0.24 {
                    sparkle(p, b[0] - ux * 3.0, b[1] - uy * 3.0, 11.0 * ease::out_back(js::min(1.0, g / 0.05)) * (1.0 - g / 0.24), c[6], c[4], 0.7);
                }
            });
        }
        let (ps, lights) = (&self.ps, &self.lights);
        clip.run(p0, |p| {
            ps.draw(p, None);
            lights.draw(p);
        });
    }
}
