// The column of light (banded across, strands wandering in it, pulses and halos climbing it, stars thrown off,
// rings shocking out across the floor) is adapted from Sprite Fusion's open-source holy light
// (https://www.spritefusion.com/pixel-art-vfx/holy-light), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bayer, floor_ring, glyph};
use pixelfx::core::bounds::{cell_box, drift, ellipse_reach, glow_radius, glow_reach, mote, reach, spark, twinkle, Fly, EMBER};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

// the circle on the floor (plane px; the floor squashes depth by SY), the column, the beats
const R: f64 = 40.0;
const R2: f64 = 35.0;
const RI: f64 = 24.0;
const RR: f64 = 30.0;
const SY: f64 = 0.3;
const PEN: [f64; 2] = [0.04, 0.42];
const PEN2: [f64; 2] = [0.1, 0.48];
const INNER: [f64; 2] = [0.3, 0.6];
const STAR: [f64; 2] = [0.52, 0.88];
const RUNES: [f64; 2] = [0.9, 1.3];
const FLASH: f64 = 1.52;
const BREAK: f64 = 2.42;
const GONE: f64 = 3.45;
const END: f64 = 3.9;

// what reaches: the runes (rise, its overshoot, the sparkle and glow on them), the column (how far it swells at the
// flash and at its foot, the glow along it: radius per width, radius added, strength), the halos (width, growth,
// flattening, climb), glows at the foot and high up, the thread's glows (the tip stops short of the top), the shock
// (outer radius in rings), lights (height, radius, strength), the flash, the pens, and the floor glows; and what flies:
// the pens' glitter, light gathering, sparks, stars, twinkles, glints, the column's stars and motes, and the break-up
const FLASH_LEVEL: f64 = 1.2;
const RUNE_RISE: f64 = 3.0;
const RUNE_OVERSHOOT: f64 = 2.4;
const RUNE_SPARK: f64 = 4.0;
const RUNE_GLOW: f64 = 8.0;
const SURGE: f64 = 0.38;
const FOOT: f64 = 0.5;
const COLUMN_GLOW: (f64, f64, f64) = (2.4, 6.0, 0.3);
const HALO: (f64, f64) = (1.4, 0.35);
const HALO_FLAT: f64 = 0.3;
const HALO_RISE: f64 = 120.0;
const FOOT_GLOW: (f64, f64) = (34.0, 0.45);
const HIGH_GLOW: (f64, f64) = (70.0, 0.25);
const THREAD_TIP: f64 = 10.0;
const THREAD_GLOW: [(f64, f64); 2] = [(9.0, 0.5), (24.0, 0.4)];
const SHOCK: f64 = 2.0;
const LIGHT_HIGH: (f64, f64, f64) = (56.0, 104.0, 0.9);
const LIGHT_LOW: (f64, f64, f64) = (5.0, 36.0, 0.8);
const FLASH_GLOW: (f64, f64, f64) = (26.0, 56.0, 0.5);
const PEN_GLOW: (f64, f64) = (7.0, 0.45);
const FLOOR: (f64, f64) = (1.3, 0.28);
const SIDE: (f64, f64, f64) = (0.6, 0.7, 0.12);
const GLITTER_VX: f64 = 12.0;
const GLITTER_VY: [f64; 2] = [8.0, 30.0];
const GLITTER_LIFE: f64 = 0.55;
const GATHER: [f64; 2] = [0.7, 1.1];
const FLASH_SPARK_V: [f64; 2] = [80.0, 175.0];
const FLASH_SPARK_X: f64 = 0.5;
const FLASH_SPARK_RISE: [f64; 2] = [30.0, 180.0];
const FLASH_SPARK_LIFE: f64 = 0.7;
const STAR_Y: [f64; 2] = [1.0, 6.0];
const STAR_VX: f64 = 20.0;
const STAR_RISE: [f64; 2] = [40.0, 130.0];
const STAR_LIFE: f64 = 1.1;
const STAR_SIZE: f64 = 2.3;
const TWINKLE_X: f64 = 14.0;
const TWINKLE_Y: [f64; 2] = [1.0, 4.0];
const TWINKLE_V: [f64; 2] = [50.0, 140.0];
const TWINKLE_RISE: [f64; 2] = [10.0, 90.0];
const TWINKLE_LIFE: f64 = 0.95;
const TWINKLE_SIZE: f64 = 2.2;
const GLINT_RISE: [f64; 2] = [2.0, 8.0];
const GLINT_LIFE: f64 = 0.45;
const GLINT_SIZE: f64 = 2.0;
const COLUMN_STAR_X: f64 = 1.5;
const COLUMN_STAR_Y: f64 = 120.0;
const COLUMN_STAR_VX: f64 = 10.0;
const COLUMN_STAR_RISE: [f64; 2] = [30.0, 85.0];
const COLUMN_STAR_LIFE: f64 = 1.1;
const COLUMN_STAR_SIZE: f64 = 2.0;
const COLUMN_MOTE_X: f64 = 0.8;
const COLUMN_MOTE_Y: f64 = 50.0;
const COLUMN_MOTE_RISE: [f64; 2] = [160.0, 300.0];
const COLUMN_MOTE_LIFE: f64 = 0.35;
const BREAK_X: f64 = 0.9;
const BREAK_Y: f64 = 0.8;
const BREAK_VX: f64 = 12.0;
const BREAK_RISE: [f64; 2] = [8.0, 40.0];
const BREAK_LIFE: f64 = 1.15;
const BREAK_SIZE: f64 = 2.4;
const CRUMB_X: f64 = 0.7;
const CRUMB_Y: f64 = 0.78;
const CRUMB_VX: f64 = 8.0;
const CRUMB_RISE: [f64; 2] = [10.0, 50.0];
const CRUMB_LIFE: f64 = 0.9;
const CRUMB_SIZE: f64 = 1.8;
const CRUMB_MOTE_X: f64 = 0.5;
const CRUMB_MOTE_Y: f64 = 0.7;
const CRUMB_MOTE_RISE: [f64; 2] = [60.0, 140.0];
const CRUMB_MOTE_LIFE: f64 = 0.4;
const PUFF_JIT: f64 = 2.0;
const PUFF_UP: f64 = 5.0;
const PUFF_VX: f64 = 14.0;
const PUFF_RISE: [f64; 2] = [10.0, 40.0];
const PUFF_LIFE: f64 = 0.55;
const PUFF_SIZE: f64 = 1.6;

// the floor's rings, the runes at their highest, the column at its widest (swelled at the flash and at its foot) with
// the glows along it, the halos, thread and glows, the shock, lights, flash, pens and floor glows; and everything
// thrown, scanned as free flyers (the pens' glitter as embers; the light that gathers stays in the ring's box)
fn geometry(o: &Opts) -> Geometry {
    let sz = o.num("radius");
    let (w, top) = (o.num("column_width"), o.num("column_height"));
    let (ro, rn) = (R * sz, RR * sz);
    let rise = (0..=100).map(|i| RUNE_RISE * ease::out_back_s(i as f64 / 100.0, RUNE_OVERSHOOT)).fold(0.0, f64::max);
    let mut e = ellipse_reach(0.0, 0.0, ro + 1.0, ro * SY + 1.0);
    e = e.union(ellipse_reach(0.0, 0.0, ro, ro * SY).grow(glow_radius(4.0 + 2.0 * 2.0, 0.5).max(glow_radius(PEN_GLOW.0, PEN_GLOW.1))));
    let rune_glow = glow_radius(4.0 + 2.0 * js::round(RUNE_SPARK + 1.0), 0.5).max(glow_radius(RUNE_GLOW, 0.3 + 0.3 * FLASH_LEVEL));
    e = e.union(ellipse_reach(0.0, -(rise + 3.5), rn, rn * SY).grow(rune_glow)).union(ellipse_reach(0.0, 0.0, rn, rn * SY).grow(6.0));
    let ww = w * (1.0 + SURGE) * (1.0 + FOOT);
    e = e.union(cell_box(-ww * 1.3 - 1.0, -top, ww * 1.3 + 1.0, 3.0));
    // a glow sits at a height below `top - 8 - ww * 2.4`, so the higher it is the smaller it is: the top is that of the
    // smallest
    let wide = glow_radius(ww * COLUMN_GLOW.0 + COLUMN_GLOW.1, COLUMN_GLOW.2) + 0.5;
    e = e.union(Extent::new(wide, top - 8.0 + glow_radius(COLUMN_GLOW.1, COLUMN_GLOW.2) + 0.5, wide, 3.0 + wide));
    if o.num("halos") > 0.0 {
        let rx = w * HALO.0 * (1.0 + HALO.1);
        e = e.union(cell_box(-rx, -3.0 - HALO_RISE - rx * HALO_FLAT, rx, -3.0 + rx * HALO_FLAT).grow(1.0));
    }
    e = e.union(glow_reach(0.0, -4.0, FOOT_GLOW.0, FOOT_GLOW.1)).union(glow_reach(0.0, -60.0, HIGH_GLOW.0, HIGH_GLOW.1));
    e = e.union(glow_reach(0.0, -(top - THREAD_TIP), THREAD_GLOW[0].0, THREAD_GLOW[0].1)).union(glow_reach(0.0, -6.0, THREAD_GLOW[1].0, THREAD_GLOW[1].1));
    e = e.union(ellipse_reach(0.0, 0.0, ro * SHOCK, ro * SHOCK * SY));
    for (up, r, k) in [LIGHT_HIGH, LIGHT_LOW] {
        e = e.union(glow_reach(0.0, -up, r, k));
    }
    e = e.union(reach(0.0, -8.0, o.num("flash") + 1.0)).union(glow_reach(0.0, -FLASH_GLOW.0, FLASH_GLOW.1, FLASH_GLOW.2));
    e = e.union(glow_reach(0.0, 0.0, ro * FLOOR.0, FLOOR.1 * FLASH_LEVEL));
    for s in [-1.0, 1.0] {
        e = e.union(glow_reach(s * ro * SIDE.0, 1.0, ro * SIDE.1, SIDE.2 * FLASH_LEVEL));
    }
    // pens' glitter, from the rings and the hexagram, and the light gathering along the floor
    let f = Fly::at(0.0, -1.0, GLITTER_LIFE).x(-ro, ro).y(-ro * SY, ro * SY).speed([-GLITTER_VX, GLITTER_VX], [-GLITTER_VY[1], -GLITTER_VY[0]]);
    e = e.union(drift(&f, EMBER.ax, EMBER.ay, EMBER.drag, EMBER.drag).grow(glow_radius(4.0, 0.35) + 1.0));
    e = e.union(ellipse_reach(0.0, -1.0, ro * GATHER[1], ro * GATHER[1] * SY).grow(8.0));
    if o.num("flash_sparks") > 0.0 {
        let f = Fly::at(0.0, -1.0, FLASH_SPARK_LIFE).x(-ro * FLASH_SPARK_X, ro * FLASH_SPARK_X).speed([-FLASH_SPARK_V[1], FLASH_SPARK_V[1]], [-FLASH_SPARK_RISE[1], -FLASH_SPARK_RISE[0]]);
        e = e.union(spark(&f, 0.0));
    }
    if o.num("stars") > 0.0 {
        let f = Fly::at(0.0, 0.0, STAR_LIFE).x(-ro, ro).y(-STAR_Y[1], -STAR_Y[0]).speed([-STAR_VX, STAR_VX], [-STAR_RISE[1], -STAR_RISE[0]]);
        e = e.union(twinkle(&f, STAR_SIZE));
    }
    if o.num("twinkles") > 0.0 {
        let f = Fly::at(0.0, 0.0, TWINKLE_LIFE).x(-TWINKLE_X, TWINKLE_X).y(-TWINKLE_Y[1], -TWINKLE_Y[0]).speed([-TWINKLE_V[1], TWINKLE_V[1]], [-TWINKLE_RISE[1], -TWINKLE_RISE[0]]);
        e = e.union(twinkle(&f, TWINKLE_SIZE));
    }
    let f = Fly::at(0.0, -0.5, GLINT_LIFE).x(-ro, ro).y(-ro * SY, ro * SY).speed([0.0, 0.0], [-GLINT_RISE[1], -GLINT_RISE[0]]);
    e = e.union(twinkle(&f, GLINT_SIZE));
    let f = Fly::at(0.0, 0.0, COLUMN_STAR_LIFE).x(-COLUMN_STAR_X * w, COLUMN_STAR_X * w).y(-COLUMN_STAR_Y, 0.0).speed([-COLUMN_STAR_VX, COLUMN_STAR_VX], [-COLUMN_STAR_RISE[1], -COLUMN_STAR_RISE[0]]);
    e = e.union(twinkle(&f, COLUMN_STAR_SIZE));
    let f = Fly::at(0.0, 0.0, COLUMN_MOTE_LIFE).x(-COLUMN_MOTE_X * w, COLUMN_MOTE_X * w).y(-COLUMN_MOTE_Y, 0.0).speed([0.0, 0.0], [-COLUMN_MOTE_RISE[1], -COLUMN_MOTE_RISE[0]]);
    e = e.union(mote(&f, 0.8));
    if o.num("glints") > 0.0 {
        let f = Fly::at(0.0, 0.0, BREAK_LIFE).x(-BREAK_X * w, BREAK_X * w).y(-BREAK_Y * top, -2.0).speed([-BREAK_VX, BREAK_VX], [-BREAK_RISE[1], -BREAK_RISE[0]]);
        e = e.union(twinkle(&f, BREAK_SIZE));
    }
    let f = Fly::at(0.0, 0.0, CRUMB_LIFE).x(-CRUMB_X * w, CRUMB_X * w).y(-CRUMB_Y * top, -2.0).speed([-CRUMB_VX, CRUMB_VX], [-CRUMB_RISE[1], -CRUMB_RISE[0]]);
    e = e.union(twinkle(&f, CRUMB_SIZE));
    let f = Fly::at(0.0, 0.0, CRUMB_MOTE_LIFE).x(-CRUMB_MOTE_X * w, CRUMB_MOTE_X * w).y(-CRUMB_MOTE_Y * top, -2.0).speed([0.0, 0.0], [-CRUMB_MOTE_RISE[1], -CRUMB_MOTE_RISE[0]]);
    e = e.union(mote(&f, 0.7));
    let f = Fly::at(0.0, -PUFF_UP, PUFF_LIFE).x(-rn - PUFF_JIT, rn + PUFF_JIT).y(-rn * SY - PUFF_JIT, rn * SY + PUFF_JIT).speed([-PUFF_VX, PUFF_VX], [-PUFF_RISE[1], -PUFF_RISE[0]]);
    e.union(twinkle(&f, PUFF_SIZE)).slack().geometry()
}

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Magic circle cast",
        desc: "A circle draws itself on the floor, runes ignite one by one, it flashes, and a column of light fires up and breaks apart into glints.",
        tags: &["arcane", "magic", "circle", "rune", "cast", "column", "summon", "ground", "one-shot"],
        geometry,
        duration: END,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "radius": 1, "runes": 8, "column_width": 11, "column_height": 192, "halos": 6, "flash": 34, "flash_sparks": 36, "stars": 26, "twinkles": 34, "glints": 46, "seed": 6 }"##,
        controls: &[
            Control { key: "radius", label: "Circle size", group: "Circle", help: "Scales the circle on the floor and everything drawn on it.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "runes", label: "Runes", group: "Circle", help: "Runes standing on the circle, lit one by one.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "column_width", label: "Column width", group: "Column", help: "How wide the column of light is.", kind: ControlKind::Num { min: 5.0, max: 18.0, step: 0.5 } },
            Control { key: "column_height", label: "Column height", group: "Column", help: "How high the column fires up.", kind: ControlKind::Num { min: 80.0, max: 192.0, step: 4.0 } },
            Control { key: "halos", label: "Halos", group: "Column", help: "Rings of light climbing the column.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "flash", label: "Flash size", group: "Flash", help: "Size of the white flash as the column fires.", kind: ControlKind::Num { min: 10.0, max: 50.0, step: 1.0 } },
            Control { key: "flash_sparks", label: "Flash sparks", group: "Flash", help: "Sparks thrown sideways at the flash.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "stars", label: "Stars", group: "Flash", help: "Stars thrown up from the circle at the flash.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "twinkles", label: "Twinkles", group: "Flash", help: "Twinkles flung out low across the floor.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "glints", label: "Break-up glints", group: "Break-up", help: "Glints left when the column breaks apart.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

fn wrap_tau(a: f64) -> f64 {
    ((a % TAU) + TAU) % TAU
}
fn from_front(g: f64) -> f64 {
    js::atan2(js::sin(g - PI / 2.0), js::cos(g - PI / 2.0)).abs()
}
// when the pens pass angle g: the outer rings from the front round both sides to the back, the inner ring from
// the back all the way round
fn outer_at(g: f64, w: [f64; 2]) -> f64 {
    w[0] + (from_front(g) / PI) * (w[1] - w[0])
}
fn inner_at(g: f64) -> f64 {
    INNER[0] + (wrap_tau(g + PI / 2.0) / TAU) * (INNER[1] - INNER[0])
}
fn rune_angle(k: usize, n: usize) -> f64 {
    -PI / 2.0 + ((k as f64 + 0.5) * TAU) / n as f64
}
fn rune_lit(k: usize, n: usize) -> f64 {
    RUNES[0] + (k as f64 * (RUNES[1] - RUNES[0])) / (n as f64 - 1.0)
}
fn rune_out(k: usize) -> f64 {
    BREAK + 0.2 + k as f64 * 0.08
}

// how bright the drawn circle burns: settled while it's drawn, swelling as the runes light, white at the flash
fn level(t: f64) -> f64 {
    if t < RUNES[0] {
        return 0.55;
    }
    if t < FLASH {
        return 0.55 + 0.4 * smooth(RUNES[0], FLASH, t);
    }
    if t < FLASH + 0.07 {
        return FLASH_LEVEL;
    }
    if t < BREAK {
        return 0.92;
    }
    0.92 * (1.0 - smooth(BREAK, GONE, t))
}

struct Strand {
    o: f64,
    w: f64,
    f: f64,
}
struct Edge {
    p0: [f64; 2],
    p1: [f64; 2],
    t0: f64,
    dur: f64,
}

struct Circle {
    c: Vec<u32>,
    s: f64,
    rg: Rng,
    ps: Particles,
    lights: Lights,
    col: [u32; 5],
    strands: Vec<Strand>,
    edges: Vec<Edge>,
    t: f64,
    flashed: bool,
    broke: bool,
    out: Vec<bool>,
    sz: f64,
    n: usize,
    w: f64,
    top: f64,
    halos: usize,
    flash: f64,
    sparks: usize,
    stars: usize,
    twinkles: usize,
    glints: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let rg = Rng::new(s);
    let ps = Particles::new(ParticlesOpts {
        rng: Some(rg.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
        ..Default::default()
    });
    let col = [WHITE, c[6], c[5], c[4], c[3]];
    let strands = (0..9)
        .map(|_| {
            let o = rg.range(-0.85, 0.85);
            let w = rg.range(0.04, 0.1);
            let f = rg.range(1.0, 3.0);
            Strand { o, w, f }
        })
        .collect();
    let sz = o.num("radius");
    let ri = RI * sz;
    // the hexagram: two triangles inside the inner ring, each drawn edge by edge
    let tri = |a0: f64| -> [[f64; 2]; 3] {
        let mut out = [[0.0; 2]; 3];
        for (k, pt) in out.iter_mut().enumerate() {
            let a = a0 + (k as f64 * TAU) / 3.0;
            *pt = [js::cos(a) * ri, js::sin(a) * ri];
        }
        out
    };
    let a = tri(-PI / 2.0);
    let bt = tri(PI / 2.0);
    let mut edges = Vec::new();
    for k in 0..3 {
        for tr in [&a, &bt] {
            edges.push(Edge { p0: tr[k], p1: tr[(k + 1) % 3], t0: STAR[0] + (k as f64 * (STAR[1] - STAR[0])) / 3.0, dur: (STAR[1] - STAR[0]) / 3.0 });
        }
    }
    let n = o.num("runes") as usize;
    Box::new(Circle {
        c,
        s,
        rg,
        ps,
        lights: Lights::new(),
        col,
        strands,
        edges,
        t: 0.0,
        flashed: false,
        broke: false,
        out: vec![false; n],
        sz,
        n,
        w: o.num("column_width"),
        top: o.num("column_height"),
        halos: o.num("halos") as usize,
        flash: o.num("flash"),
        sparks: o.num("flash_sparks") as usize,
        stars: o.num("stars") as usize,
        twinkles: o.num("twinkles") as usize,
        glints: o.num("glints") as usize,
    })
}

impl Circle {
    // the circle's four radii: outer ring, second ring, inner ring, runes
    fn radii(&self) -> [f64; 4] {
        [R * self.sz, R2 * self.sz, RI * self.sz, RR * self.sz]
    }
    fn line_col(&self, lvl: f64, age: f64) -> u32 {
        let c = &self.c;
        if age < 0.05 {
            WHITE
        } else if age < 0.16 {
            c[6]
        } else if lvl > 1.0 {
            WHITE
        } else if lvl > 0.8 {
            c[6]
        } else if lvl > 0.45 {
            c[5]
        } else if lvl > 0.28 {
            c[4]
        } else {
            c[3]
        }
    }

    // a straight line on the floor plane, drawn by a pen from p0 to p1 over [t0, t0 + dur]; only the far or near part
    #[allow(clippy::too_many_arguments)]
    fn plane_line(&self, p: &mut Painter, p0: [f64; 2], p1: [f64; 2], t0: f64, dur: f64, lvl: f64, far: bool) {
        let t = self.t;
        let s = clamp((t - t0) / dur, 0.0, 1.0);
        if s <= 0.0 {
            return;
        }
        let mut u0 = 0.0;
        let mut u1 = s;
        let v0 = p0[1];
        let v1 = p1[1];
        if (v0 < 0.0) != (v1 < 0.0) {
            let uc = v0 / (v0 - v1);
            if (v0 < 0.0) == far {
                u1 = js::min(u1, uc);
            } else {
                u0 = uc;
            }
        } else if (v0 < 0.0) != far {
            return;
        }
        if u1 <= u0 {
            return;
        }
        let pt = |u: f64| [p0[0] + (p1[0] - p0[0]) * u, (v0 + (v1 - v0) * u) * SY];
        let [xa, ya] = pt(u0);
        let [xb, yb] = pt(u1);
        p.line(xa, ya, xb, yb, |q: f64| self.line_col(lvl, t - (t0 + (u0 + (u1 - u0) * q) * dur)), clamp(lvl / 0.3, 0.0, 1.0));
    }

    fn circle(&self, p: &mut Painter, far: bool) {
        let t = self.t;
        let [ro, rm, ri, _] = self.radii();
        if t >= GONE {
            return;
        }
        let lvl = level(t);
        let keep = move |g: f64| if far { js::sin(g) < 0.0 } else { js::sin(g) >= 0.0 };
        let a = clamp(lvl / 0.3, 0.0, 1.0);
        let ring = |p: &mut Painter, r: f64, when: &dyn Fn(f64) -> f64, chase: Option<&dyn Fn(f64) -> bool>| {
            floor_ring(
                p,
                0.0,
                0.0,
                r,
                SY,
                |g: f64| if chase.is_some_and(|ch| ch(g)) { WHITE } else { self.line_col(lvl, t - when(g)) },
                |g: f64| if t < when(g) { 0.0 } else { a },
                Some(&keep),
            );
        };
        // from the moment the runes start to light, two sparks of light chase round the outer ring, faster and faster
        let run = if t > RUNES[0] && t < BREAK { Some((t - RUNES[0]) * 5.0 + js::pow(t - RUNES[0], 2.0) * 4.0) } else { None };
        let chase = run.map(|run| move |g: f64| [0.0, PI].iter().any(|&o| js::atan2(js::sin(g - run - o), js::cos(g - run - o)).abs() < 0.22));
        ring(p, ro, &|g| outer_at(g, PEN), chase.as_ref().map(|f| f as &dyn Fn(f64) -> bool));
        ring(p, rm, &|g| outer_at(g, PEN2), None);
        ring(p, ri, &inner_at, None);
        // ticks across the band between the two outer rings
        for j in 0..32 {
            let g = ((j as f64 + 0.5) * TAU) / 32.0;
            if (js::sin(g) < 0.0) != far {
                continue;
            }
            let when = outer_at(g, PEN2) + 0.03;
            if t < when {
                continue;
            }
            p.line(js::cos(g) * rm, js::sin(g) * rm * SY, js::cos(g) * ro, js::sin(g) * ro * SY, self.line_col(lvl, t - when), a * (if j % 2 != 0 { 0.6 } else { 1.0 }));
        }
        for e in &self.edges {
            self.plane_line(p, e.p0, e.p1, e.t0, e.dur, lvl, far);
        }
    }

    // the runes stand on the circle; dim when the inner pen passes, lit one by one, out one by one
    fn runes(&self, p: &mut Painter, far: bool) {
        let (c, t) = (&self.c, self.t);
        let rn = self.radii()[3];
        for k in 0..self.n {
            let g = rune_angle(k, self.n);
            if (js::sin(g) < 0.0) != far {
                continue;
            }
            let x = js::cos(g) * rn;
            let y0 = js::sin(g) * rn * SY;
            let lit = t - rune_lit(k, self.n);
            let gone = clamp((t - rune_out(k)) / 0.25, 0.0, 1.0);
            if t < inner_at(g) || gone >= 1.0 {
                continue;
            }
            let kf = k as f64;
            if lit < 0.0 {
                glyph(p, kf, x, y0 - 1.0, c[3], 1.0, 0);
                continue;
            }
            let rise = RUNE_RISE * ease::out_back_s(clamp(lit / 0.2, 0.0, 1.0), RUNE_OVERSHOOT);
            let bob = if lit > 0.2 { js::sin(t * 5.0 + kf) * 0.5 } else { 0.0 };
            let y = y0 - 1.0 - rise + bob;
            let hot = lit < 0.07 || (t > FLASH && t < FLASH + 0.07);
            let lvl = level(t);
            glyph(p, kf, x, y, if hot || lvl > 0.8 { WHITE } else { c[6] }, 1.0 - gone, if hot { c[6] } else { c[4] });
            if lit < 0.1 {
                sparkle(p, x, y - 2.0, RUNE_SPARK * (1.0 - lit / 0.1) + 1.0, c[6], c[5], 0.5);
            }
            p.glow(x, y - 2.0, RUNE_GLOW, c[5], (0.3 + 0.3 * lvl) * (1.0 - gone));
            p.glow(x, y0, 6.0, c[4], 0.2 * (1.0 - gone));
        }
    }

    // the column of light: the thread that climbs first, then the beam that fires up, holds and breaks apart
    fn column(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        let (w0, top0) = (self.w, self.top);
        if t < FLASH - 0.22 || t > BREAK + 0.6 {
            return;
        }
        if t < FLASH {
            let a = smooth(FLASH - 0.22, FLASH - 0.04, t);
            let top = -(top0 - THREAD_TIP) * ease::out_cubic(a);
            let mut y = -1.0;
            while y >= top {
                p.dot(0.0, y, if y > top + 6.0 { c[6] } else { WHITE }, a * (0.35 + 0.65 * (1.0 + y / top0)));
                y -= 1.0;
            }
            p.glow(0.0, top, THREAD_GLOW[0].0, c[6], THREAD_GLOW[0].1 * a);
            p.glow(0.0, -6.0, THREAD_GLOW[1].0, c[5], THREAD_GLOW[1].1 * a);
            return;
        }
        let u = t - FLASH;
        let brk = clamp((t - BREAK) / 0.45, 0.0, 1.0);
        let top = -top0 * ease::out_expo(clamp(u / 0.09, 0.0, 1.0));
        let w = if t < BREAK { w0 * (1.0 + SURGE * js::exp(-u * 9.0)) } else { w0 * (1.0 - ease::out_cubic(brk) * 0.85) };
        let fade = 1.0 - smooth(BREAK + 0.25, BREAK + 0.55, t);
        let white = u < 0.067;
        if fade <= 0.0 {
            return;
        }
        let mut y = 3.0;
        while y >= top.ceil() {
            let h = -y;
            let ww = w * (1.0 + FOOT * js::exp(-js::max(0.0, h) / 6.0));
            let pulse = if fract(h * 0.022 - u * 2.6) < 0.07 { 1.0 } else { 0.0 };
            let mut x = (-ww * 1.3).floor();
            while x <= (ww * 1.3).ceil() {
                let q = (x + 0.5).abs() / ww;
                // as it breaks, holes open and grow and drift upward until only shards are left
                if brk > 0.0 && noise2(x * 0.32, h * 0.11 - (t - BREAK) * 6.0, self.s) * 0.5 + 0.5 < brk * 1.25 - 0.1 {
                    x += 1.0;
                    continue;
                }
                let mut lv: f64 = if q < 0.2 {
                    0.0
                } else if q < 0.42 {
                    1.0
                } else if q < 0.66 {
                    2.0
                } else if q < 0.88 {
                    3.0
                } else {
                    4.0
                };
                for s in &self.strands {
                    if ((x + 0.5) / ww - s.o - 0.05 * js::sin(t * s.f + s.o * 9.0)).abs() < s.w {
                        lv = js::max(0.0, lv - 1.0);
                    }
                }
                lv = if white { 0.0 } else { js::max(0.0, lv - pulse) };
                let a = (if q < 0.88 { 1.0 } else { (1.3 - q) / 0.42 }) * fade;
                if a > bayer(x, y) * (if q < 0.66 { 0.2 } else { 1.0 }) {
                    p.px(x, y, self.col[lv as usize]);
                }
                x += 1.0;
            }
            if (js::i32(h) & 7) == 0 && h < top0 - ww * COLUMN_GLOW.0 - 8.0 {
                p.glow(0.0, y, ww * COLUMN_GLOW.0 + COLUMN_GLOW.1, c[5], COLUMN_GLOW.2 * fade);
            }
            y -= 1.0;
        }
        // halos climbing it
        for i in 0..self.halos {
            let k = (t - (FLASH + 0.08 + i as f64 * 0.16)) / 0.8;
            if k < 0.0 || k > 1.0 {
                continue;
            }
            let rx = w * HALO.0 * (1.0 + k * HALO.1);
            let ry = rx * HALO_FLAT;
            let yc = -3.0 - ease::out_quad(k) * HALO_RISE;
            let n = (rx * 7.0).ceil();
            let mut j = 0.0;
            while j < n {
                let g = (j / n) * TAU;
                p.dot(js::cos(g) * rx, yc + js::sin(g) * ry, if k < 0.3 { WHITE } else { c[6] }, (1.0 - k) * fade * (if js::sin(g) < 0.0 { 0.6 } else { 1.0 }));
                j += 1.0;
            }
        }
        // white-hot where it meets the floor
        p.glow(0.0, -4.0, FOOT_GLOW.0, c[6], FOOT_GLOW.1 * fade);
        p.glow(0.0, -60.0, HIGH_GLOW.0, c[4], HIGH_GLOW.1 * fade);
    }

    fn shock(&self, p: &mut Painter, far: bool) {
        let (c, t) = (&self.c, self.t);
        let ro = self.radii()[0];
        for [d, r0, r1, th, dur] in [[0.0, ro * 0.6, ro * SHOCK, 6.0, 0.5], [0.08, ro * 0.4, ro * 1.4, 3.0, 0.4]] {
            let k = (t - FLASH - d) / dur;
            if k < 0.0 || k >= 1.0 {
                continue;
            }
            band(p, 0.0, 0.0, r0 + (r1 - r0) * ease::out_cubic(k), SY, js::max(1.0, th * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], |g| (js::sin(g) < 0.0) == far, k < 0.2);
        }
    }
}

impl Sim for Circle {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, rg) = (&self.c, &self.rg);
        let [ro, rm, ri, rn] = self.radii();
        let (w, top, n) = (self.w, self.top, self.n);
        // the pens shed glitter as they write
        if t > PEN[0] && t < STAR[1] && rg.chance(0.5) {
            let (x, y);
            if t < PEN[1] {
                let g = PI / 2.0 + rg.sign() * ((t - PEN[0]) / (PEN[1] - PEN[0])) * PI;
                x = js::cos(g) * ro;
                y = js::sin(g) * ro * SY;
            } else if t < INNER[1] {
                let g = -PI / 2.0 + ((t - INNER[0]) / (INNER[1] - INNER[0])) * TAU;
                x = js::cos(g) * ri;
                y = js::sin(g) * ri * SY;
            } else {
                let live: Vec<&Edge> = self.edges.iter().filter(|e| t >= e.t0 && t < e.t0 + e.dur).collect();
                let i = rg.pick_index(live.len());
                let e = if live.is_empty() { &self.edges[0] } else { live[i] };
                let s = clamp((t - e.t0) / e.dur, 0.0, 1.0);
                x = e.p0[0] + (e.p1[0] - e.p0[0]) * s;
                y = (e.p0[1] + (e.p1[1] - e.p0[1]) * s) * SY;
            }
            let vx = rg.range(-GLITTER_VX, GLITTER_VX);
            let vy = rg.range(-GLITTER_VY[1], -GLITTER_VY[0]);
            let life = rg.range(0.25, GLITTER_LIFE);
            self.ps.spawn(P::EMBER, x, y - 1.0, vx, vy, life, c[6], 1.0, 0.0, 0);
        }
        // gathering: light rushes in along the floor to the heart of the circle
        if t > RUNES[1] - 0.1 && t < FLASH - 0.05 && rg.chance(0.7) {
            let g = rg.range(0.0, TAU);
            let d = rg.range(ro * GATHER[0], ro * GATHER[1]);
            let tt = rg.range(0.16, 0.24);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let x = js::cos(g) * d;
            let y = js::sin(g) * d * SY - 1.0;
            let l = js::hypot(x, y + 2.0);
            let l = if l == 0.0 { 1.0 } else { l };
            let col = if rg.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, x, y, (-x / l) * v, ((-2.0 - y) / l) * v, tt, col, 1.0, 0.0, 0);
        }
        if !self.flashed && t >= FLASH {
            self.flashed = true;
            self.lights.add(0.0, -LIGHT_HIGH.0, LIGHT_HIGH.1, c[5], LIGHT_HIGH.2, 0.6);
            self.lights.add(0.0, -LIGHT_LOW.0, LIGHT_LOW.1, WHITE, LIGHT_LOW.2, 0.14);
            for _ in 0..self.sparks {
                let s = rg.sign();
                let sp = rg.range(FLASH_SPARK_V[0], FLASH_SPARK_V[1]);
                let x = s * rg.range(0.0, ro * FLASH_SPARK_X);
                let vy = -rg.range(FLASH_SPARK_RISE[0], FLASH_SPARK_RISE[1]);
                let life = rg.range(0.25, FLASH_SPARK_LIFE);
                self.ps.spawn(P::SPARK, x, -1.0, s * sp, vy, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.stars {
                let x = rg.range(-ro, ro);
                let y = -rg.range(STAR_Y[0], STAR_Y[1]);
                let vx = rg.range(-STAR_VX, STAR_VX);
                let vy = -rg.range(STAR_RISE[0], STAR_RISE[1]);
                let life = rg.range(0.5, STAR_LIFE);
                let col = rg.pick(&[WHITE, c[6], c[5]]);
                let size = rg.range(0.8, STAR_SIZE);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            // and a spray of twinkles flung out low across the floor
            for _ in 0..self.twinkles {
                let s = rg.sign();
                let x = s * rg.range(0.0, TWINKLE_X);
                let y = -rg.range(TWINKLE_Y[0], TWINKLE_Y[1]);
                let vx = s * rg.range(TWINKLE_V[0], TWINKLE_V[1]);
                let vy = -rg.range(TWINKLE_RISE[0], TWINKLE_RISE[1]);
                let life = rg.range(0.4, TWINKLE_LIFE);
                let col = rg.pick(&[WHITE, c[6], c[6], c[5]]);
                let size = rg.range(0.7, TWINKLE_SIZE);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
        }
        // glints pop along the burning circle
        if t > RUNES[0] && t < BREAK + 0.2 && rg.chance(0.12) {
            let g = rg.range(0.0, TAU);
            let r = rg.pick(&[ro, rm, ri]);
            let vy = -rg.range(GLINT_RISE[0], GLINT_RISE[1]);
            let life = rg.range(0.25, GLINT_LIFE);
            let col = rg.pick(&[WHITE, c[6]]);
            let size = rg.range(0.8, GLINT_SIZE);
            self.ps.spawn(P::STAR, js::cos(g) * r, js::sin(g) * r * SY - 0.5, 0.0, vy, life, col, size, 0.0, 0);
        }
        // the column throws off stars, and light streams up inside it
        if t > FLASH && t < BREAK {
            if rg.chance(0.5) {
                let x = rg.range(-1.0, 1.0) * w * COLUMN_STAR_X;
                let y = -rg.range(0.0, COLUMN_STAR_Y);
                let vx = rg.range(-COLUMN_STAR_VX, COLUMN_STAR_VX);
                let vy = -rg.range(COLUMN_STAR_RISE[0], COLUMN_STAR_RISE[1]);
                let life = rg.range(0.5, COLUMN_STAR_LIFE);
                let col = rg.pick(&[WHITE, c[6], c[5]]);
                let size = rg.range(0.7, COLUMN_STAR_SIZE);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            if rg.chance(0.35) {
                let x = rg.range(-1.0, 1.0) * w * COLUMN_MOTE_X;
                let y = -rg.range(0.0, COLUMN_MOTE_Y);
                let vy = -rg.range(COLUMN_MOTE_RISE[0], COLUMN_MOTE_RISE[1]);
                let life = rg.range(0.2, COLUMN_MOTE_LIFE);
                let col = if rg.chance(0.5) { WHITE } else { c[6] };
                self.ps.spawn(P::MOTE, x, y, 0.0, vy, life, col, 0.8, 0.0, 0);
            }
        }
        // it breaks apart into glints that twinkle as they drift up
        if !self.broke && t >= BREAK {
            self.broke = true;
            for _ in 0..self.glints {
                let x = rg.range(-1.0, 1.0) * w * BREAK_X;
                let y = -rg.range(2.0, top * BREAK_Y);
                let vx = rg.range(-BREAK_VX, BREAK_VX);
                let vy = -rg.range(BREAK_RISE[0], BREAK_RISE[1]);
                let life = rg.range(0.5, BREAK_LIFE);
                let col = rg.pick(&[WHITE, WHITE, c[6], c[5]]);
                let size = rg.range(0.6, BREAK_SIZE);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
        }
        if t > BREAK && t < BREAK + 0.4 && rg.chance(0.8) {
            let x = rg.range(-1.0, 1.0) * w * CRUMB_X;
            let y = -rg.range(2.0, top * CRUMB_Y);
            let vx = rg.range(-CRUMB_VX, CRUMB_VX);
            let vy = -rg.range(CRUMB_RISE[0], CRUMB_RISE[1]);
            let life = rg.range(0.4, CRUMB_LIFE);
            let col = rg.pick(&[WHITE, c[6], c[5]]);
            let size = rg.range(0.6, CRUMB_SIZE);
            self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
            if rg.chance(0.4) {
                let x = rg.range(-1.0, 1.0) * w * CRUMB_MOTE_X;
                let y = -rg.range(2.0, top * CRUMB_MOTE_Y);
                let vy = -rg.range(CRUMB_MOTE_RISE[0], CRUMB_MOTE_RISE[1]);
                let life = rg.range(0.2, CRUMB_MOTE_LIFE);
                self.ps.spawn(P::MOTE, x, y, 0.0, vy, life, c[6], 0.7, 0.0, 0);
            }
        }
        // the runes go out one by one, each in a little puff of glints
        for k in 0..n {
            if !self.out[k] && t >= rune_out(k) {
                self.out[k] = true;
                let g = rune_angle(k, n);
                let x = js::cos(g) * rn;
                let y = js::sin(g) * rn * SY - PUFF_UP;
                for _ in 0..4 {
                    let px = x + rg.range(-PUFF_JIT, PUFF_JIT);
                    let py = y + rg.range(-PUFF_JIT, PUFF_JIT);
                    let vx = rg.range(-PUFF_VX, PUFF_VX);
                    let vy = -rg.range(PUFF_RISE[0], PUFF_RISE[1]);
                    let life = rg.range(0.3, PUFF_LIFE);
                    let col = rg.pick(&[WHITE, c[6]]);
                    let size = rg.range(0.6, PUFF_SIZE);
                    self.ps.spawn(P::STAR, px, py, vx, vy, life, col, size, 0.0, 0);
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
        let (c, t) = (&self.c, self.t);
        let ro = self.radii()[0];
        let lvl = level(t);
        if t < GONE {
            let k = lvl * smooth(PEN[0], PEN[1] + 0.2, t);
            p.glow(0.0, 0.0, ro * FLOOR.0, c[4], FLOOR.1 * k);
            for s in [-1.0, 1.0] {
                p.glow(s * ro * SIDE.0, 1.0, ro * SIDE.1, c[5], SIDE.2 * k);
            }
        }
        self.shock(p, true);
        self.circle(p, true);
        self.runes(p, true);
        p.on(Layer::Base);
        self.column(p);
        p.on(Layer::Back);
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let [ro, _, ri, _] = self.radii();
        self.shock(p, false);
        p.on(Layer::Back);
        self.circle(p, false);
        p.on(Layer::Base);
        self.runes(p, false);
        // the pens: white points running round, writing light
        let pen = |p: &mut Painter, x: f64, y: f64| {
            sparkle(p, x, y, 2.0, c[6], c[5], 0.5);
            p.glow(x, y, PEN_GLOW.0, c[6], PEN_GLOW.1);
        };
        if t > PEN[0] && t < PEN[1] {
            for s in [-1.0, 1.0] {
                let g = PI / 2.0 + s * ((t - PEN[0]) / (PEN[1] - PEN[0])) * PI;
                pen(p, js::cos(g) * ro, js::sin(g) * ro * SY);
            }
        }
        if t > INNER[0] && t < INNER[1] {
            let g = -PI / 2.0 + ((t - INNER[0]) / (INNER[1] - INNER[0])) * TAU;
            pen(p, js::cos(g) * ri, js::sin(g) * ri * SY);
        }
        for e in &self.edges {
            if t > e.t0 && t < e.t0 + e.dur {
                let s = (t - e.t0) / e.dur;
                pen(p, e.p0[0] + (e.p1[0] - e.p0[0]) * s, (e.p0[1] + (e.p1[1] - e.p0[1]) * s) * SY);
            }
        }
        // the flash
        if (FLASH..FLASH + 0.24).contains(&t) {
            let a = (t - FLASH) / 0.24;
            flare(p, 0.0, -8.0, self.flash * js::pow(1.0 - a, 1.5), 1.0 - a, c);
            p.glow(0.0, -FLASH_GLOW.0, FLASH_GLOW.1, WHITE, FLASH_GLOW.2 * (1.0 - a));
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
