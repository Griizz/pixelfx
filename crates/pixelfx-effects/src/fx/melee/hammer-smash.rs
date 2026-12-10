// The rocks, grit, rolling dust and floor ring are adapted from Sprite Fusion's open-source explosion, and the
// dome from his ice nova (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{along, cracks, on_swing, rock, smear, stone, Crack, Stone, Swing};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Hammer smash",
        desc: "A hammer drops in front in a wedge of motion: a white slam with rays, a dome of force, a dent with cracks, rocks thrown up that bounce and settle, and dust.",
        tags: &["melee", "smash", "hammer", "heavy", "ground", "shockwave", "debris", "combat", "directional", "one-shot"],
        size: [208.0, 112.0],
        origin: [80.0, 92.0],
        duration: 2.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#141834", "#242c5c", "#38479a", "#5a72d0", "#8fa8f0", "#c4d4ff", "#eef3ff", "#ffffff"],
            "stone": "#4a3f69",
            "width": 13,
            "ring": 50,
            "dome": 30,
            "cracks": 5,
            "rocks": 15,
            "chips": 11,
            "grit": 40,
            "sparks": 24,
            "dust": 20,
            "puffs": 7,
            "seed": 9
        }"##,
        controls: &[
            Control { key: "width", label: "Hammer width", group: "Hammer", help: "How broad the hammer head's smear is, in pixels.", kind: ControlKind::Num { min: 8.0, max: 18.0, step: 0.5 } },
            Control { key: "ring", label: "Floor ring reach", group: "Shockwave", help: "How far the ring races out along the floor, in pixels.", kind: ControlKind::Num { min: 20.0, max: 56.0, step: 1.0 } },
            Control { key: "dome", label: "Dome size", group: "Shockwave", help: "How far the dome of force swells, in pixels.", kind: ControlKind::Num { min: 14.0, max: 40.0, step: 1.0 } },
            Control { key: "cracks", label: "Cracks", group: "Dent", help: "Cracks splitting the floor from the dent.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "rocks", label: "Rocks", group: "Debris", help: "Rocks thrown up that bounce and settle.", kind: ControlKind::Count { min: 1, max: 30 } },
            Control { key: "chips", label: "Hot chips", group: "Debris", help: "Glowing chips struck off the stone.", kind: ControlKind::Count { min: 1, max: 22 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown out.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "sparks", label: "Sparks", group: "Debris", help: "Sparks struck off the stone.", kind: ControlKind::Count { min: 1, max: 48 } },
            Control { key: "dust", label: "Dust rolls", group: "Dust", help: "Dust clouds rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "puffs", label: "Dust puffs", group: "Dust", help: "Big puffs lifting off the dent.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "palette", label: "Force colours", group: "Colour", help: "Ramp for the slam, dome and rays, dark to light.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Base colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    // both hands low on the shaft, the head resting on the floor in front; it comes up, over and down
    let rest = pose! { ..READY, weapon: "hammer", two: true, sa: 0.62, fx: 11, fy: -21, crouch: 3 };
    let top = pose! { ..rest, x: -3, crouch: 0, lean: -3, fx: 3, fy: -41, sa: -2.1, ffx: 8, ffy: -8, fbx: -5, toeB: true };
    let slam = pose! { ..rest, x: -1, crouch: 7, lean: 6, fx: 14, fy: -19, sa: 0.62, ffx: 11, fbx: -10 };
    Act {
        targets: vec![TargetDef { x: Some(66.0) }],
        poses: Some(vec![
            key(-0.72, pose! { ..rest, x: -3 }),
            key(-0.44, pose! { ..rest, x: -3, crouch: 5, lean: -1, fx: 16, fy: -28, sa: -0.9 }),
            key(-0.2, top.clone()),
            key(-0.03, pose! { ..top, y: -2 }),
            key_how(0.06, pose! { ..rest, x: 0, y: -3, crouch: -1, lean: 2, fx: 13, fy: -41, sa: -1.2, ffx: 11, ffy: -8, ghost: 1 }, "snap"),
            key_how(0.11, pose! { ..rest, x: 0, y: -1, crouch: 3, lean: 5, fx: 19, fy: -30, sa: -0.15, ffx: 13, ghost: 1 }, "snap"),
            key_how(0.15, slam.clone(), "snap"),
            key(0.62, pose! { ..slam, crouch: 6, lean: 5 }),
            key(1.02, pose! { ..rest, x: -2, crouch: 5, lean: 2, fx: 14, fy: -24, sa: 0.3 }),
            key(1.4, pose! { ..rest, x: -3 }),
        ]),
        hits: vec![Hit { t: 0.15, stop: Some(0.2), shake: Some(0.34), amp: Some(3.0), push: Some(3.0), straw: Some(26.0), y: Some(-8.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.15, x: 10.0, n: Some(8.0), dir: None, c: None }, Dust { t: 0.15, x: -12.0, n: Some(5.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

const DROP: f64 = 0.15; // the hammer comes over and down, gathering speed
fn head(t: f64) -> f64 {
    let x = clamp01((t + 0.03) / (DROP + 0.03));
    0.28 * x + 0.72 * x * x
}

#[derive(Clone, Copy)]
struct Knobs {
    hw: f64,
    ring: f64,
    dome: f64,
    rocks: usize,
    chips: usize,
    grit: usize,
    sparks: usize,
    dust: usize,
    puffs: usize,
}

struct Ray {
    a: f64,
    l: f64,
}

struct HammerSmash {
    c: Vec<u32>,
    soot: u32,
    hot: [u32; 4],
    r: Rng,
    st: Stone,
    ps: Particles,
    bits: Bits,
    dusted: Vec<bool>,
    chips: Bits,
    lights: Lights,
    a: Swing,
    u1: f64,
    x: f64,
    lines: Vec<Crack>,
    rays: Vec<Ray>,
    rm: f64,
    t: f64,
    hit: bool,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let st = stone(o.color("stone"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let chips = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // the hammer head's path: round the shoulders, from overhead down to the floor in front
    let a = Swing { cx: 5.0, cy: -25.0, r: 32.0, sy: 1.0, rot: 0.0, a0: -2.25, dir: 1.0, ..Swing::DEFAULT };
    let mut u1 = 0.0;
    while on_swing(&a, a.r, u1)[1] < -0.5 && u1 < 4.0 {
        u1 += 0.005;
    }
    let hw = o.num("width");
    let x = on_swing(&a, a.r - hw / 2.0, u1)[0];
    let lines = cracks(&r, x, o.num("cracks") as usize, 24.0, 6.0, 0.0);
    let rays = [-0.95, -0.6, -0.3, -0.05, 0.22, 0.5, 0.85]
        .iter()
        .enumerate()
        .map(|(i, &d)| {
            let an = -PI / 2.0 + d + r.range(-0.06, 0.06);
            let base = if i == 3 {
                34.0
            } else if i == 2 || i == 4 {
                26.0
            } else if i == 1 || i == 5 {
                18.0
            } else {
                12.0
            };
            Ray { a: an, l: base * r.range(0.9, 1.1) }
        })
        .collect();
    let rm = a.r - hw / 2.0;
    let soot = hex("#0d0a12");
    let hot = [hex("#fff3a6"), hex("#ffc23d"), hex("#ff8a2a"), hex("#c9281f")];
    let k = Knobs {
        hw,
        ring: o.num("ring"),
        dome: o.num("dome"),
        rocks: o.num("rocks") as usize,
        chips: o.num("chips") as usize,
        grit: o.num("grit") as usize,
        sparks: o.num("sparks") as usize,
        dust: o.num("dust") as usize,
        puffs: o.num("puffs") as usize,
    };
    Box::new(HammerSmash { c, soot, hot, r, st, ps, bits, dusted: Vec::new(), chips, lights: Lights::new(), a, u1, x, lines, rays, rm, t: 0.0, hit: false, k })
}

impl HammerSmash {
    // the smear: the hammer head's path as a comet, a hard white leading face, tapering to a hair behind it,
    // cooling along the taper (edges first), with speed lines trailing along the arc
    fn wedge(&self, p: &mut Painter) {
        let (c, t, a, u1, rm, hw) = (&self.c, self.t, &self.a, self.u1, self.rm, self.k.hw);
        let n = c.len();
        let nf = n as f64;
        let h = head(t);
        let uu = u1 * h;
        let after = smooth(DROP, DROP + 0.07, t);
        let lag_u = js::max(0.0, uu - (0.3 + 1.05 * h));
        let tt = lag_u + (uu - lag_u) * after * 0.8;
        if uu - tt < 0.03 || after >= 1.0 {
            return;
        }
        let len = (uu - tt) * rm;
        smear(
            p,
            a,
            tt,
            uu,
            hw + 1.0,
            |u, r, out, _| {
                let lead = (uu - u) * rm;
                let f = lead / len;
                let w = hw * (if lead < 3.0 { 1.0 } else { js::pow(1.0 - (lead - 3.0) / js::max(1.0, len - 3.0), 0.85) }) * (1.0 - after * 0.5);
                let off = (r - rm) / (w / 2.0 + 0.01);
                if w < 0.6 || off.abs() > 1.0 {
                    return 0;
                }
                let ci = if lead < 2.0 { 0.0 } else { js::round(1.0 + f * 3.4 + off.abs() * 1.4 - (if off > 0.55 { 1.0 } else { 0.0 }) + after * 3.0) };
                if ci > nf - 3.0 {
                    return 0;
                }
                out.c = c[n - 1 - js::max(0.0, ci) as usize];
                0
            },
            0.0,
            1.0,
        );
        // speed lines trail the head along the arc, dotted out at their ends
        if after < 0.6 {
            for [dr, l0, l] in [[-hw / 2.0 - 2.0, 3.0, 26.0], [-hw / 2.0 - 5.0, 9.0, 16.0], [hw / 2.0 + 2.0, 2.0, 30.0], [hw / 2.0 + 5.0, 8.0, 18.0], [-1.0, len + 2.0, 14.0], [3.0, len + 4.0, 9.0]] {
                let r = rm + dr;
                let mut d = l0;
                while d < l0 + l * (1.0 - after) {
                    let u = uu - d / r;
                    let k = (d - l0) / l;
                    if u < 0.0 {
                        break;
                    }
                    let [px, py] = on_swing(a, r, u);
                    p.dot(px, py, if k < 0.25 { c[6] } else if k < 0.6 { c[5] } else { c[4] }, (1.0 - k) * (1.0 - after));
                    d += 0.5;
                }
            }
        }
        let [hx, hy] = on_swing(a, rm, uu);
        p.glow(hx, hy, 34.0, c[4], 0.5 * (1.0 - smooth(DROP - 0.03, DROP, t)));
    }
}

impl Sim for HammerSmash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (r, c, t, st, x, hot, k) = (&self.r, &self.c, self.t, &self.st, self.x, self.hot, self.k);
        if !self.hit && t >= DROP {
            self.hit = true;
            self.lights.add(x, -5.0, 16.0, WHITE, 0.35, 0.08);
            self.lights.add(x, -10.0, 64.0, c[4], 0.42, 0.6);
            // rocks thrown up out of the dent: they tumble, land, bounce and settle
            for _ in 0..k.rocks {
                let s = r.sign();
                let bx = x + s * r.range(0.0, 5.0);
                let vx = s * r.range(20.0, 105.0);
                let vy = -r.range(110.0, 300.0);
                let life = r.range(1.25, 1.65);
                let an = r.range(0.0, TAU);
                let va = r.range(-16.0, 16.0);
                let sz = r.pick(&[1.0, 1.0, 2.0, 2.0, 3.0]);
                self.bits.add(Bit { kind: B::CHUNK, x: bx, y: -2.0, vx, vy, g: 1.0, drag: 0.35, bounce: 0.38, life, a: an, va, s: sz, ..Bit::default() });
                self.dusted.push(false);
            }
            // hot chips struck off the stone: they bounce, settle and cool through the ramp
            for _ in 0..k.chips {
                let an = -PI / 2.0 + r.range(-1.2, 1.2);
                let sp = r.range(90.0, 230.0);
                let bx = x + r.range(-4.0, 4.0);
                let life = r.range(0.9, 1.5);
                self.chips.add(Bit { kind: B::SHARD, x: bx, y: -2.0, vx: js::cos(an) * sp, vy: js::sin(an) * sp, g: 0.9, drag: 0.5, bounce: 0.35, life, s: 1.0, ..Bit::default() });
            }
            for _ in 0..k.grit {
                let an = -PI / 2.0 + r.range(-1.1, 1.1);
                let sp = r.range(50.0, 210.0);
                let px = x + r.range(-4.0, 4.0);
                let life = r.range(0.9, 1.5);
                let col = r.pick(&[st.light, st.body, st.body, st.shade]);
                let size = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, px, -1.0, js::cos(an) * sp, js::sin(an) * sp, life, col, size, 0.0, 0);
            }
            // force motes skid out along the floor, sparks off the stone
            for i in 0..14 {
                let s = if i % 2 != 0 { -1.0 } else { 1.0 };
                let sp = r.range(120.0, 260.0);
                let py = -r.range(1.0, 4.0);
                let vy = -r.range(0.0, 30.0);
                let life = r.range(0.18, 0.34);
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                let delay = r.range(0.02, 0.05);
                self.ps.spawn(P::MOTE, x + s * 6.0, py, s * sp, vy, life, col, 0.8, delay, 0);
            }
            for _ in 0..k.sparks {
                let an = -PI / 2.0 + r.range(-1.4, 1.4);
                let sp = r.range(150.0, 380.0);
                let life = r.range(0.12, 0.42);
                let delay = r.range(0.035, 0.08);
                self.ps.spawn(P::SPARK, x + js::cos(an) * 6.0, -2.0 + js::sin(an) * 4.0, js::cos(an) * sp, js::sin(an) * sp - 30.0, life, 0, 1.0, delay, 0);
            }
            // dust rolls out both ways along the floor, and a puff lifts off the dent
            for i in 0..k.dust {
                let s = if i % 2 != 0 { -1.0 } else { 1.0 };
                let px = x + s * r.range(2.0, 10.0);
                let py = -r.range(2.0, 7.0);
                let vx = s * r.range(40.0, 125.0);
                let vy = -r.range(2.0, 14.0);
                let life = r.range(0.95, 1.5);
                let size = r.range(6.0, 9.0);
                let delay = r.range(0.02, 0.08);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..k.puffs {
                let px = x + r.range(-6.0, 6.0);
                let py = -r.range(3.0, 9.0);
                let vx = r.range(-20.0, 20.0);
                let vy = -r.range(30.0, 80.0);
                let life = r.range(1.0, 1.4);
                let size = r.range(5.0, 7.5);
                let delay = r.range(0.04, 0.14);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..8 {
                let px = x + r.range(-6.0, 6.0);
                let py = -r.range(1.0, 4.0);
                let vx = r.range(-70.0, 70.0);
                let vy = -r.range(8.0, 30.0);
                let life = r.range(0.35, 0.7);
                let size = r.range(2.0, 3.5);
                self.ps.spawn(P::DUST, px, py, vx, vy, life, st.dust, size, 0.0, 0);
            }
        }
        // Bits has no room for the JS `dusted` mark: keep it alongside, dropping what update() removes
        let keep: Vec<bool> = self.bits.list.iter().map(|b| b.life - dt > 0.0).collect();
        let mut k = keep.iter();
        self.dusted.retain(|_| *k.next().unwrap());
        self.bits.update(dt);
        self.chips.update(dt);
        // settled rocks catch the light now and then
        if self.hit && t > DROP + 0.4 && t < DROP + 1.2 && r.chance(0.08) {
            let i = r.pick_index(self.bits.list.len());
            if let Some(b) = self.bits.list.get(i) {
                if b.rest {
                    let px = b.x + r.range(-1.0, 1.0);
                    let life = r.range(0.25, 0.45);
                    let col = if r.chance(0.5) { hot[0] } else { WHITE };
                    let size = r.range(0.6, 1.6);
                    self.ps.spawn(P::STAR, px, b.y - 1.5 - b.s, 0.0, -2.0, life, col, size, 0.0, 0);
                }
            }
        }
        // rocks that land kick up a little dust
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.dusted[i] {
                self.dusted[i] = true;
                for _ in 0..3 {
                    let px = b.x + r.range(-1.5, 1.5);
                    let vx = r.sign() * r.range(8.0, 35.0);
                    let vy = -r.range(2.0, 14.0);
                    let life = r.range(0.3, 0.6);
                    let size = r.range(1.3, 2.6);
                    self.ps.spawn(P::DUST, px, -0.5, vx, vy, life, st.dust, size, 0.0, 0);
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
        let (c, t, st, x0, soot) = (&self.c, self.t, &self.st, self.x, self.soot);
        let q = t - DROP;
        if q >= 0.0 {
            // the dent: the floor's top knocked down into a shallow pit, its surface lit at the bottom, chipped lips
            let fade = 1.0 - smooth(1.3, 1.7, q);
            for xi in -11..=11 {
                let x = xi as f64;
                let u = x / 10.0;
                let d = if x.abs() > 10.0 { 0.0 } else { js::round(3.2 * (1.0 - u * u) + (rand!(x, 4) - 0.5) * 0.8) };
                let mut y = 0.0;
                while y < d {
                    p.dot(x0 + x, y, if y == 0.0 { soot } else { st.dark }, fade);
                    y += 1.0;
                }
                if d > 0.0 {
                    p.dot(x0 + x, d, if x.abs() < 7.0 { st.light } else { st.body }, fade);
                }
                if x.abs() >= 8.0 {
                    p.dot(x0 + x, -1.0, if x.abs() >= 10.0 { st.body } else { st.light }, fade);
                }
                if x.abs() == 9.0 && rand!(x, 7) < 0.7 {
                    p.dot(x0 + x, -2.0, st.body, fade);
                }
            }
            // the floor ring's far half
            let k = q / 0.5;
            if k < 1.0 {
                band(p, x0, 0.5, 6.0 + self.k.ring * ease::out_cubic(k), 0.16, js::max(1.0, 2.0 * (1.0 - k)), 1.15 - k, &[st.body, c[3], c[5], c[7]], |g| js::sin(g) < 0.0, false);
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, st, x0, soot, hot) = (&self.c, self.t, &self.st, self.x, self.soot, self.hot);
        let q = t - DROP;
        self.wedge(p);
        if q >= 0.0 {
            p.on(Layer::Back);
            // cracks split out of the dent: a white flash, then dark lines that fade with the dent
            let fade = 1.0 - smooth(1.3, 1.7, q);
            for cr in &self.lines {
                let reach = 30.0 * ease::out_cubic(clamp01((q - cr.at * 0.06) / 0.08)) * (if cr.fork { 0.3 } else { 1.0 });
                if reach > 0.0 {
                    along(&cr.pts, reach, |xa, ya, xb, yb, _| {
                        if q >= 0.12 {
                            p.line(xa, ya + 3.0, xb, yb + 3.0, st.shade, fade);
                        }
                        p.line(xa, ya + 2.0, xb, yb + 2.0, if q < 0.05 { WHITE } else if q < 0.12 { c[5] } else { soot }, fade);
                    });
                }
            }
            p.on(Layer::Base);
            // the near half of the floor ring
            let k = q / 0.5;
            if k < 1.0 {
                band(p, x0, 0.5, 6.0 + self.k.ring * ease::out_cubic(k), 0.16, js::max(1.0, 2.0 * (1.0 - k)), 1.15 - k, &[st.body, c[3], c[5], c[7]], |g| js::sin(g) >= 0.0, false);
            }
            // the dome of force swells off the floor, thins to dots and fades
            let d = (q - 0.045) / 0.4;
            if (0.0..1.0).contains(&d) {
                // solid steps through the shell (white rim, two blues inside); it dissolves as a whole at the end
                let r = 12.0 + self.k.dome * ease::out_cubic(d);
                let th = js::max(1.0, 3.6 * js::pow(1.0 - d, 0.8));
                let a = if d < 0.6 { 1.0 } else { (1.0 - d) / 0.4 };
                p.shade(x0 - r - 1.0, -r - 1.0, x0 + r + 1.0, 0.0, |x, y, out| {
                    let e = r - js::hypot(x - x0, y);
                    if e < 0.0 || e > th || y > -0.5 {
                        return 0;
                    }
                    let v = e / th;
                    out.c = if d < 0.1 {
                        if v < 0.6 {
                            WHITE
                        } else {
                            c[6]
                        }
                    } else if v < 0.34 {
                        if d < 0.45 {
                            WHITE
                        } else {
                            c[6]
                        }
                    } else if v < 0.67 {
                        c[5]
                    } else {
                        c[4]
                    };
                    out.a = a;
                    0
                });
                for i in 0..7 {
                    let g = -PI * (0.08 + (i as f64 / 6.0) * 0.84);
                    p.glow(x0 + js::cos(g) * r, js::sin(g) * r, 14.0, c[4], 0.36 * (1.0 - d));
                }
            }
            // rays of light shoot up out of the slam
            if q < 0.2 {
                for ry in &self.rays {
                    let d1 = ry.l * ease::out_cubic(js::min(1.0, q / 0.05));
                    let d0 = ry.l * smooth(0.04, 0.2, q);
                    let ca = js::cos(ry.a);
                    let sa = js::sin(ry.a);
                    if d1 - d0 < 1.0 {
                        continue;
                    }
                    let (c5, c6) = (c[5], c[6]);
                    p.line(x0 + ca * (2.0 + d0), -1.0 + sa * (2.0 + d0), x0 + ca * d1, -1.0 + sa * d1, move |u: f64| if u < 0.5 { WHITE } else if u < 0.8 { c6 } else { c5 }, 1.0);
                    p.glow_line(x0 + ca * d0, -1.0 + sa * d0, x0 + ca * d1, -1.0 + sa * d1, 4.0, c[5], 0.18 * (1.0 - q / 0.2));
                }
            }
            p.on(Layer::Back);
            // the white slam: a flat flash on the floor for two frames
            if q < 0.07 {
                let hh = q < 0.035;
                let rx = if hh { 16.0 } else { 12.0 };
                let ry = if hh { 3.0 } else { 2.0 };
                p.ellipse(x0, 0.0, rx + 2.0, ry + 1.0, if hh { c[6] } else { c[5] }, 1.0);
                p.ellipse(x0, 0.0, rx, ry, if hh { WHITE } else { c[7] }, 1.0);
            }
            p.on(Layer::Base);
            if q < 0.2 {
                let pop = js::exp(-q / 0.05);
                p.glow(x0, -5.0, 26.0, c[5], 0.3 * pop);
            }
            // the struck stone stays warm for a moment
            p.glow(x0, -1.0, 16.0, hot[2], 0.28 * js::exp(-q / 0.35));
        }
        for b in &self.bits.list {
            rock(p, b, st);
        }
        for b in &self.chips.list {
            let k = b.life / b.max;
            let col = if k > 0.7 {
                hot[0]
            } else if k > 0.45 {
                hot[1]
            } else if k > 0.25 {
                hot[2]
            } else {
                hot[3]
            };
            p.dot(b.x, b.y, col, js::min(1.0, k * 4.0));
            if !b.rest {
                p.dot(b.x - b.vx * 0.012, b.y - b.vy * 0.012, hot[3], js::min(1.0, k * 4.0));
            }
            p.glow(b.x, b.y, 4.0, col, 0.35 * k);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
