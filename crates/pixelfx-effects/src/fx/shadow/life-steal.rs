use super::lib_::{ring_fast, Drops};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Life steal",
        desc: "A target on the right is struck and bleeds red orbs; they hang a moment, then whip home as comet streaks and flood the caster crimson.",
        tags: &["shadow", "life-steal", "drain", "blood", "heal", "directional", "magic", "one-shot"],
        size: [184.0, 100.0],
        origin: [36.0, 92.0],
        duration: 2.2,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "palette": ["#14040a", "#3a0a14", "#6a101c", "#a01824", "#d42a30", "#ff5a50", "#ff9a8a", "#ffe6de"], "dark": "#2a1040", "orbs": 7, "orb_size": 1, "spread": 0.4, "burst": 1, "whip": 2600, "tail": 26, "drops": 14, "hit_sparks": 12, "arrive_sparks": 6, "flush": 0.45, "seed": 11 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        controls: &[
            Control { key: "orbs", label: "Blood orbs", group: "Orbs", help: "Orbs bled from the target.", kind: ControlKind::Count { min: 2, max: 12 } },
            Control { key: "orb_size", label: "Orb size", group: "Orbs", help: "How big the orbs are.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control { key: "spread", label: "Fan spread", group: "Orbs", help: "How widely the orbs fan out as they burst.", kind: ControlKind::Num { min: 0.1, max: 0.7, step: 0.02 } },
            Control { key: "burst", label: "Burst speed", group: "Orbs", help: "How fast the orbs burst out.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "whip", label: "Whip speed", group: "Orbs", help: "How hard the orbs whip home to the caster.", kind: ControlKind::Num { min: 1200.0, max: 4500.0, step: 100.0 } },
            Control { key: "tail", label: "Tail length", group: "Orbs", help: "Length of the comet tails.", kind: ControlKind::Count { min: 10, max: 40 } },
            Control { key: "drops", label: "Blood drops", group: "Wound", help: "Drops of blood thrown from the wound.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "hit_sparks", label: "Hit sparks", group: "Wound", help: "Sparks thrown from the wound.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "arrive_sparks", label: "Arrival sparks", group: "Caster", help: "Sparks as each orb lands on the caster.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "flush", label: "Caster flush", group: "Caster", help: "How strongly the caster flushes crimson.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.05 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

// Back holds only the blood drops; with none it goes unused
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("drops") > 0.0 {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Base, Layer::Front, Layer::Light]
    }
}

pub fn act() -> Act {
    let grasp = pose! { ..READY, crouch: 3, lean: 3, fx: 17, fy: -28, bx: -6, by: -21, ffx: 10, fbx: -9 };
    let fed = pose! { turn: 1.15, crouch: 0, lean: -3, hy: -1, fx: -13, fy: -37, bx: 14, by: -37, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        follow: Some(0.0),
        targets: vec![TargetDef { x: Some(104.0) }],
        poses: Some(vec![
            key(-0.46, READY.clone()),
            key(-0.2, pose! { ..READY, crouch: 4, lean: -2, fx: 3, fy: -27, bx: 8, by: -20 }),
            key_how(0.0, grasp.clone(), "snap"),
            key(0.4, grasp.clone()),
            key(0.7, pose! { ..grasp, fx: 13, fy: -26, lean: 1 }),
            key_how(0.8, pose! { ..fed, crouch: 2 }, "snap"),
            key(1.22, fed),
            key(1.7, pose! { turn: 1, crouch: 2, fx: -11, fy: -26, bx: 12, by: -26, ffx: -3, fbx: 4 }),
            key(2.2, READY.clone()),
        ]),
        hits: vec![
            Hit { t: 0.01, stop: Some(0.07), shake: Some(0.12), amp: Some(1.0), push: Some(1.6), straw: Some(12.0), skin: Skin::Is("red"), y: Some(-24.0), ..Hit::DEFAULT },
            Hit { t: 1.6, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

// the target point on the right, the caster's heart
const TX: f64 = 104.0;
const TY: f64 = -24.0;
const HX: f64 = 1.0;
const HY: f64 = -20.0;

struct Orb {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    home: f64,
    trail: Vec<[f64; 2]>,
    done: bool,
    at: f64,
    size: f64,
}
struct Stain {
    x: f64,
    t0: f64,
}
struct Glow {
    x: f64,
    y: f64,
    r: f64,
    c: u32,
    k: f64,
    life: f64,
    max: f64,
}

struct LifeSteal {
    c: Vec<u32>,
    r: Rng,
    a: Option<Actor>,
    ps: Particles,
    drops: Drops,
    stains: Vec<Stain>,
    lights: Vec<Glow>,
    orbs: Vec<Orb>,
    t: f64,
    hit: bool,
    flush: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let a = o.actor().cloned();
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[7], c[6], c[5]]), ..Default::default() });
    let drops = Drops::new(None, 0.8);
    let n = o.num("orbs") as usize;
    let (spread, burst, osize) = (o.num("spread"), o.num("burst"), o.num("orb_size"));
    let mut orbs = Vec::new();
    for i in 0..n {
        let an = -PI / 2.0 + (i as f64 - (n as f64 - 1.0) / 2.0) * spread + r.range(-0.12, 0.12);
        let sp = r.range(100.0, 170.0) * burst;
        let home = 0.36 + i as f64 * 0.05 + r.range(0.0, 0.04);
        let size = r.range(1.6, 2.4) * osize;
        orbs.push(Orb { x: TX, y: TY, vx: js::cos(an) * sp + 10.0, vy: js::sin(an) * sp, home, trail: Vec::new(), done: false, at: 0.0, size });
    }
    Box::new(LifeSteal { c, r, a, ps, drops, stains: Vec::new(), lights: Vec::new(), orbs, t: 0.0, hit: false, flush: 0.0 })
}

impl LifeSteal {
    fn light(&mut self, x: f64, y: f64, r: f64, c: u32, k: f64, life: f64) {
        self.lights.push(Glow { x, y, r, c, k, life, max: life });
    }
}

impl Sim for LifeSteal {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let c = self.c.clone();
        let r = self.r.clone();
        let (whip, tail) = (o.num("whip"), o.num("tail") as usize);
        if !self.hit {
            self.hit = true;
            self.light(TX, TY, 54.0, c[5], 1.0, 0.35);
            self.light(TX, TY, 18.0, WHITE, 1.0, 0.08);
            for _ in 0..o.num("drops") as usize {
                let x = TX + r.range(-3.0, 3.0);
                let y = TY + r.range(-3.0, 3.0);
                let vx = r.range(-40.0, 90.0);
                let vy = r.range(-140.0, -20.0);
                let s = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.drops.add(x, y, vx, vy, s);
            }
            for _ in 0..o.num("hit_sparks") as usize {
                let a = r.range(0.0, TAU);
                let sp = r.range(80.0, 170.0);
                let life = r.range(0.15, 0.35);
                self.ps.spawn(P::SPARK, TX, TY, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        for bi in 0..self.orbs.len() {
            if self.orbs[bi].done {
                continue;
            }
            if t < self.orbs[bi].home {
                // burst out, slowing to a hover
                let b = &mut self.orbs[bi];
                b.vx -= b.vx * 5.0 * dt;
                b.vy -= b.vy * 5.0 * dt;
            } else {
                // whip home: steer hard at the caster's heart, faster and faster
                let b = &mut self.orbs[bi];
                let dx = HX - b.x;
                let dy = HY - b.y;
                let d = js::hypot(dx, dy);
                let d = if d != 0.0 && !d.is_nan() { d } else { 1.0 };
                let pull = whip * js::min(1.0, (t - b.home) * 3.0);
                b.vx += (dx / d) * pull * dt;
                b.vy += (dy / d) * pull * dt;
                b.vx -= b.vx * 2.2 * dt;
                b.vy -= b.vy * 2.2 * dt;
                if d < 6.0 {
                    b.done = true;
                    b.at = t;
                    self.flush = js::min(1.5, self.flush + 0.45);
                    self.light(HX, HY, 30.0, c[5], 0.8, 0.25);
                    for _ in 0..o.num("arrive_sparks") as usize {
                        let a = r.range(0.0, TAU);
                        let sp = r.range(40.0, 100.0);
                        let life = r.range(0.12, 0.3);
                        self.ps.spawn(P::SPARK, HX, HY, js::cos(a) * sp, js::sin(a) * sp - 20.0, life, WHITE, 1.0, 0.0, 0);
                    }
                    for _ in 0..3 {
                        let x = HX + r.range(-8.0, 8.0);
                        let y = HY + r.range(-6.0, 14.0);
                        let vx = r.range(-10.0, 10.0);
                        let vy = -r.range(15.0, 35.0);
                        let life = r.range(0.6, 1.1);
                        self.ps.spawn(P::EMBER, x, y, vx, vy, life, c[6], 1.0, 0.0, 0);
                    }
                }
            }
            let b = &mut self.orbs[bi];
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.trail.insert(0, [b.x, b.y]);
            if b.trail.len() > tail {
                b.trail.pop();
            }
        }
        self.flush -= self.flush * 2.6 * dt;
        let mut i = self.lights.len();
        while i > 0 {
            i -= 1;
            self.lights[i].life -= dt;
            if self.lights[i].life <= 0.0 {
                self.lights.remove(i);
            }
        }
        self.stains.retain(|s| !(t - s.t0 > 0.8));
        let stains = &mut self.stains;
        self.drops.update(dt, |x, _y, _v, _s| stains.push(Stain { x, t0: t }));
        self.ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // the wound: a dark red bloom where the target was struck, thinning away
        let k = 1.0 - smooth(0.1, 0.9, t);
        if k > 0.0 {
            p.on(Layer::Base);
            p.disc(TX, TY, 6.0 + t * 10.0, c[2], 0.5 * k);
            p.glow(TX, TY, 30.0, c[4], 0.35 * k);
        }
        p.on(Layer::Back);
        for s in &self.stains {
            p.dot(s.x, -0.5, c[3], 1.0 - (t - s.t0) / 0.8);
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let (tail, flush_k) = (o.num("tail"), o.num("flush"));
        // the caster flushes crimson as the orbs land
        let fk = js::min(1.0, self.flush) * (1.0 - smooth(1.5, 2.05, t));
        if let Some(a) = &self.a {
            if fk > 0.03 {
                let pixels = a.pixels.as_deref().unwrap_or(&[]);
                let (aw, ah) = (a.w as usize, a.h as usize);
                for my in 0..ah {
                    for mx in 0..aw {
                        let c0 = pixels[my * aw + mx];
                        if c0 == 0 {
                            continue;
                        }
                        let l = luma(c0);
                        p.blend(a.x + mx as f64, a.y + my as f64, if l > 0.6 { c[6] } else if l > 0.4 { c[5] } else if l > 0.2 { c[4] } else { c[3] }, flush_k * fk);
                    }
                }
                if fk > 0.12 {
                    p.outline(&a.mask, a.x, a.y, if fk > 0.6 { c[6] } else if fk > 0.3 { c[5] } else { c[3] }, 1.0);
                }
                p.glow(HX, HY, 28.0, c[5], 0.45 * fk);
            }
        }
        // the hit on the target
        if t < 0.12 {
            sparkle(p, TX, TY, 10.0 * (1.0 - t / 0.12), c[7], c[5], 0.6);
        }
        let ru = t / 0.28;
        if ru < 1.0 {
            ring_fast(p, TX, TY, 4.0 + 16.0 * ease::out_cubic(ru), js::max(1.0, 2.0 * (1.0 - ru)), if ru < 0.4 { c[7] } else { c[5] }, 1.0);
        }
        self.drops.draw(p, c[3], c[6]);
        // the orbs: comet tails tapering from a hot head through blood-red to a dark wine thread
        for b in &self.orbs {
            if b.done && t - b.at > 0.2 {
                continue;
            }
            // the tail is swallowed after the head: it shortens rather than fades
            let n = if b.done { (b.trail.len() as f64 * (1.0 - (t - b.at) / 0.2)).floor() } else { b.trail.len() as f64 };
            let mut i = n - 1.0;
            while i >= 1.0 {
                let iu = i as usize;
                let u = i / (tail - 1.0);
                let [x0, y0] = b.trail[iu - 1];
                let [x1, y1] = b.trail[iu];
                p.line(x1, y1, x0, y0, if u < 0.15 { c[7] } else if u < 0.35 { c[6] } else if u < 0.6 { c[5] } else if u < 0.8 { c[4] } else { c[2] }, 1.0);
                if i < 7.0 {
                    p.disc(x1, y1, (b.size + 0.4) * (1.0 - i / 7.0), if u < 0.12 { c[6] } else { c[5] }, 0.8);
                }
                if iu % 6 == 3 {
                    p.glow(x1, y1, 6.0, c[5], 0.2 * (1.0 - u));
                }
                i -= 1.0;
            }
            if b.done {
                continue;
            }
            let pulse = if t < b.home { 0.8 + 0.2 * js::sin(t * 30.0 + b.size * 9.0) } else { 1.0 };
            p.circle(b.x, b.y, b.size + 0.9, c[4], 1.0);
            p.circle(b.x, b.y, b.size * pulse, c[6], 1.0);
            p.px(b.x - 0.5, b.y - 0.5, WHITE);
            p.glow(b.x, b.y, 9.0, c[5], 0.5);
        }
        self.ps.draw(p, None);
        for l in &self.lights {
            let q = l.life / l.max;
            p.glow(l.x, l.y, l.r * (0.6 + 0.4 * q), l.c, l.k * q * q);
        }
    }
}
