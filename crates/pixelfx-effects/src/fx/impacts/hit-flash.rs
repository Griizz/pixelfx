use pixelfx::core::bounds::{ray_reach, reach};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Hit flash",
        desc: "The character takes damage: a white frame, then their own colors flushed red and blinking white, cooling off, while comic hit lines jab in at them.",
        tags: &["impact", "hit", "damage", "hurt", "flash", "blink", "actor", "comic", "one-shot"],
        geometry,
        duration: 0.5,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "palette": ["#14040a", "#3a0a14", "#6a101c", "#a01824", "#d42a30", "#ff5a50", "#ff9a8a"], "lines": 7, "side": 1, "rays": 8, "seed": 17 }"##,
        controls: &[
            Control { key: "lines", label: "Hit lines", group: "Blow", help: "Comic lines jabbing in at the body.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "rays", label: "Burst rays", group: "Blow", help: "Rays of the small hot burst where the blow lands.", kind: ControlKind::Count { min: 2, max: 16 } },
            Control { key: "side", label: "Blow side", group: "Blow", help: "Which side the blow lands on: 1 front, -1 back.", kind: ControlKind::Num { min: -1.0, max: 1.0, step: 1.0 } },
            Control { key: "palette", label: "Flush palette", group: "Colour", help: "Colours the character flushes through, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let blown = pose! { x: -5, crouch: 4, lean: -5, hx: -1, fx: 8, fy: -33, bx: -11, by: -27, ffx: 9, ffy: -7, fbx: -6 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.26, pose! { ..READY, x: 0 }),
            key_how(0.0, blown.clone(), "snap"),
            key(0.16, pose! { ..blown, x: -8, crouch: 5 }),
            key(0.42, pose! { ..blown, x: -8, crouch: 5, lean: -2, fx: 9, fy: -22, bx: 6, by: -20, ffy: -4 }),
            key(0.86, pose! { ..READY, x: 0 }),
        ]),
        hits: vec![Hit { t: 0.0, stop: Some(0.07), shake: Some(0.14), amp: Some(2.0), ..Hit::DEFAULT }],
        ..Act::DEFAULT
    }
}

// the beats, by frame at 30 fps: white, white, red, red, white rim, red cooling off
#[derive(Clone, Copy, PartialEq, Eq)]
enum Beat {
    White,
    White2,
    Red,
    Rim,
    Cool,
}
const BEATS: [(f64, Beat); 5] = [(0.025, Beat::White), (0.058, Beat::White2), (0.125, Beat::Red), (0.158, Beat::Rim), (0.36, Beat::Cool)];
// the blow lands `BLOW` off the chest (x towards the `side` option); its lights, burst (rays of `BURST` px, grown by
// `BURST_BIG`) and glow; the light and the glow on the chest
const BLOW: (f64, f64) = (12.0, -5.0);
const LIGHTS: [f64; 2] = [34.0, 30.0];
const BURST: [f64; 2] = [4.0, 9.0];
const BURST_BIG: f64 = 1.3;
const BURST_GLOW: f64 = 14.0;
const CHEST_GLOW: f64 = 26.0;
// hit lines at angles over `LINE_ARC` (from, span), `LINE_D` out from the chest (jabbing in by `LINE_JAB`), `LINE_LEN`
// long, `LINE_W` wide at the fat end, drawn `LINE_SQUASH` taller
const LINE_ARC: (f64, f64) = (-PI - 0.3, PI + 0.6);
const LINE_D: [f64; 2] = [15.0, 19.0];
const LINE_JAB: f64 = 6.0;
const LINE_LEN: [f64; 2] = [6.0, 9.0];
const LINE_W: f64 = 2.8;
const LINE_SQUASH: f64 = 1.15;

// the character's mask and its outline, the burst, glows and lights, and the hit lines round the chest; the blow's
// side and the character move them
fn geometry(o: &Opts) -> Geometry {
    let a = o.actor().unwrap();
    let [cx, cy] = a.chest;
    let (hx, hy) = (cx + o.num("side") * BLOW.0, cy + BLOW.1);
    let mut e = Extent::new(1.0 - a.x, 1.0 - a.y, a.x + a.w + 1.0, a.y + a.h + 1.0);
    e = e.union(reach(hx, hy, js::max(LIGHTS[0], js::max(BURST_GLOW, BURST[1] * BURST_BIG)))).union(reach(cx, cy, js::max(LIGHTS[1], CHEST_GLOW)));
    let line = (LINE_D[1] + LINE_LEN[1]) * LINE_SQUASH;
    e.union(ray_reach(cx, cy, [LINE_ARC.0, LINE_ARC.0 + LINE_ARC.1], line, LINE_W / 2.0 * 1.5 * LINE_SQUASH + 1.0)).slack().geometry()
}

struct Line {
    a: f64,
    d: f64,
    len: f64,
    t0: f64,
}

struct HitFlash {
    c: Vec<u32>,
    m: std::sync::Arc<Mask>,
    px: std::sync::Arc<[u32]>,
    ax: f64,
    ay: f64,
    cx: f64,
    cy: f64,
    hx: f64,
    hy: f64,
    lights: Lights,
    reds: Vec<u32>,
    tints: Vec<u32>,
    lines: Vec<Line>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let a = o.actor().unwrap();
    let px = a.pixels.as_deref().unwrap();
    let s = o.num("side");
    let [cx, cy] = a.chest;
    let hx = cx + s * BLOW.0;
    let hy = cy + BLOW.1; // where the blow lands: the character's front, chest high
    let mut lights = Lights::new();
    lights.add(hx, hy, LIGHTS[0], WHITE, 0.6, 0.1);
    lights.add(cx, cy, LIGHTS[1], c[4], 0.5, 0.35);
    // the hurt colors: each pixel's own light and shade carried into the red ramp
    let mut reds = vec![0u32; px.len()];
    let mut tints = vec![0u32; px.len()];
    for i in 0..px.len() {
        if px[i] == 0 {
            continue;
        }
        let l = luma(px[i] | 0xff00_0000);
        reds[i] = c[clamp(js::round(2.0 + l * 5.0), 2.0, 6.0) as usize];
        tints[i] = mix(px[i] | 0xff00_0000, c[4], 0.55);
    }
    // hit lines all round the top and sides, jabbing in at the body
    let n = o.num("lines");
    let lines: Vec<Line> = (0..n as usize)
        .map(|i| {
            let a = LINE_ARC.0 + ((i as f64 + r.range(0.25, 0.75)) / n) * LINE_ARC.1;
            Line { a, d: r.range(LINE_D[0], LINE_D[1]), len: r.range(LINE_LEN[0], LINE_LEN[1]), t0: r.range(0.0, 0.04) }
        })
        .collect();
    Box::new(HitFlash { c, m: a.mask.clone(), px: a.pixels.clone().unwrap(), ax: a.x, ay: a.y, cx, cy, hx, hy, lights, reds, tints, lines, t: 0.0 })
}

impl HitFlash {
    fn beat(&self) -> Option<Beat> {
        BEATS.iter().find(|(end, _)| self.t < *end).map(|(_, b)| *b)
    }
}

fn body(p: &mut Painter, m: &Mask, x: f64, y: f64, color: impl Fn(usize) -> u32) {
    let w = m.w as f64;
    p.mask(m, x, y, |mx: f64, my: f64| color((my * w + mx) as usize), 1.0);
}

impl Sim for HitFlash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, m, ax, ay, t) = (&self.c, &*self.m, self.ax, self.ay, self.t);
        let (cx, cy, hx, hy) = (self.cx, self.cy, self.hx, self.hy);
        let b = self.beat();
        match b {
            Some(Beat::White) | Some(Beat::White2) => {
                body(p, m, ax, ay, |_| WHITE);
                p.outline(m, ax, ay, if b == Some(Beat::White) { c[6] } else { c[5] }, 1.0);
            }
            Some(Beat::Red) => {
                body(p, m, ax, ay, |i| self.reds[i]);
                p.outline(m, ax, ay, c[5], 1.0);
            }
            Some(Beat::Rim) => p.outline(m, ax, ay, WHITE, 1.0),
            Some(Beat::Cool) => {
                let k = 1.0 - (t - 0.158) / (0.36 - 0.158);
                body(p, m, ax, ay, |i| mix(self.px[i] | 0xff00_0000, self.tints[i], k));
                if k > 0.5 {
                    p.outline(m, ax, ay, c[4], (k - 0.5) * 2.0);
                }
            }
            None => {}
        }
        // the blow: a small hot burst on the side it came from
        if t < 0.07 {
            let big = if t < 0.035 { 1.0 } else { BURST_BIG };
            let k = if t < 0.035 { 0.0 } else { 1.0 };
            let n_rays = o.num("rays") as usize;
            for i in 0..n_rays {
                let a = (i as f64 / n_rays as f64) * TAU + 0.2;
                let l = (if i % 2 == 1 { BURST[0] } else { BURST[1] }) * big;
                p.line(
                    hx + js::cos(a) * l * 0.45 * k,
                    hy + js::sin(a) * l * 0.45 * k,
                    hx + js::cos(a) * l,
                    hy + js::sin(a) * l,
                    |u: f64| if u < 0.45 && k == 0.0 { WHITE } else if u < 0.75 { c[6] } else { c[4] },
                    1.0,
                );
            }
            if k == 0.0 {
                for [dx, dy] in [[0.0, 0.0], [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                    p.px(hx + dx, hy + dy, WHITE);
                }
            }
            p.glow(hx, hy, BURST_GLOW, c[6], 0.5 * (1.0 - t / 0.07));
        }
        // comic hit lines jab in toward the body, then are gone
        for l in &self.lines {
            let u = (t - l.t0) / 0.16;
            if !(0.0..1.0).contains(&u) {
                continue;
            }
            let d0 = l.d - LINE_JAB * ease::out_cubic(u);
            let ll = l.len * (1.0 - u);
            let ca = js::cos(l.a);
            let sa = js::sin(l.a) * LINE_SQUASH;
            if ll < 1.0 {
                continue;
            }
            // a wedge, its point at the body and its fat end out, white with a red edge
            let w = (LINE_W - 1.6 * u) / 2.0;
            let nx = -sa * w;
            let ny = ca * w;
            let ex = cx + ca * (d0 + ll);
            let ey = cy + sa * (d0 + ll);
            let px0 = cx + ca * d0;
            let py0 = cy + sa * d0;
            p.poly(&[[px0 - ca, py0 - sa], [ex + nx * 1.5 + ca, ey + ny * 1.5 + sa], [ex - nx * 1.5 + ca, ey - ny * 1.5 + sa]], c[3], 1.0);
            p.poly(&[[px0, py0], [ex + nx, ey + ny], [ex - nx, ey - ny]], if u < 0.5 { WHITE } else { c[6] }, 1.0);
        }
        let k = js::exp(-t / 0.08);
        if k > 0.02 {
            p.glow(cx, cy, CHEST_GLOW, if b == Some(Beat::White) || b == Some(Beat::White2) { WHITE } else { c[5] }, 0.35 * k);
        }
        self.lights.draw(p);
    }
}
