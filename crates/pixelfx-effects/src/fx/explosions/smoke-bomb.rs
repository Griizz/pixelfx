use super::lib_::{cull, fade_edges, lobe, outline, pool};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 5.0;
const SIZE: [f64; 2] = [260.0, 176.0];
const ORIGIN: [f64; 2] = [130.0, 156.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Smoke bomb",
        desc: "A round canister clinks down, fuse sparking, and pops: thick grey-violet smoke gushes out, rolls along the floor, billows into a cloud that hides all, then thins to wisps.",
        tags: &["smoke", "smoke-bomb", "ninja", "vanish", "escape", "ground", "one-shot"],
        size: SIZE,
        origin: ORIGIN,
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0e0b14", "#1e1828", "#30283e", "#463c58", "#62567a", "#867a9e", "#aea4c4"],
            "canister": ["#16121e", "#2a2434", "#443c52", "#686078", "#9c94ac"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "puffs": 52,
            "billow": 1,
            "breeze": 6,
            "wisps": 1,
            "popSparks": 30,
            "grit": 26,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "puffs", label: "Smoke puffs", group: "Smoke", help: "Lobes of smoke gushing out of the canister.", kind: ControlKind::Count { min: 12, max: 100 } },
            Control { key: "billow", label: "Billow size", group: "Smoke", help: "How big each smoke lobe swells.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control { key: "breeze", label: "Breeze", group: "Smoke", help: "Sideways wind that takes the cloud late on.", kind: ControlKind::Num { min: -20.0, max: 20.0, step: 1.0 } },
            Control { key: "wisps", label: "Wisp density", group: "Smoke", help: "Wisps shed as the cloud thins.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control { key: "popSparks", label: "Pop sparks", group: "Pop", help: "Sparks thrown out when the canister pops.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "grit", label: "Pop grit", group: "Pop", help: "Specks of grit thrown up by the pop.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "palette", label: "Smoke palette", group: "Colour", help: "Smoke colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "canister", label: "Canister palette", group: "Colour", help: "Colours of the canister, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the fuse and pop sparks.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const POP: f64 = 0.95;
const R0: f64 = 4.0;
const OY: f64 = ORIGIN[1];
const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

#[derive(Clone, Copy)]
struct Can {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    va: f64,
    a: f64,
    rest: bool,
}

// the canister's flight: it arcs down, bounces with a clink, rolls and stops. hit(x, speed) on each bounce
fn step(c: &mut Can, dt: f64, hit: Option<&mut dyn FnMut(f64, f64)>) {
    if c.rest {
        return;
    }
    c.vy += 900.0 * dt;
    c.x += c.vx * dt;
    c.y += c.vy * dt;
    if c.y >= -R0 && c.vy > 0.0 {
        c.y = -R0;
        if c.vy > 80.0 {
            if let Some(h) = hit {
                h(c.x, c.vy);
            }
            c.vy = -c.vy * 0.38;
            c.vx *= 0.78;
        } else {
            c.vy = 0.0;
        }
    }
    if c.vy == 0.0 && c.y >= -R0 - 0.01 {
        c.vx -= c.vx * 3.0 * dt;
        if c.vx.abs() < 2.0 {
            c.vx = 0.0;
            c.rest = true;
        }
    }
    c.a += (if c.vy == 0.0 { c.vx / R0 } else { c.va }) * dt;
}

struct Lobe {
    kind: usize,
    t0: f64,
    vx: f64,
    vh: f64,
    d: f64,
    r0: f64,
    r1: f64,
    f: f64,
    wob: f64,
    on: bool,
    x: f64,
    h: f64,
    age: f64,
}

struct SmokeBomb {
    c: Vec<u32>,
    k: Vec<u32>,
    sm: Vec<u32>,
    sparks: Vec<u32>,
    grit: [u32; 3],
    r: Rng,
    ps: Particles,
    lights: Lights,
    can: Can,
    lobes: Vec<Lobe>,
    t: f64,
    popped: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let k = fit(&o.ramp("canister"), 5);
    let r = Rng::new(o.num("seed"));
    let sm = vec![c[5], c[4], c[3], c[2], c[1]];
    let sparks = o.ramp("sparks");
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(sparks.clone()), ..Default::default() });
    // thrown in from the left so that it comes to rest on the anchor: run its path once to see where it stops
    let start = Can { x: -70.0, y: -60.0, vx: 125.0, vy: -80.0, va: 7.0, a: 0.0, rest: false };
    let mut sim = start;
    let mut i = 0;
    while i < 2400 && !sim.rest {
        step(&mut sim, 1.0 / 240.0, None);
        i += 1;
    }
    let can = Can { x: start.x - sim.x, ..start };
    // the smoke, gushing out front-loaded: rollers that slide out low along the floor, a fat core that stays over the
    // canister, a plume driven up, and a low trickle that keeps the base filled; they rise as they billow
    let n = o.num("puffs") as usize;
    let billow = o.num("billow");
    let lobes = (0..n)
        .map(|i| {
            let kind = [0, 0, 1, 1, 2, 3][i % 6];
            let side = r.sign();
            let ang = if kind == 0 || kind == 3 {
                if side > 0.0 { -r.range(0.0, 0.25) } else { PI + r.range(0.0, 0.25) }
            } else {
                -PI / 2.0 + r.range(-0.6, 0.6)
            };
            let sp = [r.range(70.0, 170.0), r.range(0.0, 25.0), r.range(45.0, 95.0), r.range(20.0, 60.0)][kind];
            let r1 = [r.range(12.0, 17.0), r.range(16.0, 22.0), r.range(13.0, 18.0), r.range(14.0, 19.0)][kind] * billow;
            let t0 = if kind == 3 { POP + r.range(0.45, 1.5) } else { POP + 0.6 * js::pow(i as f64 / (n as f64 - 1.0), 1.6) + r.range(0.0, 0.03) };
            let d = r.range(-1.0, 1.0);
            let r0 = r.range(5.0, 8.0);
            let f = r.range(-0.45, 0.4);
            let wob = r.range(0.0, TAU);
            Lobe { kind, t0, vx: js::cos(ang) * sp, vh: -js::sin(ang) * sp, d, r0, r1, f, wob, on: false, x: 0.0, h: 0.0, age: 0.0 }
        })
        .collect();
    Box::new(SmokeBomb { c, k, sm, sparks, grit: [hex("#5a4f6b"), hex("#3e3650"), hex("#776c88")], r, ps, lights: Lights::new(), can, lobes, t: 0.0, popped: false })
}

fn thin(b: &Lobe, t: f64) -> f64 {
    smooth(2.5 + b.f, 3.9 + b.f * 0.6, t)
}
fn radius(b: &Lobe, t: f64) -> f64 {
    (b.r0 + (b.r1 - b.r0) * (1.0 - js::exp(-b.age / 0.28))) * (1.0 + 0.05 * js::sin(t * 3.0 + b.wob)) * (1.0 + 0.35 * thin(b, t))
}

impl SmokeBomb {
    fn fuse_tip(&self) -> [f64; 2] {
        let c = &self.can;
        [c.x + js::sin(c.a) * (R0 + 2.5), c.y - js::cos(c.a) * (R0 + 2.5)]
    }
    // far lobes behind, near ones in front; each a cel-shaded ball: a lit crescent on top, a mid tone, a dark underside.
    // The cloud is lit from above, so lobes low in it sit in its shadow a step darker; anything nearing the top of the
    // canvas thins out
    fn clouds(&self, p: &mut Painter, back: bool) {
        let t = self.t;
        let on: Vec<&Lobe> = self.lobes.iter().filter(|b| b.on).collect();
        if on.is_empty() {
            return;
        }
        let mut top: f64 = 0.0;
        for b in &on {
            top = js::min(top, -(b.h + radius(b, t) * 1.92));
        }
        let mut list: Vec<&Lobe> = on.into_iter().filter(|b| (b.d < -0.35) == back).collect();
        list.sort_by(|a, b| (a.d - b.d).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        for b in list {
            let r = radius(b, t);
            let y = -(b.h + r * 0.92) + b.d * 2.5;
            let k = thin(b, t);
            let a = js::min(1.0, b.age / 0.05) * js::pow(1.0 - k, 1.4) * 0.97 * (1.0 - smooth(-OY + 34.0, -OY + 6.0, y - r));
            if a <= 0.01 {
                continue;
            }
            let shade = if (y - top) / js::max(20.0, -top) > 0.55 { 1.0 } else { 0.0 };
            lobe(p, b.x, y, r, &self.sm, &self.sm, 0.0, 0.0, a, b.d, js::min(2.0, shade + if k > 0.6 { 1.0 } else { 0.0 }), 1.0);
        }
    }
}

impl Sim for SmokeBomb {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        {
            let (r, grit) = (&self.r, self.grit);
            let ps = &mut self.ps;
            let mut hit = |x: f64, _sp: f64| {
                // a clink: a few bright specks and a puff of dust
                for _ in 0..3 {
                    let vx = r.range(-70.0, 70.0);
                    let vy = -r.range(40.0, 110.0);
                    let life = r.range(0.06, 0.14);
                    ps.spawn(P::SPARK, x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..3 {
                    let xx = x + r.range(-2.0, 2.0);
                    let vx = r.sign() * r.range(10.0, 40.0);
                    let vy = -r.range(4.0, 14.0);
                    let life = r.range(0.3, 0.55);
                    let sz = r.range(1.4, 2.4);
                    ps.spawn(P::DUST, xx, -0.5, vx, vy, life, grit[2], sz, 0.0, 0);
                }
            };
            step(&mut self.can, dt, Some(&mut hit));
        }
        let (r, c) = (&self.r, &self.c);
        if t < POP {
            // the fuse: sparks spitting off its tip, quicker as it burns down, and a thread of smoke
            let [fx, fy] = self.fuse_tip();
            let hurry = smooth(POP - 0.4, POP, t);
            if r.chance((26.0 + 50.0 * hurry) * dt) {
                let vx = r.range(-50.0, 50.0);
                let vy = -r.range(30.0, 100.0);
                let life = r.range(0.08, 0.18);
                self.ps.spawn(P::SPARK, fx, fy, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(8.0 * dt) {
                let vx = r.range(-4.0, 4.0);
                let vy = -r.range(10.0, 18.0);
                let life = r.range(0.5, 0.8);
                let sz = r.range(1.0, 1.8);
                self.ps.spawn(P::VAPOUR, fx, fy - 1.0, vx, vy, life, c[5], sz, 0.0, 0);
            }
        } else if !self.popped {
            self.popped = true;
            let cx = self.can.x;
            // the pop: a flash, a soft light that dies fast, sparks and grit, the canister jolted
            self.lights.add(cx, -9.0, 64.0, c[6], 0.75, 0.22);
            self.lights.add(cx, -5.0, 22.0, WHITE, 0.7, 0.06);
            for _ in 0..o.num("popSparks") as i64 {
                let a = r.range(-PI - 0.35, 0.35);
                let sp = r.range(120.0, 300.0);
                let life = r.range(0.15, 0.4);
                self.ps.spawn(P::SPARK, cx, -5.0, js::cos(a) * sp, js::sin(a) * sp - 40.0, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..o.num("grit") as i64 {
                let u = r.range(-1.0, 1.0);
                let a = -PI / 2.0 + u * 0.9;
                let sp = r.range(80.0, 220.0) * (1.0 - 0.35 * u.abs());
                let life = r.range(0.9, 1.6);
                let col = r.pick(&self.grit);
                let sz = if r.chance(0.35) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, cx + u * 4.0, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
            }
            self.can.vy = -95.0;
            self.can.vx = r.range(-25.0, 25.0);
            self.can.va = r.sign() * 9.0;
            self.can.rest = false;
        }
        // the cloud: lobes slide out low, slow, then rise as they billow; a breeze takes them late on
        let wind = o.num("breeze") * smooth(1.8, 3.2, t);
        let cx = self.can.x;
        for b in self.lobes.iter_mut() {
            if !b.on {
                if t < b.t0 {
                    continue;
                }
                b.on = true;
                b.x = cx + r.range(-2.0, 2.0);
                b.h = 1.0;
            }
            b.age += dt;
            b.vx -= b.vx * 2.4 * dt;
            // rollers hug the floor for a while; everything rises as it billows, gently
            let lift = [14.0 * smooth(0.7, 1.6, b.age), 3.0 + 9.0 * smooth(0.8, 1.8, b.age), 6.0 + 12.0 * smooth(0.3, 1.4, b.age), 10.0 * smooth(0.8, 1.6, b.age)][b.kind];
            b.vh += lift * dt;
            b.vh -= b.vh * 1.6 * dt;
            b.x += (b.vx + wind) * dt;
            b.h = js::max(0.0, b.h + b.vh * dt);
            // thinning, it sheds wisps that drift off
            let k = thin(b, t);
            if k > 0.12 && k < 0.85 && r.chance(1.8 * o.num("wisps") * dt) {
                let rr = radius(b, t);
                let life = js::min(r.range(1.0, 1.6), D - 0.15 - t);
                if life > 0.3 {
                    let x = b.x + r.range(-rr, rr) * 0.5;
                    let vx = wind + r.range(-6.0, 10.0);
                    let vy = -r.range(8.0, 20.0);
                    let sz = rr * r.range(0.3, 0.45);
                    self.ps.spawn(P::VAPOUR, x, -(b.h + rr * 1.4), vx, vy, life, c[4], sz, 0.0, 0);
                }
            }
        }
        // the spent canister keeps smoking a little
        if t > POP + 0.5 && t < 4.1 && r.chance(4.0 * dt) {
            let vx = r.range(-3.0, 3.0);
            let vy = -r.range(8.0, 16.0);
            let life = r.range(0.6, 0.9);
            let sz = r.range(1.5, 2.5);
            self.ps.spawn(P::VAPOUR, self.can.x, self.can.y - 3.0, vx, vy, life, c[4], sz, 0.0, 0);
        }
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 20.0, Y1);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.ps.draw(p, Some(Pass::Back));
        p.on(Layer::Front);
        self.clouds(p, true);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // the canister: live with its fuse burning, then spent; it fades as the last smoke clears
        let fade = 1.0 - smooth(4.3, 4.8, t);
        if fade > 0.0 {
            draw_canister(p, &self.k, &self.can, t < POP, fade);
        }
        if t < POP {
            let [fx, fy] = self.fuse_tip();
            p.px(fx, fy, if js::sin(t * 50.0) > 0.0 { WHITE } else { self.sparks[1] });
            p.glow(fx, fy, 6.0, self.sparks[2], 0.45 + 0.2 * js::sin(t * 37.0));
        }
        p.on(Layer::Front);
        self.clouds(p, false);
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Front));
        // the flash of the pop
        let u = t - POP;
        let cx = self.can.x;
        if (0.0..0.067).contains(&u) {
            p.circle(cx, -5.0, 6.5, c[5], 1.0);
            p.circle(cx, -5.0, 4.5, WHITE, 1.0);
        }
        if (0.0..0.16).contains(&u) {
            flare(p, cx, -5.0, 22.0 * (1.0 - u / 0.16), 1.0 - u / 0.16, &[c[3], c[4], c[5], c[6]]);
        }
        if (0.0..0.35).contains(&u) {
            pool(p, cx, 1.0, 50.0, 8.0, c[6], 0.5 * (1.0 - u / 0.35));
        }
        self.lights.draw(p);
    }
}

// a round canister turned by its roll: dark metal lit from the top left, a red band, an outline, and a fuse on top
// while it's live (spent, its cap is blown off)
fn draw_canister(p: &mut Painter, k: &[u32], c: &Can, live: bool, a: f64) {
    let ca = js::cos(c.a);
    let sa = js::sin(c.a);
    let ol = outline();
    let band = [hex("#3a1418"), hex("#7a2a24"), hex("#b84a34")];
    let (cx0, cy0) = (c.x, c.y);
    p.shade(cx0 - R0 - 2.0, cy0 - R0 - 2.0, cx0 + R0 + 2.0, cy0 + R0 + 2.0, |px, py, out| {
        let dx = px - cx0;
        let dy = py - cy0;
        let d = js::hypot(dx, dy);
        if d > R0 + 1.0 {
            return 0;
        }
        out.a = a;
        if d > R0 {
            return ol;
        }
        let v = -dx * sa + dy * ca;
        let lit = -(dx * 0.6 + dy * 0.8) / R0;
        if v.abs() < 0.9 {
            return band[if lit > 0.3 { 2 } else if lit > -0.4 { 1 } else { 0 }];
        }
        if d < R0 * 0.5 && lit > 0.45 {
            return k[4];
        }
        k[if lit > 0.5 {
            3
        } else if lit > 0.0 {
            2
        } else if lit > -0.5 {
            1
        } else {
            0
        }]
    });
    let cx = c.x + sa * R0;
    let cy = c.y - ca * R0;
    if live {
        p.line(cx, cy, cx + sa * 2.5, cy - ca * 2.5, hex("#8a6a48"), a);
    } else {
        p.dot(cx, cy, k[0], a);
    }
}
