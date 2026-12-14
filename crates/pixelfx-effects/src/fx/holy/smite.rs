use super::lib_::{back_peak, bolt_dev, oval, sparkle_reach};
use pixelfx::core::bounds::{bits, ellipse_reach, ember, glow_radius, grit, halo_reach, mote, reach, rect, smoke, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Smite",
        desc: "A glint marks the spot, then a bolt of light drops like a hammer: a white flash, a shockwave over the floor, stone chips flying and cracks that glow and cool.",
        tags: &["holy", "smite", "strike", "impact", "light", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: 2.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: GOLD
        options: r##"{ "palette": ["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"], "stone": "#5a5066", "hammer": 1, "hammer_glow": 1, "wave": 84, "sparks": 60, "shockwave_glow": 1, "cracks": 7, "crack_len": 1, "cracks_glow": 1, "chips": 14, "grit": 34, "dust": 9, "smoke": 4, "seed": 9 }"##,
        controls: &[
            Control { key: "hammer", label: "Hammer width", group: "Hammer", help: "How thick the falling bolt of light is.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control::glow("hammer_glow", "Hammer"),
            Control { key: "wave", label: "Shockwave reach", group: "Shockwave", help: "How far the shockwave rolls over the floor.", kind: ControlKind::Num { min: 40.0, max: 100.0, step: 1.0 } },
            Control { key: "sparks", label: "Sparks", group: "Shockwave", help: "Sparks thrown up by the impact.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control::glow("shockwave_glow", "Shockwave"),
            Control { key: "cracks", label: "Cracks", group: "Cracks", help: "Cracks in the floor.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "crack_len", label: "Crack length", group: "Cracks", help: "How far the cracks run.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control::glow("cracks_glow", "Cracks"),
            Control { key: "chips", label: "Stone chips", group: "Debris", help: "Large chips of stone that fly out and bounce.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Small grains of stone.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "dust", label: "Dust clouds", group: "Debris", help: "Dust that rolls out along the floor.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "smoke", label: "Crater smoke", group: "Debris", help: "Smoke lifting off the crater.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Colour of the floor stone.", kind: ControlKind::Color },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const TOP: f64 = -148.0;
const SY: f64 = 0.38;
const MARK: f64 = 0.42;
const HIT: f64 = 0.54;
const LEN: f64 = 44.0;
// the hammer: the shaft `HAMMER_BEAM` and head `HAMMER_HEAD` wide (times the option), the shaft that stands `HAMMER_Y0`
// under `TOP`, speed lines `SPEED_DX` to either side
const HAMMER_Y0: f64 = 5.0;
const HAMMER_BEAM: f64 = 9.0;
const HAMMER_HEAD: f64 = 13.0;
const SPEED_DX: f64 = 5.0;
// the mark: a ring of `MARK_RING`, blades of `MARK_L.0 + MARK_L.1 back_peak(MARK_L.2)` and `MARK_L.3` more as it falls,
// at y -2, and the faint light down to it from above (width, strength), which no pixel carries
const MARK_RING: f64 = 26.0;
const MARK_L: [f64; 4] = [3.0, 8.0, 2.0, 0.6];
const MARK_BEAM: [f64; 2] = [5.0, 0.12];
// the pixels that can sit within one block of the halo's cells: the hammer, the mark, the shockwave, the dome, the hero
// frame, the sparkle, a crack, the crater, a spark or a star
const HAMMER_PX: f64 = 300.0;
const MARK_PX: f64 = 80.0;
const WAVE_PX: f64 = 200.0;
const DOME_PX: f64 = 100.0;
const HERO_PX: f64 = 300.0;
const FLASH_PX: f64 = 30.0;
const CRACK_PX: f64 = 100.0;
const CRATER_PX: f64 = 40.0;
const BIT_PX: f64 = 6.0;
// the shockwave's band starts `BAND.0` out, is `BAND.1` thick and `BAND.2` as flat as the floor; the dome of air grows
// from `DOME.0` by `DOME.1`; the hero frame's circles; the sparkle's arm
const BAND: [f64; 3] = [6.0, 5.0, 0.8];
const DOME: [f64; 2] = [8.0, 40.0];
const HERO: [f64; 2] = [16.0, 19.0];
const FLASH_ARM: f64 = 16.0;
// a crack runs `CRACK_L` long (times `CRACK_STEEP.0` where it points at `CRACK_STEEP.1` of the way to the viewer or
// more) and strays by `CRACK_JAG` (jag, depth); its fork is `FORK.0` of it with jag `FORK.1` and depth `FORK.2`; the
// crater (rx, ry)
const CRACK_L: [f64; 2] = [30.0, 54.0];
const CRACK_STEEP: [f64; 2] = [0.6, 0.7];
const CRACK_JAG: [f64; 2] = [0.28, 4.0];
const FORK: [f64; 3] = [0.35, 0.3, 3.0];
const CRATER: [f64; 2] = [5.0, 1.6];
// the glints at the mark (x, y, vy, life, size), the sparks off the falling hammer (x, y behind the tip, vx, vy, life,
// size; only while the tip is `SHED_TIP` under the top), the impact's sparks (spread, speed, x, life), its stars,
// chips (also size, g, drag, bounce), grit, dust (x, y, vx, vy, life, delay) and crater smoke, and the embers and
// stars off the cracks (vx, vy, life; vy, life, size)
const GLINT: [f64; 4] = [10.0, 18.0, 0.4, 1.2];
const SHED_TIP: f64 = 50.0;
const SHED_X: [f64; 2] = [4.0, 7.0];
const SHED_Y: [f64; 2] = [4.0, 30.0];
const SHED_V: [f64; 3] = [20.0, 10.0, 40.0];
const SHED_LIFE: f64 = 0.3;
const SHED_SIZE: f64 = 0.7;
const SPARK_SPREAD: f64 = 1.25;
const SPARK_V: [f64; 2] = [110.0, 280.0];
const SPARK_X: f64 = 3.0;
const SPARK_LIFE: [f64; 2] = [0.25, 0.75];
const STAR_SPREAD: f64 = 1.0;
const STAR_V: [f64; 2] = [60.0, 160.0];
const STAR_X: f64 = 4.0;
const STAR_LIFE: [f64; 2] = [0.4, 0.9];
const STAR_SIZE: [f64; 2] = [0.8, 2.4];
const CHIP_SPREAD: f64 = 1.2;
const CHIP_V: [f64; 2] = [90.0, 230.0];
const CHIP_X: f64 = 5.0;
const CHIP_LIFE: [f64; 2] = [1.2, 1.8];
const CHIP_SIZE: [f64; 2] = [1.0, 3.0];
const CHIP_PHYS: [f64; 3] = [1.0, 0.4, 0.35];
const GRIT_V: [f64; 2] = [60.0, 220.0];
const GRIT_LIFE: [f64; 2] = [0.9, 1.5];
const DUST_X: [f64; 2] = [2.0, 10.0];
const DUST_Y: [f64; 2] = [1.0, 4.0];
const DUST_VX: [f64; 2] = [50.0, 130.0];
const DUST_VY: [f64; 2] = [2.0, 12.0];
const DUST_LIFE: [f64; 2] = [0.7, 1.2];
const DUST_SIZE: [f64; 2] = [3.5, 6.0];
const DUST_DELAY: f64 = 0.06;
const PLUME_X: f64 = 4.0;
const PLUME_Y: [f64; 2] = [2.0, 8.0];
const PLUME_VX: f64 = 8.0;
const PLUME_VY: [f64; 2] = [20.0, 45.0];
const PLUME_LIFE: [f64; 2] = [1.2, 1.8];
const PLUME_SIZE: [f64; 2] = [4.0, 6.0];
const PLUME_DELAY: f64 = 0.3;
const SPIT_VX: f64 = 8.0;
const SPIT_VY: [f64; 2] = [15.0, 35.0];
const SPIT_LIFE: [f64; 2] = [0.5, 0.9];
const SPIT_STAR: [f64; 4] = [4.0, 12.0, 0.6, 1.8];

// the hammer's column, the mark, the shockwave band, the dome of air and the hero frame with its sparkle, the cracks
// (and what they spit), the crater, the particles thrown from the hit, and what throws light of them; the hammer's
// width, the wave's reach, the cracks' length and the particle counts move them
fn extent(o: &Opts) -> Extent {
    let (hammer, wave, crack_len) = (o.num("hammer"), o.num("wave"), o.num("crack_len"));
    let head = HAMMER_HEAD * hammer / 2.0 + 1.0;
    let (hg, wg, kg) = (o.num("hammer_glow"), o.num("shockwave_glow"), o.num("cracks_glow"));
    let lit = |src: Extent, px: f64, k: f64| src.union(halo_reach(src, px, k));
    let mut e = lit(Extent::new(js::max(head, SPEED_DX + 1.0), -TOP, js::max(head, SPEED_DX + 1.0), 0.0), HAMMER_PX, hg);
    e = e.union(rect([0.0, 0.0], [TOP + 6.0, -2.0]).grow(glow_radius(MARK_BEAM[0], MARK_BEAM[1] * hg) + 0.5));
    let blade = (MARK_L[0] + MARK_L[1] * back_peak(MARK_L[2])) * (1.0 + MARK_L[3]);
    e = e.union(lit(ellipse_reach(0.0, 1.0, MARK_RING, MARK_RING * SY).union(reach(0.0, -2.0, blade)), MARK_PX, hg));
    let band = wave + BAND[0] + BAND[1] + 1.0;
    e = e.union(lit(ellipse_reach(0.0, 0.0, band, band * SY * BAND[2]), WAVE_PX, wg));
    e = e.union(lit(Extent::new(DOME[0] + DOME[1] + 0.5, DOME[0] + DOME[1] + 0.5, DOME[0] + DOME[1] + 0.5, 0.5), DOME_PX, wg));
    e = e.union(lit(reach(0.0, -6.0, HERO[1]), HERO_PX, wg)).union(lit(sparkle_reach(0.0, -8.0, FLASH_ARM), FLASH_PX, wg));
    // a crack's chord strays by `dev` to either side, so a point of it is at most `hypot(len, dev)` out; its fork starts
    // halfway along (on the screen, so its stray is not flattened)
    let (len, fork) = (CRACK_L[1] * crack_len, FORK[0] * CRACK_L[1] * crack_len);
    let dev = bolt_dev(len, CRACK_JAG[0], CRACK_JAG[1]);
    let fork_dev = bolt_dev(fork, FORK[1], FORK[2]);
    let span = js::hypot(len, dev);
    let (cx, up, down) = (js::max(span, 0.5 * span + fork + fork_dev), (dev + fork) * SY + fork_dev, js::max(span * SY, 0.5 * span * SY + fork * SY + fork_dev));
    let g = 1.5;
    e = e.union(lit(Extent::new(cx + g, up + g, cx + g, down + g), CRACK_PX, kg));
    e = e.union(lit(ellipse_reach(0.0, 0.0, CRATER[0], CRATER[1]), CRATER_PX, kg));
    let glint = Fly::at(0.0, 0.0, GLINT[2]).x(-GLINT[0], GLINT[0]).y(-GLINT[1], 0.0).speed([0.0, 0.0], [-12.0, -4.0]);
    e = e.union(lit(twinkle(&glint, GLINT[3]), BIT_PX, hg));
    let shed = Fly::at(0.0, 0.0, SHED_LIFE).x(-SHED_X[1], SHED_X[1]).y(TOP + SHED_TIP - SHED_Y[1], -SHED_Y[0]).speed([-SHED_V[0], SHED_V[0]], [-SHED_V[2], -SHED_V[1]]);
    e = e.union(lit(mote(&shed, SHED_SIZE), BIT_PX, hg));
    // thrown up at a speed within a fan about the vertical: the speed and the angle go together
    let fan = |spread: f64| [-PI / 2.0 - spread, -PI / 2.0 + spread];
    let sparks = Fly::at(0.0, -2.0, SPARK_LIFE[1]).x(-SPARK_X, SPARK_X).polar(fan(SPARK_SPREAD), SPARK_V);
    let stars = Fly::at(0.0, -4.0, STAR_LIFE[1]).x(-STAR_X, STAR_X).polar(fan(STAR_SPREAD), STAR_V);
    let chips = Fly::at(0.0, -2.0, CHIP_LIFE[1]).x(-CHIP_X, CHIP_X).polar(fan(CHIP_SPREAD), CHIP_V);
    let grits = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(-STAR_X, STAR_X).polar(fan(STAR_SPREAD), GRIT_V);
    let dust = Fly::at(0.0, 0.0, DUST_LIFE[1] + DUST_DELAY).x(-DUST_X[1], DUST_X[1]).y(-DUST_Y[1], -DUST_Y[0]).speed([-DUST_VX[1], DUST_VX[1]], [-DUST_VY[1], -DUST_VY[0]]);
    let plume = Fly::at(0.0, 0.0, PLUME_LIFE[1] + PLUME_DELAY).x(-PLUME_X, PLUME_X).y(-PLUME_Y[1], -PLUME_Y[0]).speed([-PLUME_VX, PLUME_VX], [-PLUME_VY[1], -PLUME_VY[0]]);
    let draw_r = 0.6 + 0.7 * CHIP_SIZE[1] + 1.5;
    e = e.union(lit(spark(&sparks, 0.0).union(twinkle(&stars, STAR_SIZE[1])), BIT_PX, wg)).union(bits(B::CHUNK, &chips, CHIP_PHYS[0], CHIP_PHYS[1], CHIP_PHYS[2], CHIP_SIZE[1], draw_r));
    e = e.union(grit(&grits, 0.0, 2.0)).union(smoke(&dust, DUST_SIZE[1], true)).union(smoke(&plume, PLUME_SIZE[1], false));
    let rim = Fly::at(0.0, 0.0, SPIT_LIFE[1]).x(-cx, cx).y(-up, down).speed([-SPIT_VX, SPIT_VX], [-SPIT_VY[1], -SPIT_VY[0]]);
    let flick = Fly::at(0.0, 0.0, SPIT_STAR[2]).x(-cx, cx).y(-up - 2.0, down - 2.0).speed([0.0, 0.0], [-SPIT_STAR[1], -SPIT_STAR[0]]);
    e.union(lit(ember(&rim, 1.0).union(twinkle(&flick, SPIT_STAR[3])), BIT_PX, kg))
}

// a chip of stone: lit side, shaded side, outline
fn chip(p: &mut Painter, b: &Bit, st: &[u32; 4]) {
    let outline = hex("#1a1422");
    let r = 0.6 + b.s * 0.7;
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    p.shade(b.x - r - 1.0, b.y - r - 1.0, b.x + r + 1.0, b.y + r + 1.0, |x, y, out| {
        let dx = x - b.x;
        let dy = y - b.y;
        let d = js::hypot(dx * 1.2, dy);
        if d > r + 0.9 {
            return 0;
        }
        let lit = dx * lx + dy * ly;
        out.c = if d > r {
            outline
        } else if lit < -0.3 {
            st[3]
        } else if lit > 0.5 {
            st[1]
        } else {
            st[2]
        };
        out.a = fade;
        0
    });
}

struct Crack {
    pts: Vec<[f64; 2]>,
    fork: Option<Vec<[f64; 2]>>,
    l: f64,
    cool: f64,
}

struct Smite {
    c: Vec<u32>,
    r: Rng,
    st: [u32; 4],
    dust: u32,
    ps: Particles,
    ph: Particles,
    pw: Particles,
    pc: Particles,
    chips: Bits,
    hg: f64,
    wg: f64,
    kg: f64,
    cracks: Vec<Crack>,
    t: f64,
    hit: bool,
    hammer: f64,
    wave: f64,
    sparks: usize,
    chips_n: usize,
    grit: usize,
    dust_n: usize,
    smoke: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let s0 = o.color("stone");
    let st = [scale(s0, 0.5), scale(s0, 0.75), s0, mix(scale(s0, 1.4), WHITE, 0.1)];
    let dust = mix(s0, hex("#8a8094"), 0.4);
    let mk = |g: &[u8], v: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[3]]), ..Default::default() });
        for &k in g {
            ps.glow[k as usize] = v;
        }
        ps
    };
    let (hg, wg, kg) = (o.num("hammer_glow"), o.num("shockwave_glow"), o.num("cracks_glow"));
    // the stone, grit and smoke throw no light; the glints at the mark and the sparks off the hammer, the impact's sparks
    // and stars, and what the cracks spit, each lit by its own glow
    let ps = mk(&[], 0.0);
    let ph = mk(&[P::STAR, P::MOTE], hg);
    let pw = mk(&[P::SPARK, P::STAR], wg);
    let pc = mk(&[P::EMBER, P::STAR], kg);
    let chips = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // cracks across the floor
    let ncr = o.num("cracks") as usize;
    let crack_len = o.num("crack_len");
    let cracks = (0..ncr)
        .map(|i| {
            let a = 0.12 + (i as f64 / (ncr - 1) as f64) * (PI - 0.24) + r.range(-0.12, 0.12);
            let l = r.range(CRACK_L[0], CRACK_L[1]) * if js::sin(a).abs() > CRACK_STEEP[1] { CRACK_STEEP[0] } else { 1.0 } * crack_len;
            let pts: Vec<[f64; 2]> = bolt(&r, 0.0, 0.0, js::cos(a) * l, js::sin(a) * l, CRACK_JAG[0], CRACK_JAG[1]).into_iter().map(|[x, z]| [x, z * SY]).collect();
            let fork = if pts.len() > 6 {
                let [mx, my] = pts[(pts.len() as f64 * 0.5).floor() as usize];
                let x1 = mx + js::cos(a + r.sign() * 0.7) * l * FORK[0];
                let y1 = my + js::sin(a + r.sign() * 0.7) * l * FORK[0] * SY;
                Some(bolt(&r, mx, my, x1, y1, FORK[1], FORK[2]))
            } else {
                None
            };
            Crack { pts, fork, l, cool: r.range(1.6, 2.1) }
        })
        .collect();
    Box::new(Smite { c, r, st, dust, ps, ph, pw, pc, chips, hg, wg, kg, cracks, t: 0.0, hit: false, hammer: o.num("hammer"), wave: o.num("wave"), sparks: o.num("sparks") as usize, chips_n: o.num("chips") as usize, grit: o.num("grit") as usize, dust_n: o.num("dust") as usize, smoke: o.num("smoke") as usize })
}

// the hammer of light: a heavy blunt bolt that falls faster and faster
fn tip_y(tt: f64) -> f64 {
    lerp(TOP - 6.0, 0.0, ease::in_cubic(seg(tt, MARK, HIT)))
}

impl Smite {
    fn hammer(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        if t < MARK || t >= HIT + 0.06 {
            return;
        }
        let y1 = if t >= HIT { 0.0 } else { tip_y(t) };
        let y0 = js::max(TOP + HAMMER_Y0, y1 - LEN * if t >= HIT { 1.0 - (t - HIT) / 0.06 } else { 1.0 });
        let white = t >= HIT;
        if y1 < TOP + 12.0 {
            return;
        }
        // speed lines above it
        p.glowing(self.hg, |p| {
        for [dx, k] in [[-SPEED_DX, 0.6], [-2.0, 0.9], [2.0, 0.8], [SPEED_DX, 0.5]] {
            if y0 > TOP + 2.0 {
                p.line(dx, js::max(TOP, y0 - 70.0), dx, y0, |u: f64| if u > 0.7 { c[6] } else { c[4] }, |u: f64| u * k);
            }
        }
        if y1 - 3.0 > y0 {
            p.beam(0.0, y0, 0.0, y1 - 3.0, HAMMER_BEAM * self.hammer, |_u: f64, v: f64| if white || v < 0.35 { WHITE } else if v < 0.7 { c[6] } else { c[5] }, 1.0);
        }
        // the head: wider, white hot
        p.beam(0.0, y1 - 6.0, 0.0, y1 - 1.0, HAMMER_HEAD * self.hammer, |_u: f64, v: f64| if v < 0.6 || white { WHITE } else { c[6] }, 1.0);
        });
    }

    fn crack(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        if t < HIT {
            return;
        }
        let grow = ease::out_cubic(seg(t, HIT, HIT + 0.1));
        for ck in &self.cracks {
            let paths: Vec<&Vec<[f64; 2]>> = match &ck.fork {
                Some(f) => vec![&ck.pts, f],
                None => vec![&ck.pts],
            };
            for (pi, path) in paths.into_iter().enumerate() {
                let n = js::max(1.0, js::round((path.len() as f64 - 1.0) * grow)) as usize;
                for i in 0..n {
                    let [x0, y0] = path[i];
                    let [x1, y1] = path[i + 1];
                    let d = js::hypot(x0, y0 / SY) / ck.l;
                    let heat = clamp01(1.0 - (t - HIT) / ck.cool - d * 0.5);
                    if heat <= 0.0 {
                        continue;
                    }
                    let col = if heat > 0.85 {
                        WHITE
                    } else if heat > 0.65 {
                        c[6]
                    } else if heat > 0.45 {
                        c[5]
                    } else if heat > 0.3 {
                        c[4]
                    } else if heat > 0.18 {
                        c[3]
                    } else {
                        c[2]
                    };
                    let a = if heat < 0.12 { heat / 0.12 } else { 1.0 };
                    p.line(x0, y0, x1, y1, col, a);
                    // wide and deep near the heart, a hairline at the tips
                    if d < 0.45 && pi == 0 {
                        p.line(x0, y0 + 1.0, x1, y1 + 1.0, if heat > 0.5 { c[4] } else { c[2] }, a);
                    }
                }
            }
        }
        // the crater glows at the heart and cools
        let h = clamp01(1.0 - (t - HIT) / 1.6);
        if h > 0.0 {
            oval(p, 0.0, 0.0, CRATER[0], CRATER[1], if h > 0.6 { WHITE } else if h > 0.3 { c[5] } else { c[3] }, js::min(1.0, h * 3.0), None);
        }
    }
}

impl Sim for Smite {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (c, r, t, st, dust) = (&self.c, &self.r, self.t, self.st, self.dust);
        if t < MARK && r.chance(0.25) {
            let x = r.range(-GLINT[0], GLINT[0]);
            let y = -r.range(0.0, GLINT[1]);
            let vy = -r.range(4.0, 12.0);
            let life = r.range(0.2, GLINT[2]);
            let col = if r.chance(0.5) { WHITE } else { c[6] };
            let size = r.range(0.5, GLINT[3]);
            self.ph.spawn(P::STAR, x, y, 0.0, vy, life, col, size, 0.0, 0);
        }
        // sparks shed off the sides of the falling hammer
        if t > MARK && t < HIT && tip_y(t) > TOP + SHED_TIP && r.chance(0.6) {
            let x = r.sign() * r.range(SHED_X[0], SHED_X[1]);
            let y = tip_y(t) - r.range(SHED_Y[0], SHED_Y[1]);
            let vx = r.range(-SHED_V[0], SHED_V[0]);
            let vy = -r.range(SHED_V[1], SHED_V[2]);
            let life = r.range(0.15, SHED_LIFE);
            self.ph.spawn(P::MOTE, x, y, vx, vy, life, c[6], SHED_SIZE, 0.0, 0);
        }
        if !self.hit && t >= HIT {
            self.hit = true;
            for _ in 0..self.sparks {
                let a = -PI / 2.0 + r.range(-SPARK_SPREAD, SPARK_SPREAD);
                let sp = r.range(SPARK_V[0], SPARK_V[1]);
                let x = r.range(-SPARK_X, SPARK_X);
                let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                self.pw.spawn(P::SPARK, x, -2.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..16 {
                let a = -PI / 2.0 + r.range(-STAR_SPREAD, STAR_SPREAD);
                let sp = r.range(STAR_V[0], STAR_V[1]);
                let x = r.range(-STAR_X, STAR_X);
                let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                self.pw.spawn(P::STAR, x, -4.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..self.chips_n {
                let a = -PI / 2.0 + r.range(-CHIP_SPREAD, CHIP_SPREAD);
                let sp = r.range(CHIP_V[0], CHIP_V[1]);
                let x = r.range(-CHIP_X, CHIP_X);
                let life = r.range(CHIP_LIFE[0], CHIP_LIFE[1]);
                let ba = r.range(0.0, TAU);
                let va = r.range(-14.0, 14.0);
                let s = r.int(CHIP_SIZE[0], CHIP_SIZE[1]);
                self.chips.add(Bit { kind: B::CHUNK, x, y: -2.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: CHIP_PHYS[0], drag: CHIP_PHYS[1], bounce: CHIP_PHYS[2], life, a: ba, va, s, ..Bit::default() });
            }
            for _ in 0..self.grit {
                let a = -PI / 2.0 + r.range(-1.0, 1.0);
                let sp = r.range(GRIT_V[0], GRIT_V[1]);
                let x = r.range(-STAR_X, STAR_X);
                let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
                let col = r.pick(&st[1..]);
                let size = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            // dust rolls out along the floor, a little smoke lifts off the crater
            for _ in 0..self.dust_n {
                let s = r.sign();
                let x = s * r.range(DUST_X[0], DUST_X[1]);
                let y = -r.range(DUST_Y[0], DUST_Y[1]);
                let vx = s * r.range(DUST_VX[0], DUST_VX[1]);
                let vy = -r.range(DUST_VY[0], DUST_VY[1]);
                let life = r.range(DUST_LIFE[0], DUST_LIFE[1]);
                let col = mix(dust, c[4], 0.18);
                let size = r.range(DUST_SIZE[0], DUST_SIZE[1]);
                let delay = r.range(0.0, DUST_DELAY);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, PF::BIG);
            }
            for _ in 0..self.smoke {
                let x = r.range(-PLUME_X, PLUME_X);
                let y = -r.range(PLUME_Y[0], PLUME_Y[1]);
                let vx = r.range(-PLUME_VX, PLUME_VX);
                let vy = -r.range(PLUME_VY[0], PLUME_VY[1]);
                let life = r.range(PLUME_LIFE[0], PLUME_LIFE[1]);
                let col = mix(dust, c[5], 0.25);
                let size = r.range(PLUME_SIZE[0], PLUME_SIZE[1]);
                let delay = r.range(0.05, PLUME_DELAY);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, 0);
            }
        }
        // the cracks spit embers while they're hot
        if t > HIT && t < HIT + 1.3 && r.chance(0.5) {
            let ck = &self.cracks[r.pick_index(self.cracks.len())];
            let q = r.pick(&ck.pts);
            if r.chance(0.75) {
                let vx = r.range(-SPIT_VX, SPIT_VX);
                let vy = -r.range(SPIT_VY[0], SPIT_VY[1]);
                let life = r.range(SPIT_LIFE[0], SPIT_LIFE[1]);
                self.pc.spawn(P::EMBER, q[0], q[1] - 1.0, vx, vy, life, c[5], 1.0, 0.0, 0);
            } else {
                let vy = -r.range(SPIT_STAR[0], SPIT_STAR[1]);
                let life = r.range(0.3, SPIT_STAR[2]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.8, SPIT_STAR[3]);
                self.pc.spawn(P::STAR, q[0], q[1] - 2.0, 0.0, vy, life, col, size, 0.0, 0);
            }
        }
        self.chips.update(dt);
        self.ps.update(dt);
        self.ph.update(dt);
        self.pw.update(dt);
        self.pc.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.glowing(self.kg, |p| self.crack(p));
        p.on(Layer::Base);
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Back));
            self.ph.draw(p, Some(Pass::Back));
            self.pw.draw(p, Some(Pass::Back));
            self.pc.draw(p, Some(Pass::Back));
        });
        let (c, t) = (&self.c, self.t);
        let k = seg(t, HIT, HIT + 0.42);
        p.on(Layer::Back);
        if t >= HIT && k < 1.0 {
            p.glowing(self.wg, |p| band(p, 0.0, 0.0, BAND[0] + self.wave * ease::out_cubic(k), SY * BAND[2], js::max(1.0, BAND[1] * (1.0 - k)), 1.15 - k, &c[3..], |g| js::sin(g) < 0.0, k < 0.12));
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // the mark: a glint on the floor and a ring closing on it
        if t < HIT {
            let u = seg(t, 0.0, MARK);
            let k = smooth(0.0, 0.08, t);
            let spin = t * 3.0;
            let rr = lerp(MARK_RING, 8.0, ease::in_out_cubic(u));
            p.on(Layer::Back);
            p.glowing(self.hg, |p| {
                oval(p, 0.0, 0.0, rr, rr * SY, |g: f64| if js::sin(g * 4.0 + spin) > 0.0 { WHITE } else { c[5] }, k * (0.65 + 0.35 * js::sin(t * 40.0)), None);
                oval(p, 0.0, 1.0, rr, rr * SY, c[3], k * 0.6, Some(&|g: f64| js::sin(g) > 0.0));
            });
            p.on(Layer::Base);
            let l = (MARK_L[0] + MARK_L[1] * ease::out_back_s(clamp01(t / 0.2), MARK_L[2])) * if t > MARK { 1.0 + MARK_L[3] * seg(t, MARK, HIT) } else { 1.0 };
            p.glowing(self.hg * k, |p| {
                for i in 0..4 {
                    let a = spin * 0.3 + (i as f64 * PI) / 2.0;
                    let len = if i % 2 != 0 { l * 0.6 } else { l };
                    p.line(0.0, -2.0, js::cos(a) * len, -2.0 + js::sin(a) * len, |v: f64| if v < 0.4 { WHITE } else { c[5] }, |v: f64| 1.2 - v);
                }
                p.px(0.0, -2.0, WHITE);
            });
            // the light down to it from above has no pixel of its own to come from
            p.glow_line(0.0, TOP + 6.0, 0.0, -2.0, MARK_BEAM[0], c[4], MARK_BEAM[1] * u * self.hg);
        }
        self.hammer(p);
        // the bolt's afterimage
        let ai = seg(t, HIT + 0.04, HIT + 0.55);
        if t > HIT + 0.04 && ai < 1.0 {
            let w = 1.0 + 4.0 * js::pow(1.0 - ai, 2.0);
            p.glowing(self.hg, |p| p.beam(0.0, TOP + 4.0, 0.0, -4.0, w, |_u: f64, v: f64| if v < 0.5 { WHITE } else { c[5] }, |u: f64, _v: f64| (0.3 + 0.7 * u) * (1.0 - ai * 0.5)));
        }
        let k = seg(t, HIT, HIT + 0.42);
        if t >= HIT && k < 1.0 {
            p.glowing(self.wg, |p| band(p, 0.0, 0.0, BAND[0] + self.wave * ease::out_cubic(k), SY * BAND[2], js::max(1.0, BAND[1] * (1.0 - k)), 1.15 - k, &c[3..], |g| js::sin(g) >= 0.0, k < 0.12));
        }
        // the air shock: a dome of light thrown up over the hit
        let d = seg(t, HIT, HIT + 0.28);
        if t >= HIT && d < 1.0 {
            let r = DOME[0] + DOME[1] * ease::out_cubic(d);
            p.glowing(self.wg, |p| p.arc(0.0, 0.0, r, js::max(1.0, 3.0 * (1.0 - d)), PI, TAU, |_u: f64, v: f64| if d < 0.2 || v > 0.6 { WHITE } else { c[5] }, 1.1 - d));
        }
        // the white hero frame
        if (HIT..HIT + 0.07).contains(&t) {
            p.glowing(self.wg, |p| {
                p.circle(0.0, -6.0, HERO[0], WHITE, 1.0);
                p.circle(0.0, -6.0, HERO[1], c[6], 0.6);
            });
        }
        for b in &self.chips.list {
            chip(p, b, &self.st);
        }
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Front));
            self.ph.draw(p, Some(Pass::Front));
            self.pw.draw(p, Some(Pass::Front));
            self.pc.draw(p, Some(Pass::Front));
        });
        if (HIT..HIT + 0.25).contains(&t) {
            p.glowing(self.wg, |p| sparkle(p, 0.0, -8.0, FLASH_ARM * (1.0 - (t - HIT) / 0.25), WHITE, c[5], 0.0));
        }
    }
}
