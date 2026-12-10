// The blast (fire puffs that cool into smoke, sparks, grit, scorch, rings, lights) is adapted from Sprite Fusion's
// open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cull, draw_ps, fade_edges, fire_ramp, heat_ramp, outline, pool, scorch};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 4.2;
const SIZE: [f64; 2] = [300.0, 200.0];
const ORIGIN: [f64; 2] = [160.0, 170.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Grenade",
        desc: "A grenade is lobbed in, bounces, rolls to a stop with its fuse fizzing, shudders, then blows: a white flash, shrapnel streaks, sparks, a small fireball and a scorch.",
        tags: &["explosion", "grenade", "shrapnel", "fire", "smoke", "ground", "one-shot"],
        size: SIZE,
        origin: ORIGIN,
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "body": ["#141a10", "#2c3a1e", "#4a5c30", "#6e8446", "#9ab06a"],
            "fire": 16,
            "sparks": 60,
            "embers": 30,
            "smoke": 9,
            "dust": 10,
            "shrapnel": 38,
            "shards": 12,
            "grit": 70,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "fire", label: "Fire puffs", group: "Blast", help: "Puffs in the small fireball.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "sparks", label: "Spark count", group: "Sparks", help: "Sparks thrown out by the blast.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "embers", label: "Ember count", group: "Sparks", help: "Glowing embers that drift away.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Puffs of smoke rising from the blast.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "dust", label: "Floor dust", group: "Smoke", help: "Dust rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "shrapnel", label: "Shrapnel streaks", group: "Debris", help: "Hot streaks flying straight and far.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "shards", label: "Casing shards", group: "Debris", help: "Pieces of the grenade's casing.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown up from the floor.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "body", label: "Casing palette", group: "Colour", help: "Colours of the grenade body, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const BLOW: f64 = 1.62;
const RB: f64 = 6.2;
const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

#[derive(Clone, Copy)]
struct Gren {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    rest: bool,
}

struct Grenade {
    f: Vec<u32>,
    fr: Vec<u32>,
    hr: Vec<u32>,
    gc: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    bits: Bits,
    dust: u32,
    metal: [u32; 3],
    g: Gren,
    t: f64,
    blown: bool,
    bx: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let fr = fire_ramp(&f);
    let hr = heat_ramp(&fr);
    let gc = fit(&o.ramp("body"), 5);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // the grenade: lobbed from the left, it bounces, rolls and settles
    let g = Gren { x: -140.0, y: -70.0, vx: 168.0, vy: -150.0, a: 0.0, va: -9.0, rest: false };
    Box::new(Grenade {
        f,
        fr,
        hr,
        gc,
        r,
        ps,
        lights: Lights::new(),
        bits,
        dust: hex("#7d7280"),
        metal: [hex("#3a3c46"), hex("#6a6e7c"), hex("#a8acb8")],
        g,
        t: 0.0,
        blown: false,
        bx: 0.0,
    })
}

// where the fuse's tip is: on top of the grenade, turning with it
fn fuse(x: f64, y: f64, a: f64) -> [f64; 2] {
    let ca = js::cos(a);
    let sa = js::sin(a);
    [x + sa * 10.4, y - ca * 10.4]
}

impl Grenade {
    fn blast(&mut self, o: &Opts) {
        let n = |k: &str| o.num(k) as i64;
        self.blown = true;
        self.bx = self.g.x;
        let (r, f, bx) = (&self.r, &self.f, self.bx);
        let ps = &mut self.ps;
        let y = -5.0;
        self.lights.add(bx, y - 10.0, 70.0, mix(f[3], f[6], 0.45), 0.85, 0.5);
        self.lights.add(bx, y, 30.0, WHITE, 0.7, 0.07);
        // shrapnel: hot streaks flying straight and far, sparks that fall and bounce
        for _ in 0..n("shrapnel") {
            let a = r.range(-PI + 0.04, -0.04);
            let sp = r.range(380.0, 640.0);
            let life = r.range(0.12, 0.26);
            let col = r.pick(&[f[7], f[6], f[5]]);
            let sz = r.range(0.6, 0.9);
            ps.spawn(P::MOTE, bx, y, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
        for _ in 0..n("sparks") {
            let a = r.range(0.0, TAU);
            let sp = r.range(140.0, 360.0);
            let life = r.range(0.2, 0.55);
            ps.spawn(P::SPARK, bx, y, js::cos(a) * sp, js::sin(a) * sp - 60.0, life, WHITE, 1.0, 0.0, 0);
        }
        // a small fireball that cools into smoke
        for _ in 0..4 {
            let x = bx + r.range(-2.0, 2.0);
            let yy = y + r.range(-2.0, 2.0);
            let vx = r.range(-15.0, 15.0);
            let vy = r.range(-30.0, -8.0);
            let life = r.range(0.16, 0.26);
            let sz = r.range(6.0, 8.0);
            ps.spawn(P::FIRE, x, yy, vx, vy, life, 0, sz, 0.0, 0);
        }
        for _ in 0..n("fire") {
            let a = r.range(-PI - 0.2, 0.2);
            let d = r.range(0.0, 6.0);
            let sp = r.range(40.0, 150.0);
            let life = r.range(0.45, 0.9);
            let sz = r.range(3.5, 7.0);
            let fl = if r.chance(0.5) { PF::SMOKES } else { 0 };
            ps.spawn(P::FIRE, bx + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * 0.8 - 30.0, life, 0, sz, 0.0, fl);
        }
        for _ in 0..n("smoke") {
            let a = r.range(-PI, 0.0);
            let d = r.range(2.0, 10.0);
            let vy = -r.range(20.0, 60.0);
            let life = r.range(1.4, 2.1);
            let sz = r.range(6.0, 10.0);
            let dl = r.range(0.05, 0.3);
            ps.spawn(P::SMOKE, bx + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * 25.0, vy, life, 0, sz, dl, PF::BIG);
        }
        for _ in 0..n("embers") {
            let a = r.range(0.0, TAU);
            let sp = r.range(30.0, 120.0);
            let life = r.range(0.8, 1.8);
            ps.spawn(P::EMBER, bx, y, js::cos(a) * sp, js::sin(a) * sp - 50.0, life, f[3], 1.0, 0.0, 0);
        }
        // the casing in pieces, and the floor's grit and dust
        for _ in 0..n("shards") {
            let a = r.range(-PI + 0.2, -0.2);
            let sp = r.range(150.0, 330.0);
            let life = r.range(1.4, 2.1);
            let an = r.range(0.0, TAU);
            let va = r.range(-24.0, 24.0);
            let s = r.range(2.0, 3.5);
            let c = r.pick(&self.metal);
            self.bits.add(Bit { kind: B::SHARD, x: bx, y, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: 1.0, drag: 0.5, bounce: 0.3, life, a: an, va, s, c, ..Bit::default() });
        }
        for _ in 0..n("grit") {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * 0.8;
            let sp = r.range(100.0, 300.0) * (1.0 - 0.4 * u.abs());
            let life = r.range(1.0, 1.8);
            let col = r.pick(&[hex("#5a4f6b"), hex("#3e3650"), hex("#776c88")]);
            let sz = if r.chance(0.35) { 2.0 } else { 1.0 };
            ps.spawn(P::GRIT, bx + u * 4.0, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
        for _ in 0..n("dust") {
            let s = r.sign();
            let x = bx + s * r.range(0.0, 6.0);
            let yy = -r.range(1.0, 4.0);
            let vx = s * r.range(60.0, 180.0);
            let vy = -r.range(2.0, 10.0);
            let life = r.range(1.0, 1.7);
            let sz = r.range(5.0, 8.0);
            let dl = r.range(0.0, 0.05);
            ps.spawn(P::SMOKE, x, yy, vx, vy, life, self.dust, sz, dl, PF::BIG);
        }
    }
}

impl Sim for Grenade {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.blown {
            let (r, dust) = (&self.r, self.dust);
            let g = &mut self.g;
            // the lob, the bounces, the roll
            if !g.rest {
                g.vy += 900.0 * dt;
                g.x += g.vx * dt;
                g.y += g.vy * dt;
                if g.y >= -RB && g.vy > 0.0 {
                    g.y = -RB;
                    if g.vy > 90.0 {
                        // a clink, a puff of dust
                        for _ in 0..4 {
                            let x = g.x + r.range(-2.0, 2.0);
                            let vx = r.sign() * r.range(10.0, 40.0);
                            let vy = -r.range(4.0, 16.0);
                            let life = r.range(0.3, 0.6);
                            let sz = r.range(1.5, 2.6);
                            self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust, sz, 0.0, 0);
                        }
                        for _ in 0..3 {
                            let vx = r.range(-60.0, 60.0);
                            let vy = -r.range(40.0, 120.0);
                            let life = r.range(0.08, 0.16);
                            self.ps.spawn(P::SPARK, g.x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                        }
                        g.vy = -g.vy * 0.36;
                        g.vx *= 0.8;
                    } else {
                        g.vy = 0.0;
                    }
                }
                if g.y >= -RB - 0.01 && g.vy == 0.0 {
                    g.vx -= g.vx * 2.4 * dt;
                    g.va = -g.vx / RB;
                    if g.vx.abs() < 3.0 {
                        g.rest = true;
                        g.vx = 0.0;
                    }
                }
                g.a += g.va * dt;
            }
            // the fuse: sparks spitting off its tip, a thread of smoke, faster as it runs down
            let tip = fuse(g.x, g.y, g.a);
            let hurry = smooth(BLOW - 0.5, BLOW, t);
            if r.chance((24.0 + 50.0 * hurry) * dt) {
                let vx = r.range(-50.0, 50.0);
                let vy = -r.range(30.0, 110.0);
                let life = r.range(0.08, 0.2);
                self.ps.spawn(P::SPARK, tip[0], tip[1], vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(9.0 * dt) {
                let vx = r.range(-4.0, 4.0);
                let vy = -r.range(10.0, 20.0);
                let life = r.range(0.5, 0.9);
                let sz = r.range(1.2, 2.0);
                self.ps.spawn(P::VAPOUR, tip[0], tip[1] - 1.0, vx, vy, life, hex("#8a8494"), sz, 0.0, 0);
            }
            if t >= BLOW {
                self.blast(o);
            }
        }
        self.bits.update(dt);
        let mut i = self.bits.list.len();
        while i > 0 {
            i -= 1;
            let b = &self.bits.list[i];
            if b.x < X0 + 3.0 || b.x > X1 - 3.0 || b.y < Y0 + 3.0 {
                self.bits.list.remove(i);
            }
        }
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 24.0, Y1);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, bx) = (&self.f, self.t, self.bx);
        if self.blown {
            let u = t - BLOW;
            scorch(p, &self.hr, u, 22.0, 1.6, 1.0 - smooth(D - BLOW - 0.8, D - BLOW - 0.15, u), 2.0);
            let k = u / 0.4;
            if k < 1.0 {
                p.on(Layer::Back);
                band(p, bx, 0.5, 70.0 * ease::out_cubic(k), 0.16, js::max(1.0, 3.5 * (1.0 - k)), 1.15 - k, &[hex("#4a3f69"), hex("#6e6390"), f[3], f[6]], |g2| js::sin(g2) < 0.0, false);
            }
        }
        draw_ps(p, &mut self.ps, Pass::Back, &self.fr);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, bx, g) = (&self.f, self.t, self.bx, self.g);
        if !self.blown {
            // the grenade, shuddering in its last half second, the fuse glowing
            let shake = smooth(BLOW - 0.45, BLOW, t);
            let jx = shake * js::sin(t * 90.0) * 0.8;
            draw_grenade(p, &self.gc, g.x + jx, g.y, g.a);
            let tip = fuse(g.x + jx, g.y, g.a);
            p.px(tip[0], tip[1], if js::sin(t * 50.0) > 0.0 { f[6] } else { f[5] });
            p.glow(tip[0], tip[1], 6.0 + 3.0 * shake, f[4], 0.5 + 0.3 * js::sin(t * 37.0));
        } else {
            let u = t - BLOW;
            let k = u / 0.4;
            if k < 1.0 {
                band(p, bx, 0.5, 70.0 * ease::out_cubic(k), 0.16, js::max(1.0, 3.5 * (1.0 - k)), 1.15 - k, &[hex("#4a3f69"), hex("#6e6390"), f[3], f[6]], |g2| js::sin(g2) >= 0.0, false);
            }
        }
        self.bits.draw(p);
        draw_ps(p, &mut self.ps, Pass::Front, &self.fr);
        if self.blown {
            let u = t - BLOW;
            // the flash: a hot disc for two frames, a flare, a ring of light
            if u < 0.07 {
                let k2 = 1.0 - u / 0.07;
                let r = 11.0 * (0.8 + 0.2 * k2);
                p.circle(bx, -6.0, r + 1.2, f[2], 1.0);
                p.circle(bx, -6.0, r, if k2 > 0.45 { f[6] } else { f[5] }, 1.0);
                p.circle(bx, -6.0, r * 0.6, if k2 > 0.45 { WHITE } else { f[6] }, 1.0);
            }
            if u < 0.2 {
                flare(p, bx, -6.0, 40.0 * js::pow(1.0 - u / 0.2, 1.4), 1.0 - u / 0.2, f);
            }
            if u < 0.3 {
                let k3 = u / 0.3;
                let e = 1.0 - js::pow(1.0 - k3, 3.0);
                let r = 8.0 + 40.0 * e;
                p.ring(bx, -6.0, r, js::max(1.0, 2.5 * (1.0 - k3) + 0.4), f[5], |_v: f64, an: f64| if js::sin(an) * r > 9.0 { 0.0 } else { js::min(1.0, (1.0 - k3) * 1.6) });
            }
            pool(p, bx, 1.0, 70.0, 12.0, f[3], 0.55 * js::max(0.0, 1.0 - u / 0.6));
        }
        self.lights.draw(p);
    }
}

// a pineapple grenade turned by a (about 11 x 15 px): an oval body with grooves, lit from the top left, an
// outline, a metal cap with a ring pin, a lever down its side
fn draw_grenade(p: &mut Painter, gc: &[u32], x: f64, y: f64, a: f64) {
    let ca = js::cos(a);
    let sa = js::sin(a);
    let m = [hex("#2a2c36"), hex("#5e6270"), hex("#9a9eac"), hex("#d0d4de")];
    let ol = outline();
    p.shade(x - 13.0, y - 13.0, x + 13.0, y + 13.0, |px, py, _| {
        let dx = px - x;
        let dy = py - y;
        let u = dx * ca + dy * sa;
        let v = -dx * sa + dy * ca; // u across, v along (cap at v < 0)
        // the cap, its ring, and the lever pressed down the side
        if v < -5.0 && v > -10.2 && u.abs() < 2.4 {
            return if v < -9.4 || u.abs() > 1.7 { m[0] } else if u < -0.6 { m[3] } else { m[2] };
        }
        if js::hypot(u + 3.4, v + 8.0) < 1.9 && js::hypot(u + 3.4, v + 8.0) > 0.9 {
            return m[2];
        }
        if u > 2.2 && u < 3.6 && v > -8.6 && v < 2.0 {
            return if u > 3.0 { m[0] } else { m[1] };
        }
        let e = js::pow(u / 5.1, 2.0) + js::pow((v - 0.6) / 6.4, 2.0);
        if e > 1.2 {
            return 0;
        }
        if e > 1.0 {
            return ol;
        }
        // grooves cut the body into knobbly segments; light from the top left in world space
        let lit = -(dx * 0.6 + dy * 0.8) / 6.0;
        let gv = (((v + 30.0) % 3.1) - 1.55).abs() < 0.45;
        let gu = (((u + 30.0) % 3.4) - 1.7).abs() < 0.45;
        let i = js::max(0.0, js::min(4.0, js::round(2.0 + lit * 1.7 - (if gv || gu { 1.0 } else { 0.0 }) + (if e < 0.3 && lit > 0.3 { 1.0 } else { 0.0 }))));
        gc[i as usize]
    });
}
