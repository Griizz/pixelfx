use super::lib_::{oval};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Smite",
        desc: "A glint marks the spot, then a bolt of light drops like a hammer: a white flash, a shockwave over the floor, stone chips flying and cracks that glow and cool.",
        tags: &["holy", "smite", "strike", "impact", "light", "ground", "one-shot"],
        size: [224.0, 176.0],
        origin: [112.0, 148.0],
        duration: 2.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: GOLD
        options: r##"{ "palette": ["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"], "stone": "#5a5066", "hammer": 1, "wave": 84, "cracks": 7, "crack_len": 1, "sparks": 60, "chips": 14, "grit": 34, "dust": 9, "smoke": 4, "seed": 9 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "hammer", label: "Hammer width", group: "Hammer", help: "How thick the falling bolt of light is.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "wave", label: "Shockwave reach", group: "Shockwave", help: "How far the shockwave rolls over the floor.", kind: ControlKind::Num { min: 40.0, max: 100.0, step: 1.0 } },
            Control { key: "sparks", label: "Sparks", group: "Shockwave", help: "Sparks thrown up by the impact.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "cracks", label: "Cracks", group: "Cracks", help: "Cracks in the floor.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "crack_len", label: "Crack length", group: "Cracks", help: "How far the cracks run.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "chips", label: "Stone chips", group: "Debris", help: "Large chips of stone that fly out and bounce.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Small grains of stone.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "dust", label: "Dust clouds", group: "Debris", help: "Dust that rolls out along the floor.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "smoke", label: "Crater smoke", group: "Debris", help: "Smoke lifting off the crater.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Colour of the floor stone.", kind: ControlKind::Color },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const TOP: f64 = -148.0;
const SY: f64 = 0.38;
const MARK: f64 = 0.42;
const HIT: f64 = 0.54;
const LEN: f64 = 44.0;

// a chip of stone: lit side, shaded side, outline
fn chip(p: &mut Painter, b: &Bit, st: &[u32; 4]) {
    let outline = hex("#1a1422");
    let r = 0.6 + b.s * 0.7;
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    p.shade(b.x - r - 1.0, b.y - r - 1.0, b.x + r + 1.0, b.y + r + 1.0, |x, y, out| {
        let dx = x - b.x;
        let dy = y - b.y;
        let d = js::hypot(dx * 1.2, dy);
        if d > r + 0.9 {
            return 0;
        }
        let lit = dx * lx + dy * ly;
        out.c = if d > r {
            outline
        } else if lit < -0.3 {
            st[3]
        } else if lit > 0.5 {
            st[1]
        } else {
            st[2]
        };
        out.a = fade;
        0
    });
}

struct Crack {
    pts: Vec<[f64; 2]>,
    fork: Option<Vec<[f64; 2]>>,
    l: f64,
    cool: f64,
}

struct Smite {
    c: Vec<u32>,
    r: Rng,
    st: [u32; 4],
    dust: u32,
    ps: Particles,
    chips: Bits,
    lights: Lights,
    cracks: Vec<Crack>,
    t: f64,
    hit: bool,
    hammer: f64,
    wave: f64,
    sparks: usize,
    chips_n: usize,
    grit: usize,
    dust_n: usize,
    smoke: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let s0 = o.color("stone");
    let st = [scale(s0, 0.5), scale(s0, 0.75), s0, mix(scale(s0, 1.4), WHITE, 0.1)];
    let dust = mix(s0, hex("#8a8094"), 0.4);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[3]]), ..Default::default() });
    let chips = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let lights = Lights::new();
    // cracks across the floor
    let ncr = o.num("cracks") as usize;
    let crack_len = o.num("crack_len");
    let cracks = (0..ncr)
        .map(|i| {
            let a = 0.12 + (i as f64 / (ncr - 1) as f64) * (PI - 0.24) + r.range(-0.12, 0.12);
            let l = r.range(30.0, 54.0) * if js::sin(a).abs() > 0.7 { 0.6 } else { 1.0 } * crack_len;
            let pts: Vec<[f64; 2]> = bolt(&r, 0.0, 0.0, js::cos(a) * l, js::sin(a) * l, 0.28, 4.0).into_iter().map(|[x, z]| [x, z * SY]).collect();
            let fork = if pts.len() > 6 {
                let [mx, my] = pts[(pts.len() as f64 * 0.5).floor() as usize];
                let x1 = mx + js::cos(a + r.sign() * 0.7) * l * 0.35;
                let y1 = my + js::sin(a + r.sign() * 0.7) * l * 0.35 * SY;
                Some(bolt(&r, mx, my, x1, y1, 0.3, 3.0))
            } else {
                None
            };
            Crack { pts, fork, l, cool: r.range(1.6, 2.1) }
        })
        .collect();
    Box::new(Smite { c, r, st, dust, ps, chips, lights, cracks, t: 0.0, hit: false, hammer: o.num("hammer"), wave: o.num("wave"), sparks: o.num("sparks") as usize, chips_n: o.num("chips") as usize, grit: o.num("grit") as usize, dust_n: o.num("dust") as usize, smoke: o.num("smoke") as usize })
}

// the hammer of light: a heavy blunt bolt that falls faster and faster
fn tip_y(tt: f64) -> f64 {
    lerp(TOP - 6.0, 0.0, ease::in_cubic(seg(tt, MARK, HIT)))
}

impl Smite {
    fn hammer(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        if t < MARK || t >= HIT + 0.06 {
            return;
        }
        let y1 = if t >= HIT { 0.0 } else { tip_y(t) };
        let y0 = js::max(TOP + 5.0, y1 - LEN * if t >= HIT { 1.0 - (t - HIT) / 0.06 } else { 1.0 });
        let white = t >= HIT;
        if y1 < TOP + 12.0 {
            return;
        }
        // speed lines above it
        for [dx, k] in [[-5.0, 0.6], [-2.0, 0.9], [2.0, 0.8], [5.0, 0.5]] {
            if y0 > TOP + 2.0 {
                p.line(dx, js::max(TOP, y0 - 70.0), dx, y0, |u: f64| if u > 0.7 { c[6] } else { c[4] }, |u: f64| u * k);
            }
        }
        if y1 - 3.0 > y0 {
            p.beam(0.0, y0, 0.0, y1 - 3.0, 9.0 * self.hammer, |_u: f64, v: f64| if white || v < 0.35 { WHITE } else if v < 0.7 { c[6] } else { c[5] }, 1.0);
        }
        // the head: wider, white hot
        p.beam(0.0, y1 - 6.0, 0.0, y1 - 1.0, 13.0 * self.hammer, |_u: f64, v: f64| if v < 0.6 || white { WHITE } else { c[6] }, 1.0);
        p.glow_line(0.0, y0 + 10.0, 0.0, y1, 16.0, c[5], 0.6);
        p.glow(0.0, y1 - 4.0, js::min(22.0, y1 - TOP - 6.0), WHITE, 0.5);
    }

    fn crack(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        if t < HIT {
            return;
        }
        let grow = ease::out_cubic(seg(t, HIT, HIT + 0.1));
        for ck in &self.cracks {
            let paths: Vec<&Vec<[f64; 2]>> = match &ck.fork {
                Some(f) => vec![&ck.pts, f],
                None => vec![&ck.pts],
            };
            for (pi, path) in paths.into_iter().enumerate() {
                let n = js::max(1.0, js::round((path.len() as f64 - 1.0) * grow)) as usize;
                for i in 0..n {
                    let [x0, y0] = path[i];
                    let [x1, y1] = path[i + 1];
                    let d = js::hypot(x0, y0 / SY) / ck.l;
                    let heat = clamp01(1.0 - (t - HIT) / ck.cool - d * 0.5);
                    if heat <= 0.0 {
                        continue;
                    }
                    let col = if heat > 0.85 {
                        WHITE
                    } else if heat > 0.65 {
                        c[6]
                    } else if heat > 0.45 {
                        c[5]
                    } else if heat > 0.3 {
                        c[4]
                    } else if heat > 0.18 {
                        c[3]
                    } else {
                        c[2]
                    };
                    let a = if heat < 0.12 { heat / 0.12 } else { 1.0 };
                    p.line(x0, y0, x1, y1, col, a);
                    // wide and deep near the heart, a hairline at the tips
                    if d < 0.45 && pi == 0 {
                        p.line(x0, y0 + 1.0, x1, y1 + 1.0, if heat > 0.5 { c[4] } else { c[2] }, a);
                    }
                    if i % 2 == 0 {
                        p.glow(x0, y0, 10.0, c[4], 0.45 * heat);
                    }
                }
            }
        }
        // the crater glows at the heart and cools
        let h = clamp01(1.0 - (t - HIT) / 1.6);
        if h > 0.0 {
            oval(p, 0.0, 0.0, 5.0, 1.6, if h > 0.6 { WHITE } else if h > 0.3 { c[5] } else { c[3] }, js::min(1.0, h * 3.0), None);
            p.glow(0.0, 0.0, 18.0, c[4], 0.45 * h);
        }
    }
}

impl Sim for Smite {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (c, r, t, st, dust) = (&self.c, &self.r, self.t, self.st, self.dust);
        if t < MARK && r.chance(0.25) {
            let x = r.range(-10.0, 10.0);
            let y = -r.range(0.0, 18.0);
            let vy = -r.range(4.0, 12.0);
            let life = r.range(0.2, 0.4);
            let col = if r.chance(0.5) { WHITE } else { c[6] };
            let size = r.range(0.5, 1.2);
            self.ps.spawn(P::STAR, x, y, 0.0, vy, life, col, size, 0.0, 0);
        }
        // sparks shed off the sides of the falling hammer
        if t > MARK && t < HIT && tip_y(t) > TOP + 50.0 && r.chance(0.6) {
            let x = r.sign() * r.range(4.0, 7.0);
            let y = tip_y(t) - r.range(4.0, 30.0);
            let vx = r.range(-20.0, 20.0);
            let vy = -r.range(10.0, 40.0);
            let life = r.range(0.15, 0.3);
            self.ps.spawn(P::MOTE, x, y, vx, vy, life, c[6], 0.7, 0.0, 0);
        }
        if !self.hit && t >= HIT {
            self.hit = true;
            self.lights.add(0.0, -24.0, 92.0, c[5], 1.0, 0.6);
            self.lights.add(0.0, -8.0, 40.0, WHITE, 0.9, 0.12);
            for _ in 0..self.sparks {
                let a = -PI / 2.0 + r.range(-1.25, 1.25);
                let sp = r.range(110.0, 280.0);
                let x = r.range(-3.0, 3.0);
                let life = r.range(0.25, 0.75);
                self.ps.spawn(P::SPARK, x, -2.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..16 {
                let a = -PI / 2.0 + r.range(-1.0, 1.0);
                let sp = r.range(60.0, 160.0);
                let x = r.range(-4.0, 4.0);
                let life = r.range(0.4, 0.9);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.8, 2.4);
                self.ps.spawn(P::STAR, x, -4.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..self.chips_n {
                let a = -PI / 2.0 + r.range(-1.2, 1.2);
                let sp = r.range(90.0, 230.0);
                let x = r.range(-5.0, 5.0);
                let life = r.range(1.2, 1.8);
                let ba = r.range(0.0, TAU);
                let va = r.range(-14.0, 14.0);
                let s = r.int(1.0, 3.0);
                self.chips.add(Bit { kind: B::CHUNK, x, y: -2.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: 1.0, drag: 0.4, bounce: 0.35, life, a: ba, va, s, ..Bit::default() });
            }
            for _ in 0..self.grit {
                let a = -PI / 2.0 + r.range(-1.0, 1.0);
                let sp = r.range(60.0, 220.0);
                let x = r.range(-4.0, 4.0);
                let life = r.range(0.9, 1.5);
                let col = r.pick(&st[1..]);
                let size = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            // dust rolls out along the floor, a little smoke lifts off the crater
            for _ in 0..self.dust_n {
                let s = r.sign();
                let x = s * r.range(2.0, 10.0);
                let y = -r.range(1.0, 4.0);
                let vx = s * r.range(50.0, 130.0);
                let vy = -r.range(2.0, 12.0);
                let life = r.range(0.7, 1.2);
                let col = mix(dust, c[4], 0.18);
                let size = r.range(3.5, 6.0);
                let delay = r.range(0.0, 0.06);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, PF::BIG);
            }
            for _ in 0..self.smoke {
                let x = r.range(-4.0, 4.0);
                let y = -r.range(2.0, 8.0);
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(20.0, 45.0);
                let life = r.range(1.2, 1.8);
                let col = mix(dust, c[5], 0.25);
                let size = r.range(4.0, 6.0);
                let delay = r.range(0.05, 0.3);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, 0);
            }
        }
        // the cracks spit embers while they're hot
        if t > HIT && t < HIT + 1.3 && r.chance(0.5) {
            let ck = &self.cracks[r.pick_index(self.cracks.len())];
            let q = r.pick(&ck.pts);
            if r.chance(0.75) {
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(15.0, 35.0);
                let life = r.range(0.5, 0.9);
                self.ps.spawn(P::EMBER, q[0], q[1] - 1.0, vx, vy, life, c[5], 1.0, 0.0, 0);
            } else {
                let vy = -r.range(4.0, 12.0);
                let life = r.range(0.3, 0.6);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.8, 1.8);
                self.ps.spawn(P::STAR, q[0], q[1] - 2.0, 0.0, vy, life, col, size, 0.0, 0);
            }
        }
        self.chips.update(dt);
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.crack(p);
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
        let (c, t) = (&self.c, self.t);
        let k = seg(t, HIT, HIT + 0.42);
        p.on(Layer::Back);
        if t >= HIT && k < 1.0 {
            band(p, 0.0, 0.0, 6.0 + self.wave * ease::out_cubic(k), SY * 0.8, js::max(1.0, 5.0 * (1.0 - k)), 1.15 - k, &c[3..], |g| js::sin(g) < 0.0, k < 0.12);
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // the mark: a glint on the floor and a ring closing on it
        if t < HIT {
            let u = seg(t, 0.0, MARK);
            let k = smooth(0.0, 0.08, t);
            let spin = t * 3.0;
            let rr = lerp(26.0, 8.0, ease::in_out_cubic(u));
            p.on(Layer::Back);
            oval(p, 0.0, 0.0, rr, rr * SY, |g: f64| if js::sin(g * 4.0 + spin) > 0.0 { WHITE } else { c[5] }, k * (0.65 + 0.35 * js::sin(t * 40.0)), None);
            oval(p, 0.0, 1.0, rr, rr * SY, c[3], k * 0.6, Some(&|g: f64| js::sin(g) > 0.0));
            p.on(Layer::Base);
            let l = (3.0 + 8.0 * ease::out_back_s(clamp01(t / 0.2), 2.0)) * if t > MARK { 1.0 + 0.6 * seg(t, MARK, HIT) } else { 1.0 };
            for i in 0..4 {
                let a = spin * 0.3 + (i as f64 * PI) / 2.0;
                let len = if i % 2 != 0 { l * 0.6 } else { l };
                p.line(0.0, -2.0, js::cos(a) * len, -2.0 + js::sin(a) * len, |v: f64| if v < 0.4 { WHITE } else { c[5] }, |v: f64| 1.2 - v);
            }
            p.px(0.0, -2.0, WHITE);
            p.glow(0.0, -2.0, 14.0 + 10.0 * u, c[5], 0.5 * k);
            p.glow_line(0.0, TOP + 6.0, 0.0, -2.0, 5.0, c[4], 0.12 * u);
        }
        self.hammer(p);
        // the bolt's afterimage
        let ai = seg(t, HIT + 0.04, HIT + 0.55);
        if t > HIT + 0.04 && ai < 1.0 {
            let w = 1.0 + 4.0 * js::pow(1.0 - ai, 2.0);
            p.beam(0.0, TOP + 4.0, 0.0, -4.0, w, |_u: f64, v: f64| if v < 0.5 { WHITE } else { c[5] }, |u: f64, _v: f64| (0.3 + 0.7 * u) * (1.0 - ai * 0.5));
            p.glow_line(0.0, TOP + 16.0, 0.0, -6.0, 10.0, c[5], 0.4 * (1.0 - ai));
        }
        let k = seg(t, HIT, HIT + 0.42);
        if t >= HIT && k < 1.0 {
            band(p, 0.0, 0.0, 6.0 + self.wave * ease::out_cubic(k), SY * 0.8, js::max(1.0, 5.0 * (1.0 - k)), 1.15 - k, &c[3..], |g| js::sin(g) >= 0.0, k < 0.12);
        }
        // the air shock: a dome of light thrown up over the hit
        let d = seg(t, HIT, HIT + 0.28);
        if t >= HIT && d < 1.0 {
            let r = 8.0 + 40.0 * ease::out_cubic(d);
            p.arc(0.0, 0.0, r, js::max(1.0, 3.0 * (1.0 - d)), PI, TAU, |_u: f64, v: f64| if d < 0.2 || v > 0.6 { WHITE } else { c[5] }, 1.1 - d);
            let mut g = PI * 1.1;
            while g < TAU - 0.2 {
                p.glow(js::cos(g) * r, js::sin(g) * r, 8.0, c[5], 0.3 * (1.0 - d));
                g += 0.5;
            }
        }
        // the white hero frame
        if (HIT..HIT + 0.07).contains(&t) {
            p.circle(0.0, -6.0, 16.0, WHITE, 1.0);
            p.circle(0.0, -6.0, 19.0, c[6], 0.6);
        }
        for b in &self.chips.list {
            chip(p, b, &self.st);
        }
        self.ps.draw(p, Some(Pass::Front));
        if (HIT..HIT + 0.25).contains(&t) {
            sparkle(p, 0.0, -8.0, 16.0 * (1.0 - (t - HIT) / 0.25), WHITE, c[5], 0.7);
        }
        self.lights.draw(p);
    }
}
