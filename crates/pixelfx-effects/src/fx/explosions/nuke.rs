// The fire puffs, sparks and embers are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{
    column_reach, cull, draft, draw_ps, fade_edges, fan, fire_group, fire_ramp, glow_dome, haze, plume_core, plume_reach, plume_top, pool, slices, smoke_over, Column, ColumnOpts, DraftOpts, Pen, Plume, PlumeOpts, PlumeShape, Roll, PLUME_RAGGED,
    SPARK_R,
};
use pixelfx::core::bounds::{self, box_reach, ellipse_reach, halo_reach, reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const SIZE: [f64; 2] = [400.0, 320.0];
const ORIGIN: [f64; 2] = [200.0, 284.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Nuke",
        desc: "A blinding white frame, then a fireball lifts on a thin stem into a wide rolling cap that glows from inside; a white skirt flashes and a dust surge sweeps the floor.",
        tags: &["explosion", "nuke", "mushroom", "cloud", "big", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"], "dust": "#8a7466", "cap": 50, "stem": 84, "veil": 72, "skirt": 110, "fire": 26, "sparks": 90, "embers": 50, "surge": 120, "grit": 40, "blast_glow": 1, "sparks_glow": 1, "seed": 5 }"##,
        controls: &[
            Control { key: "cap", label: "Cap puffs", group: "Cloud", help: "Puffs that roll in the mushroom cap.", kind: ControlKind::Count { min: 20, max: 90 } },
            Control { key: "stem", label: "Stem puffs", group: "Cloud", help: "Puffs feeding the thin stem.", kind: ControlKind::Count { min: 20, max: 160 } },
            Control { key: "veil", label: "Veil puffs", group: "Cloud", help: "Condensation veil arching over the cap.", kind: ControlKind::Count { min: 0, max: 140 } },
            Control { key: "skirt", label: "Skirt puffs", group: "Cloud", help: "Condensation bell flaring round the stem.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "fire", label: "Fire puffs", group: "Blast", help: "Fire puffs in the first fireball.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "sparks", label: "Spark count", group: "Sparks", help: "Sparks thrown out by the blast.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "embers", label: "Ember count", group: "Sparks", help: "Glowing embers that rise and drift.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "surge", label: "Dust surge", group: "Debris", help: "Dust racing out along the floor.", kind: ControlKind::Count { min: 30, max: 240 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Grit thrown up in a fan.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "dust", label: "Dust colour", group: "Colour", help: "Colour of the dust and stem.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const FLASH: f64 = 0.05;
const LIFT: f64 = 0.07;
const SKIRT: [f64; 2] = [0.55, 1.75];
const W: f64 = SIZE[0];
const H: f64 = SIZE[1];
const OX: f64 = ORIGIN[0];
const OY: f64 = ORIGIN[1];
const X0: f64 = -OX + 3.0;
const X1: f64 = W - OX - 3.0;
const Y0: f64 = -OY + 3.0;
const Y1: f64 = H - OY - 3.0;

const D: f64 = 9.0;
const TOP_K: f64 = 0.3;
// what reaches, as drawn and rolled: the cloud (the plume and the column, and what they shed), the skirt (a veil and
// a bell of white discs), the blast's particles (fire, sparks, embers, the surge along the floor, grit), the wind
// drawn in, the shock (a ring, a dome of light and a band on the floor), the wash and the flash, the floor's pool and
// the light the fire and the sparks throw
const CORE_Y: f64 = -26.0;
// the pixels that can sit within one block of the halo's cells: the fireball's, a spark's line
const BLAST_PX: f64 = 1000.0;
const SPARK_PX: f64 = 10.0;
const FIRE_A: [f64; 2] = [-PI, 0.0];
const FIRE_D: [f64; 2] = [4.0, 22.0];
const FIRE_SP: [f64; 2] = [40.0, 160.0];
const FIRE_FLAT: f64 = 0.7;
const FIRE_LIFT: f64 = -30.0;
const FIRE_LIFE: [f64; 2] = [0.6, 1.1];
const FIRE_SIZE: [f64; 2] = [7.0, 12.0];
const SPARK_A: [f64; 2] = [-PI - 0.3, 0.3];
const SPARK_D: f64 = 18.0;
const SPARK_SP: [f64; 2] = [200.0, 420.0];
const SPARK_LIFT: f64 = -60.0;
const SPARK_LIFE: [f64; 2] = [0.3, 0.8];
const EMBER_A: [f64; 2] = [-PI, 0.0];
const EMBER_D: f64 = 20.0;
const EMBER_SP: [f64; 2] = [30.0, 140.0];
const EMBER_LIFT: f64 = -60.0;
const EMBER_LIFE: [f64; 2] = [1.6, 3.4];
const SURGE_R: f64 = 14.0;
const SURGE_FLAT: f64 = 0.16;
const SURGE_SLOWS: i64 = 28;
const SURGE_SP: [[f64; 2]; 2] = [[240.0, 440.0], [110.0, 200.0]];
const SURGE_Y: [f64; 2] = [1.0, 3.0];
const SURGE_VY: [f64; 2] = [0.06, 0.14];
const SURGE_LAG: [f64; 2] = [3.0, 6.0];
const SURGE_LIFE: [f64; 2] = [1.8, 3.0];
const SURGE_SIZE: [[f64; 2]; 2] = [[5.0, 9.0], [8.0, 11.0]];
const GRIT_FAN: f64 = 0.7;
const GRIT_SP: [f64; 2] = [150.0, 380.0];
const GRIT_SLOW: f64 = 0.4;
const GRIT_AT: f64 = 12.0;
const GRIT_LIFE: [f64; 2] = [1.2, 2.0];
const FRAY_VX: [f64; 2] = [10.0, 26.0];
const FRAY_VY: [f64; 2] = [4.0, 12.0];
const FRAY_RISE: [f64; 2] = [2.0, 8.0];
const FRAY_LIFE: [f64; 2] = [1.0, 1.7];
const FRAY_SIZE: [f64; 2] = [0.3, 0.45];
const HEAT_VX: [f64; 2] = [30.0, 80.0];
const HEAT_VY: [f64; 2] = [10.0, 50.0];
const HEAT_LIFE: [f64; 2] = [1.4, 2.6];
const HEAT_Y: f64 = 0.5;
const WIND_X: [f64; 2] = [50.0, 160.0];
const WIND_Y: [f64; 2] = [2.0, 6.0];
const WIND_VX: [f64; 2] = [20.0, 45.0];
const WIND_VY: [f64; 2] = [0.0, 6.0];
const WIND_LIFE: [f64; 2] = [1.2, 1.8];
const WIND_SIZE: [f64; 2] = [5.0, 8.0];
const BAND: [f64; 3] = [196.0, 0.16, 5.0];
const POOL: [f64; 2] = [140.0, 16.0];
const SHOCK: [f64; 2] = [30.0, 250.0];
const SHOCK_W: f64 = 2.5;
const SHOCK_GLOW: f64 = 7.0;
const WASH_AT: [f64; 2] = [0.0, -40.0];
const FLASH_R: f64 = 64.0;
const BALL: [f64; 2] = [22.0, 8.0];
const CAP_K: f64 = 1.1;
const VEIL_S: [f64; 2] = [6.0, 10.0];
const VEIL_W: [f64; 2] = [0.97, 1.06];
const VEIL_E: [f64; 2] = [0.6, 1.3];
const VEIL_DX: [f64; 2] = [-1.0, 1.0];
const VEIL_DY: [f64; 2] = [-1.0, 0.2];
const VEIL_SWELL: f64 = 0.2;
const VEIL_MOVE: [f64; 2] = [10.0, 8.0];
const VEIL_ARC: [f64; 2] = [1.15, 6.0];
const SKIRT_S: [f64; 2] = [5.0, 9.0];
const SKIRT_W: [f64; 2] = [0.9, 1.06];
const SKIRT_E: [f64; 2] = [0.6, 1.3];
const SKIRT_DX: [f64; 2] = [-1.0, 1.0];
const SKIRT_DY: [f64; 2] = [-1.0, 0.4];
const SKIRT_SWELL: f64 = 0.25;
const SKIRT_BELL: [f64; 2] = [0.82, 13.0];
const SKIRT_TILT: f64 = 0.18;
const RIM: [f64; 5] = [13.0, 1.25, 0.6, 2.0, 0.22];
const SKIRT_SHRINK: [f64; 2] = [0.5, 0.55];

// the cap: a wide flat torus of lobes; `n` its puff count
fn plume_opts(n: f64) -> PlumeOpts {
    PlumeOpts {
        x: 0.0,
        y: CORE_Y,
        rise: 152.0,
        tau: 1.7,
        drift: 3.0,
        tube: [14.0, 26.0],
        ring: [4.0, 46.0],
        grow: 1.6,
        n,
        size: [9.5, 14.5],
        swell: 0.45,
        spin: 2.4,
        spin_tau: 2.4,
        heat: 1.25,
        cool: 0.42,
        under: 0.6,
        tilt: 0.16,
        squash: 0.48,
        fade: [6.0, 8.3],
        spread: 26.0,
        style: 1.0,
        inner: true,
        hollow: true,
        fray: Some([4.0, 1.6, 6.4]),
        ..PlumeOpts::DEFAULT
    }
}

// a thin stem that keeps feeding the cap, then breaks up from the bottom
fn column_opts(n: f64) -> ColumnOpts {
    ColumnOpts { w: 3.5, foot: 22.0, speed: 125.0, size: [5.5, 7.0], n, sway: 1.4, style: 1.0, ..ColumnOpts::DEFAULT }
}

// the white discs of the veil and the bell while the skirt lasts, and the bell's rim: where the cap is then
fn skirt_reach(plume: &PlumeOpts, veil: bool, bell: bool) -> Extent {
    let probe = Plume::new(Rng::new(1.0), PlumeOpts { n: 0.0, ..*plume });
    let mut e = Extent::ZERO;
    for i in 0..=256 {
        let t = SKIRT[0] + (SKIRT[1] - SKIRT[0]) * i as f64 / 256.0;
        let u = (t - SKIRT[0]) / (SKIRT[1] - SKIRT[0]);
        let s = probe.shape_at(t);
        let cap_r = (s.ring + s.tube) * CAP_K;
        let (y0, y1) = (s.y + s.tube * TOP_K, s.y * 0.55);
        if veil {
            let ev = u * u * VEIL_E[1];
            let r = cap_r * VEIL_W[1] * (1.0 + ev * VEIL_SWELL);
            let x = r + VEIL_DX[1] * ev * VEIL_MOVE[0] + VEIL_S[1];
            let up = (s.tube * VEIL_ARC[0] + VEIL_ARC[1]) * VEIL_W[1] - VEIL_DY[0] * ev * VEIL_MOVE[1] + VEIL_S[1];
            e = e.union(box_reach(-x, s.y - up, x, s.y + VEIL_DY[1] * ev * VEIL_MOVE[1] + VEIL_S[1]).grow(1.0));
        }
        if bell {
            let ev = u * u * SKIRT_E[1];
            let r = js::max(cap_r * SKIRT_BELL[0], SKIRT_BELL[1]) * SKIRT_W[1];
            let x = r * (1.0 + ev * SKIRT_SWELL) + SKIRT_DX[1] * ev * VEIL_MOVE[0] + SKIRT_S[1];
            let lean = r * SKIRT_TILT - SKIRT_DY[0] * ev * VEIL_MOVE[1] + SKIRT_S[1];
            e = e.union(box_reach(-x, js::min(y0, y1) - lean, x, js::max(y0, y1) + r * SKIRT_TILT + SKIRT_DY[1] * ev * VEIL_MOVE[1] + SKIRT_S[1]).grow(1.0));
            let rim = RIM[0] * RIM[1] * (1.0 + u * RIM[2]);
            e = e.union(box_reach(-rim, y1 + RIM[3] - rim * RIM[4], rim, y1 + RIM[3] + rim * RIM[4]).grow(1.0));
        }
    }
    e
}

fn extent(o: &Opts) -> Extent {
    let pen = Pen::fade(X0, Y0, X1, Y1);
    let on = |k: &str| o.num(k) > 0.0;
    let soft = |f: &Fly, size: f64, big: bool| pen.clip_soft(bounds::smoke(f, size, big), size, smoke_over(size, big));
    let (plume, column) = (plume_opts(o.num("cap")), column_opts(o.num("stem")));
    let t_end = D - LIFT;
    // the cap and the stem, and the skirt round them
    let cap = plume_reach(&plume, t_end);
    let mut e = cap.union(column_reach(&column, plume_top(&plume, t_end, TOP_K)));
    // what throws light: the fire (the cloud's glowing lobes, the first fire, the ball and the shock) and the sparks
    let (mut lb, mut ls) = (e, Extent::ZERO);
    e = e.union(skirt_reach(&plume, on("veil"), on("skirt")));
    // what the cap sheds: smoke off its edge, embers off its heart; the wind drawn in along the floor
    let lobe = plume.size[1] * (1.0 + plume.swell) * (1.0 + PLUME_RAGGED) * FRAY_SIZE[1];
    let fray = Fly::over([-cap.l, cap.r], [-cap.t, cap.b], [-FRAY_VX[1], FRAY_VX[1]], [-FRAY_VY[1] - FRAY_RISE[1], FRAY_VY[1] - FRAY_RISE[0]], FRAY_LIFE[1]);
    e = e.union(soft(&fray, lobe, false));
    let core = plume_core(&plume, t_end);
    let heat = Fly::over([-core.l, core.r], [-core.t, core.b], [-HEAT_VX[1], HEAT_VX[1]], [-HEAT_VY[1], -HEAT_VY[0]], HEAT_LIFE[1]);
    let part = pen.clip(bounds::ember(&heat, 1.0), 4.5);
    ls = ls.union(part);
    e = e.union(part);
    let wind = Fly::over([-WIND_X[1], WIND_X[1]], [-WIND_Y[1], -WIND_Y[0]], [-WIND_VX[1], WIND_VX[1]], [-WIND_VY[1], -WIND_VY[0]], WIND_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::dust(&wind, WIND_SIZE[1]), WIND_SIZE[1], 1.5 * WIND_SIZE[1] + 0.5));
    // the blast: the first fire, sparks and embers, the surge along the floor (a fast front and a slow ring) and grit
    if on("fire") {
        let f = fan([0.0, CORE_Y], FIRE_A, FIRE_D, FIRE_SP, FIRE_FLAT, FIRE_LIFT, FIRE_LIFE[1]);
        let part = fire_group(&pen, &f, FIRE_SIZE[1], 0.0, Some(true));
        lb = lb.union(part);
        e = e.union(part);
    }
    if on("sparks") {
        let f = fan([0.0, CORE_Y], SPARK_A, [SPARK_D; 2], SPARK_SP, 1.0, SPARK_LIFT, SPARK_LIFE[1]);
        let part = pen.clip(bounds::spark(&f, 0.0), SPARK_R);
        ls = ls.union(part);
        e = e.union(part);
    }
    if on("embers") {
        let f = fan([0.0, CORE_Y], EMBER_A, [EMBER_D; 2], EMBER_SP, 1.0, EMBER_LIFT, EMBER_LIFE[1]);
        let part = pen.clip(bounds::ember(&f, 1.0), 4.5);
        ls = ls.union(part);
        e = e.union(part);
    }
    for k in 0..2 {
        let sp = SURGE_SP[k];
        let (up, down) = (SURGE_VY[1] * sp[1] + SURGE_LAG[k], SURGE_VY[0] * sp[1]);
        let f = Fly::over([-SURGE_R, SURGE_R], [-SURGE_R * SURGE_FLAT - SURGE_Y[1], SURGE_R * SURGE_FLAT - SURGE_Y[0]], [-sp[1], sp[1]], [-up, down], SURGE_LIFE[1]);
        e = e.union(soft(&f, SURGE_SIZE[k][1], false));
    }
    if on("grit") {
        e = e.union(slices([0.0, 1.0], 6, |u| {
            let f = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(-GRIT_AT * u[1], GRIT_AT * u[1]).polar([-PI / 2.0 - GRIT_FAN * u[1], -PI / 2.0 + GRIT_FAN * u[1]], [GRIT_SP[0] * (1.0 - GRIT_SLOW * u[1]), GRIT_SP[1] * (1.0 - GRIT_SLOW * u[0])]);
            pen.keep(bounds::grit(&f, 0.0, 2.0).grow(-2.0), 5.5)
        }));
    }
    // the shock: a ring cut off by the floor and the canvas, a dome of light inside the same box, a band on the floor,
    // the floor's pool
    let out = Extent::new(OX - 3.0, OY - 3.0, OX - 3.0, 0.0);
    let big = SHOCK[0] + SHOCK[1];
    let part = box_reach(-big, CORE_Y - big, big, CORE_Y + big).grow(SHOCK_W + 0.5).intersect(out.grow(SHOCK_W + 0.5));
    lb = lb.union(part);
    e = e.union(part);
    e = e.union(Extent::new(OX - 3.0, OY - 3.0, OX - 4.0, 0.0).grow(1.0));
    e = e.union(ellipse_reach(0.0, 0.5, BAND[0], BAND[0] * BAND[1]));
    e = e.union(box_reach(-POOL[0], 1.0 - POOL[1], POOL[0], 1.0 + POOL[1]));
    // the blinding frame: a wash over most of the canvas, a white sphere and the fireball
    let (rx, up, down) = (js::min(OX + WASH_AT[0], W - OX - WASH_AT[0]) - 4.0, OY + WASH_AT[1] - 4.0, H - OY - WASH_AT[1] - 4.0);
    e = e.union(box_reach(WASH_AT[0] - rx, WASH_AT[1] - up, WASH_AT[0] + rx, WASH_AT[1] + down));
    e = e.union(reach(0.0, WASH_AT[1], FLASH_R)).union(reach(0.0, CORE_Y, BALL[0] + BALL[1] + 1.5));
    lb = lb.union(reach(0.0, WASH_AT[1], FLASH_R)).union(reach(0.0, CORE_Y, BALL[0] + BALL[1] + 1.5));
    e = e.union(halo_reach(lb, BLAST_PX, o.num("blast_glow")));
    e.union(halo_reach(ls, SPARK_PX * o.num("sparks") + o.num("embers"), o.num("sparks_glow")))
}

struct Veil {
    a: f64,
    s: f64,
    w: f64,
    e: f64,
    dx: f64,
    dy: f64,
}
struct Skirt {
    ph: f64,
    v: f64,
    s: f64,
    w: f64,
    e: f64,
    dx: f64,
    dy: f64,
}

struct Nuke {
    f: Vec<u32>,
    fr: Vec<u32>,
    cap: Vec<u32>,
    dust: u32,
    dusts: Vec<u32>,
    r: Rng,
    ps: Particles,
    glow: [f64; 2],
    plume: Plume,
    column: Column,
    veil: Vec<Veil>,
    skirt: Vec<Skirt>,
    t: f64,
    boomed: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let fr = fire_ramp(&f);
    let r = Rng::new(o.num("seed"));
    let dust = o.color("dust");
    let dusts = vec![mix(dust, WHITE, 0.22), dust, mix(dust, hex("#3a3040"), 0.35), mix(dust, hex("#2a2330"), 0.6), mix(dust, hex("#1c1720"), 0.8)];
    // the cap's smoke: a lit crescent, two mid tones, a dark underside, the darkest hollow
    let cap = ramp(&["#a0918c", "#7c6f6e", "#5f5458", "#40373f", "#271f27"]);
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let glow = [o.num("blast_glow"), o.num("sparks_glow")];
    ps.glow[P::FIRE as usize] = glow[0];
    ps.glow[P::SPARK as usize] = glow[1];
    ps.glow[P::EMBER as usize] = glow[1];
    // a wide, flat cap rolling like a torus: lobes go up the middle, out over the top and curl under at the rim
    let plume = Plume::new(r.clone(), plume_opts(o.num("cap")));
    // a thin stem that keeps feeding the cap, then breaks up from the bottom
    let column = Column::new(r.clone(), column_opts(o.num("stem")));
    // the condensation skirt: a veil arching over the cap and a bell flaring round the stem
    let n_veil = o.num("veil") as i64;
    let veil = (0..n_veil)
        .map(|i| {
            let a = -PI * ((i as f64 + r.range(0.2, 0.8)) / n_veil as f64);
            let s = r.roll(VEIL_S);
            let w = r.roll(VEIL_W);
            let e = r.roll(VEIL_E);
            let dx = r.roll(VEIL_DX);
            let dy = r.roll(VEIL_DY);
            Veil { a, s, w, e, dx, dy }
        })
        .collect();
    let skirt = (0..o.num("skirt") as i64)
        .map(|_| {
            let ph = r.range(0.0, TAU);
            let v = r.range(0.0, 1.0);
            let s = r.roll(SKIRT_S);
            let w = r.roll(SKIRT_W);
            let e = r.roll(SKIRT_E);
            let dx = r.roll(SKIRT_DX);
            let dy = r.roll(SKIRT_DY);
            Skirt { ph, v, s, w, e, dx, dy }
        })
        .collect();
    Box::new(Nuke { f, fr, cap, dust, dusts, r, ps, glow, plume, column, veil, skirt, t: 0.0, boomed: false })
}

impl Nuke {
    fn top(&self) -> f64 {
        let s = self.plume.shape();
        s.y + s.tube * 0.3
    }
    fn boom(&mut self, o: &Opts) {
        let n = |k: &str| o.num(k) as i64;
        let (r, f, dust) = (&self.r, &self.f, self.dust);
        let ps = &mut self.ps;
        // the fireball's first fire, sparks and embers
        for _ in 0..n("fire") {
            let a = r.roll(FIRE_A);
            let d = r.roll(FIRE_D);
            let sp = r.roll(FIRE_SP);
            let life = r.roll(FIRE_LIFE);
            let sz = r.roll(FIRE_SIZE);
            let fl = if r.chance(0.5) { PF::SMOKES | PF::BIG } else { 0 };
            ps.spawn(P::FIRE, js::cos(a) * d, CORE_Y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * FIRE_FLAT + FIRE_LIFT, life, 0, sz, 0.0, fl);
        }
        for _ in 0..n("sparks") {
            let a = r.roll(SPARK_A);
            let sp = r.roll(SPARK_SP);
            let life = r.roll(SPARK_LIFE);
            ps.spawn(P::SPARK, js::cos(a) * SPARK_D, CORE_Y + js::sin(a) * SPARK_D, js::cos(a) * sp, js::sin(a) * sp + SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..n("embers") {
            let a = r.roll(EMBER_A);
            let sp = r.roll(EMBER_SP);
            let life = r.roll(EMBER_LIFE);
            ps.spawn(P::EMBER, js::cos(a) * EMBER_D, CORE_Y + js::sin(a) * EMBER_D, js::cos(a) * sp, js::sin(a) * sp + EMBER_LIFT, life, f[3], 1.0, 0.0, 0);
        }
        // the base surge: dust thrown out along the floor in every direction, racing to the edges; a slower ring behind
        let surge = n("surge");
        for i in 0..surge {
            let slow = i >= surge - SURGE_SLOWS;
            let a = r.range(0.0, TAU);
            let c = js::cos(a);
            let s = js::sin(a);
            let sp = r.roll(SURGE_SP[slow as usize]);
            let y = s * SURGE_R * SURGE_FLAT - r.roll(SURGE_Y);
            let vy = s * sp * (if s > 0.0 { SURGE_VY[0] } else { SURGE_VY[1] }) - r.range(0.0, SURGE_LAG[slow as usize]);
            let life = r.roll(SURGE_LIFE);
            let sz = r.roll(SURGE_SIZE[slow as usize]);
            let dl = r.range(0.05, 0.2);
            ps.spawn(P::SMOKE, c * SURGE_R, y, c * sp, vy, life, dust, sz, dl, 0);
        }
        for _ in 0..n("grit") {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * GRIT_FAN;
            let sp = r.roll(GRIT_SP) * (1.0 - GRIT_SLOW * u.abs());
            let life = r.roll(GRIT_LIFE);
            let col = r.pick(&self.dusts[..3]);
            let sz = if r.chance(0.4) { 2.0 } else { 1.0 };
            ps.spawn(P::GRIT, u * GRIT_AT, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
    }
}

impl Sim for Nuke {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.boomed && t >= LIFT {
            self.boomed = true;
            self.boom(o);
        }
        if t >= LIFT {
            let (r, cap) = (&self.r, &self.cap);
            let ps = &mut self.ps;
            let mut on_fray = |x: f64, y: f64, rr: f64, ux: f64, uy: f64| {
                let vx = ux * r.roll(FRAY_VX);
                let vy = uy * r.roll(FRAY_VY) - r.roll(FRAY_RISE);
                let life = r.roll(FRAY_LIFE);
                let col = cap[r.int(0.0, 1.0) as usize];
                let sz = rr * r.roll(FRAY_SIZE);
                ps.spawn(P::SMOKE, x, y, vx, vy, life, col, sz, 0.0, 0);
            };
            self.plume.update(dt, Some(&mut on_fray));
        }
        let s = self.plume.shape();
        let hot = self.plume.hot();
        let top = self.top();
        self.column.update(dt, top, if t > 0.35 && t < 4.9 { 1.0 } else { 0.0 });
        let (r, f) = (&self.r, &self.f);
        // afterwinds: dust drawn in along the floor and up the stem
        if t > 0.9 && t < 4.6 && r.chance(9.0 * dt) {
            let sg = r.sign();
            let x = sg * r.roll(WIND_X);
            let y = -r.roll(WIND_Y);
            let vx = -sg * r.roll(WIND_VX);
            let vy = -r.roll(WIND_VY);
            let life = r.roll(WIND_LIFE);
            let sz = r.roll(WIND_SIZE);
            self.ps.spawn(P::VAPOUR, x, y, vx, vy, life, self.dusts[1], sz, 0.0, 0);
        }
        if t > 0.3 && t < 3.4 && r.chance(14.0 * hot * dt) {
            let a = r.range(0.0, TAU);
            let vx = js::cos(a) * r.roll(HEAT_VX);
            let vy = -r.roll(HEAT_VY);
            let life = r.roll(HEAT_LIFE);
            self.ps.spawn(P::EMBER, s.x + js::cos(a) * (s.ring + s.tube), s.y + js::sin(a) * s.tube * HEAT_Y, vx, vy, life, f[3], 1.0, 0.0, 0);
        }
        draft(&mut self.ps, dt, DraftOpts { x: 0.0, top: s.y + s.tube * 0.3, w: 9.0, up: 160.0, pull: 120.0, low: 14.0, reach: 170.0, k: 1.0 - smooth(4.4, 5.4, t), ..DraftOpts::DEFAULT });
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 34.0, Y1);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        if t < FLASH {
            return;
        }
        let (f, fr, cap, dusts) = (&self.f, &self.fr, &self.cap, &self.dusts);
        let glow = self.glow;
        let s = self.plume.shape();
        // the ground shock: a ring racing out along the floor ahead of the dust (far half)
        let k = (t - LIFT) / 0.8;
        if k > 0.0 && k < 1.0 {
            p.on(Layer::Back);
            p.glowing(glow[0], |p| band(p, 0.0, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, BAND[2] * (1.0 - k)), 1.15 - k, &[dusts[2], dusts[0], f[5], f[7]], |g| js::sin(g) < 0.0, false));
        }
        draw_ps(p, &mut self.ps, Pass::Back, fr);
        p.on(Layer::Back);
        skirt_draw(p, t, &s, &self.veil, &self.skirt, true);
        p.on(Layer::Base);
        p.glowing(glow[0], |p| self.plume.draw(p, fr, cap, glow[0], None));
        // the dark hollow under the cap where the stem goes in, its heart still warm while the inside glows
        let e = self.plume.ember();
        let gone = smooth(self.plume.o.fade[0], self.plume.o.fade[1] - 0.6, t - LIFT);
        if gone < 1.0 {
            let hy = s.y + s.tube * 0.42;
            let rx = s.ring * 0.7 + 5.0;
            let ry = s.tube * 0.28 + 2.0;
            p.glowing(glow[0], |p| {
                haze(
                    p,
                    0.0,
                    hy,
                    rx,
                    ry,
                    |d| if d < 0.55 * e { mix(cap[4], fr[if d < 0.3 * e { 5 } else { 6 }], 0.75 * e) } else { cap[4] },
                    |d| (if d < 0.6 { 0.8 } else if d < 0.85 { 0.5 } else { 0.22 }) * (1.0 - gone),
                )
            });
        }
        let top = self.top();
        p.glowing(glow[0], |p| self.column.draw(p, top, fr, dusts, clamp01(1.0 - t / 1.8), e * 0.8));
        p.on(Layer::Front);
        skirt_draw(p, t, &s, &self.veil, &self.skirt, false);
        pool(p, 0.0, 1.0, POOL[0], POOL[1], f[3], 0.3 * self.plume.hot() * glow[0]);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (f, dusts) = (&self.f, &self.dusts);
        let glow = self.glow;
        // the blinding frame: a white-hot core in a wash of white light that fades out before the canvas edges
        if t < FLASH {
            wash(p, WASH_AT[0], WASH_AT[1], WHITE, 1.6 * glow[0]);
            p.glowing(glow[0], |p| p.circle(WASH_AT[0], WASH_AT[1], FLASH_R, WHITE, 1.0));
            return;
        }
        let k = (t - LIFT) / 0.8;
        if k > 0.0 && k < 1.0 {
            p.glowing(glow[0], |p| band(p, 0.0, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, BAND[2] * (1.0 - k)), 1.15 - k, &[dusts[2], dusts[0], f[5], f[7]], |g| js::sin(g) >= 0.0, false));
        }
        // out of the white: a crisp white-hot sphere, cooling into the fireball
        let fk = (t - FLASH) / 0.13;
        if fk < 1.0 {
            let r = BALL[0] + BALL[1] * fk;
            p.glowing(glow[0], |p| {
                p.circle(0.0, CORE_Y, r + 1.5, f[2], 1.0);
                p.circle(0.0, CORE_Y, r, if fk < 0.5 { f[6] } else { f[5] }, 1.0);
                p.circle(0.0, CORE_Y, r * 0.62, if fk < 0.5 { WHITE } else { f[6] }, 1.0);
            });
        }
        draw_ps(p, &mut self.ps, Pass::Front, &self.fr);
        // the shock in the air: a thin bright shell racing out from the fireball, cut off by the floor and the canvas
        let u = (t - FLASH) / 0.7;
        if u < 1.0 {
            let r = SHOCK[0] + SHOCK[1] * ease::out_cubic(u);
            let cy = CORE_Y;
            let out = |a: f64| cy + js::sin(a) * r > 0.0 || (js::cos(a) * r).abs() > OX - 3.0 || cy + js::sin(a) * r < 3.0 - OY;
            p.glowing(glow[0], |p| p.ring(0.0, cy, r, js::max(1.0, SHOCK_W * (1.0 - u)), if u < 0.3 { WHITE } else { f[6] }, |_v: f64, a: f64| if out(a) { 0.0 } else { 1.1 - u }));
            glow_dome(p, 0.0, cy, r, SHOCK_GLOW, f[5], 0.3 * (1.0 - u) * glow[0], [3.0 - OX, 3.0 - OY, W - OX - 4.0, 0.0]);
        }
        // the light of it: everything washed white, falling away fast, then the fireball's own warm light
        let w = js::exp(-(t - FLASH) / 0.13);
        if w > 0.02 {
            wash(p, WASH_AT[0], WASH_AT[1], WHITE, 0.9 * w * glow[0]);
        }
    }
}

// light over most of the canvas, brightest near (cx, cy), falling to nothing just inside the canvas edges so it
// never shows the canvas as a box
fn wash(p: &mut Painter, cx: f64, cy: f64, c: u32, k: f64) {
    let rx = js::min(OX + cx, W - OX - cx) - 4.0;
    let up = OY + cy - 4.0;
    let down = H - OY - cy - 4.0;
    p.shade(-OX, -OY, W - OX - 1.0, H - OY - 1.0, |x, y, out| {
        let d = js::hypot((x - cx) / rx, (y - cy) / (if y < cy { up } else { down }));
        out.l = c;
        out.k = k * (1.0 - smooth(0.0, 1.0, d));
        0
    });
}

// the condensation skirt: a white veil that flashes over the cap and a bell that flares round the stem, edged with a
// crisp white rim, then evaporates into wisps that drift apart and thin; far half behind the cloud, near in front
fn skirt_draw(p: &mut Painter, t: f64, s: &PlumeShape, veil: &[Veil], skirt: &[Skirt], back: bool) {
    let u = (t - SKIRT[0]) / (SKIRT[1] - SKIRT[0]);
    if u <= 0.0 || u >= 1.0 {
        return;
    }
    let a = js::min(1.0, u / 0.06) * js::pow(1.0 - u, 1.5) * 0.6;
    let cap_r = (s.ring + s.tube) * CAP_K;
    let y0 = s.y + s.tube * TOP_K;
    let y1 = s.y * 0.55;
    if !back {
        for q in veil {
            let ev = u * u * q.e;
            let r = cap_r * q.w * (1.0 + ev * VEIL_SWELL);
            p.disc(js::cos(q.a) * r + q.dx * ev * VEIL_MOVE[0], s.y + js::sin(q.a) * (s.tube * VEIL_ARC[0] + VEIL_ARC[1]) * q.w + q.dy * ev * VEIL_MOVE[1], q.s * (1.0 - SKIRT_SHRINK[0] * u), WHITE, a * 0.38);
        }
    }
    for q in skirt {
        let z = js::sin(q.ph);
        if (z < 0.0) != back {
            continue;
        }
        let r = lerp(cap_r * SKIRT_BELL[0], SKIRT_BELL[1], js::pow(q.v, 0.6)) * q.w;
        let ev = u * u * q.e;
        let x = js::cos(q.ph) * r * (1.0 + ev * SKIRT_SWELL) + q.dx * ev * VEIL_MOVE[0];
        let y = lerp(y0, y1, q.v) + z * r * SKIRT_TILT + q.dy * ev * VEIL_MOVE[1];
        p.disc(x, y, q.s * (1.0 - SKIRT_SHRINK[1] * u), WHITE, a * (if back { 0.3 } else { 0.55 }) * (1.0 - q.v * 0.3));
    }
    // the bell's crisp lower edge, dithering away as it evaporates
    if u < 0.7 {
        let r = RIM[0] * RIM[1];
        let k = 1.0 - u / 0.7;
        for i in 0..64 {
            let g = (i as f64 / 64.0) * TAU;
            let z = js::sin(g);
            if (z < 0.0) != back {
                continue;
            }
            p.dot(js::cos(g) * r * (1.0 + u * RIM[2]), y1 + RIM[3] + z * r * RIM[4], WHITE, k * (if back { 0.6 } else { 1.0 }));
        }
    }
}
