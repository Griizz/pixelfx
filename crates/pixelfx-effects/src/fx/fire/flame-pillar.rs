// The flame-puff, smoke, spark, debris and floor-ring recipe is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), and the column's levels, pulses and strands from its
// holy light (https://www.spritefusion.com/pixel-art-vfx/holy-light), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{flame_tongue, floor_light, hot_first, sim_draw, LAYERS};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 5.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Flame pillar",
        desc: "The floor cracks and glows, a column of fire erupts white-hot and roars, spewing embers and shedding flame, then collapses into rolling smoke.",
        tags: &["fire", "pillar", "eruption", "spell", "ground", "one-shot"],
        size: [184.0, 256.0],
        origin: [92.0, 232.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "stone": "#4a3f69",
            "height": 140,
            "width": 1,
            "cracks": 9,
            "flames": 1,
            "embers": 1,
            "sparks": 70,
            "chunks": 18,
            "grit": 60,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "height", label: "Pillar height", group: "Pillar", help: "How high the column of fire climbs.", kind: ControlKind::Num { min: 60.0, max: 200.0, step: 5.0 } },
            Control { key: "width", label: "Pillar width", group: "Pillar", help: "How thick the column is.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "flames", label: "Flame density", group: "Pillar", help: "Flame shed off the sides and top.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "cracks", label: "Floor cracks", group: "Floor", help: "Cracks racing out across the floor.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control { key: "embers", label: "Ember density", group: "Sparks", help: "Embers spewed high.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "sparks", label: "Spark count", group: "Sparks", help: "Sparks thrown up at the eruption.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "chunks", label: "Rock chunks", group: "Debris", help: "Chunks of floor thrown out.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown up.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Rock colour", group: "Colour", help: "Colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const ERUPT: f64 = 0.55;
const RISE: f64 = 0.12;
const FALL: f64 = 1.95;
const GONE: f64 = 2.45;

struct Stone {
    light: u32,
    body: u32,
    shade: u32,
    dust: u32,
}
fn stone(c: u32) -> Stone {
    Stone { light: mix(scale(c, 1.35), WHITE, 0.08), body: c, shade: scale(c, 0.64), dust: mix(scale(c, 1.2), rgb(150.0, 140.0, 150.0), 0.3) }
}
fn rock(p: &mut Painter, b: &Bit, st: &Stone, outline: u32) {
    let r = 0.6 + b.s * 0.75;
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    p.shade(b.x - r - 1.0, b.y - r - 1.0, b.x + r + 1.0, b.y + r + 1.0, |x, y, out| {
        let dx = x - b.x;
        let dy = y - b.y;
        let d = js::hypot(dx * 1.15, dy);
        if d > r + 0.9 {
            return 0;
        }
        let lit = dx * lx + dy * ly;
        out.c = if d > r {
            outline
        } else if lit < -0.4 {
            st.light
        } else if lit > 0.6 {
            st.shade
        } else {
            st.body
        };
        out.a = fade;
        0
    });
}

struct Crack {
    pts: Vec<[f64; 2]>,
    t0: f64,
    grow: f64,
    w: f64,
}
struct Strand {
    o: f64,
    w: f64,
    f: f64,
}

struct FlamePillar {
    h: Vec<u32>,
    hmax: f64,
    wk: f64,
    st: Stone,
    r: Rng,
    ps: Particles,
    bits: Bits,
    dusted: Vec<bool>,
    lights: Lights,
    glow: u32,
    s: f64,
    soot: u32,
    outline: u32,
    warm: u32,
    cracks: Vec<Crack>,
    strands: Vec<Strand>,
    t: f64,
    erupted: bool,
    fell: bool,
}

#[allow(clippy::too_many_arguments)]
fn crack(r: &Rng, cracks: &mut Vec<Crack>, mut x: f64, mut y: f64, mut a: f64, len: f64, t0: f64, w: f64) -> Vec<[f64; 2]> {
    let mut pts = vec![[x, y]];
    let mut d = 0.0;
    while d < len {
        a += r.range(-0.55, 0.55);
        x += js::cos(a) * 2.0;
        y += js::sin(a) * 0.76;
        pts.push([x, y]);
        d += 2.0;
    }
    let grow = r.range(0.22, 0.36);
    cracks.push(Crack { pts: pts.clone(), t0, grow, w });
    pts
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let hmax = o.num("height");
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![h[1], h[2], h[4], h[5]]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let s = o.num("seed") * 13.0;
    // the cracks: jagged lines racing out from the middle across the floor (squashed for perspective), with branches
    let mut cracks = Vec::new();
    let n_cracks = o.num("cracks") as i64;
    for i in 0..n_cracks {
        let a = (i as f64 / n_cracks as f64) * TAU + r.range(-0.25, 0.25);
        let x = r.range(-1.0, 1.0);
        let y = r.range(-0.3, 0.3);
        let len = r.range(20.0, 40.0);
        let t0 = r.range(0.0, 0.16);
        let pts = crack(&r, &mut cracks, x, y, a, len, t0, 1.0);
        let j = (3.0 + r.int(0.0, pts.len() as f64 - 6.0)) as usize;
        if pts.len() > 8 {
            let a2 = a + r.sign() * r.range(0.5, 1.0);
            let len2 = r.range(6.0, 14.0);
            let t02 = 0.18 + r.range(0.0, 0.15);
            crack(&r, &mut cracks, pts[j][0], pts[j][1], a2, len2, t02, 0.0);
        }
    }
    // strands of hotter flame running up the column
    let strands = (0..7)
        .map(|i| {
            let i = i as f64;
            Strand { o: (rand!(i, s, 1) - 0.5) * 1.4, w: 0.05 + rand!(i, s, 2) * 0.06, f: 1.0 + rand!(i, s, 3) * 2.0 }
        })
        .collect();
    Box::new(FlamePillar {
        h,
        hmax,
        wk: o.num("width"),
        st,
        r,
        ps,
        bits,
        dusted: Vec::new(),
        lights: Lights::new(),
        glow,
        s,
        soot: hex("#0d0a12"),
        outline: hex("#1a1422"),
        warm: rgb(255.0, 176.0, 96.0),
        cracks,
        strands,
        t: 0.0,
        erupted: false,
        fell: false,
    })
}

impl FlamePillar {
    fn height(&self, tt: f64) -> f64 {
        if tt < ERUPT {
            0.0
        } else if tt < ERUPT + RISE {
            self.hmax * ease::out_cubic((tt - ERUPT) / RISE)
        } else if tt < FALL {
            self.hmax * (1.0 + 0.05 * noise(tt * 3.0, self.s))
        } else {
            self.hmax * (1.0 - ease::in_quad(clamp01((tt - FALL) / (GONE - FALL))))
        }
    }
    fn width(&self, tt: f64) -> f64 {
        if tt < ERUPT {
            0.0
        } else if tt < FALL {
            12.0 * self.wk * (1.0 + 0.45 * js::exp(-(tt - ERUPT) * 7.0)) * (0.94 + 0.06 * noise(tt * 9.0, self.s + 1.0))
        } else {
            12.0 * self.wk * (1.0 - smooth(FALL, GONE, tt)) + 1.5 * (1.0 - smooth(GONE - 0.1, GONE, tt))
        }
    }
    fn heat(&self, tt: f64) -> f64 {
        smooth(0.0, ERUPT, tt) * 0.75 + 0.25 * smooth(ERUPT - 0.05, ERUPT + 0.1, tt) - smooth(GONE - 0.3, D - 0.6, tt) * 1.05
    }

    fn column(&self, p: &mut Painter) {
        let (t, hh, s, glow) = (self.t, &self.h, self.s, self.glow);
        let h = self.height(t);
        let w0 = self.width(t);
        if h < 1.0 || w0 < 0.3 {
            return;
        }
        // a crown of tongues where the column breaks into the air, drawn first so the column flows up into them
        if t < FALL + 0.25 {
            let k = clamp01(w0 / 12.0);
            let nz = |rate: f64, seed: f64, off: f64| noise(t * rate + off, seed);
            for i in 0..5 {
                let fi = i as f64;
                let n = (s + fi) * 17.0;
                let dx = (fi - 2.0) * w0 * 0.4;
                let th = (12.0 + 12.0 * (0.5 + 0.5 * noise(t * 3.3 + fi, n)))
                    * k
                    * (if i == 2 {
                        1.2
                    } else if i % 4 == 0 {
                        0.6
                    } else {
                        0.9
                    });
                flame_tongue(
                    p,
                    dx + noise(t * 2.0, n + 2.0) * 1.5,
                    -h + 12.0,
                    th,
                    3.4 * k * (if i % 4 == 0 { 0.7 } else { 1.0 }),
                    -dx * 0.3 + noise(t * 2.2, n + 1.0) * 3.0,
                    &nz,
                    n,
                    hh,
                    LAYERS,
                    0.5,
                    1.1,
                );
            }
        }
        let lvl_c = [hh[0], hh[1], hh[2], hh[3], hh[4], hh[5], hh[6], hh[7]];
        let mut y = 0.0;
        while y >= -h {
            let v = -y / h;
            let cx = noise(-y * 0.04 + t * 1.6, s + 2.0) * 1.6 * v;
            // licks bulge out of the sides and run up them; a wider splash at the foot; the top thins into tongues
            let foot = 1.0 + 0.7 * js::pow(js::max(0.0, 1.0 - -y / 12.0), 2.0);
            let top = 1.0 - smooth(0.82, 1.0, v) * 0.7;
            let wl = w0 * foot * top * (1.0 + 0.65 * js::pow(js::max(0.0, noise(y * 0.2 + t * 8.0, s + 3.0)), 1.5));
            let wr = w0 * foot * top * (1.0 + 0.65 * js::pow(js::max(0.0, noise(y * 0.2 + t * 8.0, s + 4.0)), 1.5));
            let pulse = if (-y * 0.032 + t * 3.6) % 1.0 < 0.09 { 1.0 } else { 0.0 };
            let mut x = (cx - wl * 1.15).floor();
            while x <= (cx + wr * 1.15).ceil() {
                let dx = x + 0.5 - cx;
                let q = dx.abs() / (if dx < 0.0 { wl } else { wr });
                if q <= 1.15 {
                    let mut lvl: f64 = if q < 0.12 {
                        0.0
                    } else if q < 0.26 {
                        1.0
                    } else if q < 0.42 {
                        2.0
                    } else if q < 0.56 {
                        3.0
                    } else if q < 0.7 {
                        4.0
                    } else if q < 0.84 {
                        5.0
                    } else if q < 0.96 {
                        6.0
                    } else {
                        7.0
                    };
                    for sd in &self.strands {
                        if (dx / w0 - sd.o - 0.06 * js::sin(t * sd.f * 3.0 + sd.o * 9.0)).abs() < sd.w {
                            lvl = js::max(0.0, lvl - 1.0);
                        }
                    }
                    lvl = js::max(0.0, lvl - pulse);
                    if !(lvl == 7.0 && rand!(x, y, (t * 20.0).floor()) < 0.5) {
                        p.px(x, y, lvl_c[lvl as usize]);
                    }
                }
                x += 1.0;
            }
            if y % 12.0 == 0.0 {
                p.glow(cx, y, w0 * 2.4 + 8.0, glow, 0.28 * clamp01(w0 / 12.0));
            }
            y -= 1.0;
        }
        p.glow(0.0, -h * 0.45, 92.0, glow, 0.3 * clamp01(w0 / 12.0));
    }

    fn cracks_draw(&self, p: &mut Painter) {
        let (t, h, glow, soot) = (self.t, &self.h, self.glow, self.soot);
        let k = self.heat(t);
        if k <= -0.05 {
            return;
        }
        for c in &self.cracks {
            let len = c.pts.len();
            let n = (len as f64 * clamp01((t - c.t0) / c.grow)).floor() as usize;
            for i in 1..n {
                let u = i as f64 / len as f64;
                let hot = k * (1.0 - 0.45 * u);
                let [x0, y0] = c.pts[i - 1];
                let [x1, y1] = c.pts[i];
                if hot < 0.0 {
                    // cooled: soot that fades away
                    let a = 1.0 + hot * 3.0;
                    if a > 0.0 {
                        p.line(x0, y0, x1, y1, soot, a);
                    }
                    continue;
                }
                let col = if hot > 0.85 {
                    h[1]
                } else if hot > 0.65 {
                    h[2]
                } else if hot > 0.45 {
                    h[4]
                } else if hot > 0.25 {
                    h[5]
                } else if hot > 0.1 {
                    h[6]
                } else {
                    h[7]
                };
                // the crack: a hot seam with a darker glowing lip, wider near the middle
                if c.w != 0.0 && (i as f64) < len as f64 * 0.5 && hot > 0.2 {
                    p.line(x0, y0 + 1.0, x1, y1 + 1.0, if hot > 0.6 { h[5] } else { h[6] }, 1.0);
                    p.line(x0, y0 - 1.0, x1, y1 - 1.0, h[7], 1.0);
                }
                p.line(x0, y0, x1, y1, col, 1.0);
                if i % 2 == 0 {
                    p.glow(x1, y1, 5.0 + 7.0 * hot, glow, 0.3 * hot);
                }
            }
        }
        // the floor glows from beneath while it's hot
        if k > 0.0 {
            floor_light(p, 0.0, 0.5, 44.0, 8.0, glow, 0.35 * k);
        }
    }
}

impl Sim for FlamePillar {
    fn update(&mut self, dt: f64, o: &Opts) {
        let (k_flames, k_embers) = (o.num("flames"), o.num("embers"));
        self.t += dt;
        let t = self.t;
        let hgt = self.height(t);
        let w = self.width(t);
        let (r, h, st) = (&self.r, &self.h, &self.st);
        // the charge: the crust in the middle glows, little flames lick out of it, heat leaks up the cracks
        if t < ERUPT && r.chance(0.6 * dt * 60.0 * smooth(0.15, ERUPT, t)) {
            let x = r.range(-5.0, 5.0);
            let vx = r.range(-6.0, 6.0);
            let vy = -r.range(20.0, 45.0);
            let life = r.range(0.15, 0.3);
            let size = r.range(1.0, 2.2);
            self.ps.spawn(P::FIRE, x, -1.0, vx, vy, life, 0, size, 0.0, 0);
        }
        if t < ERUPT && r.chance(0.5 * dt * 60.0 * smooth(0.0, ERUPT, t)) {
            let c = &self.cracks[r.pick_index(self.cracks.len())];
            let i = r.int(0.0, (c.pts.len() as f64 * clamp01((t - c.t0) / c.grow)).floor() - 1.0);
            if i >= 0.0 {
                let [x, y] = c.pts[i as usize];
                if r.chance(0.5) {
                    let vx = r.range(-5.0, 5.0);
                    let vy = -r.range(15.0, 35.0);
                    let life = r.range(0.15, 0.3);
                    let size = r.range(0.8, 1.6);
                    self.ps.spawn(P::FIRE, x, y - 1.0, vx, vy, life, 0, size, 0.0, 0);
                } else {
                    let vx = r.range(-15.0, 15.0);
                    let vy = -r.range(30.0, 70.0);
                    let life = r.range(0.5, 1.0);
                    self.ps.spawn(P::EMBER, x, y - 1.0, vx, vy, life, h[3], 1.0, 0.0, 0);
                }
            }
        }
        if !self.erupted && t >= ERUPT {
            self.erupted = true;
            self.lights.add(0.0, -40.0, 90.0, self.warm, 0.7, 0.6);
            self.lights.add(0.0, -8.0, 44.0, WHITE, 0.7, 0.1);
            for _ in 0..o.num("sparks") as i64 {
                let a = -PI / 2.0 + r.range(-1.1, 1.1);
                let sp = r.range(100.0, 260.0);
                let x = r.range(-4.0, 4.0);
                let life = r.range(0.25, 0.7);
                self.ps.spawn(P::SPARK, x, -2.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..o.num("chunks") as i64 {
                let x = r.range(-6.0, 6.0);
                let vx = r.range(-110.0, 110.0);
                let vy = -r.range(150.0, 330.0);
                let life = r.range(1.6, 2.4);
                let a = r.range(0.0, TAU);
                let va = r.range(-16.0, 16.0);
                let sz = r.int(1.0, 3.0);
                self.bits.add(Bit { kind: B::CHUNK, x, y: -2.0, vx, vy, g: 1.0, drag: 0.4, bounce: 0.3, life, a, va, s: sz, ..Bit::default() });
                self.dusted.push(false);
            }
            for _ in 0..o.num("grit") as i64 {
                let a = -PI / 2.0 + r.range(-0.9, 0.9);
                let sp = r.range(80.0, 260.0);
                let x = r.range(-5.0, 5.0);
                let life = r.range(1.0, 1.8);
                let col = r.pick(&[st.light, st.body, st.body, st.shade]);
                let size = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..14 {
                let s = r.sign();
                let x = s * r.range(2.0, 10.0);
                let y = -r.range(1.0, 4.0);
                let vx = s * r.range(40.0, 110.0);
                let vy = -r.range(2.0, 10.0);
                let life = r.range(1.0, 1.8);
                let size = r.range(4.0, 7.0);
                let delay = r.range(0.0, 0.06);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
        }
        // the roar: flame shed off the sides, a billowing cap, embers spewed high
        if t > ERUPT && t < GONE && hgt > 4.0 {
            if r.chance(0.9 * k_flames * dt * 60.0) {
                let s = r.sign();
                let y = -r.range(4.0, hgt * 0.9);
                let x = s * w * r.range(0.7, 1.1);
                let vx = s * r.range(15.0, 40.0);
                let vy = -r.range(30.0, 70.0);
                let life = r.range(0.25, 0.5);
                let size = r.range(1.6, 3.2);
                let flag = if r.chance(0.35) { PF::SMOKES } else { 0 };
                self.ps.spawn(P::FIRE, x, y, vx, vy, life, 0, size, 0.0, flag);
            }
            if r.chance(0.7 * dt * 60.0) {
                let x = r.range(-w, w);
                let y = -hgt + r.range(0.0, 6.0);
                let vx = r.range(-20.0, 20.0);
                let vy = -r.range(30.0, 80.0);
                let life = r.range(0.35, 0.7);
                let size = r.range(3.0, 5.5);
                let flag = if r.chance(0.6) { PF::SMOKES | (if t < FALL - 0.3 { PF::BIG } else { 0 }) } else { 0 };
                self.ps.spawn(P::FIRE, x, y, vx, vy, life, 0, size, 0.0, flag);
            }
            if t < FALL && r.chance(0.5 * k_embers * dt * 60.0) {
                let x = r.range(-w, w) * 0.6;
                let vx = r.range(-60.0, 60.0);
                let vy = -r.range(50.0, 110.0);
                let life = r.range(0.7, 1.3);
                let size = if r.chance(0.2) { 2.0 } else { 1.0 };
                self.ps.spawn(P::EMBER, x, -hgt + 4.0, vx, vy, life, h[3], size, 0.0, 0);
            }
        }
        // the collapse: the falling top breaks into puffs that roll off as smoke
        if t >= FALL && !self.fell {
            self.fell = true;
        }
        if self.fell && t < GONE - 0.1 && r.chance(1.6 * dt * 60.0) {
            let x = r.range(-w - 2.0, w + 2.0);
            let y = -hgt - r.range(0.0, 8.0);
            let vx = r.range(-30.0, 30.0);
            let vy = -r.range(10.0, 50.0);
            let life = r.range(0.4, 0.75);
            let size = r.range(3.5, 6.5);
            self.ps.spawn(P::FIRE, x, y, vx, vy, life, 0, size, 0.0, PF::SMOKES);
        }
        // Bits has no room for the JS `dusted` mark: keep it alongside, dropping what update() removes
        let keep: Vec<bool> = self.bits.list.iter().map(|b| b.life - dt > 0.0).collect();
        let mut kk = keep.iter();
        self.dusted.retain(|_| *kk.next().unwrap());
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.dusted[i] {
                self.dusted[i] = true;
                for _ in 0..3 {
                    let x = b.x + r.range(-1.5, 1.5);
                    let vx = r.sign() * r.range(8.0, 35.0);
                    let vy = -r.range(2.0, 18.0);
                    let life = r.range(0.3, 0.6);
                    let size = r.range(1.3, 2.6);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, st.dust, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.cracks_draw(p);
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Back));
        let (t, h, st) = (self.t, &self.h, &self.st);
        let k = (t - ERUPT) / 0.45;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, 84.0 * ease::out_cubic(k), 0.18, js::max(1.0, 4.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, h[4], h[1]], |g| js::sin(g) < 0.0, false);
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.column(p);
        for b in &self.bits.list {
            rock(p, b, &self.st, self.outline);
        }
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Front));
        let (t, h, st) = (self.t, &self.h, &self.st);
        let k = (t - ERUPT) / 0.45;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, 84.0 * ease::out_cubic(k), 0.18, js::max(1.0, 4.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, h[4], h[1]], |g| js::sin(g) >= 0.0, k < 0.15);
        }
        // the eruption's white flash at the foot
        let f = (t - ERUPT) / 0.08;
        if f > 0.0 && f < 1.0 {
            p.ellipse(0.0, -2.0, 16.0 * (1.0 - f * 0.3), 6.0, h[2], 1.0);
            p.ellipse(0.0, -3.0, 11.0 * (1.0 - f * 0.3), 4.0, if f < 0.5 { WHITE } else { h[1] }, 1.0);
        }
        self.lights.draw(p);
    }
}
