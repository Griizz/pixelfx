// The earth recipe (grit thrown in a fan, rocks that bounce and kick up dust, a dust column and dust rolling out along
// the floor) is adapted from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crater, crater_reach, cull, dome, dome_reach, draw_dirt, fade_edges, pool, rock, rock_over, slices, smoke_over, Pen, Rock, Rocks, Roll, Stone, SPARK_R};
use pixelfx::core::bounds::{self, box_reach, ellipse_reach, halo_reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 3.6;
const SIZE: [f64; 2] = [260.0, 240.0];
const ORIGIN: [f64; 2] = [130.0, 206.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Dirt explosion",
        desc: "A buried charge goes off: a flash under the floor, a V of dirt clods and grit thrown high, a brown dust plume that billows and settles, and a crater left behind.",
        tags: &["explosion", "dirt", "earth", "dust", "debris", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1c1610", "#33281c", "#4f3f2c", "#6e5a40", "#927a58", "#b89f78", "#dcc8a2"],
            "fire": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "sparks": 14,
            "blast_glow": 1,
            "grit": 300,
            "clods": 30,
            "plume": 22,
            "lobes": 14,
            "skirt": 16,
            "soil": 8,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "sparks", label: "Charge sparks", group: "Blast", help: "Sparks out of the hole as the charge goes off.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown in a V.", kind: ControlKind::Count { min: 0, max: 600 } },
            Control { key: "clods", label: "Dirt clods", group: "Debris", help: "Clods thrown high that bounce and break up.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "plume", label: "Plume puffs", group: "Dust", help: "Dust punched straight up.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "lobes", label: "Side plumes", group: "Dust", help: "Dust lobes riding the V.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "skirt", label: "Floor dust", group: "Dust", help: "Dust rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "soil", label: "Dark soil", group: "Dust", help: "Heavier dark soil thrown up with it.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "palette", label: "Dirt palette", group: "Colour", help: "Soil colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "fire", label: "Flash palette", group: "Colour", help: "Colours of the flash under the floor.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

// what reaches, as drawn and rolled: the charge's sparks, the V of grit, the clods and what they kick up, the dust
// (plume, lobes, skirt, soil), the crater, the dome, the band and the light they throw
const SPARK_FAN: f64 = 0.7;
const SPARK_SP: [f64; 2] = [160.0, 320.0];
const SPARK_LIFE: [f64; 2] = [0.15, 0.35];
const GRIT_FAN: [f64; 2] = [0.05, 0.62];
const GRIT_SP: [f64; 2] = [150.0, 470.0];
const GRIT_SLOW: f64 = 0.3;
const GRIT_AT: [f64; 2] = [-4.0, 4.0];
const GRIT_LIFE: [f64; 2] = [1.2, 2.2];
const CLOD_FAN: [f64; 2] = [0.1, 0.6];
const CLOD_SP: [f64; 2] = [200.0, 430.0];
const CLOD_X: [f64; 2] = [-5.0, 5.0];
const CLOD_LIFE: [f64; 2] = [2.2, 3.0];
const CLOD_BIG: i64 = 12;
const CLOD_S: [[f64; 2]; 2] = [[2.6, 3.8], [1.4, 2.4]];
const CLOD_DRAG: f64 = 0.35;
const CLOD_BOUNCE: f64 = 0.25;
const CLOD_EDGE: f64 = 4.0;
const CLOD_Y: f64 = -2.0;
const CLOD_DUST_AT: [f64; 2] = [-2.0, 2.0];
const CLOD_DUST_VX: [f64; 2] = [15.0, 55.0];
const CLOD_DUST_VY: [f64; 2] = [4.0, 22.0];
const CLOD_DUST_LIFE: [f64; 2] = [0.35, 0.7];
const CLOD_DUST_SIZE: [f64; 2] = [1.6, 1.2];
const CRUMB_VX: [f64; 2] = [-70.0, 70.0];
const CRUMB_VY: [f64; 2] = [40.0, 140.0];
const CRUMB_LIFE: [f64; 2] = [0.8, 1.4];
const PLUME_X: [f64; 2] = [-7.0, 7.0];
const PLUME_Y: [f64; 2] = [2.0, 12.0];
const PLUME_VX: [f64; 2] = [-25.0, 25.0];
const PLUME_VY: [f64; 2] = [70.0, 180.0];
const PLUME_LIFE: [f64; 2] = [1.8, 2.6];
const PLUME_SIZE: [f64; 2] = [9.0, 14.0];
const LOBE_FAN: [f64; 2] = [0.35, 0.6];
const LOBE_SP: [f64; 2] = [110.0, 210.0];
const LOBE_X: [f64; 2] = [2.0, 8.0];
const LOBE_Y: [f64; 2] = [2.0, 8.0];
const LOBE_LIFE: [f64; 2] = [1.6, 2.4];
const LOBE_SIZE: [f64; 2] = [8.0, 12.0];
const SKIRT_X: [f64; 2] = [4.0, 16.0];
const SKIRT_Y: [f64; 2] = [1.0, 5.0];
const SKIRT_VX: [f64; 2] = [70.0, 200.0];
const SKIRT_VY: [f64; 2] = [2.0, 12.0];
const SKIRT_LIFE: [f64; 2] = [1.4, 2.2];
const SKIRT_SIZE: [f64; 2] = [6.0, 9.0];
const SOIL_X: [f64; 2] = [-8.0, 8.0];
const SOIL_Y: [f64; 2] = [2.0, 8.0];
const SOIL_VX: [f64; 2] = [-40.0, 40.0];
const SOIL_VY: [f64; 2] = [40.0, 110.0];
const SOIL_LIFE: [f64; 2] = [1.2, 1.8];
const SOIL_SIZE: [f64; 2] = [6.0, 9.0];
const CRATER_R: f64 = 28.0;
const DOME_R: f64 = 15.0;
const BAND: [f64; 4] = [90.0, 0.16, 3.0, 0.45];
const FLOOR_LIGHT: [f64; 2] = [60.0, 10.0];
// the pixels that can sit within one block of the halo's cells: the dome, a spark's line
const DOME_PX: f64 = 700.0;
const SPARK_PX: f64 = 10.0;

fn extent(o: &Opts) -> Extent {
    let pen = Pen::fade(X0, Y0, X1, Y1);
    let on = |k: &str| o.num(k) > 0.0;
    let soft = |f: &Fly, size: f64, big: bool| pen.clip_soft(bounds::smoke(f, size, big), size, smoke_over(size, big));
    let mut e = crater_reach(CRATER_R).union(dome_reach(DOME_R)).union(ellipse_reach(0.0, 0.5, BAND[0], BAND[0] * BAND[1]));
    e = e.union(box_reach(-FLOOR_LIGHT[0], 1.0 - FLOOR_LIGHT[1], FLOOR_LIGHT[0], 1.0 + FLOOR_LIGHT[1]));
    let glow = o.num("blast_glow");
    e = e.union(halo_reach(dome_reach(DOME_R), DOME_PX, glow));
    if on("sparks") {
        let f = Fly::at(0.0, -2.0, SPARK_LIFE[1]).polar([-PI / 2.0 - SPARK_FAN, -PI / 2.0 + SPARK_FAN], SPARK_SP);
        let lit = pen.clip(bounds::spark(&f, 0.0), SPARK_R);
        e = e.union(halo_reach(lit, SPARK_PX * o.num("sparks"), glow));
    }
    // both sides of the V, cut by how far each slice is from the axis (it slows to the sides)
    for side in [-1.0, 1.0] {
        let ang = |u: f64| -PI / 2.0 + side * u;
        if on("grit") {
            e = e.union(slices(GRIT_FAN, 6, |u| {
                let a = if side < 0.0 { [ang(u[1]), ang(u[0])] } else { [ang(u[0]), ang(u[1])] };
                let f = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(GRIT_AT[0], GRIT_AT[1]).polar(a, [GRIT_SP[0] * (1.0 - GRIT_SLOW * u[1]), GRIT_SP[1] * (1.0 - GRIT_SLOW * u[0])]);
                pen.keep(bounds::grit(&f, 0.0, 2.0).grow(-2.0), 5.5)
            }));
        }
        if on("lobes") {
            let a = if side < 0.0 { [ang(LOBE_FAN[1]), ang(LOBE_FAN[0])] } else { [ang(LOBE_FAN[0]), ang(LOBE_FAN[1])] };
            let x = if side < 0.0 { [-LOBE_X[1], -LOBE_X[0]] } else { LOBE_X };
            let f = Fly::at(0.0, 0.0, LOBE_LIFE[1]).x(x[0], x[1]).y(-LOBE_Y[1], -LOBE_Y[0]).polar(a, LOBE_SP);
            e = e.union(soft(&f, LOBE_SIZE[1], true));
        }
    }
    // the clods thrown high, and what each kicks up where it lands: a puff of dust and a spray of crumbs
    let clods = o.num("clods") as i64;
    let lands = pen.sides(CLOD_EDGE);
    for (k, cs) in CLOD_S.iter().enumerate() {
        if clods <= if k == 0 { 0 } else { CLOD_BIG } {
            continue;
        }
        let s = cs[1];
        let spin = [-PI / 2.0 - CLOD_FAN[1], -PI / 2.0 + CLOD_FAN[1]];
        let f = Fly::at(0.0, CLOD_Y, CLOD_LIFE[1]).x(CLOD_X[0], CLOD_X[1]).polar(spin, CLOD_SP);
        let over = rock_over(s);
        e = e.union(lands.clip(bounds::bits(B::CHUNK, &f, 1.0, CLOD_DRAG, CLOD_BOUNCE, s, over), over));
        let at = lands.keep(bounds::bits(B::CHUNK, &f, 1.0, CLOD_DRAG, CLOD_BOUNCE, s, 0.0), 0.0);
        let xs = [-at.l, at.r];
        let size = CLOD_DUST_SIZE[1] + s;
        let puff = Fly::over([xs[0] + CLOD_DUST_AT[0], xs[1] + CLOD_DUST_AT[1]], [-0.5; 2], [-CLOD_DUST_VX[1], CLOD_DUST_VX[1]], [-CLOD_DUST_VY[1], -CLOD_DUST_VY[0]], CLOD_DUST_LIFE[1]);
        e = e.union(pen.clip_soft(bounds::dust(&puff, size), size, 1.5 * size + 0.5));
        let crumbs = Fly::over(xs, [-1.0; 2], CRUMB_VX, [-CRUMB_VY[1], -CRUMB_VY[0]], CRUMB_LIFE[1]);
        e = e.union(pen.keep(bounds::grit(&crumbs, 0.0, 1.0).grow(-1.0), 5.5));
    }
    // the dust: a plume punched up, a skirt rolling out along the floor, dark soil
    if on("plume") {
        let f = Fly::over(PLUME_X, [-PLUME_Y[1], -PLUME_Y[0]], PLUME_VX, [-PLUME_VY[1], -PLUME_VY[0]], PLUME_LIFE[1]);
        e = e.union(soft(&f, PLUME_SIZE[1], true));
    }
    if on("skirt") {
        let f = Fly::over([-SKIRT_X[1], SKIRT_X[1]], [-SKIRT_Y[1], -SKIRT_Y[0]], [-SKIRT_VX[1], SKIRT_VX[1]], [-SKIRT_VY[1], -SKIRT_VY[0]], SKIRT_LIFE[1]);
        e = e.union(soft(&f, SKIRT_SIZE[1], true));
    }
    if on("soil") {
        let f = Fly::over(SOIL_X, [-SOIL_Y[1], -SOIL_Y[0]], SOIL_VX, [-SOIL_VY[1], -SOIL_VY[0]], SOIL_LIFE[1]);
        e = e.union(soft(&f, SOIL_SIZE[1], false));
    }
    e
}

struct Dirt {
    e: Vec<u32>,
    f: Vec<u32>,
    r: Rng,
    clod: Stone,
    dust: u32,
    ps: Particles,
    clods: Rocks,
    glow: f64,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let e = fit(&o.ramp("palette"), 7);
    let f = fit(&o.ramp("fire"), 8);
    let r = Rng::new(o.num("seed"));
    let clod = Stone { light: e[5], body: e[3], shade: e[2], dust: 0 };
    let dust = mix(e[4], rgb(150.0, 140.0, 150.0), 0.2);
    let soil = mix(e[3], rgb(90.0, 80.0, 90.0), 0.2);
    let dark = mix(e[2], rgb(60.0, 52.0, 60.0), 0.3);
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let glow = o.num("blast_glow");
    ps.glow[P::SPARK as usize] = glow;
    let mut clods = Rocks::new(Box::new(|_| 0.0));

    // the charge: a few sparks out of the hole
    let n = |k: &str| o.num(k) as i64;
    for _ in 0..n("sparks") {
        let a = -PI / 2.0 + r.range(-SPARK_FAN, SPARK_FAN);
        let sp = r.roll(SPARK_SP);
        let life = r.roll(SPARK_LIFE);
        ps.spawn(P::SPARK, 0.0, -2.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
    }
    // the fountain: grit in a V, clods thrown high, a few pebbles
    for _ in 0..n("grit") {
        let side = r.sign();
        let a = -PI / 2.0 + side * r.roll(GRIT_FAN);
        let sp = r.roll(GRIT_SP) * (1.0 - GRIT_SLOW * (a + PI / 2.0).abs());
        let x = r.roll(GRIT_AT);
        let life = r.roll(GRIT_LIFE);
        let col = r.pick(&[e[1], e[2], e[2], e[3], e[3], e[4], e[5]]);
        let sz = if r.chance(0.45) { 2.0 } else { 1.0 };
        let dl = r.range(0.0, 0.06);
        ps.spawn(P::GRIT, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, dl, 0);
    }
    for i in 0..n("clods") {
        let side = r.sign();
        let a = -PI / 2.0 + side * r.roll(CLOD_FAN);
        let sp = r.roll(CLOD_SP);
        let x = r.roll(CLOD_X);
        let life = r.roll(CLOD_LIFE);
        let an = r.range(0.0, TAU);
        let va = r.range(-12.0, 12.0);
        let s = r.roll(CLOD_S[(i >= CLOD_BIG) as usize]);
        clods.add(Rock::new(Bit { kind: B::CHUNK, x, y: CLOD_Y, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: 1.0, drag: CLOD_DRAG, bounce: CLOD_BOUNCE, life, a: an, va, s, ..Bit::default() }, 0.0));
    }
    // the dust: a plume punched straight up, two lobes riding the V, and a skirt rolling out along the floor
    for _ in 0..n("plume") {
        let x = r.roll(PLUME_X);
        let y = -r.roll(PLUME_Y);
        let vx = r.roll(PLUME_VX);
        let vy = -r.roll(PLUME_VY);
        let life = r.roll(PLUME_LIFE);
        let col = if r.chance(0.6) { soil } else { dust };
        let sz = r.roll(PLUME_SIZE);
        let dl = r.range(0.0, 0.14);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, col, sz, dl, PF::BIG);
    }
    for _ in 0..n("lobes") {
        let side = r.sign();
        let a = -PI / 2.0 + side * r.roll(LOBE_FAN);
        let sp = r.roll(LOBE_SP);
        let x = side * r.roll(LOBE_X);
        let y = -r.roll(LOBE_Y);
        let life = r.roll(LOBE_LIFE);
        let col = if r.chance(0.5) { soil } else { dust };
        let sz = r.roll(LOBE_SIZE);
        let dl = r.range(0.02, 0.1);
        ps.spawn(P::SMOKE, x, y, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, dl, PF::BIG);
    }
    for _ in 0..n("skirt") {
        let s = r.sign();
        let x = s * r.roll(SKIRT_X);
        let y = -r.roll(SKIRT_Y);
        let vx = s * r.roll(SKIRT_VX);
        let vy = -r.roll(SKIRT_VY);
        let life = r.roll(SKIRT_LIFE);
        let sz = r.roll(SKIRT_SIZE);
        let dl = r.range(0.02, 0.1);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, dust, sz, dl, PF::BIG);
    }
    // dark soil thrown up with it, heavier and lower
    for _ in 0..n("soil") {
        let x = r.roll(SOIL_X);
        let y = -r.roll(SOIL_Y);
        let vx = r.roll(SOIL_VX);
        let vy = -r.roll(SOIL_VY);
        let life = r.roll(SOIL_LIFE);
        let sz = r.roll(SOIL_SIZE);
        let dl = r.range(0.0, 0.05);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, dark, sz, dl, 0);
    }
    Box::new(Dirt { e, f, r, clod, dust, ps, clods, glow, t: 0.0 })
}

impl Sim for Dirt {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (r, e, dust) = (&self.r, &self.e, self.dust);
        for b in self.clods.list.iter_mut() {
            b.pvy = b.b.vy;
        }
        self.clods.update(dt);
        // clods thud down: a puff of dust and a spray of crumbs where they land, the big ones break up
        let mut i = self.clods.list.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.clods.list[i];
            if b.b.x < X0 + CLOD_EDGE || b.b.x > X1 - CLOD_EDGE {
                self.clods.list.remove(i);
                continue;
            }
            let landed = (b.pvy > 0.0 && b.b.vy <= 0.0) || (b.b.rest && !b.thud);
            if !landed || b.pvy < 80.0 {
                if b.b.rest {
                    b.thud = true;
                }
                continue;
            }
            b.thud = b.b.rest;
            let mut j = 0.0;
            while j < 2.0 + js::round(b.b.s) {
                let x = b.b.x + r.range(CLOD_DUST_AT[0], CLOD_DUST_AT[1]);
                let vx = r.sign() * r.roll(CLOD_DUST_VX);
                let vy = -r.roll(CLOD_DUST_VY);
                let life = r.roll(CLOD_DUST_LIFE);
                let sz = r.range(CLOD_DUST_SIZE[0], CLOD_DUST_SIZE[1] + b.b.s);
                self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust, sz, 0.0, 0);
                j += 1.0;
            }
            let mut j = 0.0;
            while j < js::round(b.b.s * 3.0) {
                let vx = r.roll(CRUMB_VX);
                let vy = -r.roll(CRUMB_VY);
                let life = r.roll(CRUMB_LIFE);
                let col = r.pick(&[e[2], e[3], e[4]]);
                self.ps.spawn(P::GRIT, b.b.x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
                j += 1.0;
            }
            if b.b.s > 2.2 && b.pvy > 200.0 {
                b.b.s *= 0.6;
            }
        }
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 24.0, Y1);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (e, t) = (&self.e, self.t);
        crater(p, e, 0.0, CRATER_R, ease::out_cubic(js::min(1.0, t / 0.12)), 1.0 - smooth(D - 0.7, D - 0.1, t));
        let k = t / BAND[3];
        if k < 1.0 {
            p.on(Layer::Back);
            band(p, 0.0, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, BAND[2] * (1.0 - k)), 1.1 - k, &[e[2], e[4], e[5], e[6]], |g| js::sin(g) < 0.0, false);
        }
        draw_dirt(p, &mut self.ps, Pass::Back);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (e, f, t) = (&self.e, &self.f, self.t);
        let k = t / BAND[3];
        if k < 1.0 {
            band(p, 0.0, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, BAND[2] * (1.0 - k)), 1.1 - k, &[e[2], e[4], e[5], e[6]], |g| js::sin(g) >= 0.0, false);
        }
        // the flash out of the ground: a squat dome of white-hot air for a frame or two
        if t < 0.09 {
            p.glowing(self.glow, |p| dome(p, f, 0.0, DOME_R * (1.0 - t * 3.0), 1.0 - t / 0.09));
        }
        for b in &self.clods.list {
            rock(p, &b.b, b.heat, &self.clod, f);
        }
        draw_dirt(p, &mut self.ps, Pass::Front);
        pool(p, 0.0, 1.0, FLOOR_LIGHT[0], FLOOR_LIGHT[1], f[3], 0.5 * js::max(0.0, 1.0 - t / 0.3) * self.glow);
    }
}
