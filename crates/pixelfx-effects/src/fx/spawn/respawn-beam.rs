// The beam's slam, strands, rings and the sparks thrown along the floor are adapted from Sprite Fusion's
// open-source holy-light (https://www.spritefusion.com/pixel-art-vfx/holy-light), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{body_of, rim_of, Body, RimPx};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Respawn beam",
        desc: "A guide line drops, a pillar of light slams onto the spot, and a scan bar climbs from the feet writing the character back in row by row, white-hot lines cooling to its colors.",
        tags: &["spawn", "respawn", "beam", "teleport", "scanline", "light", "one-shot"],
        size: [128.0, 150.0],
        origin: [64.0, 136.0],
        duration: 2.5,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#061e1b", "#0c3e36", "#136a5a", "#1f9c80", "#45d1a8", "#a8f5d8", "#ffffff"],
            "width": 15,
            "scan": 0.95,
            "strands": 6,
            "slam_sparks": 40,
            "slam_stars": 12,
            "dust": 8,
            "scan_sparks": 0.45,
            "rising": 0.6,
            "seed": 12
        }"##,
        controls: &[
            Control { key: "width", label: "Beam width", group: "Beam", help: "Half width of the pillar of light, in pixels.", kind: ControlKind::Num { min: 6.0, max: 28.0, step: 1.0 } },
            Control { key: "strands", label: "Light strands", group: "Beam", help: "Bright threads running through the beam.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "scan", label: "Scan time", group: "Timing", help: "Seconds the scan bar takes to write the character in.", kind: ControlKind::Num { min: 0.5, max: 0.95, step: 0.05 } },
            Control { key: "scan_sparks", label: "Scan sparks", group: "Sparks", help: "Chance per frame of a spark off the scan bar.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "slam_sparks", label: "Slam sparks", group: "Sparks", help: "Sparks thrown along the floor when the beam lands.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "slam_stars", label: "Slam stars", group: "Sparks", help: "Stars thrown out when the beam lands.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "rising", label: "Rising stars", group: "Sparks", help: "Chance per frame of a star rising along the beam.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "dust", label: "Floor dust", group: "Dust", help: "Specks kicked up when the beam lands.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Beam colours", group: "Colour", help: "Beam and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let set = pose! { turn: 1, crouch: 4, fx: -9, fy: -14, bx: 10, by: -14, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        follow: Some(0.0),
        poses: Some(vec![
            key(0.0, set.clone()),
            key(1.4, set),
            key(1.72, pose! { turn: 1.15, crouch: -1, fx: -13, fy: -36, bx: 14, by: -36, hy: -1, ffx: -3, fbx: 4 }),
            key(2.1, READY.clone()),
            key(2.5, READY.clone()),
        ]),
        ..Act::DEFAULT
    }
}

const SLAM: f64 = 0.32;
const WRITE0: f64 = SLAM + 0.08;
const DROP: f64 = 0.07;
const TOPY: f64 = -136.0;

pub fn actor_alpha(t: f64, o: &Opts) -> f64 {
    if t < WRITE0 + o.num("scan") + 0.04 {
        0.0
    } else {
        1.0
    }
}

struct Strand {
    o: f64,
    f: f64,
    w: f64,
}

struct Beam {
    c: Vec<u32>,
    r: Rng,
    bw: f64,
    write: f64,
    done: f64,
    lift: f64,
    scan_sparks: f64,
    rising: f64,
    sparks: [usize; 3],
    body: Body,
    rim: Vec<RimPx>,
    strands: Vec<Strand>,
    ps: Particles,
    lights: Lights,
    t: f64,
    slammed: bool,
    finished: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let bw = o.num("width");
    let write = o.num("scan");
    let done = WRITE0 + write;
    let body = body_of(o.actor().unwrap(), &c);
    let rim = rim_of(&body);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[5], c[4], c[3]]), ..Default::default() });
    let strands = (0..o.num("strands") as usize)
        .map(|i| {
            let i = i as f64;
            Strand { o: rand!(i, 1) * 1.6 - 0.8, f: 1.0 + rand!(i, 2) * 3.0, w: rand!(i, 3) }
        })
        .collect();
    Box::new(Beam {
        c,
        r,
        bw,
        write,
        done,
        lift: done + 0.12,
        scan_sparks: o.num("scan_sparks"),
        rising: o.num("rising"),
        sparks: [o.num("slam_sparks") as usize, o.num("slam_stars") as usize, o.num("dust") as usize],
        body,
        rim,
        strands,
        ps,
        lights: Lights::new(),
        t: 0.0,
        slammed: false,
        finished: false,
    })
}

impl Beam {
    fn scan_y(&self, t: f64) -> f64 {
        -ease::in_out_sine(clamp01((t - WRITE0) / self.write)) * (self.body.h + 2.0)
    }
    fn row_t(&self, my: f64) -> f64 {
        let h = self.body.h;
        WRITE0 + (self.write * js::acos(1.0 - 2.0 * clamp01((h - my) / (h + 2.0)))) / PI
    }
    fn width(&self, t: f64) -> f64 {
        let bw = self.bw;
        if t < SLAM - DROP {
            0.0
        } else if t < SLAM {
            bw * 0.6
        } else if t < self.lift {
            bw * (1.0 + 0.4 * js::exp(-(t - SLAM) * 10.0)) * (0.92 + 0.08 * js::sin(t * 40.0))
        } else {
            bw * (1.0 - ease::out_cubic(clamp01((t - self.lift) / 0.3)))
        }
    }
    fn bottom(&self, t: f64) -> f64 {
        if t < self.lift {
            0.0
        } else {
            -150.0 * ease::in_cubic(clamp01((t - self.lift) / 0.4))
        }
    }
}

impl Sim for Beam {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r, bw) = (&self.c, &self.r, self.bw);
        if t < SLAM && r.chance(0.5) {
            let s = r.sign();
            let d = r.range(18.0, 40.0);
            let tt = r.range(0.15, 0.25);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            self.ps.spawn(P::STREAK, s * d, -r.range(0.0, 3.0), -s * v, 0.0, tt, if r.chance(0.5) { c[5] } else { c[4] }, 1.0, 0.0, 0);
        }
        if !self.slammed && t >= SLAM {
            self.slammed = true;
            self.lights.add(0.0, -28.0, 64.0, c[4], 1.0, 0.5);
            self.lights.add(0.0, -52.0, 80.0, c[5], 1.1, 0.4);
            self.lights.add(0.0, -9.0, 24.0, WHITE, 0.9, 0.12);
            for _ in 0..self.sparks[0] {
                let s = r.sign();
                let sp = r.range(60.0, 135.0);
                self.ps.spawn(P::SPARK, s * r.range(0.0, 6.0), -1.0, s * sp, -r.range(20.0, 140.0), r.range(0.25, 0.7), WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.sparks[1] {
                self.ps.spawn(P::STAR, r.range(-bw, bw), -r.range(2.0, 40.0), r.range(-20.0, 20.0), -r.range(20.0, 70.0), r.range(0.5, 1.0), r.pick(&[WHITE, c[5]]), r.range(0.8, 1.8), 0.0, 0);
            }
            for _ in 0..self.sparks[2] {
                let s = r.sign();
                self.ps.spawn(P::DUST, s * r.range(4.0, 10.0), -1.0, s * r.range(30.0, 80.0), -r.range(3.0, 10.0), r.range(0.4, 0.7), c[2], r.range(1.5, 3.0), 0.0, 0);
            }
        }
        if t > WRITE0 && t < self.done && r.chance(self.scan_sparks) {
            let y = self.scan_y(t);
            let s = r.sign();
            self.ps.spawn(P::SPARK, s * r.range(6.0, 11.0), y, s * r.range(40.0, 140.0), r.range(-60.0, 10.0), r.range(0.15, 0.35), WHITE, 1.0, 0.0, 0);
        }
        if t > SLAM && t < self.lift + 0.2 && r.chance(self.rising) {
            self.ps.spawn(P::STAR, r.range(-1.3, 1.3) * bw, -r.range(0.0, 90.0), r.range(-6.0, 6.0), -r.range(30.0, 90.0), r.range(0.4, 0.9), r.pick(&[WHITE, c[5], c[5], c[4]]), if r.chance(0.3) { r.range(1.0, 1.8) } else { 0.6 }, 0.0, 0);
        }
        if !self.finished && t >= self.done {
            self.finished = true;
            self.lights.add(0.0, self.body.y + self.body.h / 2.0, 40.0, c[5], 0.7, 0.3);
            for _ in 0..14 {
                let q = self.rim[r.pick_index(self.rim.len())];
                self.ps.spawn(P::STAR, q.x, q.y, r.range(-25.0, 25.0), -r.range(10.0, 50.0), r.range(0.4, 0.9), r.pick(&[WHITE, c[5]]), r.range(0.8, 1.8), 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let w = self.width(t);
        let b = self.bottom(t);
        if t < SLAM {
            let k = smooth(0.0, SLAM * 0.7, t) * (1.0 - smooth(SLAM - DROP, SLAM, t) * 0.5);
            p.on(Layer::Base);
            let mut y = TOPY;
            while y < -1.0 {
                p.dot(0.0, y + (js::i32(t * 60.0) % 2) as f64, c[5], k * (0.35 + 0.65 * ((y - TOPY) / -TOPY)));
                y += 2.0;
            }
            p.on(Layer::Back);
            band(p, 0.0, 0.0, 10.0 - 4.0 * k, 0.2, 1.0, k, c, |g| js::sin(g) < 0.0, false);
            p.glow(0.0, -2.0, 16.0, c[4], 0.4 * k);
        }
        if w <= 0.2 {
            return;
        }
        let y_end = if t < SLAM { TOPY + (-1.0 - TOPY) * ease::in_cubic(clamp01((t - SLAM + DROP) / DROP)) } else { -1.0 + b };
        let writing = smooth(WRITE0 - 0.05, WRITE0 + 0.1, t) * (1.0 - smooth(self.done, self.lift, t));
        let fill = 0.2 - 0.1 * writing;
        let fr30 = js::i32(t * 30.0) as f64;
        p.on(Layer::Base);
        let mut y = TOPY;
        while y <= y_end {
            let mut x = (-w).floor();
            while x <= w.ceil() {
                let q = ((x + 0.5) / w).abs();
                if q > 1.0 {
                    x += 1.0;
                    continue;
                }
                if q > 0.86 {
                    p.dot(x, y, if q > 0.94 && rand!(x, y, fr30) < 0.7 { WHITE } else { c[5] }, 1.0);
                    x += 1.0;
                    continue;
                }
                let core = 1.0 - smooth(SLAM + 0.06, WRITE0 + 0.08, t);
                if q < 0.7 * core {
                    let mut hot = q < 0.35 * core;
                    for s in &self.strands {
                        if ((x + 0.5) / w - s.o * 0.6 - 0.05 * js::sin(t * s.f * 3.0 + y * 0.05)).abs() < 0.04 {
                            hot = false;
                        }
                    }
                    p.px(x, y, if hot { WHITE } else if q < 0.5 * core { c[6] } else { c[5] });
                    x += 1.0;
                    continue;
                }
                let mut a = fill * (1.2 - q);
                let mut col = c[4];
                for s in &self.strands {
                    if ((x + 0.5) / w - s.o - 0.06 * js::sin(t * s.f + s.o * 7.0)).abs() < 0.045 + 0.03 * s.w {
                        a = 0.55 - 0.25 * writing;
                        col = c[5];
                    }
                }
                p.blend(x, y, col, a);
                x += 1.0;
            }
            y += 1.0;
        }
        if y_end > TOPY + 24.0 {
            for s in [-1.0, 1.0] {
                p.glow_line(s * w, TOPY + 24.0, s * w, y_end, 6.0, c[4], 0.3);
            }
        }
        p.glow(0.0, -5.0, w * 1.5 + 6.0, c[5], 0.45);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let w = self.width(t);
        let sk = (t - SLAM) / 0.45;
        p.on(Layer::Back);
        if sk > 0.0 && sk < 1.0 {
            let rx = 14.0 + 18.0 * ease::out_cubic(sk);
            let ry = 3.0 + 1.5 * sk;
            p.ellipse(0.0, 0.5, rx, ry, |d: f64, _: f64| if d < 0.4 { WHITE } else if d < 0.7 { c[6] } else { c[5] }, |d: f64, _: f64| (1.0 - sk) * 1.4 * (1.0 - d * d));
            p.glow(0.0, -2.0, rx * 1.3, c[5], 0.5 * (1.0 - sk));
        }
        p.on(Layer::Base);
        for i in 0..2 {
            let k = (t - SLAM - 0.08 * i as f64) / 0.5;
            if k > 0.0 && k < 1.0 {
                band(p, 0.0, 0.0, 8.0 + (if i != 0 { 22.0 } else { 34.0 }) * ease::out_cubic(k), 0.2, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, c, |_| true, k < 0.15);
            }
        }
        if (WRITE0..self.done + 0.05).contains(&t) {
            let sy = self.scan_y(t);
            let fr = (t * 30.0).floor();
            for b in &self.body.list {
                let t0 = self.row_t(b.my);
                let age = t - t0;
                if age < 0.0 {
                    continue;
                }
                let glitch = if age < 0.12 && rand!(b.my, fr, 9) < 0.3 { if rand!(b.my, fr, 4) < 0.5 { -2.0 } else { 2.0 } } else { 0.0 };
                let col = if age < 0.05 {
                    WHITE
                } else if age < 0.14 {
                    c[5]
                } else if age < 0.3 {
                    mix(b.c, c[5], 0.5 * (1.0 - (age - 0.14) / 0.16))
                } else {
                    b.c
                };
                p.px(b.x + glitch, b.y, if b.edge && age < 0.3 { c[6] } else { col });
            }
            if t < self.done {
                p.line(-w - 2.0, sy, w + 2.0, sy, |u: f64| if (u - 0.5).abs() < 0.35 { WHITE } else { c[5] }, 1.0);
                p.line(-w, sy + 1.0, w, sy + 1.0, c[4], 0.6);
                p.glow_line(-w, sy, w, sy, 6.0, c[5], 0.6);
            }
        }
        let fk = (t - self.done) / 0.25;
        if fk > 0.0 && fk < 1.0 {
            for q in &self.rim {
                p.dot(q.x, q.y, if fk < 0.4 { WHITE } else { c[5] }, 1.2 - fk);
            }
            sparkle(p, 6.0, self.body.y + 6.0, js::round(6.0 * (1.0 - fk)), WHITE, c[5], 0.5);
        }
        if w > 0.2 && t >= SLAM && t - SLAM < 0.1 {
            p.glow(0.0, -30.0, 56.0, WHITE, 0.6 * (1.0 - (t - SLAM) / 0.1));
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
