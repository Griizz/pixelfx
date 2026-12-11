// The stream's build (a white core banded out to darker edges, surges running along it, light down its length, a
// flare where it leaves the source) follows Sprite Fusion's open-source energy beam
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, bead_reach};
use pixelfx::core::bounds::{glow_reach, reach, rect, sweep};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Water jet",
        desc: "A pressurised stream blasts right: a tight glassy rod with surges running down it that swells, roughens, bends under its weight and breaks into chunks, spray and mist.",
        tags: &["water", "jet", "stream", "hose", "spray", "directional", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "length": 118,
            "thickness": 1,
            "droop": 1,
            "turbulence": 1,
            "beads": 6,
            "spray": 70,
            "mist": 12,
            "glow": 1,
            "seed": 3
        }"##,
        steps: &[("thickness", Step::Num(0.05)), ("droop", Step::Num(0.05)), ("turbulence", Step::Num(0.05)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "length", label: "Length", group: "Stream", help: "How far the stream reaches before it breaks apart.", kind: ControlKind::Num { min: 50.0, max: 140.0, step: 1.0 } },
            Control { key: "thickness", label: "Thickness", group: "Stream", help: "How thick the stream is.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "droop", label: "Droop", group: "Stream", help: "How far the stream bends down under its weight.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "turbulence", label: "Roughness", group: "Stream", help: "How ragged the edges of the stream get.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "beads", label: "Beads", group: "Spray", help: "Beads strung out where the stream pinches apart.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "spray", label: "Spray", group: "Spray", help: "Drops shed from the stream and torn off its end.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "mist", label: "Mist", group: "Spray", help: "Mist blooming off the end.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glow", label: "Glow", group: "Water", help: "Strength of the light down the core.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Water colours", group: "Water", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 1.0;
const G: f64 = 520.0;
const SPEED: f64 = 260.0;
/// the stream's droop at its end (times `droop`), its width (base, growth), the swell of a surge and the roughness of
/// its edge (in cells)
const DROOP: f64 = 9.0;
const THICK: [f64; 2] = [2.6, 5.4];
const SURGE: f64 = 1.4;
const ROUGH: f64 = 2.2;
/// the nozzle: the flare's radius, its ring of dots, lights (radius, strength): its glow and its white heart
const NOZZLE_R: f64 = 4.4;
const NOZZLE_RING: f64 = 5.2;
const NOZZLE_LIGHT: (f64, f64) = (24.0, 0.6);
const NOZZLE_FLARE: (f64, f64) = (8.0, 0.4);
/// the beads: where they start (of the length), the run they race over, how far past the end they are drawn, and the
/// sag past the end (distance, drop)
const BEADS_AT: f64 = 0.82;
const BEADS_SPAN: f64 = 78.0;
const BEADS_AHEAD: f64 = 34.0;
const BEAD_SAG: [f64; 2] = [60.0, 10.0];
/// the spray: where along the stream it starts (of the length), its speed across (range) and up (spread, then the
/// least and most it is thrown up by), and the cut-offs of the old canvas: past the end, below, above
const SPRAY_AT: [f64; 2] = [0.3, 0.7];
const SPRAY_VX: [f64; 2] = [150.0, 270.0];
const SPRAY_VY: [f64; 3] = [110.0, -10.0, 20.0];
const SPRAY_LIFE: [f64; 2] = [0.2, 0.42];
const CULL: [f64; 3] = [50.0, 40.0, 28.0];
/// the mist: where along the stream it starts (of the length), its life, drift across, rise, spread, radius (base,
/// growth) and alpha
const MIST_AT: f64 = 0.7;
const MIST_LIFE: [f64; 2] = [0.7, 1.0];
const MIST_DRIFT: [f64; 2] = [20.0, 45.0];
const MIST_RISE: [f64; 2] = [4.0, 14.0];
const MIST_SPREAD: f64 = 5.0;
const MIST_R: [f64; 2] = [3.0, 5.0];
const MIST_GROW: [f64; 2] = [5.0, 9.0];
const MIST_A: [f64; 2] = [0.1, 0.18];
/// the lights down the core (base radius, per cell along, strength) and round the end (radius, strength)
const CORE_LIGHT: (f64, f64, f64) = (14.0, 0.1, 0.26);
const END_LIGHT: (f64, f64) = (26.0, 0.22);

// the stream (its width and droop at each point along it, the surges and rough edge on top), the nozzle's flare and
// glows, the beads past the end, the spray (the old canvas cut it off past `CULL`; it is thrown up at most to its apex)
// and the mist (while it is still faint enough to show), and the lights down the core and round the end
fn extent(o: &Opts) -> Extent {
    let l = o.num("length");
    let (th, dr, turb, gl) = (o.num("thickness"), o.num("droop"), o.num("turbulence"), o.num("glow"));
    let bend = DROOP * dr;
    let (r, w) = (NOZZLE_RING.max(NOZZLE_R), THICK[0] + THICK[1]);
    let mut e = reach(0.0, 0.0, r);
    // the stream: column by column, at the widest the surge and the noise make it
    for i in 0..=64 {
        let u = i as f64 / 64.0;
        let half = (THICK[0] + THICK[1] * js::pow(u, 1.1)) * th + SURGE * (1.0 - u * 0.5) + ROUGH * smooth(0.25, 1.0, u) * turb;
        e = e.union(rect([0.0, l * u], [-half + bend * u * u, half + bend * u * u]).grow(1.0));
    }
    e = e.union(glow_reach(0.0, 0.0, NOZZLE_LIGHT.0, NOZZLE_LIGHT.1 * gl)).union(glow_reach(0.0, 0.0, NOZZLE_FLARE.0, NOZZLE_FLARE.1 * gl));
    // the beads: from `BEADS_AT` of the length to `BEADS_AHEAD` past the end, at the stream's speed
    let sag = js::pow(BEADS_AHEAD / BEAD_SAG[0], 2.0) * BEAD_SAG[1];
    e = e.union(sweep(bead_reach(0.0, 0.0, js::hypot(SPEED, 40.0)), [l * BEADS_AT, l + BEADS_AHEAD], [-1.5, bend + sag + 1.5]));
    // the spray: its start along the stream; it flies as far as the cuts-off allow
    let up = SPRAY_VY[0] - SPRAY_VY[1];
    let top = (w * th + up * up / (2.0 * G)).min(CULL[2]);
    let fast = js::hypot(SPRAY_VX[1], SPRAY_VY[0] + SPRAY_VY[2] + G * SPRAY_LIFE[1]);
    e = e.union(sweep(bead_reach(0.0, 0.0, fast), [l * SPRAY_AT[0], l + CULL[0]], [-top, CULL[1]]));
    // the mist fades to nothing: it shows while its alpha `MIST_A.1 * (1 - k)^1.5` is over the painter's 0.004
    let k = 1.0 - js::pow(0.004 / MIST_A[1], 1.0 / 1.5);
    let wide = MIST_R[1] + k * MIST_GROW[1];
    e = e.union(rect([l * MIST_AT - wide, l + k * MIST_LIFE[1] * MIST_DRIFT[1] + wide], [-MIST_SPREAD - wide, bend + MIST_SPREAD + k * MIST_LIFE[1] * MIST_RISE[1] + wide]).grow(0.5));
    // the lights: down the core to its end, and the last one round the end
    e = e.union(sweep(glow_reach(0.0, 0.0, CORE_LIGHT.0 + l * CORE_LIGHT.1, CORE_LIGHT.2 * gl), [0.0, l], [0.0, bend]));
    e.union(glow_reach(l * 0.9, bend * 0.81, END_LIGHT.0, END_LIGHT.1 * gl))
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let l = o.num("length");
    let (th, dr, turb, gl) = (o.num("thickness"), o.num("droop"), o.num("turbulence"), o.num("glow"));
    // the stream's centre line drops as it goes, and how thick it is there
    let drop = |x: f64| js::pow(x / l, 2.0) * DROOP * dr;
    let thick = |x: f64| (THICK[0] + THICK[1] * js::pow(x / l, 1.1)) * th;
    let s = o.num("seed");
    let tt = ph * TAU;
    // the stream, column by column
    let lvls = [WHITE, c[6], c[5], c[4]];
    let mut xx = 0.0;
    while xx <= l + 3.0 {
        let x = xx + 0.5;
        let u = x / l;
        if u > 1.0 {
            break;
        }
        let yc = drop(x);
        let rough = smooth(0.25, 1.0, u);
        let sd = ((((x - ph * SPEED * 2.0) % 130.0) + 130.0) % 130.0) - 65.0;
        let w0 = thick(x) + js::exp(-(sd * sd) / 90.0) * SURGE * (1.0 - u * 0.5);
        let up = w0 + tile_noise(x * 0.18 - ph * 30.0, 9.0, 30.0, 0.0, s + 1.0) * ROUGH * rough * turb;
        let dn = w0 + tile_noise(x * 0.18 - ph * 30.0, 3.0, 30.0, 0.0, s + 1.0) * ROUGH * rough * turb;
        let mut yy = (yc - up).floor();
        let ye = (yc + dn).ceil();
        while yy <= ye {
            let y = yy + 0.5;
            let q = (y - yc) / js::max(0.8, if y < yc { up } else { dn });
            let aq = q.abs();
            yy += 1.0;
            if aq > 1.0 {
                continue;
            }
            if u > 0.55 && tile_noise(x * 0.12 - ph * 25.0, (y - yc) * 0.25, 25.0, 0.0, s + 2.0) < -0.9 + 1.6 * smooth(0.55, 1.0, u) {
                continue;
            }
            let streak = tile_noise(x * 0.06 - ph * 40.0, (y - yc + 20.0).floor() * 1.7, 40.0, 0.0, s);
            let mut lvl: usize = if aq < 0.2 {
                0
            } else if aq < 0.48 {
                1
            } else if aq < 0.78 {
                2
            } else {
                3
            };
            if streak > 0.35 {
                lvl = lvl.saturating_sub(1);
            }
            if q > 0.4 {
                lvl = (lvl + 1).min(3);
            }
            p.px(xx, yy - 1.0, lvls[lvl]);
            if lvl == 0 {
                p.light(x, y, c[5], 0.12);
            }
        }
        xx += 1.0;
    }
    // the nozzle flare: a white burst where it leaves, ringed with light
    let fl = 0.85 + 0.15 * js::sin(tt * 6.0);
    p.circle(0.0, 0.0, NOZZLE_R * fl, c[5], 1.0);
    p.circle(0.0, 0.0, 3.4 * fl, c[6], 1.0);
    p.circle(0.0, 0.0, 2.2 * fl, WHITE, 1.0);
    let mut a = 0.0;
    while a < TAU {
        p.dot(js::cos(a + tt * 2.0) * NOZZLE_RING * fl, js::sin(a + tt * 2.0) * NOZZLE_RING * fl, c[5], 0.6);
        a += 0.35;
    }
    p.glow(0.0, 0.0, NOZZLE_LIGHT.0, c[5], NOZZLE_LIGHT.1 * fl * gl);
    p.glow(0.0, 0.0, NOZZLE_FLARE.0, WHITE, NOZZLE_FLARE.1 * fl * gl);
    // where it pinches apart: beads strung out along the end of the stream, racing on
    for k in 0..o.num("beads") as usize {
        let fk = k as f64;
        let x = l * BEADS_AT + ((fk * 13.0 + ph * SPEED) % BEADS_SPAN);
        let y = drop(js::min(x, l)) + (if x > l { js::pow((x - l) / BEAD_SAG[0], 2.0) * BEAD_SAG[1] } else { 0.0 }) + js::sin(fk * 2.1) * 1.5;
        if x < l + BEADS_AHEAD {
            bead(p, x, y, SPEED, 40.0, if k % 3 == 0 { 3.0 } else { 2.0 }, &c, 1.0);
        }
    }
    // spray: a widening cone of drops shed from the stream and torn off its end, arcing down
    cycle(t, D, o.num("spray") as usize, s + 3.0, |g: &Rng| g.range(SPRAY_LIFE[0], SPRAY_LIFE[1]), |age, life, r, _| {
        let f = r.next().sqrt();
        let x0 = l * (SPRAY_AT[0] + SPRAY_AT[1] * f);
        let y0 = drop(x0) + r.range(-1.0, 1.0) * thick(x0);
        let vx = r.range(SPRAY_VX[0], SPRAY_VX[1]) * (0.55 + 0.45 * f);
        let vy = r.range(-1.0, 1.0) * SPRAY_VY[0] * f + r.range(SPRAY_VY[1], SPRAY_VY[2]);
        let x = x0 + vx * age;
        let y = y0 + vy * age + 0.5 * G * age * age;
        let k = age / life;
        if x > l + CULL[0] || y > CULL[1] || y < -CULL[2] || (k > 0.75 && r.next() < (k - 0.75) * 4.0) {
            return;
        }
        if r.next() < 0.45 {
            p.px(x, y, if k < 0.5 { WHITE } else { c[6] });
        } else {
            let sz = if r.next() < 0.2 { 2.0 } else { 1.0 };
            bead(p, x, y, vx, vy + G * age, sz, &c, 1.0);
        }
    });
    // mist blooming off the end
    p.on(Layer::Front);
    cycle(t, D, o.num("mist") as usize, s + 4.0, |g: &Rng| g.range(MIST_LIFE[0], MIST_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let x = l * r.range(MIST_AT, 1.0) + age * r.range(MIST_DRIFT[0], MIST_DRIFT[1]);
        let y = drop(js::min(x, l)) + r.range(-MIST_SPREAD, MIST_SPREAD) + age * r.range(MIST_RISE[0], MIST_RISE[1]);
        let rad = r.range(MIST_R[0], MIST_R[1]) + k * r.range(MIST_GROW[0], MIST_GROW[1]);
        let a = r.range(MIST_A[0], MIST_A[1]) * js::min(1.0, k / 0.15) * js::pow(1.0 - k, 1.5);
        p.disc(x, y, rad, c[6], move |d: f64, _: f64| a * (1.0 - d * d));
    });
    // light: down the core, brightest near the nozzle
    let mut x = 0.0;
    while x < l {
        p.glow(x, drop(x), CORE_LIGHT.0 + x * CORE_LIGHT.1, c[4], CORE_LIGHT.2 * (1.0 - (x / l) * 0.5) * gl);
        x += 10.0;
    }
    p.glow(l * 0.9, drop(l * 0.9), END_LIGHT.0, c[5], END_LIGHT.1 * gl);
}

