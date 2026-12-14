use super::lib_::{actor_box, color_at, eyes, shape, sparkle_reach, travel, travel_span, v8_sort};
use pixelfx::core::bounds::{self, glow_reach, halo_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Frozen",
        desc: "Chilled to the bone: frost ferns creep over the body, icicles hang from chin and hands and drip, breath steams, snow settles, a shiver every second, frost spreads underfoot.",
        tags: &["status", "ice", "freeze", "frozen", "cold", "chill", "debuff", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"],
            "ferns": 6,
            "fern_len": 9,
            "icicles": 6,
            "snow": 9,
            "flakes": 8,
            "breath": 4,
            "frost": 13,
            "chill": 0.38,
            "shiver": 1,
            "frost_glow": 1,
            "icicles_glow": 1,
            "breath_glow": 1,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "ferns", label: "Frost ferns", group: "Frost", help: "Ferns of frost creeping over the body.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "fern_len", label: "Fern length", group: "Frost", help: "How far each fern creeps.", kind: ControlKind::Count { min: 4, max: 12 } },
            Control { key: "chill", label: "Body chill", group: "Frost", help: "How far the body's colours are pulled toward ice.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.02 } },
            Control { key: "frost", label: "Floor frost", group: "Frost", help: "How far the frost spreads underfoot, in pixels.", kind: ControlKind::Num { min: 6.0, max: 20.0, step: 1.0 } },
            Control::glow("frost_glow", "Frost"),
            Control { key: "icicles", label: "Icicles", group: "Icicles", help: "Icicles hanging from the chin, hands and hair.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control::glow("icicles_glow", "Icicles"),
            Control { key: "snow", label: "Snow", group: "Snow", help: "Flakes of snow drifting down.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "flakes", label: "Shiver flakes", group: "Snow", help: "Flakes flung off by each shiver.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "breath", label: "Breath puffs", group: "Breath", help: "Puffs of steam from the mouth.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "shiver", label: "Shiver", group: "Breath", help: "How far the body shakes sideways on each shiver.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.5 } },
            Control::glow("breath_glow", "Breath"),
            Control { key: "palette", label: "Ice colours", group: "Colour", help: "Ice ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let stiff = pose! { turn: 0.9, crouch: 1, fx: -6, fy: -15, bx: 7, by: -15, ffx: -2, fbx: 3 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, pose! { ..stiff, crouch: 2 }),
            key(0.22, stiff.clone()),
            key(1.0, stiff.clone()),
            key_how(1.0, pose! { ..stiff, crouch: 2 }, "snap"),
            key(1.22, stiff.clone()),
            key(2.0, pose! { ..stiff, crouch: 2 }),
        ]),
        ..Act::DEFAULT
    }
}

const SHIVER: f64 = 1.0;
fn since(t: f64) -> f64 {
    ((t % SHIVER) + SHIVER) % SHIVER
}
/// The effect draws the whole (chilled, shivering) body, so the stand-in is hidden throughout.
pub fn actor_alpha(_t: f64, _o: &Opts) -> f64 {
    0.0
}
fn shake(t: f64) -> f64 {
    if since(t) < 0.22 {
        if (t * 50.0).floor() % 2.0 != 0.0 {
            1.0
        } else {
            -1.0
        }
    } else {
        0.0
    }
}

// the floor frost sways `FROST_SWAY`; the cold light round the body (no pixels of its own, so the frost's glow scales
// it): radius, strength
const FROST_SWAY: f64 = 3.5;
const COLD_GLOW: [f64; 4] = [30.0, 0.2, 0.12, 0.45];
// the snow above the head and shoulders, and the shiver's sparkle arm
const SNOW_LIFT: f64 = 2.0;
const SHIVER_SPARK: f64 = 3.0;
// the emitting pixels that size the halo's reach (fitted to `check --extremes`): the floor frost, the icicles, the shiver's sparkle
const FROST_PX: f64 = 33.0;
const ICICLE_PX: f64 = 2.5;
const SPARK_PX: f64 = 4.0;
// breath puffs start `BREATH_AT` into the shiver, `BREATH_STEP` apart, live `BREATH_LIFE`, drift (speed, drag), rise
// (speed, push, drag), a puff `BREATH_STEP_Y` higher each, its radius `.0 + .1 * sqrt(age)`
const BREATH_AT: f64 = 0.35;
const BREATH_STEP: f64 = 0.05;
const BREATH_LIFE: f64 = 0.65;
const BREATH_DRIFT: (f64, f64) = (16.0, 2.2);
const BREATH_RISE: (f64, f64, f64) = (6.0, 3.0, 1.0);
const BREATH_STEP_Y: f64 = 0.5;
const BREATH_R: (f64, f64) = (0.8, 2.4);
// snow falls from `SNOW_FROM` over the feet's top by 14 a second, within `SNOW_X` across, `SNOW_SWAY` swaying, until
// `SNOW_TO` over them; lives (min, max)
const SNOW_LIFE: (f64, f64) = (1.2, 1.8);
const SNOW_X: f64 = 14.0;
const SNOW_SWAY: f64 = 1.5;
const SNOW_FROM: f64 = 16.0;
const SNOW_FALL: f64 = 14.0;
const SNOW_TO: f64 = 2.0;
// the shiver flings flakes for `FLAKE_TIME`: start (across, spread), speed (across, up), gravity, start height spread
const FLAKE_TIME: f64 = 0.5;
const FLAKE_X: (f64, f64) = (6.0, 6.0);
const FLAKE_VX: (f64, f64) = (20.0, 30.0);
const FLAKE_VY: (f64, f64) = (20.0, 30.0);
const FLAKE_G: f64 = 300.0;
const FLAKE_Y: f64 = 3.0;

// the shivering body and what grows on it (ferns, snow, icicles, drops), the breath, falling snow and flung flakes,
// the frost on the floor, and the cold light
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (shiver, frost) = (o.num("shiver"), o.num("frost") + FROST_SWAY + 2.0);
    let body = sweep(actor_box(a).grow(SNOW_LIFT), [-shiver, shiver], [0.0; 2]);
    let mouth = sweep(
        bounds::reach(0.0, 0.0, BREATH_R.0 + BREATH_R.1),
        [a.x - shiver + 1.0, a.x + a.w + shiver + 1.0 + travel_span([BREATH_DRIFT.0; 2], 0.0, BREATH_DRIFT.1, BREATH_LIFE)[1] + o.num("breath")],
        [a.y - travel_span([BREATH_RISE.0; 2], BREATH_RISE.1, BREATH_RISE.2, BREATH_LIFE)[1] - o.num("breath") * BREATH_STEP_Y, a.y + a.h],
    );
    let snow = rect([-SNOW_X - SNOW_SWAY - 1.0, SNOW_X + SNOW_SWAY + 1.0], [a.y - SNOW_FROM - 1.0, a.y + SNOW_TO + 1.0]);
    let (fx, fy) = (FLAKE_X.0 + FLAKE_X.1 + (FLAKE_VX.0 + FLAKE_VX.1) * FLAKE_TIME, FLAKE_VY.0 + FLAKE_VY.1);
    let up = travel_span([-fy, -FLAKE_VY.0], FLAKE_G, 0.0, FLAKE_TIME);
    let flakes = rect([-fx - 1.0, fx + 1.0], [a.y + up[0] - 1.0, a.y + FLAKE_Y + up[1] + 1.0]);
    let spark = sweep(sparkle_reach(0.0, 0.0, SHIVER_SPARK), [a.x + js::round(a.w * 0.3) - shiver, a.x + js::round(a.w * 0.3) + shiver], [a.y + 4.0, a.y + 4.0]);
    let floor = rect([-frost, frost], [-2.0, 4.0]);
    body.union(mouth)
        .union(snow)
        .union(flakes)
        .union(spark)
        .union(halo_reach(spark, SPARK_PX, o.num("breath_glow")))
        .union(halo_reach(body, ICICLE_PX * o.num("icicles"), o.num("icicles_glow")))
        .union(floor)
        .union(halo_reach(floor, FROST_PX, o.num("frost_glow")))
        .union(glow_reach(0.0, a.y + a.h * COLD_GLOW[3], COLD_GLOW[0], (COLD_GLOW[1] + COLD_GLOW[2]) * o.num("frost_glow")))
}

struct Icicle {
    x: f64,
    y: f64,
    len: f64,
    phase: f64,
    period: f64,
}
struct Plan {
    ferns: Vec<[f64; 3]>,
    icicles: Vec<Icicle>,
    snow: Vec<[f64; 3]>,
    mouth: [f64; 2],
}

// worked out once per character (JS caches it per mask and seed)
fn plan(a: &Actor, seed: f64, nf: usize, flen: usize, nic: usize) -> Plan {
    let s = shape(a);
    let (h, w) = (s.h, s.w);
    let r = Rng::new(seed * 11.0 + 1.0);
    // ferns: a stem walking in from an edge with fronds branching off it at alternate sides
    let mut ferns = Vec::new();
    let mut roots: Vec<[f64; 3]> = s.side.iter().filter(|p| p[1] > h * 0.2 && p[1] < h * 0.85).copied().collect();
    v8_sort(&mut roots, |_, _| r.next() - 0.5);
    roots.truncate(nf);
    for (i, &[x0, y0, dir]) in roots.iter().enumerate() {
        let i = i as f64;
        let mut x = x0;
        let mut y = y0;
        let mut ang = if dir < 0.0 { -0.5 } else { PI + 0.5 };
        ang += r.range(-0.4, 0.4);
        for st in 0..flen {
            let sf = st as f64;
            x += js::cos(ang) * 1.1;
            y += js::sin(ang) * 1.1;
            let px = js::round(x);
            let py = js::round(y);
            if !s.on(px, py) {
                break;
            }
            ferns.push([px, py, sf / flen as f64, i]);
            if st % 2 == 1 {
                for side in [-1.0, 1.0] {
                    let ba = ang + side * 1.05;
                    let l = 1.0 + js::round(r.range(0.0, 2.0) * (1.0 - sf / flen as f64));
                    let mut k = 1.0;
                    while k <= l {
                        let bx = js::round(x + js::cos(ba) * k);
                        let by = js::round(y + js::sin(ba) * k);
                        if s.on(bx, by) {
                            ferns.push([bx, by, (sf + k * 0.6) / flen as f64, i]);
                        }
                        k += 1.0;
                    }
                }
            }
            ang += r.range(-0.25, 0.25);
        }
    }
    // icicles under the hair tips, the jaw and the hands: bottom edges with clear space under them
    let clear = |x: f64, y: f64| {
        let mut n = 0.0;
        while n < 7.0 && y + 1.0 + n < h && !s.on(x, y + 1.0 + n) {
            n += 1.0;
        }
        n
    };
    let hangs: Vec<[f64; 3]> = s
        .body
        .iter()
        .filter(|&&[x, y]| !s.on(x, y + 1.0) && s.on(x, y - 1.0) && y < h * 0.72 && y > 4.0)
        .map(|&[x, y]| [x, y, clear(x, y)])
        .filter(|p| p[2] >= 4.0)
        .collect();
    let best = |f: &dyn Fn(f64, f64) -> bool, asc: bool| -> Option<[f64; 3]> {
        let mut l: Vec<[f64; 3]> = hangs.iter().filter(|p| f(p[0], p[1])).copied().collect();
        l.sort_by(|p, q| (if asc { p[0] - q[0] } else { q[0] - p[0] }).partial_cmp(&0.0).unwrap());
        l.first().copied()
    };
    let picks = [
        best(&|_, y| y < h * 0.36, true),
        best(&|_, y| y < h * 0.36, false),
        best(&|x, y| y >= h * 0.36 && y < h * 0.5 && x < w / 2.0, false),
        best(&|x, y| y >= h * 0.36 && y < h * 0.5 && x >= w / 2.0, true),
        best(&|x, y| y >= h * 0.5 && x < w / 2.0, true),
        best(&|x, y| y >= h * 0.5 && x >= w / 2.0, false),
    ];
    let icicles = picks
        .iter()
        .flatten()
        .take(nic)
        .enumerate()
        .map(|(i, &[x, y, c])| {
            let len = js::min(c - 1.0, r.range(3.0, 5.5));
            let phase = r.next();
            Icicle { x, y: y + 1.0, len, phase, period: if i % 2 != 0 { 1.0 } else { 2.0 } }
        })
        .collect();
    // snow ledges: the upward edges of the head and the shoulders
    let snow = s.up.iter().filter(|p| p[1] < h * 0.6).map(|&[x, y]| [x, y, 1.0 + if rand!(x, seed, 3) < 0.45 { 1.0 } else { 0.0 }]).collect();
    let e = eyes(a);
    let mouth = if e.len() == 2 { [(e[0].x1 + e[1].x0 + 1.0) / 2.0, js::max(e[0].y1, e[1].y1) + 2.0] } else { [w / 2.0, h * 0.38] };
    Plan { ferns: ferns.into_iter().map(|[x, y, u, _]| [x, y, u]).collect(), icicles, snow, mouth }
}

// frost on the floor round the feet: a white crust, a pale bloom under it, its edge creeping out and back
fn frost(p: &mut Painter, c: &[u32], t: f64, reach: f64) {
    let mut x = -reach.ceil() - 1.0;
    while x <= reach + 1.0 {
        let q = (x + 0.5).abs() / reach;
        let h = rand!(x, 17);
        let k = 1.0 - q * q;
        if q <= 1.0 + h * 0.15 {
            let tw = js::sin((t / D) * TAU * 2.0 + rand!(x, 3) * TAU) > 0.94;
            p.px(x, 0.0, if tw || h < 0.3 { c[7] } else if q > 0.85 { c[5] } else { c[6] });
            if h < 0.3 * k {
                p.px(x, -1.0, c[6]);
            }
            let mut j = 1.0;
            while j <= 1.0 + js::round(2.0 * k) {
                p.dot(x, j, if j == 1.0 { c[5] } else { c[4] }, (1.05 - j / 4.0) * 0.85);
                j += 1.0;
            }
        }
        x += 1.0;
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let reach = o.num("frost") + FROST_SWAY * js::sin((t / D) * TAU);
    p.glowing(o.num("frost_glow"), |p| frost(p, &c, t, reach));
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let a = o.actor().unwrap();
    let s = shape(a);
    let h = s.h;
    let seed = o.num("seed");
    let pl = plan(a, seed, o.num("ferns") as usize, o.num("fern_len") as usize, o.num("icicles") as usize);
    let dx = shake(t) * o.num("shiver");
    let chill = o.num("chill");
    let ph = since(t);
    let xx = |mx: f64| a.x + mx + dx;
    let yy = |my: f64| a.y + my;
    // the body, chilled: its colours pulled toward ice; the rim frosted and lit
    for &[mx, my] in &s.body {
        let col = color_at(a, mx, my);
        let ice = c[clamp(1.0 + js::round(luma(col) * 5.6), 1.0, 7.0) as usize];
        let rim = !s.on(mx - 1.0, my) || !s.on(mx, my - 1.0) || !s.on(mx + 1.0, my);
        p.px(
            xx(mx),
            yy(my),
            if rim && luma(col) < 0.3 {
                if my < h * 0.5 || !s.on(mx - 1.0, my) {
                    c[5]
                } else {
                    c[3]
                }
            } else {
                mix(col, ice, chill)
            },
        );
    }
    // frost ferns creeping in from the outline; each shiver cracks most of it off and it creeps back
    let grow = 0.2 + 0.65 * smooth(0.05, 0.95, ph);
    for &[x, y, u] in &pl.ferns {
        if u < grow {
            p.px(xx(x), yy(y), if u > grow - 0.1 { WHITE } else if rand!(x, y, 5) < 0.5 { c[6] } else { c[5] });
        }
    }
    // snow settled on the head and shoulders
    for &[x, y, d] in &pl.snow {
        p.px(xx(x), yy(y) - 1.0, c[7]);
        if d > 1.0 {
            p.px(xx(x), yy(y) - 2.0, if rand!(x, y, 9) < 0.5 { c[7] } else { c[6] });
        }
    }
    // icicles hanging under the chin, hands and hair: they grow, a drop gathers and falls, they shrink back
    p.glowing(o.num("icicles_glow"), |p| {
        for ic in &pl.icicles {
            let per = ic.period;
            let u = ((t / per + ic.phase) % 1.0 + 1.0) % 1.0;
            let l = ic.len * (0.55 + 0.45 * smooth(0.0, 0.7, u));
            let x = xx(ic.x);
            let y0 = yy(ic.y);
            let mut j = 0.0;
            while j < l {
                let v = j / l;
                p.px(x, y0 + j, if v > 0.75 { WHITE } else if v < 0.3 { c[7] } else { c[6] });
                if v < 0.5 {
                    p.px(x + 1.0, y0 + j, c[4]);
                }
                j += 1.0;
            }
            // the drop: it swells at the tip, lets go and falls to the floor
            if u > 0.7 && u < 0.86 {
                p.px(x, y0 + l, c[6]);
            } else if u >= 0.86 {
                let f = (u - 0.86) * per;
                let y = y0 + l + 0.5 * 760.0 * f * f;
                if y < -1.0 {
                    p.px(x, y, c[6]);
                    p.px(x, y - 1.0, c[5]);
                }
            }
        }
    });
    // breath steaming from the mouth between shivers
    let [mx0, my0] = pl.mouth;
    p.on(Layer::Front);
    for i in 0..o.num("breath") as usize {
        let i = i as f64;
        let age = ph - BREATH_AT - i * BREATH_STEP;
        if age < 0.0 || age > BREATH_LIFE {
            continue;
        }
        let u = age / BREATH_LIFE;
        let x = xx(mx0) + 1.0 + travel(BREATH_DRIFT.0, 0.0, BREATH_DRIFT.1, age) + i;
        let y = yy(my0) - travel(BREATH_RISE.0, BREATH_RISE.1, BREATH_RISE.2, age) - i * BREATH_STEP_Y;
        let rad = BREATH_R.0 + BREATH_R.1 * u.sqrt();
        p.disc(x, y, rad, c[7], 0.5 * (1.0 - u) * js::min(1.0, u * 8.0));
        p.disc(x - rad * 0.2, y - rad * 0.3, rad * 0.5, WHITE, 0.4 * (1.0 - u));
    }
    // snow falling and settling; flakes flung off by the shiver
    p.on(Layer::Base);
    cycle(t, D, o.num("snow") as usize, seed + 2.0, |r: &Rng| r.range(SNOW_LIFE.0, SNOW_LIFE.1), |age, _life, r, _| {
        let x0 = r.range(-SNOW_X, SNOW_X);
        let x = x0 + js::sin(age * 3.0 + r.next() * TAU) * SNOW_SWAY;
        let y = a.y - SNOW_FROM + age * SNOW_FALL;
        if y > a.y + SNOW_TO {
            return;
        }
        p.dot(x, y, if r.next() < 0.5 { WHITE } else { c[6] }, js::min(1.0, age * 4.0));
    });
    if ph < FLAKE_TIME {
        for i in 0..o.num("flakes") as usize {
            let side = if i % 2 != 0 { 1.0 } else { -1.0 };
            let vx = side * (FLAKE_VX.0 + FLAKE_VX.1 * rand!(i, 4));
            let vy = -(FLAKE_VY.0 + FLAKE_VY.1 * rand!(i, 5));
            let x = side * (FLAKE_X.0 + FLAKE_X.1 * rand!(i, 6)) + vx * ph;
            let y = a.y + FLAKE_Y * rand!(i, 7) + vy * ph + 0.5 * FLAKE_G * ph * ph;
            p.dot(x, y, if i % 3 != 0 { c[6] } else { WHITE }, 1.2 - ph * 2.0);
        }
    }
    if ph < 0.25 {
        p.glowing(o.num("breath_glow"), |p| sparkle(p, xx(js::round(s.w * 0.3)), yy(4.0), js::round(SHIVER_SPARK * (1.0 - ph / 0.25)), c[6], c[5], 0.0));
    }
    // cold light: off the body, lifting with each shiver
    p.glow(0.0, a.y + h * COLD_GLOW[3], COLD_GLOW[0], c[4], (COLD_GLOW[1] + COLD_GLOW[2] * js::exp(-ph / 0.2)) * o.num("frost_glow"));
}
