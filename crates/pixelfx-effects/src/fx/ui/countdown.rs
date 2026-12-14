use super::lib_::{draw_word, shake, shake_reach, skewed, spark_cap, spell, word_reach, Word, WordItem, WordStyle};
use pixelfx::core::bounds::{box_reach, ember, halo_reach, rect, reach as disc, spark, trig_range, twinkle, Fly};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Countdown",
        desc: "3, 2, 1 slam into a timer ring that drains like a burning fuse, throwing sparks; then GO! bursts out as the ring blows into a shockwave with rays.",
        tags: &["ui", "countdown", "start", "timer", "text", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#0a1030", "#142a66", "#1f4fae", "#2f86e6", "#5cc4ff", "#a8e8ff", "#e6fbff", "#ffffff"],
            "go": ["#0b2410", "#16501c", "#22882a", "#3cc23a", "#7ee84c", "#c4ff8a", "#f0ffd6", "#ffffff"],
            "from": 3,
            "word": "GO!",
            "step": 0.62,
            "shake": 1,
            "sparks": 14,
            "fuse": 0.7,
            "go_sparks": 36,
            "stars": 18,
            "rays": 18,
            "ray_len": 1,
            "countdown_glow": 1,
            "sparks_glow": 1,
            "go_glow": 1,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "from", label: "Count from", group: "Countdown", help: "The number the countdown starts at.", kind: ControlKind::Count { min: 1, max: 3 } },
            Control { key: "step", label: "Beat length", group: "Countdown", help: "Seconds each number stays up.", kind: ControlKind::Num { min: 0.35, max: 0.62, step: 0.01 } },
            Control { key: "shake", label: "Slam shake", group: "Countdown", help: "How hard each number shakes the ring.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("countdown_glow", "Countdown"),
            Control { key: "sparks", label: "Slam sparks", group: "Sparks", help: "Sparks thrown out by each number.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "fuse", label: "Fuse sparks", group: "Sparks", help: "Chance per frame of a spark off the burning head of the timer.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "go_sparks", label: "GO sparks", group: "GO!", help: "Sparks thrown out when the ring blows.", kind: ControlKind::Count { min: 0, max: 70 } },
            Control { key: "stars", label: "GO stars", group: "GO!", help: "Stars thrown out with the GO word.", kind: ControlKind::Count { min: 0, max: 36 } },
            Control { key: "rays", label: "Rays", group: "GO!", help: "Rays shooting out around the word.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "ray_len", label: "Ray length", group: "GO!", help: "How long the rays are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control::glow("go_glow", "GO!"),
            Control { key: "palette", label: "Timer colours", group: "Colour", help: "Numbers and timer ring ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "go", label: "GO colours", group: "Colour", help: "The GO word and shockwave ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 3.1;
const R: f64 = 30.0;
const TOP: f64 = -PI / 2.0;
// what reaches: the timer (track, tick ends, head glow, sparkle), the slam (shake, ring, glow, halo, light, sparks:
// top speed, cap, life), the digit and GO sizes (base, spring), the burn (sparks: top speed, radial, life,
// tangent, lift, cinder speed, cinder life), GO (shake, shockwave: start, growth, width, glow, inner ring, rays:
// ellipse, push, lengths, scale, glow, lights, sparks, stars, twinkles, pop stars, pop ring, pop light)
const TRACK: f64 = 4.0;
const TICKS: [f64; 2] = [6.0, 8.0];
const TIMER_SPARKLE: [f64; 2] = [2.0, 1.5];
const SLAM_SHAKE: f64 = 3.0;
const SHOCK: [f64; 2] = [6.0, 22.0];
// how much brighter the number glows in its first frames, and the GO word when it slams and when it throbs
const DIGIT_FLASH: f64 = 2.7;
const GO_FLASH: [f64; 2] = [2.8, 0.6];
// the most pixels that sit within one block of the halo's cells: the timer and number, the GO word and shockwave, a spark, a star
const COUNTDOWN_PX: f64 = 500.0;
const GO_PX: f64 = 600.0;
const SPARK_PX: f64 = 8.0;
const STAR_PX: f64 = 17.0;
const SLAM_SPARKS: [f64; 3] = [200.0, 26.0, 0.3];
const DIGIT: [f64; 2] = [5.0, 2.0];
const FUSE: [f64; 7] = [150.0, 1.0, 0.28, 0.8, 20.0, 20.0, 0.8];
const GO_SHAKE: f64 = 4.0;
const GO_RING: [f64; 3] = [4.0, 30.0, 7.0];
const GO_INNER: f64 = 22.0;
const ELL: [f64; 2] = [40.0, 23.0];
const RAY_PUSH: f64 = 3.0;
const RAY_LEN: [[f64; 2]; 2] = [[10.0, 16.0], [22.0, 30.0]];
const RAY_K: f64 = 0.7;
const GO_SIZE: [f64; 2] = [5.0, 3.5];
const GO_POP: f64 = 0.25;
const GO_SPARKS: [f64; 4] = [300.0, 24.0, 0.36, 40.0];
const GO_STARS: [f64; 5] = [80.0, 28.0, 1.0, 2.5, 10.0];
const TWINKLES: [f64; 5] = [46.0, 12.0, 0.6, 1.6, 0.8];
const POP: [f64; 7] = [130.0, 0.45, 2.0, 12.0, 8.0, 0.8, 10.0];
const POP_RING: [f64; 2] = [8.0, 26.0];

// the timer: a dark socket, ticks round it, and the lit arc from the burning head round to the top
#[allow(clippy::too_many_arguments)]
fn timer(p: &mut Painter, c: &[u32], x: f64, y: f64, f: f64, flash: bool, t: f64) -> f64 {
    p.glowing(0.0, |p| p.ring(x, y, R + TRACK, 8.0, |v: f64, _: f64| if v < 0.13 || v > 0.87 { c[0] } else { c[1] }, 1.0));
    // a fine dotted dial inside the track, turning
    for j in 0..40 {
        let an = (j as f64 / 40.0) * TAU + t * 0.6;
        p.dot(x + js::cos(an) * (R - 6.0), y + js::sin(an) * (R - 6.0), if j % 5 != 0 { c[2] } else { c[4] }, 1.0);
    }
    let head = TOP + TAU * (1.0 - f);
    for i in 0..12 {
        let an = TOP + (i as f64 * TAU) / 12.0;
        let lit = an >= head - 1e-6 || f >= 0.999;
        let near = (an - head).abs() < 0.2 && f < 0.999;
        let ca = js::cos(an);
        let sa = js::sin(an);
        p.line(x + ca * (R + TICKS[0]), y + sa * (R + TICKS[0]), x + ca * (R + TICKS[1]), y + sa * (R + TICKS[1]), if flash || near { WHITE } else if lit { c[5] } else { c[2] }, 1.0);
    }
    if f <= 0.002 {
        return head;
    }
    p.arc(
        x,
        y,
        R + 2.0,
        5.0,
        head,
        TOP + TAU,
        |u: f64, v: f64| {
            let d = u * TAU * f;
            if flash || d < 0.1 {
                return WHITE;
            }
            if d < 0.32 {
                return if v > 0.5 { WHITE } else { c[6] };
            }
            if v > 0.75 {
                c[6]
            } else if v > 0.4 {
                c[5]
            } else if v > 0.15 {
                c[4]
            } else {
                c[3]
            }
        },
        1.0,
    );
    let hx = x + js::cos(head) * (R - 0.5);
    let hy = y + js::sin(head) * (R - 0.5);
    if !flash {
        sparkle(p, hx, hy, TIMER_SPARKLE[0] + TIMER_SPARKLE[1] * (0.5 + 0.5 * js::sin(t * 40.0)), c[6], c[5], 0.0);
    }
    head
}

struct Ray {
    a: f64,
    l: f64,
}

struct Countdown {
    c: Vec<u32>,
    g: Vec<u32>,
    rg: Rng,
    seed: f64,
    ps: Particles,
    gs: Particles,
    countdown_glow: f64,
    go_glow: f64,
    go: f64,
    out: f64,
    digits: Vec<Word>,
    word: Word,
    rays: Vec<Ray>,
    t: f64,
    beat: f64,
    went: bool,
    popped: bool,
    step: f64,
    shake: f64,
    ray_len: f64,
    sparks: usize,
    go_sparks: usize,
    stars: usize,
    fuse: f64,
}

const END: f64 = DUR - 0.05;
fn size_at(u: f64, base: f64, big: f64) -> f64 {
    base + big * js::exp(-u * 26.0) * js::cos(u * 38.0)
}

// the arcs a ring is cut into, and the speed bands a spark's life is capped over: bounds scan a sim per piece, so
// few and coarse (a wider piece only widens the box)
const ARCS: usize = 4;
const SPEED_BANDS: usize = 3;

// bodies from a ring of `radius` flung outward (angle `a` of each slice of it) that `each` bounds from a launch
fn ringed(radius: f64, life: f64, each: impl Fn(Fly, [f64; 2]) -> Extent) -> Extent {
    const SLICES: usize = ARCS;
    (0..SLICES).fold(Extent::ZERO, |e, i| {
        let a = [i as f64 * TAU / SLICES as f64, (i + 1) as f64 * TAU / SLICES as f64];
        let (c, s) = trig_range(a);
        let (x, y) = ([(radius * c[0]).min(0.0), (radius * c[1]).max(0.0)], [(radius * s[0]).min(0.0), (radius * s[1]).max(0.0)]);
        e.union(each(Fly::over(x, y, [0.0; 2], [0.0; 2], life), a))
    })
}

// sparks launched from a ring at `v` px/s, their life cut to `cap` px of drag (`spark_cap`) by the slowest of each
// speed band
fn ring_sparks(radius: f64, life: f64, v: [f64; 2], lift: f64, cap: f64) -> Extent {
    ringed(radius, life, |f, a| {
        let at = |i: usize| v[0] + (v[1] - v[0]) * i as f64 / SPEED_BANDS as f64;
        (0..SPEED_BANDS).fold(Extent::ZERO, |e, i| {
            let mut f = f;
            f.life = f.life.min(spark_cap(at(i), cap));
            e.union(spark(&f.polar(a, [at(i), at(i + 1)]).push([0.0; 2], [-lift; 2]), f64::INFINITY))
        })
    })
}

// the timer, shockwave, glows and number at their largest (shaken); the rays by scanning their angles; the GO word
// at its biggest spring; every light; and what the sparks, cinders and stars throw
fn extent(o: &Opts) -> Extent {
    let n = clamp(js::round(o.num("from")), 1.0, 3.0) as usize;
    let go_word = spell(&o.text("word"), "big");
    let digit_w = (0..n).map(|i| spell(&js::num_to_string((i + 1) as f64), "big").w).fold(0.0, f64::max);
    let size = |base: f64, big: f64| (0..1024).map(|i| size_at(i as f64 * 0.5 / 1024.0, base, big)).fold(0.0, f64::max);
    let (ds, gs) = (size(DIGIT[0], DIGIT[1]), size(GO_SIZE[0], GO_SIZE[1]).max(GO_SIZE[0] * (1.0 + GO_POP)));
    let head = (R - 0.5) + 4.0 + 2.0 * (TIMER_SPARKLE[0] + TIMER_SPARKLE[1]).ceil();
    let timer = disc(0.0, 0.0, (R + TICKS[1]).max(head)).union(box_reach(-R - TRACK, -R - TRACK, R + TRACK, R + TRACK));
    let shock = disc(0.0, 0.0, R + SHOCK[0] + SHOCK[1]);
    let digit = word_reach([-digit_w * ds / 2.0, digit_w * ds / 2.0], [-3.5 * ds, 3.5 * ds], 2.0, 0.0);
    let (dg, sg, gg) = (o.num("countdown_glow"), o.num("sparks_glow"), o.num("go_glow"));
    let slam = timer.union(shock).union(digit).plus(shake_reach(SLAM_SHAKE * o.num("shake")));
    let go = word_reach([-go_word.w * gs / 2.0, go_word.w * gs / 2.0], [-3.5 * gs, 3.5 * gs], 2.0, go_word.h).plus(shake_reach(GO_SHAKE * o.num("shake")));
    let mut e = slam.union(halo_reach(slam, COUNTDOWN_PX, dg));
    let mut lit = go;
    // the shockwave: the ring and its glow ring over its growth
    let wave = (0..1024).map(|i| i as f64 / 1024.0).fold(0.0, |m: f64, bk| {
        let r = R + GO_RING[0] + GO_RING[1] * ease::out_cubic(bk);
        let w = js::max(1.0, GO_RING[2] * (1.0 - bk));
        m.max(r).max(r - w / 2.0)
    });
    lit = lit.union(disc(0.0, 0.0, wave)).union(disc(0.0, 0.0, R + GO_INNER));
    let lmax = RAY_LEN[1][1] * RAY_K * o.num("ray_len");
    if o.num("rays") > 0.0 {
        let (mut rx, mut ry) = (0.0_f64, 0.0_f64);
        for i in 0..720 {
            let an = i as f64 * TAU / 720.0;
            let (ca, sa) = (js::cos(an), js::sin(an));
            let far = 1.0 / (js::pow(ca / ELL[0], 2.0) + js::pow(sa / ELL[1], 2.0)).sqrt() + RAY_PUSH + lmax;
            rx = rx.max((ca * far).abs());
            ry = ry.max((sa * far).abs());
        }
        lit = lit.union(rect([-rx, rx], [-ry, ry]).grow(2.0));
    }
    lit = lit.union(disc(0.0, 0.0, POP_RING[0] + POP_RING[1]));
    e = e.union(lit).union(halo_reach(lit, GO_PX, gg));
    if o.num("sparks") > 0.0 {
        let s = ring_sparks(R + 2.0, SLAM_SPARKS[2], [90.0, SLAM_SPARKS[0]], 0.0, SLAM_SPARKS[1]);
        e = e.union(s).union(halo_reach(s, SPARK_PX, sg));
    }
    if o.num("fuse") > 0.0 {
        let s = ringed(R, FUSE[2], |f, _| skewed(f, [0.0, TAU], [0.0, FUSE[0] * js::hypot(FUSE[3], FUSE[1])], 1.0, 1.0, FUSE[4], |f| spark(f, f64::INFINITY)));
        let m = ringed(R, FUSE[6], |f, a| ember(&f.polar(a, [5.0, FUSE[5]]), 1.0));
        e = e.union(s).union(m).union(halo_reach(s.union(m), SPARK_PX, sg));
    }
    if o.num("go_sparks") > 0.0 {
        let s = ring_sparks(R, GO_SPARKS[2], [120.0, GO_SPARKS[0]], GO_SPARKS[3], GO_SPARKS[1]);
        e = e.union(s).union(halo_reach(s, SPARK_PX, gg));
    }
    if o.num("stars") > 0.0 {
        let s = ringed(GO_STARS[1], GO_STARS[2], |f, a| twinkle(&f.polar(a, [30.0, GO_STARS[0]]).push([0.0; 2], [-GO_STARS[4]; 2]), GO_STARS[3]));
        e = e.union(s).union(halo_reach(s, STAR_PX, gg));
    }
    let tw = twinkle(&Fly::over([-TWINKLES[0], TWINKLES[0]], [-TWINKLES[0] * TWINKLES[4], TWINKLES[0] * TWINKLES[4]], [0.0; 2], [-TWINKLES[1], -4.0], TWINKLES[2]), TWINKLES[3]);
    let pop = Fly::at(0.0, 0.0, POP[1]).x(-POP[3], POP[3]).y(-POP[4], POP[4]);
    let pop = skewed(pop, [0.0, TAU], [60.0, POP[0]], 1.0, POP[5], POP[6], |f| twinkle(f, POP[2]));
    let stars = tw.union(pop);
    e.union(stars).union(halo_reach(stars, STAR_PX, gg))
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("go"), 8);
    let rg = Rng::new(o.num("seed"));
    let n = clamp(js::round(o.num("from")), 1.0, 3.0);
    let mut ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    ps.glow[P::EMBER as usize] = o.num("sparks_glow");
    let mut gs = Particles::new(ParticlesOpts { rng: Some(rg.clone()), sparks: Some(vec![g[7], g[6], g[5], g[3]]), ..Default::default() });
    gs.glow[P::SPARK as usize] = o.num("go_glow");
    gs.glow[P::STAR as usize] = o.num("go_glow");
    let step = o.num("step");
    let go = n * step;
    let digits = (0..n as usize).map(|i| spell(&js::num_to_string(n - i as f64), "big")).collect();
    let word = spell(&o.text("word"), "big");
    let nr = o.num("rays") as usize;
    let rays = (0..nr)
        .map(|i| {
            let a = (i as f64 / nr as f64) * TAU + rg.range(-0.06, 0.06);
            let l = if i % 2 != 0 { rg.range(RAY_LEN[0][0], RAY_LEN[0][1]) } else { rg.range(RAY_LEN[1][0], RAY_LEN[1][1]) };
            Ray { a, l }
        })
        .collect();
    Box::new(Countdown {
        c,
        g,
        rg,
        seed: o.num("seed"),
        ps,
        gs,
        countdown_glow: o.num("countdown_glow"),
        go_glow: o.num("go_glow"),
        go,
        out: go + 0.78,
        digits,
        word,
        rays,
        t: 0.0,
        beat: -1.0,
        went: false,
        popped: false,
        step,
        shake: o.num("shake"),
        ray_len: o.num("ray_len"),
        sparks: o.num("sparks") as usize,
        go_sparks: o.num("go_sparks") as usize,
        stars: o.num("stars") as usize,
        fuse: o.num("fuse"),
    })
}

impl Sim for Countdown {
    fn update(&mut self, dt: f64, _o: &Opts) {
        let (c, g, r) = (&self.c, &self.g, &self.rg);
        let (go, out) = (self.go, self.out);
        self.t += dt;
        let t = self.t;
        let i = (t / self.step).floor();
        // each number slams in: the ring refills white and throws a ring of sparks
        if t < go && i != self.beat {
            self.beat = i;
            for j in 0..self.sparks {
                let an = (j as f64 / self.sparks as f64) * TAU + r.range(-0.1, 0.1);
                let sp = r.range(90.0, SLAM_SPARKS[0]);
                let life = js::min(r.range(0.12, SLAM_SPARKS[2]), spark_cap(sp, SLAM_SPARKS[1]));
                self.ps.spawn(P::SPARK, js::cos(an) * (R + 2.0), js::sin(an) * (R + 2.0), js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // the burning head of the arc spits sparks as it runs
        if t < go {
            let k = (t % self.step) / self.step;
            let f = 1.0 - seg(k, 0.06, 0.97);
            let head = TOP + TAU * (1.0 - f);
            if f > 0.01 && f < 0.99 && r.chance(self.fuse) {
                let hx = js::cos(head) * R;
                let hy = js::sin(head) * R;
                let tx = -js::sin(head);
                let ty = js::cos(head);
                let o_ = r.range(-0.4, FUSE[1]);
                let sp = r.range(60.0, FUSE[0]);
                let life = r.range(0.12, FUSE[2]);
                self.ps.spawn(P::SPARK, hx, hy, (-tx * FUSE[3] + js::cos(head) * o_) * sp, (-ty * FUSE[3] + js::sin(head) * o_) * sp - FUSE[4], life, WHITE, 1.0, 0.0, 0);
                // and leaves cinders drifting off the burnt-out track behind it
                if r.chance(0.15) {
                    let vx = js::cos(head) * r.range(5.0, FUSE[5]);
                    let vy = js::sin(head) * r.range(5.0, FUSE[5]);
                    let life = r.range(0.4, FUSE[6]);
                    self.ps.spawn(P::EMBER, hx, hy, vx, vy, life, c[5], 1.0, 0.0, 0);
                }
            }
        }
        // GO!: the ring blows out, sparks and stars everywhere
        if !self.went && t >= go {
            self.went = true;
            for _ in 0..self.go_sparks {
                let an = r.range(0.0, TAU);
                let sp = r.range(120.0, GO_SPARKS[0]);
                let life = js::min(r.range(0.18, GO_SPARKS[2]), spark_cap(sp, GO_SPARKS[1]));
                self.gs.spawn(P::SPARK, js::cos(an) * R, js::sin(an) * R, js::cos(an) * sp, js::sin(an) * sp - GO_SPARKS[3], life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.stars {
                let an = r.range(0.0, TAU);
                let sp = r.range(30.0, GO_STARS[0]);
                let rr = r.range(10.0, GO_STARS[1]);
                let life = r.range(0.5, GO_STARS[2]);
                let col = r.pick(&[g[7], g[6], g[5]]);
                let size = if r.chance(0.4) { r.range(1.5, GO_STARS[3]) } else { 0.6 };
                self.gs.spawn(P::STAR, js::cos(an) * rr, js::sin(an) * rr, js::cos(an) * sp, js::sin(an) * sp - GO_STARS[4], life, col, size, 0.0, 0);
            }
        }
        // it twinkles while it holds
        if t > go + 0.2 && t < out - 0.1 && r.chance(0.12) {
            let an = r.range(0.0, TAU);
            let rr = r.range(30.0, TWINKLES[0]);
            let vy = -r.range(4.0, TWINKLES[1]);
            let life = r.range(0.3, TWINKLES[2]);
            let col = r.pick(&[g[7], g[6]]);
            let size = if r.chance(0.3) { TWINKLES[3] } else { 0.6 };
            self.gs.spawn(P::STAR, js::cos(an) * rr, js::sin(an) * rr * TWINKLES[4], 0.0, vy, life, col, size, 0.0, 0);
        }
        if !self.popped && t >= out + 0.05 {
            self.popped = true;
            for j in 0..14 {
                let an = (j as f64 / 14.0) * TAU + r.range(-0.15, 0.15);
                let sp = r.range(60.0, POP[0]);
                let life = js::min(r.range(0.3, POP[1]), END - t);
                let col = r.pick(&[g[7], g[6], g[5]]);
                let size = if j % 3 != 0 { 0.6 } else { r.range(1.3, POP[2]) };
                self.gs.spawn(P::STAR, js::cos(an) * POP[3], js::sin(an) * POP[4], js::cos(an) * sp, js::sin(an) * sp * POP[5] - POP[6], life, col, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.gs.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, t) = (&self.c, &self.g, self.t);
        let (go, out) = (self.go, self.out);
        if t < go {
            let step = self.step;
            let i = (t / step).floor();
            let u = t - i * step;
            let k = u / step;
            let [sx, sy] = shake(t, SLAM_SHAKE * self.shake, i * step, 0.22, self.seed + i, 32.0);
            let f = 1.0 - seg(k, 0.06, 0.97);
            let flash = u < 0.07;
            // a shock ring off each slam
            let early = if u < 0.12 { 1.0 - u / 0.12 } else { 0.0 };
            let ring_glow = self.countdown_glow * (1.0 + DIGIT_FLASH * early);
            let rk = u / 0.3;
            if rk < 1.0 {
                p.glowing(ring_glow, |p| p.ring(sx, sy, R + SHOCK[0] + SHOCK[1] * ease::out_cubic(rk), 1.5 * (1.0 - rk) + 1.0, if rk < 0.3 { WHITE } else { c[5] }, 1.3 * (1.0 - rk)));
            }
            p.glowing(ring_glow, |p| timer(p, c, sx, sy, f, flash, t));
            // the slam's white-hot frame fills the ring
            if u < 0.035 {
                p.glowing(ring_glow, |p| p.circle(sx, sy, R - 3.0, WHITE, 1.0));
            } else if u < 0.07 {
                p.glowing(ring_glow, |p| p.ring(sx, sy, R - 3.0, 3.0, c[6], 1.0));
            }
            // the number: huge and white for a frame, then a stiff spring down to size
            let s = size_at(u, DIGIT[0], DIGIT[1]);
            let d = &self.digits[i as usize];
            let w = d.w * s;
            let h = 7.0 * s;
            let x0 = sx - w / 2.0;
            let y0 = sy - h / 2.0;
            let fl = if u < 0.035 { 1.0 } else if u < 0.07 { 0.4 } else { 0.0 };
            let items: Vec<WordItem> = d.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * s, y: y0, sx: s, sy: s, a: 1.0, flash: fl, slant: 0.0 })).collect();
            p.glowing(ring_glow, |p| draw_word(
                p,
                &items,
                &WordStyle { fill: vec![c[4], c[5], c[6], c[7]], edge: Some(WHITE), under: Some(c[3]), outline: c[0], ow: 2.0, shadow: scale(c[0], 0.5), ..WordStyle::default() },
            ));
        } else {
            let u = t - go;
            let [sx, sy] = shake(t, GO_SHAKE * self.shake, go, 0.3, self.seed + 9.0, 32.0);
            // the ring blows out into a shockwave
            let bk = u / 0.4;
            if bk < 1.0 {
                let r = R + GO_RING[0] + GO_RING[1] * ease::out_cubic(bk);
                let w = js::max(1.0, GO_RING[2] * (1.0 - bk));
                p.glowing(self.go_glow, |p| p.ring(0.0, 0.0, r, w, |v: f64, _: f64| if bk < 0.2 || v > 0.6 { WHITE } else { g[6] }, 1.4 * (1.0 - bk)));
            }
            let ik = (u - 0.05) / 0.3;
            if ik > 0.0 && ik < 1.0 {
                p.glowing(self.go_glow, |p| p.ring(0.0, 0.0, R + GO_INNER * ease::out_cubic(ik), 1.0, g[5], 1.2 * (1.0 - ik)));
            }
            // rays: shoot out from just outside the word, turn slowly, draw back in
            let rk = ease::out_expo(clamp01(u / 0.18)) * (1.0 - ease::in_quad(seg(t, out - 0.25, out + 0.05)));
            for ry in &self.rays {
                if rk <= 0.02 {
                    break;
                }
                let an = ry.a + u * 0.35;
                let ca = js::cos(an);
                let sa = js::sin(an);
                let r0 = 1.0 / (js::pow(ca / ELL[0], 2.0) + js::pow(sa / ELL[1], 2.0)).sqrt() + RAY_PUSH * rk;
                let r1 = r0 + ry.l * RAY_K * rk * self.ray_len;
                p.glowing(self.go_glow, |p| p.line(
                    ca * r0,
                    sa * r0,
                    ca * r1,
                    sa * r1,
                    |q: f64| if q < 0.3 { WHITE } else if q < 0.65 { g[6] } else { g[5] },
                    |q: f64| if q < 0.6 { 1.3 } else { (1.3 * (1.0 - q)) / 0.4 },
                ));
            }
            // GO!: slams in bigger than the numbers, throbs while it holds, then pops
            let pu = (t - out) / 0.06;
            if pu < 1.0 {
                let mut s = size_at(u, GO_SIZE[0], GO_SIZE[1]);
                let mut flash = if u < 0.035 { 1.0 } else if u < 0.07 { 0.4 } else { 0.0 };
                let throb = js::max(0.0, js::sin((u - 0.25) * 9.0)) * smooth(0.25, 0.35, u);
                if pu > 0.0 {
                    s = GO_SIZE[0] * (1.0 + GO_POP * pu);
                    flash = 1.0;
                }
                let w = self.word.w * s;
                let h = 7.0 * s;
                let x0 = sx - w / 2.0;
                let y0 = sy - h / 2.0;
                let items: Vec<WordItem> = self.word.letters.iter().filter_map(|l| l.g.map(|g| WordItem { g, x: x0 + l.x * s, y: y0, sx: s, sy: s, a: 1.0, flash, slant: 1.0 })).collect();
                let sh = seg(u, 0.32, 0.56);
                let shine = if sh > 0.0 && sh < 1.0 { Some(x0 - 8.0 + (w + 22.0) * ease::in_out_sine(sh)) } else { None };
                let early = if u < 0.12 { 1.0 - u / 0.12 } else { 0.0 };
                p.glowing(self.go_glow * (1.0 + GO_FLASH[0] * early + GO_FLASH[1] * throb), |p| draw_word(
                    p,
                    &items,
                    &WordStyle {
                        fill: vec![g[4], g[5], g[6], g[7]],
                        edge: Some(WHITE),
                        under: Some(g[3]),
                        outline: g[0],
                        ow: 2.0,
                        shadow: scale(g[0], 0.5),
                        shine,
                        shine_y: Some(y0),
                        glint: Some(g[6]),
                    },
                ));
            } else {
                let k = (t - out - 0.06) / 0.22;
                if k > 0.0 && k < 1.0 {
                    p.glowing(self.go_glow, |p| p.ring(0.0, 0.0, POP_RING[0] + POP_RING[1] * ease::out_cubic(k), 1.0, if k < 0.4 { WHITE } else { g[6] }, 1.3 * (1.0 - k)));
                }
            }
        }
        p.glowing(1.0, |p| {
            self.ps.draw(p, None);
            self.gs.draw(p, None);
        });
    }
}
