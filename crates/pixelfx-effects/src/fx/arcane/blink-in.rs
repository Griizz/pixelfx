// The arrival (bits converging, a line of light that opens into the silhouette, a ring on the floor, a burst of
// stars) is adapted from Sprite Fusion's open-source blink (https://www.spritefusion.com/pixel-art-vfx/movement),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{shades, squeezed};
use pixelfx::core::js;
use pixelfx::core::*;

const LINE: f64 = 0.26;
const GROW: f64 = 0.1;
const OPEN: f64 = 0.12;
const ARRIVE: f64 = LINE + GROW + OPEN;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Blink in",
        desc: "Glittering bits spiral in to a point of light that opens into a line, then into a white silhouette that cools into the caster.",
        tags: &["arcane", "blink", "teleport", "appear", "movement", "magic", "one-shot"],
        size: [136.0, 96.0],
        origin: [68.0, 80.0],
        duration: 1.4,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "bits": 230, "scatter": 1, "spiral": 1, "streaks": 0.6, "stars": 30, "floor_sparks": 12, "flash": 18, "ring_radius": 30, "ring_width": 3, "seed": 12 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        controls: &[
            Control { key: "bits", label: "Bits", group: "Gathering", help: "Glittering bits that spiral in to the point of light.", kind: ControlKind::Count { min: 0, max: 400 } },
            Control { key: "scatter", label: "Scatter", group: "Gathering", help: "How far out the bits start.", kind: ControlKind::Num { min: 0.5, max: 1.1, step: 0.05 } },
            Control { key: "spiral", label: "Spiral", group: "Gathering", help: "How tightly the bits twist as they fall in.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "streaks", label: "Streaks", group: "Gathering", help: "How often a streak of light is drawn in.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "flash", label: "Flash size", group: "Arrival", help: "Size of the flash when the caster appears.", kind: ControlKind::Num { min: 6.0, max: 30.0, step: 1.0 } },
            Control { key: "stars", label: "Stars", group: "Arrival", help: "Stars and motes thrown out on arrival.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "floor_sparks", label: "Floor sparks", group: "Arrival", help: "Sparks kicked up off the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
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

// Front holds only the floor sparks; with none it goes unused
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("floor_sparks") > 0.0 {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Back, Layer::Base, Layer::Light]
    }
}

pub fn act() -> Act {
    let landed = pose! { crouch: 7, lean: 3, fx: 9, fy: -12, bx: 12, by: -12, ffx: 8, fbx: -6 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, landed.clone()),
            key(0.48, landed.clone()),
            key_how(0.56, pose! { ..landed, crouch: 6 }, "snap"),
            key(0.95, READY.clone()),
            key(1.4, READY.clone()),
        ]),
        hits: vec![Hit { t: 0.48, stop: Some(0.03), shake: Some(0.1), amp: Some(1.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.48, x: 0.0, n: Some(7.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

/// The stand-in character appears once the silhouette has opened.
pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if t < ARRIVE {
        0.0
    } else {
        1.0
    }
}

struct BitIn {
    tx: f64,
    ty: f64,
    ox: f64,
    oy: f64,
    t0: f64,
    t1: f64,
    spin: f64,
    c: u32,
}

struct BlinkIn {
    c: Vec<u32>,
    r: Rng,
    a: Actor,
    sh: Vec<u8>,
    ps: Particles,
    lights: Lights,
    mx: f64,
    my: f64,
    cols: [u32; 5],
    bits: Vec<BitIn>,
    t: f64,
    arrived: bool,
    streaks: f64,
    stars: usize,
    floor_sparks: usize,
    flash: f64,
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
    let (scatter, spiral) = (o.num("scatter"), o.num("spiral"));
    // the bits: each spirals in from its own spot to a point on the line, arriving as the line forms
    let bits = (0..o.num("bits") as usize)
        .map(|_| {
            let an = r.range(0.0, TAU);
            let d = r.range(16.0, 46.0) * scatter;
            let ty = a.y + r.range(3.0, a.h - 2.0);
            let mut oy = js::sin(an) * d * 0.8 - 6.0;
            if ty + oy > -2.0 {
                oy = -oy.abs() - 2.0; // none start under the floor
            }
            let tx = mx + r.range(-1.0, 1.0);
            let t0 = r.range(0.0, 0.1);
            let t1 = LINE + r.range(-0.02, GROW);
            let spin = r.range(0.8, 1.8) * r.sign() * spiral;
            let col = r.pick(&cols);
            BitIn { tx, ty, ox: js::cos(an) * d, oy, t0, t1, spin, c: col }
        })
        .collect();
    Box::new(BlinkIn {
        c,
        r,
        a,
        sh,
        ps,
        lights: Lights::new(),
        mx,
        my,
        cols,
        bits,
        t: 0.0,
        arrived: false,
        streaks: o.num("streaks"),
        stars: o.num("stars") as usize,
        floor_sparks: o.num("floor_sparks") as usize,
        flash: o.num("flash"),
        ring: o.num("ring_radius"),
        ring_w: o.num("ring_width"),
    })
}

fn bit_at(b: &BitIn, tt: f64) -> [f64; 3] {
    let k = clamp((tt - b.t0) / (b.t1 - b.t0), 0.0, 1.0);
    let e = ease::out_cubic(k);
    let r = 1.0 - e;
    let sp = b.spin * r * 1.2;
    let ox = b.ox * js::cos(sp) - b.oy * js::sin(sp);
    let oy = b.ox * js::sin(sp) + b.oy * js::cos(sp);
    [b.tx + ox * r, js::min(-1.0, b.ty + oy * r), k]
}

impl BlinkIn {
    fn inside(&self, x: f64, y: f64) -> bool {
        let a = &self.a;
        x >= 0.0 && y >= 0.0 && x < a.w && y < a.h && a.mask.data[(y * a.w + x) as usize] != 0
    }
}

impl Sim for BlinkIn {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r, mx, my) = (&self.c, &self.r, self.mx, self.my);
        if t < LINE && r.chance(self.streaks) {
            let a = r.range(0.0, TAU);
            let dd = r.range(22.0, 44.0);
            let tt = r.range(0.12, 0.18);
            let v = (dd * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let x = mx + js::cos(a) * dd;
            let y = js::min(-2.0, my + js::sin(a) * dd);
            let l = js::hypot(x - mx, y - my);
            let l = if l == 0.0 { 1.0 } else { l };
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, x, y, ((mx - x) / l) * v, ((my - y) / l) * v, tt, col, 1.0, 0.0, 0);
        }
        if !self.arrived && t >= ARRIVE {
            self.arrived = true;
            self.lights.add(mx, my - 6.0, 56.0, c[5], 0.9, 0.35);
            self.lights.add(mx, my, 24.0, WHITE, 0.8, 0.1);
            for _ in 0..self.stars {
                let a = r.range(0.0, TAU);
                let sp = r.range(35.0, 110.0);
                let k = if r.chance(0.6) { P::STAR } else { P::MOTE };
                let life = r.range(0.4, 0.85);
                let col = r.pick(&self.cols);
                let size = r.range(0.6, 1.6);
                self.ps.spawn(k, mx, my, js::cos(a) * sp, js::sin(a) * sp * 0.7 - 30.0, life, col, size, 0.0, 0);
            }
            for _ in 0..self.floor_sparks {
                let s = r.sign();
                let x = mx + s * r.range(2.0, 8.0);
                let vx = s * r.range(60.0, 180.0);
                let vy = -r.range(20.0, 110.0);
                let life = r.range(0.2, 0.45);
                self.ps.spawn(P::SPARK, x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let k = (t - ARRIVE + 0.03) / 0.5;
        if (0.0..1.0).contains(&k) {
            band(p, 0.0, 0.0, 4.0 + self.ring * ease::out_cubic(k), 0.2, js::max(1.0, self.ring_w * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], |g| js::sin(g) < 0.0, k < 0.25);
        }
        p.glow(0.0, -1.0, 26.0, c[5], 0.3 * (if t < ARRIVE { t / ARRIVE } else { 1.0 - clamp((t - ARRIVE) / 0.5, 0.0, 1.0) }));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, a, mx, my) = (&self.c, self.t, &self.a, self.mx, self.my);
        // the bits rushing in, streaking as they speed up, white as they land
        for b in &self.bits {
            if t < b.t0 || t > b.t1 + 0.02 {
                continue;
            }
            let [x, y, k] = bit_at(b, t);
            p.dot(x, y, if k > 0.75 { WHITE } else { b.c }, js::min(1.0, 0.35 + k * 2.0));
            // a short tail once they're rushing
            if k > 0.55 {
                let [px, py, _] = bit_at(b, t - 0.015);
                p.dot((x + px) / 2.0, (y + py) / 2.0, c[5], 0.8);
            }
            if k > 0.8 {
                p.glow(x, y, 3.0, c[6], 0.3);
            }
        }
        if (LINE - 0.04..LINE).contains(&t) {
            // a point of light where it gathers
            let q = (t - LINE + 0.04) / 0.04;
            sparkle(p, mx, my, 2.0 + 3.0 * q, c[6], c[5], 0.6);
        } else if (LINE..LINE + GROW).contains(&t) {
            // it opens into a line, top to bottom
            let q = ease::out_cubic((t - LINE) / GROW);
            let hh = (a.h / 2.0 + 3.0) * q;
            let mut y = -hh - 2.0;
            while y <= hh + 2.0 {
                p.dot(mx, my + y, if y.abs() < hh { WHITE } else { c[6] }, if y.abs() < hh { 1.0 } else { 0.7 });
                y += 1.0;
            }
            let mut y = -hh * 0.7;
            while y <= hh * 0.7 {
                p.dot(mx - 1.0, my + y, c[5], 0.6);
                p.dot(mx + 1.0, my + y, c[5], 0.6);
                y += 1.0;
            }
            p.glow(mx, my, 30.0, c[5], 0.9);
            p.glow(mx, my, 8.0, WHITE, 0.5);
        } else if (LINE + GROW..ARRIVE).contains(&t) {
            // the line opens sideways into the silhouette, white hot
            let q = ease::out_cubic((t - LINE - GROW) / OPEN);
            squeezed(p, a, &self.sh, q, WHITE, c[6], 1.0, 0.0);
            p.glow(mx, my, 36.0, c[5], 0.8);
        } else if (ARRIVE..ARRIVE + 0.42).contains(&t) {
            // the caster cools out of the white: its body full of light, an outline crackling round it, both fading
            let k = 1.0 - (t - ARRIVE) / 0.42;
            let f = (t * 30.0).floor();
            if k > 0.86 {
                squeezed(p, a, &self.sh, 1.0, WHITE, c[6], 1.0, 0.0);
            }
            let mut y = 0.0;
            while y < a.h {
                let mut x = 0.0;
                while x < a.w {
                    if self.inside(x, y) {
                        p.light(a.x + x, a.y + y, c[6], k * k * (if self.sh[(y * a.w + x) as usize] == 1 { 0.3 } else { 0.8 }));
                    } else if (self.inside(x - 1.0, y) || self.inside(x + 1.0, y) || self.inside(x, y - 1.0) || self.inside(x, y + 1.0)) && rand!(x, y, f) < 0.85 * k {
                        p.px(a.x + x, a.y + y, if k > 0.5 && rand!(x, y, 7) < 0.5 { WHITE } else { c[6] });
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
            p.glow(mx, my, 34.0, c[5], 0.6 * k);
        }
        if (ARRIVE..ARRIVE + 0.2).contains(&t) {
            let q = (t - ARRIVE) / 0.2;
            flare(p, mx, my - 4.0, self.flash * js::pow(1.0 - q, 1.5) + 2.0, 1.0 - q, c);
        }
        let k = (t - ARRIVE + 0.03) / 0.5;
        if (0.0..1.0).contains(&k) {
            band(p, 0.0, 0.0, 4.0 + self.ring * ease::out_cubic(k), 0.2, js::max(1.0, self.ring_w * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], |g| js::sin(g) >= 0.0, k < 0.25);
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
