use super::lib_::{heart_pal, panel, shake, PanelCol, PanelOpts, HEART};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Health bar hit",
        desc: "A segmented health bar takes a hit: it jolts and dips, the lost chunk flashes white and sheds chips, holds, then drains away behind a sparking edge.",
        tags: &["ui", "health", "hud", "damage", "bar", "one-shot"],
        size: [160.0, 64.0],
        origin: [80.0, 30.0],
        duration: 2.0,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#1a0508", "#4a0b12", "#8c1420", "#d42a2e", "#ff5a4a", "#ff9a86", "#ffd8cc", "#ffffff"], "from": 0.8, "to": 0.45, "seed": 3 }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const HIT: f64 = 0.2;
const DRAIN: f64 = 0.62;
const DRAINED: f64 = 1.05;
const FOLD: f64 = 1.62;
const BX: f64 = -48.0;
const BW: f64 = 104.0;
const BY: f64 = -4.0;
const BH: f64 = 8.0;
const CELLS: usize = 10;
fn ink() -> PanelCol {
    PanelCol { outline: hex("#0d0a14"), rim: hex("#4a4060"), top: hex("#2a2338"), body: hex("#1e1929"), low: hex("#141019") }
}

struct HealthBarHit {
    c: Vec<u32>,
    r: Rng,
    from: f64,
    to: f64,
    seed: f64,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    pale: u32,
    pal: Vec<(char, u32)>,
    t: f64,
    hit: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let from = clamp01(o.num("from"));
    let to = clamp01(js::min(o.num("to"), from));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    let bits = Bits::new(BitsOpts::default());
    let lights = Lights::new();
    let pale = mix(c[6], hex("#ffe9a8"), 0.5);
    let pal = heart_pal(&c);
    Box::new(HealthBarHit { c, r, from, to, seed: o.num("seed"), ps, bits, lights, pale, pal, t: 0.0, hit: false })
}

impl HealthBarHit {
    // the white chunk's right end: holds, then drains down to the new value
    fn ghost_at(&self, t: f64) -> f64 {
        if t < DRAIN {
            self.from
        } else {
            self.from - (self.from - self.to) * ease::in_out_quad(seg(t, DRAIN, DRAINED))
        }
    }
}

impl Sim for HealthBarHit {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (from, to) = (self.from, self.to);
        let r = self.r.clone();
        let c = &self.c;
        if !self.hit && t >= HIT {
            self.hit = true;
            self.lights.add(BX + BW * (to + from) / 2.0, BY + 4.0, 50.0, c[5], 0.7, 0.3);
            self.lights.add(BX + BW * (to + from) / 2.0, BY + 4.0, 24.0, WHITE, 0.6, 0.08);
            // chips break off the lost chunk
            for _ in 0..12 {
                let x = BX + BW * r.range(to, from);
                let an = -PI / 2.0 + r.range(-1.2, 1.2);
                let sp = r.range(50.0, 130.0);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x,
                    y: BY + r.range(1.0, 7.0),
                    vx: js::cos(an) * sp,
                    vy: js::sin(an) * sp,
                    g: 0.45,
                    drag: 1.2,
                    life: r.range(0.35, 0.6),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(1.5, 3.0),
                    c: r.pick(&[c[7], c[6], c[5], c[4]]),
                    ..Bit::default()
                });
            }
            for _ in 0..10 {
                let an = r.range(0.0, TAU);
                let sp = r.range(60.0, 160.0);
                let x = BX + BW * r.range(to, from);
                let life = r.range(0.12, 0.26);
                self.ps.spawn(P::SPARK, x, BY + 4.0, js::cos(an) * sp, js::sin(an) * sp * 0.6 - 30.0, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // the draining edge sparks as it runs back
        if t > DRAIN && t < DRAINED && r.chance(0.5) {
            let x = BX + BW * self.ghost_at(t);
            let y = BY + r.range(1.0, 7.0);
            let vx = r.range(-20.0, 60.0);
            let vy = -r.range(20.0, 70.0);
            let life = r.range(0.1, 0.22);
            self.ps.spawn(P::SPARK, x, y, vx, vy, life, WHITE, 1.0, 0.0, 0);
        }
        self.bits.update(dt);
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let [jx, jy] = shake(t, 3.0, HIT, 0.28, self.seed, 32.0);
        let dip = if t > HIT { js::round(3.0 * js::exp(-(t - HIT) * 10.0) * js::cos((t - HIT) * 24.0)) } else { 0.0 };
        let open = ease::out_back_s(seg(t, 0.0, 0.14), 2.0) * (1.0 - ease::in_back_s(seg(t, FOLD, FOLD + 0.18), 2.0));
        if open > 0.04 {
            let ox = jx;
            let oy = jy + dip;
            let h = 18.0 * open;
            let y0 = -9.0 + (18.0 - h) / 2.0;
            // the frame flashes red on the hit
            let red = t >= HIT && t < HIT + 0.07;
            let ink = ink();
            panel(p, BX - 22.0 + ox, y0 + oy, BW + 26.0, h, if red { PanelCol { outline: c[4], rim: c[6], ..ink } } else { ink }, PanelOpts { r: js::min(5.0, h / 2.0), ..PanelOpts::default() });
            if open > 0.75 {
                // the track, then the fill (red, lit on top, dark below), the white chunk, and the cell dividers
                let val = if t < HIT { self.from } else { self.to };
                let ghost = if t < HIT { self.from } else { self.ghost_at(t) };
                let white = t >= HIT && t < HIT + 0.07;
                p.rect(BX + ox, BY + oy, BW, BH, hex("#0d0a14"), 1.0);
                let pale = self.pale;
                p.shade(BX + ox, BY + oy, BX + BW + ox, BY + BH + oy, |x, y, _out| {
                    let u = (x - BX - ox) / BW;
                    let v = y - BY - oy;
                    if u < val {
                        return if v < 1.0 { c[6] } else if v < 2.0 { c[5] } else if v < 5.0 { c[4] } else if v < 7.0 { c[3] } else { c[2] };
                    }
                    if u < ghost {
                        return if white { WHITE } else if v < 1.0 { WHITE } else if v < 6.0 { pale } else { c[5] };
                    }
                    if v < 1.0 {
                        hex("#2a2338")
                    } else {
                        hex("#191424")
                    }
                });
                for i in 1..CELLS {
                    p.rect(BX + ox + js::round((BW * i as f64) / CELLS as f64), BY + oy, 1.0, BH, hex("#0d0a14"), 1.0);
                }
                // the new edge of the health glints, and a hot spark rides the draining edge
                if t > HIT {
                    p.rect(BX + ox + js::round(BW * val) - 1.0, BY + oy, 1.0, BH, c[7], 1.0);
                }
                if t > DRAIN && t < DRAINED {
                    let gx = BX + ox + BW * ghost;
                    p.rect(gx - 1.0, BY + oy - 1.0, 2.0, BH + 2.0, WHITE, 1.0);
                    p.glow(gx, BY + oy + 4.0, 10.0, c[5], 0.6);
                }
                p.glow(BX + ox + BW * val * 0.5, BY + oy + 4.0, BW * 0.4, c[3], 0.12);
                // the heart: jumps and flashes white on the hit, glints before it
                let hk = t - HIT;
                let hop = if hk > 0.0 { js::round(-3.0 * js::exp(-hk * 12.0) * js::cos(hk * 22.0).abs()) } else { 0.0 };
                p.sprite(HEART, &self.pal, BX - 17.0 + ox, oy - 6.0 + hop, &SpriteOpts::default());
                if hk > 0.0 && hk < 0.07 {
                    let wp = [('k', 0), ('w', WHITE), ('h', WHITE), ('o', WHITE), ('m', WHITE), ('d', c[6])];
                    p.sprite(HEART, &wp, BX - 17.0 + ox, oy - 6.0 + hop, &SpriteOpts::default());
                }
                p.glow(BX - 11.0 + ox, oy, 10.0, c[4], 0.25 + (if hk > 0.0 && hk < 0.2 { 0.4 } else { 0.0 }));
                if t < HIT && (t * 2.5) % 1.0 < 0.3 {
                    sparkle(p, BX - 14.0 + ox, oy - 3.0, 2.0, c[7], c[6], 0.3);
                }
            }
        }
        self.bits.draw(p);
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
