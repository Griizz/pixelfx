// The pale ghost of the body and the motes it sheds follow Sprite Fusion's open-source movement and heal
// (https://www.spritefusion.com/pixel-art-vfx/movement), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{body_of, rim_of, Body, RimPx};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Soul rise",
        desc: "The body's outline flares and dims, then a pale glowing copy of it lifts out, stretching as its legs melt into a rippling wisp, shedding motes until it thins into light.",
        tags: &["spawn", "death", "soul", "ghost", "spirit", "rise", "light", "one-shot"],
        size: [96.0, 140.0],
        origin: [48.0, 126.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#101a33", "#1f3563", "#35609e", "#5c96d4", "#94c8f0", "#d2f0ff", "#ffffff"],
            "height": 50,
            "tail": 10,
            "swing": 2.2,
            "motes": 1,
            "flare": 10,
            "reach": 26,
            "seed": 27
        }"##,
        controls: &[
            Control { key: "height", label: "Rise height", group: "Soul", help: "How far the soul lifts, in pixels.", kind: ControlKind::Num { min: 10.0, max: 70.0, step: 1.0 } },
            Control { key: "tail", label: "Wisp tail", group: "Soul", help: "Length of the rippling wisp the legs melt into.", kind: ControlKind::Num { min: 0.0, max: 20.0, step: 1.0 } },
            Control { key: "swing", label: "Sway", group: "Soul", help: "How far the soul sways side to side.", kind: ControlKind::Num { min: 0.0, max: 5.0, step: 0.1 } },
            Control { key: "motes", label: "Mote density", group: "Motes", help: "How many motes it sheds on the way up.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control { key: "flare", label: "Release stars", group: "Motes", help: "Stars thrown off the outline as the soul leaves.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "reach", label: "Ring size", group: "Ring", help: "How wide the release ring grows, in pixels.", kind: ControlKind::Num { min: 10.0, max: 40.0, step: 1.0 } },
            Control { key: "palette", label: "Soul colours", group: "Colour", help: "Soul ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let slump = pose! { crouch: 8, lean: 6, hy: 2, fx: 7, fy: -9, bx: 11, by: -9, ffx: 9, fbx: -8 };
    Act {
        on_body: true,
        follow: Some(0.0),
        poses: Some(vec![
            key(-0.2, READY.clone()),
            key(0.3, pose! { turn: 1, crouch: 2, hy: -1, fx: -10, fy: -24, bx: 11, by: -24, ffx: -3, fbx: 4 }),
            key(0.7, pose! { turn: 0.7, crouch: 4, lean: 3, hy: 1, fx: 2, fy: -14, bx: 8, by: -14, ffx: 4, fbx: -3 }),
            key(1.1, slump.clone()),
            key(2.7, slump.clone()),
            key(3.2, pose! { ..slump, crouch: 7 }),
        ]),
        dust: vec![Dust { t: 1.1, x: 0.0, n: Some(5.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

pub fn actor_alpha(_t: f64, _o: &Opts) -> f64 {
    1.0
}

const LEAVE: f64 = 0.35;
const TOP: f64 = 2.05;
const GONE: f64 = 2.55;

struct Soul {
    c: Vec<u32>,
    r: Rng,
    height: f64,
    body: Body,
    rim: Vec<RimPx>,
    waist: f64,
    tone_at: Vec<i8>,
    shadow: u32,
    ps: Particles,
    lights: Lights,
    t: f64,
    left: bool,
    tail: f64,
    swing: f64,
    motes: f64,
    flare: usize,
    reach: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let body = body_of(o.actor().unwrap(), &c);
    let rim = rim_of(&body);
    let (w, hh) = (body.w, body.h);
    let waist = js::round(hh * 0.6);
    let mut tone_at = vec![-1i8; (w * hh) as usize];
    for b in &body.list {
        let tone = if b.edge { 6.0 } else { 3.0 + js::min(2.0, (luma(b.c) * 3.6).floor()) };
        tone_at[(b.my * w + b.mx) as usize] = tone as i8;
    }
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[5], c[4], c[3]]), ..Default::default() });
    Box::new(Soul { c, r, height: o.num("height"), body, rim, waist, tone_at, shadow: hex("#0c0f1e"), ps, lights: Lights::new(), t: 0.0, left: false, tail: o.num("tail"), swing: o.num("swing"), motes: o.num("motes"), flare: o.num("flare") as usize, reach: o.num("reach") })
}

impl Soul {
    fn lift(&self) -> f64 {
        self.height * ease::in_out_sine(clamp01((self.t - LEAVE) / (TOP - LEAVE)))
    }
    fn stretch(&self) -> f64 {
        1.0 + 0.22 * ease::in_out_sine(clamp01((self.t - LEAVE) / (TOP - LEAVE)))
    }
    fn sway(&self, row: f64) -> f64 {
        js::sin(self.t * 3.0 - row * 0.12) * self.swing * smooth(LEAVE, LEAVE + 0.5, self.t)
    }
    fn melt(&self) -> f64 {
        smooth(LEAVE + 0.1, LEAVE + 0.9, self.t)
    }
    fn thin(&self) -> f64 {
        smooth(TOP - 0.25, GONE, self.t)
    }
    fn ring(&self, p: &mut Painter, near: bool) {
        let k = (self.t - LEAVE) / 0.5;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.0, 6.0 + self.reach * ease::out_cubic(k), 0.18, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &self.c, |g| (js::sin(g) >= 0.0) == near, k < 0.12);
        }
    }
}

impl Sim for Soul {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r) = (&self.c, &self.r);
        if !self.left && t >= LEAVE {
            self.left = true;
            self.lights.add(0.0, -20.0, 50.0, c[4], 0.85, 0.55);
            self.lights.add(0.0, -20.0, 24.0, WHITE, 0.8, 0.12);
            for _ in 0..self.flare {
                let q = self.rim[r.pick_index(self.rim.len())];
                self.ps.spawn(P::STAR, q.x, q.y, r.range(-20.0, 20.0), -r.range(20.0, 60.0), r.range(0.4, 0.8), r.pick(&[WHITE, c[5]]), r.range(0.8, 1.8), 0.0, 0);
            }
        }
        if t > LEAVE && t < GONE {
            let s = self.stretch();
            let y0 = self.body.y * s - self.lift();
            let th = self.thin();
            let hh = self.body.h;
            let n = if th > 0.0 { 3 } else { 1 };
            for _ in 0..n {
                if !r.chance(js::min(1.0, (if th > 0.0 { 0.9 } else { 0.5 }) * self.motes)) {
                    continue;
                }
                let q = self.rim[r.pick_index(self.rim.len())];
                let row = q.my;
                if row / hh < 1.0 - th * 1.1 - 0.05 && th > 0.0 {
                    continue;
                }
                let x = q.x * (1.0 - 0.12 * (s - 1.0) * 4.0) + self.sway(row);
                let y = y0 + q.my * s;
                let life = js::min_n(&[r.range(0.5, 1.1), DUR - 0.1 - t, (y + 120.0) / 60.0]);
                if life > 0.1 {
                    let k = if r.chance(0.7) { P::MOTE } else { P::STAR };
                    self.ps.spawn(k, x, y, r.range(-12.0, 12.0), -r.range(25.0, 60.0), life, r.pick(&[WHITE, c[5], c[5], c[4]]), r.range(0.5, 1.0), 0.0, 0);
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
        let t = self.t;
        let k = smooth(0.0, LEAVE, t) * (1.0 - smooth(LEAVE + 0.4, TOP, t));
        if k > 0.0 {
            p.glow(0.0, -1.0, 26.0, self.c[4], 0.3 * k);
        }
        self.ring(p, false);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        if t < LEAVE + 0.3 {
            let k = if t < LEAVE { t / LEAVE } else { 1.0 - (t - LEAVE) / 0.3 };
            for q in &self.rim {
                if rand!(q.mx, q.my, (t * 30.0).floor()) < 0.25 + 0.7 * k {
                    p.px(q.x, q.y, if k > 0.7 { WHITE } else { c[5] });
                }
            }
            p.glow(0.0, -19.0, 26.0, c[4], 0.45 * k);
        }
        let dim = smooth(LEAVE, LEAVE + 0.6, t) * (1.0 - smooth(GONE, DUR - 0.1, t));
        if dim > 0.0 {
            for b in &self.body.list {
                p.blend(b.x, b.y, self.shadow, 0.45 * dim);
            }
        }
        self.ring(p, true);
        if t < LEAVE || t > GONE + 0.1 {
            self.ps.draw(p, None);
            self.lights.draw(p);
            return;
        }
        let s = self.stretch();
        let l = self.lift();
        let m = self.melt();
        let th = self.thin();
        let (bw, hh, bx) = (self.body.w, self.body.h, self.body.x);
        let top = self.body.y * s - l;
        let sx = 1.0 - 0.12 * (s - 1.0) * 4.0;
        let tail = js::round(self.tail * m);
        let y1 = top + (hh + tail) * s;
        let fade_in = clamp01((t - LEAVE) / 0.15);
        let waist = self.waist;
        let mut y = top.floor();
        while y <= y1.ceil() {
            let my = ((y + 0.5 - top) / s).floor();
            if my < 0.0 {
                y += 1.0;
                continue;
            }
            let k = if my >= waist { (my - waist + 1.0) / (hh - waist + tail) } else { 0.0 };
            let narrow = 1.0 - k * m * 0.95;
            if narrow <= 0.05 {
                y += 1.0;
                continue;
            }
            let cx = self.sway(my) + js::sin(my * 0.7 - t * 8.0) * 2.0 * k * m;
            let a = (if my >= waist { 1.0 - k * 0.45 } else { 1.0 }) * fade_in;
            let mut x = (cx - bw / 2.0 - 4.0).floor();
            while x <= (cx + bw / 2.0 + 4.0).ceil() {
                let mx = ((x + 0.5 - cx) / (sx * narrow) - bx).floor();
                if th > 0.0 && my / (hh + tail) > 1.0 - th * 1.25 + 0.25 * rand!(mx, my, 5) - 0.1 {
                    x += 1.0;
                    continue;
                }
                let ti;
                if my < hh {
                    if mx < 0.0 || mx >= bw {
                        x += 1.0;
                        continue;
                    }
                    ti = self.tone_at[(my * bw + mx) as usize];
                    if ti < 0 {
                        x += 1.0;
                        continue;
                    }
                } else {
                    let w = (1.0 - (my - hh) / js::max(1.0, tail)) * 3.2 * m;
                    let d = (x + 0.5 - cx).abs();
                    if d > w {
                        x += 1.0;
                        continue;
                    }
                    ti = if d > w - 1.0 { 5 } else { 4 };
                }
                if t < LEAVE + 0.07 {
                    p.px(x, y, if ti >= 6 { c[5] } else { WHITE });
                } else if ti >= 5 {
                    p.dot(x, y, if ti >= 6 { WHITE } else { c[5] }, js::min(1.0, a * 1.3));
                } else {
                    p.blend(x, y, c[ti as usize], a * 0.7);
                }
                x += 1.0;
            }
            y += 1.0;
        }
        let cy = top + hh * s * 0.45;
        p.glow(self.sway(10.0), cy, 30.0, c[4], 0.42 * fade_in * (1.0 - th));
        p.glow(self.sway(10.0), cy - 6.0, 14.0, c[5], 0.3 * fade_in * (1.0 - th));
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
