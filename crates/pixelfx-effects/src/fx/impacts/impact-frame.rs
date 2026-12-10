use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Impact frame",
        desc: "An anime impact: two frames of white with black burst lines rushing at the hit, two frames inverted, then the lines pull out past the edges and vanish.",
        tags: &["impact", "hit", "anime", "manga", "flash", "speed-lines", "screen", "one-shot"],
        screen: true,
        geometry: fixed!(size: [W, H], origin: [OX, OY]),
        duration: 0.3,
        loop_: false,
        fps: 30.0,
        bg: "black",
        options: r##"{ "palette": ["#000000", "#ffffff"], "lines": 64, "hole": 1, "core": 1, "pull": 1, "seed": 19 }"##,
        controls: &[
            Control { key: "lines", label: "Burst lines", group: "Lines", help: "Black wedges rushing in at the hit.", kind: ControlKind::Count { min: 12, max: 128 } },
            Control { key: "hole", label: "Clear centre", group: "Lines", help: "How far from the hit the lines start.", kind: ControlKind::Num { min: 0.4, max: 1.8, step: 0.05 } },
            Control { key: "pull", label: "Pull-out reach", group: "Lines", help: "How far the lines pull out past the edges at the end.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "core", label: "Burst size", group: "Burst", help: "Size of the jagged burst at the middle.", kind: ControlKind::Num { min: 0.4, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Ink and paper", group: "Colour", help: "Ink, then paper colour.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const W: f64 = 320.0;
const H: f64 = 180.0;
const OX: f64 = 160.0;
const OY: f64 = 90.0;
const FRAME: f64 = 1.0 / 30.0; // the beats are whole frames: 2 white, 2 inverted, 4 pulling out

struct BurstLine {
    a: f64,
    inner: f64,
    w: f64,
}

// burst lines: wedges aimed at the hit from past the edges, each its own width and reach, in angle order
fn burst(r: &Rng, n: usize) -> Vec<BurstLine> {
    (0..n)
        .map(|i| {
            let thick = r.chance(0.18);
            let a = ((i as f64 + r.range(0.1, 0.9)) / n as f64) * TAU;
            let inner = if thick { r.range(30.0, 48.0) } else { r.range(18.0, 70.0) };
            let w = if thick { r.range(5.0, 8.0) } else { r.range(1.2, 3.6) };
            BurstLine { a, inner, w }
        })
        .collect()
}

// the jagged burst at the middle: a spiky star whose points shift every frame
fn spikes(a: f64, ph: f64) -> f64 {
    10.0 + 6.0 * js::sin(a * 5.0 + ph).abs() + 4.0 * js::sin(a * 11.0 + ph * 2.7).abs() + 2.0 * js::sin(a * 23.0 + ph)
}

struct ImpactFrame {
    ink: u32,
    paper: u32,
    masks: Vec<Vec<u8>>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 3);
    let r = Rng::new(o.num("seed"));
    let (ink, paper) = (c[0], c[2]);
    let (x0, y0) = (-OX, -OY);
    let n_lines = o.num("lines") as usize;
    let (hole, pull, core_k) = (o.num("hole"), o.num("pull"), o.num("core"));
    let sets = [burst(&r, n_lines), burst(&r, n_lines)];
    let mut jit = [[0.0; 2]; 2];
    for j in jit.iter_mut() {
        let a = js::round(r.range(-2.0, 2.0));
        let b = js::round(r.range(-1.0, 1.0));
        *j = [a, b];
    }
    let ph = [r.range(0.0, TAU), r.range(0.0, TAU), r.range(0.0, TAU), r.range(0.0, TAU)];
    // every frame is fixed, so work each one out once: which pixels are ink (1) or paper (2), 0 for nothing
    let (wi, hi) = (W as usize, H as usize);
    let mut masks = Vec::with_capacity(8);
    for f in 0..8usize {
        let ff = f as f64;
        let mut m = vec![0u8; wi * hi];
        let set = &sets[f % 2];
        let n = set.len();
        let nf = n as f64;
        let [jx, jy] = if f < 4 { jit[f % 2] } else { [0.0, 0.0] };
        let reach = if f < 4 { 0.0 } else { js::pow((ff - 3.0) / 4.5, 1.5) };
        let thin = if f < 4 { 1.0 } else { 1.0 - (ff - 3.0) / 5.5 };
        for j in 0..hi {
            for i in 0..wi {
                let x = x0 + i as f64 + 0.5 - jx;
                let y = y0 + j as f64 + 0.5 - jy;
                let rho = js::hypot(x, y * 1.35);
                let ang = js::atan2(y * 1.35, x);
                let slot = ((((ang % TAU) + TAU) % TAU) / (TAU / nf)).floor();
                let mut line = false;
                let mut k = -1.0;
                while k <= 1.0 && !line {
                    let l = &set[((slot + k + nf) % nf) as usize];
                    let mut d = (((ang - l.a) % TAU) + TAU) % TAU;
                    if d > PI {
                        d = TAU - d;
                    }
                    let inner = l.inner * hole + reach * 150.0 * pull;
                    let hw = l.w * clamp01((rho - inner) / 40.0) * thin;
                    line = rho > inner && d * rho < js::max(0.5, hw);
                    k += 1.0;
                }
                m[j * wi + i] = if f < 4 {
                    let r2 = js::hypot(x, y * 1.1);
                    let core = spikes(js::atan2(y * 1.1, x), ph[f]) * (if f == 0 { 0.85 } else { 1.0 + ff * 0.08 }) * core_k;
                    if r2 < core {
                        if r2 < 4.0 + ff {
                            2
                        } else {
                            1
                        }
                    } else if line {
                        1
                    } else {
                        2
                    }
                } else if line {
                    2
                } else {
                    0
                };
            }
        }
        masks.push(m);
    }
    Box::new(ImpactFrame { ink, paper, masks, t: 0.0 })
}

impl Sim for ImpactFrame {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let f = (self.t / FRAME + 1e-6).floor();
        if f >= 8.0 {
            return;
        }
        // two frames of ink on paper, two inverted, then paper lines pulling out over the scene
        let m = &self.masks[f as usize];
        let inv = f == 2.0 || f == 3.0;
        let ink = if inv { self.paper } else { self.ink };
        let paper = if inv { self.ink } else { self.paper };
        let big_paper = self.paper;
        let (x0, y0) = (-OX, -OY);
        p.shade(x0, y0, x0 + W, y0 + H, |x, y, _| {
            let i = (x - x0).floor();
            let j = (y - y0).floor();
            if i < 0.0 || j < 0.0 || i >= W || j >= H {
                return 0;
            }
            let v = m[j as usize * W as usize + i as usize];
            if v == 1 {
                ink
            } else if v == 2 {
                if f < 4.0 {
                    paper
                } else {
                    big_paper
                }
            } else {
                0
            }
        });
    }
}
