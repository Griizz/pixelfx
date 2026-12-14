use super::lib_::{draw_word, spell, word_reach, Word, WordItem, WordStyle};
use pixelfx::core::bounds::{halo_reach, reach, spark, trace, twinkle, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Damage number",
        desc: "A red -27 punches out of a hit spark, white for a frame, arcs up, lands with a squash and a little hop, then fades as it lifts away.",
        tags: &["ui", "damage", "number", "combat", "text", "hit", "one-shot"],
        canvas: reach!(extent),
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
            "number_glow": 1,
            "hit_glow": 1,
            "seed": 2
        }"##,
        controls: &[
            Control { key: "toss", label: "Toss speed", group: "Number", help: "How hard the number is thrown up.", kind: ControlKind::Num { min: 100.0, max: 220.0, step: 5.0 } },
            Control { key: "drift", label: "Sideways drift", group: "Number", help: "How fast it drifts to the side.", kind: ControlKind::Num { min: 0.0, max: 45.0, step: 1.0 } },
            Control { key: "bounce", label: "Bounciness", group: "Number", help: "How much of its speed it keeps on the hop.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control::glow("number_glow", "Number"),
            Control { key: "hold", label: "Hold time", group: "Timing", help: "Seconds before it starts to fade.", kind: ControlKind::Num { min: 0.5, max: 0.84, step: 0.02 } },
            Control { key: "spikes", label: "Hit spikes", group: "Hit", help: "Spikes of the hit star.", kind: ControlKind::Count { min: 3, max: 14 } },
            Control { key: "sparks", label: "Hit sparks", group: "Hit", help: "Sparks thrown out by the hit.", kind: ControlKind::Count { min: 1, max: 24 } },
            Control::glow("hit_glow", "Hit"),
            Control { key: "palette", label: "Colours", group: "Colour", help: "Number and spark ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 1.05;
const LAND: f64 = -8.0;
// what reaches: the hit's centre, its two lights (radius, strength), spikes (length, a big first frame 1.3 longer),
// ring (radius, swell, width) and sparkle arm; its sparks (angle, odd ones tilted down more, speed, life); the
// number's gravity, drag and spring size (rest, swing, decay, rate), its lift as it fades and the dust stars
// (offset, life, size)
const HIT_Y: f64 = -4.0;
// the most pixels that sit within one block of the halo's cells: the hit star, the number, a spark, a dust star
const HIT_PX: f64 = 100.0;
const NUMBER_PX: f64 = 400.0;
const SPARK_PX: f64 = 8.0;
const STAR_PX: f64 = 17.0;
const SPIKE_LEN: [f64; 2] = [8.0, 14.0];
const SPIKE_BIG: f64 = 1.3;
const RING: [f64; 3] = [3.0, 10.0, 2.0];
const SPARKLE_ARM: f64 = 5.0;
const SPARK_ANGLE: [f64; 2] = [-PI * 0.95, -0.05];
const SPARK_TILT: f64 = PI * 0.08;
const SPARK_V: [f64; 2] = [90.0, 200.0];
const SPARK_LIFE: [f64; 2] = [0.1, 0.25];
const GRAVITY_NUM: f64 = 900.0;
const DRAG_X: f64 = 2.0;
const SPRING: [f64; 4] = [2.0, 1.4, 22.0, 30.0];
const SQUASH_X: f64 = 0.18;
const STRETCH_Y: f64 = 1.1;
const LIFT: f64 = 6.0;
const STAR_X: f64 = 14.0;
const STAR_V: [f64; 2] = [15.0, 35.0];
const STAR_LIFE: f64 = 0.35;
const STAR_SIZE: f64 = 1.2;

// the hit and its lights and sparks, the dust stars off the landing and the number: it flies up and drifts out
// (`toss`, `drift`, drag `DRAG_X`) and lands at `LAND`, its size springing from `SPRING[0] + SPRING[1]` at the
// start; traced over the flight (the hops after it stay lower and the size has settled), its width and height
fn extent(o: &Opts) -> Extent {
    let (toss, drift) = (o.num("toss"), o.num("drift"));
    let word = spell(&o.text("text"), "big");
    let hit = |r: f64| reach(0.0, HIT_Y, r);
    let (ng, hg) = (o.num("number_glow"), o.num("hit_glow"));
    let mut star = hit(SPARKLE_ARM).union(hit(RING[0] + RING[1] + RING[2]));
    if o.num("spikes") > 0.0 {
        star = star.union(hit(SPIKE_LEN[1] * SPIKE_BIG + 1.0));
    }
    let mut e = star.union(halo_reach(star, HIT_PX, hg));
    if o.num("sparks") > 0.0 {
        let s = spark(&Fly::at(0.0, HIT_Y, SPARK_LIFE[1]).polar([SPARK_ANGLE[0], SPARK_ANGLE[1] + SPARK_TILT], SPARK_V), f64::INFINITY);
        e = e.union(s).union(halo_reach(s, SPARK_PX, hg));
    }
    let stars = twinkle(&Fly::over([-STAR_X, drift / DRAG_X + STAR_X], [LAND - 2.0, LAND + 1.0], [-STAR_V[1], STAR_V[1]], [-20.0, -5.0], STAR_LIFE), STAR_SIZE);
    e = e.union(stars).union(halo_reach(stars, STAR_PX, ng));
    // the flight ends where `y` is back at `LAND`
    let land = 2.0 * toss / GRAVITY_NUM;
    let size = |t: f64| SPRING[0] + SPRING[1] * js::exp(-t * SPRING[2]) * js::cos(t * SPRING[3]);
    let body = |t: f64| {
        let x = drift * (1.0 - js::exp(-DRAG_X * t)) / DRAG_X;
        let y = if t < land { LAND - toss * t + GRAVITY_NUM / 2.0 * t * t } else { LAND };
        let (sx, sy) = (size(t) * if t < land { 1.0 } else { 1.0 + SQUASH_X }, size(t) * STRETCH_Y);
        (x, y, word.w * sx / 2.0, 7.0 * sy, if t < land { 0.0 } else { LIFT })
    };
    let (l, t) = trace(DUR, |t| {
        let (x, y, hw, h, lift) = body(t);
        [x - hw, y - h - lift]
    });
    let (r, b) = trace(DUR, |t| {
        let (x, y, hw, ..) = body(t);
        [x + hw, y]
    });
    let (x, y) = ([l[0], r[1]], [t[0], b[1]]);
    let number = word_reach(x, y, 1.0, 0.0);
    e.union(number).union(halo_reach(number, NUMBER_PX, ng))
}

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
    hit_glow: f64,
    number_glow: f64,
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
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[4], c[2]]), ..Default::default() });
    ps.glow[P::SPARK as usize] = o.num("hit_glow");
    ps.glow[P::STAR as usize] = o.num("number_glow");
    let n = Body { x: 0.0, y: LAND, vx: o.num("drift"), vy: -o.num("toss"), sq: 0.0, hops: 0 };
    let ns = o.num("spikes") as usize;
    let spikes = (0..ns).map(|i| [(i as f64 / ns as f64) * TAU + r.range(-0.2, 0.2), r.range(SPIKE_LEN[0], SPIKE_LEN[1])]).collect();
    Box::new(DamageNumber { c, r, word, ps, hit_glow: o.num("hit_glow"), number_glow: o.num("number_glow"), n, spikes, t: 0.0, hit: false, hold: o.num("hold"), bounce: o.num("bounce"), sparks: o.num("sparks") as usize })
}

impl Sim for DamageNumber {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, r) = (&self.c, &self.r);
        self.t += dt;
        if !self.hit {
            self.hit = true;
            for i in 0..self.sparks {
                let an = r.range(SPARK_ANGLE[0], SPARK_ANGLE[1]) + (if i % 2 != 0 { SPARK_TILT } else { 0.0 });
                let sp = r.range(SPARK_V[0], SPARK_V[1]);
                let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                self.ps.spawn(P::SPARK, 0.0, HIT_Y, js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        let n = &mut self.n;
        if n.hops < 2 {
            n.vy += GRAVITY_NUM * dt;
            n.vx -= n.vx * DRAG_X * dt;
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
                        let vx = s * r.range(STAR_V[0], STAR_V[1]);
                        let vy = -r.range(5.0, 20.0);
                        let life = r.range(0.2, STAR_LIFE);
                        let size = r.range(0.5, STAR_SIZE);
                        self.ps.spawn(P::STAR, n.x + s * STAR_X, y, vx, vy, life, c[6], size, 0.0, 0);
                    }
                }
            }
        }
        n.sq = js::max(0.0, n.sq - dt / 0.09);
        self.ps.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, n) = (&self.c, self.t, &self.n);
        // the hit: two frames of a spiky white-hot star, then a glint and a ring where the blow landed
        if t < 0.07 {
            let big = t < 0.035;
            p.glowing(self.hit_glow, |p| for (i, &[an, l0]) in self.spikes.iter().enumerate() {
                let l = l0 * (if big { 1.0 } else { SPIKE_BIG });
                let ca = js::cos(an);
                let sa = js::sin(an);
                if big {
                    // a fat spike: a red rim either side of a white-hot core that narrows to the tip
                    p.line(-sa, -4.0 + ca, ca * l * 0.7 - sa, -4.0 + sa * l * 0.7 + ca, c[4], 1.0);
                    p.line(sa, -4.0 - ca, ca * l * 0.7 + sa, -4.0 + sa * l * 0.7 - ca, c[4], 1.0);
                }
                let f = if big { 0.0 } else { l * 0.45 };
                p.line(ca * f, -4.0 + sa * f, ca * l, -4.0 + sa * l, if big { WHITE } else if i % 2 != 0 { c[6] } else { c[5] }, 1.0);
            });
            if big {
                p.glowing(self.hit_glow, |p| p.circle(0.0, -4.0, 3.2, WHITE, 1.0));
            }
        } else if t < 0.16 {
            p.glowing(self.hit_glow, |p| sparkle(p, 0.0, HIT_Y, SPARKLE_ARM * (1.0 - (t - 0.07) / 0.09), WHITE, c[5], 0.0));
        }
        let rk = t / 0.22;
        if rk < 1.0 {
            p.glowing(self.hit_glow * (1.0 - rk), |p| p.ring(0.0, HIT_Y, RING[0] + RING[1] * ease::out_cubic(rk), js::max(1.0, RING[2] * (1.0 - rk)), if rk < 0.4 { WHITE } else { c[5] }, 1.2 - rk));
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
        // the number: punches out big and white, springs to size, squashes as it lands, then lifts and fades
        let out = seg(t, self.hold, DUR - 0.04);
        if out < 1.0 {
            let s = SPRING[0] + SPRING[1] * js::exp(-t * SPRING[2]) * js::cos(t * SPRING[3]);
            let (mut sx, mut sy) = (s, s);
            if n.sq > 0.0 {
                sx = s * (1.0 + SQUASH_X * n.sq);
                sy = s * (1.0 - 0.2 * n.sq);
            } else if n.hops < 2 && n.vy.abs() > 120.0 {
                sx = s * 0.92;
                sy = s * STRETCH_Y;
            }
            let w = self.word.w * sx;
            let h = 7.0 * sy;
            let x0 = n.x - w / 2.0;
            let y0 = n.y - h - LIFT * ease::in_quad(out);
            let flash = if t < 0.035 { 1.0 } else if t < 0.07 { 0.4 } else { 0.0 };
            let items: Vec<WordItem> = self
                .word
                .letters
                .iter()
                .filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * sx, y: y0, sx, sy, a: 1.0 - out, flash, slant: 0.0 }))
                .collect();
            // brighter as it punches out
            let punch = if t < 0.1 { 1.0 - t / 0.1 } else { 0.0 };
            p.glowing(self.number_glow * ((1.0 - out) + 1.33 * punch), |p| draw_word(
                p,
                &items,
                &WordStyle { fill: vec![c[3], c[3], c[4], c[5]], edge: Some(c[6]), under: Some(c[2]), outline: c[0], shadow: scale(c[0], 0.5), ..WordStyle::default() },
            ));
        }
    }
}
