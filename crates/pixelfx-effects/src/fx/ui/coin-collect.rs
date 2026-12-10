// The coin's pop (a white disc, then a ring and stars) and the trails of flying coins adapt Sprite Fusion's
// open-source pickup (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_word, panel, spell, PanelCol, PanelOpts, WordItem, WordStyle};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Coin collect",
        desc: "A coin bursts into a fountain of spinning coins that hang, then zip one by one into a HUD counter that pops and ticks up, glints and folds away.",
        tags: &["ui", "coins", "pickup", "reward", "hud", "counter", "one-shot"],
        size: [176.0, 116.0],
        origin: [60.0, 102.0],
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
            "seed": 4
        }"##,
        controls: &[
            Control { key: "count", label: "Coins", group: "Coins", help: "How many coins burst out and fly to the counter.", kind: ControlKind::Count { min: 1, max: 12 } },
            Control { key: "toss", label: "Toss height", group: "Coins", help: "How high the coins are thrown.", kind: ControlKind::Num { min: 0.5, max: 1.1, step: 0.05 } },
            Control { key: "fan", label: "Fan width", group: "Coins", help: "How far the coins spread sideways.", kind: ControlKind::Num { min: 0.2, max: 1.5, step: 0.05 } },
            Control { key: "gap", label: "Flight gap", group: "Timing", help: "Seconds between one coin leaving for the counter and the next.", kind: ControlKind::Num { min: 0.03, max: 0.1, step: 0.005 } },
            Control { key: "shed", label: "Trail sparkles", group: "Sparkles", help: "Chance per frame that a flying coin sheds a sparkle.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.05 } },
            Control { key: "burst", label: "Burst sparks", group: "Sparkles", help: "Sparks thrown out when the big coin bursts.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "stars", label: "Burst stars", group: "Sparkles", help: "Stars flung out of the burst.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "from", label: "Starting total", group: "Counter", help: "The count the HUD starts from.", kind: ControlKind::Count { min: 0, max: 99 } },
            Control { key: "palette", label: "Gold colours", group: "Colour", help: "Coin and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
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
    lights: Lights,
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

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let n = clamp(js::round(o.num("count")), 1.0, 12.0) as usize;
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![c[7], c[6], c[5], c[3]]),
        ..Default::default()
    });
    let lights = Lights::new();
    let (gap, toss, fan) = (o.num("gap"), o.num("toss"), o.num("fan"));
    let coins = (0..n)
        .map(|i| {
            let s = (i as f64 / js::max(1.0, n as f64 - 1.0)) * 2.0 - 1.0;
            let vx = s * r.range(55.0, 90.0) * fan + r.range(-12.0, 12.0);
            let vy = -r.range(170.0, 285.0) * toss;
            let ph = r.range(0.0, TAU);
            let spin = r.range(9.0, 14.0) * r.sign();
            Coin { x: 0.0, y: CY, vx, vy, ph, spin, state: 0, t0: FLY0 + i as f64 * gap, fx: 0.0, fy: 0.0, trail: Vec::new(), bob: r.range(0.0, TAU) }
        })
        .collect();
    Box::new(CoinCollect { c, r, ps, lights, coins, t: 0.0, popped: false, count: js::round(o.num("from")), bump: 0.0, flash: 0.0, burst: o.num("burst") as usize, stars: o.num("stars") as usize, shed: o.num("shed") })
}

impl Sim for CoinCollect {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        let t = self.t;
        if !self.popped && t >= POP {
            self.popped = true;
            self.lights.add(0.0, CY, 46.0, WHITE, 0.8, 0.14);
            self.lights.add(0.0, CY, 48.0, c[5], 0.6, 0.5);
            for i in 0..self.burst {
                let an = (i as f64 / self.burst as f64) * TAU + r.range(-0.2, 0.2);
                let sp = r.range(80.0, 170.0);
                let life = r.range(0.15, 0.35);
                self.ps.spawn(P::SPARK, js::cos(an) * 3.0, CY + js::sin(an) * 3.0, js::cos(an) * sp, js::sin(an) * sp - 30.0, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..4 {
                let x = r.range(-6.0, 6.0);
                let vx = r.sign() * r.range(15.0, 40.0);
                let vy = -r.range(2.0, 8.0);
                let life = r.range(0.3, 0.5);
                let size = r.range(1.5, 2.5);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, hex("#5a4f6e"), size, 0.0, 0);
            }
            // a ring of stars flung out of the burst
            for i in 0..self.stars {
                let an = (i as f64 / self.stars as f64) * TAU + r.range(-0.2, 0.2);
                let sp = r.range(70.0, 130.0);
                let down = if js::sin(an) > 0.0 { 0.25 } else { 1.0 };
                let life = r.range(0.35, 0.6);
                let col = r.pick(&[c[7], c[6], c[5]]);
                let size = if i % 3 != 0 { 0.6 } else { r.range(1.2, 2.0) };
                self.ps.spawn(P::STAR, js::cos(an) * 6.0, CY + js::sin(an) * 6.0, js::cos(an) * sp, js::sin(an) * sp * down, life, col, size, 0.0, 0);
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
                    cn.vy += 640.0 * dt;
                    cn.vx -= cn.vx * 2.2 * dt;
                    if cn.vy > 0.0 {
                        cn.state = 1;
                    }
                } else {
                    cn.vy -= cn.vy * 7.0 * dt;
                    cn.vx -= cn.vx * 4.0 * dt;
                }
                cn.x += cn.vx * dt;
                cn.y += cn.vy * dt;
                if t >= cn.t0 {
                    cn.state = 2;
                    cn.fx = cn.x;
                    cn.fy = cn.y + js::sin(t * 6.0 + cn.bob) * 1.5;
                }
            }
            if cn.state == 2 {
                // the flight: an arc up and over into the HUD's coin, quickening as it goes
                let u = clamp01((t - cn.t0) / FLY);
                let e = u * u;
                let mx = cn.fx + (IX - cn.fx) * 0.35;
                let my = js::min(cn.fy, IY) - 26.0;
                cn.x = (1.0 - e) * (1.0 - e) * cn.fx + 2.0 * (1.0 - e) * e * mx + e * e * IX;
                cn.y = (1.0 - e) * (1.0 - e) * cn.fy + 2.0 * (1.0 - e) * e * my + e * e * IY;
                cn.trail.insert(0, [cn.x, cn.y]);
                if cn.trail.len() > 7 {
                    cn.trail.pop();
                }
                // it sheds sparkles as it goes
                if r.chance(self.shed) {
                    let x = cn.x + r.range(-2.0, 2.0);
                    let y = cn.y + r.range(-2.0, 2.0);
                    let vx = r.range(-8.0, 8.0);
                    let vy = r.range(-4.0, 10.0);
                    let life = r.range(0.2, 0.4);
                    let col = r.pick(&[c[7], c[6]]);
                    self.ps.spawn(P::STAR, x, y, vx, vy, life, col, 0.6, 0.0, 0);
                }
                if u >= 1.0 {
                    cn.state = 3;
                    self.count += 1.0;
                    self.bump = 1.0;
                    self.flash = 1.0;
                    self.lights.add(IX, IY, 26.0, c[5], 0.6, 0.25);
                    for i in 0..3 {
                        let an = r.range(0.0, TAU);
                        let sp = r.range(18.0, 40.0);
                        let life = js::min(r.range(0.25, 0.45), END - t);
                        let col = r.pick(&[c[7], c[6]]);
                        let size = if i != 0 { 0.6 } else { r.range(1.2, 1.8) };
                        self.ps.spawn(P::STAR, IX + js::cos(an) * 5.0, IY + js::sin(an) * 5.0, js::cos(an) * sp, js::sin(an) * sp, life, col, size, 0.0, 0);
                    }
                }
            }
        }
        self.bump = js::max(0.0, self.bump - dt / 0.14);
        self.flash = js::max(0.0, self.flash - dt / 0.07);
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // a ring on the floor where the coin bursts
        let k = (t - POP) / 0.45;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.0, 4.0 + 34.0 * ease::out_cubic(k), 0.22, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, c, |g| js::sin(g) < 0.0, false);
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let k = (t - POP) / 0.45;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.0, 4.0 + 34.0 * ease::out_cubic(k), 0.22, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, c, |g| js::sin(g) >= 0.0, false);
        }
        // the big coin: bobbing and turning above its shadow, then it bursts in a white disc
        if t < POP + 0.02 {
            let y = CY + js::sin(t * 9.0) * 1.5;
            let w = js::cos(t * 7.0).abs();
            p.on(Layer::Back);
            p.ellipse(0.0, 0.5, 6.0 - 0.5 * js::sin(t * 9.0), 1.3, hex("#0d0a14"), 0.6);
            p.on(Layer::Base);
            // two motes circle it, passing behind and in front
            for i in 0..2 {
                let an = t * 7.0 + i as f64 * PI;
                let ox = js::cos(an) * 11.0;
                let oy = js::sin(an) * 3.0;
                if js::sin(an) < 0.0 {
                    p.px(ox, y + oy, c[4]);
                }
            }
            coin(p, c, 0.0, y, 7.0, js::max(0.12, w), t > POP - 0.04);
            for i in 0..2 {
                let an = t * 7.0 + i as f64 * PI;
                let ox = js::cos(an) * 11.0;
                let oy = js::sin(an) * 3.0;
                if js::sin(an) >= 0.0 {
                    p.px(ox, y + oy, c[7]);
                    p.glow(ox, y + oy, 4.0, c[5], 0.4);
                }
            }
            p.glow(0.0, y, 20.0, c[5], 0.45 + 0.4 * seg(t, POP - 0.15, POP));
            if t > 0.06 && t < 0.2 {
                sparkle(p, -3.0, y - 3.0, 3.5 * js::sin(((t - 0.06) / 0.14) * PI), c[7], c[6], 0.4);
            }
        }
        let pk = (t - POP) / 0.1;
        if pk > 0.0 && pk < 1.0 {
            p.circle(0.0, CY, 13.0 * (1.0 - pk) + 1.0, if pk < 0.5 { WHITE } else { c[6] }, 1.0);
        }
        let fk = (t - POP) / 0.2;
        if fk > 0.0 && fk < 1.0 {
            flare(p, 0.0, CY, 26.0 * js::pow(1.0 - fk, 1.5), 1.0 - fk, c);
        }
        let rk = (t - POP - 0.03) / 0.35;
        if rk > 0.0 && rk < 1.0 {
            p.ring(0.0, CY, 6.0 + 22.0 * ease::out_cubic(rk), js::max(1.0, 2.0 * (1.0 - rk)), if rk < 0.3 { WHITE } else { c[6] }, 1.2 - rk);
        }
        // the coins and their trails
        for cn in &self.coins {
            if !self.popped || cn.state == 3 {
                continue;
            }
            for i in 1..cn.trail.len() {
                let [x, y] = cn.trail[i];
                p.line(cn.trail[i - 1][0], cn.trail[i - 1][1], x, y, if i < 3 { c[6] } else { c[4] }, 1.2 - i as f64 / 7.0);
            }
            let hover = if cn.state == 1 { js::sin(t * 6.0 + cn.bob) * 1.5 } else { 0.0 };
            let w = js::cos(cn.ph).abs();
            coin(p, c, cn.x, cn.y + hover, 5.0, js::max(0.15, w), false);
            p.glow(cn.x, cn.y + hover, 10.0, c[5], if cn.state == 2 { 0.5 } else { 0.32 });
            // light catches each hanging coin now and then
            let gl = (t * 1.7 + cn.bob) % 1.0;
            if cn.state == 1 && gl < 0.12 && w > 0.5 {
                sparkle(p, cn.x - 1.0, cn.y + hover - 2.0, 3.0 * js::sin((gl / 0.12) * PI), c[7], c[6], 0.4);
            }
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
                coin(p, c, IX, IY, 5.5 * (1.0 + 0.3 * bump), 1.0, flash > 0.5);
                p.glow(IX, IY, 14.0, c[5], 0.25 + 0.4 * bump);
                if bump > 0.0 {
                    p.ring(IX, IY, 7.0 + 8.0 * (1.0 - bump), 1.0, if bump > 0.6 { WHITE } else { c[6] }, bump * 1.3);
                }
                let s = 2.0 * (1.0 + 0.22 * bump);
                let word = spell(&format!("x{}", js::num_to_string(self.count)), "big");
                let w = word.w * s;
                let hh = 7.0 * s;
                let x0 = IX + 9.0;
                let ty = IY - hh / 2.0;
                let fl = if flash > 0.5 { 1.0 } else { 0.0 };
                let items: Vec<WordItem> =
                    word.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * s, y: ty, sx: s, sy: s, a: 1.0, flash: fl, slant: 0.0 })).collect();
                draw_word(p, &items, &WordStyle { fill: vec![c[4], c[5], c[6], c[7]], edge: Some(WHITE), under: Some(c[3]), outline: ink.outline, shadow: 0, ..WordStyle::default() });
                if bump > 0.0 {
                    p.glow(x0 + w / 2.0, IY, 16.0, c[5], 0.3 * bump);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
