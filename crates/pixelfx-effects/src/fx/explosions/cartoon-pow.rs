use super::lib_::{cull, Pen, Roll, SPARK_R};
use pixelfx::core::bounds::{self, box_reach, halo_reach, reach, sweep, Fly};
use pixelfx::core::fx::js_string;
use pixelfx::core::js;
use pixelfx::core::*;

const SIZE: [f64; 2] = [184.0, 144.0];
const ORIGIN: [f64; 2] = [92.0, 72.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Cartoon POW",
        desc: "A comic-book hit: a jagged two-tone burst star slams in with a shake and boiling edges, POW! drops in letter by letter, action lines fly, then it all snaps away.",
        tags: &["cartoon", "comic", "pow", "hit", "impact", "text", "one-shot"],
        canvas: reach!(extent),
        duration: 1.05,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#1a0e14", "#6e1a12", "#c8361a", "#f47a24", "#ffc23c", "#fff07a", "#ffffff"], "text": "POW!", "star": 1, "points": 14, "shake": 2.2, "lines": 16, "sparks": 22, "stars": 14, "burst_glow": 1, "sparks_glow": 1, "seed": 5 }"##,
        controls: &[
            Control { key: "star", label: "Star size", group: "Burst", help: "Size of the jagged burst star.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control { key: "points", label: "Star points", group: "Burst", help: "Spikes around the star, long and short in turn.", kind: ControlKind::Count { min: 5, max: 24 } },
            Control { key: "shake", label: "Shake", group: "Burst", help: "How hard the hit shakes the star and letters.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control::glow("burst_glow", "Burst"),
            Control { key: "lines", label: "Action lines", group: "Lines", help: "Speed lines flying out of the star.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control { key: "sparks", label: "Impact sparks", group: "Sparks", help: "Sparks thrown out by the slam.", kind: ControlKind::Count { min: 1, max: 60 } },
            Control { key: "stars", label: "Scatter stars", group: "Sparks", help: "Little stars it snaps away into.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "palette", label: "Colours", group: "Colour", help: "Ink, red, orange, yellow and white, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const IN: f64 = 0.05;
const GO: f64 = 0.66;
const END: f64 = 0.8;
const X0: f64 = -ORIGIN[0] + 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

// what reaches, as drawn and rolled: the slammed star (a radius, its overshoot, a shade box and a glow), the action
// lines and the ring, the sparks and little stars, the word, and the sparkle
const SLAM: [f64; 2] = [0.25, 0.95];
const OVERSHOOT: f64 = 0.18;
const STAR_R: f64 = 50.0;
const STAR_PAD: f64 = 4.0;
const SQUASH: f64 = 0.82;
const LINE_R: [f64; 2] = [0.92, 1.08];
const LINE_L: [f64; 2] = [10.0, 17.0];
const LINE_AT: [f64; 2] = [46.0, 22.0];
const LINE_SHRINK: f64 = 0.7;
const RING: [f64; 3] = [30.0, 34.0, 2.5];
const SPARK_AT: [f64; 2] = [14.0, 10.0];
const SPARK_SP: [f64; 2] = [180.0, 360.0];
const SPARK_LIFE: [f64; 2] = [0.12, 0.3];
const STAR_AT: [f64; 2] = [26.0, 18.0];
const STAR_SP: [f64; 2] = [60.0, 150.0];
const STAR_LIFE: [f64; 2] = [0.25, 0.42];
const STAR_SIZE: [f64; 2] = [1.2, 2.4];
const SCALE: f64 = 3.0;
const WORD_Y: f64 = -11.0;
const WORD_DROP: f64 = -14.0;
const WORD_BACK: f64 = 2.4;
const WORD_STEP: f64 = 1.5;
const WORD_AWAY: f64 = 6.0;
const WORD_EDGE: [f64; 2] = [2.0, 5.0];
const SPARKLE: [f64; 3] = [34.0, -22.0, 6.0];

fn word(o: &Opts) -> String {
    match o.get("text") {
        None | Some(js::Json::Null) => "POW!".to_string(),
        Some(v) => js_string(v),
    }
}

fn extent(o: &Opts) -> Extent {
    let pen = Pen::cull(X0, Y0, X1, Y1);
    // the star at its largest, shaken: its shade box and glow
    let shake = js::round(o.num("shake"));
    let outer = STAR_R * o.num("star") * js::max(SLAM[0] + SLAM[1], 1.0 + OVERSHOOT);
    let pad = outer + STAR_PAD;
    let jolt = |e: Extent| sweep(e, [-shake, shake], [-shake, shake]);
    let (bg, sg) = (o.num("burst_glow"), o.num("sparks_glow"));
    let star = box_reach(-pad, -pad, pad, pad);
    let mut e = jolt(star).union(jolt(halo_reach(star, 2000.0, bg)));
    // action lines out of the star, flattened like it, and the ring of impact
    if o.num("lines") > 0.0 {
        let out = (LINE_AT[0] + LINE_AT[1]) * LINE_R[1] + LINE_L[1] * LINE_SHRINK + 1.0;
        e = e.union(Extent::new(out, out * SQUASH, out, out * SQUASH));
    }
    e = e.union(reach(0.0, 0.0, RING[0] + RING[1] + RING[2]));
    // sparks from the slam and the stars it snaps into
    let sparks = Fly::at(0.0, 0.0, SPARK_LIFE[1]).x(-SPARK_AT[0], SPARK_AT[0]).y(-SPARK_AT[1], SPARK_AT[1]).polar([0.0, TAU], SPARK_SP);
    let sparks = pen.clip(bounds::spark(&sparks, 0.0), SPARK_R);
    e = e.union(sparks).union(halo_reach(sparks, 3.0, sg));
    if o.num("stars") > 0.0 {
        let stars = Fly::at(0.0, 0.0, STAR_LIFE[1]).x(-STAR_AT[0], STAR_AT[0]).y(-STAR_AT[1], STAR_AT[1]).polar([0.0, TAU], STAR_SP);
        let over = 4.0 + 2.0 * js::round(STAR_SIZE[1]) + 0.5;
        let stars = pen.clip(bounds::twinkle(&stars, STAR_SIZE[1]), over);
        e = e.union(stars).union(halo_reach(stars, 3.0, sg));
    }
    let sparkle = reach(SPARKLE[0], SPARKLE[1], SPARKLE[2] + 1.0);
    e = e.union(jolt(sparkle)).union(jolt(halo_reach(sparkle, 30.0, bg)));
    // the word: letters dropping in (a step down each, overshooting as they land) and shaking, with an ink edge
    // 2 px to the left and an extrusion 5 px to the right and down
    let word = word(o);
    let font_h = font("big").h as f64;
    let n = word.chars().count() as f64;
    let wide: f64 = word.chars().map(|ch| text_width(&ch.to_string(), "big") * SCALE).sum::<f64>() + SCALE * (n - 1.0);
    let (mut up, mut down) = (0.0, 0.0);
    for i in 0..=256 {
        let drop = (1.0 - ease::out_back_s(i as f64 / 256.0, WORD_BACK)) * WORD_DROP;
        up = js::max(up, -(WORD_Y + drop - (n - 1.0) * WORD_STEP) + WORD_EDGE[0] + 1.0);
        down = js::max(down, WORD_Y + drop + WORD_AWAY + font_h * SCALE + WORD_EDGE[1] + 1.0);
    }
    let half = wide / 2.0 + 1.0;
    e = e.union(jolt(Extent::new(half + WORD_EDGE[0], up, half + WORD_EDGE[1], down)));
    e
}

struct Spike {
    r: f64,
}
struct Line {
    a: f64,
    r: f64,
    l: f64,
    t0: f64,
}

struct Pow {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    burst_glow: f64,
    spikes: Vec<Spike>,
    lines: Vec<Line>,
    t: f64,
    popped: bool,
    burst: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    ps.glow[P::STAR as usize] = o.num("sparks_glow");
    // the star's spikes: long and short in turn, each its own length, boiling a little every few frames
    let spikes = (0..o.num("points") as usize * 2)
        .map(|i| {
            let rr = if i % 2 != 0 { r.range(0.5, 0.6) } else { r.range(0.85, 1.05) };
            let _j = r.next() * 100.0;
            Spike { r: rr }
        })
        .collect();
    let n_lines = o.num("lines") as i64;
    let lines = (0..n_lines)
        .map(|i| {
            let a = ((i as f64 + r.range(0.2, 0.8)) / n_lines as f64) * TAU;
            let rr = r.roll(LINE_R);
            let l = r.roll(LINE_L);
            let t0 = r.range(0.0, 0.06);
            Line { a, r: rr, l, t0 }
        })
        .collect();
    Box::new(Pow { c, r, ps, burst_glow: o.num("burst_glow"), spikes, lines, t: 0.0, popped: false, burst: false })
}

impl Sim for Pow {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let (r, c, t) = (&self.r, &self.c, self.t);
        if !self.burst && t >= IN {
            self.burst = true;
            for _ in 0..o.num("sparks") as i64 {
                let a = r.range(0.0, TAU);
                let sp = r.roll(SPARK_SP);
                let life = r.roll(SPARK_LIFE);
                self.ps.spawn(P::SPARK, js::cos(a) * SPARK_AT[0], js::sin(a) * SPARK_AT[1], js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // it snaps away into a scatter of little stars
        if !self.popped && t >= GO {
            self.popped = true;
            for _ in 0..o.num("stars") as i64 {
                let a = r.range(0.0, TAU);
                let sp = r.roll(STAR_SP);
                let life = r.roll(STAR_LIFE);
                let col = r.pick(&[c[6], c[5], c[4]]);
                let sz = r.roll(STAR_SIZE);
                self.ps.spawn(P::STAR, js::cos(a) * STAR_AT[0], js::sin(a) * STAR_AT[1], js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
            }
        }
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let ink = c[0];
        let k = clamp01(t / IN);
        // the slam: it punches in past full size, shudders and settles; then it squeezes and snaps away
        let s = if t < IN {
            SLAM[0] + SLAM[1] * ease::out_cubic(k)
        } else if t < GO {
            1.0 + OVERSHOOT * js::exp(-(t - IN) * 18.0) * js::cos((t - IN) * 40.0)
        } else {
            1.0 - ease::in_back_s(clamp01((t - GO) / (END - GO)), 2.0)
        };
        let shake = if t < 0.3 { (1.0 - t / 0.3) * o.num("shake") } else { 0.0 };
        let sx = js::round(js::sin(t * 97.0) * shake);
        let sy = js::round(js::cos(t * 83.0) * shake);
        if s > 0.02 {
            // the burst star, in one pass: an inked edge, a yellow body with halftone dots on its shaded side,
            // an inked orange heart and a yellow core
            let boil = (t * 12.0).floor();
            let outer = STAR_R * o.num("star") * s;
            let rot = -0.1 + if t > GO { (t - GO) * 3.0 } else { 0.0 };
            let m = self.spikes.len();
            let rad: Vec<f64> = self.spikes.iter().enumerate().map(|(i, q)| q.r * (1.0 + (rand!(i, boil, 7) - 0.5) * 0.08)).collect();
            let mf = m as f64;
            p.glowing(self.burst_glow * js::min(1.0, s), |p| {
            p.shade(sx - outer - STAR_PAD, sy - outer - STAR_PAD, sx + outer + STAR_PAD, sy + outer + STAR_PAD, |x, y, _| {
                let dx = x - sx;
                let dy = (y - sy) / SQUASH;
                let d = js::hypot(dx, dy);
                let u = ((((js::atan2(dy, dx) - rot) / TAU) % 1.0 + 1.0) % 1.0) * mf;
                let i = u.floor() % mf;
                let f = u - u.floor();
                let iu = i as usize;
                let r = rad[iu] + (rad[(iu + 1) % m] - rad[iu]) * f;
                let e = d / r;
                if e > outer + 2.5 {
                    return 0;
                }
                if e > outer {
                    return ink;
                }
                if e > outer * 0.66 + 2.0 {
                    return if dx * 0.6 + dy * 0.8 > outer * 0.25 && (x.floor() + y.floor() * 2.0) % 4.0 == 0.0 && y.floor() % 2.0 == 0.0 { c[4] } else { c[5] };
                }
                if e > outer * 0.66 {
                    return ink;
                }
                if e > outer * 0.44 { c[3] } else { c[4] }
            });
            });
        }
        // action lines flying out, and a ring of impact
        for q in &self.lines {
            let u = (t - IN - q.t0) / 0.32;
            if u <= 0.0 || u >= 1.0 {
                continue;
            }
            let r0 = (LINE_AT[0] + LINE_AT[1] * ease::out_cubic(u)) * q.r;
            let l = q.l * LINE_SHRINK * (1.0 - u);
            let ca = js::cos(q.a);
            let sa = js::sin(q.a) * SQUASH;
            p.line(ca * r0, sa * r0, ca * (r0 + l), sa * (r0 + l), |v: f64| if v < 0.5 { WHITE } else { c[5] }, 1.0);
        }
        let ru = (t - IN) / 0.24;
        if ru > 0.0 && ru < 1.0 {
            p.ring(0.0, 0.0, RING[0] + RING[1] * ease::out_cubic(ru), js::max(1.0, RING[2] * (1.0 - ru)), if ru < 0.4 { WHITE } else { c[5] }, 1.1 - ru);
        }
        // the word: letters dropping in one after another, inked, with a deep red extrusion, then a squash as it goes
        let word = word(o);
        let scale = SCALE;
        let chars: Vec<String> = word.chars().map(|ch| ch.to_string()).collect();
        let widths: Vec<f64> = chars.iter().map(|ch| p.measure(ch, &TextOpts { font: "big", scale, ..TextOpts::default() })[0]).collect();
        let mut x = -(widths.iter().fold(-scale, |a, w| a + w + scale)) / 2.0;
        for (i, ch) in chars.iter().enumerate() {
            let fi = i as f64;
            let u = (t - IN - 0.04 - fi * 0.05) / 0.12;
            let away = clamp01((t - GO) / (END - GO - 0.04));
            if u > 0.0 && away < 1.0 {
                let drop = (1.0 - ease::out_back_s(clamp01(u), WORD_BACK)) * WORD_DROP;
                let y = js::round(WORD_Y + drop - fi * WORD_STEP + sy + away * WORD_AWAY);
                let lx = js::round(x + sx);
                let a = 1.0 - away;
                // a thick ink edge, a deep red extrusion, a white face going warm toward its foot
                let mut d = 4.0;
                while d >= 1.0 {
                    p.text(ch, lx + d, y + d, if d >= 3.0 { ink } else { c[1] }, &TextOpts { font: "big", scale, a, outline: if d == 4.0 { Some(ink) } else { None }, ..TextOpts::default() });
                    d -= 1.0;
                }
                for [ox, oy] in [[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0], [-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
                    p.text(ch, lx + ox, y + oy, ink, &TextOpts { font: "big", scale, a, ..TextOpts::default() });
                }
                p.text(ch, lx, y, |_gx: f64, gy: f64| if gy < 4.0 { c[6] } else if gy < 6.0 { c[5] } else { c[4] }, &TextOpts { font: "big", scale, a, ..TextOpts::default() });
            }
            x += widths[i] + scale;
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
        if t > IN && t < IN + 0.12 {
            p.glowing(self.burst_glow, |p| sparkle(p, sx + SPARKLE[0], sy + SPARKLE[1], SPARKLE[2] * (1.0 - (t - IN) / 0.12), c[6], c[5], 0.0));
        }
    }
}
