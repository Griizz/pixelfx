use super::lib_::{oval, plus};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Healing ring",
        desc: "A seed of green light sinks into the floor and a soft ring rolls out from it; the floor glows where it passes and plus signs sprout and float up.",
        tags: &["holy", "heal", "aoe", "ring", "plus", "ground", "one-shot"],
        size: [256.0, 136.0],
        origin: [128.0, 104.0],
        duration: 2.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: GREEN
        options: r##"{ "palette": ["#0e2a24", "#14472f", "#1d6e3a", "#2f9a45", "#5cc654", "#a0e46c", "#dcffb4", "#ffffff"], "reach": 104, "roll": 1, "ring_width": 7, "ring_lights": 14, "floor_glow": 0.32, "plus": 26, "plus_size": 1, "rise": 1, "burst_stars": 16, "seed": 6 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        controls: &[
            Control { key: "reach", label: "Ring reach", group: "Ring", help: "How far the ring rolls out.", kind: ControlKind::Num { min: 40.0, max: 120.0, step: 1.0 } },
            Control { key: "roll", label: "Roll time", group: "Ring", help: "Seconds the ring takes to roll out.", kind: ControlKind::Num { min: 0.6, max: 1.2, step: 0.05 } },
            Control { key: "ring_width", label: "Ring width", group: "Ring", help: "Thickness of the rolling ring.", kind: ControlKind::Num { min: 2.0, max: 12.0, step: 0.5 } },
            Control { key: "ring_lights", label: "Ring lights", group: "Ring", help: "Little lights riding round with the ring.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "floor_glow", label: "Floor glow", group: "Ring", help: "How brightly the floor glows where the ring has passed.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.02 } },
            Control { key: "plus", label: "Plus signs", group: "Plus signs", help: "Plus signs that sprout and float up.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "plus_size", label: "Plus size", group: "Plus signs", help: "How big the plus signs are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "rise", label: "Rise height", group: "Plus signs", help: "How high the plus signs float.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "burst_stars", label: "Seed stars", group: "Seed", help: "Stars thrown up as the seed lets go.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SY: f64 = 0.2;
const SEED: f64 = 0.3;

struct Site {
    x: f64,
    z: f64,
    t0: f64,
    rise: f64,
    life: f64,
    sway: f64,
    l: f64,
    thick: f64,
    popped: bool,
}
struct Rider {
    a: f64,
    w: f64,
}

struct HealAoe {
    c: Vec<u32>,
    reach: f64,
    r: Rng,
    ps: Particles,
    lights: Lights,
    sites: Vec<Site>,
    riders: Vec<Rider>,
    t: f64,
    released: bool,
    roll: f64,
    ring_w: f64,
    floor_glow: f64,
    plus_size: f64,
    burst: usize,
}

fn passed(d: f64, reach: f64, roll: f64) -> f64 {
    SEED + roll * (1.0 - js::cbrt(1.0 - js::min(0.999, d / reach)))
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let reach = o.num("reach");
    let roll = o.num("roll");
    let rise_k = o.num("rise");
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), ..Default::default() });
    let lights = Lights::new();
    // where plus signs sprout
    let sites = (0..o.num("plus") as usize)
        .map(|i| {
            let a = r.range(0.0, TAU);
            let d = reach * r.range(0.04, 0.92).sqrt();
            let big = i % 5 < 2;
            let t0 = passed(d, reach, roll) + r.range(0.0, 0.06);
            let rise = r.range(18.0, 34.0) * rise_k;
            let life = r.range(0.9, 1.3);
            let sway = r.range(0.0, TAU);
            Site {
                x: js::cos(a) * d,
                z: js::sin(a) * d,
                t0,
                rise,
                life,
                sway,
                l: if big {
                    3.0 + if i % 5 == 0 { 1.0 } else { 0.0 }
                } else if i % 5 == 2 {
                    1.0
                } else {
                    2.0
                },
                thick: if big { 3.0 } else { 1.0 },
                popped: false,
            }
        })
        .collect();
    // the rolling ring carries little lights round with it
    let n_riders = o.num("ring_lights") as usize;
    let riders = (0..n_riders)
        .map(|i| {
            let a = (i as f64 / n_riders as f64) * TAU + r.range(-0.2, 0.2);
            Rider { a, w: r.range(0.6, 1.1) * if i % 2 != 0 { 1.0 } else { -1.0 } }
        })
        .collect();
    Box::new(HealAoe { c, reach, r, ps, lights, sites, riders, t: 0.0, released: false, roll, ring_w: o.num("ring_width"), floor_glow: o.num("floor_glow"), plus_size: o.num("plus_size"), burst: o.num("burst_stars") as usize })
}

impl HealAoe {
    fn front(&self, tt: f64) -> f64 {
        if tt < SEED {
            0.0
        } else {
            self.reach * ease::out_cubic(seg(tt, SEED, SEED + self.roll))
        }
    }

    fn wash(&self, p: &mut Painter) {
        let (c, t, reach) = (&self.c, self.t, self.reach);
        // the floor glows behind the front and fades after it
        let fr = self.front(t);
        if fr < 2.0 || t > 2.6 {
            return;
        }
        p.shade(-fr - 1.0, -fr * SY - 1.0, fr + 1.0, fr * SY + 1.0, |x, y, out| {
            let d = js::hypot(x, y / SY);
            if d > fr {
                return 0;
            }
            let age = t - passed(d, reach, self.roll);
            let k = js::exp(-age / 0.35) * smooth(fr, fr - 6.0, d) * (1.0 - smooth(1.4, 1.9, t));
            if k < 0.04 {
                return 0;
            }
            out.l = c[4];
            out.k = self.floor_glow * k;
            0
        });
    }

    fn ring(&self, p: &mut Painter, back: bool) {
        let (c, t) = (&self.c, self.t);
        if t < SEED {
            return;
        }
        let u = seg(t, SEED, SEED + self.roll + 0.25);
        let fr = self.front(t);
        let k = if u < 0.7 { 1.0 } else { (1.0 - u) / 0.3 };
        if k <= 0.0 {
            return;
        }
        let keep_back = |g: f64| js::sin(g) < 0.0;
        let keep_front = |g: f64| js::sin(g) >= 0.0;
        band(p, 0.0, 0.0, fr, SY, js::max(2.0, self.ring_w * (1.0 - u * 0.7)), k, &c[2..], |g| if back { keep_back(g) } else { keep_front(g) }, t < SEED + 0.08);
        let keep: &dyn Fn(f64) -> bool = if back { &keep_back } else { &keep_front };
        oval(p, 0.0, 0.0, fr + 1.0, (fr + 1.0) * SY, |g: f64| if js::sin(g) > 0.3 { WHITE } else { c[6] }, k * if back { 0.7 } else { 1.0 }, Some(keep));
        // a crest of light blades flickers up along the front as it rolls
        let n = (fr * 0.9).ceil();
        let mut j = 0.0;
        while j < n {
            let g = (j / n) * TAU;
            let near = js::sin(g) >= 0.0;
            if !(near == back || rand!(j, (t * 20.0).floor()) > 0.45) {
                let x = js::cos(g) * fr;
                let y = js::sin(g) * fr * SY;
                let h = (1.0 + rand!(j, 7) * 4.0) * k * if near { 1.0 } else { 0.6 };
                let mut i = 1.0;
                while i <= h {
                    p.dot(x, y - i, if i > h - 1.0 { WHITE } else { c[6] }, k * (1.2 - i / (h + 1.0)));
                    i += 1.0;
                }
            }
            j += 1.0;
        }
        // lights riding round the ring as it rolls
        for rd in &self.riders {
            let g = rd.a + rd.w * (t - SEED) * 2.2;
            let near = js::sin(g) >= 0.0;
            if near == back {
                continue;
            }
            let x = js::cos(g) * fr;
            let y = js::sin(g) * fr * SY;
            if near {
                sparkle(p, x, y - 1.0, 2.0 + if js::sin(t * 9.0 + rd.a * 5.0) > 0.3 { 1.0 } else { 0.0 }, WHITE, c[6], 0.35 * k);
            } else {
                p.dot(x, y, c[6], k);
            }
        }
        if !back {
            for i in 0..8 {
                let g = (i as f64 / 8.0) * TAU;
                p.glow(js::cos(g) * fr, js::sin(g) * fr * SY - 2.0, 16.0, c[4], 0.22 * k);
            }
        }
    }

    fn sprouts(&self, p: &mut Painter, back: bool) {
        let (c, t) = (&self.c, self.t);
        for s in &self.sites {
            let a = t - s.t0;
            if a < 0.0 || a > s.life || (s.z < 0.0) != back {
                continue;
            }
            let u = a / s.life;
            let h = s.rise * ease::out_cubic(u);
            let x = s.x + js::sin(a * 4.0 + s.sway) * 1.5 * u;
            let y = s.z * SY - 2.0 - h;
            let pop = ease::out_back_s(clamp01(a / 0.12), 2.6);
            let end = s.life - 0.15;
            let l = js::max(1.0, js::round(s.l * pop * self.plus_size - if back { 1.0 } else { 0.0 }));
            if a < 0.04 {
                sparkle(p, x, y, 3.0, WHITE, c[6], 0.5);
            } else if a < end {
                plus(
                    p,
                    x,
                    y,
                    l,
                    if back && l < 3.0 { 1.0 } else { s.thick },
                    if back { &c[0..7] } else { c },
                    if back { 0.8 } else { 1.0 },
                    !back && js::sin(a * 12.0 + s.sway * 3.0) > 0.8,
                );
            } else {
                let v = (a - end) / 0.15;
                for [dx, dy] in [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]] {
                    p.dot(x + dx * (2.0 + v * 5.0), y + dy * (2.0 + v * 5.0) - v * 2.0, if v < 0.4 { WHITE } else { c[6] }, 1.0 - v);
                }
            }
            // a thread of light still ties it to the floor while it rises
            if u < 0.5 {
                let mut j = 1.0;
                while j < h * (1.0 - u * 2.0) {
                    p.dot(s.x, s.z * SY - 2.0 - h + j + 3.0, c[5], (1.0 - j / h) * (1.0 - u * 2.0) * if back { 0.5 } else { 0.8 });
                    j += 1.5;
                }
            }
            p.glow(x, y, 7.0 + l * 2.0, c[5], (if back { 0.2 } else { 0.34 }) * if a < end { 1.0 } else { 1.0 - (a - end) / 0.15 });
        }
    }
}

impl Sim for HealAoe {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let fr = self.front(self.t);
        let (c, r, t) = (&self.c, &self.r, self.t);
        // the seed gathers
        if t < SEED - 0.04 && r.chance(0.7) {
            let a = r.range(0.0, TAU);
            let d = r.range(24.0, 48.0);
            let x = js::cos(a) * d;
            let y = js::sin(a) * d * SY - r.range(1.0, 8.0);
            let tt = r.range(0.16, 0.24);
            let mut l = js::hypot(x, y + 3.0);
            if l == 0.0 || l.is_nan() {
                l = 1.0;
            }
            let v = (l * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, x, y, (-x / l) * v, ((-3.0 - y) / l) * v, tt, col, 1.0, 0.0, 0);
        }
        if !self.released && t >= SEED {
            self.released = true;
            self.lights.add(0.0, -16.0, 76.0, c[5], 0.85, 0.55);
            self.lights.add(0.0, -6.0, 28.0, WHITE, 0.8, 0.12);
            for _ in 0..10 {
                let x = r.range(-2.0, 2.0);
                let y = -r.range(2.0, 10.0);
                let vx = r.range(-25.0, 25.0);
                let vy = -r.range(80.0, 170.0);
                let life = r.range(0.3, 0.6);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.6, 1.0);
                self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            for _ in 0..self.burst {
                let a = r.range(PI * 1.05, PI * 1.95);
                let sp = r.range(40.0, 120.0);
                let life = r.range(0.4, 0.8);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.6, 2.0);
                self.ps.spawn(P::STAR, 0.0, -3.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
        }
        for s in &mut self.sites {
            if !s.popped && t >= s.t0 {
                s.popped = true;
                // a splash of dew where each one breaks the floor
                for _ in 0..3 {
                    let x = s.x + r.range(-3.0, 3.0);
                    let vx = r.range(-10.0, 10.0);
                    let vy = -r.range(15.0, 40.0);
                    let life = r.range(0.3, 0.6);
                    let col = if r.chance(0.5) { WHITE } else { c[6] };
                    let size = r.range(0.5, 1.2);
                    self.ps.spawn(P::STAR, x, s.z * SY - 1.0, vx, vy, life, col, size, 0.0, if s.z < 0.0 { 4 } else { 0 });
                }
            }
        }
        // dew rising off the glowing floor behind the ring
        if t > SEED + 0.1 && t < 1.9 && r.chance(0.35) {
            let a = r.range(0.0, TAU);
            let d = fr * r.next().sqrt();
            let vx = r.range(-5.0, 5.0);
            let vy = -r.range(10.0, 30.0);
            let life = r.range(0.5, 1.0);
            self.ps.spawn(P::EMBER, js::cos(a) * d, js::sin(a) * d * SY - 1.0, vx, vy, life, c[5], 1.0, 0.0, if js::sin(a) < 0.0 { 4 } else { 0 });
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.wash(p);
        p.on(Layer::Back);
        self.ring(p, true);
        p.on(Layer::Base);
        self.sprouts(p, true);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.ring(p, false);
        let (c, t) = (&self.c, self.t);
        // the seed
        if t < SEED {
            let k = t / SEED;
            sparkle(p, 0.0, -3.0, 2.0 + 4.0 * k * k, WHITE, c[6], 0.3 + 0.4 * k);
            p.glow(0.0, -3.0, 10.0 + 16.0 * k, c[4], 0.5 * k);
        } else if t < SEED + 0.2 {
            flare(p, 0.0, -3.0, 22.0 * js::pow(1.0 - (t - SEED) / 0.2, 1.5), 1.0 - (t - SEED) / 0.2, &c[3..]);
        }
        // as it lets go, a jet of light leaps out of the floor
        let g = seg(t, SEED, SEED + 0.5);
        if g > 0.0 && g < 1.0 {
            let top = -4.0 - 46.0 * ease::out_cubic(js::min(1.0, g * 2.2)) - 10.0 * g;
            let bot = -2.0 - 50.0 * ease::in_quad(seg(g, 0.35, 1.0));
            let w = 1.0 + 2.4 * (1.0 - g);
            if bot - top > 2.0 {
                p.beam(0.0, bot, 0.0, top, w * 2.0, |u: f64, v: f64| if v < 0.45 { WHITE } else if u > 0.8 { c[5] } else { c[6] }, 1.0);
                p.glow_line(0.0, bot, 0.0, top, 12.0, c[5], 0.55 * (1.0 - g));
                sparkle(p, 0.0, top, 4.0 * (1.0 - g) + 1.0, WHITE, c[6], 0.5 * (1.0 - g));
            }
        }
        self.sprouts(p, false);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
