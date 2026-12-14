use super::lib_::{ring_fast, Drops, DROP_DRAG};
use pixelfx::core::bounds::{self, box_reach, halo_reach, rect, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Life steal",
        desc: "A target on the right is struck and bleeds red orbs; they hang a moment, then whip home as comet streaks and flood the caster crimson.",
        tags: &["shadow", "life-steal", "drain", "blood", "heal", "directional", "magic", "one-shot"],
        canvas: reach!(extent),
        duration: 2.2,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "palette": ["#14040a", "#3a0a14", "#6a101c", "#a01824", "#d42a30", "#ff5a50", "#ff9a8a", "#ffe6de"], "dark": "#2a1040", "orbs": 7, "orb_size": 1, "spread": 0.4, "burst": 1, "whip": 2600, "tail": 26, "drops": 14, "hit_sparks": 12, "arrive_sparks": 6, "flush": 0.45, "orbs_glow": 1, "wound_glow": 1, "caster_glow": 1, "seed": 11 }"##,
        controls: &[
            Control { key: "orbs", label: "Blood orbs", group: "Orbs", help: "Orbs bled from the target.", kind: ControlKind::Count { min: 2, max: 12 } },
            Control { key: "orb_size", label: "Orb size", group: "Orbs", help: "How big the orbs are.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control { key: "spread", label: "Fan spread", group: "Orbs", help: "How widely the orbs fan out as they burst.", kind: ControlKind::Num { min: 0.1, max: 0.7, step: 0.02 } },
            Control { key: "burst", label: "Burst speed", group: "Orbs", help: "How fast the orbs burst out.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "whip", label: "Whip speed", group: "Orbs", help: "How hard the orbs whip home to the caster.", kind: ControlKind::Num { min: 1200.0, max: 4500.0, step: 100.0 } },
            Control { key: "tail", label: "Tail length", group: "Orbs", help: "Length of the comet tails.", kind: ControlKind::Count { min: 10, max: 40 } },
            Control::glow("orbs_glow", "Orbs"),
            Control { key: "drops", label: "Blood drops", group: "Wound", help: "Drops of blood thrown from the wound.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "hit_sparks", label: "Hit sparks", group: "Wound", help: "Sparks thrown from the wound.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("wound_glow", "Wound"),
            Control { key: "arrive_sparks", label: "Arrival sparks", group: "Caster", help: "Sparks as each orb lands on the caster.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "flush", label: "Caster flush", group: "Caster", help: "How strongly the caster flushes crimson.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.05 } },
            Control::glow("caster_glow", "Caster"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let grasp = pose! { ..READY, crouch: 3, lean: 3, fx: 17, fy: -28, bx: -6, by: -21, ffx: 10, fbx: -9 };
    let fed = pose! { turn: 1.15, crouch: 0, lean: -3, hy: -1, fx: -13, fy: -37, bx: 14, by: -37, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        follow: Some(0.0),
        targets: vec![TargetDef { x: Some(104.0) }],
        poses: Some(vec![
            key(-0.46, READY.clone()),
            key(-0.2, pose! { ..READY, crouch: 4, lean: -2, fx: 3, fy: -27, bx: 8, by: -20 }),
            key_how(0.0, grasp.clone(), "snap"),
            key(0.4, grasp.clone()),
            key(0.7, pose! { ..grasp, fx: 13, fy: -26, lean: 1 }),
            key_how(0.8, pose! { ..fed, crouch: 2 }, "snap"),
            key(1.22, fed),
            key(1.7, pose! { turn: 1, crouch: 2, fx: -11, fy: -26, bx: 12, by: -26, ffx: -3, fbx: 4 }),
            key(2.2, READY.clone()),
        ]),
        hits: vec![
            Hit { t: 0.01, stop: Some(0.07), shake: Some(0.12), amp: Some(1.0), push: Some(1.6), straw: Some(12.0), skin: Skin::Is("red"), y: Some(-24.0), ..Hit::DEFAULT },
            Hit { t: 1.6, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

// the target point on the right, the caster's heart
const TX: f64 = 104.0;
const TY: f64 = -24.0;
const HX: f64 = 1.0;
const HY: f64 = -20.0;

// an orb launches at this speed with this sideways push and angle jitter, with a size from this range; it turns
// toward home after a time of HOME.0 + HOME.1 an orb + up to HOME.2
const LAUNCH: (f64, f64) = (100.0, 170.0);
const PUSH_X: f64 = 10.0;
const JITTER: f64 = 0.12;
const SIZE: (f64, f64) = (1.6, 2.4);
const HOME: (f64, f64, f64) = (0.36, 0.05, 0.04);
// an orb slows at BURST_DRAG until it turns, then is pulled home, its pull building over RAMP seconds, and is home
// within ARRIVE px
const BURST_DRAG: f64 = 5.0;
const HOME_DRAG: f64 = 2.2;
const RAMP: f64 = 3.0;
const ARRIVE: f64 = 6.0;
// the hit: how far the drops start from the target, their speed, the sparks' speed and life; the drops' share of
// gravity
const HIT_AT: f64 = 3.0;
const DROP_VX: (f64, f64) = (-40.0, 90.0);
const DROP_VY: (f64, f64) = (-140.0, -20.0);
const DROP_G: f64 = 0.8;
const HIT_V: (f64, f64) = (80.0, 170.0);
const HIT_LIFE: (f64, f64) = (0.15, 0.35);
// an arrival: sparks (speed, life, lift) and the embers (spread, y range, sideways speed, rise, life)
const ARRIVE_V: (f64, f64) = (40.0, 100.0);
const ARRIVE_LIFE: (f64, f64) = (0.12, 0.3);
const ARRIVE_LIFT: f64 = 20.0;
const EMBER_X: f64 = 8.0;
const EMBER_Y: (f64, f64) = (-6.0, 14.0);
const EMBER_VX: f64 = 10.0;
const EMBER_VY: (f64, f64) = (15.0, 35.0);
const EMBER_LIFE: (f64, f64) = (0.6, 1.1);
// the lit pixels that can sit within one block of the halo's cells: an orb's tail and head, the wound's bloom and ring, a
// drop's, a hit spark's, an arrival's spark, the flushed body's share
const ORB_PX: f64 = 26.0;
const WOUND_PX: f64 = 450.0;
const DROP_PX: f64 = 2.0;
const HIT_SPARK_PX: f64 = 3.0;
const ARRIVE_PX: f64 = 3.0;
const BODY_PX: f64 = 0.5;

// one step of an orb's flight: it bursts out slowing to a hover, then whips home, steering hard at the caster's heart,
// faster and faster; true on the step it gets home
fn steer(b: &mut Orb, t: f64, dt: f64, whip: f64) -> bool {
    let mut home = false;
    if t < b.home {
        b.vx -= b.vx * BURST_DRAG * dt;
        b.vy -= b.vy * BURST_DRAG * dt;
    } else {
        let dx = HX - b.x;
        let dy = HY - b.y;
        let d = js::hypot(dx, dy);
        let d = if d != 0.0 && !d.is_nan() { d } else { 1.0 };
        let pull = whip * js::min(1.0, (t - b.home) * RAMP);
        b.vx += (dx / d) * pull * dt;
        b.vy += (dy / d) * pull * dt;
        b.vx -= b.vx * HOME_DRAG * dt;
        b.vy -= b.vy * HOME_DRAG * dt;
        home = d < ARRIVE;
    }
    b.x += b.vx * dt;
    b.y += b.vy * dt;
    home
}

// the box every orb's head passes through, flying each launch angle, speed and turn time of the fan to its end
fn orbs_hull(o: &Opts) -> [[f64; 2]; 2] {
    let (n, spread, burst, whip) = (o.num("orbs"), o.num("spread"), o.num("burst"), o.num("whip"));
    let half = (n - 1.0) / 2.0 * spread + JITTER;
    let last = HOME.0 + (n - 1.0) * HOME.1 + HOME.2;
    let mut hull = [[TX, TX], [TY, TY]];
    for ai in 0..=16 {
        let an = -PI / 2.0 - half + 2.0 * half * ai as f64 / 16.0;
        for si in 0..3 {
            let sp = (LAUNCH.0 + (LAUNCH.1 - LAUNCH.0) * si as f64 / 2.0) * burst;
            for hi in 0..5 {
                let mut b = Orb { x: TX, y: TY, vx: js::cos(an) * sp + PUSH_X, vy: js::sin(an) * sp, home: HOME.0 + (last - HOME.0) * hi as f64 / 4.0, trail: Vec::new(), done: false, at: 0.0, size: 0.0 };
                let mut t = 0.0;
                loop {
                    t += SIM_STEP;
                    let done = steer(&mut b, t, SIM_STEP, whip);
                    hull = [[hull[0][0].min(b.x), hull[0][1].max(b.x)], [hull[1][0].min(b.y), hull[1][1].max(b.y)]];
                    if done || t > 3.0 {
                        break;
                    }
                }
            }
        }
    }
    hull
}

// the orbs and their heads, the wound's drops and sparks, the caster's flush, the arrival's sparks and embers, and the
// light they throw
fn extent(o: &Opts) -> Extent {
    let hull = orbs_hull(o);
    let big = SIZE.1 * o.num("orb_size");
    let orbs = rect(hull[0], hull[1]).grow(big + 1.5);
    let target = Extent::point(TX, TY);
    let wound = target.grow(WOUND_DISC + 1.0).union(target.grow(RING + 1.5)).union(target.grow(SPARKLE + 4.0));
    // the drops thrown from the wound, flying until they land
    let (xs, ys) = ([TX - HIT_AT, TX + HIT_AT], [TY - HIT_AT, TY + HIT_AT]);
    let g = GRAVITY * DROP_G;
    let fall = (-DROP_VY.0 + (DROP_VY.0 * DROP_VY.0 + 2.0 * g * -ys[0]).sqrt()) / g;
    let (sx, sy) = ([fly_span(DROP_VX.0, 0.0, DROP_DRAG, fall)[0], fly_span(DROP_VX.1, 0.0, DROP_DRAG, fall)[1]], sim_span(DROP_VY.0, g, 0.0, fall));
    let drops = Extent::new(-(xs[0] + sx[0]), -(ys[0] + sy[0]), xs[1] + sx[1], 0.0).grow(2.0);
    let hit = Fly::over([TX; 2], [TY; 2], [0.0; 2], [0.0; 2], HIT_LIFE.1).polar([0.0, TAU], [HIT_V.0, HIT_V.1]);
    let arrive = Fly::over([HX; 2], [HY; 2], [0.0; 2], [0.0; 2], ARRIVE_LIFE.1).polar([0.0, TAU], [ARRIVE_V.0, ARRIVE_V.1]).push([0.0; 2], [-ARRIVE_LIFT; 2]);
    let embers = Fly::over([HX - EMBER_X, HX + EMBER_X], [HY + EMBER_Y.0, HY + EMBER_Y.1], [-EMBER_VX, EMBER_VX], [-EMBER_VY.1, -EMBER_VY.0], EMBER_LIFE.1);
    let hit_sparks = bounds::spark(&hit, 0.0);
    let arrive_sparks = bounds::spark(&arrive, 0.0);
    let ember_ext = bounds::ember(&embers, 1.0);
    let (og, wg, cg) = (o.num("orbs_glow"), o.num("wound_glow"), o.num("caster_glow"));
    let mut e = orbs.union(wound).union(drops).union(hit_sparks).union(arrive_sparks).union(ember_ext);
    e = e
        .union(halo_reach(orbs, ORB_PX * o.num("orbs") * (o.num("tail") / 26.0 + 0.5) * 0.7, og))
        .union(halo_reach(wound, WOUND_PX, wg))
        .union(halo_reach(drops, DROP_PX * o.num("drops"), wg))
        .union(halo_reach(hit_sparks, HIT_SPARK_PX * o.num("hit_sparks"), wg))
        .union(halo_reach(arrive_sparks.union(ember_ext), ARRIVE_PX * o.num("arrive_sparks") + 10.0, cg));
    if let Some(a) = o.actor() {
        let body = box_reach(a.x, a.y, a.x + a.w, a.y + a.h).grow(1.0);
        e = e.union(body).union(halo_reach(body, a.w * a.h * BODY_PX * js::min(1.0, o.num("flush") * 10.0), cg));
    }
    e
}
const WOUND_DISC: f64 = 16.0;
const RING: f64 = 20.0;
const SPARKLE: f64 = 10.0;

struct Orb {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    home: f64,
    trail: Vec<[f64; 2]>,
    done: bool,
    at: f64,
    size: f64,
}
struct Stain {
    x: f64,
    t0: f64,
}
struct LifeSteal {
    c: Vec<u32>,
    r: Rng,
    a: Option<Actor>,
    ps: Particles,
    drops: Drops,
    stains: Vec<Stain>,
    orbs: Vec<Orb>,
    t: f64,
    hit: bool,
    flush: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let a = o.actor().cloned();
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[7], c[6], c[5]]), ..Default::default() });
    let drops = Drops::new(None, DROP_G);
    let n = o.num("orbs") as usize;
    let (spread, burst, osize) = (o.num("spread"), o.num("burst"), o.num("orb_size"));
    let mut orbs = Vec::new();
    for i in 0..n {
        let an = -PI / 2.0 + (i as f64 - (n as f64 - 1.0) / 2.0) * spread + r.range(-JITTER, JITTER);
        let sp = r.range(LAUNCH.0, LAUNCH.1) * burst;
        let home = HOME.0 + i as f64 * HOME.1 + r.range(0.0, HOME.2);
        let size = r.range(SIZE.0, SIZE.1) * osize;
        orbs.push(Orb { x: TX, y: TY, vx: js::cos(an) * sp + PUSH_X, vy: js::sin(an) * sp, home, trail: Vec::new(), done: false, at: 0.0, size });
    }
    Box::new(LifeSteal { c, r, a, ps, drops, stains: Vec::new(), orbs, t: 0.0, hit: false, flush: 0.0 })
}

impl Sim for LifeSteal {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let c = self.c.clone();
        let r = self.r.clone();
        let (whip, tail) = (o.num("whip"), o.num("tail") as usize);
        if !self.hit {
            self.hit = true;
            for _ in 0..o.num("drops") as usize {
                let x = TX + r.range(-HIT_AT, HIT_AT);
                let y = TY + r.range(-HIT_AT, HIT_AT);
                let vx = r.range(DROP_VX.0, DROP_VX.1);
                let vy = r.range(DROP_VY.0, DROP_VY.1);
                let s = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.drops.add(x, y, vx, vy, s);
            }
            for _ in 0..o.num("hit_sparks") as usize {
                let a = r.range(0.0, TAU);
                let sp = r.range(HIT_V.0, HIT_V.1);
                let life = r.range(HIT_LIFE.0, HIT_LIFE.1);
                self.ps.spawn(P::SPARK, TX, TY, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        for bi in 0..self.orbs.len() {
            if self.orbs[bi].done {
                continue;
            }
            if steer(&mut self.orbs[bi], t, dt, whip) {
                let b = &mut self.orbs[bi];
                b.done = true;
                b.at = t;
                self.flush = js::min(1.5, self.flush + 0.45);
                for _ in 0..o.num("arrive_sparks") as usize {
                    let a = r.range(0.0, TAU);
                    let sp = r.range(ARRIVE_V.0, ARRIVE_V.1);
                    let life = r.range(ARRIVE_LIFE.0, ARRIVE_LIFE.1);
                    self.ps.spawn(P::SPARK, HX, HY, js::cos(a) * sp, js::sin(a) * sp - ARRIVE_LIFT, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..3 {
                    let x = HX + r.range(-EMBER_X, EMBER_X);
                    let y = HY + r.range(EMBER_Y.0, EMBER_Y.1);
                    let vx = r.range(-EMBER_VX, EMBER_VX);
                    let vy = -r.range(EMBER_VY.0, EMBER_VY.1);
                    let life = r.range(EMBER_LIFE.0, EMBER_LIFE.1);
                    self.ps.spawn(P::EMBER, x, y, vx, vy, life, c[6], 1.0, 0.0, 0);
                }
            }
            let b = &mut self.orbs[bi];
            b.trail.insert(0, [b.x, b.y]);
            if b.trail.len() > tail {
                b.trail.pop();
            }
        }
        self.flush -= self.flush * 2.6 * dt;
        self.stains.retain(|s| !(t - s.t0 > 0.8));
        let stains = &mut self.stains;
        self.drops.update(dt, |x, _y, _v, _s| stains.push(Stain { x, t0: t }));
        self.ps.update(dt);
        // the wound's sparks fly in the first third of a second, the arrivals' sparks and embers after
        let (wg, cg) = (o.num("wound_glow"), o.num("caster_glow"));
        self.ps.glow[P::SPARK as usize] = if t < 0.5 { wg } else { cg };
        self.ps.glow[P::EMBER as usize] = cg;
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // the wound: a dark red bloom where the target was struck, thinning away
        let k = 1.0 - smooth(0.1, 0.9, t);
        if k > 0.0 {
            p.on(Layer::Base);
            p.glowing(o.num("wound_glow"), |p| p.disc(TX, TY, 6.0 + t * 10.0, c[2], 0.5 * k));
        }
        p.on(Layer::Back);
        for s in &self.stains {
            p.dot(s.x, -0.5, c[3], 1.0 - (t - s.t0) / 0.8);
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let (tail, flush_k) = (o.num("tail"), o.num("flush"));
        // the caster flushes crimson as the orbs land
        let fk = js::min(1.0, self.flush) * (1.0 - smooth(1.5, 2.05, t));
        if let Some(a) = &self.a {
            if fk > 0.03 {
                let pixels = a.pixels.as_deref().unwrap_or(&[]);
                let (aw, ah) = (a.w as usize, a.h as usize);
                p.glowing(o.num("caster_glow"), |p| {
                    for my in 0..ah {
                        for mx in 0..aw {
                            let c0 = pixels[my * aw + mx];
                            if c0 == 0 {
                                continue;
                            }
                            let l = luma(c0);
                            p.blend(a.x + mx as f64, a.y + my as f64, if l > 0.6 { c[6] } else if l > 0.4 { c[5] } else if l > 0.2 { c[4] } else { c[3] }, flush_k * fk);
                        }
                    }
                    if fk > 0.12 {
                        p.outline(&a.mask, a.x, a.y, if fk > 0.6 { c[6] } else if fk > 0.3 { c[5] } else { c[3] }, 1.0);
                    }
                });
            }
        }
        // the hit on the target
        p.glowing(o.num("wound_glow"), |p| {
            if t < 0.12 {
                sparkle(p, TX, TY, 10.0 * (1.0 - t / 0.12), c[7], c[5], 0.0);
            }
            let ru = t / 0.28;
            if ru < 1.0 {
                ring_fast(p, TX, TY, 4.0 + 16.0 * ease::out_cubic(ru), js::max(1.0, 2.0 * (1.0 - ru)), if ru < 0.4 { c[7] } else { c[5] }, 1.0);
            }
            self.drops.draw(p, c[3], c[6]);
        });
        // the orbs: comet tails tapering from a hot head through blood-red to a dark wine thread
        p.glowing(o.num("orbs_glow"), |p| {
            for b in &self.orbs {
                if b.done && t - b.at > 0.2 {
                    continue;
                }
                // the tail is swallowed after the head: it shortens rather than fades
                let n = if b.done { (b.trail.len() as f64 * (1.0 - (t - b.at) / 0.2)).floor() } else { b.trail.len() as f64 };
                let mut i = n - 1.0;
                while i >= 1.0 {
                    let iu = i as usize;
                    let u = i / (tail - 1.0);
                    let [x0, y0] = b.trail[iu - 1];
                    let [x1, y1] = b.trail[iu];
                    p.line(x1, y1, x0, y0, if u < 0.15 { c[7] } else if u < 0.35 { c[6] } else if u < 0.6 { c[5] } else if u < 0.8 { c[4] } else { c[2] }, 1.0);
                    if i < 7.0 {
                        p.disc(x1, y1, (b.size + 0.4) * (1.0 - i / 7.0), if u < 0.12 { c[6] } else { c[5] }, 0.8);
                    }
                    i -= 1.0;
                }
                if b.done {
                    continue;
                }
                let pulse = if t < b.home { 0.8 + 0.2 * js::sin(t * 30.0 + b.size * 9.0) } else { 1.0 };
                p.circle(b.x, b.y, b.size + 0.9, c[4], 1.0);
                p.circle(b.x, b.y, b.size * pulse, c[6], 1.0);
                p.px(b.x - 0.5, b.y - 0.5, WHITE);
            }
        });
        p.glowing(1.0, |p| self.ps.draw(p, None));
    }
}
