// The blink (a crackling outline as it gathers, a white flash, the silhouette squeezed into a line, a ring on the
// floor, a fading afterimage) is adapted from Sprite Fusion's open-source blink
// (https://www.spritefusion.com/pixel-art-vfx/movement), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{shades, squeezed};
use pixelfx::core::bounds::{cell_box, drift, ellipse_reach, glow_reach, halo_reach, mote, reach, spark, twinkle, Fly, EMBER};
use pixelfx::core::js;
use pixelfx::core::*;

const OUT: f64 = 0.32;
const SQUEEZE: f64 = 0.12;
const COLLAPSE: f64 = 0.08;
const POP: f64 = OUT + SQUEEZE + COLLAPSE;
// what reaches: the streaks (distance and tail), the pool of light on the floor, the ring (start radius, tilt), and
// what the pop throws: fragments (x, vx, vy, life, size), sparks and stars (speed, flattening, lift, life, size); the
// pixels of each light source that can sit within one block of the halo's cells: the body that gathers and the pop
const STREAK_D: [f64; 2] = [22.0, 44.0];
const STREAK_TAIL: f64 = 7.0;
const GATHERING_PX: f64 = 800.0;
const POP_PX: f64 = 800.0;
const FLOOR_GLOW: (f64, f64) = (26.0, 0.3);
const RING_R0: f64 = 4.0;
const RING_TILT: f64 = 0.2;
const BIT_X: f64 = 1.0;
const BIT_VX: [f64; 2] = [25.0, 105.0];
const BIT_VY: [f64; 2] = [-70.0, 10.0];
const BIT_LIFE: [f64; 2] = [0.5, 0.95];
const BIT_BIG: f64 = 2.0;
const SPARK_V: [f64; 2] = [80.0, 240.0];
const SPARK_LIFT: f64 = 40.0;
const SPARK_LIFE: [f64; 2] = [0.2, 0.5];
const STAR_V: [f64; 2] = [20.0, 110.0];
const STAR_FLAT: f64 = 0.8;
const STAR_LIFT: f64 = 20.0;
const STAR_LIFE: [f64; 2] = [0.4, 0.9];
const STAR_SIZE: [f64; 2] = [0.8, 1.8];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Blink out",
        desc: "The caster crackles with gathering light, flashes white, squeezes into a line of light that collapses and pops away in sparks.",
        tags: &["arcane", "blink", "teleport", "vanish", "movement", "magic", "one-shot"],
        canvas: reach!(extent),
        duration: 1.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "streaks": 0.7, "gathering_glow": 1, "bits": 110, "sparks": 18, "stars": 14, "flash": 22, "pop_glow": 1, "afterimage": 0.5, "ring_radius": 30, "ring_width": 3, "seed": 11 }"##,
        controls: &[
            Control { key: "streaks", label: "Gather streaks", group: "Gathering", help: "How often a streak of light rushes in to the chest.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("gathering_glow", "Gathering"),
            Control { key: "flash", label: "Flash size", group: "Pop", help: "Size of the flash when the caster pops away.", kind: ControlKind::Num { min: 8.0, max: 34.0, step: 1.0 } },
            Control { key: "bits", label: "Fragments", group: "Pop", help: "Bits of the caster that fly off and drift up.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "sparks", label: "Sparks", group: "Pop", help: "Sparks thrown out when the line bursts.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "stars", label: "Stars", group: "Pop", help: "Stars and motes scattered at the pop.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("pop_glow", "Pop"),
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

// the actor's box (it fades to a ghost and is lit in place) and the line it squeezes to; the streaks, flare, ring and
// sparkle, the light they throw; the fragments (embers that start in the box and drift up), sparks and stars thrown
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (mx, my) = (a.x + a.w / 2.0, a.y + a.h * 0.55);
    let body = cell_box(a.x, a.y, a.x + a.w, a.y + a.h).grow(1.0);
    let mut e = body;
    let mut gathering = body;
    if o.num("streaks") > 0.0 {
        let streaks = reach(mx, my, STREAK_D[1] + STREAK_TAIL);
        e = e.union(streaks);
        gathering = gathering.union(streaks);
    }
    let line = cell_box(mx - 1.0, my - (a.h / 2.0 + 5.0), mx + 1.0, my + (a.h / 2.0 + 5.0));
    e = e.union(line);
    let mut pop = body.union(line).union(reach(mx, my, o.num("flash") + 2.0));
    e = e.union(pop);
    let ring = RING_R0 + o.num("ring_radius");
    e = e.union(ellipse_reach(0.0, 0.0, ring, ring * RING_TILT));
    if o.num("bits") > 0.0 {
        let f = Fly::at(mx, a.y + 2.0, BIT_LIFE[1]).x(-BIT_X, BIT_X).y(0.0, a.h - 4.0).speed([-BIT_VX[1], BIT_VX[1]], BIT_VY);
        let bits = drift(&f, EMBER.ax, EMBER.ay, EMBER.drag, EMBER.drag).grow(BIT_BIG + 1.0);
        e = e.union(bits);
        pop = pop.union(bits);
    }
    if o.num("sparks") > 0.0 {
        let sparks = spark(&Fly::at(mx, my, SPARK_LIFE[1]).polar([0.0, TAU], SPARK_V).push([0.0; 2], [-SPARK_LIFT; 2]), 0.0);
        e = e.union(sparks);
        pop = pop.union(sparks);
    }
    if o.num("stars") > 0.0 {
        let v = STAR_V[1];
        let f = Fly::at(mx, my, STAR_LIFE[1]).speed([-v, v], [-v * STAR_FLAT - STAR_LIFT, v * STAR_FLAT - STAR_LIFT]);
        let stars = twinkle(&f, STAR_SIZE[1]).union(mote(&f, STAR_SIZE[1]));
        e = e.union(stars);
        pop = pop.union(stars);
    }
    // the floor's pool has no source drawn there: it stays a glow, at the pop's strength
    e = e.union(glow_reach(0.0, -1.0, FLOOR_GLOW.0, FLOOR_GLOW.1 * o.num("pop_glow")));
    e = e.union(halo_reach(gathering, GATHERING_PX, o.num("gathering_glow")));
    e.union(halo_reach(pop, POP_PX, o.num("pop_glow")))
}

struct BlinkOut {
    c: Vec<u32>,
    r: Rng,
    a: Actor,
    sh: Vec<u8>,
    ps: Particles,
    // the glow of the gathering and of the pop
    glow: [f64; 2],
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
    let mut ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
        ..Default::default()
    });
    let glow = [o.num("gathering_glow"), o.num("pop_glow")];
    // the streaks gather; the fragments, sparks, stars and motes are the pop's
    ps.glow[P::STREAK as usize] = glow[0];
    for k in [P::EMBER, P::SPARK, P::STAR, P::MOTE] {
        ps.glow[k as usize] = glow[1];
    }
    let mx = a.x + a.w / 2.0;
    let my = a.y + a.h * 0.55;
    let cols = [WHITE, c[6], c[6], c[5], c[4]];
    Box::new(BlinkOut {
        c,
        r,
        a,
        sh,
        ps,
        glow,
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
            let dd = r.range(STREAK_D[0], STREAK_D[1]);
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
        }
        if !self.popped && t >= POP {
            self.popped = true;
            // the line bursts: bits of the character fly off and drift up, sparks and stars scatter
            for _ in 0..self.bits {
                let y = a.y + r.range(2.0, a.h - 2.0);
                let s = r.sign();
                let x = mx + r.range(-BIT_X, BIT_X);
                let vx = s * r.range(BIT_VX[0], BIT_VX[1]);
                let vy = r.range(BIT_VY[0], BIT_VY[1]);
                let life = r.range(BIT_LIFE[0], BIT_LIFE[1]);
                let col = r.pick(&self.cols);
                let size = if r.chance(0.3) { BIT_BIG } else { 1.0 };
                self.ps.spawn(P::EMBER, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            for _ in 0..self.sparks {
                let an = r.range(0.0, TAU);
                let sp = r.range(SPARK_V[0], SPARK_V[1]);
                let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                self.ps.spawn(P::SPARK, mx, my, js::cos(an) * sp, js::sin(an) * sp - SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            for i in 0..self.stars {
                let an = r.range(0.0, TAU);
                let sp = r.range(STAR_V[0], STAR_V[1]);
                let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                let col = r.pick(&[WHITE, c[6], c[5]]);
                let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                self.ps.spawn(if i % 2 != 0 { P::STAR } else { P::MOTE }, mx, my, js::cos(an) * sp, js::sin(an) * sp * STAR_FLAT - STAR_LIFT, life, col, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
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
            band(p, 0.0, 0.0, RING_R0 + self.ring * ease::out_cubic(k), RING_TILT, js::max(1.0, self.ring_w * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], |g| js::sin(g) < 0.0, k < 0.25);
        }
        if t < POP + 0.3 {
            p.glow(0.0, -1.0, FLOOR_GLOW.0, c[5], FLOOR_GLOW.1 * (if t < OUT { t / OUT } else { 1.0 - clamp((t - POP) / 0.3, 0.0, 1.0) }) * self.glow[1]);
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, a, mx, my) = (&self.c, self.t, &self.a, self.mx, self.my);
        let f = (t * 30.0).floor();
        if t < OUT {
            // the body brightens and an outline of light crackles round it, thicker as it gathers
            let k = t / OUT;
            p.glowing(self.glow[0], |p| {
                let mut y = 0.0;
                while y < a.h {
                    let mut x = 0.0;
                    while x < a.w {
                        if self.inside(x, y) {
                            // the body fills with light: its lit pixels most
                            p.dot(a.x + x, a.y + y, c[6], k * k * (if self.sh[(y * a.w + x) as usize] == 1 { 0.3 } else { 0.75 }));
                        } else if (self.inside(x - 1.0, y) || self.inside(x + 1.0, y) || self.inside(x, y - 1.0) || self.inside(x, y + 1.0)) && rand!(x, y, f) < 0.25 + 0.65 * k {
                            p.px(a.x + x, a.y + y, if k > 0.6 && rand!(x, y, 7) < 0.5 { WHITE } else { c[6] });
                        }
                        x += 1.0;
                    }
                    y += 1.0;
                }
            });
        } else if t < OUT + 0.05 {
            p.glowing(self.glow[1], |p| squeezed(p, a, &self.sh, 1.0, WHITE, c[6], 1.0, 0.0));
        } else if t < OUT + SQUEEZE {
            // squeezed into a line
            let q = ease::in_cubic((t - OUT - 0.05) / (SQUEEZE - 0.05));
            p.glowing(self.glow[1], |p| squeezed(p, a, &self.sh, 1.0 - q, WHITE, c[6], 1.0, 0.0));
        } else if t < POP {
            // the line shrinks to a point
            let q = (t - OUT - SQUEEZE) / COLLAPSE;
            let hh = (a.h / 2.0 + 2.0) * (1.0 - ease::in_quad(q));
            p.glowing(self.glow[1], |p| {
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
            });
        }
        if (POP..POP + 0.22).contains(&t) {
            let q = (t - POP) / 0.22;
            p.glowing(self.glow[1], |p| {
                flare(p, mx, my, self.flash * js::pow(1.0 - q, 1.5) + 2.0, 1.0 - q, c);
                if q < 0.3 {
                    p.circle(mx, my, 4.0 * (1.0 - q / 0.3) + 1.0, WHITE, 1.0);
                }
            });
        }
        let k = (t - POP) / 0.5;
        if (0.0..1.0).contains(&k) {
            band(p, 0.0, 0.0, RING_R0 + self.ring * ease::out_cubic(k), RING_TILT, js::max(1.0, self.ring_w * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], |g| js::sin(g) >= 0.0, k < 0.25);
        }
        if t > POP && t < POP + 0.3 {
            p.glowing(self.glow[1], |p| sparkle(p, mx, my - 1.0, 3.0, c[6], c[5], 0.0));
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
    }
}
