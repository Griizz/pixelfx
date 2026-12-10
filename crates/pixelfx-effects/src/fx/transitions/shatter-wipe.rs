// The impact flash, cracks racing out from the impact, the white flash before the burst, and the glass
// splinters, glints and cold light of the burst are adapted from Sprite Fusion's open-source ice shatter
// (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{fill_convex, rect, screen_meta, Clip, H, W};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.8;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "Shatter wipe",
        desc: "A dark glass pane drops over the screen and bounces; cracks race out from an impact with a flash, then it bursts into tumbling glass shards with lit edges that fall away.",
        tags: ["shatter", "glass", "break", "shards", "wipe"],
        duration: D,
        options: r##"{ "color": "#0b0a10", "seed": 2, "palette": ["#0c1430", "#162c5c", "#1f4f94", "#2f7fcc", "#58b4ec", "#9bdcff", "#d8f4ff", "#ffffff"], "rays": 13, "coverage": 0.78, "rest": 0.3, "crack": 1, "wave": 520, "hit": 16, "burst": 46, "dust": 14, "gravity": 950, "flash": 1 }"##,
        controls: &[
            Control { key: "rays", label: "Crack rays", group: "Cracks", help: "How many cracks run out from the impact.", kind: ControlKind::Count { min: 6, max: 20 } },
            Control { key: "coverage", label: "Crack rings", group: "Cracks", help: "How many ring cracks join the rays; low gives long wedges.", kind: ControlKind::Num { min: 0.4, max: 1.2, step: 0.02 } },
            Control { key: "crack", label: "Crack speed", group: "Cracks", help: "Scales how fast the cracks race out.", kind: ControlKind::Num { min: 0.4, max: 2.5, step: 0.05 } },
            Control { key: "rest", label: "Pane bounce", group: "Pane", help: "How much of its speed the pane keeps on each bounce.", kind: ControlKind::Num { min: 0.1, max: 0.6, step: 0.02 } },
            Control { key: "wave", label: "Burst speed", group: "Burst", help: "How fast the break spreads out from the impact.", kind: ControlKind::Num { min: 200.0, max: 1200.0, step: 20.0 } },
            Control { key: "gravity", label: "Shard gravity", group: "Burst", help: "How hard the shards fall away.", kind: ControlKind::Num { min: 300.0, max: 2000.0, step: 50.0 } },
            Control { key: "hit", label: "Impact splinters", group: "Splinters", help: "Splinters thrown back at the first blow.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "burst", label: "Burst splinters", group: "Splinters", help: "Splinters thrown out when the pane bursts.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "dust", label: "Glass dust", group: "Splinters", help: "Puffs of glass dust at the burst.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "flash", label: "Flash strength", group: "Splinters", help: "Strength of the flashes at the blow and the burst.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "color", label: "Glass colour", group: "Colour", help: "Colour of the dark glass pane.", kind: ControlKind::Color },
            Control { key: "palette", label: "Ice palette", group: "Colour", help: "Edge and light colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
    },
    create: Some(create),
    ..Effect::EMPTY
};

const LAND: f64 = 0.55;
const GP: f64 = (2.0 * H) / (LAND * LAND);
const CRACK: f64 = 1.32;
const BREAK: f64 = 1.62;
const LX: f64 = -0.6; // light comes from the top left
const LY: f64 = -0.8;
const L3: [f64; 3] = [-0.42, -0.56, 0.71]; // and a little from the front, for the faces

struct Bounce {
    t0: f64,
    v: f64,
    tt: f64,
}

// the pane's top edge over time: it falls from above the screen, lands, bounces twice and settles
fn bounces(rest: f64) -> Vec<Bounce> {
    let mut out = Vec::new();
    let mut t0 = LAND;
    let mut v = GP * LAND * rest;
    for _ in 0..3 {
        out.push(Bounce { t0, v, tt: (2.0 * v) / GP });
        t0 += (2.0 * v) / GP;
        v *= rest;
    }
    out
}

fn pane_y(t: f64, bs: &[Bounce]) -> f64 {
    if t < LAND {
        return -H + 0.5 * GP * t * t;
    }
    for b in bs {
        if t < b.t0 + b.tt {
            return -(b.v * (t - b.t0) - 0.5 * GP * js::pow(t - b.t0, 2.0));
        }
    }
    0.0
}

struct Crack {
    x: f64,
    y: f64,
    t0: f64,
}

#[derive(Default)]
struct Cell {
    pts: Vec<[f64; 2]>,
    lp: Vec<[f64; 2]>,
    cx: f64,
    cy: f64,
    d: f64,
    r: f64,
    tb: f64,
    broke: bool,
    gone: bool,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    phi: f64,
    vphi: f64,
    psi: f64,
    z: f64,
    vz: f64,
    g: f64,
    edge_on: bool,
}

struct Pattern {
    ix: f64,
    iy: f64,
    cracks: Vec<Crack>,
    cells: Vec<Cell>,
}

const RING: [f64; 9] = [0.0, 9.0, 21.0, 37.0, 58.0, 86.0, 122.0, 168.0, 232.0];

// the break: jagged rays out of the impact crossed by rings, every crack shared by the two cells it splits
fn pattern(r: &Rng, nr: usize, cover: f64, cspeed: f64, wave: f64) -> Pattern {
    let ix = W * r.range(0.4, 0.6);
    let iy = H * r.range(0.36, 0.54);
    let nrf = nr as f64;
    let ang: Vec<f64> = (0..nr).map(|i| ((i as f64 + r.range(-0.3, 0.3)) / nrf) * TAU).collect();
    let speed: Vec<f64> = ang.iter().map(|_| r.range(800.0, 1300.0) * cspeed).collect();
    let v: Vec<Vec<[f64; 2]>> = ang
        .iter()
        .map(|&a| {
            RING.iter()
                .enumerate()
                .map(|(j, &rr0)| {
                    if j == 0 {
                        return [ix, iy];
                    }
                    let rr = rr0 * r.range(0.84, 1.16);
                    let aa = a + r.range(-0.07, 0.07);
                    [ix + js::cos(aa) * rr, iy + js::sin(aa) * rr]
                })
                .collect()
        })
        .collect();
    let jag = |a: [f64; 2], bp: [f64; 2]| -> Vec<[f64; 2]> {
        let dx = bp[0] - a[0];
        let dy = bp[1] - a[1];
        let h = js::hypot(dx, dy);
        let l = if h == 0.0 || h.is_nan() { 1.0 } else { h };
        let n = if l > 18.0 { 2 } else { 1 };
        let mut out = vec![a];
        for k in 1..=n {
            let f = k as f64 / (n as f64 + 1.0) + r.range(-0.08, 0.08);
            let off = r.range(-1.0, 1.0) * js::min(3.0, l * 0.07);
            out.push([a[0] + dx * f - (dy / l) * off, a[1] + dy * f + (dx / l) * off]);
        }
        out.push(bp);
        out
    };
    let rad: Vec<Vec<Vec<[f64; 2]>>> = v.iter().map(|vi| (0..vi.len() - 1).map(|j| jag(vi[j], vi[j + 1])).collect()).collect();
    let ring: Vec<Vec<Vec<[f64; 2]>>> =
        (0..nr).map(|i| (0..RING.len()).map(|j| if j != 0 { jag(v[i][j], v[(i + 1) % nr][j]) } else { Vec::new() }).collect()).collect();
    // real glass breaks into long wedges: rings near the impact are whole, further out they're broken arcs
    let keep: Vec<Vec<bool>> = (0..nr)
        .map(|_| (0..RING.len()).map(|j| j <= 2 || j == RING.len() - 1 || r.chance(cover - 0.07 * j as f64)).collect())
        .collect();
    // when a crack gets to each pixel: rays race out at their own speed, rings snap across once both rays pass
    let mut cracks: Vec<Crack> = Vec::new();
    let reach = |i: usize, x: f64, y: f64| CRACK + js::hypot(x - ix, y - iy) / speed[i];
    let trace = |cracks: &mut Vec<Crack>, pts: &[[f64; 2]], when: &dyn Fn(f64, f64) -> f64| {
        for k in 1..pts.len() {
            let [ax, ay] = pts[k - 1];
            let [bx, by] = pts[k];
            let n = (js::hypot(bx - ax, by - ay) * 2.0).ceil();
            let mut s = 0.0;
            while s < n {
                let x = ax + ((bx - ax) * s) / n;
                let y = ay + ((by - ay) * s) / n;
                if x >= 0.0 && y >= 0.0 && x < W && y < H {
                    cracks.push(Crack { x: x.floor(), y: y.floor(), t0: when(x, y) });
                }
                s += 1.0;
            }
        }
    };
    for (i, rad_i) in rad.iter().enumerate() {
        for e in rad_i {
            trace(&mut cracks, e, &|x: f64, y: f64| reach(i, x, y));
        }
    }
    for i in 0..nr {
        for j in 1..RING.len() - 1 {
            if !keep[i][j] {
                continue;
            }
            let i2 = (i + 1) % nr;
            let e = &ring[i][j];
            let start = js::max(reach(i, v[i][j][0], v[i][j][1]), reach(i2, v[i2][j][0], v[i2][j][1])) + r.range(0.02, 0.07);
            let [ax, ay] = e[0];
            trace(&mut cracks, e, &|x: f64, y: f64| start + js::hypot(x - ax, y - ay) / 420.0);
        }
    }
    cracks.sort_by(|a, b| (a.t0 - b.t0).partial_cmp(&0.0).unwrap());
    let mut cells = Vec::new();
    for i in 0..nr {
        let mut j = 0;
        while j < RING.len() - 1 {
            // a wedge from ring j out to the next ring crack that's there
            let mut jb = j;
            while !keep[i][jb + 1] {
                jb += 1;
            }
            let i2 = (i + 1) % nr;
            let side = |rr: usize| -> Vec<[f64; 2]> {
                let mut out = Vec::new();
                for (k, e) in rad[rr][j..jb + 1].iter().enumerate() {
                    out.extend_from_slice(if k != 0 { &e[1..] } else { &e[..] });
                }
                out
            };
            let mut pts = side(i);
            pts.extend_from_slice(&ring[i][jb + 1][1..]);
            let mut s2 = side(i2);
            s2.reverse();
            pts.extend_from_slice(&s2[1..]);
            if j != 0 {
                let mut rj = ring[i][j].clone();
                rj.reverse();
                let len = rj.len();
                pts.extend_from_slice(&rj[1..len - 1]);
            } else {
                pts.pop();
            }
            let mut x0 = f64::INFINITY;
            let mut y0 = f64::INFINITY;
            let mut x1 = f64::NEG_INFINITY;
            let mut y1 = f64::NEG_INFINITY;
            for &[x, y] in &pts {
                x0 = js::min(x0, x);
                x1 = js::max(x1, x);
                y0 = js::min(y0, y);
                y1 = js::max(y1, y);
            }
            if !(x1 < 0.0 || y1 < 0.0 || x0 >= W || y0 >= H) {
                // a shard of what's on screen: centered on the visible part, so it spins about what you see
                let cx = (clamp(x0, 0.0, W) + clamp(x1, 0.0, W)) / 2.0;
                let cy = (clamp(y0, 0.0, H) + clamp(y1, 0.0, H)) / 2.0;
                let d = js::hypot(cx - ix, cy - iy);
                let lp = pts.iter().map(|&[x, y]| [x - cx, y - cy]).collect();
                let rr = js::hypot(x1 - x0, y1 - y0) / 2.0;
                let tb = BREAK + d / wave + r.range(0.0, 0.04);
                cells.push(Cell { pts, lp, cx, cy, d, r: rr, tb, ..Cell::default() });
            }
            j = jb + 1;
        }
    }
    Pattern { ix, iy, cracks, cells }
}

struct ShatterWipe {
    c: Vec<u32>,
    ink: u32,
    r: Rng,
    pat: Pattern,
    bounces: Vec<Bounce>,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    t: f64,
    bounce: i32,
    struck: bool,
    burst: bool,
    end: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let ink = o.color("color");
    let r = Rng::new(o.num("seed"));
    let pat = pattern(&r, o.num("rays") as usize, o.num("coverage"), o.num("crack"), o.num("wave"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    Box::new(ShatterWipe {
        c,
        ink,
        r,
        pat,
        bounces: bounces(o.num("rest")),
        ps,
        bits: Bits::new(BitsOpts::default()),
        lights: Lights::new(),
        t: 0.0,
        bounce: -1,
        struck: false,
        burst: false,
        end: D - 0.05,
    })
}

/// The spawners `create` closes over (they read t and draw from the shared rng).
struct Spawn<'a> {
    c: &'a [u32],
    r: &'a Rng,
    t: f64,
    end: f64,
}

impl Spawn<'_> {
    // glass splinters thrown from (x, y): little white-tipped streaks that tumble and fall
    #[allow(clippy::too_many_arguments)]
    fn splinters(&self, bits: &mut Bits, x: f64, y: f64, n: usize, vx: f64, vy: f64, spread: f64, sp0: f64, sp1: f64) {
        let (c, r) = (self.c, self.r);
        for _ in 0..n {
            let a = js::atan2(vy, vx) + r.range(-spread, spread);
            let sp = r.range(sp0, sp1);
            let life = js::min(r.range(0.6, 1.2), self.end - self.t);
            if life > 0.2 {
                let an = r.range(0.0, TAU);
                let va = r.range(-20.0, 20.0);
                let s = r.range(1.5, 3.5);
                let col = r.pick(&[c[7], c[6], c[5]]);
                bits.add(Bit { kind: B::SHARD, x, y, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: 0.8, drag: 0.6, life, a: an, va, s, c: col, ..Bit::default() });
            }
        }
    }
    /// `glint(x, y, s = R.range(1, 2.4))`
    fn glint(&self, ps: &mut Particles, x: f64, y: f64, s: Option<f64>) {
        let r = self.r;
        let s = s.unwrap_or_else(|| r.range(1.0, 2.4));
        let vx = r.range(-8.0, 8.0);
        let vy = r.range(-10.0, 4.0);
        let life = js::min(r.range(0.3, 0.6), self.end - self.t);
        let col = if r.chance(0.5) { WHITE } else { self.c[6] };
        ps.spawn(P::STAR, x, y, vx, vy, life, col, s, 0.0, 0);
    }
}

impl Sim for ShatterWipe {
    fn update(&mut self, dt: f64, o: &Opts) {
        let (n_hit, n_burst, n_dust) = (o.num("hit") as usize, o.num("burst") as usize, o.num("dust") as usize);
        let (grav, fk) = (o.num("gravity"), o.num("flash"));
        self.t += dt;
        let t = self.t;
        let Self { c, r, pat, bounces, ps, bits, lights, end, .. } = self;
        let sp = Spawn { c, r, t, end: *end };
        let (ix, iy) = (pat.ix, pat.iy);
        // each landing: chips spring off the bottom edge, glints, a cold flash along it
        while self.bounce + 1 < bounces.len() as i32 && t >= bounces[(self.bounce + 1) as usize].t0 {
            self.bounce += 1;
            let k = bounces[self.bounce as usize].v / bounces[0].v;
            if k < 0.05 {
                continue;
            }
            for i in 0..5 {
                lights.add(W * (i as f64 + 0.5) / 5.0, H - 2.0, 70.0, c[5], 0.5 * k, 0.35);
            }
            let mut i = 0.0;
            while i < js::round(26.0 * k) {
                let x = r.range(4.0, W - 4.0);
                let vx = r.range(-0.4, 0.4);
                sp.splinters(bits, x, H - 1.0, 1, vx, -1.0, 0.5, 120.0 * k, 330.0 * k);
                i += 1.0;
            }
            let mut i = 0.0;
            while i < js::round(9.0 * k) {
                let x = r.range(8.0, W - 8.0);
                let y = H - r.range(2.0, 10.0);
                sp.glint(ps, x, y, None);
                i += 1.0;
            }
        }
        if !self.struck && t >= CRACK {
            // the blow: a white flash at the point of impact, a puff of splinters back off the glass
            self.struck = true;
            lights.add(ix, iy, 90.0, c[5], 0.8 * fk, 0.35);
            lights.add(ix, iy, 34.0, WHITE, 0.9 * fk, 0.1);
            sp.splinters(bits, ix, iy, n_hit, 0.0, -1.0, PI, 60.0, 240.0);
            for _ in 0..5 {
                let vx = r.range(-40.0, 40.0);
                let vy = r.range(-40.0, 30.0);
                let life = r.range(0.35, 0.6);
                let size = r.range(2.0, 3.5);
                ps.spawn(P::VAPOUR, ix, iy, vx, vy, life, c[6], size, 0.0, 0);
            }
        }
        // while the cracks run, glints chase their tips
        if t > CRACK && t < BREAK && r.chance(0.12) {
            let cr = &pat.cracks[r.int(0.0, pat.cracks.len() as f64 - 1.0) as usize];
            if cr.t0 < t {
                let s = r.range(0.6, 1.6);
                sp.glint(ps, cr.x, cr.y, Some(s));
            }
        }
        if !self.burst && t >= BREAK {
            // the burst: a cold flash, a spray of splinters and a breath of glass dust out of the impact
            self.burst = true;
            lights.add(ix, iy, 170.0, c[4], 0.55 * fk, 0.5);
            lights.add(ix, iy, 60.0, WHITE, 0.8 * fk, 0.14);
            sp.splinters(bits, ix, iy, n_burst, 0.0, -1.0, PI, 90.0, 340.0);
            for _ in 0..n_dust {
                let a = r.range(0.0, TAU);
                let s = r.range(30.0, 110.0);
                let life = r.range(0.45, 0.8);
                let col = if r.chance(0.6) { c[6] } else { c[5] };
                let size = r.range(3.0, 6.0);
                ps.spawn(P::VAPOUR, ix + js::cos(a) * 4.0, iy + js::sin(a) * 4.0, js::cos(a) * s, js::sin(a) * s, life, col, size, 0.0, 0);
            }
        }
        // the pane bursts outward from the impact: each shard flies off, tumbling, and falls away from the screen
        for s in pat.cells.iter_mut() {
            if !s.broke && t >= s.tb {
                s.broke = true;
                let dx = s.cx - ix;
                let dy = s.cy - iy;
                let h = js::hypot(dx, dy);
                let d = if h == 0.0 || h.is_nan() { 1.0 } else { h };
                let spd = r.range(40.0, 130.0) * (1.15 - js::min(1.0, s.d / 260.0));
                s.vx = (dx / d) * spd + r.range(-15.0, 15.0);
                s.vy = (dy / d) * spd * 0.6 - r.range(20.0, 90.0);
                s.a = 0.0;
                s.va = r.range(-2.5, 2.5) * (1.0 + 20.0 / (s.r + 10.0));
                s.phi = 0.0;
                s.vphi = r.sign() * r.range(3.0, 9.0);
                s.psi = r.range(0.0, TAU);
                s.z = 0.0;
                s.vz = r.range(0.25, 0.7);
                s.g = r.range(0.85, 1.1);
                s.edge_on = false;
                sp.splinters(bits, s.cx, s.cy, if s.r > 24.0 { 4 } else { 2 }, s.vx, s.vy, 1.2, 60.0, 220.0);
                if r.chance(0.15) {
                    let x = s.cx + r.range(-4.0, 4.0);
                    let y = s.cy + r.range(-4.0, 4.0);
                    sp.glint(ps, x, y, None);
                }
            }
            if !s.broke || s.gone {
                continue;
            }
            s.vy += grav * s.g * dt;
            s.vx -= s.vx * 0.3 * dt;
            s.cx += s.vx * dt;
            s.cy += s.vy * dt;
            s.a += s.va * dt;
            s.phi += s.vphi * dt;
            s.z += s.vz * dt;
            // turning edge-on to us it flashes: a glint where the light catches the glass
            let on = js::cos(s.phi).abs() < 0.2;
            if on && !s.edge_on && t < *end - 0.3 {
                let sz = r.range(1.4, 2.6);
                sp.glint(ps, s.cx, s.cy, Some(sz));
            }
            s.edge_on = on;
            if s.cy - s.r / (1.0 + s.z) > H + 2.0 {
                s.gone = true;
            }
        }
        ps.update(dt);
        bits.update(dt);
        lights.update(dt);
    }

    fn draw(&mut self, p0: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let (c, ink, t, pat) = (&self.c, self.ink, self.t, &self.pat);
        let clip = Clip::to(p0);
        if t < BREAK {
            // the pane: dark glass, a lit bevel along its falling edge, faint reflections that fade once it settles
            let yb = pane_y(t, &self.bounces) + H;
            let r1 = js::min(H, yb.floor());
            if r1 > 0.0 {
                rect(p0, 0.0, 0.0, W, r1, ink);
                let shine = 1.0 - smooth(0.98, 1.22, t);
                let y0 = yb - H;
                if shine > 0.0 {
                    for [off, w, a] in [[0.0, 16.0, 0.05], [22.0, 3.0, 0.1], [30.0, 1.0, 0.12]] {
                        let mut y = 0.0;
                        while y < r1 {
                            let xc = W * 0.18 + off + (H - (y - y0)) * 0.7;
                            let mut x = js::max(0.0, (xc - w / 2.0).floor());
                            while x < js::min(W, (xc + w / 2.0).ceil()) {
                                p0.blend(x + 0.5, y + 0.5, c[6], a * shine);
                                x += 1.0;
                            }
                            y += 1.0;
                        }
                    }
                    let st = if shine > 0.66 {
                        0
                    } else if shine > 0.33 {
                        1
                    } else {
                        2
                    };
                    for (dy, col) in [(1.0, c[6 - st * 2]), (2.0, c[4 - st]), (3.0, c[(2 - st as i32).max(1) as usize])] {
                        if r1 - dy >= 0.0 && r1 - dy < H {
                            rect(p0, 0.0, r1 - dy, W, 1.0, col);
                        }
                    }
                    // light runs along the edge as it falls, and spills onto the picture below it
                    let gx = W * clamp01(t / (LAND + 0.25)) * 1.2 - 20.0;
                    let mut x = 0.0;
                    while x < W {
                        let k = js::max(0.0, 1.0 - (x - gx).abs() / 28.0);
                        if k > 0.0 && r1 - 1.0 < H {
                            p0.px(x, r1 - 1.0, if k > 0.5 { WHITE } else { c[6] });
                            p0.light(x, r1 - 1.0, c[6], 0.5 * k);
                        }
                        let mut d = 0.0;
                        while d < 14.0 && r1 + d < H {
                            p0.light(x, r1 + d, c[5], 0.3 * shine * js::pow(1.0 - d / 14.0, 2.0) * (0.6 + 0.8 * k));
                            d += 1.0;
                        }
                        x += 1.0;
                    }
                    if t < LAND + 0.25 && gx > 0.0 && gx < W && r1 - 1.0 < H {
                        clip.run(p0, |p| sparkle(p, gx, r1 - 1.0, 6.0, c[6], c[4], 0.5));
                    }
                }
            }
            // the cracks race out from the impact: white at the tip, cooling to ice, each with its shadow
            if t >= CRACK {
                for cr in &pat.cracks {
                    if cr.t0 > t {
                        break;
                    }
                    let age = t - cr.t0;
                    if cr.x + 1.0 < W && cr.y + 1.0 < H {
                        p0.px(cr.x + 1.0, cr.y + 1.0, c[1]);
                    }
                    p0.px(cr.x, cr.y, if age < 0.04 { WHITE } else if age < 0.18 { c[6] } else { c[5] });
                    if age < 0.3 {
                        p0.light(cr.x, cr.y, c[5], 0.55 * (1.0 - age / 0.3));
                    }
                }
                let u = (t - CRACK) / 0.22;
                if u < 1.0 {
                    clip.run(p0, |p| {
                        flare(p, pat.ix, pat.iy, 30.0 * js::pow(1.0 - u, 1.5), 1.0 - u, c);
                        p.glow(pat.ix, pat.iy, 50.0, WHITE, 0.7 * (1.0 - u));
                    });
                }
                // a beat before the burst, the cracks flare white
                let w = (t - (BREAK - 0.07)) / 0.07;
                if w > 0.0 {
                    for cr in &pat.cracks {
                        p0.px(cr.x, cr.y, WHITE);
                        p0.light(cr.x, cr.y, c[6], 0.4 * w);
                    }
                }
            }
        } else {
            // shards still in place first (the pane breaking up outward), then the falling ones, nearest last
            let mut fall: Vec<&Cell> = pat.cells.iter().filter(|s| s.broke && !s.gone).collect();
            fall.sort_by(|a, b| (b.z - a.z).partial_cmp(&0.0).unwrap());
            for s in &pat.cells {
                if !s.broke {
                    draw_shard(p0, clip, s, c, ink, true);
                }
            }
            for s in fall {
                draw_shard(p0, clip, s, c, ink, false);
            }
        }
        let (bits, ps, lights) = (&self.bits, &self.ps, &self.lights);
        clip.run(p0, |p| {
            bits.draw(p);
            ps.draw(p, None);
            lights.draw(p);
        });
    }
}

// a shard: dark glass that tumbles about an axis in its plane (squashing as it turns, a bright sliver
// edge-on), its edges lit where they face the light, its face catching a cool sheen as it turns to it
fn draw_shard(p0: &mut Painter, clip: Clip, s: &Cell, c: &[u32], ink: u32, still: bool) {
    let pts: Vec<[f64; 2]>;
    let mut face = ink;
    let mut sliver = false;
    let mut gl = 0.0;
    if still {
        pts = s.pts.clone();
    } else {
        let cp = js::cos(s.phi);
        let sp = js::sin(s.phi);
        let ci = js::cos(s.psi);
        let si = js::sin(s.psi);
        let ca = js::cos(s.a);
        let sa = js::sin(s.a);
        let k = 1.0 / (1.0 + s.z);
        pts = s
            .lp
            .iter()
            .map(|&[x, y]| {
                let u = x * ci + y * si;
                let v = (-x * si + y * ci) * cp;
                let qx = u * ci - v * si;
                let qy = u * si + v * ci;
                [s.cx + (qx * ca - qy * sa) * k, s.cy + (qx * sa + qy * ca) * k]
            })
            .collect();
        // the face's normal, turned by the tumble and the spin, against the light
        let nx0 = si * sp;
        let ny0 = -ci * sp;
        let nz = cp;
        let nx = nx0 * ca - ny0 * sa;
        let ny = nx0 * sa + ny0 * ca;
        let d = (nx * L3[0] + ny * L3[1] + nz * L3[2]).abs();
        gl = js::pow(d, 6.0);
        // turning toward edge-on the glass reflects more (a grazing sheen), and a hairline sliver goes bright
        let graze = js::pow(clamp01(1.0 - cp.abs() / 0.3), 2.0);
        face = mix(mix(ink, c[2], 0.12 + 0.4 * gl), c[3], 0.55 * graze);
        sliver = cp.abs() < 0.2;
        if cp.abs() * s.r < 1.5 {
            face = c[5];
        }
    }
    fill_convex(p0, &pts, |_, _, _| face, 1.0);
    let n = pts.len();
    let mut a2 = 0.0;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        a2 += pts[j][0] * pts[i][1] - pts[i][0] * pts[j][1];
        j = i;
    }
    let sg = if a2 > 0.0 { 1.0 } else { -1.0 };
    clip.run(p0, |p| {
        let mut j = n.wrapping_sub(1);
        for i in 0..n {
            let [ax, ay] = pts[j];
            let [bx, by] = pts[i];
            j = i;
            let dx = bx - ax;
            let dy = by - ay;
            let l = js::hypot(dx, dy);
            if l < 0.5 {
                continue;
            }
            let mx = (dy / l) * sg;
            let my = (-dx / l) * sg;
            let el = mx * LX + my * LY;
            if still {
                // a crack in the pane: lit fracture line, its shadow below
                p.line(ax, ay, bx, by, if el > 0.0 { c[5] } else { c[4] }, 1.0);
                continue;
            }
            if el > 0.2 || sliver {
                p.line(ax - mx, ay - my, bx - mx, by - my, c[4], 1.0);
                p.line(ax, ay, bx, by, if gl > 0.5 || sliver { WHITE } else { c[6] }, 1.0);
                p.glow((ax + bx) / 2.0, (ay + by) / 2.0, js::min(12.0, 4.0 + l * 0.3), c[5], 0.12 + 0.3 * gl);
            } else {
                p.line(ax, ay, bx, by, if el > -0.3 { c[4] } else { c[2] }, 1.0);
            }
        }
    });
}
