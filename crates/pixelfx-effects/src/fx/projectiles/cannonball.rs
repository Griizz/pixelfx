// The flash, spark and smoke recipes are adapted from Sprite Fusion's open-source muzzle-flash and explosion
// (https://www.spritefusion.com/pixel-art-vfx/muzzle-flash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cloud, corners, flash, lobe_reach, fan as spray, puffs_reach, CloudOpts, Lobe, Puffs, Smoke, SmokeAdd};
use pixelfx::core::bounds::{self, glow_reach, halo_reach, reach, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Cannon shot",
        desc: "A cannon fires from a muzzle `height` px above the floor (the origin): a white flash, a tongue of flame, the ball arcing off trailing smoke, a big gunsmoke cloud rolling out.",
        tags: &["projectile", "cannon", "cannonball", "smoke", "flash", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: 3.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "smoke": ["#3a3542", "#55505e", "#736d7c", "#938d9b", "#b3adba", "#d2cdd6", "#ece8ee"],
            "iron": ["#141218", "#2c2a34", "#4c4a58", "#8a8898"],
            "height": 12,
            "elevation": 0.32,
            "ball_speed": 330,
            "flash_size": 1.3,
            "sparks": 22,
            "embers": 8,
            "smoke_puffs": 34,
            "smoke_size": 1,
            "flash_glow": 1,
            "ball_glow": 1,
            "sparks_glow": 1,
            "seed": 4
        }"##,
        steps: &[("elevation", Step::Num(0.02)), ("flash_size", Step::Num(0.1)), ("smoke_size", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Muzzle height", group: "Cannon", help: "How high the muzzle sits above the floor.", kind: ControlKind::Num { min: 4.0, max: 40.0, step: 1.0 } },
            Control { key: "elevation", label: "Barrel elevation", group: "Cannon", help: "Upward tilt of the barrel, in radians.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "flash_size", label: "Flash size", group: "Muzzle flash", help: "Scale of the white flash and tongue of flame.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control::glow("flash_glow", "Muzzle flash"),
            Control { key: "ball_speed", label: "Ball speed", group: "Cannonball", help: "How fast the ball leaves the muzzle.", kind: ControlKind::Num { min: 150.0, max: 500.0, step: 10.0 } },
            Control { key: "iron", label: "Iron colours", group: "Cannonball", help: "Ramp of the ball.", kind: ControlKind::Palette },
            Control::glow("ball_glow", "Cannonball"),
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Burning wadding and sparks thrown out with the shot.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Slow embers drifting off.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "smoke_puffs", label: "Smoke puffs", group: "Gunsmoke", help: "Puffs in the cloud rolling out of the bore.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "smoke_size", label: "Smoke size", group: "Gunsmoke", help: "How far each puff swells.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.1 } },
            Control { key: "smoke", label: "Smoke colours", group: "Gunsmoke", help: "Ramp of the gunsmoke.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flash, sparks and embers.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// the old canvas: what the ball leaves of is where it stopped being drawn, and its wisps only come from the stretch
// between the muzzle and the edge
const SIZE_W: f64 = 208.0;
const ORIGIN_X: f64 = 48.0;
const ORIGIN_Y: f64 = 102.0;
const F1: f64 = 1.0 / 30.0;

// what reaches: the ball (where it starts, its radius, gravity, the light on it), its wisps (the stretch they come
// from, how much of the ball's speed they keep, their size, life and alpha), the sparks of the shot and of the wad,
// the embers, the gunsmoke (where it leaves, speed, how much the first ones are pushed, angle, size, life, alpha,
// drag, rise, curl), the flash (its lobes) and the lights
const BALL_AT: f64 = 4.0;
const BALL_R: f64 = 3.2;
const BALL_G: f64 = 260.0;
// the ball glows while the flash still burns on it
const BALL_HOT: f64 = 0.5;
const WISP_FROM: [f64; 2] = [24.0, 8.0];
const WISP_UNTIL: f64 = 0.6;
const WISP_V: f64 = 0.04;
const WISP_BACK: f64 = 3.0;
const WISP_R: [f64; 2] = [2.5, 3.6];
const WISP_LIFE: [f64; 2] = [0.7, 1.1];
const WISP_A: f64 = 0.5;
const SPARK_AT: f64 = 6.0;
const SPARK_A: [f64; 2] = [-0.45, 0.45];
const SPARK_V: [f64; 2] = [140.0, 380.0];
const SPARK_LIFE: [f64; 2] = [0.1, 0.4];
const WAD_A: [f64; 2] = [-0.3, 0.3];
const WAD_V: [f64; 2] = [70.0, 170.0];
const WAD_LIFE: [f64; 2] = [0.5, 0.9];
const EMBER_AT: f64 = 8.0;
const EMBER_A: [f64; 2] = [-0.5, 0.3];
const EMBER_V: [f64; 2] = [40.0, 110.0];
const EMBER_LIFE: [f64; 2] = [0.7, 1.4];
const EMBER_SIZE: f64 = 2.0;
const GAS_A: [f64; 2] = [-0.4, 0.35];
const GAS_V: [f64; 2] = [40.0, 260.0];
const GAS_FIRST: f64 = 1.1;
const GAS_REST: f64 = 0.75;
const GAS_AT: [f64; 2] = [6.0, 6.0];
const GAS_ROW: f64 = 2.0;
const GAS_R0: [f64; 2] = [3.0, 4.5];
const GAS_R1: [f64; 2] = [9.0, 16.0];
const GAS_LIFE: [f64; 2] = [2.7, 3.5];
const GAS_ALPHA: [f64; 2] = [0.6, 0.75];
const GAS_DRAG: [f64; 2] = [2.2, 3.2];
const GAS_RISE: [f64; 2] = [7.0, 13.0];
const GAS_GROW: [f64; 2] = [1.5, 2.4];
const GAS_CURL: [f64; 2] = [-1.2, 0.4];
const FLASH_AT: f64 = 4.0;
const FLASH_BIG: f64 = 1.15;
const MAIN_LOBE: [f64; 2] = [12.0, 5.0];
// (off, length, jitter, width)
const TONGUE: [f64; 4] = [2.0, 24.0, 8.0, 2.2];
// (off, angle, step, jitter, length, jitter, width)
const SIDE: [f64; 7] = [2.0, 0.4, 0.45, 0.2, 8.0, 7.0, 1.6];
// (x, y off the muzzle, radius): the white ball and its ring
const FLASH_BALL: [f64; 3] = [7.0, -1.0, 6.5];
const FLASH_RING: f64 = 7.5;
// the floor's glow (x, radius, strength), lit by the flash
const FLOOR_GLOW: [f64; 3] = [14.0, 22.0, 0.25];
// the most pixels that sit within one block of the halo's cells: the flash, the hot ball, a spark's line, an ember
const FLASH_PX: f64 = 350.0;
const BALL_PX: f64 = 1.0;
const SPARK_PX: f64 = 10.0;
const EMBER_PX: f64 = 4.0;
const POP_AT: f64 = 0.008;
const POP_TAU: f64 = 0.06;

// the ball (its path scanned the way the sim steps it, as far as the old canvas drew it), its wisps, the sparks,
// the gunsmoke, the flash and the lights (at the pop's strongest)
fn extent(o: &Opts) -> Extent {
    let (h, flash, speed) = (o.num("height"), o.num("flash_size"), o.num("ball_speed"));
    let (my, ang) = (-h, -o.num("elevation"));
    let (fg, bg, sg) = (o.num("flash_glow"), o.num("ball_glow"), o.num("sparks_glow"));
    let (right, top) = (SIZE_W - ORIGIN_X - 3.0, -ORIGIN_Y + 3.0);
    let ball = |x: f64, y: f64| reach(x, y, BALL_R);
    let (mut x, mut y, vx, mut vy) = (BALL_AT, my, js::cos(ang) * speed, js::sin(ang) * speed);
    let mut e = ball(x, y);
    let mut hot = e;
    // the stretch the wisps come from: where, how fast the ball is going there
    let (mut wx, mut wy, mut wvy) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    let mut t = 0.0;
    while x <= right && y >= top {
        vy += BALL_G * SIM_STEP;
        x += vx * SIM_STEP;
        y += vy * SIM_STEP;
        t += SIM_STEP;
        if x > right || y < top {
            break;
        }
        e = e.union(ball(x, y));
        if t < BALL_HOT {
            hot = hot.union(ball(x, y));
        }
        if x > WISP_FROM[0] && x < right - WISP_FROM[1] && t < WISP_UNTIL {
            (wx, wy, wvy) = ([wx[0].min(x), wx[1].max(x)], [wy[0].min(y), wy[1].max(y)], [wvy[0].min(vy), wvy[1].max(vy)]);
        }
    }
    if wx[0] <= wx[1] {
        let wisps = Puffs {
            x: [wx[0] - WISP_BACK, wx[1] - WISP_BACK],
            y: wy,
            launch: corners([-vx * WISP_V; 2], [-wvy[1] * WISP_V, -wvy[0] * WISP_V]),
            rise: [5.0; 2],
            drag: [2.0; 2],
            curl: [0.0; 2],
            life: WISP_LIFE[1],
            a: WISP_A,
            r: [1.0, WISP_R[1], 2.0],
        };
        e = e.union(puffs_reach(&wisps));
    }
    let shot = |at: f64, life: f64, a: [f64; 2], v: [f64; 2]| Fly::at(at, my, life).polar([ang + a[0], ang + a[1]], v);
    if o.num("sparks") > 0.0 {
        let sparks = bounds::spark(&shot(SPARK_AT, SPARK_LIFE[1], SPARK_A, SPARK_V), 0.0);
        e = e.union(sparks).union(halo_reach(sparks, SPARK_PX, sg));
    }
    let wad = bounds::spark(&shot(SPARK_AT, WAD_LIFE[1], WAD_A, WAD_V), 0.0);
    e = e.union(wad).union(halo_reach(wad, SPARK_PX, sg));
    if o.num("embers") > 0.0 {
        let embers = bounds::ember(&shot(EMBER_AT, EMBER_LIFE[1], EMBER_A, EMBER_V), EMBER_SIZE);
        e = e.union(embers).union(halo_reach(embers, EMBER_PX, sg));
    }
    if o.num("smoke_puffs") > 0.0 {
        let gas = Puffs {
            x: GAS_AT,
            y: [my - GAS_ROW, my + GAS_ROW],
            launch: spray([ang + GAS_A[0], ang + GAS_A[1]], [GAS_V[0] * GAS_REST, GAS_V[1] * GAS_FIRST]),
            rise: GAS_RISE,
            drag: GAS_DRAG,
            curl: GAS_CURL,
            life: GAS_LIFE[1],
            a: GAS_ALPHA[1],
            r: [GAS_R0[1], GAS_R1[1] * o.num("smoke_size"), GAS_GROW[1]],
        };
        e = e.union(puffs_reach(&gas));
    }
    let (k, af, flat) = (FLASH_BIG * flash, [ang; 2], [0.0; 2]);
    let lobe = |off: f64, a: [f64; 2], len: f64, wid: f64| lobe_reach(FLASH_AT, my, af, off, a, len, wid);
    let mut flash = lobe(0.0, flat, MAIN_LOBE[0] * k, MAIN_LOBE[1] * k).union(lobe(TONGUE[0], flat, (TONGUE[1] + TONGUE[2]) * k, TONGUE[3] * k));
    let (lo, hi) = (SIDE[1], SIDE[1] + 2.0 * SIDE[2] + SIDE[3]);
    for a in [[lo, hi], [-hi, -lo]] {
        flash = flash.union(lobe(SIDE[0], a, (SIDE[4] + SIDE[5]) * k, SIDE[6] * k));
    }
    flash = flash.union(reach(FLASH_BALL[0], my + FLASH_BALL[1], FLASH_BALL[2].max(FLASH_RING)));
    e.union(flash).union(halo_reach(flash, FLASH_PX, fg)).union(halo_reach(hot, BALL_PX, bg)).union(glow_reach(FLOOR_GLOW[0], 0.0, FLOOR_GLOW[1], FLOOR_GLOW[2] * js::exp(-POP_AT / POP_TAU) * fg))
}


struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    out: bool,
}

struct Cannonball {
    f: Vec<u32>,
    sm: Vec<u32>,
    ir: Vec<u32>,
    h: f64,
    ang: f64,
    flash: f64,
    my: f64,
    r: Rng,
    ps: Particles,
    smoke: Smoke,
    flash_glow: f64,
    ball_glow: f64,
    right: f64,
    top: f64,
    ball: Ball,
    jit: Vec<f64>,
    t: f64,
    wisp: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let sm = fit(&o.ramp("smoke"), 7);
    let ir = fit(&o.ramp("iron"), 4);
    let h = o.num("height");
    let ang = -o.num("elevation");
    let flash = o.num("flash_size");
    let my = -h;
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[7], f[6], f[4], f[3]]), ..Default::default() });
    let mut smoke = Smoke::new(r.clone());
    let ca = js::cos(ang);
    let sa = js::sin(ang);
    let right = SIZE_W - ORIGIN_X - 3.0;
    let top = -ORIGIN_Y + 3.0;
    let ball = Ball { x: BALL_AT, y: my, vx: ca * o.num("ball_speed"), vy: sa * o.num("ball_speed"), out: false };
    let jit: Vec<f64> = (0..16).map(|_| r.next()).collect();
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    ps.glow[P::EMBER as usize] = o.num("sparks_glow");
    // burning wadding and sparks thrown out with the shot
    for _ in 0..o.num("sparks") as usize {
        let a = ang + r.range(SPARK_A[0], SPARK_A[1]);
        let sp = r.range(SPARK_V[0], SPARK_V[1]);
        let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
        ps.spawn(P::SPARK, SPARK_AT, my, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..10 {
        let a = ang + r.range(WAD_A[0], WAD_A[1]);
        let sp = r.range(WAD_V[0], WAD_V[1]);
        let life = r.range(WAD_LIFE[0], WAD_LIFE[1]);
        ps.spawn(P::SPARK, SPARK_AT, my, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..o.num("embers") as usize {
        let a = ang + r.range(EMBER_A[0], EMBER_A[1]);
        let sp = r.range(EMBER_V[0], EMBER_V[1]);
        let life = r.range(EMBER_LIFE[0], EMBER_LIFE[1]);
        ps.spawn(P::EMBER, EMBER_AT, my, js::cos(a) * sp, js::sin(a) * sp, life, f[5], EMBER_SIZE, 0.0, 0);
    }
    // the gunsmoke: a great white shove of it out of the bore that slows, rolls over itself, swells and lifts
    let puffs = o.num("smoke_puffs") as usize;
    let smoke_size = o.num("smoke_size");
    for i in 0..puffs {
        let a = ang + r.range(GAS_A[0], GAS_A[1]);
        let sp = r.range(GAS_V[0], GAS_V[1]) * (if i < puffs * 12 / 34 { GAS_FIRST } else { GAS_REST });
        smoke.add(SmokeAdd {
            x: GAS_AT[0] + r.range(0.0, GAS_AT[1]),
            y: my + r.range(-GAS_ROW, GAS_ROW),
            vx: js::cos(a) * sp,
            vy: js::sin(a) * sp,
            r0: r.range(GAS_R0[0], GAS_R0[1]),
            r1: r.range(GAS_R1[0], GAS_R1[1]) * smoke_size,
            life: r.range(GAS_LIFE[0], GAS_LIFE[1]),
            a: r.range(GAS_ALPHA[0], GAS_ALPHA[1]),
            b: r.range(0.9, 1.0),
            drag: r.range(GAS_DRAG[0], GAS_DRAG[1]),
            rise: r.range(GAS_RISE[0], GAS_RISE[1]),
            grow: r.range(GAS_GROW[0], GAS_GROW[1]),
            curl: r.range(GAS_CURL[0], GAS_CURL[1]),
            warm: 1.0,
            delay: r.range(0.0, 0.05),
        });
    }
    Box::new(Cannonball { f, sm, ir, h, ang, flash, my, r, ps, smoke, flash_glow: o.num("flash_glow"), ball_glow: o.num("ball_glow"), right, top, ball, jit, t: 0.0, wisp: 0.0 })
}

impl Sim for Cannonball {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.ball.out {
            let b = &mut self.ball;
            let x0 = b.x;
            let y0 = b.y;
            b.vy += BALL_G * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            // the ball leaves a thin wisp of smoke off its hot skin, one puff every two pixels of flight
            self.wisp += js::hypot(b.x - x0, b.y - y0) / 2.0;
            while self.wisp > 1.0 {
                let f = self.r.next();
                let x = x0 + (b.x - x0) * f;
                let y = y0 + (b.y - y0) * f;
                if x < self.right - WISP_FROM[1] && x > WISP_FROM[0] && t < WISP_UNTIL {
                    let r = &self.r;
                    self.smoke.add(SmokeAdd {
                        x: x - WISP_BACK,
                        y,
                        vx: -b.vx * WISP_V,
                        vy: -b.vy * WISP_V,
                        r0: 1.0,
                        r1: r.range(WISP_R[0], WISP_R[1]) * (1.0 - t),
                        life: r.range(WISP_LIFE[0], WISP_LIFE[1]),
                        a: WISP_A * (1.0 - t),
                        b: 0.95,
                        drag: 2.0,
                        rise: 5.0,
                        grow: 2.0,
                        ..SmokeAdd::DEFAULT
                    });
                }
                self.wisp -= 1.0;
            }
            if b.x > self.right || b.y < self.top {
                b.out = true;
            }
        }
        self.ps.update(dt);
        self.smoke.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, sm, ir, my, t) = (&self.f, &self.sm, &self.ir, self.my, self.t);
        let pop = js::exp(-(t + POP_AT) / POP_TAU);
        let mut list = self.smoke.puffs();
        for q in list.iter_mut() {
            q.w *= 0.2 + pop * 1.3;
        }
        let wr = [sm[0], mix(f[1], sm[1], 0.5), mix(f[2], sm[2], 0.45), f[3], f[4], f[6], f[7]];
        cloud(p, &list, sm, &wr, CloudOpts { dens: 1.35, max: 0.86, lit: 1.3, ..Default::default() });
        p.glowing(1.0, |p| self.ps.draw(p, None));
        // the ball: dark iron, a lit crescent, a hot glint where the flash still burns on it
        if !self.ball.out {
            let (x, y) = (self.ball.x, self.ball.y);
            // the iron is dark and throws no light; the glint where the flash burns on it does, for a while
            p.glowing(0.0, |p| {
                p.circle(x, y, BALL_R, ir[0], 1.0);
                p.circle(x, y, 2.6, ir[1], 1.0);
                p.circle(x - 0.7, y - 0.7, 1.8, ir[2], 1.0);
                p.px(x - 1.0, y - 1.5, ir[3]);
                p.px(x - 2.0, y - 1.0, ir[3]);
            });
            p.glowing(self.ball_glow * clamp01(1.0 - t / BALL_HOT), |p| p.px(x + 1.5, y + 1.0, if t < 0.3 { f[5] } else { ir[2] }));
        }
        // the flash: a white ball with a tongue of flame for a frame, then a cooler, bigger burst as the gas spills
        if t < 3.0 * F1 {
            let jit = &self.jit;
            let fr = if t < F1 {
                1.0
            } else if t < 2.0 * F1 {
                2.0
            } else {
                3.0
            };
            let k = (if fr == 1.0 {
                1.0
            } else if fr == 2.0 {
                FLASH_BIG
            } else {
                0.8
            }) * self.flash;
            let mut l = vec![
                Lobe { off: 0.0, a: 0.0, len: MAIN_LOBE[0] * k, wid: MAIN_LOBE[1] * k, core: 0.55 },
                Lobe { off: TONGUE[0], a: 0.0, len: (TONGUE[1] + jit[0] * TONGUE[2]) * k, wid: TONGUE[3] * k, core: 0.4 },
            ];
            for i in 0..6 {
                let a = (if i < 3 { -1.0 } else { 1.0 }) * (SIDE[1] + (i % 3) as f64 * SIDE[2] + jit[i + 1] * SIDE[3]);
                let down = js::sin(self.ang + a);
                let mut len = (SIDE[4] + jit[i + 7] * SIDE[5]) * k * (if fr == 3.0 { 0.7 } else { 1.0 });
                if down > 0.1 {
                    len = js::min(len, (self.h - 3.0) / down);
                }
                l.push(Lobe { off: SIDE[0], a, len, wid: SIDE[6] * k, core: 0.25 });
            }
            let cols = if fr == 1.0 {
                [WHITE, f[7], f[6], f[3]]
            } else if fr == 2.0 {
                [f[7], f[6], f[4], f[2]]
            } else {
                [f[5], f[4], f[3], f[1]]
            };
            p.glowing(self.flash_glow, |p| {
                flash(p, FLASH_AT, my, self.ang, &l, &cols, fr);
                if fr == 1.0 {
                    p.circle(FLASH_BALL[0], my + FLASH_BALL[1], FLASH_BALL[2], WHITE, 1.0);
                    p.ring(FLASH_BALL[0], my + FLASH_BALL[1], FLASH_RING, 1.0, f[7], 1.0);
                }
            });
        }
        // the floor has no drawn source: it stays a raw light at the flash's strength
        p.glow(FLOOR_GLOW[0], 0.0, FLOOR_GLOW[1], f[4], FLOOR_GLOW[2] * pop * self.flash_glow);
    }
}
