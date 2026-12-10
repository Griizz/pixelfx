// The column (bands of the ramp across it, strands, pulses scrolling along it, a guide thread before it lands,
// rings riding it) is adapted from Sprite Fusion's open-source holy light
// (https://www.spritefusion.com/pixel-art-vfx/holy-light), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

const ORIGIN: [f64; 2] = [96.0, 128.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Warp in",
        desc: "A beam slams down, rings run down it and a scanline paints the hero in from head to toe, white-hot pixels cooling to their own colors; the beam pinches shut in sparks.",
        tags: &["scifi", "teleport", "warp", "beam", "spawn", "arrive", "one-shot"],
        size: [192.0, 168.0],
        origin: ORIGIN,
        duration: 3.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#0b1030", "#152a63", "#1d4f9e", "#2582d2", "#36b9ee", "#8ae8ff", "#d4fbff", "#ffffff"],
            "width": 15,
            "strands": 5,
            "ring_gap": 0.17,
            "gather": 0.8,
            "slam_sparks": 34,
            "slam_dust": 18,
            "snap_sparks": 22,
            "motes": 18,
            "glow": 1,
            "seed": 3
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("ring_gap", Step::Num(0.01)), ("gather", Step::Num(0.05)), ("glow", Step::Num(0.05))],
        controls: &[
            Control { key: "width", label: "Beam width", group: "Beam", help: "Half width of the beam.", kind: ControlKind::Num { min: 6.0, max: 30.0, step: 1.0 } },
            Control { key: "strands", label: "Beam strands", group: "Beam", help: "Thin bright threads drifting inside the beam.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "ring_gap", label: "Ring spacing", group: "Beam", help: "Time between rings running down the beam; smaller gives more rings.", kind: ControlKind::Num { min: 0.08, max: 0.4, step: 0.01 } },
            Control { key: "glow", label: "Beam glow", group: "Beam", help: "Strength of the light along the beam.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "gather", label: "Gathering streaks", group: "Landing", help: "How often energy streaks in before the beam lands.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "slam_sparks", label: "Slam sparks", group: "Landing", help: "Sparks thrown up when the beam slams down.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "slam_dust", label: "Slam vapour", group: "Landing", help: "Puffs of vapour blown out along the floor on the slam.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "snap_sparks", label: "Closing sparks", group: "Closing", help: "Sparks thrown out as the beam snaps shut.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "motes", label: "Rising motes", group: "Closing", help: "Motes that keep rising where the beam stood.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "palette", label: "Beam colours", group: "Colour", help: "Ramp of the beam's light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let inp = pose! { crouch: 7, lean: 3, fx: 9, fy: -12, bx: 12, by: -12, ffx: 8, fbx: -6 };
    Act {
        on_body: true,
        follow: Some(0.0),
        poses: Some(vec![
            key(0.0, inp.clone()),
            key(1.82, inp),
            key(2.05, pose! { crouch: 3, fx: 8, fy: -19, bx: 8, by: -18, ffx: 4, fbx: -3 }),
            key(2.5, READY.clone()),
            key(3.0, READY.clone()),
        ]),
        ..Act::DEFAULT
    }
}

// the beats: the guide thread, the slam, the tube opens, the scan, the cooling, the beam narrows, it snaps shut
const SLAM: f64 = 0.34;
const OPEN: f64 = 0.52;
const SCAN0: f64 = 0.62;
const SCAN1: f64 = 1.4;
const COOL: f64 = 0.42;
const DONE: f64 = SCAN1 + COOL;
const CLOSE: f64 = 1.9;
const SNAP: f64 = 2.16;
const TOP: f64 = -ORIGIN[1];

pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if t >= DONE { 1.0 } else { 0.0 }
}

// when the scanline crosses row y (top to bottom, easing in and out), for a body from y0 to the floor
fn scan_y(t: f64, y0: f64) -> f64 {
    lerp(y0 - 2.0, 1.0, ease::in_out_sine(clamp01((t - SCAN0) / (SCAN1 - SCAN0))))
}
fn scan_t(y: f64, y0: f64) -> f64 {
    SCAN0 + ((SCAN1 - SCAN0) * js::acos(1.0 - 2.0 * clamp01((y + 0.5 - (y0 - 2.0)) / (3.0 - y0)))) / PI
}

// the beam's half width over time: overshoots as it lands, hums, narrows to a thread
fn width_at(t: f64, w: f64) -> f64 {
    if t < SLAM {
        return 0.0;
    }
    if t < CLOSE {
        return w * (1.0 + 0.45 * js::exp(-(t - SLAM) * 14.0) + 0.03 * js::sin(t * 31.0));
    }
    lerp(w, 0.7, ease::out_cubic(clamp01((t - CLOSE) / (SNAP - CLOSE))))
}

struct BodyPx {
    x: f64,
    y: f64,
    c: u32,
    edge: bool,
    ts: f64,
    j: f64,
}

struct WarpIn {
    c: Vec<u32>,
    w: f64,
    seed: f64,
    ay: f64,
    r: Rng,
    ps: Particles,
    lights: Lights,
    body: Vec<BodyPx>,
    rows: HashMap<i64, [f64; 2]>,
    rings: Vec<f64>,
    t: f64,
    slammed: bool,
    snapped: bool,
    next_ring: f64,
    last_row: f64,
    strands: usize,
    ring_gap: f64,
    gather: f64,
    n_slam: usize,
    n_dust: usize,
    n_snap: usize,
    n_motes: usize,
    glow: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let w = o.num("width");
    let seed = o.num("seed");
    let r = Rng::new(seed);
    let a = o.actor().expect("warp-in needs an actor");
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[3]]),
        haze: Some(c[5]),
        ..Default::default()
    });
    // the body: each filled pixel, its own color, whether it's on the outline, and each row's extent
    let m = &*a.mask;
    let pixels = a.pixels.as_deref().expect("warp-in needs actor pixels");
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && x < m.w as i64 && y < m.h as i64 && m.data[y as usize * m.w + x as usize] != 0;
    let mut body = Vec::new();
    let mut rows: HashMap<i64, [f64; 2]> = HashMap::new();
    for my in 0..m.h {
        for mx in 0..m.w {
            let i = my * m.w + mx;
            if m.data[i] == 0 {
                continue;
            }
            let (mxi, myi) = (mx as i64, my as i64);
            let x = a.x + mx as f64;
            let y = a.y + my as f64;
            let edge = !on(mxi - 1, myi) || !on(mxi + 1, myi) || !on(mxi, myi - 1) || !on(mxi, myi + 1);
            let col = if pixels[i] != 0 { pixels[i] } else { c[2] };
            body.push(BodyPx { x, y, c: col, edge, ts: scan_t(y, a.y), j: rand!(seed, mx, my) });
            let rr = rows.get(&(y as i64)).copied().unwrap_or([x, x]);
            rows.insert(y as i64, [js::min(rr[0], x), js::max(rr[1], x)]);
        }
    }
    Box::new(WarpIn {
        c,
        w,
        seed,
        ay: a.y,
        r,
        ps,
        lights: Lights::new(),
        body,
        rows,
        rings: Vec::new(),
        t: 0.0,
        slammed: false,
        snapped: false,
        next_ring: SLAM + 0.08,
        last_row: a.y - 3.0,
        strands: o.num("strands") as usize,
        ring_gap: o.num("ring_gap"),
        gather: o.num("gather"),
        n_slam: o.num("slam_sparks") as usize,
        n_dust: o.num("slam_dust") as usize,
        n_snap: o.num("snap_sparks") as usize,
        n_motes: o.num("motes") as usize,
        glow: o.num("glow"),
    })
}

impl WarpIn {
    fn column(&self, p: &mut Painter) {
        let (t, c, ww) = (self.t, &self.c, self.w);
        let w = width_at(t, ww);
        if w <= 0.05 || t > SNAP + 0.14 {
            return;
        }
        // it falls from the sky as it lands, and snaps back up into it at the end
        let bottom = if t - SLAM < 0.06 {
            lerp(TOP, 0.0, ease::in_cubic(clamp01((t - SLAM) / 0.06) * 0.5 + 0.5))
        } else if t > SNAP {
            lerp(0.0, TOP, ease::out_expo((t - SNAP) / 0.14))
        } else {
            0.0
        };
        // the core hollows out from the middle into a tube of light, and the tube's walls close into a thread
        let hero = t - SLAM < 0.07;
        let hollow = 0.78 * smooth(OPEN - 0.16, OPEN, t);
        let thin = 1.0 - clamp01((w - 1.5) / (ww - 1.5));
        let mut y = TOP.floor();
        while y < bottom {
            let pulse = if ((((y - TOP) * 0.028 - t * 2.6) % 1.0) + 1.0) % 1.0 < 0.09 { 1.0 } else { 0.0 };
            let mut x = (-w * 1.35).floor();
            while x <= (w * 1.35).ceil() {
                let q = (x + 0.5).abs() / w;
                if q > 1.35 {
                    x += 1.0;
                    continue;
                }
                if hero {
                    p.dot(
                        x,
                        y,
                        if q < 0.55 {
                            WHITE
                        } else if q < 0.8 {
                            c[6]
                        } else if q < 1.0 {
                            c[5]
                        } else {
                            c[4]
                        },
                        if q < 1.0 { 1.0 } else { (1.35 - q) / 0.35 },
                    );
                    x += 1.0;
                    continue;
                }
                if w < 2.4 {
                    p.dot(x, y, if q < 0.7 { WHITE } else { c[6] }, if q < 1.0 { 1.0 } else { (1.35 - q) / 0.35 });
                    x += 1.0;
                    continue;
                }
                // strands: thin bright threads drifting inside the beam
                let mut strand = 0.0;
                for s in 0..self.strands {
                    let sf = s as f64;
                    if ((x + 0.5) / w - (rand!(self.seed, sf) - 0.5) * 1.3 - 0.06 * js::sin(t * (1.5 + sf) + sf * 2.0)).abs() < 0.05 {
                        strand = 1.0;
                    }
                }
                if q < hollow {
                    p.blend(x + 0.5, y + 0.5, if strand != 0.0 || pulse != 0.0 { c[6] } else { c[5] }, clamp01(0.12 + 0.3 * q * q + 0.3 * strand + 0.25 * pulse + 0.7 * thin));
                } else if q < 0.78 {
                    let lvl = js::max(0.0, (if q < 0.22 { 0.0 } else if q < 0.45 { 1.0 } else { 2.0 }) - pulse - strand);
                    p.px(x, y, if lvl == 0.0 { WHITE } else { c[(7.0 - lvl) as usize] });
                } else if q < 0.96 {
                    p.px(x, y, if q > 0.86 && q < 0.93 { WHITE } else { c[6] });
                } else {
                    p.dot(x, y, if q < 1.1 { c[5] } else { c[4] }, (1.35 - q) / 0.39);
                }
                x += 1.0;
            }
            // light rides the walls, not the middle, so the body being built inside stays readable
            if (js::i32(y) & 7) == 0 {
                let r = js::min(w + 8.0, y - TOP + 2.0);
                if hollow < 0.4 {
                    p.glow(0.0, y, js::min(w * 2.6 + 6.0, y - TOP + 2.0), c[4], (if hero { 0.55 } else { 0.32 }) * self.glow);
                } else {
                    for s in [-1.0, 1.0] {
                        p.glow(s * (w + 3.0), y, r, c[4], 0.24 * self.glow);
                    }
                }
            }
            y += 1.0;
        }
    }

    // a ring riding down the beam: the near half in front, the far half behind
    fn ring(&self, p: &mut Painter, near: bool) {
        let (t, c) = (self.t, &self.c);
        let w = width_at(t, self.w);
        for &t0 in &self.rings {
            let k = (t - t0) / 0.5;
            if !(0.0..1.0).contains(&k) {
                continue;
            }
            let y = lerp(TOP + 6.0, -1.0, ease::in_quad(k));
            let rx = w * 1.18 + 1.0;
            let cc = if k < 0.25 { WHITE } else { c[6] };
            band(p, 0.0, y, rx, 2.6 / rx, 1.5, 1.0, &[c[3], c[5], cc, WHITE], |g| (js::sin(g) >= 0.0) == near, false);
            if near {
                p.glow(0.0, y, rx + 6.0, c[5], 0.25);
            }
        }
    }

    // the floor where the beam stands: a pool of light, ripples where rings land, the slam's shockwave
    fn floor(&self, p: &mut Painter, near: bool) {
        let (t, c, ww) = (self.t, &self.c, self.w);
        let on = if t < SLAM { smooth(0.0, SLAM, t) * 0.5 } else { 1.0 - smooth(SNAP, SNAP + 0.5, t) };
        if !near && on > 0.01 {
            let rx = ww * 1.9 + if t < SLAM { 0.0 } else { 2.0 * js::sin(t * 6.0) };
            let ry = 4.0;
            for y in -4..=4 {
                let y = y as f64;
                let mut x = (-rx).floor();
                while x <= rx.ceil() {
                    let d = js::hypot((x + 0.5) / rx, (y + 0.5) / ry);
                    if d <= 1.0 {
                        p.dot(
                            x,
                            y,
                            if d < 0.35 {
                                c[7]
                            } else if d < 0.6 {
                                c[6]
                            } else if d < 0.85 {
                                c[5]
                            } else {
                                c[4]
                            },
                            on * clamp01((1.05 - d) * 2.4),
                        );
                    }
                    x += 1.0;
                }
            }
            for x in [-rx * 0.6, 0.0, rx * 0.6] {
                p.glow(x, -1.0, rx * 1.3, c[4], 0.3 * on);
            }
        }
        let keep = |g: f64| (js::sin(g) >= 0.0) == near;
        for &t0 in &self.rings {
            let k = (t - t0 - 0.5) / 0.35;
            if (0.0..1.0).contains(&k) {
                band(p, 0.0, 0.0, ww * (1.2 + 1.3 * ease::out_cubic(k)), 0.16, 1.5, 1.0 - k, &[c[3], c[4], c[5], c[6]], keep, false);
            }
        }
        for [d, s] in [[0.0, 1.0], [0.08, 0.65]] {
            let k = (t - SLAM - d) / 0.55;
            if (0.0..1.0).contains(&k) {
                band(p, 0.0, 0.5, 92.0 * s * ease::out_cubic(k), 0.16, js::max(1.0, 5.0 * (1.0 - k)), 1.15 - k, &[c[3], c[5], c[6], WHITE], keep, k < 0.25);
            }
        }
        let k = (t - SNAP) / 0.45;
        if (0.0..1.0).contains(&k) {
            band(p, 0.0, 0.0, 10.0 + 26.0 * ease::out_cubic(k), 0.16, 2.0 * (1.0 - k) + 0.5, 1.1 - k, &[c[4], c[5], c[6], WHITE], keep, k < 0.3);
        }
    }

    // the hero, built out of light: the blueprint first, then each row as the scanline crosses it, white-hot
    // and cooling through the beam's color to its own
    fn hero(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if t >= DONE || t < SCAN0 - 0.2 {
            return;
        }
        let blink = (t * 24.0).floor();
        for b in &self.body {
            let a = t - b.ts;
            if a < 0.0 {
                if b.edge && rand!(b.x, b.y, blink) < 0.6 {
                    p.dot(b.x, b.y, c[1], 0.8 * smooth(SCAN0 - 0.25, SCAN0 - 0.05, t));
                }
                continue;
            }
            let k = a / COOL;
            // the newest rows jitter sideways a pixel, as if still arriving
            let dx = if a < 0.06 && b.j < 0.3 { if b.j < 0.15 { -1.0 } else { 1.0 } } else { 0.0 };
            p.px(
                b.x + dx,
                b.y,
                if k < 0.18 {
                    WHITE
                } else if k < 0.45 {
                    mix(b.c, c[6], 0.72)
                } else if k < 0.75 {
                    mix(b.c, c[5], 0.38)
                } else {
                    b.c
                },
            );
            if k < 0.5 {
                p.light(b.x + dx, b.y, c[5], 0.22 * (1.0 - k / 0.5));
            }
        }
    }

    // the scanline: a white rule across the beam, hottest where it crosses the body, sparking at its edges
    fn scanline(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if !(SCAN0..=SCAN1).contains(&t) {
            return;
        }
        let y = scan_y(t, self.ay).floor();
        let w = width_at(t, self.w) * 1.5;
        let r = self.rows.get(&(y as i64)).copied();
        let mut x = (-w).floor();
        while x <= w.ceil() {
            let inside = r.is_some_and(|r| x >= r[0] && x <= r[1]);
            p.dot(x, y, if inside { WHITE } else { c[6] }, if inside { 1.0 } else { 1.0 - (x + 0.5).abs() / (w + 1.0) });
            x += 1.0;
        }
        p.glow_line(-w, y, w, y, 5.0, c[5], 0.5);
        if let Some(r) = r {
            for x in r {
                sparkle(p, x + 0.5, y, 2.0, c[6], c[5], 0.3);
            }
        }
    }
}

impl Sim for WarpIn {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (t, ww) = (self.t, self.w);
        let (r, c) = (&self.r, &self.c);
        let ps = &mut self.ps;
        // gathering: energy streaks in toward the spot, vapour slides along the floor
        if t < SLAM - 0.04 {
            if r.chance(self.gather) {
                let a = r.range(-PI * 0.95, -PI * 0.05);
                let d = r.range(30.0, 64.0);
                let tt = r.range(0.18, 0.28);
                let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
                let x = js::cos(a) * d;
                let y = js::sin(a) * d * 0.8 - 2.0;
                let h = js::hypot(x, y + 2.0);
                let l = if h == 0.0 || h.is_nan() { 1.0 } else { h };
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                ps.spawn(P::STREAK, x, y, (-x / l) * v, (-(y + 2.0) / l) * v, tt, col, 1.0, 0.0, 0);
            }
            if r.chance(0.12) {
                let s = r.sign();
                let x = s * r.range(30.0, 56.0);
                let y = -r.range(0.0, 2.0);
                let vx = -s * r.range(40.0, 70.0);
                let vy = -r.range(0.0, 4.0);
                let life = r.range(0.3, 0.45);
                let sz = r.range(2.0, 3.0);
                ps.spawn(P::VAPOUR, x, y, vx, vy, life, c[5], sz, 0.0, 0);
            }
        }
        if t >= SLAM && !self.slammed {
            self.slammed = true;
            self.lights.add(0.0, -40.0, 120.0, c[4], 1.0, 0.55);
            self.lights.add(0.0, -10.0, 44.0, WHITE, 0.9, 0.14);
            for _ in 0..self.n_slam {
                let a = -PI / 2.0 + r.sign() * r.range(0.35, 1.45);
                let sp = r.range(110.0, 270.0);
                let x = r.range(-ww, ww) * 0.6;
                let life = r.range(0.25, 0.75);
                ps.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.n_dust {
                let s = r.sign();
                let x = s * r.range(4.0, 18.0);
                let y = -r.range(0.0, 4.0);
                let vx = s * r.range(40.0, 150.0);
                let vy = -r.range(2.0, 18.0);
                let life = r.range(0.5, 0.95);
                let col = if r.chance(0.6) { c[6] } else { c[5] };
                let sz = r.range(3.0, 6.0);
                ps.spawn(P::VAPOUR, x, y, vx, vy, life, col, sz, 0.0, 0);
            }
            for _ in 0..10 {
                let x = r.range(-ww, ww) * 1.3;
                let y = -r.range(2.0, 40.0);
                let vx = r.range(-20.0, 20.0);
                let vy = -r.range(10.0, 40.0);
                let life = r.range(0.4, 0.8);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let sz = r.range(1.0, 2.2);
                ps.spawn(P::STAR, x, y, vx, vy, life, col, sz, 0.0, 0);
            }
        }
        if self.slammed && t < CLOSE {
            // rings ride down, light falls down the beam, glints wink at its walls
            if t >= self.next_ring {
                self.rings.push(self.next_ring);
                self.next_ring += self.ring_gap;
            }
            let w = width_at(t, ww);
            if r.chance(0.5) {
                let x = r.range(-0.8, 0.8) * w;
                let y = TOP + r.range(9.0, 36.0);
                let vy = r.range(60.0, 110.0);
                let life = r.range(0.3, 0.45);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                ps.spawn(P::STREAK, x, y, 0.0, vy, life, col, 1.0, 0.0, 0);
            }
            if r.chance(0.18) {
                let x = r.sign() * w * r.range(0.8, 1.3);
                let y = -r.range(4.0, 70.0);
                let vy = -r.range(5.0, 20.0);
                let life = r.range(0.3, 0.6);
                let sz = r.range(0.6, 1.8);
                ps.spawn(P::STAR, x, y, 0.0, vy, life, c[6], sz, 0.0, 0);
            }
            if r.chance(0.1) {
                let s = r.sign();
                let x = s * r.range(8.0, 16.0);
                let y = -r.range(0.0, 3.0);
                let vx = s * r.range(20.0, 50.0);
                let vy = -r.range(2.0, 8.0);
                let life = r.range(0.5, 0.8);
                let sz = r.range(2.5, 4.0);
                ps.spawn(P::VAPOUR, x, y, vx, vy, life, c[5], sz, 0.0, 0);
            }
        }
        // the scanline spits light off the edges of the body as it crosses
        if t > SCAN0 && t < SCAN1 {
            let y = scan_y(t, self.ay).floor();
            if y != self.last_row {
                self.last_row = y;
                if let Some(rw) = self.rows.get(&(y as i64)).copied() {
                    if r.chance(0.7) {
                        for (x, s) in [(rw[0], -1.0), (rw[1] + 1.0, 1.0)] {
                            if r.chance(0.6) {
                                let vx = s * r.range(40.0, 90.0);
                                let vy = r.range(-20.0, 10.0);
                                let life = r.range(0.15, 0.3);
                                let col = if r.chance(0.5) { WHITE } else { c[6] };
                                ps.spawn(P::MOTE, x, y, vx, vy, life, col, 0.6, 0.0, 0);
                            }
                        }
                    }
                }
            }
        }
        if t >= DONE && t - dt < DONE {
            // set: a glint or two on the new body
            for _ in 0..6 {
                let b = &self.body[(r.next() * self.body.len() as f64).floor() as usize];
                let vx = r.range(-6.0, 6.0);
                let vy = -r.range(6.0, 20.0);
                let life = r.range(0.4, 0.8);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let sz = r.range(1.0, 2.0);
                ps.spawn(P::STAR, b.x + 0.5, b.y + 0.5, vx, vy, life, col, sz, 0.0, 0);
            }
        }
        if t >= SNAP && !self.snapped {
            self.snapped = true;
            self.lights.add(0.0, -1.0, 32.0, c[4], 0.5, 0.25);
            self.lights.add(0.0, -1.0, 10.0, WHITE, 0.5, 0.08);
            for _ in 0..self.n_snap {
                let a = -PI / 2.0 + r.range(-1.4, 1.4);
                let sp = r.range(90.0, 260.0);
                let x = r.range(-2.0, 2.0);
                let life = r.range(0.2, 0.6);
                ps.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..12 {
                let x = r.range(-16.0, 16.0);
                let y = -r.range(0.0, 46.0);
                let vx = r.range(-10.0, 10.0);
                let vy = -r.range(8.0, 26.0);
                let life = r.range(0.5, 0.9);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let sz = r.range(0.6, 1.8);
                ps.spawn(P::STAR, x, y, vx, vy, life, col, sz, 0.0, 0);
            }
            // where the beam stood, motes keep rising for a while
            for _ in 0..self.n_motes {
                let k = if r.chance(0.6) { P::STAR } else { P::MOTE };
                let x = r.range(-6.0, 6.0);
                let y = -r.range(10.0, 100.0);
                let vx = r.range(-6.0, 6.0);
                let vy = -r.range(14.0, 40.0);
                let life = r.range(0.5, 0.75);
                let col = if r.chance(0.4) {
                    WHITE
                } else if r.chance(0.5) {
                    c[6]
                } else {
                    c[5]
                };
                let sz = r.range(0.5, 1.4);
                let dl = r.range(0.0, 0.25);
                ps.spawn(k, x, y, vx, vy, life, col, sz, dl, 0);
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
        self.floor(p, false);
        self.ring(p, false);
        p.on(Layer::Base);
        self.column(p);
        // the guide thread: a dotted line pricking down to the spot, brightening
        if t < SLAM {
            let a = smooth(0.0, SLAM * 0.8, t) * 0.8;
            let head = lerp(TOP, 0.0, ease::out_cubic(clamp01(t / (SLAM * 0.6))));
            let mut y = TOP;
            while y < head {
                p.dot(0.0, y, if (js::i32(y) & 1) == 0 { c[6] } else { c[5] }, a * (0.35 + 0.65 * ((y - TOP) / -TOP)));
                y += 1.0;
            }
            p.glow(0.0, head, 10.0, c[5], 0.5 * a);
            p.on(Layer::Back);
            // a target on the floor, closing in
            let rx = lerp(34.0, 12.0, ease::out_cubic(t / SLAM));
            let k = smooth(0.0, 0.15, t);
            for i in 0..48 {
                let g = (i as f64 / 48.0) * TAU + t * 3.0;
                if (i / 4) % 2 != 0 {
                    continue;
                }
                p.dot(js::cos(g) * rx, js::sin(g) * rx * 0.16, if i % 4 == 0 { WHITE } else { c[5] }, k);
            }
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (t, c) = (self.t, &self.c);
        self.hero(p);
        self.scanline(p);
        self.ring(p, true);
        self.floor(p, true);
        // the set body's outline flares as it lands, then fades
        if (DONE..DONE + 0.3).contains(&t) {
            let a = o.actor().expect("warp-in needs an actor");
            p.outline(&a.mask, a.x, a.y, c[6], 1.0 - (t - DONE) / 0.3);
        }
        if t > SLAM && t < SLAM + 0.16 {
            sparkle(p, 0.0, -2.0, 12.0 * (1.0 - (t - SLAM) / 0.16), c[6], c[5], 0.6);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
