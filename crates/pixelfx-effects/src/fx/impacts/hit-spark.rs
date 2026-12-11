// The two-tone spark spray and the light pop are adapted from Sprite Fusion's open-source impact
// (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::bounds::{grit, ray_reach, reach, spark, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Hit spark",
        desc: "The everyday hit: a sharp, lopsided cross flare with one long ray along the blow round a white diamond core, then a cone of sparks and hot chips that fall and bounce.",
        tags: &["impact", "hit", "spark", "combat", "directional", "one-shot"],
        geometry,
        duration: 0.5,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffe26b", "#fff3a6", "#ffffff"], "height": 20, "aim": 0.1, "reach": 1, "sparks": 9, "chips": 6, "seed": 4 }"##,
        controls: &[
            Control { key: "height", label: "Impact height", group: "Flare", help: "How high above the floor the blow lands.", kind: ControlKind::Num { min: 8.0, max: 50.0, step: 1.0 } },
            Control { key: "aim", label: "Blow angle", group: "Flare", help: "Direction of the blow in radians; 0 flies right.", kind: ControlKind::Num { min: -0.8, max: 0.8, step: 0.02 } },
            Control { key: "reach", label: "Ray length", group: "Flare", help: "How far the flare's rays reach.", kind: ControlKind::Num { min: 0.4, max: 1.5, step: 0.05 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks sprayed along the blow.", kind: ControlKind::Count { min: 1, max: 24 } },
            Control { key: "chips", label: "Hot chips", group: "Sparks", help: "Hot chips that tumble and tick off the floor.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Spark palette", group: "Colour", help: "Spark and flare colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// the cross: a ray per entry, as (angle off the blow, length range, half-width); a tilt shared by all of them
const RAYS: [(f64, [f64; 2], f64); 5] = [(0.0, [33.0, 37.0], 2.2), (PI, [8.0, 10.0], 2.2), (-PI / 2.0, [15.0, 18.0], 2.6), (PI / 2.0, [10.0, 12.0], 2.3), (-PI / 4.0, [5.0, 7.0], 1.0)];
const TILT: f64 = 0.08;
// the second beat reaches this much further, the long ray's last beat more
const BEAT2: f64 = 1.2;
const BEAT3: f64 = 1.3;
const DIAMOND: f64 = 4.0;
// the pop: a glow, and a glow along the blow for this far
const POP_GLOW: f64 = 22.0;
const POP_LINE: f64 = 26.0;
// lights: [round the hit, ahead of it, on the floor]; the second sits this far along the blow
const LIGHTS: [f64; 3] = [38.0, 22.0, 26.0];
const LIGHT_AHEAD: f64 = 10.0;
// sparks and chips leave `x + 1` at an angle `aim + spread - turn`, a push up of `lift` and live `life` seconds
const SPARK_V: [f64; 2] = [170.0, 360.0];
const SPARK_SPREAD: [f64; 2] = [-0.6, 0.6];
const SPARK_TURN: f64 = 0.15;
const SPARK_LIFT: f64 = 40.0;
const SPARK_LIFE: [f64; 2] = [0.25, 0.45];
const CHIP_V: [f64; 2] = [70.0, 170.0];
const CHIP_SPREAD: [f64; 2] = [-1.1, 0.5];
const CHIP_TURN: f64 = 0.3;
const CHIP_LIFT: [f64; 2] = [30.0, 80.0];
const CHIP_LIFE: [f64; 2] = [0.35, 0.45];

// the flare, the light and what the blow throws, from the options that move them
fn geometry(o: &Opts) -> Geometry {
    let (h, a, rl) = (o.num("height"), o.num("aim"), o.num("reach"));
    let c = -h;
    let mut e = reach(0.0, c, DIAMOND + 1.0).union(reach(0.0, c, POP_GLOW)).union(ray_reach(0.0, c, [a, a], POP_LINE, 4.0));
    for (i, &(da, l, w)) in RAYS.iter().enumerate() {
        let beat = if i == 0 { BEAT3 } else { BEAT2 };
        e = e.union(ray_reach(0.0, c, [a + da - TILT, a + da + TILT], l[1] * rl * beat, w));
    }
    e = e.union(reach(0.0, c, LIGHTS[0])).union(reach(js::cos(a) * LIGHT_AHEAD, c + js::sin(a) * LIGHT_AHEAD, LIGHTS[1])).union(reach(0.0, -2.0, LIGHTS[2]));
    let blow = Fly::at(1.0, c, SPARK_LIFE[1]).polar([a + SPARK_SPREAD[0] - SPARK_TURN, a + SPARK_SPREAD[1] - SPARK_TURN], SPARK_V).push([0.0; 2], [-SPARK_LIFT; 2]);
    e = e.union(spark(&blow, 0.0));
    let chip = Fly::at(1.0, c, CHIP_LIFE[1]).polar([a + CHIP_SPREAD[0] - CHIP_TURN, a + CHIP_SPREAD[1] - CHIP_TURN], CHIP_V).push([0.0; 2], [-CHIP_LIFT[1], -CHIP_LIFT[0]]);
    e.union(grit(&chip, 0.0, 1.0)).slack().geometry()
}

// one ray of the cross: fat at the root, a hair at the tip, white cooling outward; from..to draws a stretch of it
#[allow(clippy::too_many_arguments)]
fn ray(p: &mut Painter, x: f64, y: f64, a: f64, l: f64, w: f64, c: &[u32], from: f64) {
    let co = js::cos(a);
    let s = js::sin(a);
    let mut d = from * l;
    while d <= l {
        let u = d / l;
        let hw = w * js::pow(1.0 - u, 1.6);
        let col = if u < 0.3 { WHITE } else if u < 0.62 { c[5] } else if u < 0.88 { c[4] } else { c[3] };
        p.px(x + co * d, y + s * d, col);
        if hw > 0.45 {
            let mut o = 0.5;
            while o <= hw {
                for e in [-o, o] {
                    p.px(x + co * d - s * e, y + s * d + co * e, if u < 0.3 && o < 1.0 { c[5] } else { c[4] });
                }
                o += 0.5;
            }
        }
        d += 0.5;
    }
}

// the core: a crisp white diamond with a pale rim
fn diamond(p: &mut Painter, x: f64, y: f64, r: f64, c: &[u32]) {
    let mut dy = -r - 1.0;
    while dy <= r + 1.0 {
        let mut dx = -r - 1.0;
        while dx <= r + 1.0 {
            let m = dx.abs() + dy.abs();
            if m <= r {
                p.px(x + dx, y + dy, WHITE);
            } else if m == r + 1.0 {
                p.px(x + dx, y + dy, c[3]);
            }
            dx += 1.0;
        }
        dy += 1.0;
    }
}

struct Ray {
    a: f64,
    l: f64,
    w: f64,
}

struct HitSpark {
    c: Vec<u32>,
    x: f64,
    y: f64,
    aim: f64,
    ps: Particles,
    lights: Lights,
    rays: Vec<Ray>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let (x, y, a) = (0.0, -o.num("height"), o.num("aim"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[2]]), ..Default::default() });
    let mut lights = Lights::new();
    // the cross: a long thin ray along the blow, a stub behind, two unequal arms across, and a glint between
    let tilt = r.range(-TILT, TILT);
    let rl = o.num("reach");
    let rays: Vec<Ray> = RAYS.iter().map(|&(da, l, w)| Ray { a: a + da + tilt, l: r.range(l[0], l[1]) * rl, w }).collect();

    lights.add(x, y, LIGHTS[0], c[4], 0.35, 0.18);
    lights.add(x + js::cos(a) * LIGHT_AHEAD, y + js::sin(a) * LIGHT_AHEAD, LIGHTS[1], c[5], 0.45, 0.1);
    lights.add(x, -2.0, LIGHTS[2], c[3], 0.22, 0.22);
    // a cone of sparks sprayed on along the blow: they fall, bounce off the floor and die
    for i in 0..o.num("sparks") as usize {
        let an = a + r.range(SPARK_SPREAD[0], SPARK_SPREAD[1]) - SPARK_TURN;
        let v = r.range(SPARK_V[0], SPARK_V[1]);
        let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
        let delay = if i > 6 { r.range(0.01, 0.03) } else { 0.0 };
        ps.spawn(P::SPARK, x + 1.0, y, js::cos(an) * v, js::sin(an) * v - SPARK_LIFT, life, WHITE, 1.0, delay, 0);
    }
    // hot pixel chips knocked off, tumbling down to tick off the floor
    for _ in 0..o.num("chips") as usize {
        let an = a + r.range(CHIP_SPREAD[0], CHIP_SPREAD[1]) - CHIP_TURN;
        let v = r.range(CHIP_V[0], CHIP_V[1]);
        let vy = js::sin(an) * v - r.range(CHIP_LIFT[0], CHIP_LIFT[1]);
        let life = r.range(CHIP_LIFE[0], CHIP_LIFE[1]);
        let col = r.pick(&[c[5], c[4], c[4], c[3]]);
        ps.spawn(P::GRIT, x + 1.0, y, js::cos(an) * v, vy, life, col, 1.0, 0.0, 0);
    }
    Box::new(HitSpark { c, x, y, aim: a, ps, lights, rays, t: 0.0 })
}

impl Sim for HitSpark {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, x, y, a, t) = (&self.c, self.x, self.y, self.aim, self.t);
        self.ps.draw(p, None);
        if t < 0.025 {
            // the flash: the whole cross round the diamond
            for r in &self.rays {
                ray(p, x, y, r.a, r.l, r.w, c, 0.0);
            }
            diamond(p, x, y, DIAMOND, c);
        } else if t < 0.058 {
            // reaching further and thinning, the diamond still crisp
            for r in &self.rays {
                ray(p, x, y, r.a, r.l * BEAT2, r.w * 0.55, c, 0.12);
            }
            diamond(p, x, y, 3.0, c);
        } else if t < 0.092 {
            // only the long ray lingers, its root burning away
            let r = &self.rays[0];
            ray(p, x, y, r.a, r.l * BEAT3, 0.6, &[c[0], c[1], c[2], c[3], c[3], c[4]], 0.4);
        }
        let pop = js::exp(-t / 0.045);
        if pop > 0.02 {
            p.glow(x, y, POP_GLOW, c[4], 0.3 * pop);
            p.glow(x, y, 7.0, WHITE, 0.15 * pop);
            p.glow_line(x, y, x + js::cos(a) * POP_LINE, y + js::sin(a) * POP_LINE, 4.0, c[5], 0.25 * pop);
        }
        self.lights.draw(p);
    }
}
