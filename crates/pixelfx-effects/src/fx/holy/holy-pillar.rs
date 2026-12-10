use super::lib_::{oval, FeatherAdd, Feathers};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Holy pillar",
        desc: "Light breaks through from above: a sun opens at the top and a fan of shafts converges on the mark, pulsing, while a sigil burns on the floor; then the fan folds shut.",
        tags: &["holy", "pillar", "light", "rays", "aoe", "sigil", "ground", "one-shot"],
        size: [192.0, 232.0],
        origin: [96.0, 204.0],
        duration: 3.5,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: GOLD
        options: r##"{ "palette": ["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"], "shafts": 7, "fan": 0.4, "shaft_width": 1, "sun": 15, "sigil": 26, "sparks": 26, "feathers": 6, "motes": 72, "seed": 3 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "shafts", label: "Shafts", group: "Light", help: "Shafts of light in the fan.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "fan", label: "Fan spread", group: "Light", help: "How wide the fan of shafts opens, in radians.", kind: ControlKind::Num { min: 0.15, max: 0.42, step: 0.01 } },
            Control { key: "shaft_width", label: "Shaft width", group: "Light", help: "How thick each shaft is.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "sun", label: "Sun size", group: "Light", help: "Size of the sun that opens at the top.", kind: ControlKind::Num { min: 8.0, max: 22.0, step: 0.5 } },
            Control { key: "motes", label: "Dust motes", group: "Light", help: "Dust motes lit where a shaft catches them.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "sigil", label: "Sigil radius", group: "Floor", help: "Radius of the sigil burning on the floor.", kind: ControlKind::Num { min: 14.0, max: 40.0, step: 1.0 } },
            Control { key: "sparks", label: "Impact sparks", group: "Floor", help: "Sparks thrown up where the light lands.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "feathers", label: "Feathers", group: "Floor", help: "Feathers drifting down from above.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const TOP: f64 = -204.0;
const PY: f64 = -1.0;
const SUN: f64 = TOP + 38.0;
const SY: f64 = 0.24;
const OPEN: f64 = 0.3;
const HIT: f64 = 0.66;
const FOLD: f64 = 2.05;
const SHUT: f64 = 2.45;
const LIFT: f64 = 2.75;
const DMAX: f64 = PY - TOP;
fn frac(x: f64) -> f64 {
    x - x.floor()
}

struct Shaft {
    th: f64,
    spread: f64,
    b: f64,
    ph: f64,
    far: f64,
}
struct Mote {
    x: f64,
    y: f64,
    v: f64,
    amp: f64,
    f: f64,
    ph: f64,
}

struct Pillar {
    c: Vec<u32>,
    wing: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    feathers: Feathers,
    shafts: Vec<Shaft>,
    motes: Vec<Mote>,
    t: f64,
    hit: bool,
    shut: bool,
    glinted: bool,
    rx: f64,
    sun: f64,
    sparks: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let n = js::max(3.0, js::i32(o.num("shafts")) as f64);
    let r = Rng::new(o.num("seed"));
    let (fan, width) = (o.num("fan"), o.num("shaft_width"));
    let mid = (n - 1.0) / 2.0;
    let wing = vec![c[2], c[3], c[4], c[5], c[6], WHITE];
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[3]]), ..Default::default() });
    let lights = Lights::new();
    let mut feathers = Feathers::new(r.clone(), 0.0);
    let shafts = (0..n as usize)
        .map(|i| {
            let off = i as f64 - mid;
            let far = off.abs() / mid;
            let th = off * (fan / mid) + r.range(-0.02, 0.02);
            let spread = r.range(0.05, 0.085) * (1.0 - far * 0.25) * width;
            let b = (1.0 - far * 0.35) * r.range(0.8, 1.0);
            let ph = r.range(0.0, 1.0);
            Shaft { th, spread, b, ph, far }
        })
        .collect();
    let motes = (0..o.num("motes") as usize)
        .map(|_| {
            let x = r.range(-80.0, 80.0);
            let y = r.range(0.0, 1.0);
            let v = r.range(7.0, 18.0);
            let amp = r.range(0.5, 2.5);
            let f = r.range(0.6, 1.5);
            let ph = r.range(0.0, TAU);
            Mote { x, y, v, amp, f, ph }
        })
        .collect();
    for i in 0..o.num("feathers") as usize {
        let x = r.range(-46.0, 46.0);
        let y = r.range(-150.0, -100.0);
        let vx = r.range(-8.0, 8.0);
        let vy = r.range(0.0, 8.0);
        let a = r.range(-0.4, 0.4);
        let len = r.range(7.0, 9.0);
        let wid = r.range(1.9, 2.3);
        let life = r.range(1.4, 1.7);
        let sink = r.range(26.0, 36.0);
        let delay = HIT + 0.1 + i as f64 * 0.16 + r.range(0.0, 0.08);
        feathers.add(FeatherAdd {
            x,
            y,
            life,
            vx: Some(vx),
            vy: Some(vy),
            a: Some(a),
            len: Some(len),
            wid: Some(wid),
            sink: Some(sink),
            back: Some(i % 3 == 0),
            delay: Some(delay),
            ..Default::default()
        });
    }
    Box::new(Pillar { c, wing, r, ps, lights, feathers, shafts, motes, t: 0.0, hit: false, shut: false, glinted: false, rx: o.num("sigil"), sun: o.num("sun"), sparks: o.num("sparks") as usize })
}

// each shaft's angle now
fn angle(s: &Shaft, tt: f64) -> f64 {
    let st = s.far * 0.1;
    let open = ease::out_back_s(seg(tt, OPEN + st, OPEN + st + 0.42), 1.5);
    let fold = ease::in_out_cubic(seg(tt, FOLD - s.far * 0.1, SHUT));
    s.th * open * (1.0 - fold)
}
fn front_d(s: &Shaft, tt: f64) -> f64 {
    DMAX * (1.0 - ease::in_quad(seg(tt, OPEN + s.far * 0.06, HIT + s.far * 0.06)))
}
fn lift_d(tt: f64) -> f64 {
    DMAX * ease::in_quad(seg(tt, SHUT + 0.05, LIFT))
}
fn fade(tt: f64) -> f64 {
    smooth(OPEN, OPEN + 0.1, tt) * (1.0 - smooth(LIFT - 0.05, LIFT + 0.05, tt))
}
fn width(s: &Shaft, d: f64, tt: f64) -> f64 {
    (1.4 + d * s.spread) * lerp(1.0, 0.25, smooth(SHUT, LIFT, tt))
}
// brightness along a shaft: a pulse of light runs down each one
fn pulse(s: &Shaft, d: f64, tt: f64) -> f64 {
    if tt < HIT || tt > SHUT {
        return 1.0;
    }
    let dd = DMAX * (1.0 - frac((tt - HIT) / 0.6 + s.ph));
    1.0 + 0.9 * js::exp(-js::pow((d - dd) / 12.0, 2.0))
}

impl Pillar {
    // light of all the shafts at a point (for motes)
    fn light_at(&self, x: f64, y: f64) -> f64 {
        let t = self.t;
        let dy = PY - y;
        if dy <= 0.0 {
            return 0.0;
        }
        let mut i = 0.0;
        for s in &self.shafts {
            let a = angle(s, t);
            let d = dy / js::cos(a);
            let xc = js::tan(a) * dy;
            let hw = width(s, d, t) / 2.0 / js::cos(a);
            if d < lift_d(t) || d < front_d(s, t) {
                continue;
            }
            let v = (x - xc) / hw;
            if v.abs() < 1.0 {
                i += (1.0 - v * v) * s.b;
            }
        }
        i * fade(t)
    }

    fn fan(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        let k = fade(t);
        if k <= 0.0 {
            return;
        }
        let lift = lift_d(t);
        // JS Float32Array / Uint8Array scratch rows
        let mut row = [0f32; 192];
        let mut core = [0u8; 192];
        let mut y = TOP.ceil();
        while y < PY {
            let dy = PY - (y + 0.5);
            row.fill(0.0);
            core.fill(0);
            let mut any = false;
            for s in &self.shafts {
                let a = angle(s, t);
                let ca = js::cos(a);
                let d = dy / ca;
                if d < lift || d < front_d(s, t) - 6.0 {
                    continue;
                }
                let xc = js::tan(a) * dy;
                let hw = width(s, d, t) / 2.0 / ca;
                let soft = smooth(front_d(s, t) - 6.0, front_d(s, t) + 4.0, d) * smooth(lift, lift + 6.0, d);
                let i0 = s.b * pulse(s, d, t) * soft * k;
                let mut x = (xc - hw).floor();
                while x <= (xc + hw).ceil() {
                    let v = (x + 0.5 - xc) / hw;
                    let i = x + 96.0;
                    if !(i < 0.0 || i >= 192.0 || v.abs() >= 1.0) {
                        let iu = i as usize;
                        row[iu] = (row[iu] as f64 + i0 * js::pow(1.0 - v * v, 1.3)) as f32;
                        any = true;
                    }
                    x += 1.0;
                }
                let ci = js::round(xc - 0.5) + 96.0;
                if (0.0..192.0).contains(&ci) {
                    let cu = ci as usize;
                    let v = js::max(core[cu] as f64, js::min(255.0, i0 * 200.0));
                    // Uint8Array store: ToUint8 (v is in 0..255 here; NaN stores 0)
                    core[cu] = if v.is_nan() { 0 } else { v as u8 };
                }
            }
            if any {
                for i in 0..192 {
                    let iv = row[i] as f64;
                    if iv < 0.02 {
                        continue;
                    }
                    let x = i as f64 - 96.0;
                    p.blend(x, y, c[6], js::min(0.6, iv * 0.38));
                    p.light(x, y, c[4], js::min(0.9, iv * 0.32));
                    if core[i] != 0 {
                        p.dot(x, y, if core[i] > 150 { WHITE } else { c[6] }, js::min(1.0, core[i] as f64 / 180.0));
                    }
                }
            }
            y += 1.0;
        }
        if t > HIT - 0.05 {
            p.glow(0.0, PY - 3.0, 20.0, c[5], 0.5 * k);
        }
    }

    // the sun
    fn sun(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        let r = self.sun * ease::out_back_s(seg(t, 0.02, 0.45), 1.8) * (1.0 - ease::in_back_s(seg(t, SHUT, LIFT + 0.1), 1.5));
        if r > 0.5 {
            let spin = t * 0.6;
            p.glow(0.0, SUN, js::min(32.0, r * 3.0), c[4], 0.5);
            p.glow(0.0, SUN, r * 1.4, WHITE, 0.35);
            p.circle(0.0, SUN, r * 0.45, WHITE, 1.0);
            oval(p, 0.0, SUN, r * 0.62, r * 0.62, c[6], 1.0, None);
            oval(p, 0.0, SUN, r, r, |g: f64| if js::sin(g * 6.0 + spin * 4.0) > 0.5 { WHITE } else { c[5] }, 1.0, None);
            for j in 0..16 {
                let g = spin + (j as f64 * TAU) / 16.0;
                let l = if j % 2 != 0 { 3.0 } else { 6.0 };
                p.line(
                    js::cos(g) * (r + 2.0),
                    SUN + js::sin(g) * (r + 2.0),
                    js::cos(g) * (r + 2.0 + l),
                    SUN + js::sin(g) * (r + 2.0 + l),
                    |u: f64| if u < 0.4 { c[6] } else { c[4] },
                    |u: f64| 1.1 - u,
                );
            }
        }
        if t > LIFT && t < LIFT + 0.3 {
            sparkle(p, 0.0, SUN, 10.0 * (1.0 - (t - LIFT) / 0.3), WHITE, c[5], 0.6);
        }
    }

    // the sigil burning on the floor
    fn sigil(&self, p: &mut Painter, back: bool) {
        let (c, t, rx) = (&self.c, self.t, self.rx);
        if t < HIT {
            return;
        }
        let u = seg(t, HIT, HIT + 0.2);
        let heat = 1.0 - smooth(SHUT, SHUT + 0.8, t);
        let out = 1.0 - smooth(SHUT + 0.4, SHUT + 1.0, t);
        if out <= 0.0 {
            return;
        }
        let keep = |g: f64| if back { js::sin(g) < 0.0 } else { js::sin(g) >= 0.0 };
        let burnt = |g: f64| ((((g - PI / 2.0 + PI) % TAU) + TAU) % TAU - PI).abs() <= u * PI + 0.01;
        let col = |g: f64, hot: bool| -> u32 {
            if !burnt(g) {
                return 0;
            }
            let flick = rand!(js::round(g * 40.0), (t * 20.0).floor()) < 0.18;
            if t < HIT + 0.08 || (flick && heat > 0.4) {
                WHITE
            } else if heat > 0.6 {
                if hot {
                    c[6]
                } else {
                    c[5]
                }
            } else if heat > 0.3 {
                c[4]
            } else if heat > 0.1 {
                c[3]
            } else {
                c[2]
            }
        };
        let kb = |g: f64| keep(g) && burnt(g);
        oval(p, 0.0, 0.0, rx, rx * SY, |g: f64| col(g, true), out, Some(&kb));
        oval(p, 0.0, 0.0, rx * 0.72, rx * 0.72 * SY, |g: f64| col(g, false), out, Some(&kb));
        // marks between the rings, turning slowly
        for j in 0..12 {
            let g = t * 0.35 + (j as f64 * TAU) / 12.0;
            if !keep(g) || !burnt(g) {
                continue;
            }
            let cc = col(g, j % 2 == 0);
            let r0 = rx * 0.78;
            let r1 = rx * if j % 3 == 0 { 0.95 } else { 0.88 };
            if cc != 0 {
                p.line(js::cos(g) * r0, js::sin(g) * r0 * SY, js::cos(g) * r1, js::sin(g) * r1 * SY, cc, out);
            }
        }
        if !back {
            for i in -2..=2 {
                let fi = i as f64;
                p.glow(fi * rx * 0.45, -2.0, 16.0, c[4], (0.34 - fi.abs() * 0.05) * out * (0.5 + 0.5 * heat));
            }
            p.glow(0.0, -1.0, 10.0, WHITE, 0.3 * heat * out);
        }
    }
}

impl Sim for Pillar {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (c, r, t) = (&self.c, &self.r, self.t);
        // light gathers to the sun as it opens
        if t < OPEN + 0.1 && r.chance(0.5) {
            let a = r.range(0.0, TAU);
            let d = r.range(22.0, 34.0);
            let x = js::cos(a) * d;
            let y = SUN + js::sin(a) * d;
            let tt = r.range(0.18, 0.28);
            let v = ((d - 10.0) * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, x, y, (-x / d) * v, ((SUN - y) / d) * v, tt, col, 1.0, 0.0, 0);
        }
        if !self.hit && t >= HIT {
            self.hit = true;
            self.lights.add(0.0, -30.0, 64.0, c[5], 0.85, 0.5);
            self.lights.add(0.0, -6.0, 30.0, WHITE, 0.8, 0.12);
            for _ in 0..self.sparks {
                let a = -PI / 2.0 + r.range(-1.2, 1.2);
                let sp = r.range(70.0, 190.0);
                let x = r.range(-3.0, 3.0);
                let life = r.range(0.25, 0.6);
                self.ps.spawn(P::SPARK, x, -2.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // while it holds
        if t > HIT && t < SHUT + 0.1 && r.chance(0.35) {
            let g = r.range(0.0, TAU);
            let rr = self.rx * if r.chance(0.5) { 1.0 } else { 0.72 };
            let vx = r.range(-6.0, 6.0);
            let vy = -r.range(12.0, 30.0);
            let life = r.range(0.5, 0.8);
            self.ps.spawn(P::EMBER, js::cos(g) * rr, js::sin(g) * rr * SY - 1.0, vx, vy, life, c[5], 1.0, 0.0, if js::sin(g) < 0.0 { 4 } else { 0 });
        }
        if t > HIT && t < FOLD && r.chance(0.05) {
            let x = r.range(-1.0, 1.0) * 40.0;
            let y = -r.range(20.0, 160.0);
            let vy = r.range(2.0, 8.0);
            let life = r.range(0.3, 0.6);
            let col = if r.chance(0.5) { WHITE } else { c[6] };
            let size = r.range(0.8, 1.8);
            self.ps.spawn(P::STAR, x, y, 0.0, vy, life, col, size, 0.0, 0);
        }
        // the fan snaps shut on the mark
        if !self.shut && t >= SHUT {
            self.shut = true;
            self.lights.add(0.0, -60.0, 70.0, c[5], 0.7, 0.35);
            for _ in 0..12 {
                let x = r.range(-4.0, 4.0);
                let y = -r.range(10.0, 170.0);
                let vx = r.range(-25.0, 25.0);
                let vy = r.range(-10.0, 10.0);
                let life = r.range(0.4, 0.8);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.8, 2.0);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
        }
        if !self.glinted && t >= LIFT {
            self.glinted = true;
            self.lights.add(0.0, SUN, 40.0, WHITE, 0.6, 0.2);
        }
        self.ps.update(dt);
        self.feathers.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.on(Layer::Base);
        self.fan(p);
        p.on(Layer::Back);
        self.sigil(p, true);
        p.on(Layer::Base);
        self.feathers.draw(p, &self.wing, Some(Pass::Back));
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.on(Layer::Back);
        self.sigil(p, false);
        let (c, t) = (&self.c, self.t);
        // dust motes drifting down, lit only where a shaft catches them
        p.on(Layer::Front);
        for m in &self.motes {
            let y = TOP + ((((m.y * DMAX + t * m.v) % DMAX) + DMAX) % DMAX);
            let x = m.x + js::sin(t * m.f + m.ph) * m.amp;
            let i = self.light_at(x, y);
            if i < 0.2 {
                continue;
            }
            p.dot(x, y, if i > 0.7 { WHITE } else { c[6] }, js::min(1.0, i * 1.3));
            p.light(x, y, c[5], 0.4 * js::min(1.0, i));
        }
        p.on(Layer::Base);
        self.sun(p);
        if t > HIT - 0.02 && t < HIT + 0.25 {
            sparkle(p, 0.0, PY - 2.0, 12.0 * (1.0 - (t - HIT) / 0.25), WHITE, c[5], 0.7);
        }
        if t > SHUT && t < SHUT + 0.2 {
            sparkle(p, 0.0, PY - 2.0, 8.0 * (1.0 - (t - SHUT) / 0.2), WHITE, c[5], 0.5);
        }
        self.feathers.draw(p, &self.wing, Some(Pass::Front));
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
