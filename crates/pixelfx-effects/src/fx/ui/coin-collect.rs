// The coin's pop (a white disc, then a ring and stars) and the trails of flying coins adapt Sprite Fusion's
// open-source pickup (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_word, panel, skewed, spell, word_reach, PanelCol, PanelOpts, WordItem, WordStyle};
use pixelfx::core::bounds::{box_reach, dust, ellipse_reach, halo_reach, reach, rect, spark, sweep, twinkle, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Coin collect",
        desc: "A coin bursts into a fountain of spinning coins that hang, then zip one by one into a HUD counter that pops and ticks up, glints and folds away.",
        tags: &["ui", "coins", "pickup", "reward", "hud", "counter", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#2a1405", "#5c3008", "#9a5a0e", "#d48e18", "#f5b92c", "#ffde5e", "#fff4bc", "#ffffff"],
            "count": 10,
            "from": 12,
            "gap": 0.075,
            "toss": 1,
            "fan": 1,
            "burst": 14,
            "stars": 10,
            "shed": 0.25,
            "coins_glow": 1,
            "sparkles_glow": 1,
            "counter_glow": 1,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "count", label: "Coins", group: "Coins", help: "How many coins burst out and fly to the counter.", kind: ControlKind::Count { min: 1, max: 12 } },
            Control { key: "toss", label: "Toss height", group: "Coins", help: "How high the coins are thrown.", kind: ControlKind::Num { min: 0.5, max: 1.1, step: 0.05 } },
            Control { key: "fan", label: "Fan width", group: "Coins", help: "How far the coins spread sideways.", kind: ControlKind::Num { min: 0.2, max: 1.5, step: 0.05 } },
            Control::glow("coins_glow", "Coins"),
            Control { key: "gap", label: "Flight gap", group: "Timing", help: "Seconds between one coin leaving for the counter and the next.", kind: ControlKind::Num { min: 0.03, max: 0.1, step: 0.005 } },
            Control { key: "shed", label: "Trail sparkles", group: "Sparkles", help: "Chance per frame that a flying coin sheds a sparkle.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.05 } },
            Control { key: "burst", label: "Burst sparks", group: "Sparkles", help: "Sparks thrown out when the big coin bursts.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "stars", label: "Burst stars", group: "Sparkles", help: "Stars flung out of the burst.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("sparkles_glow", "Sparkles"),
            Control { key: "from", label: "Starting total", group: "Counter", help: "The count the HUD starts from.", kind: ControlKind::Count { min: 0, max: 99 } },
            Control::glow("counter_glow", "Counter"),
            Control { key: "palette", label: "Gold colours", group: "Colour", help: "Coin and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 2.45;
const POP: f64 = 0.3;
const FLY0: f64 = 0.58;
const FLY: f64 = 0.28;
const FOLD: f64 = 2.0;
const CY: f64 = -16.0;
// the HUD: a plate at the top right with a coin icon and the count
const HX: f64 = 50.0;
const HY: f64 = -88.0;
const HW: f64 = 60.0;
const HH: f64 = 22.0;
const IX: f64 = HX + 12.0;
const IY: f64 = HY + 11.0;
// what reaches: the fountain (launch speed x, speed y, jitter x; gravity, drag up, drag hanging x, drag hanging y; the
// bob while hanging), the flight arc, the coins (radius, glow, sparkle), the big coin (radius, bob, glow, sparkle,
// motes, shadow), its flash, flare and ring, the floor ring, the pop lights and the pop's bits (sparks, dust, stars)
// and what lands (light, stars, the counter's coin, glow, ring and word)
const VX: [f64; 3] = [55.0, 90.0, 12.0];
const VY: [f64; 2] = [170.0, 285.0];
const PHYS: [f64; 4] = [640.0, 2.2, 7.0, 4.0];
const BOB: f64 = 1.5;
const FLY_ARC: f64 = 26.0;
const COIN_R: f64 = 5.0;
// the most pixels that sit within one block of the halo's cells: the coins, a spark or star, the HUD
const COINS_PX: f64 = 300.0;
const STAR_PX: f64 = 17.0;
const COUNTER_PX: f64 = 250.0;
const COIN_SPARKLE: [f64; 3] = [-1.0, -2.0, 3.0];
const BIG_R: f64 = 7.0;
const BIG_BOB: f64 = 1.5;
const BIG_SPARKLE: [f64; 2] = [-3.0, 3.5];
const MOTE: [f64; 2] = [11.0, 3.0];
const SHADOW: [f64; 2] = [6.0, 1.3];
const PK_R: f64 = 13.0;
const FLARE: f64 = 26.0;
const RING: [f64; 3] = [6.0, 22.0, 2.0];
const BAND: [f64; 4] = [4.0, 34.0, 3.0, 0.22];
const BURST_SPARK: [f64; 4] = [3.0, 170.0, -30.0, 0.35];
const DUST: [f64; 6] = [6.0, 40.0, 8.0, 0.5, 2.5, -1.0];
const POP_STARS: [f64; 5] = [6.0, 130.0, 0.25, 0.6, 2.0];
const SHED: [f64; 5] = [2.0, 8.0, 10.0, 0.4, 0.6];
const LAND_STARS: [f64; 4] = [5.0, 40.0, 0.45, 1.8];
const HUD_COIN: [f64; 2] = [5.5, 0.3];
const HUD_RING: [f64; 2] = [7.0, 8.0];
const HUD_WORD: [f64; 2] = [2.0, 0.22];
const WORD_AT: f64 = 9.0;
fn ink() -> PanelCol {
    PanelCol { outline: hex("#0d0a14"), rim: hex("#4a4060"), top: hex("#2a2338"), body: hex("#1e1929"), low: hex("#141019") }
}

// a coin r px across, turned so its face is w wide (0..1): a dark edge, a rim lit on its upper left, a face lit
// from the top left with an embossed bar, white when it flashes (JS default white = false)
#[allow(clippy::too_many_arguments)]
fn coin(p: &mut Painter, c: &[u32], x: f64, y: f64, r: f64, w: f64, white: bool) {
    let rx = js::max(0.7, r * w);
    let ry = r;
    p.shade(x - rx - 1.0, y - ry - 1.0, x + rx + 1.0, y + ry + 1.0, |px, py, _out| {
        let u = (px - x) / rx;
        let v = (py - y) / ry;
        let d = js::hypot(u, v);
        if d > 1.0 {
            return 0;
        }
        let e = (1.0 - d) * js::min(rx * 1.6, ry);
        if white {
            return if e < 1.0 { c[6] } else { WHITE };
        }
        if e < 1.0 {
            return c[1];
        }
        if rx < 2.0 {
            return if v < -0.2 { c[6] } else if v < 0.4 { c[4] } else { c[3] };
        }
        if e < 2.0 {
            return if u + v < -0.2 { c[6] } else { c[3] };
        }
        if (px - x).abs() < 0.55 && v.abs() < 0.5 {
            return c[3];
        }
        if px - x >= 0.55 && px - x < 1.55 && v.abs() < 0.5 {
            return c[7];
        }
        let l = -(u * 0.6 + v * 0.8);
        if l > 0.4 {
            c[7]
        } else if l > 0.05 {
            c[6]
        } else if l > -0.35 {
            c[5]
        } else {
            c[4]
        }
    });
}

struct Coin {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    ph: f64,
    spin: f64,
    state: u8,
    t0: f64,
    fx: f64,
    fy: f64,
    trail: Vec<[f64; 2]>,
    bob: f64,
}

struct CoinCollect {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    coins_glow: f64,
    counter_glow: f64,
    coins: Vec<Coin>,
    t: f64,
    popped: bool,
    count: f64,
    bump: f64,
    flash: f64,
    burst: usize,
    stars: usize,
    shed: f64,
}

const END: f64 = DUR - 0.05;

// the fountain by replaying each coin's flight (its row of the fan, the fastest and slowest launches) until it leaves,
// then the flight arcs from there to the counter; every coin cell on them; the big coin and its flashes; the counter
// with its coin and word at their largest, the lights and what the pop and the landings throw
fn extent(o: &Opts) -> Extent {
    let (fan, toss, gap) = (o.num("fan"), o.num("toss"), o.num("gap"));
    let n = clamp(js::round(o.num("count")), 1.0, 12.0);
    let dt = SIM_STEP;
    let (mut x, mut y) = ([0.0_f64; 2], [CY; 2]);
    for i in 0..n as usize {
        let s = (i as f64 / js::max(1.0, n - 1.0)) * 2.0 - 1.0;
        let steps = ((FLY0 + i as f64 * gap - POP) / dt).ceil() as usize;
        for (sp, jit) in [(VX[0], -VX[2]), (VX[0], VX[2]), (VX[1], -VX[2]), (VX[1], VX[2])] {
            for up in VY {
                let (mut px, mut py, mut vx, mut vy, mut rising) = (0.0, CY, s * sp * fan + jit, -up * toss, true);
                for _ in 0..steps {
                    if rising {
                        vy += PHYS[0] * dt;
                        vx -= vx * PHYS[1] * dt;
                        rising = vy <= 0.0;
                    } else {
                        vy -= vy * PHYS[2] * dt;
                        vx -= vx * PHYS[3] * dt;
                    }
                    px += vx * dt;
                    py += vy * dt;
                    x = [x[0].min(px), x[1].max(px)];
                    y = [y[0].min(py), y[1].max(py)];
                }
            }
        }
    }
    let (fy0, fy1) = (y[0] - BOB, y[1] + BOB);
    let mut top = f64::INFINITY;
    for i in 0..=16 {
        let fy = fy0 + (fy1 - fy0) * i as f64 / 16.0;
        let my = fy.min(IY) - FLY_ARC;
        for j in 0..=64 {
            let e = j as f64 / 64.0;
            top = top.min((1.0 - e) * (1.0 - e) * fy + 2.0 * (1.0 - e) * e * my + e * e * IY);
        }
    }
    let (lo, hi) = ([x[0].min(IX), x[1].max(IX)], [top.min(fy0), fy1.max(IY)]);
    let (cg, sg, ng) = (o.num("coins_glow"), o.num("sparkles_glow"), o.num("counter_glow"));
    let cell = box_reach(-COIN_R - 1.0, -COIN_R - 1.0, COIN_R + 1.0, COIN_R + 1.0).union(reach(COIN_SPARKLE[0], COIN_SPARKLE[1], COIN_SPARKLE[2] + 1.0));
    let mut coins = sweep(cell, lo, hi);
    let mut e = Extent::ZERO;
    if o.num("shed") > 0.0 {
        let shed = twinkle(&Fly::over([lo[0] - SHED[0], lo[1] + SHED[0]], [hi[0] - SHED[0], hi[1] + SHED[0]], [-SHED[1], SHED[1]], [-4.0, SHED[2]], SHED[3]), SHED[4]);
        e = e.union(shed).union(halo_reach(shed, STAR_PX, sg));
    }
    let r = BIG_R + 1.0;
    let big = box_reach(-r, -r, r, r)
        .union(reach(BIG_SPARKLE[0], BIG_SPARKLE[0], BIG_SPARKLE[1].ceil() + 1.0))
        .union(sweep(reach(0.0, 0.0, 1.0), [-MOTE[0], MOTE[0]], [-MOTE[1], MOTE[1]]));
    // the big coin, its burst of white, flare and ring
    coins = coins
        .union(sweep(big, [0.0; 2], [CY - BIG_BOB, CY + BIG_BOB]))
        .union(reach(0.0, CY, PK_R + 1.0))
        .union(reach(0.0, CY, FLARE))
        .union(reach(0.0, CY, RING[0] + RING[1] + RING[2]));
    e = e
        .union(coins)
        .union(halo_reach(coins, COINS_PX, cg))
        .union(ellipse_reach(0.0, 0.5, SHADOW[0] + 0.5, SHADOW[1]))
        .union(ellipse_reach(0.0, 0.0, BAND[0] + BAND[1], (BAND[0] + BAND[1]) * BAND[3]));
    if o.num("burst") > 0.0 {
        let f = Fly::at(0.0, CY, BURST_SPARK[3]).x(-BURST_SPARK[0], BURST_SPARK[0]).y(-BURST_SPARK[0], BURST_SPARK[0]).polar([0.0, TAU], [80.0, BURST_SPARK[1]]).push([0.0; 2], [BURST_SPARK[2]; 2]);
        let burst = spark(&f, 0.0);
        e = e.union(burst).union(halo_reach(burst, 8.0, sg));
    }
    e = e.union(dust(&Fly::over([-DUST[0], DUST[0]], [DUST[5]; 2], [-DUST[1], DUST[1]], [-DUST[2], -2.0], DUST[3]), DUST[4]));
    if o.num("stars") > 0.0 {
        let f = Fly::at(0.0, CY, POP_STARS[3]).x(-POP_STARS[0], POP_STARS[0]).y(-POP_STARS[0], POP_STARS[0]);
        let (up, down) = (skewed(f, [0.0, TAU], [70.0, POP_STARS[1]], 1.0, 1.0, 0.0, |f| twinkle(f, POP_STARS[4])), skewed(f, [0.0, TAU], [70.0, POP_STARS[1]], 1.0, POP_STARS[2], 0.0, |f| twinkle(f, POP_STARS[4])));
        let stars = Extent::new(up.l, up.t, up.r, down.b);
        e = e.union(stars).union(halo_reach(stars, STAR_PX, sg));
    }
    let land = Fly::at(IX, IY, LAND_STARS[2]).x(-LAND_STARS[0], LAND_STARS[0]).y(-LAND_STARS[0], LAND_STARS[0]).polar([0.0, TAU], [18.0, LAND_STARS[1]]);
    let land = twinkle(&land, LAND_STARS[3]);
    e = e.union(land).union(halo_reach(land, STAR_PX, sg));
    let open = (0..=256).map(|i| ease::out_back_s(i as f64 / 256.0, 2.2)).fold(0.0, f64::max);
    let h = HH * open;
    let ic = HUD_COIN[0] * (1.0 + HUD_COIN[1]) + 1.0;
    let s = HUD_WORD[0] * (1.0 + HUD_WORD[1]);
    let from = js::round(o.num("from"));
    let w = (0..=n as usize).map(|k| spell(&format!("x{}", js::num_to_string(from + k as f64)), "big").w).fold(0.0, f64::max) * s;
    let x0 = IX + WORD_AT;
    let hud = box_reach(IX - ic, IY - ic, IX + ic, IY + ic)
        .union(reach(IX, IY, HUD_RING[0] + HUD_RING[1] + 1.0))
        .union(word_reach([x0, x0 + w], [IY - 3.5 * s, IY + 3.5 * s], 1.0, 0.0));
    e.union(rect([HX, HX + HW], [HY + (HH - h) / 2.0, HY + (HH + h) / 2.0])).union(hud).union(halo_reach(hud, COUNTER_PX, ng))
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let n = clamp(js::round(o.num("count")), 1.0, 12.0) as usize;
    let mut ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![c[7], c[6], c[5], c[3]]),
        ..Default::default()
    });
    ps.glow[P::SPARK as usize] = o.num("sparkles_glow");
    ps.glow[P::STAR as usize] = o.num("sparkles_glow");
    let (gap, toss, fan) = (o.num("gap"), o.num("toss"), o.num("fan"));
    let coins = (0..n)
        .map(|i| {
            let s = (i as f64 / js::max(1.0, n as f64 - 1.0)) * 2.0 - 1.0;
            let vx = s * r.range(VX[0], VX[1]) * fan + r.range(-VX[2], VX[2]);
            let vy = -r.range(VY[0], VY[1]) * toss;
            let ph = r.range(0.0, TAU);
            let spin = r.range(9.0, 14.0) * r.sign();
            Coin { x: 0.0, y: CY, vx, vy, ph, spin, state: 0, t0: FLY0 + i as f64 * gap, fx: 0.0, fy: 0.0, trail: Vec::new(), bob: r.range(0.0, TAU) }
        })
        .collect();
    Box::new(CoinCollect { c, r, ps, coins_glow: o.num("coins_glow"), counter_glow: o.num("counter_glow"), coins, t: 0.0, popped: false, count: js::round(o.num("from")), bump: 0.0, flash: 0.0, burst: o.num("burst") as usize, stars: o.num("stars") as usize, shed: o.num("shed") })
}

impl Sim for CoinCollect {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        let t = self.t;
        if !self.popped && t >= POP {
            self.popped = true;
            for i in 0..self.burst {
                let an = (i as f64 / self.burst as f64) * TAU + r.range(-0.2, 0.2);
                let sp = r.range(80.0, BURST_SPARK[1]);
                let life = r.range(0.15, BURST_SPARK[3]);
                self.ps.spawn(P::SPARK, js::cos(an) * BURST_SPARK[0], CY + js::sin(an) * BURST_SPARK[0], js::cos(an) * sp, js::sin(an) * sp + BURST_SPARK[2], life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..4 {
                let x = r.range(-DUST[0], DUST[0]);
                let vx = r.sign() * r.range(15.0, DUST[1]);
                let vy = -r.range(2.0, DUST[2]);
                let life = r.range(0.3, DUST[3]);
                let size = r.range(1.5, DUST[4]);
                self.ps.spawn(P::DUST, x, DUST[5], vx, vy, life, hex("#5a4f6e"), size, 0.0, 0);
            }
            // a ring of stars flung out of the burst
            for i in 0..self.stars {
                let an = (i as f64 / self.stars as f64) * TAU + r.range(-0.2, 0.2);
                let sp = r.range(70.0, POP_STARS[1]);
                let down = if js::sin(an) > 0.0 { POP_STARS[2] } else { 1.0 };
                let life = r.range(0.35, POP_STARS[3]);
                let col = r.pick(&[c[7], c[6], c[5]]);
                let size = if i % 3 != 0 { 0.6 } else { r.range(1.2, POP_STARS[4]) };
                self.ps.spawn(P::STAR, js::cos(an) * POP_STARS[0], CY + js::sin(an) * POP_STARS[0], js::cos(an) * sp, js::sin(an) * sp * down, life, col, size, 0.0, 0);
            }
        }
        for cn in self.coins.iter_mut() {
            if !self.popped || cn.state == 3 {
                continue;
            }
            cn.ph += cn.spin * dt;
            if cn.state < 2 {
                // the fountain: thrown up, slowed by the air, then they hang and bob
                if cn.state == 0 {
                    cn.vy += PHYS[0] * dt;
                    cn.vx -= cn.vx * PHYS[1] * dt;
                    if cn.vy > 0.0 {
                        cn.state = 1;
                    }
                } else {
                    cn.vy -= cn.vy * PHYS[2] * dt;
                    cn.vx -= cn.vx * PHYS[3] * dt;
                }
                cn.x += cn.vx * dt;
                cn.y += cn.vy * dt;
                if t >= cn.t0 {
                    cn.state = 2;
                    cn.fx = cn.x;
                    cn.fy = cn.y + js::sin(t * 6.0 + cn.bob) * BOB;
                }
            }
            if cn.state == 2 {
                // the flight: an arc up and over into the HUD's coin, quickening as it goes
                let u = clamp01((t - cn.t0) / FLY);
                let e = u * u;
                let mx = cn.fx + (IX - cn.fx) * 0.35;
                let my = js::min(cn.fy, IY) - FLY_ARC;
                cn.x = (1.0 - e) * (1.0 - e) * cn.fx + 2.0 * (1.0 - e) * e * mx + e * e * IX;
                cn.y = (1.0 - e) * (1.0 - e) * cn.fy + 2.0 * (1.0 - e) * e * my + e * e * IY;
                cn.trail.insert(0, [cn.x, cn.y]);
                if cn.trail.len() > 7 {
                    cn.trail.pop();
                }
                // it sheds sparkles as it goes
                if r.chance(self.shed) {
                    let x = cn.x + r.range(-SHED[0], SHED[0]);
                    let y = cn.y + r.range(-SHED[0], SHED[0]);
                    let vx = r.range(-SHED[1], SHED[1]);
                    let vy = r.range(-4.0, SHED[2]);
                    let life = r.range(0.2, SHED[3]);
                    let col = r.pick(&[c[7], c[6]]);
                    self.ps.spawn(P::STAR, x, y, vx, vy, life, col, SHED[4], 0.0, 0);
                }
                if u >= 1.0 {
                    cn.state = 3;
                    self.count += 1.0;
                    self.bump = 1.0;
                    self.flash = 1.0;
                    for i in 0..3 {
                        let an = r.range(0.0, TAU);
                        let sp = r.range(18.0, LAND_STARS[1]);
                        let life = js::min(r.range(0.25, LAND_STARS[2]), END - t);
                        let col = r.pick(&[c[7], c[6]]);
                        let size = if i != 0 { 0.6 } else { r.range(1.2, LAND_STARS[3]) };
                        self.ps.spawn(P::STAR, IX + js::cos(an) * LAND_STARS[0], IY + js::sin(an) * LAND_STARS[0], js::cos(an) * sp, js::sin(an) * sp, life, col, size, 0.0, 0);
                    }
                }
            }
        }
        self.bump = js::max(0.0, self.bump - dt / 0.14);
        self.flash = js::max(0.0, self.flash - dt / 0.07);
        self.ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // a ring on the floor where the coin bursts
        let k = (t - POP) / 0.45;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.0, BAND[0] + BAND[1] * ease::out_cubic(k), BAND[3], js::max(1.0, BAND[2] * (1.0 - k)), 1.15 - k, c, |g| js::sin(g) < 0.0, false);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let k = (t - POP) / 0.45;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.0, BAND[0] + BAND[1] * ease::out_cubic(k), BAND[3], js::max(1.0, BAND[2] * (1.0 - k)), 1.15 - k, c, |g| js::sin(g) >= 0.0, false);
        }
        // the big coin: bobbing and turning above its shadow, then it bursts in a white disc
        if t < POP + 0.02 {
            let y = CY + js::sin(t * 9.0) * BIG_BOB;
            let w = js::cos(t * 7.0).abs();
            p.on(Layer::Back);
            p.ellipse(0.0, 0.5, SHADOW[0] - 0.5 * js::sin(t * 9.0), SHADOW[1], hex("#0d0a14"), 0.6);
            p.on(Layer::Base);
            // two motes circle it, passing behind and in front
            for i in 0..2 {
                let an = t * 7.0 + i as f64 * PI;
                let ox = js::cos(an) * MOTE[0];
                let oy = js::sin(an) * MOTE[1];
                if js::sin(an) < 0.0 {
                    p.px(ox, y + oy, c[4]);
                }
            }
            // the glow swells as it bursts
            p.glowing(self.coins_glow * (1.0 + 0.9 * seg(t, POP - 0.15, POP)), |p| {
                coin(p, c, 0.0, y, BIG_R, js::max(0.12, w), t > POP - 0.04);
                for i in 0..2 {
                    let an = t * 7.0 + i as f64 * PI;
                    let ox = js::cos(an) * MOTE[0];
                    let oy = js::sin(an) * MOTE[1];
                    if js::sin(an) >= 0.0 {
                        p.px(ox, y + oy, c[7]);
                    }
                }
                if t > 0.06 && t < 0.2 {
                    sparkle(p, BIG_SPARKLE[0], y + BIG_SPARKLE[0], BIG_SPARKLE[1] * js::sin(((t - 0.06) / 0.14) * PI), c[7], c[6], 0.0);
                }
            });
        }
        let pk = (t - POP) / 0.1;
        if pk > 0.0 && pk < 1.0 {
            p.glowing(self.coins_glow, |p| p.circle(0.0, CY, PK_R * (1.0 - pk) + 1.0, if pk < 0.5 { WHITE } else { c[6] }, 1.0));
        }
        let fk = (t - POP) / 0.2;
        if fk > 0.0 && fk < 1.0 {
            p.glowing(self.coins_glow * (1.0 - fk), |p| flare(p, 0.0, CY, FLARE * js::pow(1.0 - fk, 1.5), 1.0 - fk, c));
        }
        let rk = (t - POP - 0.03) / 0.35;
        if rk > 0.0 && rk < 1.0 {
            p.glowing(self.coins_glow * (1.0 - rk), |p| p.ring(0.0, CY, RING[0] + RING[1] * ease::out_cubic(rk), js::max(1.0, RING[2] * (1.0 - rk)), if rk < 0.3 { WHITE } else { c[6] }, 1.2 - rk));
        }
        // the coins and their trails
        for cn in &self.coins {
            if !self.popped || cn.state == 3 {
                continue;
            }
            // a coin in flight shines brighter than one hanging
            p.glowing(self.coins_glow * if cn.state == 2 { 1.0 } else { 0.64 }, |p| {
                for i in 1..cn.trail.len() {
                    let [x, y] = cn.trail[i];
                    p.line(cn.trail[i - 1][0], cn.trail[i - 1][1], x, y, if i < 3 { c[6] } else { c[4] }, 1.2 - i as f64 / 7.0);
                }
                let hover = if cn.state == 1 { js::sin(t * 6.0 + cn.bob) * BOB } else { 0.0 };
                let w = js::cos(cn.ph).abs();
                coin(p, c, cn.x, cn.y + hover, COIN_R, js::max(0.15, w), false);
                // light catches each hanging coin now and then
                let gl = (t * 1.7 + cn.bob) % 1.0;
                if cn.state == 1 && gl < 0.12 && w > 0.5 {
                    sparkle(p, cn.x + COIN_SPARKLE[0], cn.y + hover + COIN_SPARKLE[1], COIN_SPARKLE[2] * js::sin((gl / 0.12) * PI), c[7], c[6], 0.0);
                }
            });
        }
        // the HUD: unfolds, counts up with a pop on every coin, glints, folds away
        let open = ease::out_back_s(seg(t, 0.06, 0.26), 2.2) * (1.0 - ease::in_back_s(seg(t, FOLD, FOLD + 0.2), 2.0));
        if open > 0.04 {
            let h = HH * open;
            let y0 = HY + (HH - h) / 2.0;
            let sh = seg(t, 1.5, 1.76);
            let ink = ink();
            panel(p, HX, y0, HW, h, ink, PanelOpts { r: js::min(4.0, h / 2.0), shine: if sh > 0.0 && sh < 1.0 { Some(HX - 6.0 + (HW + 16.0) * sh) } else { None }, ..PanelOpts::default() });
            if open > 0.7 {
                let (bump, flash) = (self.bump, self.flash);
                // the counter's coin glows more as it bumps
                p.glowing(self.counter_glow * (1.0 + 1.6 * bump), |p| {
                    coin(p, c, IX, IY, HUD_COIN[0] * (1.0 + HUD_COIN[1] * bump), 1.0, flash > 0.5);
                    if bump > 0.0 {
                        p.ring(IX, IY, HUD_RING[0] + HUD_RING[1] * (1.0 - bump), 1.0, if bump > 0.6 { WHITE } else { c[6] }, bump * 1.3);
                    }
                });
                let s = HUD_WORD[0] * (1.0 + HUD_WORD[1] * bump);
                let word = spell(&format!("x{}", js::num_to_string(self.count)), "big");
                let hh = 7.0 * s;
                let x0 = IX + WORD_AT;
                let ty = IY - hh / 2.0;
                let fl = if flash > 0.5 { 1.0 } else { 0.0 };
                let items: Vec<WordItem> =
                    word.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * s, y: ty, sx: s, sy: s, a: 1.0, flash: fl, slant: 0.0 })).collect();
                p.glowing(self.counter_glow * bump, |p| draw_word(p, &items, &WordStyle { fill: vec![c[4], c[5], c[6], c[7]], edge: Some(WHITE), under: Some(c[3]), outline: ink.outline, shadow: 0, ..WordStyle::default() }));
            }
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
