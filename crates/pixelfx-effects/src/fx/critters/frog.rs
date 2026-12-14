use super::lib_::{shadow, shift, spring, toss, Cells, Grid, Swarm};
use pixelfx::core::bounds::{ellipse_reach, halo_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Frog",
        desc: "A frog puffs its throat, blinks, crouches and leaps to snap a buzzing fly out of the air, then lands with a squash and a puff of dust, gulps and settles.",
        tags: &["critter", "frog", "animal", "hop", "ground", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0a160c", "#173a18", "#256024", "#3a8a2e", "#62b440", "#a8e070", "#e8ffc0"],
            "belly": ["#5e5a24", "#bdb45a", "#efe9a8"],
            "hop": 1,
            "puff": 1,
            "buzz": 1,
            "fly_glow": 1,
            "dust": 18,
            "grit": 8,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "hop", label: "Leap height", group: "Body", help: "How high it leaps for the fly.", kind: ControlKind::Num { min: 0.4, max: 1.8, step: 0.05 } },
            Control { key: "puff", label: "Throat puff", group: "Body", help: "How far the throat swells.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control { key: "buzz", label: "Fly wander", group: "Fly", help: "How widely the fly buzzes about.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("fly_glow", "Fly"),
            Control { key: "dust", label: "Landing dust", group: "Dust", help: "Puffs of dust thrown out on landing.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "grit", label: "Grit", group: "Dust", help: "Specks of grit bouncing off the floor.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "palette", label: "Skin palette", group: "Colour", help: "Skin colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "belly", label: "Belly palette", group: "Colour", help: "Belly and throat colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.6;
const T_CROUCH: f64 = 0.95;
const T_UP: f64 = 1.2;
const T_LAND: f64 = 1.62;
const T_SNAP: f64 = 1.4;
const T_BACK: f64 = 1.95;
const G: f64 = 1000.0;
fn hop(k: f64) -> f64 {
    (G * js::pow(T_LAND - T_UP, 2.0)) / 8.0 * k
}
const CELLS: Cells = Cells::new(-22.0, -40.0, 44, 44);
// the body is shaded inside this box (x0, y0, x1, y1); nothing else of it (legs, sac, outline) reaches higher
const SHADE: [f64; 4] = [-15.0, -22.0, 15.0, 1.0];
// the fly hovers over HOME = [x, x wander, y, y wander] and flies in from IN_FROM, wobbling IN_WOBBLE; the tongue
// leaves the frog at (TONGUE_X, TONGUE_Y above its body)
const HOME: [f64; 4] = [16.0, 6.0, -40.0, 3.0];
const IN_FROM: [f64; 2] = [-52.0, -46.0];
const IN_WOBBLE: f64 = 1.5;
// the fly's pixels and wings
const FLY_PX: f64 = 4.0;
const TONGUE_X: f64 = 11.0;
const TONGUE_Y: f64 = -8.0;
// dust along the floor: it starts DUST_X0 out, spreads at a speed in DUST_V (slowing over 1/DUST_SLOW s), rises at a
// rate in DUST_RISE from DUST_Y above the floor, lives DUST_LIFE, is DUST_SIZE big
const DUST_X0: f64 = 7.0;
const DUST_V: [f64; 2] = [24.0, 70.0];
const DUST_SLOW: f64 = 3.5;
const DUST_Y: f64 = 1.5;
const DUST_RISE: [f64; 2] = [1.0, 5.0];
const DUST_LIFE: [f64; 2] = [0.6, 1.1];
const DUST_SIZE: [f64; 2] = [2.2, 4.2];
// grit bouncing off the floor: x spread, speed, gravity, floor, life
const GRIT_X: f64 = 8.0;
const GRIT_VX: f64 = 40.0;
const GRIT_VY: [f64; 2] = [30.0, 70.0];
const GRIT_G: f64 = 700.0;
const GRIT_FLOOR: f64 = -0.5;
const GRIT_LIFE: f64 = 0.7;

// the frog over its leap, the fly and the tongue that snaps it, the dust and grit it kicks up, the shadow
fn extent(o: &Opts) -> Extent {
    let (hk, buzz) = (o.num("hop"), o.num("buzz"));
    let up = hop(hk);
    let cells = CELLS.extent();
    let body = sweep(Extent { t: cells.t.min(1.0 - SHADE[1]), ..cells }, [0.0; 2], [js::round(-up), 0.0]);
    // the fly lives between where it flies in from and where it hovers
    let home = [[HOME[0] - HOME[1] * buzz, HOME[0] + HOME[1] * buzz], [HOME[2] - HOME[3] * buzz, HOME[2] + HOME[3] * buzz]];
    let fly = rect([IN_FROM[0].min(home[0][0]), home[0][1]], [IN_FROM[1].min(home[1][0]) - IN_WOBBLE, IN_FROM[1].max(home[1][1]) + IN_WOBBLE]);
    let tongue = rect([TONGUE_X.min(home[0][0]), TONGUE_X.max(home[0][1])], [home[1][0].min(-up + TONGUE_Y), home[1][1].max(TONGUE_Y + 1.0)]);
    // a fly is a pair of pixels and wings, with the light they throw; the tongue's tip a circle of 1.4
    let flies = fly.grow(1.5).union(halo_reach(fly.grow(1.5), FLY_PX, o.num("fly_glow"))).union(tongue.grow(2.5));
    let reach = DUST_X0 + DUST_V[1] / DUST_SLOW;
    let size = DUST_SIZE[1];
    // a puff of dust is a disc of up to 1.6 its size (flag BIG), the second 5% of a radius off
    let dust = rect([-reach, reach], [-DUST_Y - DUST_RISE[1] * DUST_LIFE[1], -DUST_Y]).grow(size * 1.6 * 1.05 + 0.5);
    let mut e = body.union(flies).union(dust).union(ellipse_reach(0.0, -0.2, 13.0, 1.6));
    if o.num("grit") >= 1.0 {
        let grit = pixelfx::core::fly_box(0.0, -1.0, [-GRIT_VX, GRIT_VX], [-GRIT_VY[1], -GRIT_VY[0]], GRIT_G, 0.0, GRIT_LIFE);
        e = e.union(Extent { b: grit.b.min(GRIT_FLOOR), l: grit.l + GRIT_X, r: grit.r + GRIT_X, ..grit }.grow(1.0));
    }
    e
}

struct Pose {
    by: f64,
    rot: f64,
    sq: f64,
    leg: f64,
    throat: f64,
    shut: bool,
    air: bool,
}
// the pose at loop time t: lift off the floor, nose tilt, squash, hind legs out, throat puffed, eye shut
fn pose(t: f64, hk: f64, puff: f64) -> Pose {
    let (mut by, mut leg, mut throat, mut shut) = (0.0, 0.0, 0.0, false);
    let (rot, sq);
    let age = wrap(t - T_LAND, D);
    for [a, b] in [[0.05, 0.45], [0.5, 0.85], [1.75, 1.95]] {
        if t > a && t < b {
            throat = js::pow(js::sin(PI * ((t - a) / (b - a))), 0.7) * (if a > 1.0 { 0.6 } else { 1.0 }) * puff;
        }
    }
    if t > 0.88 && t < 0.95 {
        shut = true;
    }
    if (T_CROUCH..T_UP).contains(&t) {
        let u = ease::in_out_sine(seg(t, T_CROUCH, T_UP));
        sq = -0.18 * u;
        rot = -0.12 * u;
    } else if (T_UP..T_LAND).contains(&t) {
        let q = (t - T_UP) / (T_LAND - T_UP);
        by = -hop(hk) * 4.0 * q * (1.0 - q);
        rot = lerp(0.42, -0.25, q);
        sq = lerp(0.18, 0.02, js::min(1.0, q * 2.0));
        leg = if q < 0.75 { 1.0 } else { 1.0 - (q - 0.75) / 0.25 };
    } else {
        sq = -0.24 * spring(age, 2.4, 6.5);
        rot = -0.08 * js::exp(-age * 6.0);
    }
    Pose { by, rot, sq, leg, throat, shut, air: (T_UP..T_LAND).contains(&t) }
}
// the fly: buzzing a little loop over the frog, snapped up at T_SNAP, buzzing back in from the side at T_BACK
fn fly(t: f64, buzz: f64) -> Option<[f64; 2]> {
    if t > T_SNAP && t < T_BACK {
        return None;
    }
    let a = (t / D) * TAU * 3.0;
    let home = [HOME[0] + HOME[1] * buzz * js::sin(a), HOME[2] + HOME[3] * buzz * js::sin(2.0 * a)];
    let inn = wrap(t - T_BACK, D);
    if inn < 0.45 {
        let u = ease::out_cubic(inn / 0.45);
        return Some([lerp(IN_FROM[0], home[0], u), lerp(IN_FROM[1], home[1], u) + js::sin(inn * 30.0) * IN_WOBBLE]);
    }
    Some(home)
}

fn in_body(x: f64, y: f64) -> bool {
    js::pow((x + 1.0) / 10.5, 2.0) + js::pow((y + 7.0) / 6.0, 2.0) <= 1.0 || js::pow((x - 6.0) / 6.2, 2.0) + js::pow((y + 8.6) / 4.8, 2.0) <= 1.0
}
fn in_eye(x: f64, y: f64) -> bool {
    js::pow(x - 5.5, 2.0) + js::pow(y + 13.2, 2.0) <= js::pow(3.2, 2.0)
}

fn frog(g: &mut Grid, c: &[u32], bl: &[u32], pz: &Pose) {
    let eye = ramp(&["#3a2a08", "#c89420", "#ffd860"]);
    g.clear();
    let cs = js::cos(pz.rot);
    let sn = js::sin(pz.rot);
    let sx = 1.0 + pz.sq * -0.6;
    let sy = 1.0 + pz.sq;
    // into the frog's own frame: centred on its body, turned with it, squashed with it
    let local = |x: f64, y: f64| {
        let dx = x;
        let dy = y + 7.0;
        [(dx * cs + dy * sn) / sx, (-dx * sn + dy * cs) / sy - 7.0]
    };
    // the body and head: lit on top, a pale belly, dark spots on the back
    let lit = |x: f64, y: f64, k: f64| in_body(-4.0 + (x + 4.0) / k, -13.0 + (y + 13.0) / k);
    g.shade(SHADE[0], SHADE[1], SHADE[2], SHADE[3], |x, y, _| {
        let [u, v] = local(x, y);
        if !in_body(u, v) && !in_eye(u, v) {
            return 0;
        }
        if in_eye(u, v) {
            let d = js::hypot(u - 5.5, v - -13.2);
            if pz.shut {
                return if v < -13.2 { c[4] } else { c[3] };
            }
            if (v + 13.0).abs() < 0.7 && (u - 6.0).abs() < 1.8 {
                return c[0];
            }
            if u < 4.7 && v < -14.0 {
                return eye[2];
            }
            return if d < 2.4 { eye[1] } else { eye[0] };
        }
        if v > -5.0 && u > -6.0 {
            return if v > -3.0 { bl[1] } else { bl[2] };
        }
        for [px, py, r] in [[-5.0, -10.0, 1.6], [0.0, -11.5, 1.3], [-8.0, -7.0, 1.2], [3.0, -12.5, 0.9]] {
            if js::hypot(u - px, v - py) < r {
                return c[2];
            }
        }
        if !in_body(u + 2.0, v + 2.4) {
            return c[2];
        }
        if lit(u, v, 0.5) {
            c[5]
        } else if lit(u, v, 0.8) {
            c[4]
        } else {
            c[3]
        }
    });
    // hind leg: a thigh folded at the rump, or kicked out straight when it leaps
    let mut legs: Vec<Vec<[f64; 2]>> = Vec::new();
    if pz.leg < 0.5 {
        g.ellipse(
            -7.5,
            -4.5 + (1.0 - sy) * 3.0,
            5.0,
            3.6,
            |nx: f64, ny: f64| {
                if nx * -0.6 + ny * -0.8 > 0.35 {
                    c[4]
                } else if ny > 0.4 {
                    c[2]
                } else {
                    c[3]
                }
            },
            1.0,
        );
        legs.push(vec![[-4.0, -1.5], [-9.0, -1.0], [-3.0, -0.5], [4.0, -0.5]]);
    } else {
        let ex = -8.0 - 10.0 * pz.leg;
        let ey = 4.0 + 6.0 * pz.leg;
        legs.push(vec![[-6.0, -5.0], [-10.0, 0.0], [ex, ey], [ex - 5.0, ey + 2.0]]);
    }
    for l in &legs {
        // a tapering tube: a thick thigh, a thinner shin, a long foot; lit along its top
        g.tube(
            l,
            |u: f64| lerp(2.0, 0.7, u),
            |u: f64, v: f64| {
                if v > 0.55 {
                    c[2]
                } else if u > 0.66 {
                    c[3]
                } else {
                    c[4]
                }
            },
            1.0,
        );
        // webbed toes spread at the end of the foot
        let [fx, fy] = l[l.len() - 1];
        let [px, py] = l[l.len() - 2];
        let dx = fx - px;
        let dy = fy - py;
        let h = js::hypot(dx, dy);
        let ln = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
        for k in [-1.0, 0.0, 1.0] {
            g.line(fx, fy, fx + (dx / ln) * 2.0 - (dy / ln) * k * 1.6, fy + (dy / ln) * 2.0 + (dx / ln) * k * 1.6, c[3], 1.0);
        }
    }
    // glint in the eye, the mouth line
    if !pz.shut {
        let (gx, gy) = (4.6, -14.4);
        let x = gx * cs - (gy + 7.0) * sn * 1.0;
        let y = gx * sn + (gy + 7.0) * cs - 7.0;
        g.set(x, y, c[6], 1.0, 0.0);
    }
    for u in 3..=11 {
        let u = u as f64;
        let v = -7.8 + (u - 3.0) * 0.05;
        let x = (u * sx) * cs - ((v + 7.0) * sy) * sn;
        let y = (u * sx) * sn + ((v + 7.0) * sy) * cs - 7.0;
        g.set(x, y, c[1], 1.0, 0.0);
    }
    // the front leg props it up, or tucks in when it leaps
    let fl = if pz.air { [[7.0, -4.0], [9.0, -1.0]] } else { [[7.0, -4.0], [8.0, -0.5]] };
    g.line(fl[0][0], fl[0][1], fl[1][0], fl[1][1], c[3], 1.0);
    g.set(fl[1][0] + 1.0, fl[1][1], c[3], 1.0, 0.0);
    g.set(fl[1][0] - 1.0, fl[1][1], c[3], 1.0, 0.0);
    // the throat sac swells into a glossy bubble under the chin
    if pz.throat > 0.05 {
        let r = 0.8 + 2.8 * pz.throat;
        let cx = 7.0;
        let cy = -5.2 + r * 0.25;
        let sac = mix(bl[2], c[5], 0.4);
        g.ellipse(
            cx,
            cy,
            r * 1.1,
            r,
            |nx: f64, ny: f64| {
                if nx * -0.6 + ny * -0.8 > 0.55 {
                    bl[2]
                } else if ny > 0.5 {
                    bl[1]
                } else {
                    sac
                }
            },
            0.9,
        );
        g.set(cx - r * 0.4, cy - r * 0.45, c[6], 1.0, 0.0);
    }
    g.outline(c[0], 1.0);
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let tongue_c = hex("#e8607a");
    let fly_c = hex("#141018");
    let wings = hex("#c8d0e0");
    let dust = hex("#8a7f92");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let bl = fit(&o.ramp("belly"), 3);
    let (hk, buzz) = (o.num("hop"), o.num("buzz"));
    let pz = pose(t, hk, o.num("puff"));
    let mut g = CELLS.grid();
    frog(&mut g, &c, &bl, &pz);
    g.draw(p, 1.0, 0.0, js::round(pz.by));
    // the tongue whips out to the fly and back
    let ts = (t - T_SNAP + 0.06) / 0.14;
    if ts > 0.0 && ts < 1.0 {
        let f = fly(T_SNAP - 0.001, buzz).unwrap();
        let e = js::sin(PI * ts);
        let mx = TONGUE_X;
        let my = pz.by + TONGUE_Y;
        let x1 = lerp(mx, f[0], e);
        let y1 = lerp(my, f[1], e);
        p.line(mx, my, x1, y1, tongue_c, 1.0);
        p.line(mx, my + 1.0, x1, y1 + 1.0, mix(tongue_c, c[0], 0.4), 1.0);
        p.circle(x1, y1, 1.4, tongue_c, 1.0);
    }
    // the fly, buzzing
    if let Some(f) = fly(t, buzz) {
        let flap = js::sin(t * 90.0) > 0.0;
        p.glowing(o.num("fly_glow"), |p| {
            p.px(f[0], f[1], fly_c);
            p.px(f[0] + 1.0, f[1], fly_c);
            p.dot(f[0], f[1] - (if flap { 1.0 } else { 0.0 }), wings, 0.8);
            p.dot(f[0] + 1.0, f[1] - (if flap { 0.0 } else { 1.0 }), wings, 0.8);
        });
    }
    // dust thrown out along the floor as it takes off and lands, and grit bouncing
    let mut sw = Swarm::new();
    sw.begin(t);
    for (t0, n, pow) in [(T_UP, 7, 0.6), (T_LAND, o.num("dust") as usize, 1.0)] {
        let age = wrap(t - t0, D);
        for i in 0..n {
            let r = rng!(seed, i, t0 * 100.0);
            let l = r.range(DUST_LIFE[0], DUST_LIFE[1]) * pow;
            if age > l {
                continue;
            }
            let s = r.sign();
            let v = r.range(DUST_V[0], DUST_V[1]) * pow;
            let x = s * (DUST_X0 + (v / DUST_SLOW) * (1.0 - js::exp(-age * DUST_SLOW)));
            let y = -DUST_Y - r.range(DUST_RISE[0], DUST_RISE[1]) * age;
            let size = r.range(DUST_SIZE[0], DUST_SIZE[1]) * (0.65 + 0.35 * pow);
            sw.add(P::SMOKE, x, y, 0.0, 0.0, age, l, dust, size, 2, 0.0);
        }
        if pow == 1.0 {
            for i in 0..o.num("grit") as usize {
                let r = rng!(seed, i, 909);
                let bx = r.range(-GRIT_X, GRIT_X);
                let bvx = r.range(-GRIT_VX, GRIT_VX);
                let bvy = -r.range(GRIT_VY[0], GRIT_VY[1]);
                let b = toss(bx, -1.0, bvx, bvy, age, GRIT_G, GRIT_FLOOR);
                if age < GRIT_LIFE {
                    p.dot(b.x, b.y, if i % 2 != 0 { hex("#6a6074") } else { hex("#9a90a4") }, if b.landed { 1.4 - age * 2.0 } else { 1.0 });
                }
            }
        }
    }
    sw.draw(p, None);
}

pub fn draw_back(p: &mut Painter, time: f64, o: &Opts) {
    let t = shift(time, D, o.num("seed"));
    let c = fit(&o.ramp("palette"), 7);
    let hk = o.num("hop");
    let pz = pose(t, hk, o.num("puff"));
    let hgt = clamp01(-pz.by / hop(hk));
    shadow(p, 0.0, -0.2, 13.0 * (1.0 - 0.35 * hgt), 1.6, c[0], 0.6 - 0.3 * hgt);
}
