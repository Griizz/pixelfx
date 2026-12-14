// The flutter (a swing that slows at its ends, a tilt that follows it, a paper flip that shows the back) adapts
// Sprite Fusion's open-source falling leaves (https://www.spritefusion.com/pixel-art-vfx/falling-leaves),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::bounds::{box_reach, halo_reach, reach, rect, smoke, spark, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Confetti",
        desc: "Two party poppers bang one after the other: paper bits and curly streamers burst out, stall, then tumble and flutter down, flipping, and settle on the floor.",
        tags: &["ui", "celebration", "confetti", "party", "reward", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#ff4a5a", "#ff9a2a", "#ffe03c", "#5ad84a", "#3cc8ff", "#7a6cff", "#f53cd1"],
            "paper": 46,
            "streamers": 4,
            "force": 1,
            "spread": 0.38,
            "fall": 1,
            "flutter": 1,
            "smoke": 6,
            "sparks": 12,
            "paper_glow": 1,
            "bang_glow": 1,
            "seed": 11
        }"##,
        controls: &[
            Control { key: "paper", label: "Paper bits", group: "Paper", help: "Bits of paper from each popper.", kind: ControlKind::Count { min: 1, max: 100 } },
            Control::glow("paper_glow", "Paper"),
            Control { key: "streamers", label: "Streamers", group: "Streamers", help: "Curly streamers from each popper.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "force", label: "Burst force", group: "Burst", help: "How hard the poppers throw things.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "spread", label: "Burst spread", group: "Burst", help: "How wide the paper fans out of the cone, in radians.", kind: ControlKind::Num { min: 0.1, max: 0.8, step: 0.02 } },
            Control { key: "fall", label: "Fall speed", group: "Fall", help: "How fast paper and streamers drift down.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "flutter", label: "Flutter width", group: "Fall", help: "How far they swing from side to side while falling.", kind: ControlKind::Num { min: 0.3, max: 1.5, step: 0.05 } },
            Control { key: "smoke", label: "Popper smoke", group: "Bang", help: "Puffs of smoke from each bang.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "sparks", label: "Popper sparks", group: "Bang", help: "Sparks from each bang.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("bang_glow", "Bang"),
            Control { key: "palette", label: "Confetti colours", group: "Colour", help: "Colours of paper and streamers.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 3.4;
// what reaches: the cone (length, half width at the mouth's start and per px, edge), the kick, the bang (lights,
// sparkle distance and arm, smoke, sparks), paper (speed, air: drag, gravity, stall speed; its card, amplitude,
// glow), streamers (spread, speed, air, links, link length, curl wobble, amplitude) and how fast a flutter's
// sideways drift dies
const CONE: [f64; 4] = [11.0, 0.8, 0.32, 0.6];
const KICK: f64 = 3.0;
const BANG_SPARKLE: [f64; 2] = [13.0, 7.0];
const SMOKE: [f64; 4] = [60.0, 10.0, 1.0, 4.0];
const SPARKS: [f64; 4] = [0.5, 260.0, 0.25, 120.0];
const BIT_SPEED: [f64; 2] = [200.0, 380.0];
const BIT_AIR: [f64; 3] = [3.4, 140.0, 40.0];
const BIT_CARD: [f64; 2] = [3.0, 4.6];
const BIT_AMP: f64 = 12.0;
// the most pixels that sit within one block of the halo's cells: the paper bits that face the light, a bang's sparks
const PAPER_PX: f64 = 40.0;
const BANG_PX: f64 = 40.0;
const RIB_SPREAD: f64 = 0.25;
const RIB_SPEED: [f64; 2] = [220.0, 330.0];
const RIB_AIR: [f64; 3] = [3.0, 120.0, 35.0];
const RIB_LINKS: usize = 11;
const LINK: f64 = 2.6;
const WOBBLE: f64 = 1.6;
const RIB_AMP: f64 = 12.0;
const FLUTTER_DRAG: f64 = 2.0;
struct Popper {
    x: f64,
    y: f64,
    a: f64,
    t: f64,
}
const POPPERS: [Popper; 2] = [
    Popper { x: -74.0, y: -1.0, a: -PI / 2.0 + 0.62, t: 0.1 },
    Popper { x: 74.0, y: -1.0, a: -PI / 2.0 - 0.62, t: 0.26 },
];

// a party popper: a striped cone pointing along a, kicked back k px when it fires
#[allow(clippy::too_many_arguments)]
fn popper(p: &mut Painter, x: f64, y: f64, a: f64, k: f64, c: &[u32], alpha: f64) {
    let ink = hex("#141019");
    let ca = js::cos(a);
    let sa = js::sin(a);
    let bx = x - ca * k;
    let by = y - sa * k;
    p.shade(bx - 12.0, by - 12.0, bx + 12.0, by + 12.0, |px, py, o| {
        let dx = px - bx;
        let dy = py - by;
        let u = dx * ca + dy * sa;
        let v = -dx * sa + dy * ca;
        // u along the cone (0 at its tip on the floor, 11 at its mouth), v across
        if u < 0.0 || u > CONE[0] {
            return 0;
        }
        let hw = CONE[1] + u * CONE[2];
        if v.abs() > hw + CONE[3] {
            return 0;
        }
        o.a = alpha;
        if v.abs() > hw - 0.4 || u > 10.2 || u < 0.8 {
            return ink;
        }
        let stripe = ((u + v * 0.6) / 2.2).floor() % 2.0 == 0.0;
        if stripe {
            if v < 0.0 {
                c[2]
            } else {
                scale(c[2], 0.75)
            }
        } else if v < 0.0 {
            WHITE
        } else {
            hex("#c8c0d8")
        }
    });
}

struct Paper {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    c: u32,
    w: f64,
    h: f64,
    ang: f64,
    spin: f64,
    flip: f64,
    fs: f64,
    ph: f64,
    amp: f64,
    fw: f64,
    x0: f64,
    mode: u8,
    rest: f64,
    fall: f64,
}

struct Ribbon {
    pts: Vec<[f64; 2]>,
    vx: f64,
    vy: f64,
    c: u32,
    ph: f64,
    amp: f64,
    fw: f64,
    mode: u8,
    x0: f64,
    curl: f64,
    fall: f64,
}

#[derive(Clone, Copy)]
struct Knobs {
    paper: usize,
    streamers: usize,
    smoke: usize,
    sparks: usize,
    force: f64,
    spread: f64,
    fall: f64,
    flutter: f64,
}

struct Confetti {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    paper_glow: f64,
    bang_glow: f64,
    bits: Vec<Paper>,
    ribbons: Vec<Ribbon>,
    fired: [bool; 2],
    t: f64,
    k: Knobs,
}

const END: f64 = DUR - 0.05;

// a body thrown from `from` at an angle in `a` and a speed in `v`, replayed (at the ends of both) until the air stalls
// it, then its flutter: up to twice the amplitude and the drift of what is left of its sideways speed, down to the floor
fn thrown(from: [f64; 2], a: [f64; 2], v: [f64; 2], air: [f64; 3], amp: f64) -> Extent {
    let (mut x, mut y) = ([from[0]; 2], [from[1]; 2]);
    let grow = |x: &mut [f64; 2], y: &mut [f64; 2], px: f64, py: f64| {
        *x = [x[0].min(px), x[1].max(px)];
        *y = [y[0].min(py), y[1].max(py)];
    };
    for i in 0..=8 {
        let g = a[0] + (a[1] - a[0]) * i as f64 / 8.0;
        for s in v {
            let (mut px, mut py, mut vx, mut vy) = (from[0], from[1], js::cos(g) * s, js::sin(g) * s);
            for _ in 0..(DUR / SIM_STEP) as usize {
                vx -= vx * air[0] * SIM_STEP;
                vy -= vy * air[0] * SIM_STEP - air[1] * SIM_STEP;
                px += vx * SIM_STEP;
                py += vy * SIM_STEP;
                grow(&mut x, &mut y, px, py);
                if js::hypot(vx, vy) < air[2] {
                    let swing = 2.0 * amp + vx.abs() / FLUTTER_DRAG;
                    grow(&mut x, &mut y, px - swing, py);
                    grow(&mut x, &mut y, px + swing, 0.0);
                    break;
                }
            }
        }
    }
    rect(x, y)
}

// the poppers, each with what its bang throws: the paper and streamers where they fly, the sparks, the smoke, the
// lights and the flash
fn extent(o: &Opts) -> Extent {
    let (force, spread, flutter) = (o.num("force"), o.num("spread"), o.num("flutter"));
    let card = reach(0.0, 0.0, js::hypot(BIT_CARD[0] / 2.0 + 0.2, BIT_CARD[1] / 2.0) + 1.0);
    // the tail trails the head along its path and hangs from it: inside the head's box, bar the curl and the 2nd line
    let tail = reach(0.0, 0.0, WOBBLE + 2.0);
    let (pg, bg) = (o.num("paper_glow"), o.num("bang_glow"));
    let mut e = Extent::ZERO;
    for pp in &POPPERS {
        let (ca, sa) = (js::cos(pp.a), js::sin(pp.a));
        let hw = CONE[1] + CONE[0] * CONE[2] + CONE[3];
        for k in [0.0, KICK] {
            let (tx, ty) = (pp.x - ca * k, pp.y - sa * k);
            let (mx, my) = (tx + ca * CONE[0], ty + sa * CONE[0]);
            let xs = [tx - sa * hw, tx + sa * hw, mx - sa * hw, mx + sa * hw];
            let ys = [ty + ca * hw, ty - ca * hw, my + ca * hw, my - ca * hw];
            let (x0, x1) = (xs.iter().cloned().fold(f64::INFINITY, f64::min), xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            let (y0, y1) = (ys.iter().cloned().fold(f64::INFINITY, f64::min), ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            e = e.union(box_reach(x0, y0, x1, y1));
        }
        let (mx, my) = (pp.x + ca * CONE[0], pp.y + sa * CONE[0]);
        let flash = reach(pp.x + ca * BANG_SPARKLE[0], pp.y + sa * BANG_SPARKLE[0], BANG_SPARKLE[1] + 1.0);
        e = e.union(flash).union(halo_reach(flash, BANG_PX, bg));
        if o.num("smoke") > 0.0 {
            let (vx, vy) = ([ca * 20.0, ca * SMOKE[0]], [sa * 20.0, sa * SMOKE[0]]);
            let f = Fly::over([mx; 2], [my; 2], [vx[0].min(vx[1]) - SMOKE[1], vx[0].max(vx[1]) + SMOKE[1]], [vy[0].min(vy[1]), vy[0].max(vy[1])], SMOKE[2]);
            e = e.union(smoke(&f, SMOKE[3], false));
        }
        if o.num("sparks") > 0.0 {
            let f = Fly::at(mx, my, SPARKS[2]).polar([pp.a - SPARKS[0], pp.a + SPARKS[0]], [SPARKS[3], SPARKS[1]]);
            let sparks = spark(&f, 0.0);
            e = e.union(sparks).union(halo_reach(sparks, BANG_PX, bg));
        }
        let from = [mx, my];
        if o.num("paper") > 0.0 {
            let paper = thrown(from, [pp.a - spread, pp.a + spread], [BIT_SPEED[0] * force, BIT_SPEED[1] * force], BIT_AIR, BIT_AMP * flutter).plus(card);
            e = e.union(paper).union(halo_reach(paper, PAPER_PX, pg));
        }
        if o.num("streamers") > 0.0 {
            e = e.union(thrown(from, [pp.a - RIB_SPREAD, pp.a + RIB_SPREAD], [RIB_SPEED[0] * force, RIB_SPEED[1] * force], RIB_AIR, RIB_AMP * flutter).plus(tail));
        }
    }
    e
}

fn kick(t: f64, pp: &Popper) -> f64 {
    if t < pp.t {
        0.0
    } else {
        3.0 * js::exp(-(t - pp.t) * 14.0)
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![hex("#ffffff"), hex("#fff3a6"), hex("#ffc23d"), hex("#ff8a2a")]),
        ..Default::default()
    });
    ps.glow[P::SPARK as usize] = o.num("bang_glow");
    let k = Knobs {
        paper: o.num("paper") as usize,
        streamers: o.num("streamers") as usize,
        smoke: o.num("smoke") as usize,
        sparks: o.num("sparks") as usize,
        force: o.num("force"),
        spread: o.num("spread"),
        fall: o.num("fall"),
        flutter: o.num("flutter"),
    };
    Box::new(Confetti { c, r, ps, paper_glow: o.num("paper_glow"), bang_glow: o.num("bang_glow"), bits: Vec::new(), ribbons: Vec::new(), fired: [false, false], t: 0.0, k })
}

impl Confetti {
    fn fire(&mut self, pp: &Popper) {
        let k = self.k;
        let (c, r) = (&self.c, &self.r);
        let mx = pp.x + js::cos(pp.a) * CONE[0];
        let my = pp.y + js::sin(pp.a) * CONE[0];
        for _ in 0..k.smoke {
            let vx = js::cos(pp.a) * r.range(20.0, SMOKE[0]) + r.range(-SMOKE[1], SMOKE[1]);
            let vy = js::sin(pp.a) * r.range(20.0, SMOKE[0]);
            let life = r.range(0.6, SMOKE[2]);
            let size = r.range(2.5, SMOKE[3]);
            self.ps.spawn(P::SMOKE, mx, my, vx, vy, life, hex("#5d5660"), size, 0.0, 0);
        }
        for _ in 0..k.sparks {
            let an = pp.a + r.range(-SPARKS[0], SPARKS[0]);
            let sp = r.range(SPARKS[3], SPARKS[1]);
            let life = r.range(0.1, SPARKS[2]);
            self.ps.spawn(P::SPARK, mx, my, js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
        }
        // paper: thrown hard up the cone, the air soon stalls it
        for _ in 0..k.paper {
            let an = pp.a + r.range(-k.spread, k.spread);
            let sp = r.range(BIT_SPEED[0], BIT_SPEED[1]) * k.force;
            self.bits.push(Paper {
                x: mx,
                y: my,
                vx: js::cos(an) * sp,
                vy: js::sin(an) * sp,
                c: r.pick(c),
                w: r.range(2.0, BIT_CARD[0]),
                h: r.range(3.0, BIT_CARD[1]),
                ang: r.range(0.0, TAU),
                spin: r.range(-14.0, 14.0),
                flip: r.range(0.0, TAU),
                fs: r.range(5.0, 13.0),
                ph: r.range(0.0, TAU),
                amp: r.range(5.0, BIT_AMP) * k.flutter,
                fw: r.range(2.0, 3.4),
                x0: 0.0,
                mode: 0,
                rest: 0.0,
                fall: r.range(26.0, 40.0) * k.fall,
            });
        }
        // streamers: a head that flies like the paper, a tail that follows it and curls
        for _ in 0..k.streamers {
            let an = pp.a + r.range(-RIB_SPREAD, RIB_SPREAD);
            let sp = r.range(RIB_SPEED[0], RIB_SPEED[1]) * k.force;
            let n = RIB_LINKS;
            self.ribbons.push(Ribbon {
                pts: vec![[mx, my]; n],
                vx: js::cos(an) * sp,
                vy: js::sin(an) * sp,
                c: r.pick(c),
                ph: r.range(0.0, TAU),
                amp: r.range(6.0, RIB_AMP) * k.flutter,
                fw: r.range(1.5, 2.4),
                mode: 0,
                x0: 0.0,
                curl: r.range(0.7, 1.1),
                fall: r.range(22.0, 32.0) * k.fall,
            });
        }
    }
}

impl Sim for Confetti {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        for (i, pp) in POPPERS.iter().enumerate() {
            if !self.fired[i] && t >= pp.t {
                self.fired[i] = true;
                self.fire(pp);
            }
        }
        let r = &self.r;
        for b in self.bits.iter_mut() {
            if b.mode == 2 {
                b.rest += dt;
                continue;
            }
            b.flip += b.fs * dt;
            if b.mode == 0 {
                // the burst: heavy drag, a little gravity, tumbling fast; once slow it starts to flutter
                b.vx -= b.vx * BIT_AIR[0] * dt;
                b.vy -= b.vy * BIT_AIR[0] * dt - BIT_AIR[1] * dt;
                b.x += b.vx * dt;
                b.y += b.vy * dt;
                b.ang += b.spin * dt;
                if js::hypot(b.vx, b.vy) < BIT_AIR[2] {
                    b.mode = 1;
                    b.x0 = b.x - js::sin(b.ph) * b.amp;
                }
            } else {
                b.ph += b.fw * dt;
                b.x0 += b.vx * dt;
                b.vx -= b.vx * FLUTTER_DRAG * dt;
                b.x = b.x0 + js::sin(b.ph) * b.amp;
                b.y += b.fall * (0.4 + 0.9 * js::cos(b.ph).abs()) * dt;
                b.ang = js::cos(b.ph) * 0.9;
                if b.y >= -1.0 {
                    b.y = -0.5;
                    b.mode = 2;
                    b.ang = r.range(-0.3, 0.3);
                    b.flip = 0.0;
                }
            }
        }
        for rb in self.ribbons.iter_mut() {
            let h = &mut rb.pts[0];
            if rb.mode == 0 {
                rb.vx -= rb.vx * RIB_AIR[0] * dt;
                rb.vy -= rb.vy * RIB_AIR[0] * dt - RIB_AIR[1] * dt;
                h[0] += rb.vx * dt;
                h[1] += rb.vy * dt;
                if js::hypot(rb.vx, rb.vy) < RIB_AIR[2] {
                    rb.mode = 1;
                    rb.x0 = h[0] - js::sin(rb.ph) * rb.amp;
                }
            } else if h[1] < -1.0 {
                rb.ph += rb.fw * dt;
                rb.x0 += rb.vx * dt;
                rb.vx -= rb.vx * FLUTTER_DRAG * dt;
                h[0] = rb.x0 + js::sin(rb.ph) * rb.amp;
                h[1] += rb.fall * (0.5 + 0.7 * js::cos(rb.ph).abs()) * dt;
            }
            // the tail follows the head link by link and hangs a little
            for i in 1..rb.pts.len() {
                let a = rb.pts[i - 1];
                let b = &mut rb.pts[i];
                b[1] = js::min(-0.5, b[1] + 20.0 * dt);
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let hd = js::hypot(dx, dy);
                let d = if hd == 0.0 || hd.is_nan() { 1.0 } else { hd };
                if d > LINK {
                    b[0] = a[0] + (dx / d) * LINK;
                    b[1] = a[1] + (dy / d) * LINK;
                }
            }
        }
        self.ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let fade = 1.0 - seg(t, END - 0.45, END - 0.05);
        for pp in &POPPERS {
            let k = kick(t, pp);
            popper(p, pp.x, pp.y, pp.a, k, c, 1.0 - seg(t, 2.5, 2.9));
            let ft = t - pp.t;
            if ft > 0.0 && ft < 0.12 {
                p.glowing(self.bang_glow, |p| sparkle(p, pp.x + js::cos(pp.a) * BANG_SPARKLE[0], pp.y + js::sin(pp.a) * BANG_SPARKLE[0], BANG_SPARKLE[1] * (1.0 - ft / 0.12), WHITE, c[2], 0.0));
            }
        }
        // streamers: a two-tone ribbon that curls along its length
        for rb in &self.ribbons {
            let pts: Vec<[f64; 2]> = rb
                .pts
                .iter()
                .enumerate()
                .map(|(i, &[x, y])| [x + js::sin(i as f64 * rb.curl + t * 9.0 + rb.ph) * (if i != 0 { WOBBLE } else { 0.0 }), y])
                .collect();
            for i in 1..pts.len() {
                let [x0, y0] = pts[i - 1];
                let [x1, y1] = pts[i];
                let front = js::sin(i as f64 * rb.curl + t * 9.0 + rb.ph) > 0.0;
                p.line(x0, y0, x1, y1, if front { rb.c } else { scale(rb.c, 0.6) }, fade);
                p.line(x0 + 1.0, y0, x1 + 1.0, y1, if front { mix(rb.c, WHITE, 0.35) } else { scale(rb.c, 0.45) }, fade);
            }
        }
        // paper bits: a little card turned by its tilt, its width by its flip; the back side shows darker
        for b in &self.bits {
            if b.y > 1.0 {
                continue;
            }
            let fw = if b.mode == 2 { 1.0 } else { js::cos(b.flip) };
            let w = js::max(0.5, fw.abs() * b.w);
            let ca = js::cos(b.ang);
            let sa = js::sin(b.ang);
            let cc = if fw >= 0.0 { b.c } else { scale(b.c, 0.62) };
            let a = fade;
            if b.mode == 2 {
                p.on(Layer::Back);
                p.dot(b.x, b.y, scale(b.c, 0.8), a);
                p.dot(b.x + 1.0, b.y, scale(b.c, 0.6), a);
                continue;
            }
            p.on(Layer::Base);
            let (bx, by, bh) = (b.x, b.y, b.h);
            // it catches the light as it turns face-on
            let lit = if fw.abs() > 0.97 { self.paper_glow * fade } else { 0.0 };
            p.glowing(lit, |p| p.shade(bx - 4.0, by - 4.0, bx + 4.0, by + 4.0, |x, y, out| {
                let dx = x - bx;
                let dy = y - by;
                let u = dx * ca + dy * sa;
                let v = -dx * sa + dy * ca;
                if u.abs() > w / 2.0 + 0.2 || v.abs() > bh / 2.0 {
                    return 0;
                }
                out.a = a;
                if fw.abs() > 0.92 && v < -bh / 2.0 + 1.0 {
                    WHITE
                } else {
                    cc
                }
            }));
        }
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
