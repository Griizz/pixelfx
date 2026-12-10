// The crescent and its cooling ramp are adapted from Sprite Fusion's open-source slash
// (https://www.spritefusion.com/pixel-art-vfx/slash), and the impact star, dust, grit and embers from his
// impact and explosion (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{along, cracks, glow_along, on_swing, rock, sliver, smear, star, stone, trace, Crack, Spike, Stone, Swing};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Heavy cleave",
        desc: "A glint over the head, then a thick ember arc accelerates over the top into the floor: a white slam, glowing cracks, dust rolling both ways, grit and rising embers.",
        tags: &["melee", "slash", "cleave", "axe", "heavy", "ground", "fire", "combat", "directional", "one-shot"],
        size: [208.0, 116.0],
        origin: [68.0, 96.0],
        duration: 1.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a0c10", "#5c1414", "#a3241a", "#e0481c", "#ff8a2a", "#ffc23d", "#fff0a0", "#ffffff"],
            "stone": "#4a3f69",
            "radius": 37,
            "width": 16,
            "cracks": 4,
            "ring": 46,
            "slam": 1,
            "sparks": 26,
            "dust": 20,
            "grit": 44,
            "stones": 6,
            "embers": 16,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "radius", label: "Arc radius", group: "Arc", help: "How wide the axe's curve is, in pixels.", kind: ControlKind::Num { min: 26.0, max: 44.0, step: 1.0 } },
            Control { key: "width", label: "Arc width", group: "Arc", help: "How thick the ember arc is.", kind: ControlKind::Num { min: 8.0, max: 22.0, step: 0.5 } },
            Control { key: "slam", label: "Slam star size", group: "Slam", help: "How large the white impact star on the floor is.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "ring", label: "Shock ring reach", group: "Slam", help: "How far the shock runs out along the floor, in pixels.", kind: ControlKind::Num { min: 20.0, max: 60.0, step: 1.0 } },
            Control { key: "cracks", label: "Cracks", group: "Slam", help: "Glowing cracks splitting the floor.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "sparks", label: "Sparks", group: "Debris", help: "Sparks fanned up off the floor.", kind: ControlKind::Count { min: 1, max: 52 } },
            Control { key: "embers", label: "Embers", group: "Debris", help: "Embers lifting off the cut.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown forward.", kind: ControlKind::Count { min: 0, max: 90 } },
            Control { key: "stones", label: "Stones", group: "Debris", help: "Stones thrown up that bounce and settle.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "dust", label: "Dust rolls", group: "Dust", help: "Dust clouds rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Ember colours", group: "Colour", help: "Ramp for the arc, cracks and embers, dark to white-hot.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Base colour of the dust, grit and stones.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let rest = pose! { ..READY, weapon: "greatsword", two: true, sa: -1, fx: 11, fy: -21 };
    let over = pose! { ..rest, x: -4, crouch: 2, lean: -2, fx: 1, fy: -42, sa: -2.45, ffx: 8, fbx: -7 };
    let floor = pose! { ..rest, x: 0, crouch: 7, lean: 6, fx: 17, fy: -21, sa: 0.72, ffx: 11, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(66.0) }],
        poses: Some(vec![
            key(-0.42, pose! { ..rest, x: -4 }),
            key(-0.3, pose! { ..rest, x: -3, crouch: 4, fx: 13, fy: -29, sa: -1.3 }),
            key(-0.12, pose! { ..over, crouch: 4 }),
            key(0.2, pose! { ..over, crouch: 3 }),
            key_how(0.27, pose! { ..rest, x: -1, y: -2, crouch: 0, lean: 2, fx: 11, fy: -42, sa: -1.45, ffx: 10, ghost: 1 }, "snap"),
            key_how(0.31, pose! { ..rest, x: 0, y: -1, crouch: 3, lean: 4, fx: 18, fy: -33, sa: -0.45, ffx: 12, ghost: 1 }, "snap"),
            key_how(0.335, floor.clone(), "snap"),
            key(0.85, pose! { ..floor, crouch: 6, lean: 5 }),
            key(1.3, pose! { ..rest, x: -2, crouch: 4, lean: 2, fx: 15, fy: -23, sa: 0.1 }),
            key(1.7, pose! { ..rest, x: -4 }),
        ]),
        hits: vec![Hit { t: 0.335, stop: Some(0.2), shake: Some(0.34), amp: Some(3.0), push: Some(3.2), straw: Some(28.0), y: Some(-8.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.335, x: 18.0, n: Some(8.0), dir: Some(1.0), c: None }, Dust { t: 0.335, x: -12.0, n: Some(5.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

const RAISE: f64 = 0.2; // the glint over the head
const SWING: f64 = 0.135; // the arc accelerates over the top
const HIT: f64 = RAISE + SWING;
const HOLD: f64 = 0.05;
const TRAIL: f64 = 0.22;
// fraction of the arc the edge has made
fn head(t: f64) -> f64 {
    ease::in_quad(clamp01((t - RAISE) / SWING))
}
// when the edge passed fraction f
fn passed_at(f: f64) -> f64 {
    RAISE + SWING * clamp01(f).sqrt()
}
const WE: f64 = 5.0;

#[derive(Clone, Copy)]
struct Knobs {
    w: f64,
    ring: f64,
    slam: f64,
    sparks: usize,
    dust: usize,
    grit: usize,
    stones: usize,
    embers: usize,
}

struct Shard {
    a: f64,
    r: f64,
    v: f64,
    arc: f64,
}

struct HeavyCleave {
    c: Vec<u32>,
    r: Rng,
    st: Stone,
    ps: Particles,
    bits: Bits,
    dusted: Vec<bool>,
    lights: Lights,
    a: Swing,
    e: Swing,
    u1: f64,
    x: f64,
    glint: [f64; 2],
    lines: Vec<Crack>,
    spikes: Vec<Spike>,
    shards: Vec<Shard>,
    t: f64,
    hit: bool,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let st = stone(o.color("stone"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // the arc: from behind the head, over the top, down into the floor in front
    let a = Swing { cx: 3.0, cy: -22.0, r: o.num("radius"), sy: 0.88, rot: 0.32, a0: -2.45, dir: 1.0, ..Swing::DEFAULT };
    let mut u1 = 0.0;
    while on_swing(&a, a.r, u1)[1] < -0.5 && u1 < 4.0 {
        u1 += 0.005;
    }
    let e = Swing { r: a.r * 0.76, ..a.clone() };
    let x = on_swing(&a, a.r - 2.0, u1)[0];
    let glint = on_swing(&a, a.r - 3.0, 0.0);
    let lines = cracks(&r, x, o.num("cracks") as usize, 40.0, 7.0, 0.4);
    // the impact star: long spikes along the floor, shorter ones up
    let spikes = [-PI, -2.7, -2.15, -1.62, -1.05, -0.45, 0.0]
        .iter()
        .enumerate()
        .map(|(i, &an)| {
            let an = an + r.range(-0.08, 0.08);
            let len = (if i == 0 || i == 6 {
                20.0
            } else if i == 3 {
                15.0
            } else {
                9.0
            }) + r.range(0.0, 4.0);
            let w = 1.6 + r.range(0.0, 0.6);
            Spike { a: an, len, w }
        })
        .collect();
    let shards = [-2.5, -1.9, -1.2, -0.6]
        .iter()
        .map(|&an| {
            let an = an + r.range(-0.15, 0.15);
            let rr = 8.0 + r.range(0.0, 3.0);
            let v = r.range(80.0, 130.0);
            let arc = r.range(0.35, 0.6);
            Shard { a: an, r: rr, v, arc }
        })
        .collect();
    let k = Knobs {
        w: o.num("width"),
        ring: o.num("ring"),
        slam: o.num("slam"),
        sparks: o.num("sparks") as usize,
        dust: o.num("dust") as usize,
        grit: o.num("grit") as usize,
        stones: o.num("stones") as usize,
        embers: o.num("embers") as usize,
    };
    Box::new(HeavyCleave { c, r, st, ps, bits, dusted: Vec::new(), lights: Lights::new(), a, e, u1, x, glint, lines, spikes, shards, t: 0.0, hit: false, k })
}

impl HeavyCleave {
    fn arc(&self, p: &mut Painter, s: &Swing, w0: f64, lag: f64, rim: bool) {
        let (c, u1) = (&self.c, self.u1);
        let n = c.len();
        let nf = n as f64;
        let tt = self.t - lag;
        let uu = u1 * head(tt);
        let t_ = u1 * smooth(HIT + HOLD, HIT + HOLD + TRAIL, tt);
        if uu < 0.02 || t_ >= uu - 0.02 {
            return;
        }
        let gone = smooth(HIT + HOLD, HIT + HOLD + TRAIL, tt);
        let shrink = 1.0 - 0.75 * gone;
        smear(
            p,
            s,
            t_,
            uu,
            w0,
            |u, r, out, _| {
                let age = js::max(0.0, tt - passed_at(u / u1));
                let v = (u - t_) / (uu - t_);
                let w = w0 * shrink * js::pow(js::sin(PI * js::pow(v, 2.2)), 0.6);
                if w < 0.4 {
                    return 0;
                }
                let q = (s.r - r) / w;
                if q < 0.0 || q > 1.0 {
                    return 0;
                }
                let ci = if rim && q < 0.22 && age < 0.12 {
                    0.0
                } else {
                    js::round(q * (nf - 1.0) * 0.62 + age * 7.0 + js::max(0.0, tt - HIT) * 10.0 - v * 0.8 + (if rim { 0.7 } else { 1.7 }))
                };
                out.c = c[n - 1 - clamp(ci, 0.0, nf - 1.0) as usize];
                out.a = js::min(1.0, v / 0.35) * (1.2 - gone);
                0
            },
            0.0,
            1.0,
        );
        if rim {
            glow_along(p, s, s.r - w0 * 0.4, t_, uu, 7.0 + w0 * 0.5, c[4], |u: f64| 0.26 * js::exp(-js::max(0.0, tt - passed_at(u / u1)) / 0.2) * ((u - t_) / (uu - t_)), 0.0, 0.35);
        }
    }
}

impl Sim for HeavyCleave {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (r, c, t, st, x, glint, u1, a, k) = (&self.r, &self.c, self.t, &self.st, self.x, self.glint, self.u1, &self.a, self.k);
        // heat gathers to the raised blade
        if t < RAISE - 0.04 && r.chance(0.35) {
            let an = r.range(0.0, TAU);
            let d = r.range(14.0, 26.0);
            let tl = r.range(0.14, 0.2);
            let v = (d * 3.0) / (js::exp(3.0 * tl) - 1.0);
            let col = if r.chance(0.5) { c[5] } else { c[4] };
            self.ps.spawn(P::STREAK, glint[0] + js::cos(an) * d, glint[1] + js::sin(an) * d, -js::cos(an) * v, -js::sin(an) * v, tl, col, 1.0, 0.0, 0);
        }
        // embers shed off the edge as it comes over
        if t > RAISE && t < HIT && r.chance(0.7) {
            let u = u1 * head(t) * r.range(0.6, 1.0);
            let [ex, ey] = on_swing(a, a.r - r.range(0.0, 6.0), u);
            let vx = r.range(-20.0, 20.0);
            let vy = r.range(-40.0, -10.0);
            let life = r.range(0.5, 1.1);
            let size = r.range(1.0, 2.0);
            self.ps.spawn(P::EMBER, ex, ey, vx, vy, life, c[4], size, 0.0, 0);
        }
        if !self.hit && t >= HIT {
            self.hit = true;
            self.lights.add(x, -6.0, 26.0, WHITE, 0.9, 0.1);
            self.lights.add(x, -12.0, 64.0, c[4], 0.5, 0.8);
            // sparks fan up off the floor, most of them forward
            for _ in 0..k.sparks {
                let an = -PI / 2.0 + r.range(-1.2, 1.35);
                let sp = r.range(140.0, 360.0);
                let life = r.range(0.15, 0.5);
                self.ps.spawn(P::SPARK, x, -1.0, js::cos(an) * sp, js::sin(an) * sp - 40.0, life, WHITE, 1.0, 0.0, 0);
            }
            // dust rolls out both ways along the floor
            for i in 0..k.dust {
                let s = if i % 2 != 0 { -1.0 } else { 1.0 };
                let px = x + s * r.range(0.0, 8.0);
                let py = -r.range(2.0, 6.0);
                let vx = s * r.range(45.0, 135.0);
                let vy = -r.range(2.0, 12.0);
                let life = r.range(1.0, 1.45);
                let size = r.range(5.0, 8.5);
                let delay = r.range(0.0, 0.07);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..4 {
                let px = x + r.range(-4.0, 4.0);
                let py = -r.range(3.0, 8.0);
                let vx = r.range(-15.0, 15.0);
                let vy = -r.range(40.0, 90.0);
                let life = r.range(1.0, 1.45);
                let size = r.range(4.0, 6.5);
                let delay = r.range(0.02, 0.1);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..8 {
                let px = x + r.range(-4.0, 4.0);
                let py = -r.range(1.0, 4.0);
                let vx = r.range(-60.0, 60.0);
                let vy = -r.range(8.0, 30.0);
                let life = r.range(0.35, 0.7);
                let size = r.range(2.0, 3.5);
                self.ps.spawn(P::DUST, px, py, vx, vy, life, st.dust, size, 0.0, 0);
            }
            // grit and a few stones thrown up, forward
            for _ in 0..k.grit {
                let an = -PI / 2.0 + r.range(-0.7, 1.0);
                let sp = r.range(60.0, 230.0);
                let px = x + r.range(-3.0, 3.0);
                let life = r.range(1.0, 1.5);
                let col = r.pick(&[st.light, st.body, st.body, st.shade]);
                let size = if r.chance(0.35) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, px, -1.0, js::cos(an) * sp, js::sin(an) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..k.stones {
                let bx = x + r.range(-3.0, 3.0);
                let vx = r.range(-50.0, 110.0);
                let vy = -r.range(120.0, 260.0);
                let life = r.range(1.15, 1.5);
                let an = r.range(0.0, TAU);
                let va = r.range(-14.0, 14.0);
                let s = r.int(1.0, 2.0);
                self.bits.add(Bit { kind: B::CHUNK, x: bx, y: -2.0, vx, vy, g: 1.0, drag: 0.4, bounce: 0.3, life, a: an, va, s, ..Bit::default() });
                self.dusted.push(false);
            }
            // embers lift off the cut
            for _ in 0..k.embers {
                let px = x + r.range(-8.0, 8.0);
                let py = -r.range(1.0, 6.0);
                let vx = r.range(-50.0, 60.0);
                let vy = -r.range(30.0, 110.0);
                let life = r.range(0.7, 1.5);
                let size = r.range(1.0, 2.0);
                self.ps.spawn(P::EMBER, px, py, vx, vy, life, c[4], size, 0.0, 0);
            }
        }
        // the cracks breathe embers while they're hot
        if self.hit && t < HIT + 0.6 && r.chance(0.12) {
            let cr = &self.lines[r.pick_index(self.lines.len())];
            let pt = cr.pts[r.pick_index(cr.pts.len())];
            let vx = r.range(-12.0, 12.0);
            let vy = -r.range(20.0, 50.0);
            let life = r.range(0.5, 0.9);
            self.ps.spawn(P::EMBER, pt[0], pt[1] - 1.0, vx, vy, life, c[4], 1.0, 0.0, 0);
        }
        // Bits has no room for the JS `dusted` mark: keep it alongside, dropping what update() removes
        let keep: Vec<bool> = self.bits.list.iter().map(|b| b.life - dt > 0.0).collect();
        let mut k = keep.iter();
        self.dusted.retain(|_| *k.next().unwrap());
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.dusted[i] {
                self.dusted[i] = true;
                for _ in 0..2 {
                    let px = b.x + r.range(-1.5, 1.5);
                    let vx = r.sign() * r.range(8.0, 30.0);
                    let vy = -r.range(2.0, 12.0);
                    let life = r.range(0.3, 0.6);
                    let size = r.range(1.3, 2.4);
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
        let (c, t, st, x0) = (&self.c, self.t, &self.st, self.x);
        let q = t - HIT;
        if q >= 0.0 {
            // the floor under the blade: white hot, cooling through the ramp to soot
            let fade = 1.0 - smooth(1.0, 1.5, q);
            for y in 0..=2 {
                let y = y as f64;
                for x in -9..=9 {
                    let x = x as f64;
                    let d = js::hypot((x + 0.5) / 9.0, (y + 0.5) / 3.5);
                    if d > 1.0 {
                        continue;
                    }
                    let tt = js::pow(clamp01(1.0 - q / 0.8), 1.4) * (1.2 - d) - rand!(x, y, 3) * 0.3;
                    if tt > 0.08 {
                        p.dot(x0 + x, y, c[clamp(js::round(tt * 9.0), 1.0, 7.0) as usize], fade);
                    } else {
                        p.dot(x0 + x, y, if d < 0.5 { st.dark } else { st.shade }, (if d < 0.9 - rand!(x, y, 9) * 0.3 { 1.0 } else { 1.0 - d }) * fade);
                    }
                }
            }
            // the shock runs out along the floor: the far half behind the fighter
            let k = q / 0.45;
            if k < 1.0 {
                band(p, x0, 0.5, 6.0 + self.k.ring * ease::out_cubic(k), 0.16, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, c[4], c[6]], |g| js::sin(g) < 0.0, false);
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, st, x0, glint, u1) = (&self.c, self.t, &self.st, self.x, self.glint, self.u1);
        let q = t - HIT;
        // the glint over the head: the raised blade catching the light
        if t < RAISE + 0.03 {
            let g = ease::out_back(clamp01(t / 0.1)) * (1.0 + 0.15 * js::sin(t * 60.0)) * (if t > RAISE { 1.0 - (t - RAISE) / 0.03 } else { 1.0 });
            sparkle(p, glint[0], glint[1], 1.0 + 7.0 * g, c[6], c[4], 0.5);
            p.glow(glint[0], glint[1], 22.0, c[4], 0.3 * g);
        }
        if q >= 0.0 {
            p.on(Layer::Back);
            // cracks race out from the cut and split down into the floor: white hot, cooling down the ramp to dark
            let heat = js::pow(clamp01(1.0 - q / 1.2), 1.2);
            let fade = 1.0 - smooth(1.15, 1.5, q);
            for cr in &self.lines {
                let reach = 40.0 * ease::out_cubic(clamp01((q - cr.at * 0.1) / 0.13)) * (if cr.fork { 0.3 } else { 1.0 });
                if reach <= 0.0 {
                    continue;
                }
                along(&cr.pts, reach, |xa, ya, xb, yb, d| {
                    let h = heat * (1.0 - d / 46.0) - (if cr.fork { 0.12 } else { 0.0 });
                    let col = if h > 0.72 {
                        WHITE
                    } else if h > 0.08 {
                        c[clamp(js::round(h * 8.0), 1.0, 6.0) as usize]
                    } else {
                        st.dark
                    };
                    if yb > 0.5 {
                        p.line(xa + 1.0, ya, xb + 1.0, yb, st.dark, fade);
                    }
                    p.line(xa, ya, xb, yb, col, fade);
                    if h > 0.25 && js::i32(d) % 6 < 2 {
                        p.glow(xb, yb, 6.0, c[4], 0.2 * h * fade);
                    }
                });
            }
            if heat > 0.0 {
                p.glow(x0, -2.0, 34.0, c[4], 0.32 * heat * fade);
            }
            p.on(Layer::Base);
            // the near half of the shock ring
            let k = q / 0.45;
            if k < 1.0 {
                band(p, x0, 0.5, 6.0 + self.k.ring * ease::out_cubic(k), 0.16, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, c[4], c[6]], |g| js::sin(g) >= 0.0, false);
            }
        }
        // the arc and its echo, then a dotted trace of embers where it has been
        self.arc(p, &self.e, WE, 0.02, false);
        self.arc(p, &self.a, self.k.w, 0.0, true);
        let a = &self.a;
        let tail = u1 * smooth(HIT + HOLD, HIT + HOLD + TRAIL, t);
        let th = 0.8 * (1.0 - clamp01((t - HIT - HOLD) / (TRAIL + 0.25)));
        if tail > 0.02 && th > 0.0 {
            trace(p, a, a.r - 0.5, 0.0, tail, c[3], |u: f64| th * (0.4 + 0.6 * u / u1), 0.0, 0.6);
        }
        if t > RAISE && t < HIT + 0.05 {
            let [hx, hy] = on_swing(a, a.r - 5.0, u1 * head(t));
            p.glow(hx, hy, 40.0, c[4], 0.5);
        }
        // the white slam: an impact star flat on the floor, then slivers flying off and a hot pool
        if (0.0..0.035).contains(&q) {
            star(p, x0, -1.0, &self.spikes, 1.0 * self.k.slam, 1.0, WHITE, c[6], c[7], c[5]);
        } else if (0.035..0.07).contains(&q) {
            star(p, x0, -1.0, &self.spikes, 1.25 * self.k.slam, 0.55, c[7], c[6], c[6], c[4]);
        }
        if (0.05..0.16).contains(&q) {
            let k = (q - 0.05) / 0.11;
            for s in &self.shards {
                sliver(p, x0, -1.0, s.a, s.r + s.v * (q - 0.05), s.arc * (1.0 - 0.4 * k), if k < 0.4 { c[6] } else if k < 0.7 { c[5] } else { c[4] }, 1.0 - k);
            }
        }
        if (0.0..0.2).contains(&q) {
            let pop = js::exp(-q / 0.05);
            p.glow(x0, -6.0, 30.0, c[5], 0.8 * pop);
            p.glow(x0, -2.0, 10.0, WHITE, 0.7 * pop);
        }
        for b in &self.bits.list {
            rock(p, b, st);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
