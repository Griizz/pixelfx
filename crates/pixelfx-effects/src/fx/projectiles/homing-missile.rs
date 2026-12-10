// The blast's particle recipe (fire that cools, sparks, embers, grit, rocks, scorch, floor ring, lights) is adapted
// from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cloud, turn_sprite, CloudOpts, Smoke, SmokeAdd};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Homing missile",
        desc: "A missile kicks off, arcs up, rolls over and dives onto its target (the origin), its smoke trail left hanging in the air, and hits in a fiery blast of flame, sparks and rocks.",
        tags: &["projectile", "missile", "rocket", "homing", "smoke", "explosion", "one-shot"],
        size: [248.0, 140.0],
        origin: [160.0, 120.0],
        duration: DURATION,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "metal": ["#25243a", "#3e4058", "#61667f", "#8e97b0", "#c4cce0"],
            "smoke": ["#26222e", "#3b3644", "#544e5e", "#6f6979", "#8c8596", "#aca5b5", "#cbc4d2"],
            "stone": "#4a3f69",
            "fly": 1.15,
            "trail_gap": 1.5,
            "fire": 26,
            "sparks": 70,
            "embers": 22,
            "rocks": 16,
            "grit": 60,
            "smoke_puffs": 18,
            "seed": 8
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("fly", Step::Num(0.05)), ("trail_gap", Step::Num(0.1))],
        controls: &[
            Control { key: "fly", label: "Flight time", group: "Flight", help: "Seconds from launch to impact.", kind: ControlKind::Num { min: 0.6, max: 2.0, step: 0.05 } },
            Control { key: "trail_gap", label: "Trail puff spacing", group: "Flight", help: "Pixels of flight between puffs of trail smoke; smaller is denser.", kind: ControlKind::Num { min: 0.8, max: 4.0, step: 0.1 } },
            Control { key: "metal", label: "Missile colours", group: "Flight", help: "Ramp of the missile body.", kind: ControlKind::Palette },
            Control { key: "fire", label: "Fireballs", group: "Blast", help: "Balls of flame thrown out by the hit.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "sparks", label: "Sparks", group: "Blast", help: "Sparks thrown up by the hit.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "embers", label: "Embers", group: "Blast", help: "Slow embers drifting off.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "rocks", label: "Rocks", group: "Debris", help: "Chunks of stone that bounce and settle.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of dirt thrown up.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "stone", label: "Stone colour", group: "Debris", help: "Colour of the rocks, grit and ring of dust.", kind: ControlKind::Color },
            Control { key: "smoke_puffs", label: "Smoke puffs", group: "Smoke", help: "Puffs in the column rolling off the fire.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flames and sparks, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DURATION: f64 = 3.8;
// the path: up out of the launcher, over the top, and down onto the target, faster all the way
const PATH: [[f64; 2]; 4] = [[-130.0, -22.0], [-114.0, -110.0], [-30.0, -120.0], [0.0, 0.0]];
fn at(u: f64) -> [f64; 2] {
    let v = 1.0 - u;
    let a = v * v * v;
    let b = 3.0 * v * v * u;
    let c = 3.0 * v * u * u;
    let d = u * u * u;
    [
        a * PATH[0][0] + b * PATH[1][0] + c * PATH[2][0] + d * PATH[3][0],
        a * PATH[0][1] + b * PATH[1][1] + c * PATH[2][1] + d * PATH[3][1],
    ]
}
fn heading(u: f64) -> f64 {
    let v = 1.0 - u;
    let d = |i: usize| 3.0 * v * v * (PATH[1][i] - PATH[0][i]) + 6.0 * v * u * (PATH[2][i] - PATH[1][i]) + 3.0 * u * u * (PATH[3][i] - PATH[2][i]);
    js::atan2(d(1), d(0))
}
fn progress(t: f64, fly: f64) -> f64 {
    js::pow(clamp01(t / fly), 1.45)
}
// the missile, nose right: fins, a body lit on top, a red warhead with a white tip
const MISSILE: &[&str] = &["ff..........", ".fhhhhhhhre.", "nmmmmmmmmrrw", ".fsssssssrd.", "ff.........."];

struct StoneC {
    light: u32,
    body: u32,
    shade: u32,
    dust: u32,
}

struct HomingMissile {
    f: Vec<u32>,
    sm: Vec<u32>,
    r: Rng,
    stone: StoneC,
    ps: Particles,
    smoke: Smoke,
    rocks: Bits,
    dusted: Vec<bool>,
    lights: Lights,
    pal: Vec<(char, u32)>,
    t: f64,
    emit: f64,
    hit: bool,
    fly: f64,
    trail_gap: f64,
    n_fire: usize,
    n_sparks: usize,
    n_embers: usize,
    n_rocks: usize,
    n_grit: usize,
    n_puffs: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let m = fit(&o.ramp("metal"), 5);
    let sm = fit(&o.ramp("smoke"), 7);
    let r = Rng::new(o.num("seed"));
    let st = o.color("stone");
    let (fly, trail_gap) = (o.num("fly"), o.num("trail_gap"));
    let (n_fire, n_sparks, n_embers) = (o.num("fire") as usize, o.num("sparks") as usize, o.num("embers") as usize);
    let (n_rocks, n_grit, n_puffs) = (o.num("rocks") as usize, o.num("grit") as usize, o.num("smoke_puffs") as usize);
    let stone = StoneC { light: mix(scale(st, 1.35), WHITE, 0.08), body: st, shade: scale(st, 0.64), dust: mix(scale(st, 1.2), hex("#968c96"), 0.3) };
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[7], f[6], f[4], f[3]]), ..Default::default() });
    let mut smoke = Smoke::new(r.clone());
    let rocks = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let mut lights = Lights::new();
    let pal = vec![('f', m[1]), ('h', m[4]), ('m', m[3]), ('s', m[1]), ('n', m[0]), ('r', f[2]), ('e', f[3]), ('d', f[1]), ('w', WHITE)];
    lights.add(PATH[0][0], PATH[0][1], 30.0, f[4], 0.7, 0.25);
    for _ in 0..6 {
        smoke.add(SmokeAdd {
            x: PATH[0][0] + 2.0,
            y: PATH[0][1] + 2.0,
            vx: r.range(-30.0, 20.0),
            vy: r.range(-10.0, 15.0),
            r0: 2.0,
            r1: r.range(5.0, 7.5),
            life: r.range(1.2, 1.8),
            a: 0.6,
            warm: 1.0,
            rise: 8.0,
            ..SmokeAdd::DEFAULT
        });
    }
    Box::new(HomingMissile { f, sm, r, stone, ps, smoke, rocks, dusted: Vec::new(), lights, pal, t: 0.0, emit: 0.0, hit: false, fly, trail_gap, n_fire, n_sparks, n_embers, n_rocks, n_grit, n_puffs })
}

impl HomingMissile {
    fn blast(&mut self) {
        let (f, r, stone) = (&self.f, &self.r, &self.stone);
        let y = -6.0;
        let (n_fire, n_sparks, n_embers, n_rocks, n_grit, n_puffs) = (self.n_fire, self.n_sparks, self.n_embers, self.n_rocks, self.n_grit, self.n_puffs);
        self.lights.add(0.0, y - 2.0, 52.0, hex("#ffb060"), 0.8, 0.8);
        self.lights.add(0.0, y - 2.0, 30.0, WHITE, 0.75, 0.1);
        for _ in 0..n_fire {
            let a = r.range(0.0, TAU);
            let d = r.range(0.0, 6.0);
            let sp = r.range(30.0, 170.0);
            let life = r.range(0.45, 0.95);
            let size = r.range(3.2, 6.5);
            self.ps.spawn(P::FIRE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * 0.75 - 40.0, life, 0, size, 0.0, 0);
        }
        for _ in 0..5 {
            let x = r.range(-3.0, 3.0);
            let vx = r.range(-10.0, 10.0);
            let vy = -r.range(90.0, 150.0);
            let life = r.range(0.7, 1.1);
            let size = r.range(4.0, 5.5);
            let delay = r.range(0.0, 0.08);
            self.ps.spawn(P::FIRE, x, y, vx, vy, life, 0, size, delay, 0);
        }
        for _ in 0..n_sparks {
            let a = r.range(PI + 0.12, TAU - 0.12);
            let sp = r.range(110.0, 280.0);
            let life = r.range(0.2, 0.65);
            self.ps.spawn(P::SPARK, 0.0, y, js::cos(a) * sp, js::sin(a) * sp - 40.0, life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..n_embers {
            let a = r.range(PI, TAU);
            let sp = r.range(30.0, 110.0);
            let life = r.range(0.9, 1.6);
            self.ps.spawn(P::EMBER, js::cos(a) * 4.0, y + js::sin(a) * 4.0, js::cos(a) * sp, js::sin(a) * sp - 50.0, life, f[4], 1.0, 0.0, 0);
        }
        for _ in 0..n_rocks {
            let x = r.range(-5.0, 5.0);
            let vx = r.range(-110.0, 110.0);
            let vy = -r.range(140.0, 290.0);
            let life = r.range(1.5, 2.2);
            let a = r.range(0.0, TAU);
            let va = r.range(-16.0, 16.0);
            let s = r.int(1.0, 2.0);
            self.rocks.add(Bit { kind: B::CHUNK, x, y: -2.0, vx, vy, g: 1.0, drag: 0.4, bounce: 0.3, life, a, va, s, ..Bit::default() });
            self.dusted.push(false);
        }
        for _ in 0..n_grit {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * 0.55;
            let sp = r.range(80.0, 220.0) * (1.0 - 0.4 * u.abs());
            let life = r.range(1.0, 1.8);
            let col = r.pick(&[stone.light, stone.body, stone.body, stone.shade]);
            let size = if r.chance(0.4) { 2.0 } else { 1.0 };
            self.ps.spawn(P::GRIT, u * 4.0, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
        }
        // the smoke: a column off the fire and dust rolling out along the floor, lit by the blast at first
        for i in 0..n_puffs {
            let a = r.range(PI * 1.15, PI * 1.85);
            let sp = r.range(20.0, 90.0);
            self.smoke.add(SmokeAdd {
                x: js::cos(a) * 4.0,
                y: y + js::sin(a) * 4.0,
                vx: js::cos(a) * sp * 0.7,
                vy: js::sin(a) * sp - 45.0 * (i as f64 / n_puffs as f64),
                r0: 3.0,
                r1: r.range(8.0, 14.0),
                life: r.range(1.7, 2.2),
                a: 0.62,
                b: 0.88,
                warm: 1.0,
                rise: 30.0 + i as f64 * 2.0,
                drag: 1.8,
                delay: r.range(0.05, 0.35),
                ..SmokeAdd::DEFAULT
            });
        }
        for _ in 0..12 {
            let s = r.sign();
            self.smoke.add(SmokeAdd {
                x: s * r.range(0.0, 6.0),
                y: -3.0,
                vx: s * r.range(60.0, 150.0),
                vy: -r.range(3.0, 12.0),
                r0: 2.5,
                r1: r.range(6.0, 9.0),
                life: r.range(1.1, 1.7),
                a: 0.5,
                b: 0.75,
                warm: 0.3,
                rise: 6.0,
                drag: 3.0,
                ..SmokeAdd::DEFAULT
            });
        }
    }
}

impl Sim for HomingMissile {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let fly = self.fly;
        if t < fly {
            let r = &self.r;
            // the trail: puffs left behind along the path, hanging where they're dropped, swelling and thinning
            let u = progress(t, fly);
            let [x, y] = at(u);
            let h = heading(u);
            let cx = js::cos(h);
            let cy = js::sin(h);
            let [px, py] = at(progress(js::max(0.0, t - dt), fly));
            // one puff every pixel and a half of flight, wherever along this step it fell, so the trail has no beads
            self.emit += js::hypot(x - px, y - py) / self.trail_gap;
            while self.emit > 1.0 {
                let f = (self.emit - 1.0) / js::max(1e-6, js::hypot(x - px, y - py) / self.trail_gap);
                let ex = x + (px - x) * f;
                let ey = y + (py - y) * f;
                self.smoke.add(SmokeAdd {
                    x: ex - cx * 7.0 + r.range(-0.6, 0.6),
                    y: ey - cy * 7.0 + r.range(-0.6, 0.6),
                    vx: -cx * r.range(10.0, 30.0) + r.range(-6.0, 6.0),
                    vy: -cy * r.range(10.0, 30.0) + r.range(-6.0, 6.0),
                    r0: 1.4,
                    r1: r.range(3.5, 6.0),
                    life: r.range(1.5, 2.3),
                    a: 0.5,
                    b: 0.9,
                    warm: 0.8,
                    rise: 4.0,
                    drag: 3.0,
                    grow: 1.2,
                    ..SmokeAdd::DEFAULT
                });
                self.emit -= 1.0;
            }
            if r.chance(0.35) {
                let a = h + PI + r.range(-0.5, 0.5);
                let sp = r.range(40.0, 140.0);
                let life = r.range(0.15, 0.35);
                self.ps.spawn(P::SPARK, x - cx * 7.0, y - cy * 7.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        } else if !self.hit {
            self.hit = true;
            self.blast();
        }
        let r = &self.r;
        for (b, dusted) in self.rocks.list.iter().zip(self.dusted.iter_mut()) {
            if b.rest && !*dusted {
                *dusted = true;
                for _ in 0..2 {
                    let x = b.x + r.range(-1.0, 1.0);
                    let vx = r.sign() * r.range(8.0, 30.0);
                    let vy = -r.range(2.0, 14.0);
                    let life = r.range(0.3, 0.6);
                    let size = r.range(1.2, 2.2);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, self.stone.dust, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.smoke.update(dt);
        // keep `dusted` aligned with the pieces Bits.update drops (life - dt <= 0)
        let mut i = 0;
        let list = &self.rocks.list;
        self.dusted.retain(|_| {
            let keep = list[i].life - dt > 0.0;
            i += 1;
            keep
        });
        self.rocks.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        // the scorch: white-hot where it hit, cooling through the fire to soot, fading late
        if self.hit {
            let (f, stone, t) = (&self.f, &self.stone, self.t);
            let k = t - self.fly;
            let fade = 1.0 - smooth(DURATION - 1.0, DURATION - 0.2, t);
            let rx = 16.0 * js::min(1.0, k / 0.06);
            let mut y = 0.0;
            while y <= 2.0 {
                let mut x = (-rx).floor();
                while x <= rx.ceil() {
                    let d = js::hypot((x + 0.5) / rx, (y + 0.5) / 4.0);
                    if d <= 1.0 {
                        let tt = js::pow(clamp01(1.0 - k / 1.4), 1.4) * (1.25 - d) - rand!(x * 31.0 + y, 3) * 0.35;
                        let col = if tt > 0.06 {
                            f[js::max(1.0, js::min(8.0, js::round(tt * 8.0))) as usize]
                        } else if d < 0.5 {
                            hex("#0d0a12")
                        } else {
                            hex("#17121d")
                        };
                        p.dot(x, y, col, fade);
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
            let q = k / 0.45;
            if q < 1.0 {
                band(p, 0.0, 0.5, 60.0 * (1.0 - js::pow(1.0 - q, 3.0)), 0.16, js::max(1.0, 4.0 * (1.0 - q)), 1.15 - q, &[stone.body, stone.light, f[4], f[7]], |g| js::sin(g) < 0.0, false);
            }
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, sm, stone, t) = (&self.f, &self.sm, &self.stone, self.t);
        let list = self.smoke.puffs();
        let wr = [sm[0], mix(f[1], sm[1], 0.5), mix(f[2], sm[2], 0.4), f[3], f[4], f[6], f[7]];
        cloud(p, &list, sm, &wr, CloudOpts { dens: 1.4, max: 0.82, lit: 1.4, ..Default::default() });
        if self.hit {
            let q = (t - self.fly) / 0.45;
            if q < 1.0 {
                band(p, 0.0, 0.5, 60.0 * (1.0 - js::pow(1.0 - q, 3.0)), 0.16, js::max(1.0, 4.0 * (1.0 - q)), 1.15 - q, &[stone.body, stone.light, f[4], f[7]], |g| js::sin(g) >= 0.0, false);
            }
        }
        let outline = hex("#1a1422");
        for b in &self.rocks.list {
            let r = 0.6 + b.s * 0.75;
            let fade = js::min(1.0, b.life / 0.5);
            let lx = js::cos(b.a) * r * 0.4;
            let ly = js::sin(b.a) * r * 0.4;
            let (bx, by) = (b.x, b.y);
            p.shade(bx - r - 1.0, by - r - 1.0, bx + r + 1.0, by + r + 1.0, |x, y, out| {
                let dx = x - bx;
                let dy = y - by;
                let d = js::hypot(dx * 1.15, dy);
                if d > r + 0.9 {
                    return 0;
                }
                let lit = dx * lx + dy * ly;
                out.c = if d > r {
                    outline
                } else if lit < -0.4 {
                    stone.light
                } else if lit > 0.6 {
                    stone.shade
                } else {
                    stone.body
                };
                out.a = fade;
                0
            });
        }
        self.ps.draw(p, None);
        if t < self.fly {
            let u = progress(t, self.fly);
            let [x, y] = at(u);
            let h = heading(u);
            let cx = js::cos(h);
            let cy = js::sin(h);
            let fr = (t * 30.0).floor();
            // the motor: a short white-hot jet that flickers, the missile riding its heading
            let jj = 5.0 + 3.0 * rand!(fr, 7);
            let mut d = 0.0;
            while d <= jj {
                let v = d / jj;
                let c = if v < 0.3 { WHITE } else if v < 0.6 { f[6] } else { f[4] };
                p.dot(x - cx * (6.5 + d), y - cy * (6.5 + d), c, 1.0);
                if v < 0.5 {
                    p.dot(x - cx * (6.5 + d) - cy * 0.8, y - cy * (6.5 + d) + cx * 0.8, f[5], 1.0);
                }
                d += 0.5;
            }
            turn_sprite(p, MISSILE, &self.pal, x, y, h, 6.0, 2.5, 1.0);
            p.glow(x - cx * 8.0, y - cy * 8.0, 18.0, f[4], 0.5);
            p.glow(x - cx * 7.0, y - cy * 7.0, 6.0, f[7], 0.5);
        }
        // the hit's flash: a white ball for two frames and a ring of flame
        let k = t - self.fly;
        if (0.0..0.07).contains(&k) {
            let r = 14.0 * (0.8 + 0.2 * (1.0 - k / 0.07));
            p.circle(0.0, -6.0, r + 1.2, f[3], 1.0);
            p.circle(0.0, -6.0, r, if k < 0.035 { f[7] } else { f[6] }, 1.0);
            p.circle(0.0, -6.0, r * 0.6, if k < 0.035 { WHITE } else { f[7] }, 1.0);
        }
        if (0.0..0.3).contains(&k) {
            let rr = 8.0 + 30.0 * (1.0 - js::pow(1.0 - k / 0.3, 3.0));
            p.ring(0.0, -6.0, rr, js::max(1.0, 2.5 * (1.0 - k / 0.3) + 0.4), f[5], |_v: f64, ang: f64| if -6.0 + js::sin(ang) * rr > 0.0 { 0.0 } else { js::min(1.0, (1.0 - k / 0.3) * 1.6) });
        }
        self.lights.draw(p);
    }
}
