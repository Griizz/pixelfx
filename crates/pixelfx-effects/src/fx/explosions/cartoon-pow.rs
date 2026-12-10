use super::lib_::cull;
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
        size: SIZE,
        origin: ORIGIN,
        duration: 1.05,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#1a0e14", "#6e1a12", "#c8361a", "#f47a24", "#ffc23c", "#fff07a", "#ffffff"], "text": "POW!", "star": 1, "points": 14, "shake": 2.2, "lines": 16, "sparks": 22, "stars": 14, "seed": 5 }"##,
        controls: &[
            Control { key: "star", label: "Star size", group: "Burst", help: "Size of the jagged burst star.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control { key: "points", label: "Star points", group: "Burst", help: "Spikes around the star, long and short in turn.", kind: ControlKind::Count { min: 5, max: 24 } },
            Control { key: "shake", label: "Shake", group: "Burst", help: "How hard the hit shakes the star and letters.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control { key: "lines", label: "Action lines", group: "Lines", help: "Speed lines flying out of the star.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control { key: "sparks", label: "Impact sparks", group: "Sparks", help: "Sparks thrown out by the slam.", kind: ControlKind::Count { min: 1, max: 60 } },
            Control { key: "stars", label: "Scatter stars", group: "Sparks", help: "Little stars it snaps away into.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Ink, red, orange, yellow and white, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const IN: f64 = 0.05;
const GO: f64 = 0.66;
const END: f64 = 0.8;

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
    spikes: Vec<Spike>,
    lines: Vec<Line>,
    t: f64,
    popped: bool,
    burst: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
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
            let rr = r.range(0.92, 1.08);
            let l = r.range(10.0, 17.0);
            let t0 = r.range(0.0, 0.06);
            Line { a, r: rr, l, t0 }
        })
        .collect();
    Box::new(Pow { c, r, ps, spikes, lines, t: 0.0, popped: false, burst: false })
}

impl Sim for Pow {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let (r, c, t) = (&self.r, &self.c, self.t);
        if !self.burst && t >= IN {
            self.burst = true;
            for _ in 0..o.num("sparks") as i64 {
                let a = r.range(0.0, TAU);
                let sp = r.range(180.0, 360.0);
                let life = r.range(0.12, 0.3);
                self.ps.spawn(P::SPARK, js::cos(a) * 14.0, js::sin(a) * 10.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // it snaps away into a scatter of little stars
        if !self.popped && t >= GO {
            self.popped = true;
            for _ in 0..o.num("stars") as i64 {
                let a = r.range(0.0, TAU);
                let sp = r.range(60.0, 150.0);
                let life = r.range(0.25, 0.42);
                let col = r.pick(&[c[6], c[5], c[4]]);
                let sz = r.range(1.2, 2.4);
                self.ps.spawn(P::STAR, js::cos(a) * 26.0, js::sin(a) * 18.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
            }
        }
        self.ps.update(dt);
        cull(&mut self.ps, -ORIGIN[0] + 3.0, -ORIGIN[1] + 3.0, SIZE[0] - ORIGIN[0] - 3.0, SIZE[1] - ORIGIN[1] - 3.0);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let ink = c[0];
        let k = clamp01(t / IN);
        // the slam: it punches in past full size, shudders and settles; then it squeezes and snaps away
        let s = if t < IN {
            0.25 + 0.95 * ease::out_cubic(k)
        } else if t < GO {
            1.0 + 0.18 * js::exp(-(t - IN) * 18.0) * js::cos((t - IN) * 40.0)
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
            let outer = 50.0 * o.num("star") * s;
            let rot = -0.1 + if t > GO { (t - GO) * 3.0 } else { 0.0 };
            let m = self.spikes.len();
            let rad: Vec<f64> = self.spikes.iter().enumerate().map(|(i, q)| q.r * (1.0 + (rand!(i, boil, 7) - 0.5) * 0.08)).collect();
            let mf = m as f64;
            p.shade(sx - outer - 4.0, sy - outer - 4.0, sx + outer + 4.0, sy + outer + 4.0, |x, y, _| {
                let dx = x - sx;
                let dy = (y - sy) / 0.82;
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
            p.glow(sx, sy, outer * 1.3, c[5], 0.3 * js::min(1.0, s));
        }
        // action lines flying out, and a ring of impact
        for q in &self.lines {
            let u = (t - IN - q.t0) / 0.32;
            if u <= 0.0 || u >= 1.0 {
                continue;
            }
            let r0 = (46.0 + 22.0 * ease::out_cubic(u)) * q.r;
            let l = q.l * 0.7 * (1.0 - u);
            let ca = js::cos(q.a);
            let sa = js::sin(q.a) * 0.82;
            p.line(ca * r0, sa * r0, ca * (r0 + l), sa * (r0 + l), |v: f64| if v < 0.5 { WHITE } else { c[5] }, 1.0);
        }
        let ru = (t - IN) / 0.24;
        if ru > 0.0 && ru < 1.0 {
            p.ring(0.0, 0.0, 30.0 + 34.0 * ease::out_cubic(ru), js::max(1.0, 2.5 * (1.0 - ru)), if ru < 0.4 { WHITE } else { c[5] }, 1.1 - ru);
        }
        // the word: letters dropping in one after another, inked, with a deep red extrusion, then a squash as it goes
        let word = match o.get("text") {
            None | Some(js::Json::Null) => "POW!".to_string(),
            Some(v) => js_string(v),
        };
        let scale = 3.0;
        let chars: Vec<String> = word.chars().map(|ch| ch.to_string()).collect();
        let widths: Vec<f64> = chars.iter().map(|ch| p.measure(ch, &TextOpts { font: "big", scale, ..TextOpts::default() })[0]).collect();
        let mut x = -(widths.iter().fold(-scale, |a, w| a + w + scale)) / 2.0;
        for (i, ch) in chars.iter().enumerate() {
            let fi = i as f64;
            let u = (t - IN - 0.04 - fi * 0.05) / 0.12;
            let away = clamp01((t - GO) / (END - GO - 0.04));
            if u > 0.0 && away < 1.0 {
                let drop = (1.0 - ease::out_back_s(clamp01(u), 2.4)) * -14.0;
                let y = js::round(-11.0 + drop - fi * 1.5 + sy + away * 6.0);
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
        self.ps.draw(p, None);
        if t > IN && t < IN + 0.12 {
            sparkle(p, sx + 34.0, sy - 22.0, 6.0 * (1.0 - (t - IN) / 0.12), c[6], c[5], 0.6);
        }
    }
}
