use super::lib_::{draw_word, spell, Word, WordItem, WordStyle};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Damage number",
        desc: "A red -27 punches out of a hit spark, white for a frame, arcs up, lands with a squash and a little hop, then fades as it lifts away.",
        tags: &["ui", "damage", "number", "combat", "text", "hit", "one-shot"],
        size: [76.0, 68.0],
        origin: [30.0, 52.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#1a0508", "#4a0b12", "#8c1420", "#d42a2e", "#ff5a4a", "#ff9a86", "#ffd8cc", "#ffffff"],
            "text": "-27",
            "toss": 175,
            "drift": 34,
            "bounce": 0.36,
            "hold": 0.84,
            "spikes": 9,
            "sparks": 9,
            "seed": 2
        }"##,
        controls: &[
            Control { key: "toss", label: "Toss speed", group: "Number", help: "How hard the number is thrown up.", kind: ControlKind::Num { min: 100.0, max: 220.0, step: 5.0 } },
            Control { key: "drift", label: "Sideways drift", group: "Number", help: "How fast it drifts to the side.", kind: ControlKind::Num { min: 0.0, max: 45.0, step: 1.0 } },
            Control { key: "bounce", label: "Bounciness", group: "Number", help: "How much of its speed it keeps on the hop.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "hold", label: "Hold time", group: "Timing", help: "Seconds before it starts to fade.", kind: ControlKind::Num { min: 0.5, max: 0.84, step: 0.02 } },
            Control { key: "spikes", label: "Hit spikes", group: "Hit", help: "Spikes of the hit star.", kind: ControlKind::Count { min: 3, max: 14 } },
            Control { key: "sparks", label: "Hit sparks", group: "Hit", help: "Sparks thrown out by the hit.", kind: ControlKind::Count { min: 1, max: 24 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Number and spark ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 1.05;
const LAND: f64 = -8.0;

// the number is a little body: thrown up and out, it lands, hops once and settles
struct Body {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    sq: f64,
    hops: u32,
}

struct DamageNumber {
    c: Vec<u32>,
    r: Rng,
    word: Word,
    ps: Particles,
    lights: Lights,
    n: Body,
    spikes: Vec<[f64; 2]>,
    t: f64,
    hit: bool,
    hold: f64,
    bounce: f64,
    sparks: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let word = spell(&o.text("text"), "big");
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[4], c[2]]), ..Default::default() });
    let lights = Lights::new();
    let n = Body { x: 0.0, y: LAND, vx: o.num("drift"), vy: -o.num("toss"), sq: 0.0, hops: 0 };
    let ns = o.num("spikes") as usize;
    let spikes = (0..ns).map(|i| [(i as f64 / ns as f64) * TAU + r.range(-0.2, 0.2), r.range(8.0, 14.0)]).collect();
    Box::new(DamageNumber { c, r, word, ps, lights, n, spikes, t: 0.0, hit: false, hold: o.num("hold"), bounce: o.num("bounce"), sparks: o.num("sparks") as usize })
}

impl Sim for DamageNumber {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        if !self.hit {
            self.hit = true;
            self.lights.add(0.0, -4.0, 30.0, c[5], 0.7, 0.25);
            self.lights.add(0.0, -4.0, 14.0, WHITE, 0.6, 0.08);
            for i in 0..self.sparks {
                let an = r.range(-PI * 0.95, -0.05) + (if i % 2 != 0 { PI * 0.08 } else { 0.0 });
                let sp = r.range(90.0, 200.0);
                let life = r.range(0.1, 0.25);
                self.ps.spawn(P::SPARK, 0.0, -4.0, js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        let n = &mut self.n;
        if n.hops < 2 {
            n.vy += 900.0 * dt;
            n.vx -= n.vx * 2.0 * dt;
            n.x += n.vx * dt;
            n.y += n.vy * dt;
            if n.y >= LAND && n.vy > 0.0 {
                n.y = LAND;
                n.sq = 1.0;
                n.hops += 1;
                n.vy = if n.hops < 2 { -n.vy * self.bounce } else { 0.0 };
                if n.hops == 1 {
                    for s in [-1.0, 1.0] {
                        let y = LAND + r.range(-2.0, 1.0);
                        let vx = s * r.range(15.0, 35.0);
                        let vy = -r.range(5.0, 20.0);
                        let life = r.range(0.2, 0.35);
                        let size = r.range(0.5, 1.2);
                        self.ps.spawn(P::STAR, n.x + s * 14.0, y, vx, vy, life, c[6], size, 0.0, 0);
                    }
                }
            }
        }
        n.sq = js::max(0.0, n.sq - dt / 0.09);
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, n) = (&self.c, self.t, &self.n);
        // the hit: two frames of a spiky white-hot star, then a glint and a ring where the blow landed
        if t < 0.07 {
            let big = t < 0.035;
            for (i, &[an, l0]) in self.spikes.iter().enumerate() {
                let l = l0 * (if big { 1.0 } else { 1.3 });
                let ca = js::cos(an);
                let sa = js::sin(an);
                if big {
                    // a fat spike: a red rim either side of a white-hot core that narrows to the tip
                    p.line(-sa, -4.0 + ca, ca * l * 0.7 - sa, -4.0 + sa * l * 0.7 + ca, c[4], 1.0);
                    p.line(sa, -4.0 - ca, ca * l * 0.7 + sa, -4.0 + sa * l * 0.7 - ca, c[4], 1.0);
                }
                let f = if big { 0.0 } else { l * 0.45 };
                p.line(ca * f, -4.0 + sa * f, ca * l, -4.0 + sa * l, if big { WHITE } else if i % 2 != 0 { c[6] } else { c[5] }, 1.0);
            }
            if big {
                p.circle(0.0, -4.0, 3.2, WHITE, 1.0);
            }
        } else if t < 0.16 {
            sparkle(p, 0.0, -4.0, 5.0 * (1.0 - (t - 0.07) / 0.09), WHITE, c[5], 0.6);
        }
        let rk = t / 0.22;
        if rk < 1.0 {
            p.ring(0.0, -4.0, 3.0 + 10.0 * ease::out_cubic(rk), js::max(1.0, 2.0 * (1.0 - rk)), if rk < 0.4 { WHITE } else { c[5] }, 1.2 - rk);
        }
        self.ps.draw(p, None);
        // the number: punches out big and white, springs to size, squashes as it lands, then lifts and fades
        let out = seg(t, self.hold, DUR - 0.04);
        if out < 1.0 {
            let s = 2.0 + 1.4 * js::exp(-t * 22.0) * js::cos(t * 30.0);
            let (mut sx, mut sy) = (s, s);
            if n.sq > 0.0 {
                sx = s * (1.0 + 0.18 * n.sq);
                sy = s * (1.0 - 0.2 * n.sq);
            } else if n.hops < 2 && n.vy.abs() > 120.0 {
                sx = s * 0.92;
                sy = s * 1.1;
            }
            let w = self.word.w * sx;
            let h = 7.0 * sy;
            let x0 = n.x - w / 2.0;
            let y0 = n.y - h - 6.0 * ease::in_quad(out);
            let flash = if t < 0.035 { 1.0 } else if t < 0.07 { 0.4 } else { 0.0 };
            let items: Vec<WordItem> = self
                .word
                .letters
                .iter()
                .filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * sx, y: y0, sx, sy, a: 1.0 - out, flash, slant: 0.0 }))
                .collect();
            draw_word(
                p,
                &items,
                &WordStyle { fill: vec![c[3], c[3], c[4], c[5]], edge: Some(c[6]), under: Some(c[2]), outline: c[0], shadow: scale(c[0], 0.5), ..WordStyle::default() },
            );
            p.glow(n.x, y0 + h / 2.0, 18.0, c[4], 0.3 * (1.0 - out) + (if t < 0.1 { 0.4 * (1.0 - t / 0.1) } else { 0.0 }));
        }
        self.lights.draw(p);
    }
}
