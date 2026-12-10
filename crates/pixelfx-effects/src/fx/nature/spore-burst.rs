// The lumpy cloud (puffs that drift off their push, rise, swell from small to large and thin out, lit caps,
// motes with light) is adapted from Sprite Fusion's open-source poison cloud (https://www.spritefusion.com/pixel-art-vfx/poison),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::Gas;
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spore burst",
        desc: "A toadstool pushes up, swells and trembles as its gills glow, then squashes and puffs a lumpy cloud of glowing spores that billows up and drifts down twinkling.",
        tags: &["nature", "mushroom", "spores", "poison", "cloud", "ground", "one-shot"],
        size: [212.0, 132.0],
        origin: [106.0, 118.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#06141c", "#0c2a34", "#11484e", "#17706a", "#22a08a", "#4cd0a8", "#a8f4d0", "#f0fff6"],
            "cap": ["#1a0c1e", "#3a1438", "#62204e", "#8e3462", "#bc5276", "#e88a96"],
            "stem": ["#2a2230", "#5a4e5e", "#9a8e98", "#d8ccd0", "#f6eeee"],
            "lumps": 30,
            "lump_size": 1,
            "force": 1,
            "density": 0.62,
            "side_puffs": 6,
            "spores": 40,
            "falling": 0.12,
            "twinkles": 6,
            "seed": 9
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("lump_size", Step::Num(0.05)), ("force", Step::Num(0.05)), ("density", Step::Num(0.02)), ("falling", Step::Num(0.01))],
        controls: &[
            Control { key: "lumps", label: "Cloud lumps", group: "Cloud", help: "Lumps of gas shoved up from under the cap.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "lump_size", label: "Lump size", group: "Cloud", help: "How big the lumps swell.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control { key: "force", label: "Puff force", group: "Cloud", help: "How hard the cloud is thrown out.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "density", label: "Cloud opacity", group: "Cloud", help: "How solid the cloud looks.", kind: ControlKind::Num { min: 0.2, max: 1.0, step: 0.02 } },
            Control { key: "side_puffs", label: "Side puffs", group: "Cloud", help: "Small puffs shot out sideways from under the cap.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "spores", label: "Spores", group: "Spores", help: "Glowing spores flung out with the cloud.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "falling", label: "Falling spores", group: "Spores", help: "How often spores drift down afterwards.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.01 } },
            Control { key: "twinkles", label: "Twinkles", group: "Spores", help: "Stars that glint in the cloud.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Spore colours", group: "Colour", help: "Ramp of the cloud and spores, dark to bright.", kind: ControlKind::Palette },
            Control { key: "cap", label: "Cap colours", group: "Colour", help: "Ramp of the toadstool cap.", kind: ControlKind::Palette },
            Control { key: "stem", label: "Stem colours", group: "Colour", help: "Ramp of the stem and gills.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const GROW: f64 = 0.32;
const PUFF: f64 = 0.8;
const SINK: f64 = 2.15;
const SPOTS: [[f64; 3]; 6] = [[-0.45, 0.45, 1.4], [0.1, 0.72, 1.8], [0.55, 0.38, 1.2], [-0.12, 0.25, 1.0], [0.3, 0.12, 0.9], [-0.7, 0.16, 0.8]];

// the toadstool at its current squash
#[allow(clippy::too_many_arguments)]
fn toadstool(p: &mut Painter, k: &[u32], sm: &[u32], cs: &[u32], g: f64, sx: f64, sy: f64, glow: f64, sink: f64) {
    let h = 17.0 * g;
    let cw = 17.0 * sx * g;
    let ch = 13.0 * sy * g;
    let base = sink;
    let top = base - h;
    if g < 0.05 {
        return;
    }
    // stem
    let mut y = top.floor();
    while y <= js::min(0.0, base) {
        for xi in -4..=4 {
            let x = xi as f64;
            let w = 3.0 + ((y - top) / h) * 1.0;
            if (x + 0.5).abs() > w {
                continue;
            }
            let q = (x + 0.5 + w) / (2.0 * w);
            p.px(x, y, if (x + 0.5).abs() > w - 0.8 { sm[1] } else if q < 0.4 { sm[4] } else if q < 0.7 { sm[3] } else { sm[2] });
        }
        y += 1.0;
    }
    let ring = top + h * 0.3;
    if ring <= 0.0 {
        for xi in -5..=5 {
            let x = xi as f64;
            p.px(x, ring + if x.abs() > 3.0 { 1.0 } else { 0.0 }, if x.abs() > 4.0 { sm[1] } else { sm[3] });
        }
    }
    // gills: a glowing underside
    let gy = top + 1.0;
    if gy <= 0.0 {
        let mut x = (-cw).floor();
        while x <= cw.ceil() {
            let d = (x + 0.5).abs() / cw;
            if d <= 0.95 {
                let odd = js::i32(x) & 1 != 0;
                p.px(x, gy, if d < 0.3 { cs[0] } else if odd { sm[2] } else { sm[3] });
                if glow > 0.05 {
                    p.px(x, gy, if glow > 0.6 && odd { k[7] } else { k[5] });
                }
            }
            x += 1.0;
        }
    }
    if glow > 0.05 {
        p.glow(0.0, gy + 2.0, cw * 1.5 + 6.0, k[5], 0.5 * glow);
    }
    // the cap: a dome with a curled lip
    p.shade(-cw - 1.0, top - ch - 1.0, cw + 1.0, top + 1.0, |x, y, _| {
        let dx = x / cw;
        let dy = (top - y) / ch;
        let d = dx * dx + dy * dy;
        if dy < -0.12 || d > 1.12 || y > 0.0 {
            return 0;
        }
        if d > 1.0 {
            return cs[0];
        }
        let mut i = if dx < -0.35 && dy > 0.45 {
            5
        } else if dx < 0.05 && dy > 0.3 {
            4
        } else if dy < 0.18 || dx > 0.55 {
            2
        } else {
            3
        };
        for [sx0, sy0, r] in SPOTS {
            let ex = (dx - sx0) * cw;
            let ey = (dy - sy0) * ch;
            if ex * ex + ey * ey * 1.6 < r * r * g * g {
                i = if ex < 0.0 && ey > 0.0 { 9 } else { 8 };
            }
        }
        if i == 9 {
            sm[4]
        } else if i == 8 {
            sm[3]
        } else {
            cs[i]
        }
    });
    p.px(-cw * 0.45, top - ch * 0.8, cs[5]);
}

struct SporeBurst {
    k: Vec<u32>,
    cs: Vec<u32>,
    sm: Vec<u32>,
    r: Rng,
    ps: Particles,
    gas: Gas,
    lights: Lights,
    t: f64,
    puffed: bool,
    grown: bool,
    lumps: usize,
    lump_size: f64,
    force: f64,
    density: f64,
    side_puffs: usize,
    spores: usize,
    falling: f64,
    twinkles: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let k = fit(&o.ramp("palette"), 8);
    let cs = fit(&o.ramp("cap"), 6);
    let sm = fit(&o.ramp("stem"), 5);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![k[7], k[6], k[5], k[4]]), haze: Some(k[5]), ..Default::default() });
    Box::new(SporeBurst {
        k,
        cs,
        sm,
        r,
        ps,
        gas: Gas::new(),
        lights: Lights::new(),
        t: 0.0,
        puffed: false,
        grown: false,
        lumps: o.num("lumps") as usize,
        lump_size: o.num("lump_size"),
        force: o.num("force"),
        density: o.num("density"),
        side_puffs: o.num("side_puffs") as usize,
        spores: o.num("spores") as usize,
        falling: o.num("falling"),
        twinkles: o.num("twinkles") as usize,
    })
}

impl SporeBurst {
    fn g(&self) -> f64 {
        let t = self.t;
        ease::out_back_s(clamp01(t / GROW), 1.6) * (1.0 - ease::in_cubic(clamp01((t - SINK) / 0.45)))
    }
    fn charge(&self) -> f64 {
        smooth(GROW, PUFF, self.t)
    }
    // squash and stretch: it swells as it charges, squashes flat as it puffs, springs back
    fn shape(&self) -> [f64; 2] {
        let t = self.t;
        if t < PUFF {
            let k = self.charge();
            let j = js::sin(t * 70.0) * 0.04 * k;
            return [1.0 + 0.28 * k + j, 1.0 + 0.22 * k - j];
        }
        let e = t - PUFF;
        let sp = js::exp(-e * 7.0) * js::cos(e * 26.0);
        [1.0 + 0.25 * sp, 1.0 - 0.35 * sp]
    }
}

impl Sim for SporeBurst {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (k, sm, r) = (self.k.clone(), self.sm.clone(), self.r.clone());
        let f = js::min(1.0, dt * 120.0);
        if !self.grown {
            self.grown = true;
            for _ in 0..10 {
                let x = r.range(-4.0, 4.0);
                let vx = r.range(-50.0, 50.0);
                let vy = -r.range(40.0, 120.0);
                let life = r.range(0.5, 0.8);
                let col = r.pick(&[sm[1], sm[2]]);
                self.ps.spawn(P::GRIT, x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
            }
            for _ in 0..4 {
                let x = r.range(-4.0, 4.0);
                let vx = r.sign() * r.range(10.0, 40.0);
                let vy = -r.range(4.0, 12.0);
                let life = r.range(0.4, 0.7);
                let size = r.range(2.0, 3.0);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, sm[1], size, 0.0, 0);
            }
        }
        // charging: spores gather toward the gills
        if t > GROW && t < PUFF - 0.05 && r.chance(0.25 * f) {
            let a = r.range(PI * 1.05, PI * 1.95);
            let d = r.range(20.0, 38.0);
            let x = js::cos(a) * d;
            let y = -18.0 + js::sin(a) * d * 0.7;
            let life = r.range(0.2, 0.3);
            self.ps.spawn(P::STREAK, x, y, -x * 3.0, (-18.0 - y) * 3.0, life, k[6], 1.0, 0.0, 0);
        }
        if !self.puffed && t >= PUFF {
            self.puffed = true;
            self.lights.add(0.0, -22.0, 30.0, WHITE, 0.6, 0.1);
            self.lights.add(0.0, -28.0, 70.0, k[5], 0.55, 0.9);
            // the cloud: lumps shoved up and out from under the cap, swelling as they go
            for _ in 0..self.lumps {
                let a = -PI / 2.0 + r.range(-1.1, 1.1);
                let sp = r.range(15.0, 95.0) * self.force;
                let x = r.range(-8.0, 8.0);
                let y = -20.0 + r.range(-3.0, 3.0);
                let r0 = r.range(3.0, 5.0) * self.lump_size;
                let r1 = r.range(8.0, 14.0) * self.lump_size;
                let end = t + r.range(1.6, 2.2);
                let rise = r.range(5.0, 10.0);
                self.gas.add(t, x, y, js::cos(a) * sp * 1.3, js::sin(a) * sp - 10.0, r0, r1, end, rise);
            }
            for _ in 0..self.side_puffs {
                let sd = r.sign();
                let x = sd * r.range(6.0, 12.0);
                let vx = sd * r.range(30.0, 70.0);
                let vy = -r.range(2.0, 14.0);
                let r0 = r.range(2.0, 3.0);
                let r1 = r.range(4.0, 6.0);
                let end = t + r.range(0.8, 1.1);
                let rise = r.range(4.0, 8.0);
                self.gas.add(t, x, -5.0, vx, vy, r0, r1, end, rise);
            }
            for _ in 0..self.spores {
                let a = -PI / 2.0 + r.range(-1.4, 1.4);
                let sp = r.range(40.0, 160.0);
                let mote = r.chance(0.5);
                let kk = if mote { 0.35 } else { 0.7 };
                let x = r.range(-5.0, 5.0);
                let life = r.range(1.0, 2.0);
                let col = r.pick(&[k[7], k[6], k[6], k[5]]);
                let size = r.range(0.6, 1.6);
                self.ps.spawn(if mote { P::MOTE } else { P::FLAKE }, x, -20.0, js::cos(a) * sp * kk, js::sin(a) * sp * kk, life, col, size, 0.0, 0);
            }
            for _ in 0..self.twinkles {
                let x = r.range(-20.0, 20.0);
                let y = -r.range(12.0, 40.0);
                let life = r.range(0.3, 0.6);
                let size = r.range(1.0, 2.4);
                let delay = r.range(0.05, 0.4);
                self.ps.spawn(P::STAR, x, y, 0.0, -6.0, life, k[7], size, delay, 0);
            }
            for _ in 0..8 {
                let x = r.sign() * r.range(4.0, 10.0);
                let vx = r.sign() * r.range(30.0, 90.0);
                let vy = -r.range(2.0, 10.0);
                let life = r.range(0.5, 0.9);
                let size = r.range(2.0, 3.5);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, k[3], size, 0.0, 0);
            }
        }
        // after it: spores keep drifting down out of the cloud, twinkling
        if self.puffed && t < 2.6 && r.chance(self.falling * f) {
            let x = r.range(-40.0, 40.0);
            let y = -r.range(30.0, 70.0);
            let vx = r.range(-8.0, 8.0);
            let vy = r.range(4.0, 14.0);
            let life = js::min(r.range(0.9, 1.5), DUR - 0.05 - t);
            let col = if r.chance(0.5) { k[7] } else { k[6] };
            let size = r.range(0.6, 1.5);
            self.ps.spawn(P::FLAKE, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        if t > SINK && t < SINK + 0.4 && r.chance(0.15 * f) {
            let x = r.range(-5.0, 5.0);
            let vx = r.sign() * r.range(10.0, 30.0);
            let vy = -r.range(2.0, 8.0);
            let life = r.range(0.3, 0.5);
            let size = r.range(1.5, 2.5);
            self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, sm[1], size, 0.0, 0);
        }
        self.gas.prune(t);
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (k, t) = (&self.k, self.t);
        // a ring of glow on the floor round it while it charges and puffs
        let kk = self.charge() * (1.0 - smooth(PUFF + 0.2, PUFF + 1.2, t));
        if kk > 0.0 {
            for xi in -20..=20 {
                let x = xi as f64;
                p.dot(x, 0.0, if x.abs() < 10.0 { k[5] } else { k[4] }, kk * (1.0 - x.abs() / 21.0));
            }
        }
        p.glow(0.0, -2.0, 30.0, k[4], 0.25 * kk);
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (k, t) = (&self.k, self.t);
        let [sx, sy] = self.shape();
        let gl = if t < PUFF { self.charge() * (0.75 + 0.25 * js::sin(t * (20.0 + 30.0 * self.charge()))) } else { js::max(0.0, 1.0 - (t - PUFF) * 1.5) };
        toadstool(p, k, &self.sm, &self.cs, self.g(), sx, sy, gl, ease::in_cubic(clamp01((t - SINK) / 0.45)) * 20.0);
        // the cloud: teal lumps lit along their tops, a cool light through them
        p.on(Layer::Front);
        self.gas.draw(p, t, k[2], k[4], k[6], k[7], self.density, k[6]);
        // the cloud glows from within: a soft light riding its middle
        if !self.gas.list.is_empty() {
            let (mut cx, mut cy, mut n) = (0.0, 0.0, 0.0);
            for q in &self.gas.list {
                let g2 = self.gas.at(q, t);
                cx += g2.x * g2.a;
                cy += g2.y * g2.a;
                n += g2.a;
            }
            if n > 0.2 {
                p.glow(cx / n, cy / n, 46.0, k[5], js::min(0.32, 0.03 * n));
            }
        }
        p.on(Layer::Base);
        let e = t - PUFF;
        if e > 0.0 && e < 0.1 {
            sparkle(p, 0.0, -20.0, 10.0 * (1.0 - e / 0.1), k[7], k[6], 0.6);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
