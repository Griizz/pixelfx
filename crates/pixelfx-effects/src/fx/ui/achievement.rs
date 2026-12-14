use super::lib_::{draw_word, panel, skewed, spell, word_reach, PanelCol, PanelOpts, Word, WordItem, WordStyle};
use pixelfx::core::bounds::{box_reach, halo_reach, reach, rect, sweep, trace, twinkle, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Achievement",
        desc: "A toast slides in on speed lines and settles; a gold medal pops onto it in a burst of sparkles, a shine sweeps the whole toast, then it slides away.",
        tags: &["ui", "achievement", "toast", "medal", "reward", "text", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#2a1405", "#5c3008", "#9a5a0e", "#d48e18", "#f5b92c", "#ffde5e", "#fff4bc", "#ffffff"],
            "ribbon": ["#0c1430", "#1f3a7a", "#2f66c4", "#5aa0f0", "#a6d4ff"],
            "title": "ACHIEVEMENT",
            "text": "UNLOCKED",
            "hold": 1.92,
            "bounce": 3,
            "shine": 0.95,
            "burst": 12,
            "twinkle": 0.05,
            "lines": 8,
            "medal_glow": 1,
            "seed": 9
        }"##,
        controls: &[
            Control { key: "hold", label: "Hold time", group: "Timing", help: "Seconds before the toast slides away.", kind: ControlKind::Num { min: 1.2, max: 2.1, step: 0.01 } },
            Control { key: "bounce", label: "Settle bounce", group: "Toast", help: "How far the toast overshoots when it lands.", kind: ControlKind::Num { min: 0.0, max: 8.0, step: 0.5 } },
            Control { key: "lines", label: "Speed lines", group: "Toast", help: "Streaks trailing the toast while it slides.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "shine", label: "Shine time", group: "Timing", help: "When the shine sweeps across the toast.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "burst", label: "Medal sparkles", group: "Medal", help: "Sparkles thrown out when the medal pops on.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "twinkle", label: "Twinkle", group: "Medal", help: "Chance per frame of a glint on the medal.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.01 } },
            Control::glow("medal_glow", "Medal"),
            Control { key: "palette", label: "Gold colours", group: "Colour", help: "Medal and title ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "ribbon", label: "Ribbon colours", group: "Colour", help: "Colours of the medal's ribbon.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 2.4;
const PW: f64 = 130.0;
const PH: f64 = 34.0;
const PX: f64 = -PW / 2.0;
const PY: f64 = -PH / 2.0;
const IN: f64 = 0.2;
const MEDAL: f64 = 0.26;
const MX: f64 = PX + 17.0;
const MY: f64 = 2.0;
// what reaches: the speed lines (y pad, length, start past the plate, start spread, cut x), the words' size and
// rows, the medal (radius, largest size, strap reach), its glow and sparkle, its pop light, its burst stars (ring,
// speed, y squash, size), the twinkles (box, rise, size)
const LINES: [f64; 6] = [3.0, 26.0, 2.0, 6.0, 106.0, 10.0];
const WORD_SIZE: f64 = 2.0;
const MEDAL_R: f64 = 10.0;
const MEDAL_MAX: f64 = 1.5;
// the most pixels that sit within one block of the halo's cells: the medal, a burst star
const MEDAL_PX: f64 = 700.0;
const STAR_PX: f64 = 17.0;
const MEDAL_SPARKLE: [f64; 2] = [-4.0, 4.0];
const BURST: [f64; 5] = [9.0, 40.0, 90.0, 0.6, 1.8];
const TWINKLE: [f64; 5] = [11.0, 9.0, 10.0, 4.0, 1.4];
fn ink() -> PanelCol {
    PanelCol { outline: hex("#0d0a14"), rim: hex("#5a4f74"), top: hex("#2a2338"), body: hex("#211b2d"), low: hex("#15111c") }
}

// the medal: ribbon straps behind it, a scalloped-free gold disc with a lit rim and a raised star
#[allow(clippy::too_many_arguments)]
fn medal(p: &mut Painter, g: &[u32], b: &[u32], x: f64, y: f64, s: f64, white: bool, shine: Option<f64>) {
    let r = MEDAL_R * s;
    for sd in [-1.0, 1.0] {
        // a strap from the medal up to the toast's top edge
        p.poly(
            &[[x + sd * 2.0 * s, y - r + 2.0], [x + sd * 7.0 * s, y - r + 2.0], [x + sd * 9.0 * s, PY + 1.0], [x + sd * 4.0 * s, PY + 1.0]],
            |px: f64, _: f64| if (px - x).abs() < 4.5 * s { b[2] } else { b[3] },
            1.0,
        );
        p.line(x + sd * 2.0 * s, y - r + 2.0, x + sd * 4.0 * s, PY + 1.0, b[0], 1.0);
        p.line(x + sd * 7.0 * s, y - r + 2.0, x + sd * 9.0 * s, PY + 1.0, b[0], 1.0);
    }
    let st = star(x, y + 0.5, 2.8 * s, 6.5 * s, 5.0, -PI / 2.0);
    let in_star = |px: f64, py: f64| {
        let mut inside = false;
        let mut j = st.len() - 1;
        for i in 0..st.len() {
            let [xi, yi] = st[i];
            let [xj, yj] = st[j];
            if (yi > py) != (yj > py) && px < ((xj - xi) * (py - yi)) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
        inside
    };
    p.shade(x - r - 1.0, y - r - 1.0, x + r + 1.0, y + r + 1.0, |px, py, _out| {
        let dx = px - x;
        let dy = py - y;
        let d = js::hypot(dx, dy);
        if d > r {
            return 0;
        }
        if white {
            return if r - d < 1.0 { g[6] } else { WHITE };
        }
        if r - d < 1.0 {
            return g[0];
        }
        let l = -(dx * 0.6 + dy * 0.8) / r;
        if let Some(shine) = shine {
            if (dx - dy * 0.6 - shine).abs() < 1.2 {
                return WHITE;
            }
        }
        if r - d < 2.5 {
            return if l > 0.2 { g[6] } else if l > -0.3 { g[4] } else { g[3] };
        }
        // the raised star: a dark edge, a lit upper-left face, a shaded lower-right one
        if in_star(px, py) {
            return if !in_star(px + 1.0, py) || !in_star(px - 1.0, py) || !in_star(px, py + 1.0) || !in_star(px, py - 1.0) {
                g[2]
            } else if dx + dy < 0.0 {
                g[7]
            } else {
                g[6]
            };
        }
        if l > 0.4 {
            g[5]
        } else if l > -0.2 {
            g[4]
        } else {
            g[3]
        }
    });
}

struct Achievement {
    g: Vec<u32>,
    b: Vec<u32>,
    r: Rng,
    ps: Particles,
    medal_glow: f64,
    title: Word,
    sub: Word,
    t: f64,
    popped: bool,
    out: f64,
    bounce: f64,
    shine: f64,
    burst: usize,
    twinkle: f64,
    lines: usize,
}

const TX: f64 = PX + 34.0;

// the toast over every place it slides to; the words by their text; the medal at its largest with its glow, sparkle
// and strap; the speed lines out to the cut; the burst and twinkles of the medal and its light
fn extent(o: &Opts) -> Extent {
    let (x, _) = trace(DUR, |t| [x_at(t, o.num("hold"), o.num("bounce")), 0.0]);
    let words = spell(&o.text("title"), "mini").w.max(spell(&o.text("text"), "mini").w);
    let rows = spell(&o.text("title"), "mini").h;
    let r = MEDAL_R * MEDAL_MAX;
    let medal = box_reach(-r - 1.0, -r - 1.0, r + 1.0, r + 1.0).union(sweep(reach(0.0, 0.0, MEDAL_SPARKLE[1] + 1.0), [MEDAL_SPARKLE[0]; 2], [MEDAL_SPARKLE[0]; 2]));
    let plate = rect([PX, PX + PW], [PY, PY + PH]).union(word_reach([TX, TX + words * WORD_SIZE], [PY + 5.0, PY + 19.0 + rows * WORD_SIZE], 1.0, 0.0)).union(sweep(medal, [MX; 2], [MY; 2])).union(rect([MX - 9.0 * MEDAL_MAX - 1.0, MX + 9.0 * MEDAL_MAX + 1.0], [PY, MY]));
    let mg = o.num("medal_glow");
    let mut e = sweep(plate, x, [0.0; 2]).union(halo_reach(sweep(sweep(medal, [MX; 2], [MY; 2]), x, [0.0; 2]), MEDAL_PX, mg));
    if o.num("lines") > 0.0 {
        e = e.union(rect([x[0] + PW / 2.0 + LINES[2], LINES[4]], [PY + LINES[0], PY + PH - LINES[0]]).grow(1.0));
    }
    if o.num("burst") > 0.0 {
        let f = Fly::at(MX, MY, 0.45).x(-BURST[0], BURST[0]).y(-BURST[0], BURST[0]);
        let stars = skewed(f, [0.0, TAU], [BURST[1], BURST[2]], 1.0, BURST[3], 0.0, |f| twinkle(f, BURST[4]));
        e = e.union(stars).union(halo_reach(stars, STAR_PX, mg));
    }
    if o.num("twinkle") > 0.0 {
        let twinkles = twinkle(&Fly::over([MX - TWINKLE[0], MX + TWINKLE[0]], [MY - TWINKLE[0], MY + TWINKLE[1]], [0.0; 2], [-TWINKLE[2], -TWINKLE[3]], 0.5), TWINKLE[4]);
        e = e.union(twinkles).union(halo_reach(twinkles, STAR_PX, mg));
    }
    e
}
const END: f64 = DUR - 0.05;

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let g = fit(&o.ramp("palette"), 8);
    let b = fit(&o.ramp("ribbon"), 5);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![g[7], g[6], g[5], g[3]]), ..Default::default() });
    ps.glow[P::STAR as usize] = o.num("medal_glow");
    let title = spell(&o.text("title"), "mini");
    let sub = spell(&o.text("text"), "mini");
    Box::new(Achievement { g, b, r, ps, medal_glow: o.num("medal_glow"), title, sub, t: 0.0, popped: false, out: o.num("hold"), bounce: o.num("bounce"), shine: o.num("shine"), burst: o.num("burst") as usize, twinkle: o.num("twinkle"), lines: o.num("lines") as usize })
}

// the toast slides in from the right, overshoots and settles; at the end it eases back and slides off
fn x_at(t: f64, out: f64, bounce: f64) -> f64 {
    if t < IN {
        30.0 * js::pow(1.0 - t / IN, 3.0)
    } else if t < out {
        -bounce * js::exp(-(t - IN) * 12.0) * js::sin((t - IN) * 30.0)
    } else if seg(t, out, out + 0.06) < 1.0 {
        -3.0 * seg(t, out, out + 0.06)
    } else {
        -3.0 + 33.0 * ease::in_quad(seg(t, out + 0.06, out + 0.24))
    }
}

fn items(w: &Word, x: f64, y: f64, a: f64) -> Vec<WordItem> {
    w.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: TX + x + l.x * 2.0, y, sx: 2.0, sy: 2.0, a, flash: 0.0, slant: 0.0 })).collect()
}

impl Sim for Achievement {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (g, r) = (&self.g, &self.r);
        self.t += dt;
        let t = self.t;
        if !self.popped && t >= MEDAL + 0.06 {
            self.popped = true;
            for i in 0..self.burst {
                let an = (i as f64 / self.burst as f64) * TAU + r.range(-0.2, 0.2);
                let sp = r.range(BURST[1], BURST[2]);
                let life = r.range(0.25, 0.45);
                let col = r.pick(&[g[7], g[6], g[5]]);
                let size = if i % 3 != 0 { 0.6 } else { r.range(1.2, 1.8) };
                self.ps.spawn(P::STAR, MX + js::cos(an) * BURST[0], MY + js::sin(an) * BURST[0], js::cos(an) * sp, js::sin(an) * sp * BURST[3], life, col, size, 0.0, 0);
            }
        }
        if t > 0.5 && t < self.out && r.chance(self.twinkle) {
            let x = MX + r.range(-TWINKLE[0], TWINKLE[0]);
            let y = MY + r.range(-TWINKLE[0], TWINKLE[1]);
            let vy = -r.range(TWINKLE[3], TWINKLE[2]);
            let life = js::min(r.range(0.3, 0.5), END - t);
            let size = if r.chance(0.3) { 1.4 } else { 0.6 };
            self.ps.spawn(P::STAR, x, y, 0.0, vy, life, g[6], size, 0.0, 0);
        }
        self.ps.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (g, b, t) = (&self.g, &self.b, self.t);
        let x = x_at(t, self.out, self.bounce);
        let out = t > self.out + 0.06;
        let a = if t < 0.05 { 0.5 } else if out { 1.0 - seg(t, self.out + 0.12, self.out + 0.24) } else { 1.0 };
        if a <= 0.0 {
            return;
        }
        // speed lines trail it while it moves
        let moving = t < IN * 0.8 || out;
        if moving {
            for i in 0..self.lines {
                let fr = (t * 30.0).floor();
                let y = PY + LINES[0] + rand!(fr, i, 1) * (PH - 2.0 * LINES[0]);
                let l = LINES[5] + rand!(fr, i, 2) * LINES[1];
                let x0 = x + PW / 2.0 + LINES[2] + rand!(i, 3) * LINES[3];
                p.line(x0, y, js::min(LINES[4], x0 + l), y, |u: f64| if u < 0.3 { WHITE } else if u < 0.6 { g[6] } else { g[4] }, |u: f64| a * (1.1 - u));
            }
        }
        // the plate and its gold edge; a shine sweeps the whole toast
        let sh = seg(t, self.shine, self.shine + 0.36);
        let shine = if sh > 0.0 && sh < 1.0 { Some(PX - 12.0 + (PW + 30.0) * ease::in_out_sine(sh)) } else { None };
        let ink = ink();
        panel(p, PX + x, PY, PW, PH, ink, PanelOpts { r: 4.0, a, shine: shine.map(|s| s + x) });
        p.line(PX + x + 4.0, PY + 1.0, PX + x + PW - 5.0, PY + 1.0, g[4], a);
        p.px(PX + x + 3.0, PY + 1.0, g[2]);
        // the words: a gold title, a white line under it
        let ti = items(&self.title, x, PY + 5.0, a);
        draw_word(
            p,
            &ti,
            &WordStyle {
                fill: vec![g[4], g[5], g[6]],
                edge: Some(g[7]),
                under: Some(g[3]),
                outline: ink.outline,
                shadow: 0,
                shine: shine.map(|s| s + x),
                shine_y: Some(PY),
                glint: Some(g[7]),
                ..WordStyle::default()
            },
        );
        let si = items(&self.sub, x, PY + 19.0, a);
        draw_word(
            p,
            &si,
            &WordStyle {
                fill: vec![hex("#9a94b0"), hex("#d8d4e6"), WHITE],
                edge: Some(WHITE),
                under: Some(hex("#6e6886")),
                outline: ink.outline,
                shadow: 0,
                shine: shine.map(|s| s + x),
                shine_y: Some(PY),
                ..WordStyle::default()
            },
        );
        // the medal pops onto it: big and white for a frame, then springs to size
        let mk = t - MEDAL;
        if mk > 0.0 {
            let s = if mk < 0.035 { 1.5 } else { 1.0 + 0.35 * js::exp(-mk * 16.0) * js::cos(mk * 28.0) };
            // the pop adds light for a moment
            let pop = if mk < 0.15 { 1.0 + (1.0 - mk / 0.15) } else { 1.0 };
            p.glowing(self.medal_glow * a * pop, |p| medal(p, g, b, MX + x, MY, s, mk < 0.07, shine.map(|s| s - MX + 4.0)));
            let gg = ((t - 1.5) % 0.9) / 0.9;
            if t > 1.5 && gg < 0.25 {
                p.glowing(self.medal_glow * a, |p| sparkle(p, MX + x + MEDAL_SPARKLE[0], MY + MEDAL_SPARKLE[0], MEDAL_SPARKLE[1] * js::sin((gg / 0.25) * PI), g[7], g[6], 0.0));
            }
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
    }
}
