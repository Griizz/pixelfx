// The beam's slam, strands, rings and the sparks thrown along the floor are adapted from Sprite Fusion's
// open-source holy-light (https://www.spritefusion.com/pixel-art-vfx/holy-light), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{body_of, rim_of, Body, RimPx};
use pixelfx::core::bounds::{box_reach, cell_box, dust, ellipse_reach, glow_radius, glow_reach, reach, spark, sweep, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Respawn beam",
        desc: "A guide line drops, a pillar of light slams onto the spot, and a scan bar climbs from the feet writing the character back in row by row, white-hot lines cooling to its colors.",
        tags: &["spawn", "respawn", "beam", "teleport", "scanline", "light", "one-shot"],
        canvas: reach!(extent),
        duration: 2.5,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#061e1b", "#0c3e36", "#136a5a", "#1f9c80", "#45d1a8", "#a8f5d8", "#ffffff"],
            "width": 15,
            "scan": 0.95,
            "strands": 6,
            "slam_sparks": 40,
            "slam_stars": 12,
            "dust": 8,
            "scan_sparks": 0.45,
            "rising": 0.6,
            "seed": 12
        }"##,
        controls: &[
            Control { key: "width", label: "Beam width", group: "Beam", help: "Half width of the pillar of light, in pixels.", kind: ControlKind::Num { min: 6.0, max: 28.0, step: 1.0 } },
            Control { key: "strands", label: "Light strands", group: "Beam", help: "Bright threads running through the beam.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "scan", label: "Scan time", group: "Timing", help: "Seconds the scan bar takes to write the character in.", kind: ControlKind::Num { min: 0.5, max: 0.95, step: 0.05 } },
            Control { key: "scan_sparks", label: "Scan sparks", group: "Sparks", help: "Chance per frame of a spark off the scan bar.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "slam_sparks", label: "Slam sparks", group: "Sparks", help: "Sparks thrown along the floor when the beam lands.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "slam_stars", label: "Slam stars", group: "Sparks", help: "Stars thrown out when the beam lands.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "rising", label: "Rising stars", group: "Sparks", help: "Chance per frame of a star rising along the beam.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "dust", label: "Floor dust", group: "Dust", help: "Specks kicked up when the beam lands.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Beam colours", group: "Colour", help: "Beam and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let set = pose! { turn: 1, crouch: 4, fx: -9, fy: -14, bx: 10, by: -14, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        follow: Some(0.0),
        poses: Some(vec![
            key(0.0, set.clone()),
            key(1.4, set),
            key(1.72, pose! { turn: 1.15, crouch: -1, fx: -13, fy: -36, bx: 14, by: -36, hy: -1, ffx: -3, fbx: 4 }),
            key(2.1, READY.clone()),
            key(2.5, READY.clone()),
        ]),
        ..Act::DEFAULT
    }
}

const SLAM: f64 = 0.32;
const WRITE0: f64 = SLAM + 0.08;
const DROP: f64 = 0.07;
const TOPY: f64 = -136.0;

// what reaches: the beam's width (flare at the slam, shimmer), its side glows and the glow round it, the guide's
// glow and ring, the slam's ring, glow and flash, the bands, the scan line's glow, the finish's glint, the lights; the
// particles: streaks pulled in (start distance), sparks, stars and dust thrown at the slam, scan sparks, rising
// stars, and the stars off the rim at the finish
const FLARE: f64 = 0.4;
const SHIMMER: [f64; 2] = [0.92, 0.08];
const SIDE_GLOW: (f64, f64, f64) = (24.0, 6.0, 0.3);
const BEAM_GLOW: (f64, f64, f64) = (1.5, 6.0, 0.45);
const GUIDE_GLOW: (f64, f64) = (16.0, 0.4);
const SLAM_RING: [f64; 2] = [14.0, 18.0];
const SLAM_RING_FLAT: [f64; 2] = [3.0, 1.5];
const SLAM_GLOW: (f64, f64) = (1.3, 0.5);
const BANDS: [f64; 3] = [8.0, 22.0, 34.0];
const BAND_FLAT: f64 = 0.2;
const FLASH: (f64, f64, f64) = (-30.0, 56.0, 0.6);
const SCAN_GLOW: (f64, f64) = (6.0, 0.6);
const GLINT: (f64, f64, f64) = (6.0, 6.0, 0.5);
const LIGHTS: [(f64, f64, f64); 4] = [(-28.0, 64.0, 1.0), (-52.0, 80.0, 1.1), (-9.0, 24.0, 0.9), (0.0, 40.0, 0.7)];
const STREAK_D: [f64; 2] = [18.0, 40.0];
const STREAK_Y: f64 = 3.0;
const STREAK_REACH: f64 = 7.0;
const SLAM_SPARK_X: f64 = 6.0;
const SLAM_SPARK_V: [f64; 2] = [60.0, 135.0];
const SLAM_SPARK_UP: [f64; 2] = [20.0, 140.0];
const SLAM_SPARK_LIFE: [f64; 2] = [0.25, 0.7];
const SLAM_STAR_Y: [f64; 2] = [2.0, 40.0];
const SLAM_STAR_VX: f64 = 20.0;
const SLAM_STAR_UP: [f64; 2] = [20.0, 70.0];
const SLAM_STAR_LIFE: [f64; 2] = [0.5, 1.0];
const SLAM_STAR_SIZE: [f64; 2] = [0.8, 1.8];
const DUST_X: [f64; 2] = [4.0, 10.0];
const DUST_V: [f64; 2] = [30.0, 80.0];
const DUST_UP: [f64; 2] = [3.0, 10.0];
const DUST_LIFE: [f64; 2] = [0.4, 0.7];
const DUST_SIZE: [f64; 2] = [1.5, 3.0];
const SCAN_SPARK_X: [f64; 2] = [6.0, 11.0];
const SCAN_SPARK_V: [f64; 2] = [40.0, 140.0];
const SCAN_SPARK_VY: [f64; 2] = [-60.0, 10.0];
const SCAN_SPARK_LIFE: [f64; 2] = [0.15, 0.35];
const RISE_X: f64 = 1.3;
const RISE_Y: [f64; 2] = [0.0, 90.0];
const RISE_VX: f64 = 6.0;
const RISE_UP: [f64; 2] = [30.0, 90.0];
const RISE_LIFE: [f64; 2] = [0.4, 0.9];
const RISE_SIZE: [f64; 2] = [1.0, 1.8];
const FINISH_VX: f64 = 25.0;
const FINISH_UP: [f64; 2] = [10.0, 50.0];
const FINISH_LIFE: [f64; 2] = [0.4, 0.9];
const FINISH_SIZE: [f64; 2] = [0.8, 1.8];
const GLITCH: f64 = 2.0;
const GLINT_ARM: f64 = 6.0;

pub fn actor_alpha(t: f64, o: &Opts) -> f64 {
    if t < WRITE0 + o.num("scan") + 0.04 {
        0.0
    } else {
        1.0
    }
}

struct Strand {
    o: f64,
    f: f64,
    w: f64,
}

struct Beam {
    c: Vec<u32>,
    r: Rng,
    bw: f64,
    write: f64,
    done: f64,
    lift: f64,
    scan_sparks: f64,
    rising: f64,
    sparks: [usize; 3],
    body: Body,
    rim: Vec<RimPx>,
    strands: Vec<Strand>,
    ps: Particles,
    lights: Lights,
    t: f64,
    slammed: bool,
    finished: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let bw = o.num("width");
    let write = o.num("scan");
    let done = WRITE0 + write;
    let body = body_of(o.actor().unwrap(), &c);
    let rim = rim_of(&body);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[5], c[4], c[3]]), ..Default::default() });
    let strands = (0..o.num("strands") as usize)
        .map(|i| {
            let i = i as f64;
            Strand { o: rand!(i, 1) * 1.6 - 0.8, f: 1.0 + rand!(i, 2) * 3.0, w: rand!(i, 3) }
        })
        .collect();
    Box::new(Beam {
        c,
        r,
        bw,
        write,
        done,
        lift: done + 0.12,
        scan_sparks: o.num("scan_sparks"),
        rising: o.num("rising"),
        sparks: [o.num("slam_sparks") as usize, o.num("slam_stars") as usize, o.num("dust") as usize],
        body,
        rim,
        strands,
        ps,
        lights: Lights::new(),
        t: 0.0,
        slammed: false,
        finished: false,
    })
}

impl Beam {
    fn scan_y(&self, t: f64) -> f64 {
        -ease::in_out_sine(clamp01((t - WRITE0) / self.write)) * (self.body.h + 2.0)
    }
    fn row_t(&self, my: f64) -> f64 {
        let h = self.body.h;
        WRITE0 + (self.write * js::acos(1.0 - 2.0 * clamp01((h - my) / (h + 2.0)))) / PI
    }
    fn width(&self, t: f64) -> f64 {
        let bw = self.bw;
        if t < SLAM - DROP {
            0.0
        } else if t < SLAM {
            bw * 0.6
        } else if t < self.lift {
            bw * (1.0 + FLARE * js::exp(-(t - SLAM) * 10.0)) * (SHIMMER[0] + SHIMMER[1] * js::sin(t * 40.0))
        } else {
            bw * (1.0 - ease::out_cubic(clamp01((t - self.lift) / 0.3)))
        }
    }
    fn bottom(&self, t: f64) -> f64 {
        if t < self.lift {
            0.0
        } else {
            -150.0 * ease::in_cubic(clamp01((t - self.lift) / 0.4))
        }
    }
}

// the widest the beam gets (the flare at the slam, at the top of the shimmer) and its column down from the top; its
// side glows and the glow round it; the guide's glow, the slam's ring and glow, the bands and the flash; the scan
// line across the beam over the body's height, and the body written in (a glitch of a cell or two sideways) with its
// rim; the glint and lights; the streaks, sparks, stars and dust thrown at the slam, the scan's sparks, the stars
// rising along the beam and off the rim at the finish
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let bw = o.num("width");
    let wm = bw * (1.0 + FLARE) * (SHIMMER[0] + SHIMMER[1]);
    let mut e = cell_box(-wm - 1.0, TOPY, wm + 1.0, -1.0);
    e = e.union(sweep(reach(0.0, 0.0, glow_radius(SIDE_GLOW.1, SIDE_GLOW.2)), [-wm, wm], [TOPY + SIDE_GLOW.0, -1.0]));
    e = e.union(glow_reach(0.0, -5.0, wm * BEAM_GLOW.0 + BEAM_GLOW.1, BEAM_GLOW.2)).union(glow_reach(0.0, -2.0, GUIDE_GLOW.0, GUIDE_GLOW.1));
    for i in 0..=64 {
        let sk = i as f64 / 64.0;
        let (rx, ry) = (SLAM_RING[0] + SLAM_RING[1] * ease::out_cubic(sk), SLAM_RING_FLAT[0] + SLAM_RING_FLAT[1] * sk);
        e = e.union(ellipse_reach(0.0, 0.5, rx, ry)).union(glow_reach(0.0, -2.0, rx * SLAM_GLOW.0, SLAM_GLOW.1 * (1.0 - sk)));
    }
    let band = BANDS[0] + BANDS[2];
    e = e.union(ellipse_reach(0.0, 0.0, band, band * BAND_FLAT)).union(glow_reach(0.0, FLASH.0, FLASH.1, FLASH.2));
    let scan = a.h + 2.0;
    e = e.union(box_reach(-wm - 2.0, -scan, wm + 2.0, 1.0)).union(sweep(reach(0.0, 0.0, glow_radius(SCAN_GLOW.0, SCAN_GLOW.1)), [-wm, wm], [-scan, 0.0]));
    e = e.union(cell_box(a.x - GLITCH, a.y, a.x + a.w + GLITCH, a.y + a.h).grow(1.0));
    e = e.union(reach(GLINT.0, a.y + GLINT.1, GLINT_ARM)).union(glow_reach(GLINT.0, a.y + GLINT.1, 4.0 + 2.0 * GLINT_ARM, GLINT.2));
    for l in &LIGHTS[..3] {
        e = e.union(glow_reach(0.0, l.0, l.1, l.2));
    }
    e = e.union(glow_reach(0.0, a.y + a.h / 2.0, LIGHTS[3].1, LIGHTS[3].2));
    e = e.union(sweep(Extent::ZERO.grow(STREAK_REACH + 0.5), [-STREAK_D[1], STREAK_D[1]], [-STREAK_Y, 0.0]));
    if o.num("slam_sparks") > 0.0 {
        let f = Fly::over([-SLAM_SPARK_X, SLAM_SPARK_X], [-1.0, -1.0], [-SLAM_SPARK_V[1], SLAM_SPARK_V[1]], [-SLAM_SPARK_UP[1], -SLAM_SPARK_UP[0]], SLAM_SPARK_LIFE[1]);
        e = e.union(spark(&f, 0.0));
    }
    if o.num("slam_stars") > 0.0 {
        let f = Fly::over([-bw, bw], [-SLAM_STAR_Y[1], -SLAM_STAR_Y[0]], [-SLAM_STAR_VX, SLAM_STAR_VX], [-SLAM_STAR_UP[1], -SLAM_STAR_UP[0]], SLAM_STAR_LIFE[1]);
        e = e.union(twinkle(&f, SLAM_STAR_SIZE[1]));
    }
    if o.num("dust") > 0.0 {
        let f = Fly::over([-DUST_X[1], DUST_X[1]], [-1.0, -1.0], [-DUST_V[1], DUST_V[1]], [-DUST_UP[1], -DUST_UP[0]], DUST_LIFE[1]);
        e = e.union(dust(&f, DUST_SIZE[1]));
    }
    if o.num("scan_sparks") > 0.0 {
        let f = Fly::over([-SCAN_SPARK_X[1], SCAN_SPARK_X[1]], [-scan, 0.0], [-SCAN_SPARK_V[1], SCAN_SPARK_V[1]], SCAN_SPARK_VY, SCAN_SPARK_LIFE[1]);
        e = e.union(spark(&f, 0.0));
    }
    if o.num("rising") > 0.0 {
        let f = Fly::over([-RISE_X * bw, RISE_X * bw], [-RISE_Y[1], -RISE_Y[0]], [-RISE_VX, RISE_VX], [-RISE_UP[1], -RISE_UP[0]], RISE_LIFE[1]);
        e = e.union(twinkle(&f, RISE_SIZE[1]));
    }
    let f = Fly::over([a.x - 1.0, a.x + a.w], [a.y - 1.0, a.y + a.h], [-FINISH_VX, FINISH_VX], [-FINISH_UP[1], -FINISH_UP[0]], FINISH_LIFE[1]);
    e.union(twinkle(&f, FINISH_SIZE[1]))
}

impl Sim for Beam {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r, bw) = (&self.c, &self.r, self.bw);
        if t < SLAM && r.chance(0.5) {
            let s = r.sign();
            let d = r.range(STREAK_D[0], STREAK_D[1]);
            let tt = r.range(0.15, 0.25);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            self.ps.spawn(P::STREAK, s * d, -r.range(0.0, STREAK_Y), -s * v, 0.0, tt, if r.chance(0.5) { c[5] } else { c[4] }, 1.0, 0.0, 0);
        }
        if !self.slammed && t >= SLAM {
            self.slammed = true;
            self.lights.add(0.0, LIGHTS[0].0, LIGHTS[0].1, c[4], LIGHTS[0].2, 0.5);
            self.lights.add(0.0, LIGHTS[1].0, LIGHTS[1].1, c[5], LIGHTS[1].2, 0.4);
            self.lights.add(0.0, LIGHTS[2].0, LIGHTS[2].1, WHITE, LIGHTS[2].2, 0.12);
            for _ in 0..self.sparks[0] {
                let s = r.sign();
                let sp = r.range(SLAM_SPARK_V[0], SLAM_SPARK_V[1]);
                self.ps.spawn(P::SPARK, s * r.range(0.0, SLAM_SPARK_X), -1.0, s * sp, -r.range(SLAM_SPARK_UP[0], SLAM_SPARK_UP[1]), r.range(SLAM_SPARK_LIFE[0], SLAM_SPARK_LIFE[1]), WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.sparks[1] {
                self.ps.spawn(P::STAR, r.range(-bw, bw), -r.range(SLAM_STAR_Y[0], SLAM_STAR_Y[1]), r.range(-SLAM_STAR_VX, SLAM_STAR_VX), -r.range(SLAM_STAR_UP[0], SLAM_STAR_UP[1]), r.range(SLAM_STAR_LIFE[0], SLAM_STAR_LIFE[1]), r.pick(&[WHITE, c[5]]), r.range(SLAM_STAR_SIZE[0], SLAM_STAR_SIZE[1]), 0.0, 0);
            }
            for _ in 0..self.sparks[2] {
                let s = r.sign();
                self.ps.spawn(P::DUST, s * r.range(DUST_X[0], DUST_X[1]), -1.0, s * r.range(DUST_V[0], DUST_V[1]), -r.range(DUST_UP[0], DUST_UP[1]), r.range(DUST_LIFE[0], DUST_LIFE[1]), c[2], r.range(DUST_SIZE[0], DUST_SIZE[1]), 0.0, 0);
            }
        }
        if t > WRITE0 && t < self.done && r.chance(self.scan_sparks) {
            let y = self.scan_y(t);
            let s = r.sign();
            self.ps.spawn(P::SPARK, s * r.range(SCAN_SPARK_X[0], SCAN_SPARK_X[1]), y, s * r.range(SCAN_SPARK_V[0], SCAN_SPARK_V[1]), r.range(SCAN_SPARK_VY[0], SCAN_SPARK_VY[1]), r.range(SCAN_SPARK_LIFE[0], SCAN_SPARK_LIFE[1]), WHITE, 1.0, 0.0, 0);
        }
        if t > SLAM && t < self.lift + 0.2 && r.chance(self.rising) {
            self.ps.spawn(P::STAR, r.range(-RISE_X, RISE_X) * bw, -r.range(RISE_Y[0], RISE_Y[1]), r.range(-RISE_VX, RISE_VX), -r.range(RISE_UP[0], RISE_UP[1]), r.range(RISE_LIFE[0], RISE_LIFE[1]), r.pick(&[WHITE, c[5], c[5], c[4]]), if r.chance(0.3) { r.range(RISE_SIZE[0], RISE_SIZE[1]) } else { 0.6 }, 0.0, 0);
        }
        if !self.finished && t >= self.done {
            self.finished = true;
            self.lights.add(0.0, self.body.y + self.body.h / 2.0, LIGHTS[3].1, c[5], LIGHTS[3].2, 0.3);
            for _ in 0..14 {
                let q = self.rim[r.pick_index(self.rim.len())];
                self.ps.spawn(P::STAR, q.x, q.y, r.range(-FINISH_VX, FINISH_VX), -r.range(FINISH_UP[0], FINISH_UP[1]), r.range(FINISH_LIFE[0], FINISH_LIFE[1]), r.pick(&[WHITE, c[5]]), r.range(FINISH_SIZE[0], FINISH_SIZE[1]), 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let w = self.width(t);
        let b = self.bottom(t);
        if t < SLAM {
            let k = smooth(0.0, SLAM * 0.7, t) * (1.0 - smooth(SLAM - DROP, SLAM, t) * 0.5);
            p.on(Layer::Base);
            let mut y = TOPY;
            while y < -1.0 {
                p.dot(0.0, y + (js::i32(t * 60.0) % 2) as f64, c[5], k * (0.35 + 0.65 * ((y - TOPY) / -TOPY)));
                y += 2.0;
            }
            p.on(Layer::Back);
            band(p, 0.0, 0.0, 10.0 - 4.0 * k, 0.2, 1.0, k, c, |g| js::sin(g) < 0.0, false);
            p.glow(0.0, -2.0, GUIDE_GLOW.0, c[4], GUIDE_GLOW.1 * k);
        }
        if w <= 0.2 {
            return;
        }
        let y_end = if t < SLAM { TOPY + (-1.0 - TOPY) * ease::in_cubic(clamp01((t - SLAM + DROP) / DROP)) } else { -1.0 + b };
        let writing = smooth(WRITE0 - 0.05, WRITE0 + 0.1, t) * (1.0 - smooth(self.done, self.lift, t));
        let fill = 0.2 - 0.1 * writing;
        let fr30 = js::i32(t * 30.0) as f64;
        p.on(Layer::Base);
        let mut y = TOPY;
        while y <= y_end {
            let mut x = (-w).floor();
            while x <= w.ceil() {
                let q = ((x + 0.5) / w).abs();
                if q > 1.0 {
                    x += 1.0;
                    continue;
                }
                if q > 0.86 {
                    p.dot(x, y, if q > 0.94 && rand!(x, y, fr30) < 0.7 { WHITE } else { c[5] }, 1.0);
                    x += 1.0;
                    continue;
                }
                let core = 1.0 - smooth(SLAM + 0.06, WRITE0 + 0.08, t);
                if q < 0.7 * core {
                    let mut hot = q < 0.35 * core;
                    for s in &self.strands {
                        if ((x + 0.5) / w - s.o * 0.6 - 0.05 * js::sin(t * s.f * 3.0 + y * 0.05)).abs() < 0.04 {
                            hot = false;
                        }
                    }
                    p.px(x, y, if hot { WHITE } else if q < 0.5 * core { c[6] } else { c[5] });
                    x += 1.0;
                    continue;
                }
                let mut a = fill * (1.2 - q);
                let mut col = c[4];
                for s in &self.strands {
                    if ((x + 0.5) / w - s.o - 0.06 * js::sin(t * s.f + s.o * 7.0)).abs() < 0.045 + 0.03 * s.w {
                        a = 0.55 - 0.25 * writing;
                        col = c[5];
                    }
                }
                p.blend(x, y, col, a);
                x += 1.0;
            }
            y += 1.0;
        }
        if y_end > TOPY + 24.0 {
            for s in [-1.0, 1.0] {
                p.glow_line(s * w, TOPY + SIDE_GLOW.0, s * w, y_end, SIDE_GLOW.1, c[4], SIDE_GLOW.2);
            }
        }
        p.glow(0.0, -5.0, w * BEAM_GLOW.0 + BEAM_GLOW.1, c[5], BEAM_GLOW.2);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let w = self.width(t);
        let sk = (t - SLAM) / 0.45;
        p.on(Layer::Back);
        if sk > 0.0 && sk < 1.0 {
            let rx = SLAM_RING[0] + SLAM_RING[1] * ease::out_cubic(sk);
            let ry = SLAM_RING_FLAT[0] + SLAM_RING_FLAT[1] * sk;
            p.ellipse(0.0, 0.5, rx, ry, |d: f64, _: f64| if d < 0.4 { WHITE } else if d < 0.7 { c[6] } else { c[5] }, |d: f64, _: f64| (1.0 - sk) * 1.4 * (1.0 - d * d));
            p.glow(0.0, -2.0, rx * SLAM_GLOW.0, c[5], SLAM_GLOW.1 * (1.0 - sk));
        }
        p.on(Layer::Base);
        for i in 0..2 {
            let k = (t - SLAM - 0.08 * i as f64) / 0.5;
            if k > 0.0 && k < 1.0 {
                band(p, 0.0, 0.0, BANDS[0] + (if i != 0 { BANDS[1] } else { BANDS[2] }) * ease::out_cubic(k), BAND_FLAT, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, c, |_| true, k < 0.15);
            }
        }
        if (WRITE0..self.done + 0.05).contains(&t) {
            let sy = self.scan_y(t);
            let fr = (t * 30.0).floor();
            for b in &self.body.list {
                let t0 = self.row_t(b.my);
                let age = t - t0;
                if age < 0.0 {
                    continue;
                }
                let glitch = if age < 0.12 && rand!(b.my, fr, 9) < 0.3 { if rand!(b.my, fr, 4) < 0.5 { -GLITCH } else { GLITCH } } else { 0.0 };
                let col = if age < 0.05 {
                    WHITE
                } else if age < 0.14 {
                    c[5]
                } else if age < 0.3 {
                    mix(b.c, c[5], 0.5 * (1.0 - (age - 0.14) / 0.16))
                } else {
                    b.c
                };
                p.px(b.x + glitch, b.y, if b.edge && age < 0.3 { c[6] } else { col });
            }
            if t < self.done {
                p.line(-w - 2.0, sy, w + 2.0, sy, |u: f64| if (u - 0.5).abs() < 0.35 { WHITE } else { c[5] }, 1.0);
                p.line(-w, sy + 1.0, w, sy + 1.0, c[4], 0.6);
                p.glow_line(-w, sy, w, sy, SCAN_GLOW.0, c[5], SCAN_GLOW.1);
            }
        }
        let fk = (t - self.done) / 0.25;
        if fk > 0.0 && fk < 1.0 {
            for q in &self.rim {
                p.dot(q.x, q.y, if fk < 0.4 { WHITE } else { c[5] }, 1.2 - fk);
            }
            sparkle(p, GLINT.0, self.body.y + GLINT.1, js::round(GLINT_ARM * (1.0 - fk)), WHITE, c[5], GLINT.2);
        }
        if w > 0.2 && t >= SLAM && t - SLAM < 0.1 {
            p.glow(0.0, FLASH.0, FLASH.1, WHITE, FLASH.2 * (1.0 - (t - SLAM) / 0.1));
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
