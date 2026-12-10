// The flutter (a swing that slows at its ends, a tilt that follows it, a paper flip that shows the back) adapts
// Sprite Fusion's open-source falling leaves (https://www.spritefusion.com/pixel-art-vfx/falling-leaves),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Confetti",
        desc: "Two party poppers bang one after the other: paper bits and curly streamers burst out, stall, then tumble and flutter down, flipping, and settle on the floor.",
        tags: &["ui", "celebration", "confetti", "party", "reward", "one-shot"],
        size: [200.0, 140.0],
        origin: [100.0, 126.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#ff4a5a", "#ff9a2a", "#ffe03c", "#5ad84a", "#3cc8ff", "#7a6cff", "#f53cd1"],
            "paper": 46,
            "streamers": 4,
            "force": 1,
            "spread": 0.38,
            "fall": 1,
            "flutter": 1,
            "smoke": 6,
            "sparks": 12,
            "seed": 11
        }"##,
        controls: &[
            Control { key: "paper", label: "Paper bits", group: "Paper", help: "Bits of paper from each popper.", kind: ControlKind::Count { min: 1, max: 100 } },
            Control { key: "streamers", label: "Streamers", group: "Streamers", help: "Curly streamers from each popper.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "force", label: "Burst force", group: "Burst", help: "How hard the poppers throw things.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "spread", label: "Burst spread", group: "Burst", help: "How wide the paper fans out of the cone, in radians.", kind: ControlKind::Num { min: 0.1, max: 0.8, step: 0.02 } },
            Control { key: "fall", label: "Fall speed", group: "Fall", help: "How fast paper and streamers drift down.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "flutter", label: "Flutter width", group: "Fall", help: "How far they swing from side to side while falling.", kind: ControlKind::Num { min: 0.3, max: 1.5, step: 0.05 } },
            Control { key: "smoke", label: "Popper smoke", group: "Bang", help: "Puffs of smoke from each bang.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "sparks", label: "Popper sparks", group: "Bang", help: "Sparks from each bang.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Confetti colours", group: "Colour", help: "Colours of paper and streamers.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 3.4;
struct Popper {
    x: f64,
    y: f64,
    a: f64,
    t: f64,
}
const POPPERS: [Popper; 2] = [
    Popper { x: -74.0, y: -1.0, a: -PI / 2.0 + 0.62, t: 0.1 },
    Popper { x: 74.0, y: -1.0, a: -PI / 2.0 - 0.62, t: 0.26 },
];

// a party popper: a striped cone pointing along a, kicked back k px when it fires
#[allow(clippy::too_many_arguments)]
fn popper(p: &mut Painter, x: f64, y: f64, a: f64, k: f64, c: &[u32], alpha: f64) {
    let ink = hex("#141019");
    let ca = js::cos(a);
    let sa = js::sin(a);
    let bx = x - ca * k;
    let by = y - sa * k;
    p.shade(bx - 12.0, by - 12.0, bx + 12.0, by + 12.0, |px, py, o| {
        let dx = px - bx;
        let dy = py - by;
        let u = dx * ca + dy * sa;
        let v = -dx * sa + dy * ca;
        // u along the cone (0 at its tip on the floor, 11 at its mouth), v across
        if u < 0.0 || u > 11.0 {
            return 0;
        }
        let hw = 0.8 + u * 0.32;
        if v.abs() > hw + 0.6 {
            return 0;
        }
        o.a = alpha;
        if v.abs() > hw - 0.4 || u > 10.2 || u < 0.8 {
            return ink;
        }
        let stripe = ((u + v * 0.6) / 2.2).floor() % 2.0 == 0.0;
        if stripe {
            if v < 0.0 {
                c[2]
            } else {
                scale(c[2], 0.75)
            }
        } else if v < 0.0 {
            WHITE
        } else {
            hex("#c8c0d8")
        }
    });
}

struct Paper {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    c: u32,
    w: f64,
    h: f64,
    ang: f64,
    spin: f64,
    flip: f64,
    fs: f64,
    ph: f64,
    amp: f64,
    fw: f64,
    x0: f64,
    mode: u8,
    rest: f64,
    fall: f64,
}

struct Ribbon {
    pts: Vec<[f64; 2]>,
    vx: f64,
    vy: f64,
    c: u32,
    ph: f64,
    amp: f64,
    fw: f64,
    mode: u8,
    x0: f64,
    curl: f64,
    fall: f64,
}

#[derive(Clone, Copy)]
struct Knobs {
    paper: usize,
    streamers: usize,
    smoke: usize,
    sparks: usize,
    force: f64,
    spread: f64,
    fall: f64,
    flutter: f64,
}

struct Confetti {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    bits: Vec<Paper>,
    ribbons: Vec<Ribbon>,
    fired: [bool; 2],
    t: f64,
    k: Knobs,
}

const END: f64 = DUR - 0.05;
fn kick(t: f64, pp: &Popper) -> f64 {
    if t < pp.t {
        0.0
    } else {
        3.0 * js::exp(-(t - pp.t) * 14.0)
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![hex("#ffffff"), hex("#fff3a6"), hex("#ffc23d"), hex("#ff8a2a")]),
        ..Default::default()
    });
    let k = Knobs {
        paper: o.num("paper") as usize,
        streamers: o.num("streamers") as usize,
        smoke: o.num("smoke") as usize,
        sparks: o.num("sparks") as usize,
        force: o.num("force"),
        spread: o.num("spread"),
        fall: o.num("fall"),
        flutter: o.num("flutter"),
    };
    Box::new(Confetti { c, r, ps, lights: Lights::new(), bits: Vec::new(), ribbons: Vec::new(), fired: [false, false], t: 0.0, k })
}

impl Confetti {
    fn fire(&mut self, pp: &Popper) {
        let k = self.k;
        let (c, r) = (&self.c, &self.r);
        let mx = pp.x + js::cos(pp.a) * 11.0;
        let my = pp.y + js::sin(pp.a) * 11.0;
        self.lights.add(mx, my, 34.0, WHITE, 0.6, 0.12);
        self.lights.add(mx, my, 50.0, c[2], 0.4, 0.4);
        for _ in 0..k.smoke {
            let vx = js::cos(pp.a) * r.range(20.0, 60.0) + r.range(-10.0, 10.0);
            let vy = js::sin(pp.a) * r.range(20.0, 60.0);
            let life = r.range(0.6, 1.0);
            let size = r.range(2.5, 4.0);
            self.ps.spawn(P::SMOKE, mx, my, vx, vy, life, hex("#5d5660"), size, 0.0, 0);
        }
        for _ in 0..k.sparks {
            let an = pp.a + r.range(-0.5, 0.5);
            let sp = r.range(120.0, 260.0);
            let life = r.range(0.1, 0.25);
            self.ps.spawn(P::SPARK, mx, my, js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
        }
        // paper: thrown hard up the cone, the air soon stalls it
        for _ in 0..k.paper {
            let an = pp.a + r.range(-k.spread, k.spread);
            let sp = r.range(200.0, 380.0) * k.force;
            self.bits.push(Paper {
                x: mx,
                y: my,
                vx: js::cos(an) * sp,
                vy: js::sin(an) * sp,
                c: r.pick(c),
                w: r.range(2.0, 3.0),
                h: r.range(3.0, 4.6),
                ang: r.range(0.0, TAU),
                spin: r.range(-14.0, 14.0),
                flip: r.range(0.0, TAU),
                fs: r.range(5.0, 13.0),
                ph: r.range(0.0, TAU),
                amp: r.range(5.0, 12.0) * k.flutter,
                fw: r.range(2.0, 3.4),
                x0: 0.0,
                mode: 0,
                rest: 0.0,
                fall: r.range(26.0, 40.0) * k.fall,
            });
        }
        // streamers: a head that flies like the paper, a tail that follows it and curls
        for _ in 0..k.streamers {
            let an = pp.a + r.range(-0.25, 0.25);
            let sp = r.range(220.0, 330.0) * k.force;
            let n = 11;
            self.ribbons.push(Ribbon {
                pts: vec![[mx, my]; n],
                vx: js::cos(an) * sp,
                vy: js::sin(an) * sp,
                c: r.pick(c),
                ph: r.range(0.0, TAU),
                amp: r.range(6.0, 12.0) * k.flutter,
                fw: r.range(1.5, 2.4),
                mode: 0,
                x0: 0.0,
                curl: r.range(0.7, 1.1),
                fall: r.range(22.0, 32.0) * k.fall,
            });
        }
    }
}

impl Sim for Confetti {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        for (i, pp) in POPPERS.iter().enumerate() {
            if !self.fired[i] && t >= pp.t {
                self.fired[i] = true;
                self.fire(pp);
            }
        }
        let r = &self.r;
        for b in self.bits.iter_mut() {
            if b.mode == 2 {
                b.rest += dt;
                continue;
            }
            b.flip += b.fs * dt;
            if b.mode == 0 {
                // the burst: heavy drag, a little gravity, tumbling fast; once slow it starts to flutter
                b.vx -= b.vx * 3.4 * dt;
                b.vy -= b.vy * 3.4 * dt - 140.0 * dt;
                b.x += b.vx * dt;
                b.y += b.vy * dt;
                b.ang += b.spin * dt;
                if js::hypot(b.vx, b.vy) < 40.0 {
                    b.mode = 1;
                    b.x0 = b.x - js::sin(b.ph) * b.amp;
                }
            } else {
                b.ph += b.fw * dt;
                b.x0 += b.vx * dt;
                b.vx -= b.vx * 2.0 * dt;
                b.x = b.x0 + js::sin(b.ph) * b.amp;
                b.y += b.fall * (0.4 + 0.9 * js::cos(b.ph).abs()) * dt;
                b.ang = js::cos(b.ph) * 0.9;
                if b.y >= -1.0 {
                    b.y = -0.5;
                    b.mode = 2;
                    b.ang = r.range(-0.3, 0.3);
                    b.flip = 0.0;
                }
            }
        }
        for rb in self.ribbons.iter_mut() {
            let h = &mut rb.pts[0];
            if rb.mode == 0 {
                rb.vx -= rb.vx * 3.0 * dt;
                rb.vy -= rb.vy * 3.0 * dt - 120.0 * dt;
                h[0] += rb.vx * dt;
                h[1] += rb.vy * dt;
                if js::hypot(rb.vx, rb.vy) < 35.0 {
                    rb.mode = 1;
                    rb.x0 = h[0] - js::sin(rb.ph) * rb.amp;
                }
            } else if h[1] < -1.0 {
                rb.ph += rb.fw * dt;
                rb.x0 += rb.vx * dt;
                rb.vx -= rb.vx * 2.0 * dt;
                h[0] = rb.x0 + js::sin(rb.ph) * rb.amp;
                h[1] += rb.fall * (0.5 + 0.7 * js::cos(rb.ph).abs()) * dt;
            }
            // the tail follows the head link by link and hangs a little
            for i in 1..rb.pts.len() {
                let a = rb.pts[i - 1];
                let b = &mut rb.pts[i];
                b[1] = js::min(-0.5, b[1] + 20.0 * dt);
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let hd = js::hypot(dx, dy);
                let d = if hd == 0.0 || hd.is_nan() { 1.0 } else { hd };
                if d > 2.6 {
                    b[0] = a[0] + (dx / d) * 2.6;
                    b[1] = a[1] + (dy / d) * 2.6;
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
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let fade = 1.0 - seg(t, END - 0.45, END - 0.05);
        for pp in &POPPERS {
            let k = kick(t, pp);
            popper(p, pp.x, pp.y, pp.a, k, c, 1.0 - seg(t, 2.5, 2.9));
            let ft = t - pp.t;
            if ft > 0.0 && ft < 0.12 {
                sparkle(p, pp.x + js::cos(pp.a) * 13.0, pp.y + js::sin(pp.a) * 13.0, 7.0 * (1.0 - ft / 0.12), WHITE, c[2], 0.7);
            }
        }
        // streamers: a two-tone ribbon that curls along its length
        for rb in &self.ribbons {
            let pts: Vec<[f64; 2]> = rb
                .pts
                .iter()
                .enumerate()
                .map(|(i, &[x, y])| [x + js::sin(i as f64 * rb.curl + t * 9.0 + rb.ph) * (if i != 0 { 1.6 } else { 0.0 }), y])
                .collect();
            for i in 1..pts.len() {
                let [x0, y0] = pts[i - 1];
                let [x1, y1] = pts[i];
                let front = js::sin(i as f64 * rb.curl + t * 9.0 + rb.ph) > 0.0;
                p.line(x0, y0, x1, y1, if front { rb.c } else { scale(rb.c, 0.6) }, fade);
                p.line(x0 + 1.0, y0, x1 + 1.0, y1, if front { mix(rb.c, WHITE, 0.35) } else { scale(rb.c, 0.45) }, fade);
            }
        }
        // paper bits: a little card turned by its tilt, its width by its flip; the back side shows darker
        for b in &self.bits {
            if b.y > 1.0 {
                continue;
            }
            let fw = if b.mode == 2 { 1.0 } else { js::cos(b.flip) };
            let w = js::max(0.5, fw.abs() * b.w);
            let ca = js::cos(b.ang);
            let sa = js::sin(b.ang);
            let cc = if fw >= 0.0 { b.c } else { scale(b.c, 0.62) };
            let a = fade;
            if b.mode == 2 {
                p.on(Layer::Back);
                p.dot(b.x, b.y, scale(b.c, 0.8), a);
                p.dot(b.x + 1.0, b.y, scale(b.c, 0.6), a);
                continue;
            }
            p.on(Layer::Base);
            let (bx, by, bh) = (b.x, b.y, b.h);
            p.shade(bx - 4.0, by - 4.0, bx + 4.0, by + 4.0, |x, y, out| {
                let dx = x - bx;
                let dy = y - by;
                let u = dx * ca + dy * sa;
                let v = -dx * sa + dy * ca;
                if u.abs() > w / 2.0 + 0.2 || v.abs() > bh / 2.0 {
                    return 0;
                }
                out.a = a;
                if fw.abs() > 0.92 && v < -bh / 2.0 + 1.0 {
                    WHITE
                } else {
                    cc
                }
            });
            // it catches the light as it turns face-on
            if fw.abs() > 0.97 {
                p.glow(b.x, b.y, 5.0, mix(b.c, WHITE, 0.5), 0.35 * fade);
            }
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
