// The layered flame tongues and the licks, embers and smoke shed off a burning edge follow Sprite Fusion's
// open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{life_left, rect, screen_meta, Clip, Field, Pixels, H, HU, W, WU};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 3.0;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "Burn away",
        desc: "The screen burns in from its edges behind a ragged ember line of licking flames, embers and smoke; then the black smoulders and burns open from the middle.",
        tags: ["burn", "fire", "embers", "smoke", "wipe"],
        duration: D,
        options: r##"{ "color": "#0b0a10", "seed": 3, "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"], "flames": 1, "height": 1, "embers": 1, "smoke": 1, "ash": 1, "burst": 12, "glow": 1 }"##,
        controls: &[
            Control { key: "flames", label: "Flame licks", group: "Flames", help: "How many flame puffs the burning edge sheds.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "height", label: "Flame height", group: "Flames", help: "Height of the flames standing on the burning line.", kind: ControlKind::Num { min: 0.2, max: 2.5, step: 0.1 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "How many embers fly off the edge.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control { key: "burst", label: "Pop sparks", group: "Sparks", help: "Embers thrown out of the hole when it bursts open.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "smoke", label: "Smoke", group: "Smoke", help: "How much smoke the burning edge gives off.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control { key: "ash", label: "Ash", group: "Smoke", help: "How much ash drifts up off the edge.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control { key: "glow", label: "Firelight", group: "Light", help: "Strength of the firelight on the picture ahead of the fire.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "color", label: "Char colour", group: "Colour", help: "Colour of the cover the fire burns into.", kind: ControlKind::Color },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Flame and ember colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CLOSE: f64 = 1.18;
const COVER: f64 = 1.35;
const SMOULDER: f64 = 1.5;
const POP: f64 = 1.8;
const OPEN: f64 = 2.62;
const SC: f64 = 90.0;
const HALO: f64 = 24.0;
const POOL: f64 = 48.0;
const ASH: &[&str] = &["#a39cab", "#7b7484", "#5c5664", "#433e4b"];
// a tongue's layers: [width, height, palette step], outermost (red) to the white core
const LAYERS: [(f64, f64, usize); 4] = [(1.0, 1.0, 2), (0.76, 0.86, 4), (0.54, 0.68, 6), (0.3, 0.42, 8)];

// where the fire reaches when: rising from the edges' midpoints (the corners go first), ragged at two scales,
// and the bottom burns a little faster because fire climbs
fn in_field(seed: f64) -> Field {
    Field::new(
        |x, y| {
            let ux = (x - W / 2.0) / (W / 2.0);
            let uy = (y - H / 2.0) / (H / 2.0);
            let m = js::pow(js::pow(ux, 4.0) + js::pow(uy, 4.0), 0.25);
            (1.0 - m) * SC + 14.0 * fbm(x / 44.0, y / 44.0, seed, 3.0) + 2.4 * fbm(x / 7.0, y / 7.0, seed + 9.0, 2.0) + 7.0 * (0.5 - y / H)
        },
        0.45,
        3.0,
    )
}

struct Sat {
    x: f64,
    y: f64,
    d: f64,
}

// the hole: from a spot near the middle (and two smaller ones that catch a beat later) out to the corners;
// returns the field and its centre (JS: f.ox, f.oy)
fn out_field(seed: f64) -> (Field, f64, f64) {
    let r = Rng::new(seed * 31.0 + 5.0);
    let ox = W / 2.0 + r.range(-26.0, 26.0);
    let oy = H / 2.0 + r.range(-14.0, 6.0);
    let sats = [-1.0, 1.0].map(|s: f64| {
        let x = ox + s * r.range(70.0, 110.0);
        let y = oy + r.range(-40.0, 40.0);
        let d = r.range(30.0, 44.0);
        Sat { x, y, d }
    });
    let f = Field::new(
        |x, y| {
            let mut v = js::hypot((x - ox) / (W / 2.0), (y - oy) / (H / 2.0)) * SC;
            for s in &sats {
                v = js::min(v, s.d + js::hypot((x - s.x) / (W / 2.0), (y - s.y) / (H / 2.0)) * SC * 1.15);
            }
            v + 13.0 * fbm(x / 40.0, y / 40.0, seed + 21.0, 3.0) + 2.4 * fbm(x / 7.0, y / 7.0, seed + 33.0, 2.0)
        },
        0.45,
        3.0,
    );
    (f, ox, oy)
}

// a flame standing on (x, y): four layers of the ramp, each narrower, shorter and hotter, swaying at the tip
#[allow(clippy::too_many_arguments)]
fn tongue(p: &mut Painter, f: &[u32], x: f64, y: f64, h: f64, w: f64, sway: f64, t: f64, n: f64) {
    for (lw, lh, ri) in LAYERS {
        let ht = h * lh;
        let col = f[ri];
        let mut r = 0.0;
        while r <= ht {
            let u = r / js::max(1.0, ht);
            let half = w * lw * js::pow(1.0 - u, 0.85) * js::min(1.0, (r + 1.5) / 3.5) + noise(t * 9.0 + r * 0.45, n) * 0.5;
            if half >= 0.3 {
                let cx = x + sway * u * u * lh + noise(t * 4.0 + r * 0.2, n + 7.0) * u * 1.1;
                let mut px = js::round(cx - half);
                while px <= js::round(cx + half) {
                    p.px(px, js::round(y - r), col);
                    px += 1.0;
                }
            }
            r += 1.0;
        }
    }
}

// what a patch of edge gives off as the front crosses it, per pixel crossed:
// [flame, ember, smoke, smoke on the hottest stretches, ash, light]
const RATE_IN: [f64; 6] = [0.006, 0.0014, 0.0006, 0.0024, 0.0012, 0.0004];
const RATE_OUT: [f64; 6] = [0.006, 0.0005, 0.0004, 0.0012, 0.0004, 0.0004];

struct BurnAway {
    f: Vec<u32>,
    ink: u32,
    r: Rng,
    seed: f64,
    char_: u32,
    scorch: u32,
    warm: u32,
    smoke: u32,
    lit: u32,
    dim: u32,
    a: Field,
    b: Field,
    b_ox: f64,
    b_oy: f64,
    heat: Vec<f32>,
    ph: Vec<u8>,
    fleck: Vec<f32>,
    jit: Vec<f32>,
    vein: Vec<f32>,
    ps: Particles,
    ash: Particles,
    lights: Lights,
    t: f64,
    pin: usize,
    pout: usize,
    closed: bool,
    popped: bool,
    mf: f64,
    me: f64,
    ms: f64,
    ma: f64,
    gl: f64,
    fh: f64,
    pop_n: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let ink = o.color("color");
    let r = Rng::new(o.num("seed"));
    let seed = o.num("seed") * 13.0;
    let char_ = mix(ink, f[0], 0.45);
    let scorch = mix(ink, hex("#3a2216"), 0.6);
    let warm = mix(f[4], f[5], 0.4);
    let smoke = mix(hex("#8a7276"), f[2], 0.2);
    let a = in_field(seed);
    let (b, b_ox, b_oy) = out_field(seed + 1.0);
    // per pixel: how hot the ember line burns there (two smooth fields), and the odd fleck that glows on
    // (ph: a smooth phase 0..63 that the flicker tables are read with; jit: a ragged char rim)
    // (vein: near 0 along a web of thin curving cracks, where the char smoulders before it burns open)
    let n = WU * HU;
    let mut heat = vec![0f32; n];
    let mut ph = vec![0u8; n];
    let mut fleck = vec![0f32; n];
    let mut jit = vec![0f32; n];
    let mut vein = vec![0f32; n];
    for i in 0..n {
        let x = (i % WU) as f64;
        let y = (i / WU) as f64;
        heat[i] = (0.5 + 0.5 * noise2(x / 13.0, y / 13.0, seed + 41.0)) as f32;
        ph[i] = js::i32(js::min(63.0, ((0.5 + 0.5 * noise2(x / 23.0, y / 23.0, seed + 43.0)) * 64.0).floor())) as u8;
        fleck[i] = (if rand!(x, y, seed + 45.0) < 0.04 { 9.0 + 22.0 * rand!(x, y, seed + 47.0) } else { 0.0 }) as f32;
        jit[i] = ((rand!(x, y, seed + 49.0) - 0.5) * 1.5) as f32;
        let rx = x * 0.8 + y * 0.6;
        let ry = y * 0.8 - x * 0.6; // off the pixel grid, so cracks don't run square
        vein[i] = js::min(noise2(rx / 11.0, ry / 9.0, seed + 61.0).abs(), noise2(ry / 5.5, rx / 5.0, seed + 63.0).abs() * 1.5) as f32;
    }
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![f[7], f[6], f[4], f[2]]), ..Default::default() });
    let ash = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(ramp(ASH)), ..Default::default() });
    // smoke shows where firelight catches it: lit warm near the burning line, dark over the picture
    let lit = mix(hex("#8a7276"), f[3], 0.25);
    let dim = SMOKE_RAMP[3];
    Box::new(BurnAway {
        f,
        ink,
        r,
        seed,
        char_,
        scorch,
        warm,
        smoke,
        lit,
        dim,
        a,
        b,
        b_ox,
        b_oy,
        heat,
        ph,
        fleck,
        jit,
        vein,
        ps,
        ash,
        lights: Lights::new(),
        t: 0.0,
        pin: 0,
        pout: 0,
        closed: false,
        popped: false,
        mf: o.num("flames"),
        me: o.num("embers"),
        ms: o.num("smoke"),
        ma: o.num("ash"),
        gl: o.num("glow"),
        fh: o.num("height"),
        pop_n: o.num("burst") as usize,
    })
}

/// What `draw` works out once per frame for `shadeAt`.
struct ShadeCtx<'a> {
    in_phase: bool,
    k: f64,
    fd: &'a Field,
    fade: f64,
    sk: f64,
    sr: f64,
    fl: [f32; 64],
    hv: [f32; 64],
    tw: [u8; 64],
}

impl BurnAway {
    fn k_in(&self, t: f64) -> f64 {
        let a = &self.a;
        a.lo - 8.0 + (a.hi - a.lo + 8.0) * js::pow(js::max(0.0, t) / CLOSE, 1.25)
    }
    fn k_out(&self, t: f64) -> f64 {
        let b = &self.b;
        if t < POP {
            b.lo - 24.0 + 24.0 * ease::in_quad(clamp01((t - SMOULDER) / (POP - SMOULDER)))
        } else {
            b.lo + (b.hi - b.lo + 16.0) * ease::out_quad(clamp01((t - POP) / (OPEN - POP)))
        }
    }

    fn shed(&mut self, i: usize, in_a: bool) {
        // what burns in is gone before the black burns open, so the uncovered picture starts clean
        let [fl, em, sm, sh, as_, li] = if in_a { RATE_IN } else { RATE_OUT };
        let (fl, em, sm, sh, as_, li) = (fl * self.mf, em * self.me, sm * self.ms, sh * self.ms, as_ * self.ma, li * self.gl);
        let x = (i % WU) as f64 + 0.5;
        let y = (i / WU) as f64 + 0.5;
        let end = if in_a { POP + 0.1 } else { D - 0.05 };
        let (rg, t) = (&self.r, self.t);
        let mut r = rg.next();
        r -= fl;
        if r < 0.0 {
            let life = life_left(rg.range(0.18, 0.4), t, end);
            if life > 0.08 {
                let vx = rg.range(-8.0, 8.0);
                let vy = -rg.range(25.0, 50.0);
                let size = rg.range(0.8, 1.7);
                self.ps.spawn(P::FIRE, x, y - 3.0, vx, vy, life, 0, size, 0.0, 0);
            }
            return;
        }
        r -= em;
        if r < 0.0 {
            let life = life_left(if in_a { rg.range(0.6, 1.3) } else { rg.range(0.5, 1.0) }, t, end);
            if life > 0.2 {
                let vx = rg.range(-30.0, 30.0);
                let vy = -rg.range(40.0, 100.0);
                let size = if rg.chance(0.25) { 2.0 } else { 1.0 };
                self.ps.spawn(P::EMBER, x, y - 2.0, vx, vy, life, 0, size, 0.0, 0);
            }
            return;
        }
        r -= sm + sh * js::pow(self.heat[i] as f64, 2.0);
        if r < 0.0 {
            // smoke lives long only where the front chases it upward; elsewhere the front leaves it, so it's a wisp
            let n = rg.int(4.0, 6.0);
            let vx = rg.range(-6.0, 6.0);
            let up = (if in_a { &self.a } else { &self.b }).ny[i] < -0.25;
            let mut j = 0.0;
            while j < n {
                let life = life_left(if up { rg.range(0.8, 1.3) } else { rg.range(0.35, 0.65) }, t + j * 0.05, end);
                if life > 0.4 {
                    let sx = x + rg.range(-3.5, 3.5);
                    let svx = vx + rg.range(-3.0, 3.0);
                    let svy = -rg.range(18.0, 34.0);
                    let size = rg.range(2.8, 4.8);
                    self.ps.spawn(P::SMOKE, sx, y - 4.0 - j * 1.2, svx, svy, life, self.smoke, size, j * 0.05, 0);
                }
                j += 1.0;
            }
            return;
        }
        r -= as_;
        if r < 0.0 {
            let life = life_left(rg.range(0.9, 1.6), t, end);
            if life > 0.3 {
                let vx = rg.range(-18.0, 18.0);
                let vy = -rg.range(25.0, 60.0);
                self.ash.spawn(P::EMBER, x, y - 2.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            return;
        }
        r -= li;
        if r < 0.0 {
            let rr = rg.range(20.0, 32.0);
            let k = rg.range(0.14, 0.26);
            let life = rg.range(0.18, 0.4);
            self.lights.add(x, y - 4.0, rr, self.warm, k, life);
        }
    }

    fn shade_at(&self, p0: &mut Painter, px: &mut Pixels, line: &mut Vec<usize>, cx: &ShadeCtx, i: usize) {
        let (f, warm) = (&self.f, self.warm);
        let ff = &cx.fd.f;
        let fi = ff[i] as f64;
        // e: how far into the cover this pixel is in field units (smooth, for light); s: in px from the
        // burning line (sharp near it, for the line itself)
        let e = if cx.in_phase { cx.k - fi } else { fi - cx.k };
        let s = e * cx.fd.g[i] as f64;
        let ph = self.ph[i] as usize;
        px.at(i);
        if e < 0.0 {
            // the picture just ahead of the fire: scorched, and lit by it
            if cx.in_phase && s > -2.5 {
                px.blend(p0, self.scorch, 0.5 * (1.0 + s / 2.5));
            }
            let u = js::max(0.0, 1.0 + e / HALO);
            let v = 1.0 + e / POOL;
            px.add(p0, warm, (0.3 * u * u + 0.12 * v * v) * self.gl * cx.fl[ph] as f64);
            return;
        }
        let hv = clamp01(self.heat[i] as f64 + cx.hv[ph] as f64);
        let th = 0.6 + 0.6 * hv;
        let u = s / th;
        if u < 6.4 {
            // the ember line: white-hot at the edge, cooling down the ramp into char
            if u < 0.9 {
                line.push(i);
            }
            px.put(
                p0,
                if u < 0.9 {
                    if hv > 0.6 {
                        f[8]
                    } else {
                        f[7]
                    }
                } else if u < 1.7 {
                    f[6]
                } else if u < 2.4 {
                    f[5]
                } else if u < 3.1 {
                    f[4]
                } else if u < 3.8 {
                    f[3]
                } else if u < 4.6 {
                    f[2]
                } else if u < 5.5 {
                    f[1]
                } else {
                    f[0]
                },
                1.0,
            );
            if u < 4.6 {
                px.add(p0, warm, 0.45 * (1.0 - u / 4.6) * (0.7 + 0.3 * hv));
            }
            return;
        }
        if cx.sk > 0.0 && fi < self.b.lo + cx.sr {
            let hm = (1.0 - (fi - self.b.lo) / cx.sr) * cx.sk * (0.7 + 0.6 * hv);
            if (self.vein[i] as f64) < 0.04 + 0.08 * hm {
                px.put(
                    p0,
                    if hm > 0.95 {
                        f[6]
                    } else if hm > 0.75 {
                        f[5]
                    } else if hm > 0.55 {
                        f[4]
                    } else if hm > 0.38 {
                        f[3]
                    } else if hm > 0.22 {
                        f[2]
                    } else {
                        f[1]
                    },
                    1.0,
                );
                px.add(p0, warm, 0.4 * hm);
                return;
            }
            px.add(p0, warm, 0.2 * hm * hm);
        }
        // char, with the odd fleck still glowing in it
        let l = self.fleck[i] as f64 * (0.8 + 0.4 * hv);
        let jit = self.jit[i] as f64;
        if l > 0.0 && s < l {
            let v = (s - 6.4 * th) / js::max(1.0, l - 6.4 * th);
            if v < 1.0 && cx.tw[(ph * 5) & 63] != 0 && !(cx.fade < 1.0 && cx.fade <= jit / 1.5 + 0.5) {
                px.put(p0, if v < 0.3 { f[4] } else if v < 0.55 { f[3] } else if v < 0.8 { f[2] } else { f[1] }, 1.0);
                px.add(p0, warm, 0.3 * (1.0 - v));
                return;
            }
        }
        if e < 22.0 {
            px.add(p0, warm, 0.2 * js::pow(1.0 - e / 22.0, 2.0));
        }
        px.put(p0, if u - 6.4 < 1.6 * th + jit { self.char_ } else { self.ink }, 1.0);
    }

    fn draw_smoke(&self, p0: &mut Painter, clip: Clip) {
        let t = self.t;
        let in_phase = t < COVER;
        let open = (SMOULDER..OPEN + 0.25).contains(&t);
        let k = if in_phase { self.k_in(t) } else { self.k_out(t) };
        let f = if in_phase { &self.a.f } else { &self.b.f };
        for q in &self.ps.list {
            if q.k != P::SMOKE || q.delay > 0.0 {
                continue;
            }
            let kk = q.life / q.max;
            let age = 1.0 - kk;
            let r = q.size * (0.65 + js::min(1.0, age * 2.5) * 0.45 + age * 0.4);
            let i = clamp(q.y.floor(), 0.0, H - 1.0) as usize * WU + clamp(q.x.floor(), 0.0, W - 1.0) as usize;
            let e = if in_phase || open {
                if in_phase {
                    k - f[i] as f64
                } else {
                    f[i] as f64 - k
                }
            } else {
                99.0
            };
            let lit = clamp01(1.0 - e.abs() / 30.0);
            let a = js::min(1.0, age * 12.0)
                * js::min(1.0, kk * 2.4)
                * 0.58
                * (if e > 0.0 {
                    0.05 + 0.95 * lit
                } else if in_phase {
                    1.0
                } else {
                    0.2 + 0.8 * lit
                });
            if a < 0.04 {
                continue;
            }
            // a puff wholly on screen needs no clipping
            let c = mix(mix(self.dim, self.lit, lit), SMOKE_RAMP[2], age * 0.5);
            let puff = |d: &mut Painter| {
                d.disc(q.x, q.y, r, c, a * 0.45);
                d.disc(q.x + r * 0.05, q.y + r * 0.06, r * 0.74, c, a * 0.62);
                if age < 0.5 {
                    d.disc(q.x - r * 0.22, q.y - r * 0.3, r * 0.5, mix(c, WHITE, 0.15), a * 0.4 * (1.0 - age * 2.0));
                }
            };
            if q.x - r > 0.0 && q.y - r > 0.0 && q.x + r < W - 1.0 && q.y + r < H - 1.0 {
                puff(p0);
            } else {
                clip.run(p0, puff);
            }
        }
    }
}

impl Sim for BurnAway {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        // the front eats inward: everything it passes this step gives off flame, embers, ash and smoke
        if t < COVER {
            let k = self.k_in(t);
            while self.pin < self.a.order.len() && self.a.f[self.a.order[self.pin] as usize] as f64 <= k {
                let i = self.a.order[self.pin] as usize;
                self.pin += 1;
                self.shed(i, true);
            }
            if !self.closed && t >= CLOSE {
                // the last of the picture goes up in a puff
                self.closed = true;
                let i = self.a.order[self.a.order.len() - 1] as usize;
                let x = (i % WU) as f64;
                let y = (i / WU) as f64;
                let rg = &self.r;
                self.lights.add(x, y, 64.0, self.warm, 0.5, 0.4);
                for _ in 0..12 {
                    let px = x + rg.range(-6.0, 6.0);
                    let py = y + rg.range(-3.0, 3.0);
                    let vx = rg.range(-50.0, 50.0);
                    let vy = -rg.range(40.0, 120.0);
                    let life = rg.range(0.5, 0.75);
                    let size = if rg.chance(0.3) { 2.0 } else { 1.0 };
                    self.ps.spawn(P::EMBER, px, py, vx, vy, life, 0, size, 0.0, 0);
                }
                for _ in 0..5 {
                    let px = x + rg.range(-8.0, 8.0);
                    let py = y + rg.range(-4.0, 2.0);
                    let vx = rg.range(-10.0, 10.0);
                    let vy = -rg.range(12.0, 28.0);
                    let life = rg.range(1.1, 1.6);
                    let size = rg.range(3.5, 5.5);
                    let delay = rg.range(0.0, 0.15);
                    self.ps.spawn(P::SMOKE, px, py, vx, vy, life, self.smoke, size, delay, 0);
                }
            }
        }
        // the black smoulders in the middle, then burns open
        let rg = &self.r;
        if (SMOULDER..POP).contains(&t) && rg.chance(0.1) {
            let i = self.b.order[rg.int(0.0, 400.0) as usize] as usize;
            let x = (i % WU) as f64 + 0.5;
            let y = (i / WU) as f64 + 0.5;
            if rg.chance(0.6) {
                let vx = rg.range(-4.0, 4.0);
                let vy = -rg.range(8.0, 16.0);
                let life = life_left(rg.range(0.9, 1.4), t, D - 0.05);
                let size = rg.range(2.0, 3.5);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, self.smoke, size, 0.0, 0);
            } else {
                let vx = rg.range(-12.0, 12.0);
                let vy = -rg.range(15.0, 40.0);
                let life = rg.range(0.4, 0.8);
                self.ps.spawn(P::EMBER, x, y, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if !self.popped && t >= POP {
            self.popped = true;
            let (ox, oy) = (self.b_ox, self.b_oy);
            self.lights.add(ox, oy, 90.0, self.warm, 0.6, 0.45);
            self.lights.add(ox, oy, 34.0, self.f[7], 0.7, 0.12);
            for _ in 0..self.pop_n {
                let a = rg.range(0.0, TAU);
                let sp = rg.range(50.0, 150.0);
                let life = rg.range(0.4, 0.9);
                let size = if rg.chance(0.3) { 2.0 } else { 1.0 };
                self.ps.spawn(P::EMBER, ox + js::cos(a) * 3.0, oy + js::sin(a) * 2.0, js::cos(a) * sp, js::sin(a) * sp * 0.7 - 40.0, life, 0, size, 0.0, 0);
            }
            for _ in 0..10 {
                let a = rg.range(0.0, TAU);
                let sp = rg.range(120.0, 260.0);
                let life = rg.range(0.15, 0.35);
                self.ps.spawn(P::SPARK, ox, oy, js::cos(a) * sp, js::sin(a) * sp - 50.0, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if (POP..OPEN + 0.2).contains(&t) {
            let k = self.k_out(t);
            while self.pout < self.b.order.len() && self.b.f[self.b.order[self.pout] as usize] as f64 <= k {
                let i = self.b.order[self.pout] as usize;
                self.pout += 1;
                self.shed(i, false);
            }
        }
        self.ps.update(dt);
        self.ash.update(dt);
        self.lights.update(dt);
    }

    fn draw(&mut self, p0: &mut Painter<'_>, _t: f64, _o: &Opts) {
        let clip = Clip::to(p0);
        let t = self.t;
        if (COVER..SMOULDER).contains(&t) {
            rect(p0, 0.0, 0.0, W, H, self.ink);
        } else if t < OPEN + 0.25 {
            let in_phase = t < COVER;
            let k = if in_phase { self.k_in(t) } else { self.k_out(t) };
            let fd = if in_phase { &self.a } else { &self.b };
            let fade = if in_phase { 1.0 - smooth(COVER - 0.15, COVER, t) } else { 1.0 };
            let mut fl = [0f32; 64];
            let mut hv = [0f32; 64];
            let mut tw = [0u8; 64];
            for j in 0..64 {
                let q = j as f64 / 63.0;
                fl[j] = (0.75 + 0.25 * js::sin(t * 7.0 + q * 9.0)) as f32;
                hv[j] = (0.3 * js::sin(t * 5.5 + q * 11.0)) as f32;
                tw[j] = if js::sin(t * 13.0 + q * 40.0) > -0.5 { 1 } else { 0 };
            }
            // only the pixels near the burning line need working out (a slice of the field's order): the cover
            // behind it is plain ink, the picture far ahead of it untouched. Straight to the frame: all on screen.
            let mut px = Pixels::new(p0);
            let ord = &fd.order;
            let n = ord.len();
            // before the black burns open it smoulders: a web of cracks in the hole's own shape glows, spreads and
            // heats from dark red, then the hole bursts through it and it cools
            let su = clamp01((t - SMOULDER) / (POP - SMOULDER));
            let sr = 5.0 + 17.0 * su;
            let sk = if in_phase || t < SMOULDER {
                0.0
            } else if t < POP {
                0.3 + 0.7 * su
            } else {
                1.0 - (t - POP) / 0.3
            };
            let cx = ShadeCtx { in_phase, k, fd, fade, sk, sr, fl, hv, tw };
            let mut line: Vec<usize> = Vec::new();
            // [c0, c1): deep in the cover; [a0, a1): near the line
            let lo = fd.below(k - (if in_phase { 33.0 } else { POOL }));
            let hi = fd.below(js::max(k + (if in_phase { POOL } else { 33.0 }), if sk > 0.0 { self.b.lo + sr } else { -1e9 }));
            let (c0, c1, a0, a1) = if in_phase { (0, lo, lo, hi) } else { (hi, n, lo, hi) };
            for &oi in &ord[c0..c1] {
                let i = oi as usize;
                if self.fleck[i] != 0.0 {
                    self.shade_at(p0, &mut px, &mut line, &cx, i);
                } else {
                    px.at(i);
                    px.put(p0, self.ink, 1.0);
                }
            }
            for &oi in &ord[a0..a1] {
                self.shade_at(p0, &mut px, &mut line, &cx, oi as usize);
            }
            // flames stand on the white-hot line: tall and many where the char lies below it and they rise clear,
            // short and few where they'd only lick up over the char
            let (f, seed) = (&self.f, self.seed);
            clip.run(p0, |p| {
                for &i in &line {
                    let x = (i % WU) as f64;
                    let yi = (i / WU) as i32;
                    let y = yi as f64;
                    let dn = if in_phase { -(fd.ny[i] as f64) } else { fd.ny[i] as f64 };
                    let h0 = rand!(x, yi >> 3, seed + 51.0);
                    if h0 > 0.12 + 0.6 * js::max(0.0, dn) {
                        continue;
                    }
                    let nn = ((x as i32 * 7 + (yi >> 4) * 131) % 977) as f64;
                    let hvi = self.heat[i] as f64;
                    let leap = 1.0 + js::max(0.0, noise(t * 2.6 + nn * 3.1, nn + 70.0) - 0.5) * 1.8;
                    let h = (5.0 + 7.0 * rand!(x, 1, seed + 53.0))
                        * (0.6 + 0.4 * noise(t * 3.3 + nn * 1.7, nn))
                        * (0.6 + 0.6 * hvi)
                        * leap
                        * fade
                        * self.fh
                        * (if dn > 0.0 { 0.65 + 0.5 * dn } else { 0.5 });
                    if h >= 1.5 {
                        tongue(p, f, x + 0.5, y + 1.0, h, (1.1 + 0.7 * hvi) * (0.8 + h / 16.0), noise(t * 2.2 + nn, nn + 40.0) * 1.5, t, nn);
                    }
                }
            });
        }
        p0.on(Layer::Front);
        self.draw_smoke(p0, clip);
        p0.on(Layer::Base);
        let (ash, ps, lights) = (&self.ash, &self.ps, &self.lights);
        clip.run(p0, |p| {
            ash.draw(p, Some(Pass::Front));
            ps.draw(p, Some(Pass::Front));
            lights.draw(p);
        });
    }
}
