use super::lib_::{draw_word, shake, spell, Word, WordItem, WordStyle};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Crit number",
        desc: "CRIT 128! slams in huge and white over a jagged starburst with a hard shake and speed lines, cools to fire, holds with a shine, then pops into sparks.",
        tags: &["ui", "critical", "damage", "number", "combat", "text", "one-shot"],
        size: [152.0, 120.0],
        origin: [76.0, 60.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#2a0710", "#5e0f16", "#a3191c", "#e0401c", "#ff7b22", "#ffb93b", "#ffe68a", "#ffffff"],
            "text": "128!",
            "label": "CRIT",
            "tips": 13,
            "burst_size": 31,
            "shake": 1,
            "lines": 18,
            "sparks": 30,
            "shards": 10,
            "crackle": 0.07,
            "embers": 0.16,
            "stars": 14,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "tips", label: "Starburst spikes", group: "Starburst", help: "Jagged spikes of the burst behind the number.", kind: ControlKind::Count { min: 6, max: 20 } },
            Control { key: "burst_size", label: "Starburst size", group: "Starburst", help: "Radius of the burst in pixels.", kind: ControlKind::Num { min: 20.0, max: 36.0, step: 1.0 } },
            Control { key: "crackle", label: "Crackle", group: "Starburst", help: "Chance per frame of a spark spitting from the burst.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.01 } },
            Control { key: "embers", label: "Embers", group: "Starburst", help: "Chance per frame of an ember lifting off the burst.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "shake", label: "Slam shake", group: "Slam", help: "How hard the slam shakes the number.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "lines", label: "Speed lines", group: "Slam", help: "Lines thrown out around the burst.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Slam sparks", group: "Slam", help: "Sparks thrown out by the slam.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "shards", label: "Slam shards", group: "Slam", help: "Shards flung out by the slam.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "stars", label: "Pop stars", group: "Pop", help: "Stars thrown out when the number pops.", kind: ControlKind::Count { min: 0, max: 28 } },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Number and burst ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 1.5;
const FOLD: f64 = 0.92;
const TAGOUT: f64 = 0.98;
const POP: f64 = 1.06;
const SX: f64 = 1.3;
const NS: f64 = 4.0;
const NY: f64 = 5.0;

#[derive(Clone, Copy)]
struct Tip {
    len: f64,
    dip: f64,
}

// the jagged starburst: a spiky polygon with a dark rim, a bright inner contour, bands that cool from the
// white-hot middle out, and spokes of light running to every tip. heat 1 is white all through. (JS default a = 1)
#[allow(clippy::too_many_arguments)]
fn starburst(p: &mut Painter, c: &[u32], cx: f64, cy: f64, r: f64, rot: f64, tips: &[Tip], heat: f64, boil: f64, a: f64) {
    if r < 2.0 || a <= 0.0 {
        return;
    }
    let n = tips.len();
    let nf = n as f64;
    let mut v: Vec<[f64; 3]> = Vec::new();
    for i in 0..n * 2 {
        let an = rot + (i as f64 * PI) / nf;
        let rr = r * (if i % 2 != 0 { 0.6 + tips[i >> 1].dip } else { tips[i >> 1].len * (1.0 + 0.14 * (rand!(boil, i) - 0.5)) });
        v.push([js::cos(an) * rr, js::sin(an) * rr, an]);
    }
    let step = PI / nf;
    let edge = |dx: f64, dy: f64| -> f64 {
        // where the ray from the middle through (dx, dy) leaves the polygon
        let mut a = js::atan2(dy, dx) - rot;
        a -= (a / TAU).floor() * TAU;
        let i = js::min(v.len() as f64 - 1.0, (a / step).floor()) as usize;
        let [x0, y0, _] = v[i];
        let [x1, y1, _] = v[(i + 1) % v.len()];
        let ex = x1 - x0;
        let ey = y1 - y0;
        let den = dx * ey - dy * ex;
        if den.abs() < 1e-9 {
            js::hypot(x0, y0)
        } else {
            (x0 * ey - y0 * ex) / den
        }
    };
    let m = r * 1.15 + 2.0;
    p.shade(cx - m * SX, cy - m, cx + m * SX, cy + m, |x, y, o| {
        let dx = (x - cx) / SX;
        let dy = y - cy;
        let d = js::hypot(dx, dy);
        if d < 0.01 {
            return WHITE;
        }
        let l = edge(dx / d, dy / d);
        let gap = (l - d) * (1.0 + 0.3 * (dx / d).abs());
        let q = d / l;
        if gap < 0.0 {
            return 0;
        }
        o.a = a;
        if heat > 0.85 {
            return if gap < 1.0 { c[6] } else { WHITE };
        }
        // a dark edge, a glowing rim inside it, then a middle that deepens to dark red for the number to stand on
        if gap < 1.0 {
            return c[1];
        }
        if gap < 2.2 {
            return if heat > 0.3 { WHITE } else { c[6] };
        }
        if gap < 3.4 {
            return if heat > 0.3 { c[6] } else { c[5] };
        }
        if (6.0..7.0).contains(&gap) {
            return if heat > 0.5 { WHITE } else { c[4] };
        }
        // spokes: a line of light from the middle out to each tip
        let an = js::atan2(dy, dx) - rot;
        let sp = ((((an / TAU) * nf + 0.5) % 1.0) - 0.5).abs() * (TAU / nf) * d;
        if sp < 0.6 && q > 0.25 {
            return if heat > 0.5 { WHITE } else if q > 0.6 { c[5] } else { c[4] };
        }
        let i = js::round((if q > 0.72 { 3.0 } else if q > 0.45 { 4.0 } else { 5.0 }) - heat * 5.0);
        if i <= 0.0 {
            WHITE
        } else {
            [WHITE, c[6], c[5], c[4], c[3], c[2]][i as usize]
        }
    });
}

// the CRIT tag: a leaning dark plate with a lit top edge
#[allow(clippy::too_many_arguments)]
fn tag(p: &mut Painter, c: &[u32], x: f64, y: f64, w: f64, h: f64, lean: f64) {
    p.shade(x - 1.0, y - 1.0, x + w + lean + 1.0, y + h + 1.0, |px, py, _o| {
        let lx = px - x - lean * ((y + h - py) / h);
        if py < y || py > y + h || lx < 0.0 || lx > w {
            return 0;
        }
        if lx < 1.0 || lx > w - 1.0 || py < y + 1.0 || py > y + h - 1.0 {
            return c[0];
        }
        if py < y + 2.0 {
            c[4]
        } else if py < y + h * 0.55 {
            c[3]
        } else {
            c[2]
        }
    });
}

struct Line {
    a: f64,
    r: f64,
    len: f64,
}

// speed lines thrown out round the burst
fn speed_lines(p: &mut Painter, c: &[u32], t: f64, lines: &[Line]) {
    let k = t / 0.24;
    if k <= 0.0 || k >= 1.0 {
        return;
    }
    for l in lines {
        let r0 = l.r * (1.0 + 0.5 * ease::out_expo(k));
        let r1 = r0 + l.len * (1.0 - k) + 2.0;
        let ca = js::cos(l.a) * 1.2;
        let sa = js::sin(l.a) * 0.92;
        p.line(ca * r0, sa * r0, ca * r1, sa * r1, |u: f64| if u > 0.5 || k < 0.3 { WHITE } else { c[6] }, 1.0);
    }
}

#[derive(Clone, Copy)]
struct Knobs {
    sparks: usize,
    shards: usize,
    stars: usize,
    embers: f64,
    crackle: f64,
    shake: f64,
    size: f64,
}

struct CritNumber {
    c: Vec<u32>,
    r: Rng,
    shadow: u32,
    seed: f64,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    num: Word,
    lab: Word,
    tips: Vec<Tip>,
    lines: Vec<Line>,
    t: f64,
    slammed: bool,
    stamped: bool,
    popped: bool,
    tag_gone: bool,
    k: Knobs,
}

// how long a spark launched at v px/s may live before its drag carries it d px (so none leaves the canvas)
fn reach(v: f64, d: f64) -> f64 {
    if v <= d * 2.2 {
        9.0
    } else {
        -js::log(1.0 - (d * 2.2) / v) / 2.2
    }
}
const END: f64 = DUR - 0.05;
// the number's size: huge for the first frame, then a stiff spring down to 3 px a pixel
fn size_at(t: f64) -> f64 {
    NS + 3.0 * js::exp(-t * 26.0) * js::cos(t * 38.0)
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let shadow = scale(c[0], 0.5);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    let num = spell(&o.text("text"), "big");
    let lab = spell(&o.text("label"), "mini");
    let tips = (0..o.num("tips") as usize)
        .map(|_| {
            let len = r.range(0.86, 1.12);
            Tip { len, dip: r.range(-0.06, 0.06) }
        })
        .collect();
    let nl = o.num("lines") as usize;
    let lines = (0..nl)
        .map(|i| {
            let a = (i as f64 / nl as f64) * TAU + r.range(-0.1, 0.1);
            let rr = r.range(31.0, 34.0);
            Line { a, r: rr, len: r.range(8.0, 15.0) }
        })
        .collect();
    Box::new(CritNumber {
        c,
        r,
        shadow,
        seed: o.num("seed"),
        ps,
        bits: Bits::new(BitsOpts::default()),
        lights: Lights::new(),
        num,
        lab,
        tips,
        lines,
        t: 0.0,
        slammed: false,
        stamped: false,
        popped: false,
        tag_gone: false,
        k: Knobs {
            sparks: o.num("sparks") as usize,
            shards: o.num("shards") as usize,
            stars: o.num("stars") as usize,
            embers: o.num("embers"),
            crackle: o.num("crackle"),
            shake: o.num("shake"),
            size: o.num("burst_size"),
        },
    })
}

impl Sim for CritNumber {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        let t = self.t;
        if !self.slammed {
            self.slammed = true;
            self.lights.add(0.0, 0.0, 70.0, WHITE, 0.9, 0.16);
            self.lights.add(0.0, 0.0, 60.0, c[4], 0.45, 0.5);
            for _ in 0..self.k.sparks {
                let an = r.range(0.0, TAU);
                let sp = r.range(140.0, 300.0);
                let life = js::min(r.range(0.12, 0.32), reach(sp * 1.15, 40.0));
                self.ps.spawn(P::SPARK, js::cos(an) * 8.0, js::sin(an) * 6.0, js::cos(an) * sp * 1.15, js::sin(an) * sp - 40.0, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.k.shards {
                let an = r.range(0.0, TAU);
                let sp = r.range(90.0, 170.0);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: js::cos(an) * 10.0,
                    y: js::sin(an) * 7.0,
                    vx: js::cos(an) * sp * 1.15,
                    vy: js::sin(an) * sp - 60.0,
                    g: 0.35,
                    drag: 1.6,
                    life: js::min(r.range(0.3, 0.5), END - t),
                    a: r.range(0.0, TAU),
                    va: r.range(-24.0, 24.0),
                    s: r.range(2.0, 3.5),
                    c: r.pick(&[c[7], c[6], c[5]]),
                    ..Bit::default()
                });
            }
        }
        // the label stamps down a beat later
        if !self.stamped && t >= 0.09 {
            self.stamped = true;
            self.lights.add(-4.0, -20.0, 30.0, c[6], 0.5, 0.2);
            for _ in 0..6 {
                let x = -4.0 + r.range(-16.0, 16.0);
                let y = -20.0 + r.range(-4.0, 4.0);
                let vx = r.range(-40.0, 40.0);
                let vy = r.range(-30.0, 10.0);
                let life = r.range(0.2, 0.4);
                let size = r.range(0.5, 1.4);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, c[6], size, 0.0, 0);
            }
        }
        // the tag bursts into sparkles as it goes
        if !self.tag_gone && t >= TAGOUT {
            self.tag_gone = true;
            for i in 0..6 {
                let x = -10.0 + r.range(-16.0, 16.0);
                let y = -14.0 + r.range(-5.0, 5.0);
                let vx = r.range(-50.0, 50.0);
                let vy = -r.range(10.0, 60.0);
                let life = r.range(0.25, 0.4);
                let col = r.pick(&[c[7], c[6]]);
                let size = if i != 0 { 0.6 } else { 1.6 };
                self.ps.spawn(P::STAR, x, y, vx, vy, js::min(life, END - t), col, size, 0.0, 0);
            }
        }
        // the burst crackles: sparks spit from its tips
        if t > 0.3 && t < FOLD - 0.1 && r.chance(self.k.crackle) {
            let an = r.range(0.0, TAU);
            let sp = r.range(70.0, 150.0);
            let life = js::min(r.range(0.12, 0.26), reach(sp, 14.0));
            self.ps.spawn(P::SPARK, js::cos(an) * 30.0 * SX, js::sin(an) * 30.0, js::cos(an) * sp, js::sin(an) * sp - 30.0, life, WHITE, 1.0, 0.0, 0);
        }
        // embers lift off the burst while it holds
        if t > 0.12 && t < FOLD && r.chance(self.k.embers) {
            let an = r.range(0.0, TAU);
            let rr = r.range(14.0, 28.0);
            let vx = r.range(-10.0, 10.0);
            let vy = -r.range(15.0, 40.0);
            let life = js::min(r.range(0.5, 0.9), END - t);
            let size = r.range(1.0, 2.0);
            self.ps.spawn(P::EMBER, js::cos(an) * rr * SX, js::sin(an) * rr, vx, vy, life, c[5], size, 0.0, 0);
        }
        if !self.popped && t >= POP + 0.05 {
            self.popped = true;
            self.lights.add(0.0, 0.0, 44.0, c[6], 0.7, 0.25);
            for i in 0..self.k.stars {
                let an = (i as f64 / self.k.stars as f64) * TAU + r.range(-0.15, 0.15);
                let sp = r.range(60.0, 130.0);
                let life = js::min(r.range(0.3, 0.42), END - t);
                let col = r.pick(&[c[7], c[6], c[5]]);
                let size = if i % 3 != 0 { 0.6 } else { r.range(1.3, 2.2) };
                self.ps.spawn(P::STAR, js::cos(an) * 10.0 * SX, js::sin(an) * 7.0, js::cos(an) * sp * SX, js::sin(an) * sp - 10.0, life, col, size, 0.0, 0);
            }
            for _ in 0..8 {
                let an = r.range(0.0, TAU);
                let sp = r.range(120.0, 240.0);
                let life = js::min_n(&[r.range(0.15, 0.3), END - t, reach(sp, 40.0)]);
                self.ps.spawn(P::SPARK, js::cos(an) * 6.0, js::sin(an) * 4.0, js::cos(an) * sp, js::sin(an) * sp - 30.0, life, WHITE, 1.0, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.bits.update(dt);
        self.lights.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let [sx, sy] = shake(t, 4.0 * self.k.shake, 0.0, 0.32, self.seed, 32.0);
        let [lx, ly] = shake(t, 2.0 * self.k.shake, 0.09, 0.15, self.seed + 3.0, 32.0);
        // the burst: white on the slam, cooling; it breathes while it holds, then folds away
        let grow = if t < 0.04 { 1.25 } else { 1.0 + 0.1 * js::exp(-(t - 0.04) * 14.0) };
        let fold = 1.0 - ease::in_back_s(seg(t, FOLD - 0.12, FOLD), 2.4);
        let heat = if t < 0.035 { 1.0 } else { clamp01(1.0 - (t - 0.035) / 0.12) };
        let breathe = 1.0 + 0.04 * js::sin(t * 16.0);
        // it boils: the spikes re-roll a little every few frames
        if fold > 0.02 {
            starburst(p, c, sx, sy, self.k.size * grow * fold * breathe, -PI / 2.0 + 0.25 * t, &self.tips, heat, if t < 0.2 { 0.0 } else { (t * 10.0).floor() }, 1.0);
        }
        speed_lines(p, c, t, &self.lines);
        // the ring the slam throws out
        let rk = t / 0.26;
        let rr = 30.0 + 22.0 * ease::out_cubic(rk);
        if rk > 0.0 && rk < 1.0 {
            p.ellipse(0.0, 0.0, rr * SX, rr, if rk < 0.35 { WHITE } else { c[6] }, |d: f64, _: f64| if d > 1.0 - 1.6 / rr { 1.2 - rk } else { 0.0 });
        }
        self.bits.draw(p);
        self.ps.draw(p, None);
        // the number: slams in huge and white, settles with a spring; a shine runs over it; it pops at the end
        let s = size_at(t);
        let (mut sx_n, mut sy_n) = (s, s);
        let mut flash = if t < 0.035 { 1.0 } else if t < 0.07 { 0.5 } else { 0.0 };
        let pu = (t - POP) / 0.05;
        if pu >= 1.0 {
            // gone: a ring where it was
            let k = (t - POP - 0.05) / 0.22;
            if k > 0.0 && k < 1.0 {
                let e = 6.0 + 22.0 * ease::out_cubic(k);
                p.ellipse(0.0, 0.0, e * SX, e, if k < 0.4 { WHITE } else { c[6] }, |d: f64, _: f64| if d > 1.0 - 1.5 / (6.0 + 22.0 * ease::out_cubic(k)) { 1.3 - k } else { 0.0 });
            }
        } else {
            let sq = seg(t, POP - 0.07, POP);
            if sq > 0.0 && pu <= 0.0 {
                sx_n = NS * (1.0 + 0.14 * sq);
                sy_n = NS * (1.0 - 0.12 * sq);
            }
            if pu > 0.0 {
                sx_n = NS * (1.0 + 0.25 * pu);
                sy_n = sx_n;
                flash = 1.0;
            }
            let w = self.num.w * sx_n;
            let h = 7.0 * sy_n;
            let x0 = sx - w / 2.0 - 3.0;
            let y0 = sy + NY - h / 2.0 - 3.0 * smooth(0.15, FOLD, t);
            let items: Vec<WordItem> =
                self.num.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * sx_n, y: y0, sx: sx_n, sy: sy_n, a: 1.0, flash, slant: 1.0 })).collect();
            let sh = seg(t, 0.36, 0.6);
            let shine = if sh > 0.0 && sh < 1.0 { Some(x0 - 10.0 + (w + 26.0) * ease::in_out_sine(sh)) } else { None };
            draw_word(
                p,
                &items,
                &WordStyle {
                    fill: vec![c[5], c[6], c[6], c[7]],
                    edge: Some(WHITE),
                    under: Some(c[4]),
                    outline: c[0],
                    ow: 2.0,
                    shadow: self.shadow,
                    shine,
                    shine_y: Some(y0),
                    glint: Some(c[5]),
                },
            );
            if let Some(shine) = shine {
                if shine > x0 && shine < x0 + w {
                    p.glow_line(shine, y0, shine + 0.6 * h, y0 + h, 8.0, c[6], 0.3);
                }
            }
            // the label stamps down on top, a size too big for a frame
            let lk = t - 0.06;
            let lo = seg(t, TAGOUT - 0.05, TAGOUT);
            if lk > 0.0 && t < TAGOUT {
                let ls = if lk < 0.035 { 3.0 } else if lk < 0.07 { 1.8 } else { 2.0 * (1.0 + 0.15 * lo) };
                let lw = self.lab.w * ls;
                let lh = 5.0 * ls;
                let lxo = sx + lx - 8.0 - lw / 2.0;
                let lyo = y0 - 3.0 - lh + ly - 2.0 * lo;
                if lo > 0.5 {
                    tag(p, &[WHITE, 0, WHITE, WHITE, WHITE], lxo - 4.0, lyo - 3.0, lw + 8.0, lh + 5.0, 3.0);
                } else {
                    tag(p, c, lxo - 4.0, lyo - 3.0, lw + 8.0, lh + 5.0, 3.0);
                }
                let lfl = if lk < 0.035 { 1.0 } else { 0.0 };
                let lit: Vec<WordItem> =
                    self.lab.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: lxo + 1.0 + l.x * ls, y: lyo, sx: ls, sy: ls, a: 1.0, flash: lfl, slant: 0.5 })).collect();
                draw_word(p, &lit, &WordStyle { fill: vec![c[6], c[7], c[7]], edge: Some(WHITE), under: Some(c[5]), outline: 0, shadow: c[1], ..WordStyle::default() });
            }
            // a glint on the number's corner after the shine
            let g = (t - 0.6) / 0.24;
            if g > 0.0 && g < 1.0 {
                sparkle(p, x0 + w - 2.0, y0 + 1.0, 6.0 * js::sin(g * PI), c[6], c[5], 0.6);
            }
        }
        // light: the white flash of the slam, then a hot glow that pulses while it holds
        let hold = smooth(0.0, 0.1, t) * (1.0 - smooth(FOLD - 0.1, POP + 0.1, t));
        p.glow(sx, sy, 56.0, c[4], 0.14 * hold * (1.0 + 0.2 * js::sin(t * 16.0)));
        if t < 0.12 {
            p.glow(0.0, 0.0, 64.0, WHITE, 0.8 * (1.0 - t / 0.12));
        }
        self.lights.draw(p);
    }
}
