use super::lib_::{actor_box, back_peak, oval, recolor, shape_of, sparkle_reach};
use pixelfx::core::bounds::{ellipse_reach, reach, twinkle, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Heal",
        desc: "Petals of light bloom under the feet, a hoop of light rises up the body restoring its colour and leaving sparkles, and motes spiral up and pop into tiny hearts.",
        tags: &["holy", "heal", "restore", "buff", "petals", "hearts", "character", "one-shot"],
        geometry,
        duration: 1.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "palette": ["#3d2027", "#7d3f35", "#c97a4a", "#f2b46a", "#ffd994", "#fff0cf", "#fffaf2", "#ffffff"], "petals": 8, "petal_length": 9, "petal_height": 1, "hoop": 16, "sparkles": 0.45, "hearts": 8, "drain": 0.68, "seed": 2 }"##,
        controls: &[
            Control { key: "petals", label: "Petals", group: "Petals", help: "Petals of light that bloom under the feet (each also sends up a mote).", kind: ControlKind::Count { min: 3, max: 8 } },
            Control { key: "petal_length", label: "Petal length", group: "Petals", help: "How far each petal reaches out.", kind: ControlKind::Num { min: 5.0, max: 13.0, step: 0.5 } },
            Control { key: "petal_height", label: "Petal height", group: "Petals", help: "How high the petals stand.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "hoop", label: "Hoop radius", group: "Hoop", help: "Radius of the hoop of light as it starts to rise.", kind: ControlKind::Num { min: 9.0, max: 24.0, step: 0.5 } },
            Control { key: "sparkles", label: "Body sparkles", group: "Hoop", help: "How often the hoop leaves a sparkle on a row of the body.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "drain", label: "Colour drain", group: "Hoop", help: "How far the body is drained of colour before the hoop restores it.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.02 } },
            Control { key: "hearts", label: "Hearts", group: "Motes", help: "Motes that pop into tiny hearts and sparkles at the top.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let hurt = pose! { turn: 0.8, crouch: 5, lean: 3, hy: 1, fx: 1, fy: -21, bx: 7, by: -15, ffx: 4, fbx: -3 };
    let up = pose! { turn: 1.15, crouch: -1, fx: -13, fy: -36, bx: 14, by: -36, hy: -1, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.3, hurt.clone()),
            key(0.16, pose! { ..hurt, crouch: 6 }),
            key(0.5, pose! { ..hurt, crouch: 3, lean: 1, hy: 0 }),
            key(0.78, up.clone()),
            key(1.2, pose! { ..up, crouch: 0, fy: -30, by: -30, hy: 0 }),
            key(1.9, READY.clone()),
        ]),
        ..Act::DEFAULT
    }
}

const SY: f64 = 0.3;
const LIFT0: f64 = 0.16;
const LIFT1: f64 = 0.74;
const TOPY: f64 = -43.0;
const HEART: [&[u8]; 4] = [b".#.#.", b"#####", b".###.", b"..#.."];
// a heart's glow; petals stand `PETAL_RB` from the feet, reach `PETAL_BLOOM` of their length at most, up to `PETAL_H`
// tall and `PETAL_W` wide, their tips glowing `PETAL_GLOW`; the warm pool under them (y, radius)
const HEART_GLOW: f64 = 6.0;
const PETAL_RB: f64 = 6.0;
const PETAL_BLOOM: f64 = 1.2;
const PETAL_H: [f64; 2] = [7.0, 9.0];
const PETAL_W: [f64; 2] = [4.2, 5.2];
const PETAL_GLOW: f64 = 5.0;
const POOL: [f64; 2] = [-2.0, 30.0];
// the hoop ends `HOOP_R1` wide; its glows sit every `HOOP_STEP` of its radius, two steps out, `HOOP_GLOW` wide; the
// glow that rides with it, and the flash at the top (two lights and a sparkle of `TOP_ARM`)
const HOOP_R1: f64 = 12.0;
const HOOP_STEP: f64 = 0.45;
const HOOP_GLOW: f64 = 8.0;
const RIDE_GLOW: f64 = 18.0;
const TOP_LIGHT: [f64; 2] = [26.0, 10.0];
const TOP_ARM: f64 = 8.0;
// the petals' motes spiral up at `RIDE_V` for `RIDE_LIFE` at `RIDE_R0` of the hoop's radius from y -1; the hearts' from
// `HEART_R0` out and `HEART_Y` about the top, at `HEART_V` for `HEART_LIFE`; each pops into a heart or a sparkle that
// rises `POP_RISE` (heart, sparkle) and glows `POP_GLOW`
const RIDE_V: [f64; 2] = [46.0, 58.0];
const RIDE_LIFE: [f64; 2] = [0.75, 0.95];
const RIDE_R0: f64 = 0.9;
const RIDE_Y0: f64 = -1.0;
const HEART_R0: [f64; 2] = [12.0, 18.0];
const HEART_Y: [f64; 2] = [-2.0, 4.0];
const HEART_V: [f64; 2] = [14.0, 34.0];
const HEART_LIFE: [f64; 2] = [0.35, 0.6];
const POP_RISE: [f64; 2] = [6.0, 5.0];
const POP_GLOW: f64 = 10.0;
// the hoop leaves stars on the body's rim: sideways `SPARK_X` off it, `SPARK_VX`, `SPARK_VY`, `SPARK_LIFE`, `SPARK_SIZE`
const SPARK_X: f64 = 2.0;
const SPARK_VX: f64 = 4.0;
const SPARK_VY: [f64; 2] = [4.0, 12.0];
const SPARK_LIFE: [f64; 2] = [0.3, 0.55];
const SPARK_SIZE: [f64; 2] = [0.6, 1.6];

// the character and its outline, the pool, the petals, the hoop and its glows, the motes with the hearts and
// sparkles they pop into, the stars the hoop leaves on the body and the flash at the top; the hoop's radius and the
// petals' length and height move them
fn geometry(o: &Opts) -> Geometry {
    let a = o.actor().unwrap();
    let (pr, len, height) = (o.num("hoop"), o.num("petal_length"), o.num("petal_height"));
    let mut e = actor_box(a).union(reach(0.0, POOL[0], POOL[1])).union(reach(0.0, 1.0, RIDE_GLOW)).union(reach(0.0, TOPY, RIDE_GLOW));
    // `bloom` swells to `back_peak(1.8)` and shrinks to `back_peak(1.4)` (as `1 - in_back`)
    let b = back_peak(1.8) * back_peak(1.4);
    let rt = PETAL_RB + len * js::min(PETAL_BLOOM, b);
    let pad = PETAL_W[1] + 1.0 + 0.5;
    e = e.union(Extent::new(rt + pad, rt * SY + PETAL_H[1] * b * height + pad, rt + pad, rt * SY + pad));
    let hr = js::max(pr, HOOP_R1);
    e = e.union(ellipse_reach(0.0, 0.0, hr, hr * SY)).union(ellipse_reach(0.0, TOPY, hr, hr * SY));
    let step = 2.0 * HOOP_STEP * hr;
    e = e.union(reach(step, 0.0, HOOP_GLOW)).union(reach(-step, 0.0, HOOP_GLOW)).union(reach(step, TOPY, HOOP_GLOW)).union(reach(-step, TOPY, HOOP_GLOW));
    let pop = POP_GLOW + 0.5;
    let ride = pr * RIDE_R0 + pop;
    let climb = RIDE_V[1] * RIDE_LIFE[1] + POP_RISE[0].max(POP_RISE[1]);
    e = e.union(Extent::new(ride, -RIDE_Y0 + climb + pop, ride, RIDE_Y0 + pop));
    let top = -(TOPY + HEART_Y[0]) + HEART_V[1] * HEART_LIFE[1] + POP_RISE[0].max(POP_RISE[1]) + pop;
    e = e.union(Extent::new(HEART_R0[1] + pop, top, HEART_R0[1] + pop, TOPY + HEART_Y[1] + pop));
    e = e.union(reach(0.0, TOPY, TOP_LIGHT[0])).union(sparkle_reach(0.0, TOPY, TOP_ARM));
    let stars = Fly::at(0.0, 0.0, SPARK_LIFE[1]).x(a.x - SPARK_X, a.x + a.w + SPARK_X).y(a.y, a.y + a.h).speed([-SPARK_VX, SPARK_VX], [-SPARK_VY[1], -SPARK_VY[0]]);
    e.union(twinkle(&stars, SPARK_SIZE[1])).slack().geometry()
}

// a tiny heart of light: cream body, a white glint, a warm rim
fn heart(p: &mut Painter, x: f64, y: f64, c: &[u32], a: f64) {
    let bx = js::round(x) - 2.0;
    let by = js::round(y) - 2.0;
    let at = |i: i32, j: i32| (0..4).contains(&j) && (0..5).contains(&i) && HEART[j as usize][i as usize] == b'#';
    for j in -1..=4 {
        for i in -1..=5 {
            if at(i, j) {
                p.dot(bx + i as f64, by + j as f64, if i == 1 && j == 1 { WHITE } else if j >= 2 { c[5] } else { c[6] }, a);
            } else if at(i - 1, j) || at(i + 1, j) || at(i, j - 1) || at(i, j + 1) {
                p.dot(bx + i as f64, by + j as f64, c[3], a * 0.9);
            }
        }
    }
    p.glow(x, y, HEART_GLOW, c[5], 0.4 * a);
}

struct Petal {
    a: f64,
    t0: f64,
    w: f64,
}
struct Mote {
    t0: f64,
    th0: f64,
    r0: f64,
    y0: f64,
    w: f64,
    v: f64,
    life: f64,
    kind: bool,
}
impl Mote {
    fn at(&self, aa: f64) -> [f64; 3] {
        let th = self.th0 + self.w * aa;
        let r = self.r0 * (1.0 - 0.45 * (aa / self.life));
        [js::cos(th) * r, self.y0 - self.v * aa, js::sin(th)]
    }
}

struct Heal {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    rows: HashMap<i64, Vec<f64>>,
    petals: Vec<Petal>,
    motes: Vec<Mote>,
    t: f64,
    burst: bool,
    last_row: f64,
    pr: f64,
    len: f64,
    height: f64,
    sparkle: f64,
    drain: f64,
}

fn hoop_y(tt: f64) -> f64 {
    lerp(0.0, TOPY, ease::in_out_sine(seg(tt, LIFT0, LIFT1)))
}
fn hoop_r(tt: f64, pr: f64) -> f64 {
    lerp(pr, HOOP_R1, seg(tt, LIFT0, LIFT1))
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let s = shape_of(o.actor().unwrap());
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), ..Default::default() });
    let lights = Lights::new();
    let mut rows: HashMap<i64, Vec<f64>> = HashMap::new();
    for &[x, y] in &s.edge {
        rows.entry(y as i64).or_default().push(x);
    }
    // petals, each blooming on its own beat round the ring
    let (np, pr) = (o.num("petals") as usize, o.num("hoop"));
    let stride = if np % 3 == 0 { 1 } else { 3 };
    let petals: Vec<Petal> = (0..np).map(|k| Petal { a: (k as f64 / np as f64) * TAU + 0.2, t0: 0.02 + ((k * stride) % np) as f64 * 0.035, w: r.range(PETAL_W[0], PETAL_W[1]) }).collect();
    // motes riding a spiral up round the body
    let mut motes = Vec::new();
    for (k, pe) in petals.iter().enumerate() {
        let v = r.range(RIDE_V[0], RIDE_V[1]);
        let life = r.range(RIDE_LIFE[0], RIDE_LIFE[1]);
        motes.push(Mote { t0: 0.2 + k as f64 * 0.05, th0: pe.a, r0: pr * RIDE_R0, y0: RIDE_Y0, w: 4.2 * if k % 2 != 0 { 1.0 } else { -1.0 }, v, life, kind: k % 2 != 0 });
    }
    let hearts = o.num("hearts") as usize;
    for k in 0..hearts {
        let t0 = LIFT1 + r.range(0.0, 0.06);
        let r0 = r.range(HEART_R0[0], HEART_R0[1]);
        let y0 = TOPY + r.range(HEART_Y[0], HEART_Y[1]);
        let v = r.range(HEART_V[0], HEART_V[1]);
        let life = r.range(HEART_LIFE[0], HEART_LIFE[1]);
        motes.push(Mote { t0, th0: (k as f64 / hearts as f64) * TAU, r0, y0, w: 3.6 * if k % 2 != 0 { 1.0 } else { -1.0 }, v, life, kind: (k + 1) % 2 != 0 });
    }
    Box::new(Heal { c, r, ps, lights, rows, petals, motes, t: 0.0, burst: false, last_row: 1.0, pr, len: o.num("petal_length"), height: o.num("petal_height"), sparkle: o.num("sparkles"), drain: o.num("drain") })
}

impl Heal {
    fn bloom(&self, k: usize, tt: f64) -> f64 {
        let pe = &self.petals[k];
        let fk = k as f64;
        ease::out_back_s(seg(tt, pe.t0, pe.t0 + 0.3), 1.8) * (1.0 - ease::in_back_s(seg(tt, 1.25 + fk * 0.02, 1.6 + fk * 0.02), 1.4))
    }

    // a petal of a lotus of light round the feet
    fn petal(&self, p: &mut Painter, k: usize, back: bool) {
        let (c, t) = (&self.c, self.t);
        let pe = &self.petals[k];
        let g = pe.a + t * 0.4;
        let near = js::sin(g) >= 0.0;
        let b = self.bloom(k, t);
        if near == back || b <= 0.02 {
            return;
        }
        let ca = js::cos(g);
        let sa = js::sin(g);
        let rb = PETAL_RB;
        let rt = rb + self.len * js::min(PETAL_BLOOM, b);
        let h = (if !k.is_multiple_of(2) { PETAL_H[0] } else { PETAL_H[1] }) * b * self.height;
        let bx = ca * rb;
        let by = sa * rb * SY;
        let tx = ca * rt;
        let ty = sa * rt * SY - h;
        let l = js::hypot(tx - bx, ty - by);
        if l < 1.5 {
            return;
        }
        let ux = (tx - bx) / l;
        let uy = (ty - by) / l;
        let w = pe.w * js::min(1.0, b) * (0.35 + 0.65 * sa.abs());
        let pad = w + 1.0;
        p.each(js::min(bx, tx) - pad, js::min(by, ty) - pad, js::max(bx, tx) + pad, js::max(by, ty) + pad, |p, x, y, sx, sy| {
            let dx = x - bx;
            let dy = y - by;
            let u = (dx * ux + dy * uy) / l;
            if u < 0.0 || u > 1.0 {
                return;
            }
            let hw = w * js::pow(js::sin(PI * js::pow(u, 0.6)), 0.7) + 0.2;
            let v = (-dx * uy + dy * ux).abs() / hw;
            if v > 1.0 {
                return;
            }
            if u > 0.9 {
                return p.put(sx, sy, WHITE, 1.0);
            }
            if v > 0.7 {
                return p.put(sx, sy, if u < 0.3 { c[3] } else if u < 0.7 { c[5] } else { c[6] }, 1.0);
            }
            if v < 0.2 && u > 0.15 && u < 0.85 {
                return p.put(sx, sy, if u < 0.55 { c[5] } else { c[6] }, if back { 0.75 } else { 0.85 });
            }
            p.blend_px(sx, sy, if u < 0.45 { c[3] } else { c[4] }, if back { 0.6 } else { 0.45 });
        });
        p.glow(tx, ty, PETAL_GLOW, c[5], 0.35 * js::min(1.0, b));
    }

    // the hoop of light rising up the body
    fn hoop(&self, p: &mut Painter, back: bool) {
        let (c, t) = (&self.c, self.t);
        if t < LIFT0 || t > LIFT1 + 0.12 {
            return;
        }
        let y = hoop_y(t);
        let r = hoop_r(t, self.pr) * if t > LIFT1 { 1.0 - (t - LIFT1) / 0.12 } else { 1.0 };
        let keep_back = |g: f64| js::sin(g) < 0.0;
        let keep_front = |g: f64| js::sin(g) >= 0.0;
        let keep: &dyn Fn(f64) -> bool = if back { &keep_back } else { &keep_front };
        oval(p, 0.0, y, r, r * SY, |g: f64| if js::sin(g) > 0.5 { WHITE } else { c[6] }, if back { 0.8 } else { 1.0 }, Some(keep));
        if !back {
            oval(p, 0.0, y + 1.0, r - 0.5, r * SY, c[4], 1.0, Some(keep));
            for i in -2..=2 {
                p.glow(i as f64 * r * HOOP_STEP, y, HOOP_GLOW, c[5], 0.32);
            }
        }
    }

    // the spiralling motes, each popping into a heart or a sparkle at the end of its ride
    fn riders(&self, p: &mut Painter, back: bool) {
        let (c, t) = (&self.c, self.t);
        for m in &self.motes {
            let a = t - m.t0;
            if a < 0.0 {
                continue;
            }
            if a < m.life {
                let [x, y, z] = m.at(a);
                if (z < 0.0) != back {
                    continue;
                }
                for j in 0..7 {
                    let aj = a - j as f64 * 0.03;
                    if aj < 0.0 {
                        break;
                    }
                    let [tx, ty, tz] = m.at(aj);
                    if (tz < 0.0) != back {
                        continue;
                    }
                    p.dot(tx, ty, if j == 0 { WHITE } else if j < 3 { c[6] } else { c[5] }, (1.0 - j as f64 / 7.0) * if back { 0.6 } else { 1.0 });
                }
                p.glow(x, y, 4.0, c[5], if back { 0.2 } else { 0.4 });
                continue;
            }
            // the pop
            let u = (a - m.life) / 0.36;
            if u >= 1.0 || back {
                continue;
            }
            let [x, y, _] = m.at(m.life);
            let k = 1.0 - smooth(0.5, 1.0, u);
            if u < 0.12 {
                sparkle(p, x, y, 3.0, WHITE, c[6], 0.5);
            } else if m.kind {
                heart(p, x, y - u * POP_RISE[0], c, k);
            } else {
                sparkle(p, x, y - u * POP_RISE[1], 1.0 + 2.0 * k * (0.7 + 0.3 * js::sin(a * 30.0)), WHITE, c[5], 0.45 * k);
            }
        }
    }
}

impl Sim for Heal {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (c, r, t) = (&self.c, &self.r, self.t);
        // the hoop leaves sparkles on the body as it passes each row
        if t > LIFT0 && t < LIFT1 {
            let yy = js::round(hoop_y(t));
            let mut y = self.last_row;
            while y > yy {
                if let Some(xs) = self.rows.get(&(y as i64)) {
                    if r.chance(self.sparkle) {
                        let x = r.pick(xs) + r.range(-1.0, 1.0) * SPARK_X;
                        let vx = r.range(-SPARK_VX, SPARK_VX);
                        let vy = -r.range(SPARK_VY[0], SPARK_VY[1]);
                        let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                        let col = if r.chance(0.5) { WHITE } else { c[6] };
                        let size = r.range(SPARK_SIZE[0], SPARK_SIZE[1]);
                        self.ps.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
                    }
                }
                y -= 1.0;
            }
            self.last_row = js::min(self.last_row, yy);
        }
        if !self.burst && t >= LIFT1 {
            self.burst = true;
            self.lights.add(0.0, TOPY, TOP_LIGHT[0], c[5], 0.55, 0.3);
            self.lights.add(0.0, TOPY, TOP_LIGHT[1], WHITE, 0.45, 0.08);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        // a warm pool under the flower
        let pool = smooth(0.0, 0.2, t) * (1.0 - smooth(1.3, 1.75, t));
        if pool > 0.0 {
            p.glow(0.0, POOL[0], POOL[1], self.c[4], 0.3 * pool);
        }
        p.on(Layer::Back);
        for k in 0..self.petals.len() {
            self.petal(p, k, true);
        }
        self.hoop(p, true);
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
        p.on(Layer::Back);
        self.riders(p, true);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let a_ = o.actor().unwrap();
        // drained of colour above the hoop, restored below it with a warm glow at the line
        let drain = smooth(0.0, 0.08, t);
        let dr = self.drain;
        if t < LIFT1 + 0.35 {
            let yy = if t < LIFT0 { 1.0 } else { hoop_y(t) };
            let done = t >= LIFT1;
            recolor(
                p,
                a_,
                |col, _x, y| {
                    let d = y - yy;
                    if !done && d < -0.5 {
                        let l = luma(col) * 0.88;
                        return mix(col, rgb(l * 236.0, l * 226.0, l * 222.0), dr * drain);
                    }
                    if !done && d < 1.0 {
                        return WHITE;
                    }
                    if !done && d < 2.5 {
                        return c[6];
                    }
                    let k = if done { 0.45 * (1.0 - seg(t, LIFT1, LIFT1 + 0.35)) } else { 0.5 * js::exp(-(d - 2.5) / 5.0) };
                    if k > 0.05 {
                        mix(col, c[5], k)
                    } else {
                        0
                    }
                },
                1.0,
            );
            if t > LIFT0 && !done {
                p.glow(0.0, yy, RIDE_GLOW, c[5], 0.35);
            }
        }
        for k in 0..self.petals.len() {
            self.petal(p, k, false);
        }
        self.hoop(p, false);
        if (LIFT1..LIFT1 + 0.25).contains(&t) {
            sparkle(p, 0.0, TOPY, TOP_ARM * (1.0 - (t - LIFT1) / 0.25), WHITE, c[5], 0.6);
        }
        self.riders(p, false);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
