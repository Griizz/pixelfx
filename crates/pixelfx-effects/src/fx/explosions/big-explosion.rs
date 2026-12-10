// The blast recipe (fire puffs that cool into smoke, sparks, embers, burning brands, grit, rocks, scorch, rings) is
// adapted from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{
    cull, dome, draft, draw_ps, fire_ramp, glow_dome, heat_ramp, pool, rock, scorch, stone, trail, Column, ColumnOpts, DraftOpts, Plume, PlumeOpts, Rock, Rocks, Stone, TrailPt,
    NO_BOX,
};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 7.2;
const SIZE: [f64; 2] = [360.0, 300.0];
const ORIGIN: [f64; 2] = [180.0, 262.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Big explosion",
        desc: "A huge ground blast in three beats: a white dome, a rolling fireball that climbs into a mushrooming smoke column, heavy rocks, and fires left burning.",
        tags: &["explosion", "fire", "smoke", "debris", "mushroom", "big", "ground", "one-shot"],
        size: SIZE,
        origin: ORIGIN,
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"], "stone": "#4a3f69", "blast": 1, "smoke": 1, "sparks": 1, "embers": 1, "rocks": 26, "brands": 14, "seed": 11 }"##,
        controls: &[
            Control { key: "blast", label: "Blast size", group: "Blast", help: "Radius and force of the main detonation.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control { key: "smoke", label: "Smoke density", group: "Smoke", help: "How much smoke the mushroom cloud and column hold.", kind: ControlKind::Num { min: 0.3, max: 1.6, step: 0.1 } },
            Control { key: "sparks", label: "Spark density", group: "Sparks", help: "How many sparks each detonation throws.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "embers", label: "Ember density", group: "Sparks", help: "How many glowing embers drift out of the fire.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "rocks", label: "Rock count", group: "Debris", help: "Heavy rocks thrown up by the blast.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "brands", label: "Burning brands", group: "Debris", help: "Flaming scraps that land and keep burning.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Rock colour", group: "Colour", help: "Colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const RAD: f64 = 30.0;
const POWER: f64 = 1.45;
const EARTH: f64 = 1.6;
const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

// three detonations, a beat apart, climbing as they go
struct BlastDef {
    t: f64,
    x: f64,
    y: f64,
    rad: f64,
    power: f64,
    main: bool,
}
static BLASTS: [BlastDef; 3] = [
    BlastDef { t: 0.0, x: 0.0, y: -9.0, rad: RAD, power: POWER, main: true },
    BlastDef { t: 0.13, x: -17.0, y: -30.0, rad: 17.0, power: 0.9, main: false },
    BlastDef { t: 0.25, x: 15.0, y: -46.0, rad: 15.0, power: 0.8, main: false },
];

struct Flash {
    x: f64,
    y: f64,
    r: f64,
    life: f64,
    max: f64,
}
struct Ring {
    x: f64,
    y: f64,
    r0: f64,
    r1: f64,
    life: f64,
    max: f64,
    thick: f64,
    c: u32,
}

struct Big {
    f: Vec<u32>,
    fr: Vec<u32>,
    hr: Vec<u32>,
    sm: Vec<u32>,
    st: Stone,
    warm: u32,
    k_blast: f64,
    k_sparks: f64,
    k_embers: f64,
    n_rocks: i64,
    n_brands: i64,
    r: Rng,
    ps: Particles,
    blazes: Blazes,
    rocks: Rocks,
    lights: Lights,
    flashes: Vec<Flash>,
    rings: Vec<Ring>,
    plume: Plume,
    column: Column,
    t: f64,
    next: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let fr = fire_ramp(&f);
    let hr = heat_ramp(&fr);
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    let warm = mix(f[3], f[6], 0.45);
    let smoke = o.num("smoke");
    // the plume's smoke, lit on top to sooty underneath
    let sm = ramp(&["#83777f", "#6e6470", "#575060", "#3f3947", "#29242f"]);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let blazes = Blazes::new(&ps);
    let plume = Plume::new(
        r.clone(),
        PlumeOpts {
            x: 0.0,
            y: -34.0,
            rise: 118.0,
            tau: 1.25,
            drift: 4.0,
            tube: [9.0, 21.0],
            ring: [2.0, 19.0],
            grow: 1.0,
            n: 42.0 * smoke,
            size: [6.0, 11.0],
            swell: 0.9,
            spin: 2.6,
            spin_tau: 1.7,
            heat: 1.2,
            cool: 0.42,
            under: 0.5,
            tilt: 0.22,
            squash: 0.72,
            fade: [4.4, 6.4],
            spread: 22.0,
            ..PlumeOpts::DEFAULT
        },
    );
    let column = Column::new(r.clone(), ColumnOpts { w: 5.0, foot: 18.0, speed: 85.0, size: [7.0, 11.0], n: 28.0 * smoke, sway: 2.5, ..ColumnOpts::DEFAULT });
    Box::new(Big {
        f,
        fr,
        hr,
        sm,
        st,
        warm,
        k_blast: o.num("blast"),
        k_sparks: o.num("sparks"),
        k_embers: o.num("embers"),
        n_rocks: o.num("rocks") as i64,
        n_brands: o.num("brands") as i64,
        r,
        ps,
        blazes,
        rocks: Rocks::new(Box::new(|_| 0.0)),
        lights: Lights::new(),
        flashes: Vec::new(),
        rings: Vec::new(),
        plume,
        column,
        t: 0.0,
        next: 0,
    })
}

impl Big {
    fn top(&self) -> f64 {
        let s = self.plume.shape();
        s.y + s.tube * 0.45
    }
    fn blast(&mut self, b: &BlastDef) {
        let (r, f, st) = (&self.r, &self.f, self.st);
        let ps = &mut self.ps;
        let (x, y, main) = (b.x, b.y, b.main);
        let (rad, power) = if main { (b.rad * self.k_blast, b.power * self.k_blast) } else { (b.rad, b.power) };
        let (k_sparks, k_embers, n_rocks, n_brands) = (self.k_sparks, self.k_embers, self.n_rocks, self.n_brands);
        // the later beats flash and ring in the air; the first is a dome on the floor (drawn from t)
        if !main {
            self.flashes.push(Flash { x, y, r: rad * 1.05, life: 0.06, max: 0.06 });
            self.rings.push(Ring { x, y, r0: rad * 0.45, r1: rad * 2.7, life: 0.36, max: 0.36, thick: 3.0, c: f[5] });
            self.rings.push(Ring { x, y, r0: rad * 0.3, r1: rad * 1.6, life: 0.24, max: 0.24, thick: 1.8, c: f[3] });
        }
        // light: a big warm flare (raised for a ground blast, so it lights the air and the floor gets a pool)
        self.lights.add(x, if main { y - 24.0 } else { y }, if main { 72.0 } else { rad * 3.4 }, self.warm, 0.6 * power, 0.8);
        self.lights.add(x, if main { y - 12.0 } else { y }, if main { 44.0 } else { rad * 1.6 }, WHITE, 0.6, 0.1);
        let down = if main { 0.25 } else { PI }; // a ground blast throws nothing into the floor
        for _ in 0..5 {
            let xx = x + r.range(-2.5, 2.5);
            let yy = y + r.range(-2.5, 2.5);
            let vx = r.range(-20.0, 20.0);
            let vy = r.range(-40.0, -10.0);
            let life = r.range(0.18, 0.3);
            let sz = r.range(rad * 0.4, rad * 0.55);
            ps.spawn(P::FIRE, xx, yy, vx, vy, life, 0, sz, 0.0, 0);
        }
        for _ in 0..js::round(26.0 * power) as i64 {
            let a = if main { r.range(-PI - down, down) } else { r.range(0.0, TAU) };
            let d = r.range(0.0, rad * 0.55);
            let sp = r.range(40.0, 200.0) * power;
            let life = r.range(0.55, 1.15);
            let sz = r.range(rad * 0.22, rad * 0.46);
            let fl = if r.chance(0.45) { PF::SMOKES | PF::BIG } else { 0 };
            ps.spawn(P::FIRE, x + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * 0.8 - 40.0, life, 0, sz, 0.0, fl);
        }
        for _ in 0..5 {
            let a = r.range(-PI, 0.0);
            let d = r.range(rad * 0.1, rad * 0.5);
            let life = r.range(0.9, 1.5);
            let sz = r.range(rad * 0.15, rad * 0.26);
            let dl = r.range(0.06, 0.2);
            ps.spawn(P::SMOKE, x + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * 30.0, js::sin(a) * 20.0 - 30.0, life, hex("#221d26"), sz, dl, PF::BIG);
        }
        for _ in 0..js::round(8.0 * power) as i64 {
            let a = r.range(-PI, 0.0);
            let d = r.range(0.0, rad * 0.7);
            let sp = r.range(15.0, 90.0);
            let life = r.range(1.8, 2.8);
            let sz = r.range(rad * 0.26, rad * 0.4);
            let dl = r.range(0.12, 0.45);
            ps.spawn(P::SMOKE, x + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * 0.6 - 35.0, life, 0, sz, dl, PF::BIG);
        }
        for _ in 0..js::round(80.0 * power * k_sparks) as i64 {
            let a = r.range(0.0, TAU);
            let sp = r.range(170.0, if main { 470.0 } else { 380.0 });
            let life = r.range(0.2, 0.65);
            ps.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp - 70.0, life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..js::round(30.0 * power * k_embers) as i64 {
            let a = r.range(0.0, TAU);
            let sp = r.range(30.0, 150.0);
            let life = r.range(1.4, 3.0);
            ps.spawn(P::EMBER, x + js::cos(a) * rad * 0.4, y + js::sin(a) * rad * 0.4, js::cos(a) * sp, js::sin(a) * sp - 75.0, life, f[3], 1.0, 0.0, 0);
        }
        if !main {
            return;
        }
        // burning brands that land and keep the ground on fire
        for _ in 0..n_brands {
            let a = -PI / 2.0 + r.range(-1.3, 1.3);
            let sp = r.range(160.0, 340.0);
            let life = r.range(0.8, 1.5);
            ps.spawn(P::BRAND, x, y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
        }
        // the ground's part: dust rolling out along the floor, a dust column, grit and heavy rocks thrown up
        for _ in 0..18 {
            let s = r.sign();
            let xx = s * r.range(0.0, RAD * 0.6);
            let yy = -r.range(1.0, 6.0);
            let vx = s * r.range(3.0, 9.0) * RAD;
            let vy = -r.range(2.0, 15.0);
            let life = r.range(1.3, 2.2);
            let sz = r.range(8.0, 12.0);
            let dl = r.range(0.0, 0.06);
            ps.spawn(P::SMOKE, xx, yy, vx, vy, life, st.dust, sz, dl, PF::BIG);
        }
        for _ in 0..js::round(EARTH * 12.0) as i64 {
            let xx = r.range(-0.3, 0.3) * RAD;
            let yy = -r.range(2.0, RAD * 0.6);
            let vx = r.range(-15.0, 15.0);
            let vy = -r.range(60.0, 190.0) * EARTH * 0.6;
            let life = r.range(1.6, 2.6);
            let sz = r.range(8.0, 12.0);
            let dl = r.range(0.0, 0.15);
            ps.spawn(P::SMOKE, xx, yy, vx, vy, life, st.dust, sz, dl, PF::BIG);
        }
        for _ in 0..js::round(EARTH * RAD * 4.0) as i64 {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * 0.55;
            let sp = r.range(5.0, 15.0) * RAD * (1.0 - 0.45 * u.abs());
            let life = r.range(1.4, 2.4);
            let col = r.pick(&[st.light, st.body, st.body, st.shade]);
            let sz = if r.chance(0.45) { 2.0 } else { 1.0 };
            ps.spawn(P::GRIT, u * 0.25 * RAD, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
        for i in 0..n_rocks {
            let big = i < 10;
            let hot = r.chance(0.45);
            let sx = r.sign();
            let xx = r.range(-0.4, 0.4) * RAD;
            let vx = sx * r.range(30.0, if big { 120.0 } else { 150.0 });
            let vy = -r.range(if big { 280.0 } else { 320.0 }, if big { 480.0 } else { 560.0 });
            let life = r.range(3.6, 5.0);
            let an = r.range(0.0, TAU);
            let va = r.range(-14.0, 14.0);
            let s = if big { r.range(2.6, 3.8) } else { r.range(1.2, 2.4) };
            let heat = if hot { r.range(0.6, 1.0) } else { 0.0 };
            self.rocks.add(Rock::new(Bit { kind: B::CHUNK, x: xx, y: -4.0, vx, vy, g: 1.0, drag: 0.3, bounce: 0.3, life, a: an, va, s, ..Bit::default() }, heat));
        }
    }
}

impl Sim for Big {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        while self.next < BLASTS.len() && t >= BLASTS[self.next].t {
            let b = &BLASTS[self.next];
            self.next += 1;
            self.blast(b);
        }
        if t > 0.08 {
            self.plume.update(dt, None);
        }
        let s = self.plume.shape();
        let k = 1.0 - smooth(2.2, 3.1, t);
        let (r, f, st, sm) = (&self.r, &self.f, self.st, &self.sm);
        let ps = &mut self.ps;
        // the column: smoke and fire boil up off the floor into the fireball, dust is drawn in along the ground
        if t > 0.2 && t < 3.1 {
            if r.chance(8.0 * k * dt) {
                let x = r.range(-10.0, 10.0);
                let y = -r.range(1.0, 6.0);
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(40.0, 80.0);
                let life = r.range(1.5, 2.3);
                let sz = r.range(5.0, 8.0);
                ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, sz, 0.0, PF::BIG);
            }
            if t < 1.5 && r.chance(16.0 * dt) {
                let x = r.range(-6.0, 6.0);
                let y = -r.range(4.0, 14.0);
                let vx = r.range(-10.0, 10.0);
                let vy = -r.range(90.0, 150.0);
                let life = r.range(0.5, 0.8);
                let sz = r.range(4.0, 7.5);
                let fl = if r.chance(0.5) { PF::SMOKES | PF::BIG } else { 0 };
                ps.spawn(P::FIRE, x, y, vx, vy, life, 0, sz, 0.0, fl);
            }
            if t > 0.45 && r.chance(12.0 * k * dt) {
                let sg = r.sign();
                let x = sg * r.range(40.0, 120.0);
                let y = -r.range(1.0, 4.0);
                let vx = -sg * r.range(10.0, 30.0);
                let vy = -r.range(0.0, 5.0);
                let life = r.range(1.3, 1.9);
                let sz = r.range(3.5, 5.5);
                ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, sz, 0.0, PF::BIG);
            }
        }
        // the fireball sheds embers, then ash drifts down out of the cloud
        if t > 0.3 && t < 3.0 && r.chance(10.0 * self.plume.hot() * dt) {
            let a = r.range(0.0, TAU);
            let vx = js::cos(a) * r.range(40.0, 90.0);
            let vy = -r.range(10.0, 60.0);
            let life = r.range(1.2, 2.4);
            ps.spawn(P::EMBER, s.x + js::cos(a) * (s.ring + s.tube), s.y + js::sin(a) * s.tube * 0.5, vx, vy, life, f[3], 1.0, 0.0, 0);
        }
        if t > 1.4 && t < 4.6 && r.chance(7.0 * dt) {
            let x = s.x + r.range(-1.0, 1.0) * (s.ring + s.tube);
            let vx = r.range(-6.0, 6.0);
            let vy = r.range(0.0, 10.0);
            let life = r.range(2.0, 3.0);
            let col = r.pick(&[sm[1], sm[2], f[2]]);
            let sz = r.range(0.6, 1.2);
            ps.spawn(P::FLAKE, x, s.y + s.tube * 0.6, vx, vy, life, col, sz, 0.0, 0);
        }
        let top = self.top();
        self.column.update(dt, top, if t > 0.22 && t < 2.5 { 1.0 } else { 0.0 });
        draft(&mut self.ps, dt, DraftOpts { x: 0.0, top: s.y + s.tube * 0.4, w: 9.0 + 7.0 * js::min(1.0, t), up: 170.0, pull: 130.0, low: 12.0, reach: 130.0, k: 1.0 - smooth(2.5, 3.8, t), ..DraftOpts::DEFAULT });
        let mut i = self.flashes.len();
        while i > 0 {
            i -= 1;
            self.flashes[i].life -= dt;
            if self.flashes[i].life <= 0.0 {
                self.flashes.remove(i);
            }
        }
        let mut i = self.rings.len();
        while i > 0 {
            i -= 1;
            self.rings[i].life -= dt;
            if self.rings[i].life <= 0.0 {
                self.rings.remove(i);
            }
        }
        // rocks: molten ones cool and trail smoke and flame; every hard landing kicks up dust
        for b in self.rocks.list.iter_mut() {
            b.pvy = b.b.vy;
        }
        self.rocks.update(dt);
        let r = &self.r;
        let ps = &mut self.ps;
        let mut i = self.rocks.list.len();
        while i > 0 {
            i -= 1;
            let rk = &mut self.rocks.list[i];
            if rk.b.x < X0 + 4.0 || rk.b.x > X1 - 4.0 {
                self.rocks.list.remove(i);
                continue;
            }
            if rk.heat > 0.0 {
                rk.heat = js::max(0.0, rk.heat - dt * 0.3);
                if !rk.b.rest && rk.heat > 0.25 {
                    rk.pts.get_or_insert_with(Vec::new).push(TrailPt { x: rk.b.x, y: rk.b.y, t });
                    if r.chance(14.0 * dt) {
                        let life = r.range(0.16, 0.3);
                        let sz = r.range(1.2, 2.2);
                        ps.spawn(P::FIRE, rk.b.x, rk.b.y, rk.b.vx * 0.1, rk.b.vy * 0.1 - 8.0, life, 0, sz, 0.0, 0);
                    }
                } else if rk.b.rest && r.chance(3.0 * rk.heat * dt) {
                    let vx = r.range(-3.0, 3.0);
                    let vy = -r.range(5.0, 12.0);
                    let life = r.range(0.8, 1.4);
                    let sz = r.range(1.6, 2.6);
                    ps.spawn(P::SMOKE, rk.b.x, rk.b.y - 1.0, vx, vy, life, 0, sz, 0.0, 0);
                }
            }
            let landed = (rk.pvy > 0.0 && rk.b.vy <= 0.0) || (rk.b.rest && !rk.dusted);
            if landed && rk.pvy > 60.0 {
                let mut j = 0.0;
                while j < 2.0 + js::round(rk.b.s) {
                    let x = rk.b.x + r.range(-1.5, 1.5);
                    let vx = r.sign() * r.range(10.0, 50.0);
                    let vy = -r.range(2.0, 20.0);
                    let life = r.range(0.3, 0.7);
                    let sz = r.range(1.3, 1.0 + rk.b.s);
                    ps.spawn(P::DUST, x, -0.5, vx, vy, life, st.dust, sz, 0.0, 0);
                    j += 1.0;
                }
                if rk.heat > 0.5 && !rk.dusted {
                    let life = r.range(1.2, 2.2);
                    self.blazes.add(rk.b.x, -0.25, life, 0.45);
                }
            }
            if rk.b.rest {
                rk.dusted = true;
            }
            if let Some(pts) = rk.pts.as_mut() {
                while !pts.is_empty() && t - pts[0].t > 0.45 {
                    pts.remove(0);
                }
            }
        }
        self.blazes.update(dt, &mut self.ps);
        let blazes = &mut self.blazes;
        self.ps.update_with(dt, |x, y| {
            let life = r.range(3.0, 4.4);
            let power = r.range(0.7, 1.25);
            blazes.add(x, y - 0.25, life, power);
        });
        cull(&mut self.ps, X0, Y0, X1, Y1);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (f, st) = (&self.f, self.st);
        scorch(p, &self.hr, t, 52.0, 3.4, 1.0 - smooth(D - 1.6, D - 0.3, t), 3.0);
        let k = t / 0.6;
        if k < 1.0 {
            p.on(Layer::Back);
            band(p, 0.0, 0.5, 132.0 * ease::out_cubic(k), 0.16, js::max(1.0, 6.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, f[3], f[6]], |g| js::sin(g) < 0.0, false);
        }
        draw_ps(p, &mut self.ps, Pass::Back, &self.fr);
        p.on(Layer::Base);
        let top = self.top();
        self.column.draw(p, top, &self.fr, &self.sm, 1.0 - t / 1.4, self.plume.hot());
        self.plume.draw(p, &self.fr, &self.sm, None);
        self.blazes.draw_back(p);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (f, st) = (&self.f, self.st);
        let k = t / 0.6;
        if k < 1.0 {
            band(p, 0.0, 0.5, 132.0 * ease::out_cubic(k), 0.16, js::max(1.0, 6.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, f[3], f[6]], |g| js::sin(g) >= 0.0, false);
        }
        // the first beat: a white hero frame, a dome of white-hot air that cools into the fire, a flare, a shell of light
        if t < 0.04 {
            dome(p, f, 0.0, 44.0, 1.0);
            p.glow(0.0, -30.0, 68.0, WHITE, 0.6);
        } else if t < 0.11 {
            dome(p, f, 0.0, 38.0 - (t - 0.04) * 120.0, 1.0 - (t - 0.04) / 0.07);
        }
        for b in &self.rocks.list {
            if let Some(pts) = &b.pts {
                trail(p, pts, t, &self.fr, &self.sm, 0.45, 0.6 + b.b.s * 0.3, b.heat);
            }
            rock(p, &b.b, b.heat, &st, &self.fr);
        }
        draw_ps(p, &mut self.ps, Pass::Front, &self.fr);
        if t < 0.24 {
            flare(p, 0.0, -14.0, 70.0 * js::pow(1.0 - t / 0.24, 1.4), 1.0 - t / 0.24, f);
        }
        if t < 0.5 {
            let u = t / 0.5;
            let r = 34.0 + 80.0 * ease::out_cubic(u);
            p.ring(0.0, 0.0, r, js::max(1.0, 3.0 * (1.0 - u) + 0.5), if u < 0.3 { f[6] } else if u < 0.6 { f[5] } else { f[3] }, |_v: f64, a: f64| if js::sin(a) > 0.0 { 0.0 } else { js::min(1.0, (1.0 - u) * 1.6) });
            glow_dome(p, 0.0, 0.0, r, 6.0, f[4], 0.35 * (1.0 - u), NO_BOX);
        }
        for fl in &self.flashes {
            let k2 = fl.life / fl.max;
            let r = fl.r * (0.8 + 0.2 * k2);
            p.circle(fl.x, fl.y, r + 1.2, f[2], 1.0);
            p.circle(fl.x, fl.y, r, if k2 > 0.45 { f[6] } else { f[5] }, 1.0);
            p.circle(fl.x, fl.y, r * 0.6, if k2 > 0.45 { WHITE } else { f[6] }, 1.0);
        }
        for rg in &self.rings {
            let k2 = rg.life / rg.max;
            let e = 1.0 - js::pow(k2, 3.0);
            p.ring(rg.x, rg.y, rg.r0 + (rg.r1 - rg.r0) * e, js::max(1.0, rg.thick * k2 + 0.4), rg.c, js::min(1.0, k2 * 1.6));
        }
        // the fireball lights the floor under it while it burns
        let hot = self.plume.hot();
        let flash = js::max(0.0, 1.0 - t / 0.9);
        pool(p, 0.0, 1.0, 150.0, 22.0, f[3], 0.24 * hot + 0.5 * flash * flash);
        self.lights.draw(p);
    }
}
