// The pale ghost of the body and the motes it sheds follow Sprite Fusion's open-source movement and heal
// (https://www.spritefusion.com/pixel-art-vfx/movement), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{body_of, rim_of, Body, RimPx};
use pixelfx::core::bounds::{cell_box, ellipse_reach, glow_reach, halo_reach, mote, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Soul rise",
        desc: "The body's outline flares and dims, then a pale glowing copy of it lifts out, stretching as its legs melt into a rippling wisp, shedding motes until it thins into light.",
        tags: &["spawn", "death", "soul", "ghost", "spirit", "rise", "light", "one-shot"],
        canvas: reach!(extent),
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
            "soul_glow": 1,
            "motes_glow": 1,
            "ring_glow": 1,
            "seed": 27
        }"##,
        controls: &[
            Control { key: "height", label: "Rise height", group: "Soul", help: "How far the soul lifts, in pixels.", kind: ControlKind::Num { min: 10.0, max: 70.0, step: 1.0 } },
            Control { key: "tail", label: "Wisp tail", group: "Soul", help: "Length of the rippling wisp the legs melt into.", kind: ControlKind::Num { min: 0.0, max: 20.0, step: 1.0 } },
            Control { key: "swing", label: "Sway", group: "Soul", help: "How far the soul sways side to side.", kind: ControlKind::Num { min: 0.0, max: 5.0, step: 0.1 } },
            Control::glow("soul_glow", "Soul"),
            Control { key: "motes", label: "Mote density", group: "Motes", help: "How many motes it sheds on the way up.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control { key: "flare", label: "Release stars", group: "Motes", help: "Stars thrown off the outline as the soul leaves.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("motes_glow", "Motes"),
            Control { key: "reach", label: "Ring size", group: "Ring", help: "How wide the release ring grows, in pixels.", kind: ControlKind::Num { min: 10.0, max: 40.0, step: 1.0 } },
            Control::glow("ring_glow", "Ring"),
            Control { key: "palette", label: "Soul colours", group: "Colour", help: "Soul ramp, dark to light.", kind: ControlKind::Palette },
        ],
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

// what reaches: the ghost (the body stretched and lifted, a tail below, swaying, its rim a cell wider), the release
// ring, the stars off the rim, and the motes shed on the way up
// the pixels one block of the halo's cells can hold: the ghost (a share of the body), the ring, a star's cross
const STRETCH: f64 = 0.22;
const RING_BASE: f64 = 6.0;
const RING_FLAT: f64 = 0.18;
const GHOST_PX: f64 = 0.5;
const RING_PX: f64 = 40.0;
const STAR_PX: f64 = 9.0;
const BACK_GLOW: (f64, f64) = (26.0, 0.3);
const FLARE_VX: f64 = 20.0;
const FLARE_UP: [f64; 2] = [20.0, 60.0];
const FLARE_LIFE: f64 = 0.8;
const FLARE_SIZE: f64 = 1.8;
const MOTE_VX: f64 = 12.0;
const MOTE_UP: [f64; 2] = [25.0, 60.0];
const MOTE_LIFE: f64 = 1.1;
const MOTE_SIZE: f64 = 1.0;
const MOTE_CEIL: f64 = 120.0;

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
    glow: [f64; 3],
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
    let glow = [o.num("soul_glow"), o.num("motes_glow"), o.num("ring_glow")];
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[5], c[4], c[3]]), ..Default::default() });
    for k in [P::MOTE, P::STAR] {
        ps.glow[k as usize] = glow[1];
    }
    Box::new(Soul { c, r, height: o.num("height"), body, rim, waist, tone_at, shadow: hex("#0c0f1e"), ps, glow, t: 0.0, left: false, tail: o.num("tail"), swing: o.num("swing"), motes: o.num("motes"), flare: o.num("flare") as usize, reach: o.num("reach") })
}

// the ghost is the body stretched and lifted together (`rise` of a height in the body: the least and greatest it gets
// to, both at an end of the climb), swaying a little and with the tail below; the motes it sheds start on it and are
// not made to rise past `MOTE_CEIL` (their life is cut to that)
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (height, tail, swing) = (o.num("height"), o.num("tail"), o.num("swing"));
    let rise = |v: f64| {
        let up = v * (1.0 + STRETCH) - height;
        [js::min(v, up), js::max(v, up)]
    };
    let sway = [a.x - swing, a.x + a.w + swing];
    let (soul_k, motes_k, ring_k) = (o.num("soul_glow"), o.num("motes_glow"), o.num("ring_glow"));
    let ghost = cell_box(sway[0] - 2.0, rise(a.y)[0], sway[1] + 2.0, rise(a.y + a.h + tail)[1]).grow(1.0);
    let ring = RING_BASE + o.num("reach");
    let rings = ellipse_reach(0.0, 0.0, ring, ring * RING_FLAT);
    let mut e = ghost.union(rings).union(glow_reach(0.0, -1.0, BACK_GLOW.0, BACK_GLOW.1 * soul_k));
    // the ghost, the ring, the stars and the motes light the scene
    e = e.union(halo_reach(ghost, GHOST_PX * a.w * a.h, soul_k)).union(halo_reach(rings, RING_PX, ring_k));
    if o.num("flare") > 0.0 {
        let f = Fly::over([a.x, a.x + a.w], [a.y, a.y + a.h], [-FLARE_VX, FLARE_VX], [-FLARE_UP[1], -FLARE_UP[0]], FLARE_LIFE);
        let part = twinkle(&f, FLARE_SIZE);
        e = e.union(part).union(halo_reach(part, STAR_PX * o.num("flare"), motes_k));
    }
    if o.num("motes") > 0.0 {
        let (top, low) = (rise(a.y)[0], rise(a.y + a.h)[1]);
        let f = Fly::over(sway, [top, low], [-MOTE_VX, MOTE_VX], [-MOTE_UP[1], -MOTE_UP[0]], MOTE_LIFE);
        let mut m = mote(&f, MOTE_SIZE).union(twinkle(&f, MOTE_SIZE));
        m.t = js::min(m.t, MOTE_CEIL + 2.5 * MOTE_LIFE * MOTE_LIFE + 7.0);
        e = e.union(m).union(halo_reach(m, STAR_PX * 2.0, motes_k));
    }
    e
}

impl Soul {
    fn lift(&self) -> f64 {
        self.height * ease::in_out_sine(clamp01((self.t - LEAVE) / (TOP - LEAVE)))
    }
    fn stretch(&self) -> f64 {
        1.0 + STRETCH * ease::in_out_sine(clamp01((self.t - LEAVE) / (TOP - LEAVE)))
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
            p.glowing(self.glow[2], |p| band(p, 0.0, 0.0, RING_BASE + self.reach * ease::out_cubic(k), RING_FLAT, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &self.c, |g| (js::sin(g) >= 0.0) == near, k < 0.12));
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
            for _ in 0..self.flare {
                let q = self.rim[r.pick_index(self.rim.len())];
                self.ps.spawn(P::STAR, q.x, q.y, r.range(-FLARE_VX, FLARE_VX), -r.range(FLARE_UP[0], FLARE_UP[1]), r.range(0.4, FLARE_LIFE), r.pick(&[WHITE, c[5]]), r.range(0.8, FLARE_SIZE), 0.0, 0);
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
                let life = js::min_n(&[r.range(0.5, MOTE_LIFE), DUR - 0.1 - t, (y + MOTE_CEIL) / MOTE_UP[1]]);
                if life > 0.1 {
                    let k = if r.chance(0.7) { P::MOTE } else { P::STAR };
                    self.ps.spawn(k, x, y, r.range(-MOTE_VX, MOTE_VX), -r.range(MOTE_UP[0], MOTE_UP[1]), life, r.pick(&[WHITE, c[5], c[5], c[4]]), r.range(0.5, MOTE_SIZE), 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let k = smooth(0.0, LEAVE, t) * (1.0 - smooth(LEAVE + 0.4, TOP, t));
        if k > 0.0 {
            p.glow(0.0, -1.0, BACK_GLOW.0, self.c[4], BACK_GLOW.1 * k * self.glow[0]);
        }
        self.ring(p, false);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        if t < LEAVE + 0.3 {
            let k = if t < LEAVE { t / LEAVE } else { 1.0 - (t - LEAVE) / 0.3 };
            p.glowing(self.glow[0] * k, |p| {
                for q in &self.rim {
                    if rand!(q.mx, q.my, (t * 30.0).floor()) < 0.25 + 0.7 * k {
                        p.px(q.x, q.y, if k > 0.7 { WHITE } else { c[5] });
                    }
                }
            });
        }
        let dim = smooth(LEAVE, LEAVE + 0.6, t) * (1.0 - smooth(GONE, DUR - 0.1, t));
        if dim > 0.0 {
            for b in &self.body.list {
                p.blend(b.x, b.y, self.shadow, 0.45 * dim);
            }
        }
        self.ring(p, true);
        if t < LEAVE || t > GONE + 0.1 {
            p.glowing(1.0, |p| self.ps.draw(p, None));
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
        // the ghost throws light, fading in and thinning away with it
        p.glowing(self.glow[0], |p| {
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
        });
        p.glowing(1.0, |p| self.ps.draw(p, None));
    }
}
