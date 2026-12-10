// The flames that cool into smoke, the embers and the smouldering glow are adapted from Sprite Fusion's
// open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{body_of, Body};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.6;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Dissolve burn",
        desc: "An ember seam lights at the feet and climbs the body: above it the body scorches and smoulders, at it flames lick up, below it there's only falling ash, embers and smoke.",
        tags: &["spawn", "death", "burn", "fire", "ash", "dissolve", "embers", "one-shot"],
        size: [96.0, 112.0],
        origin: [48.0, 100.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a0e08", "#5a1a0c", "#a8320f", "#e8601a", "#ff9a2e", "#ffd25a", "#fff3c0", "#ffffff"],
            "ash": ["#2a2428", "#4a4248", "#6e6670"],
            "burn": 1.9,
            "ashfall": 0.2,
            "embers": 0.12,
            "flames": 0.14,
            "smoke": 0.04,
            "seam_flames": 0.5,
            "seam_smoke": 0.34,
            "seam_embers": 0.15,
            "tongues": 6,
            "ignite_sparks": 10,
            "seed": 16
        }"##,
        controls: &[
            Control { key: "burn", label: "Burn time", group: "Timing", help: "Seconds the seam takes to climb the body.", kind: ControlKind::Num { min: 0.8, max: 1.9, step: 0.05 } },
            Control { key: "tongues", label: "Flame tongues", group: "Seam", help: "Tall flames licking up from the seam.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "seam_flames", label: "Seam fire", group: "Seam", help: "Chance per frame of a fire puff at the seam.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "seam_smoke", label: "Seam smoke", group: "Seam", help: "Chance per frame of a smoke puff at the seam.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.01 } },
            Control { key: "seam_embers", label: "Seam embers", group: "Seam", help: "Chance per frame of an ember thrown from the seam.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.05 } },
            Control { key: "ignite_sparks", label: "Ignition sparks", group: "Seam", help: "Sparks thrown out when the feet catch.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "ashfall", label: "Ash", group: "Burnt pixels", help: "Share of burnt pixels that fall as ash and flakes.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "embers", label: "Embers", group: "Burnt pixels", help: "Share of burnt pixels that fly off as embers.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.02 } },
            Control { key: "flames", label: "Flame puffs", group: "Burnt pixels", help: "Share of burnt pixels that flare into flames.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.02 } },
            Control { key: "smoke", label: "Smoke", group: "Burnt pixels", help: "Share of burnt pixels that rise as smoke.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.02 } },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Flame and ember ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "ash", label: "Ash colours", group: "Colour", help: "Colours of ash and smoke.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let writhe = pose! { turn: 1, crouch: 2, fx: -13, fy: -35, bx: 13, by: -26, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.16, READY.clone()),
            key(0.4, pose! { turn: 1, crouch: 2, fx: -9, fy: -22, bx: 10, by: -22, ffx: -3, fbx: 4 }),
            key(0.8, writhe.clone()),
            key(1.2, pose! { ..writhe, lean: 2, fy: -26, by: -36 }),
            key(1.6, pose! { ..writhe, lean: -2, fy: -36, by: -26 }),
            key(2.1, pose! { ..writhe, crouch: 5, lean: 2, fx: -8, fy: -38, bx: 9, by: -38 }),
            key(3.6, pose! { ..writhe, crouch: 6, lean: 2, fx: -8, fy: -36, bx: 9, by: -36 }),
        ]),
        ..Act::DEFAULT
    }
}

const IGNITE: f64 = 0.15;

pub fn actor_alpha(_t: f64, _o: &Opts) -> f64 {
    0.0
}

struct Tongue {
    x: f64,
    h: f64,
    s: f64,
}

struct Burn {
    c: Vec<u32>,
    a: Vec<u32>,
    chr: [u32; 3],
    r: Rng,
    body: Body,
    ps: Particles,
    lights: Lights,
    tongues: Vec<Tongue>,
    burn: f64,
    share: [f64; 4],
    seam: [f64; 3],
    sparks: usize,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let a = fit(&o.ramp("ash"), 3);
    let r = Rng::new(o.num("seed"));
    let mut body = body_of(o.actor().unwrap(), &c);
    let h = body.h;
    for b in &mut body.list {
        b.key = (h - 1.0 - b.my) / h + 0.08 * (rand!(b.mx, b.my, 3) - 0.5) + 0.06 * noise(b.mx * 0.35, 4.0) - (if b.edge { 0.02 } else { 0.0 });
        b.gone = false;
    }
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    let tongues = (0..o.num("tongues") as usize)
        .map(|i| {
            let i = i as f64;
            Tongue { x: -9.0 + i * 3.6 + rand!(i, 1) * 1.5, h: 6.0 + rand!(i, 2) * 6.0, s: i * 13.0 }
        })
        .collect();
    let share = [o.num("ashfall"), o.num("embers"), o.num("flames"), o.num("smoke")];
    let share = [share[0], share[0] + share[1], share[0] + share[1] + share[2], share[0] + share[1] + share[2] + share[3]];
    let seam = [o.num("seam_flames"), o.num("seam_smoke"), o.num("seam_embers")];
    Box::new(Burn { c, a, chr: [hex("#100908"), hex("#22130e"), hex("#3a2016")], r, body, ps, lights: Lights::new(), tongues, burn: o.num("burn"), share, seam, sparks: o.num("ignite_sparks") as usize, t: 0.0 })
}

fn front(t: f64, burn: f64) -> f64 {
    -0.04 + 1.1 * ease::in_out_sine(clamp01((t - IGNITE) / burn))
}

fn tongue(p: &mut Painter, c: &[u32], t: f64, x: f64, y: f64, h: f64, n: f64) {
    for (lw, lh, col) in [(1.0, 1.0, c[3]), (0.7, 0.8, c[4]), (0.45, 0.6, c[5]), (0.25, 0.35, c[6])] {
        let hh = h * lh;
        let mut r = 0.0;
        while r <= hh {
            let u = r / js::max(1.0, hh);
            let half = 1.8 * lw * js::pow(1.0 - u, 0.9) + noise(t * 9.0 + r * 0.5, n) * 0.4;
            let cxr = x + noise(t * 4.0 + r * 0.25, n + 7.0) * u * 1.6;
            if half < 0.3 {
                r += 1.0;
                continue;
            }
            let mut px = js::round(cxr - half);
            while px <= js::round(cxr + half) {
                p.px(px, js::round(y - r), col);
                px += 1.0;
            }
            r += 1.0;
        }
    }
}

impl Sim for Burn {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, a, r) = (&self.c, &self.a, &self.r);
        let left = |lo: f64, hi: f64| js::max(0.05, js::min(r.range(lo, hi), DUR - 0.1 - t));
        let f = front(t, self.burn);
        let (share, seam) = (self.share, self.seam);
        let ps = &mut self.ps;
        for b in &mut self.body.list {
            if b.gone || b.key >= f {
                continue;
            }
            b.gone = true;
            let rv = r.next();
            if rv < share[0] {
                if b.y > -7.0 {
                    ps.spawn(P::GRIT, b.x, b.y, r.range(-12.0, 12.0), r.range(-20.0, 0.0), left(0.6, 1.2), r.pick(a), 1.0, 0.0, 0);
                } else {
                    ps.spawn(P::FLAKE, b.x, b.y, r.range(-10.0, 10.0), r.range(-8.0, 4.0), left(0.5, js::min(1.5, -b.y / 18.0)), r.pick(a), if r.chance(0.2) { 1.4 } else { 1.0 }, 0.0, 0);
                }
            } else if rv < share[1] {
                ps.spawn(P::EMBER, b.x, b.y, r.range(-12.0, 12.0), -r.range(15.0, 45.0), left(0.6, 1.4), c[5], r.range(1.0, 1.6), 0.0, 0);
            } else if rv < share[2] {
                ps.spawn(P::FIRE, b.x, b.y, r.range(-6.0, 6.0), -r.range(14.0, 30.0), r.range(0.2, 0.42), 0, r.range(1.2, 2.2), 0.0, if r.chance(0.5) { PF::SMOKES } else { 0 });
            } else if rv < share[3] {
                ps.spawn(P::SMOKE, b.x, b.y - 2.0, r.range(-5.0, 5.0), -r.range(14.0, 26.0), left(1.2, 2.0), mix(a[1], c[1], 0.3), r.range(2.0, 3.4), 0.0, 0);
            }
        }
        if t >= IGNITE && t - dt < IGNITE {
            self.lights.add(0.0, -4.0, 34.0, c[4], 0.8, 0.4);
            for _ in 0..self.sparks {
                ps.spawn(P::SPARK, r.range(-8.0, 8.0), -1.0, r.range(-80.0, 80.0), -r.range(40.0, 150.0), r.range(0.2, 0.5), WHITE, 1.0, 0.0, 0);
            }
        }
        if f > 0.0 && f < 1.02 {
            let fy = self.body.y + (1.0 - clamp01(f)) * self.body.h;
            if r.chance(seam[1]) {
                ps.spawn(P::SMOKE, r.range(-7.0, 7.0), fy - 5.0, r.range(-6.0, 6.0), -r.range(16.0, 30.0), left(1.4, 2.4), mix(a[1], c[3], 0.35), r.range(2.6, 4.2), 0.0, 0);
            }
            if r.chance(seam[0]) {
                ps.spawn(P::FIRE, r.range(-9.0, 9.0), fy, r.range(-6.0, 6.0), -r.range(18.0, 34.0), r.range(0.18, 0.36), 0, r.range(1.2, 2.4), 0.0, if r.chance(0.35) { PF::SMOKES } else { 0 });
            }
            if r.chance(seam[2]) {
                ps.spawn(P::EMBER, r.range(-9.0, 9.0), fy, r.range(-15.0, 15.0), -r.range(30.0, 70.0), left(0.8, 1.6), c[5], 1.4, 0.0, 0);
            }
        }
        ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let k = smooth(0.0, IGNITE + 0.2, t) * (1.0 - smooth(IGNITE + self.burn * 0.6, IGNITE + self.burn + 0.4, t));
        if k > 0.0 {
            p.glow(0.0, -1.0, 30.0, self.c[4], 0.3 * k);
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c, chr) = (self.t, &self.c, &self.chr);
        let body = &self.body;
        let f = front(t, self.burn);
        let fr = (t * 30.0).floor();
        for b in &body.list {
            if b.gone {
                continue;
            }
            let d = b.key - f;
            let col = if d < 0.025 {
                if rand!(b.mx, b.my, fr) < 0.35 { WHITE } else { c[6] }
            } else if d < 0.05 {
                if rand!(b.mx, b.my, fr + 7.0) < 0.5 { c[5] } else { c[4] }
            } else if d < 0.11 {
                if rand!(b.mx, b.my, 13) < 0.15 && rand!(b.mx, fr, 2) < 0.6 {
                    c[3]
                } else {
                    chr[if d < 0.075 { 0 } else { 1 }]
                }
            } else if d < 0.16 {
                mix(b.c, chr[2], 0.6)
            } else if d < 0.26 {
                mix(b.c, c[2], 0.18)
            } else {
                b.c
            };
            p.px(b.x, b.y, col);
        }
        if f > -0.02 && f < 1.05 {
            let hh = body.h;
            let fy = body.y + (1.0 - clamp01(f)) * hh;
            let k = 1.0 - smooth(0.95, 1.05, f);
            for g in &self.tongues {
                let row = js::round(fy - body.y);
                let mx = js::round(g.x - body.x);
                if !body.on(mx, js::min(hh - 1.0, js::max(0.0, row))) {
                    continue;
                }
                let h = g.h * k * (0.6 + 0.6 * (noise(t * 2.6 + g.s, g.s) * 0.5 + 0.5)) * smooth(-0.02, 0.06, f);
                if h >= 1.0 {
                    tongue(p, c, t, g.x, fy + 1.0, h, g.s);
                }
            }
            let fl = 0.85 + 0.15 * noise(t * 11.0, 9.0);
            p.glow_line(-11.0, fy, 11.0, fy, 9.0, c[4], 0.45 * k);
            p.glow(0.0, fy - 6.0, 56.0, c[4], 0.38 * k * fl);
            p.glow(0.0, fy - 2.0, 18.0, c[5], 0.28 * k * fl);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
