// The release (a white disc, a cross, two rings, a big light and a spray of motes and stars) is adapted from
// Sprite Fusion's open-source energy charge (https://www.spritefusion.com/pixel-art-vfx/energy),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::sigil;
use pixelfx::core::bounds::{cell_box, drift, glow_radius, glow_reach, halo_reach, mote, reach, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const CY: f64 = -28.0;
const GATHER: f64 = 0.22;
// what reaches: the gathering streaks (distance, flattening, tail) and the ball they gather in, the floor's pool of
// light under the burst, the runes (speed, share thrown down and up, drag, lift, when they pop: base, per rune,
// spread; sigil radius), what each rune sheds and pops into, and the release's spray (speed, share thrown down, life,
// size) and sparks; the pixels of each light source that can sit within one block of the halo's cells: the gathering,
// the blast and the runes
const STREAK_D: [f64; 2] = [24.0, 52.0];
const STREAK_FLAT: f64 = 0.85;
const STREAK_TAIL: f64 = 7.0;
const BALL_R: f64 = 24.0;
const GATHER_PX: f64 = 150.0;
const BLAST_PX: f64 = 700.0;
const RUNES_PX: f64 = 150.0;
const FLOOR_GLOW: (f64, f64) = (50.0, 0.3);
const RUNE_V: [f64; 2] = [150.0, 210.0];
const RUNE_DOWN: f64 = 0.42;
const RUNE_UP: f64 = 0.85;
const RUNE_DRAG: f64 = 4.2;
const RUNE_LIFT: f64 = 8.0;
const RUNE_POP: (f64, f64, f64) = (0.42, 0.065, 0.05);
const SIGIL_R: f64 = 5.0;
const FLARE_ARM: f64 = 7.0;
const SHED_V: f64 = 10.0;
const SHED_BACK: f64 = 0.2;
const SHED_UP: f64 = 25.0;
const SHED_LIFE: f64 = 0.4;
const POP_R: f64 = 13.0;
const POP_SPARK_V: [f64; 2] = [70.0, 200.0];
const POP_SPARK_LIFT: f64 = 40.0;
const POP_SPARK_LIFE: f64 = 0.4;
const POP_STAR_V: [f64; 2] = [20.0, 80.0];
const POP_STAR_LIFT: f64 = 20.0;
const POP_STAR_LIFE: f64 = 0.6;
const POP_STAR_SIZE: f64 = 1.6;
const SPRAY_V: [f64; 2] = [100.0, 250.0];
const SPRAY_DOWN: f64 = 0.45;
const SPRAY_LIFE: f64 = 0.55;
const SPRAY_SIZE: f64 = 1.8;
const SPARK_V: [f64; 2] = [130.0, 280.0];
const SPARK_LIFE: f64 = 0.45;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Mana burst",
        desc: "Energy rushes into a point and blows out in a white flash and rings, flinging glowing runes that flare and pop into sparks one after another.",
        tags: &["arcane", "burst", "mana", "rune", "nova", "magic", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: 1.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "streaks": 2, "gather_glow": 1, "flash": 30, "ring": 62, "spray": 96, "sparks": 20, "blast_glow": 1, "runes": 9, "throw": 1, "pop_sparks": 9, "pop_stars": 5, "runes_glow": 1, "seed": 9 }"##,
        controls: &[
            Control { key: "streaks", label: "Gather streaks", group: "Gather", help: "Streaks of light rushing into the point each frame.", kind: ControlKind::Count { min: 0, max: 5 } },
            Control::glow("gather_glow", "Gather"),
            Control { key: "flash", label: "Flash size", group: "Blast", help: "Size of the white flash at release.", kind: ControlKind::Num { min: 10.0, max: 45.0, step: 1.0 } },
            Control { key: "ring", label: "Shock ring", group: "Blast", help: "How far the big ring spreads.", kind: ControlKind::Num { min: 20.0, max: 80.0, step: 1.0 } },
            Control { key: "spray", label: "Motes and stars", group: "Blast", help: "Motes and stars sprayed out of the burst.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "sparks", label: "Sparks", group: "Blast", help: "Sparks flung out of the burst.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "runes", label: "Runes", group: "Runes", help: "Glowing runes flung out round the burst.", kind: ControlKind::Count { min: 1, max: 12 } },
            Control { key: "throw", label: "Rune throw", group: "Runes", help: "How hard the runes are thrown out.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "pop_sparks", label: "Pop sparks", group: "Runes", help: "Sparks each rune pops into.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "pop_stars", label: "Pop stars", group: "Runes", help: "Stars and motes each rune pops into.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("runes_glow", "Runes"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// the burst: the flash and flare, the rings (the bigger at `4 + ring`) round the point; the runes' flights (drag and a
// slight rise, from the point, until the last has popped), a pop's flare and ring round them and what they shed and
// pop into; the streaks, the spray and the sparks of the release, and the light they throw
fn extent(o: &Opts) -> Extent {
    let (throw, runes, ring) = (o.num("throw"), o.num("runes"), o.num("ring"));
    let mut blast = reach(0.0, CY, o.num("flash") + 4.0).union(reach(0.0, CY, 4.0 + ring)).union(reach(0.0, CY, 14.0));
    let mut gather = reach(0.0, CY, BALL_R);
    // the floor's pool has no source drawn there: it stays a glow, at the blast's strength
    let mut e = glow_reach(0.0, -1.0, FLOOR_GLOW.0, FLOOR_GLOW.1 * o.num("blast_glow"));
    if o.num("streaks") > 0.0 {
        gather = gather.union(cell_box(-STREAK_D[1], CY - STREAK_D[1] * STREAK_FLAT, STREAK_D[1], -2.0).grow(STREAK_TAIL));
    }
    let v = RUNE_V[1] * throw;
    let life = RUNE_POP.0 + RUNE_POP.1 * (runes - 1.0) + RUNE_POP.2;
    let flight = drift(&Fly::at(0.0, CY, life).speed([-v, v], [-v * RUNE_UP, v * RUNE_DOWN]), [0.0; 2], [-RUNE_LIFT; 2], RUNE_DRAG, RUNE_DRAG);
    let at = |life: f64| Fly::at(-flight.l, -flight.t, life).x(0.0, flight.l + flight.r).y(0.0, flight.t + flight.b);
    let near = glow_radius(4.0 + 2.0 * FLARE_ARM, 0.5).max(SIGIL_R).max(POP_R);
    let mut runes_src = flight.grow(near + 0.5);
    let s = SHED_BACK * v + SHED_V;
    runes_src = runes_src.union(mote(&at(SHED_LIFE).speed([-s, s], [-s - SHED_UP, s]), 0.5));
    if o.num("pop_sparks") > 0.0 {
        runes_src = runes_src.union(spark(&at(POP_SPARK_LIFE).polar([0.0, TAU], POP_SPARK_V).push([0.0; 2], [-POP_SPARK_LIFT; 2]), 0.0));
    }
    if o.num("pop_stars") > 0.0 {
        let u = POP_STAR_V[1];
        let f = at(POP_STAR_LIFE).speed([-u, u], [-u - POP_STAR_LIFT, u - POP_STAR_LIFT]);
        runes_src = runes_src.union(twinkle(&f, POP_STAR_SIZE)).union(mote(&f, POP_STAR_SIZE));
    }
    if o.num("spray") > 0.0 {
        let u = SPRAY_V[1];
        let f = Fly::at(0.0, CY, SPRAY_LIFE).speed([-u, u], [-u, u * SPRAY_DOWN]);
        blast = blast.union(twinkle(&f, SPRAY_SIZE)).union(mote(&f, SPRAY_SIZE));
    }
    if o.num("sparks") > 0.0 {
        blast = blast.union(spark(&Fly::at(0.0, CY, SPARK_LIFE).polar([0.0, TAU], SPARK_V), 0.0));
    }
    e = e.union(gather).union(blast).union(runes_src);
    e = e.union(halo_reach(gather, GATHER_PX, o.num("gather_glow"))).union(halo_reach(blast, BLAST_PX, o.num("blast_glow")));
    e.union(halo_reach(runes_src, RUNES_PX, o.num("runes_glow")))
}

struct Rune {
    g: f64,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    pop: f64,
    popped: bool,
    ph: f64,
}
struct Pop {
    t: f64,
    x: f64,
    y: f64,
}

struct ManaBurst {
    c: Vec<u32>,
    r: Rng,
    // the streaks, spray and sparks of the burst, and what the runes shed and pop into
    ps: Particles,
    rune_ps: Particles,
    // the glow of the gathering, the blast and the runes
    glow: [f64; 3],
    runes: Vec<Rune>,
    pops: Vec<Pop>,
    t: f64,
    released: bool,
    streaks: usize,
    spray: usize,
    sparks: usize,
    pop_sparks: usize,
    pop_stars: usize,
    ring: f64,
    flash: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let make = || {
        Particles::new(ParticlesOpts {
            rng: Some(r.clone()),
            ground: Some(Box::new(|_| 0.0)),
            sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
            ..Default::default()
        })
    };
    let (mut ps, mut rune_ps) = (make(), make());
    let glow = [o.num("gather_glow"), o.num("blast_glow"), o.num("runes_glow")];
    ps.glow[P::STREAK as usize] = glow[0];
    for k in [P::MOTE, P::STAR, P::SPARK] {
        ps.glow[k as usize] = glow[1];
        rune_ps.glow[k as usize] = glow[2];
    }
    // the runes: flung out round the burst, slowing hard, bobbing while they burn, each popping in its turn
    let n = o.num("runes") as usize;
    let throw = o.num("throw");
    let runes = (0..n)
        .map(|i| {
            let fi = i as f64;
            let a = (fi / n as f64) * TAU + r.range(-0.25, 0.25) - PI / 2.0;
            let sp = r.range(RUNE_V[0], RUNE_V[1]) * throw;
            // thrown less far downward, so the low ones stay clear of the floor
            let pop = GATHER + RUNE_POP.0 + fi * RUNE_POP.1 + r.range(0.0, RUNE_POP.2);
            let ph = r.range(0.0, TAU);
            Rune { g: fi, x: 0.0, y: CY, vx: js::cos(a) * sp, vy: js::sin(a) * sp * (if js::sin(a) > 0.0 { RUNE_DOWN } else { RUNE_UP }), pop, popped: false, ph }
        })
        .collect();
    Box::new(ManaBurst {
        c,
        r,
        ps,
        rune_ps,
        glow,
        runes,
        pops: Vec::new(),
        t: 0.0,
        released: false,
        streaks: o.num("streaks") as usize,
        spray: o.num("spray") as usize,
        sparks: o.num("sparks") as usize,
        pop_sparks: o.num("pop_sparks") as usize,
        pop_stars: o.num("pop_stars") as usize,
        ring: o.num("ring"),
        flash: o.num("flash"),
    })
}

impl Sim for ManaBurst {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r) = (&self.c, &self.r);
        if t < GATHER - 0.03 {
            // the gather: streaks rush in from all round
            for _ in 0..self.streaks {
                let a = r.range(0.0, TAU);
                let d = r.range(STREAK_D[0], STREAK_D[1]);
                let tt = r.range(0.12, 0.18);
                let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
                let x = js::cos(a) * d;
                let y = js::min(-2.0, CY + js::sin(a) * d * STREAK_FLAT);
                let l = js::hypot(x, y - CY);
                let l = if l == 0.0 { 1.0 } else { l };
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                self.ps.spawn(P::STREAK, x, y, (-x / l) * v, ((CY - y) / l) * v, tt, col, 1.0, 0.0, 0);
            }
        }
        if t >= GATHER && !self.released {
            self.released = true;
            // a spray of motes and stars, thrown less hard at the floor
            for _ in 0..self.spray {
                let a = r.range(0.0, TAU);
                let sp = r.range(SPRAY_V[0], SPRAY_V[1]);
                let dn = if js::sin(a) > 0.0 { SPRAY_DOWN } else { 1.0 };
                let k = if r.chance(0.65) { P::MOTE } else { P::STAR };
                let life = r.range(0.25, 0.55);
                let col = r.pick(&[WHITE, c[6], c[5]]);
                let size = r.range(0.8, 1.8);
                self.ps.spawn(k, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp * dn, life, col, size, 0.0, 0);
            }
            for _ in 0..self.sparks {
                let a = r.range(0.0, TAU);
                let sp = r.range(SPARK_V[0], SPARK_V[1]);
                let life = r.range(0.2, 0.45);
                self.ps.spawn(P::SPARK, 0.0, CY, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if self.released {
            for ru in self.runes.iter_mut() {
                if ru.popped {
                    continue;
                }
                ru.vx -= ru.vx * RUNE_DRAG * dt;
                ru.vy -= ru.vy * RUNE_DRAG * dt + RUNE_LIFT * dt;
                ru.x += ru.vx * dt;
                ru.y += ru.vy * dt;
                if r.chance(0.35) {
                    let x = ru.x + r.range(-1.5, 1.5);
                    let vx = ru.vx * SHED_BACK + r.range(-SHED_V, SHED_V);
                    let vy = ru.vy * SHED_BACK - r.range(5.0, SHED_UP);
                    let life = r.range(0.2, 0.4);
                    self.rune_ps.spawn(P::MOTE, x, ru.y, vx, vy, life, c[5], 0.5, 0.0, 0);
                }
                if t >= ru.pop {
                    ru.popped = true;
                    self.pops.push(Pop { t, x: ru.x, y: ru.y });
                    for _ in 0..self.pop_sparks {
                        let a = r.range(0.0, TAU);
                        let sp = r.range(POP_SPARK_V[0], POP_SPARK_V[1]);
                        let life = r.range(0.15, POP_SPARK_LIFE);
                        self.rune_ps.spawn(P::SPARK, ru.x, ru.y, js::cos(a) * sp, js::sin(a) * sp - POP_SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
                    }
                    for i in 0..self.pop_stars {
                        let a = r.range(0.0, TAU);
                        let sp = r.range(POP_STAR_V[0], POP_STAR_V[1]);
                        let life = r.range(0.3, POP_STAR_LIFE);
                        let col = r.pick(&[WHITE, c[6]]);
                        let size = r.range(0.8, POP_STAR_SIZE);
                        self.rune_ps.spawn(if i % 2 != 0 { P::STAR } else { P::MOTE }, ru.x, ru.y, js::cos(a) * sp, js::sin(a) * sp - POP_STAR_LIFT, life, col, size, 0.0, 0);
                    }
                }
            }
        }
        self.ps.update(dt);
        self.rune_ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        // the floor beneath catches the burst
        let t = self.t;
        let k = if t < GATHER { 0.4 * (t / GATHER) } else { js::max(0.0, 1.0 - (t - GATHER) / 1.1) };
        if k > 0.0 {
            p.glow(0.0, -1.0, FLOOR_GLOW.0, self.c[4], FLOOR_GLOW.1 * k * self.glow[1]);
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let (ring, rk) = (self.ring, self.ring / 62.0);
        if t < GATHER {
            // the point it gathers into: a swelling ball with a white heart
            let k = t / GATHER;
            let r = 1.0 + 3.5 * k * k;
            let q = clamp((t - GATHER * 0.35) / (GATHER * 0.65), 0.0, 1.0);
            p.glowing(self.glow[0], |p| {
                p.circle(0.0, CY, r + 1.2, c[4], 1.0);
                p.circle(0.0, CY, r, c[6], 1.0);
                p.circle(0.0, CY, r * 0.5, WHITE, 1.0);
                if q > 0.0 && q < 1.0 {
                    p.ring(0.0, CY, r + 2.0 + 16.0 * (1.0 - ease::out_cubic(q)), 1.0, if q > 0.6 { WHITE } else { c[6] }, 1.0 - q * 0.5);
                }
            });
        } else {
            let q = (t - GATHER) / 0.6;
            if q < 1.0 {
                let e = ease::out_cubic(q);
                p.glowing(self.glow[1], |p| {
                    if q < 0.12 {
                        p.circle(0.0, CY, 12.0 * (1.0 - q / 0.12) + 2.0, c[5], 1.0);
                        p.circle(0.0, CY, 12.0 * (1.0 - q / 0.12), WHITE, 1.0);
                    }
                    if q < 0.32 {
                        flare(p, 0.0, CY, self.flash * (1.0 - q / 0.32) + 4.0, 1.0 - q / 0.32, c);
                    }
                    // the rings, cut off where they meet the floor
                    p.ring(0.0, CY, 4.0 + ring * e, js::max(1.0, 5.0 * (1.0 - q)), if q < 0.2 { WHITE } else { c[6] }, |_v: f64, ang: f64| {
                        if CY + js::sin(ang) * (4.0 + ring * e) > 0.0 {
                            0.0
                        } else {
                            1.2 - q
                        }
                    });
                    p.ring(0.0, CY, 2.0 + 38.0 * rk * ease::out_cubic(js::min(1.0, q * 1.4)), js::max(1.0, 2.0 * (1.0 - q)), c[5], |_v: f64, ang: f64| {
                        if CY + js::sin(ang) * 40.0 * rk > 0.0 {
                            0.0
                        } else {
                            1.0 - q
                        }
                    });
                });
            }
        }
        // the runes: white as they fly, settling to lilac, flaring white just before they pop
        for ru in &self.runes {
            if !self.released || ru.popped {
                continue;
            }
            let left = ru.pop - t;
            let hot = t - GATHER < 0.08 || left < 0.06;
            let bob = js::sin(t * 9.0 + ru.ph) * 0.6;
            p.glowing(self.glow[2] * if hot { 1.0 } else { 0.5 }, |p| {
                sigil(p, ru.g, ru.x, ru.y + bob, if hot { WHITE } else { c[6] }, 1.0, if hot { c[4] } else { c[3] });
                if left < 0.06 {
                    sparkle(p, ru.x, ru.y + bob, 3.0 + (FLARE_ARM - 3.0) * (1.0 - left / 0.06), c[6], c[5], 0.0);
                }
            });
        }
        // each pop: a small flare and a ring
        for q in &self.pops {
            let k = (t - q.t) / 0.32;
            if k >= 1.0 {
                continue;
            }
            p.glowing(self.glow[2], |p| {
                if k < 0.35 {
                    flare(p, q.x, q.y, 11.0 * (1.0 - k / 0.35) + 2.0, 1.0 - k / 0.35, c);
                }
                p.ring(q.x, q.y, 2.0 + 11.0 * ease::out_cubic(k), js::max(1.0, 2.0 * (1.0 - k)), if k < 0.3 { WHITE } else { c[6] }, 1.15 - k);
            });
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
        p.glowing(1.0, |p| self.rune_ps.draw(p, None));
    }
}
