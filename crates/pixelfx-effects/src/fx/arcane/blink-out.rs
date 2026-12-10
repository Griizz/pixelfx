// The blink (a crackling outline as it gathers, a white flash, the silhouette squeezed into a line, a ring on the
// floor, a fading afterimage) is adapted from Sprite Fusion's open-source blink
// (https://www.spritefusion.com/pixel-art-vfx/movement), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{shades, squeezed};
use pixelfx::core::js;
use pixelfx::core::*;

const OUT: f64 = 0.32;
const SQUEEZE: f64 = 0.12;
const COLLAPSE: f64 = 0.08;
const POP: f64 = OUT + SQUEEZE + COLLAPSE;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Blink out",
        desc: "The caster crackles with gathering light, flashes white, squeezes into a line of light that collapses and pops away in sparks.",
        tags: &["arcane", "blink", "teleport", "vanish", "movement", "magic", "one-shot"],
        size: [136.0, 96.0],
        origin: [68.0, 80.0],
        duration: 1.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "streaks": 0.7, "bits": 110, "sparks": 18, "stars": 14, "flash": 22, "afterimage": 0.5, "ring_radius": 30, "ring_width": 3, "seed": 11 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        controls: &[
            Control { key: "streaks", label: "Gather streaks", group: "Gathering", help: "How often a streak of light rushes in to the chest.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "flash", label: "Flash size", group: "Pop", help: "Size of the flash when the caster pops away.", kind: ControlKind::Num { min: 8.0, max: 34.0, step: 1.0 } },
            Control { key: "bits", label: "Fragments", group: "Pop", help: "Bits of the caster that fly off and drift up.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "sparks", label: "Sparks", group: "Pop", help: "Sparks thrown out when the line bursts.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "stars", label: "Stars", group: "Pop", help: "Stars and motes scattered at the pop.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "afterimage", label: "Afterimage", group: "Afterimage", help: "How strong the violet ghost left behind is.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "ring_radius", label: "Ring radius", group: "Floor ring", help: "How far the ring on the floor spreads.", kind: ControlKind::Num { min: 10.0, max: 50.0, step: 1.0 } },
            Control { key: "ring_width", label: "Ring width", group: "Floor ring", help: "Thickness of the ring when it appears.", kind: ControlKind::Num { min: 1.0, max: 6.0, step: 0.5 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

// Front holds only the sparks; with none it goes unused
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("sparks") > 0.0 {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Back, Layer::Base, Layer::Light]
    }
}

pub fn act() -> Act {
    let inp = pose! { turn: 1, crouch: 4, fx: -2, fy: -25, bx: 2, by: -25, armsFront: true, ffx: 0, fbx: 2 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.36, READY.clone()),
            key(-0.1, inp.clone()),
            key(0.2, pose! { ..inp, crouch: 5 }),
            key_how(0.32, pose! { ..inp, crouch: 0 }, "snap"),
            key(1.6, pose! { ..inp, crouch: 0 }),
        ]),
        ..Act::DEFAULT
    }
}

/// The stand-in character is hidden from the flash on: the effect draws it from then.
pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if t < OUT {
        1.0
    } else {
        0.0
    }
}

struct BlinkOut {
    c: Vec<u32>,
    r: Rng,
    a: Actor,
    sh: Vec<u8>,
    ps: Particles,
    lights: Lights,
    mx: f64,
    my: f64,
    cols: [u32; 5],
    t: f64,
    out: bool,
    popped: bool,
    streaks: f64,
    bits: usize,
    sparks: usize,
    stars: usize,
    flash: f64,
    ghost: f64,
    ring: f64,
    ring_w: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let a = o.actor().unwrap().clone();
    let sh = shades(&a);
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
        ..Default::default()
    });
    let mx = a.x + a.w / 2.0;
    let my = a.y + a.h * 0.55;
    let cols = [WHITE, c[6], c[6], c[5], c[4]];
    Box::new(BlinkOut {
        c,
        r,
        a,
        sh,
        ps,
        lights: Lights::new(),
        mx,
        my,
        cols,
        t: 0.0,
        out: false,
        popped: false,
        streaks: o.num("streaks"),
        bits: o.num("bits") as usize,
        sparks: o.num("sparks") as usize,
        stars: o.num("stars") as usize,
        flash: o.num("flash"),
        ghost: o.num("afterimage"),
        ring: o.num("ring_radius"),
        ring_w: o.num("ring_width"),
    })
}

impl BlinkOut {
    fn inside(&self, x: f64, y: f64) -> bool {
        let a = &self.a;
        x >= 0.0 && y >= 0.0 && x < a.w && y < a.h && a.mask.data[(y * a.w + x) as usize] != 0
    }
}

impl Sim for BlinkOut {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r, a, mx, my) = (&self.c, &self.r, &self.a, self.mx, self.my);
        // gathering: streaks rush in to the chest
        if t < OUT - 0.04 && r.chance(self.streaks) {
            let an = r.range(0.0, TAU);
            let dd = r.range(22.0, 44.0);
            let tt = r.range(0.12, 0.18);
            let v = (dd * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let x = mx + js::cos(an) * dd;
            let y = js::min(-2.0, my + js::sin(an) * dd);
            let l = js::hypot(x - mx, y - my);
            let l = if l == 0.0 { 1.0 } else { l };
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, x, y, ((mx - x) / l) * v, ((my - y) / l) * v, tt, col, 1.0, 0.0, 0);
        }
        if !self.out && t >= OUT {
            self.out = true;
            self.lights.add(mx, my - 6.0, 54.0, c[5], 0.9, 0.3);
            self.lights.add(mx, my, 26.0, WHITE, 0.8, 0.1);
        }
        if !self.popped && t >= POP {
            self.popped = true;
            self.lights.add(mx, my - 6.0, 58.0, c[5], 0.9, 0.35);
            self.lights.add(mx, my, 24.0, WHITE, 0.9, 0.08);
            // the line bursts: bits of the character fly off and drift up, sparks and stars scatter
            for _ in 0..self.bits {
                let y = a.y + r.range(2.0, a.h - 2.0);
                let s = r.sign();
                let x = mx + r.range(-1.0, 1.0);
                let vx = s * r.range(25.0, 105.0);
                let vy = r.range(-70.0, 10.0);
                let life = r.range(0.5, 0.95);
                let col = r.pick(&self.cols);
                let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                self.ps.spawn(P::EMBER, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            for _ in 0..self.sparks {
                let an = r.range(0.0, TAU);
                let sp = r.range(80.0, 240.0);
                let life = r.range(0.2, 0.5);
                self.ps.spawn(P::SPARK, mx, my, js::cos(an) * sp, js::sin(an) * sp - 40.0, life, WHITE, 1.0, 0.0, 0);
            }
            for i in 0..self.stars {
                let an = r.range(0.0, TAU);
                let sp = r.range(20.0, 110.0);
                let life = r.range(0.4, 0.9);
                let col = r.pick(&[WHITE, c[6], c[5]]);
                let size = r.range(0.8, 1.8);
                self.ps.spawn(if i % 2 != 0 { P::STAR } else { P::MOTE }, mx, my, js::cos(an) * sp, js::sin(an) * sp * 0.8 - 20.0, life, col, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, a) = (&self.c, self.t, &self.a);
        p.on(Layer::Base);
        // the afterimage it leaves: a translucent violet ghost that thins away
        if t > POP && t < POP + 0.6 {
            let k = self.ghost * (1.0 - (t - POP) / 0.6);
            let mut y = 0.0;
            while y < a.h {
                let mut x = 0.0;
                while x < a.w {
                    let v = self.sh[(y * a.w + x) as usize];
                    if v != 0 {
                        p.blend(a.x + x, a.y + y, if v == 1 { c[3] } else { c[4] }, k);
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
        }
        p.on(Layer::Back);
        let k = (t - POP) / 0.5;
        if (0.0..1.0).contains(&k) {
            band(p, 0.0, 0.0, 4.0 + self.ring * ease::out_cubic(k), 0.2, js::max(1.0, self.ring_w * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], |g| js::sin(g) < 0.0, k < 0.25);
        }
        if t < POP + 0.3 {
            p.glow(0.0, -1.0, 26.0, c[5], 0.3 * (if t < OUT { t / OUT } else { 1.0 - clamp((t - POP) / 0.3, 0.0, 1.0) }));
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, a, mx, my) = (&self.c, self.t, &self.a, self.mx, self.my);
        let f = (t * 30.0).floor();
        if t < OUT {
            // the body brightens and an outline of light crackles round it, thicker as it gathers
            let k = t / OUT;
            let mut y = 0.0;
            while y < a.h {
                let mut x = 0.0;
                while x < a.w {
                    if self.inside(x, y) {
                        // the body fills with light: its lit pixels most
                        p.light(a.x + x, a.y + y, c[6], k * k * (if self.sh[(y * a.w + x) as usize] == 1 { 0.3 } else { 0.75 }));
                    } else if (self.inside(x - 1.0, y) || self.inside(x + 1.0, y) || self.inside(x, y - 1.0) || self.inside(x, y + 1.0)) && rand!(x, y, f) < 0.25 + 0.65 * k {
                        p.px(a.x + x, a.y + y, if k > 0.6 && rand!(x, y, 7) < 0.5 { WHITE } else { c[6] });
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
            p.glow(mx, my, 30.0, c[5], 0.5 * k);
        } else if t < OUT + 0.05 {
            squeezed(p, a, &self.sh, 1.0, WHITE, c[6], 1.0, 0.0);
            p.glow(mx, my, 40.0, c[5], 0.8);
        } else if t < OUT + SQUEEZE {
            // squeezed into a line
            let q = ease::in_cubic((t - OUT - 0.05) / (SQUEEZE - 0.05));
            squeezed(p, a, &self.sh, 1.0 - q, WHITE, c[6], 1.0, 0.0);
            p.glow(mx, my, 34.0, c[5], 0.8);
        } else if t < POP {
            // the line shrinks to a point
            let q = (t - OUT - SQUEEZE) / COLLAPSE;
            let hh = (a.h / 2.0 + 2.0) * (1.0 - ease::in_quad(q));
            let mut y = -hh - 3.0;
            while y <= hh + 3.0 {
                p.dot(mx, my + y, if y.abs() < hh { WHITE } else { c[6] }, if y.abs() < hh { 1.0 } else { 0.7 });
                y += 1.0;
            }
            if hh > 4.0 {
                let mut y = -hh * 0.7;
                while y <= hh * 0.7 {
                    p.dot(mx - 1.0, my + y, c[5], 0.6);
                    p.dot(mx + 1.0, my + y, c[5], 0.6);
                    y += 1.0;
                }
            }
            p.glow(mx, my, 30.0, c[5], 0.9);
            p.glow(mx, my, 8.0, WHITE, 0.5);
        }
        if (POP..POP + 0.22).contains(&t) {
            let q = (t - POP) / 0.22;
            flare(p, mx, my, self.flash * js::pow(1.0 - q, 1.5) + 2.0, 1.0 - q, c);
            if q < 0.3 {
                p.circle(mx, my, 4.0 * (1.0 - q / 0.3) + 1.0, WHITE, 1.0);
            }
        }
        let k = (t - POP) / 0.5;
        if (0.0..1.0).contains(&k) {
            band(p, 0.0, 0.0, 4.0 + self.ring * ease::out_cubic(k), 0.2, js::max(1.0, self.ring_w * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], |g| js::sin(g) >= 0.0, k < 0.25);
        }
        if t > POP && t < POP + 0.3 {
            sparkle(p, mx, my - 1.0, 3.0, c[6], c[5], 0.3 * (1.0 - (t - POP) / 0.3));
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
