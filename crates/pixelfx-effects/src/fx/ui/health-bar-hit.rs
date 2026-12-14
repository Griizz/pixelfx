use super::lib_::{heart_pal, panel, shake, shake_reach, PanelCol, PanelOpts, HEART};
use pixelfx::core::bounds::{halo_reach, reach, rect, shard, spark, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Health bar hit",
        desc: "A segmented health bar takes a hit: it jolts and dips, the lost chunk flashes white and sheds chips, holds, then drains away behind a sparking edge.",
        tags: &["ui", "health", "hud", "damage", "bar", "one-shot"],
        canvas: reach!(extent),
        duration: 2.0,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#1a0508", "#4a0b12", "#8c1420", "#d42a2e", "#ff5a4a", "#ff9a86", "#ffd8cc", "#ffffff"],
            "from": 0.8,
            "to": 0.45,
            "cells": 10,
            "hold": 0.62,
            "shake": 3,
            "chips": 12,
            "sparks": 10,
            "edge": 0.5,
            "bar_glow": 1,
            "hit_glow": 1,
            "drain_glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "from", label: "Health before", group: "Bar", help: "How full the bar is before the hit.", kind: ControlKind::Num { min: 0.1, max: 1.0, step: 0.01 } },
            Control { key: "to", label: "Health after", group: "Bar", help: "How full the bar is after the hit.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.01 } },
            Control { key: "cells", label: "Bar segments", group: "Bar", help: "Dividers across the bar.", kind: ControlKind::Count { min: 4, max: 20 } },
            Control::glow("bar_glow", "Bar"),
            Control { key: "hold", label: "Hold time", group: "Timing", help: "Seconds the lost chunk waits before it drains.", kind: ControlKind::Num { min: 0.3, max: 0.9, step: 0.02 } },
            Control { key: "shake", label: "Hit shake", group: "Hit", help: "How hard the bar jolts.", kind: ControlKind::Num { min: 0.0, max: 6.0, step: 0.5 } },
            Control { key: "chips", label: "Chips", group: "Hit", help: "Chips breaking off the lost chunk.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Hit sparks", group: "Hit", help: "Sparks thrown out by the hit.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("hit_glow", "Hit"),
            Control { key: "edge", label: "Drain sparks", group: "Drain", help: "Chance per frame of a spark off the draining edge.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("drain_glow", "Drain"),
            Control { key: "palette", label: "Colours", group: "Colour", help: "Bar and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const HIT: f64 = 0.2;
const DRAINED: f64 = 1.05;
const FOLD: f64 = 1.62;
const BX: f64 = -48.0;
const BW: f64 = 104.0;
const BY: f64 = -4.0;
const BH: f64 = 8.0;
// what reaches: the frame round the bar (left pad, extra width, height), how far the hit dips the bar and hops the
// heart, the heart (x, y), the glows (bar: fraction of its width and strength; heart; drain edge) and the sparkle,
// the hit's lights (radius, strength), the chips (spread, speed, gravity, drag, life, size), the sparks (speed, life,
// lift) and the drain's sparks
const PANEL: [f64; 3] = [22.0, 26.0, 18.0];
const DIP: f64 = 3.0;
const HOP: f64 = 3.0;
const HEART_AT: [f64; 2] = [-17.0, -6.0];
// the heart glows this much more just after the hit
const HEART_FLASH: f64 = 1.6;
const SPARKLE: [f64; 3] = [-14.0, -3.0, 2.0];
// the most pixels that sit within one block of the halo's cells: the bar and heart, the lost chunk, the drain edge, a spark
const BAR_PX: f64 = 400.0;
const HIT_PX: f64 = 300.0;
const DRAIN_PX: f64 = 30.0;
const SPARK_PX: f64 = 8.0;
const CHIPS: [f64; 6] = [1.2, 50.0, 130.0, 0.45, 1.2, 3.0];
const CHIP_LIFE: f64 = 0.6;
const SPARKS: [f64; 3] = [60.0, 160.0, 0.6];
const SPARK_LIFT: f64 = 30.0;
const SPARK_LIFE: f64 = 0.26;
const EDGE_SPARK: [[f64; 2]; 2] = [[-20.0, 60.0], [-70.0, -20.0]];
const EDGE_LIFE: f64 = 0.22;

// how far the frame has opened: it springs out, then folds away
fn open_at(t: f64) -> f64 {
    ease::out_back_s(seg(t, 0.0, 0.14), 2.0) * (1.0 - ease::in_back_s(seg(t, FOLD, FOLD + 0.18), 2.0))
}

// the frame at its most open, the bar and the heart over the jolt of the shake and the dip; the chips, sparks and
// drain sparks along the part of the bar that is lost
fn extent(o: &Opts) -> Extent {
    let from = clamp01(o.num("from"));
    let to = clamp01(js::min(o.num("to"), from));
    let (lost0, lost1) = (BX + BW * to, BX + BW * from);
    let open = (0..=256).map(|i| open_at(FOLD * 1.2 * i as f64 / 256.0)).fold(0.0, f64::max);
    let h = PANEL[2] * open;
    let y0 = -9.0 + (PANEL[2] - h) / 2.0;
    let hearts = rect([BX + HEART_AT[0], BX + HEART_AT[0] + 13.0], [HEART_AT[1] - HOP, HEART_AT[1] + 12.0]);
    let (bg, hg, dg) = (o.num("bar_glow"), o.num("hit_glow"), o.num("drain_glow"));
    let jolt = shake_reach(o.num("shake")).plus(Extent::new(0.0, DIP, 0.0, DIP));
    let lit_bar = rect([BX, BX + BW], [BY, BY + BH]).union(hearts).union(reach(BX + SPARKLE[0], SPARKLE[1], 4.0 + 2.0 * SPARKLE[2])).plus(jolt);
    let chunk = rect([lost0, lost1], [BY, BY + BH]).plus(jolt);
    let drain = rect([lost0 - 1.0, lost1 + 1.0], [BY - 1.0, BY + BH + 1.0]).plus(jolt);
    let bar = rect([BX - PANEL[0], BX + BW + 4.0], [y0, y0 + h]).plus(jolt);
    let mut e = bar.union(lit_bar).union(halo_reach(lit_bar, BAR_PX, bg)).union(halo_reach(chunk, HIT_PX, hg)).union(halo_reach(drain, DRAIN_PX, dg));
    let at = |y: [f64; 2], vx: [f64; 2], vy: [f64; 2], life: f64| Fly::over([lost0, lost1], y, vx, vy, life);
    if o.num("chips") > 0.0 {
        let f = Fly::over([lost0, lost1], [BY + 1.0, BY + 7.0], [0.0; 2], [0.0; 2], CHIP_LIFE).polar([-PI / 2.0 - CHIPS[0], -PI / 2.0 + CHIPS[0]], [CHIPS[1], CHIPS[2]]);
        let s = shard(&f, CHIPS[3], CHIPS[4], Bit::default().bounce, CHIPS[5]);
        e = e.union(s).union(halo_reach(s, SPARK_PX, hg));
    }
    if o.num("sparks") > 0.0 {
        let a = spark(&at([BY + 4.0; 2], [0.0; 2], [0.0; 2], SPARK_LIFE).polar([0.0, TAU], [SPARKS[0], SPARKS[1]]), f64::INFINITY);
        let b = spark(&at([BY + 4.0; 2], [0.0; 2], [0.0; 2], SPARK_LIFE).polar([0.0, TAU], [SPARKS[0] * SPARKS[2], SPARKS[1] * SPARKS[2]]).push([0.0; 2], [-SPARK_LIFT; 2]), f64::INFINITY);
        let s = Extent::new(a.l, b.t, a.r, b.b);
        e = e.union(s).union(halo_reach(s, SPARK_PX, hg));
    }
    if o.num("edge") > 0.0 {
        let s = spark(&at([BY + 1.0, BY + 7.0], EDGE_SPARK[0], EDGE_SPARK[1], EDGE_LIFE), f64::INFINITY);
        e = e.union(s).union(halo_reach(s, SPARK_PX, dg));
    }
    e
}
fn ink() -> PanelCol {
    PanelCol { outline: hex("#0d0a14"), rim: hex("#4a4060"), top: hex("#2a2338"), body: hex("#1e1929"), low: hex("#141019") }
}

struct HealthBarHit {
    c: Vec<u32>,
    r: Rng,
    from: f64,
    to: f64,
    seed: f64,
    ps: Particles,
    drain_ps: Particles,
    bits: Bits,
    bar_glow: f64,
    hit_glow: f64,
    drain_glow: f64,
    pale: u32,
    pal: Vec<(char, u32)>,
    t: f64,
    hit: bool,
    cells: usize,
    drain: f64,
    shake: f64,
    chips: usize,
    sparks: usize,
    edge: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let from = clamp01(o.num("from"));
    let to = clamp01(js::min(o.num("to"), from));
    let particles = |glow: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
        ps.glow[P::SPARK as usize] = glow;
        ps
    };
    // the hit's sparks and the drain's are different groups
    let (ps, drain_ps) = (particles(o.num("hit_glow")), particles(o.num("drain_glow")));
    let bits = Bits::new(BitsOpts::default());
    let pale = mix(c[6], hex("#ffe9a8"), 0.5);
    let pal = heart_pal(&c);
    Box::new(HealthBarHit {
        c,
        r,
        from,
        to,
        seed: o.num("seed"),
        ps,
        drain_ps,
        bits,
        bar_glow: o.num("bar_glow"),
        hit_glow: o.num("hit_glow"),
        drain_glow: o.num("drain_glow"),
        pale,
        pal,
        t: 0.0,
        hit: false,
        cells: o.num("cells") as usize,
        drain: o.num("hold"),
        shake: o.num("shake"),
        chips: o.num("chips") as usize,
        sparks: o.num("sparks") as usize,
        edge: o.num("edge"),
    })
}

impl HealthBarHit {
    // the white chunk's right end: holds, then drains down to the new value
    fn ghost_at(&self, t: f64) -> f64 {
        if t < self.drain {
            self.from
        } else {
            self.from - (self.from - self.to) * ease::in_out_quad(seg(t, self.drain, DRAINED))
        }
    }
}

impl Sim for HealthBarHit {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (from, to) = (self.from, self.to);
        let r = self.r.clone();
        let c = &self.c;
        if !self.hit && t >= HIT {
            self.hit = true;
            // chips break off the lost chunk
            for _ in 0..self.chips {
                let x = BX + BW * r.range(to, from);
                let an = -PI / 2.0 + r.range(-CHIPS[0], CHIPS[0]);
                let sp = r.range(CHIPS[1], CHIPS[2]);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x,
                    y: BY + r.range(1.0, 7.0),
                    vx: js::cos(an) * sp,
                    vy: js::sin(an) * sp,
                    g: CHIPS[3],
                    drag: CHIPS[4],
                    life: r.range(0.35, CHIP_LIFE),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(1.5, CHIPS[5]),
                    c: r.pick(&[c[7], c[6], c[5], c[4]]),
                    ..Bit::default()
                });
            }
            for _ in 0..self.sparks {
                let an = r.range(0.0, TAU);
                let sp = r.range(SPARKS[0], SPARKS[1]);
                let x = BX + BW * r.range(to, from);
                let life = r.range(0.12, SPARK_LIFE);
                self.ps.spawn(P::SPARK, x, BY + 4.0, js::cos(an) * sp, js::sin(an) * sp * SPARKS[2] - SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // the draining edge sparks as it runs back
        if t > self.drain && t < DRAINED && r.chance(self.edge) {
            let x = BX + BW * self.ghost_at(t);
            let y = BY + r.range(1.0, 7.0);
            let vx = r.range(EDGE_SPARK[0][0], EDGE_SPARK[0][1]);
            let vy = -r.range(-EDGE_SPARK[1][1], -EDGE_SPARK[1][0]);
            let life = r.range(0.1, EDGE_LIFE);
            self.drain_ps.spawn(P::SPARK, x, y, vx, vy, life, WHITE, 1.0, 0.0, 0);
        }
        self.bits.update(dt);
        self.ps.update(dt);
        self.drain_ps.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let [jx, jy] = shake(t, self.shake, HIT, 0.28, self.seed, 32.0);
        let dip = if t > HIT { js::round(DIP * js::exp(-(t - HIT) * 10.0) * js::cos((t - HIT) * 24.0)) } else { 0.0 };
        let open = open_at(t);
        if open > 0.04 {
            let ox = jx;
            let oy = jy + dip;
            let h = PANEL[2] * open;
            let y0 = -9.0 + (PANEL[2] - h) / 2.0;
            // the frame flashes red on the hit
            let red = (HIT..HIT + 0.07).contains(&t);
            let ink = ink();
            panel(p, BX - PANEL[0] + ox, y0 + oy, BW + PANEL[1], h, if red { PanelCol { outline: c[4], rim: c[6], ..ink } } else { ink }, PanelOpts { r: js::min(5.0, h / 2.0), ..PanelOpts::default() });
            if open > 0.75 {
                // the track, then the fill (red, lit on top, dark below), the white chunk, and the cell dividers
                let val = if t < HIT { self.from } else { self.to };
                let ghost = if t < HIT { self.from } else { self.ghost_at(t) };
                let white = (HIT..HIT + 0.07).contains(&t);
                p.rect(BX + ox, BY + oy, BW, BH, hex("#0d0a14"), 1.0);
                let pale = self.pale;
                // the fill, the lost chunk and the empty track: only the fill and the chunk light
                let fill = |v: f64| if v < 1.0 { c[6] } else if v < 2.0 { c[5] } else if v < 5.0 { c[4] } else if v < 7.0 { c[3] } else { c[2] };
                let chunk = |v: f64| if white || v < 1.0 { WHITE } else if v < 6.0 { pale } else { c[5] };
                p.shade(BX + ox, BY + oy, BX + BW + ox, BY + BH + oy, |x, y, _out| {
                    let u = (x - BX - ox) / BW;
                    let v = y - BY - oy;
                    if u < val {
                        return fill(v);
                    }
                    if u < ghost {
                        return chunk(v);
                    }
                    if v < 1.0 {
                        hex("#2a2338")
                    } else {
                        hex("#191424")
                    }
                });
                p.glowing(self.bar_glow, |p| {
                    p.shade(BX + ox, BY + oy, BX + BW + ox, BY + BH + oy, |x, y, _out| if (x - BX - ox) / BW < val { fill(y - BY - oy) } else { 0 })
                });
                p.glowing(self.hit_glow, |p| {
                    p.shade(BX + ox, BY + oy, BX + BW + ox, BY + BH + oy, |x, y, _out| {
                        let u = (x - BX - ox) / BW;
                        if u >= val && u < ghost { chunk(y - BY - oy) } else { 0 }
                    })
                });
                for i in 1..self.cells {
                    p.rect(BX + ox + js::round((BW * i as f64) / self.cells as f64), BY + oy, 1.0, BH, hex("#0d0a14"), 1.0);
                }
                // the new edge of the health glints, and a hot spark rides the draining edge
                if t > HIT {
                    p.rect(BX + ox + js::round(BW * val) - 1.0, BY + oy, 1.0, BH, c[7], 1.0);
                }
                if t > self.drain && t < DRAINED {
                    let gx = BX + ox + BW * ghost;
                    p.glowing(self.drain_glow, |p| p.rect(gx - 1.0, BY + oy - 1.0, 2.0, BH + 2.0, WHITE, 1.0));
                }
                // the heart: jumps and flashes white on the hit, glints before it
                let hk = t - HIT;
                let hop = if hk > 0.0 { js::round(-HOP * js::exp(-hk * 12.0) * js::cos(hk * 22.0).abs()) } else { 0.0 };
                p.glowing(self.bar_glow * (1.0 + if hk > 0.0 && hk < 0.2 { HEART_FLASH } else { 0.0 }), |p| {
                    p.sprite(HEART, &self.pal, BX + HEART_AT[0] + ox, oy + HEART_AT[1] + hop, &SpriteOpts::default());
                    if hk > 0.0 && hk < 0.07 {
                        let wp = [('k', 0), ('w', WHITE), ('h', WHITE), ('o', WHITE), ('m', WHITE), ('d', c[6])];
                        p.sprite(HEART, &wp, BX + HEART_AT[0] + ox, oy + HEART_AT[1] + hop, &SpriteOpts::default());
                    }
                    if t < HIT && (t * 2.5) % 1.0 < 0.3 {
                        sparkle(p, BX + SPARKLE[0] + ox, oy + SPARKLE[1], SPARKLE[2], c[7], c[6], 0.0);
                    }
                });
            }
        }
        p.glowing(self.hit_glow, |p| self.bits.draw(p));
        p.glowing(1.0, |p| {
            self.ps.draw(p, None);
            self.drain_ps.draw(p, None);
        });
    }
}
