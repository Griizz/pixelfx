// The crack-and-burst recipe (cracks walking out from a point, a white frame, the ice flung apart as shards
// with ice dust and glints) is adapted from Sprite Fusion's open-source ice
// (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{centroid, draw_fractures, end_by, fractures, ice_of, in_poly, split_poly, Centroid, DrawFracOpts, FracOpts, Pane, PaneEv, Panes};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 4.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Freeze",
        desc: "Frost races in and climbs the character, turning it to ice; a faceted block crystallizes round it pane by pane, glints, cracks and bursts, and the character thaws free.",
        tags: &["ice", "freeze", "frozen", "status", "crowd-control", "one-shot"],
        size: [176.0, 128.0],
        origin: [88.0, 108.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "frost": 38, "tufts": 0.42, "glow": 0.22, "cracks": 3, "long_cracks": 6, "chunk_size": 1, "force": 1, "shards": 50, "dust": 12, "flurry": 18, "glints": 7, "seed": 5 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "frost", label: "Frost reach", group: "Frost", help: "How far the frost races out along the floor.", kind: ControlKind::Num { min: 20.0, max: 75.0, step: 1.0 } },
            Control { key: "tufts", label: "Frost tufts", group: "Frost", help: "How many of the character's edge pixels grow frost tufts.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.02 } },
            Control { key: "glow", label: "Cold glow", group: "Frost", help: "Strength of the cold light round the frozen block.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "cracks", label: "Impact cracks", group: "Cracks", help: "Short cracks that first appear in the block.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "long_cracks", label: "Long cracks", group: "Cracks", help: "Long cracks racing across the block before it bursts.", kind: ControlKind::Count { min: 1, max: 10 } },
            Control { key: "chunk_size", label: "Chunk size", group: "Burst", help: "How big the pieces are when the block bursts (bigger means fewer).", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control { key: "force", label: "Burst force", group: "Burst", help: "How hard the pieces are flung.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.05 } },
            Control { key: "shards", label: "Ice shards", group: "Burst", help: "Small shards flung out of the block.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "dust", label: "Ice dust", group: "Burst", help: "Puffs of ice dust rolling out.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "flurry", label: "Snow flurry", group: "Burst", help: "Flakes of snow thrown up by the burst.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "glints", label: "Glints", group: "Burst", help: "Glints that wink in the burst.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let fear = pose! { turn: 0.9, lean: -2, crouch: 2, fx: -8, fy: -31, bx: 9, by: -31, ffx: -3, fbx: 4 };
    let free = pose! { turn: 1, crouch: 5, fx: -12, fy: -18, bx: 12, by: -18, ffx: -5, fbx: 6 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.2, READY.clone()),
            key(0.05, READY.clone()),
            key_how(0.16, fear.clone(), "snap"),
            key(0.3, pose! { ..fear, lean: -1, fx: -10, fy: -34 }),
            key(0.45, pose! { ..fear, lean: -3, bx: 11, by: -34, fx: -7, fy: -29 }),
            key(0.62, fear.clone()),
            key(2.52, fear),
            key_how(2.54, free.clone(), "snap"),
            key(2.9, pose! { ..free, crouch: 4 }),
            key(3.1, pose! { ..free, crouch: 3, lean: 1 }),
            key(3.3, pose! { ..free, crouch: 3, lean: -1 }),
            key(4.0, READY.clone()),
        ]),
        hits: vec![
            Hit { t: 0.62, stop: Some(0.03), shake: Some(0.08), amp: Some(1.0), ..Hit::DEFAULT },
            Hit { t: 2.52, stop: Some(0.05), shake: Some(0.2), amp: Some(2.0), ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

const SNAP: f64 = 0.16;
const CLIMB: [f64; 2] = [0.14, 0.62];
const SEAL: f64 = 0.6;
const SWEEPS: [f64; 2] = [1.12, 1.82];
const CRACK: f64 = 2.2;
const CRACK2: f64 = 2.34;
const FLASH: f64 = 2.46;
const BURST: f64 = 2.52;
const THAW: f64 = 0.36;
const MELT: [f64; 2] = [2.95, 3.7];
const CORE: [f64; 2] = [0.0, -21.0];

// the block's corners, in JS key order (Object.values(V))
const V: [[f64; 2]; 19] = [
    [-15.0, 0.0],
    [-17.0, -10.0],
    [-17.0, -31.0],
    [-12.0, -45.0],
    [-6.0, -42.0],
    [0.0, -52.0],
    [6.0, -43.0],
    [12.0, -47.0],
    [17.0, -30.0],
    [16.0, -9.0],
    [14.0, 0.0],
    [-6.0, -36.0],
    [6.0, -35.0],
    [-9.0, -21.0],
    [3.0, -25.0],
    [9.0, -13.0],
    [-5.0, -8.0],
    [2.0, 0.0],
    [0.0, -40.0],
];
const V_NAMES: [&str; 19] = ["l0", "l1", "l2", "p1", "n1", "p2", "n2", "p3", "r2", "r1", "r0", "i0", "i1", "i2", "i3", "i4", "i5", "i6", "i7"];
const FACET_DEFS: [(&str, f64, f64); 13] = [
    ("l0 l1 i5 i6", 0.62, 0.0),
    ("i5 i4 i6", 0.42, 0.03),
    ("i4 r2 r1 r0 i6", 0.2, 0.05),
    ("l1 l2 i2 i5", 0.74, 0.08),
    ("i2 i3 i4 i5", 0.5, 0.1),
    ("i1 r2 i4 i3", 0.28, 0.13),
    ("l2 i0 i2", 0.7, 0.15),
    ("i0 i1 i3 i2", 0.58, 0.18),
    ("n1 i7 n2 i1 i0", 0.52, 0.2),
    ("i1 n2 p3 r2", 0.4, 0.23),
    ("l2 p1 n1 i0", 0.88, 0.25),
    ("p2 n2 i7", 0.66, 0.28),
    ("n1 p2 i7", 1.0, 0.31),
];
const OUTLINE: [&str; 11] = ["l0", "l1", "l2", "p1", "n1", "p2", "n2", "p3", "r2", "r1", "r0"];
const X0: i32 = -18;
const X1: i32 = 18;
const Y0: i32 = -53;
const Y1: i32 = 0;
const BW: i32 = X1 - X0;

fn vi(name: &str) -> usize {
    V_NAMES.iter().position(|n| *n == name).unwrap()
}

struct Facet {
    vs: Vec<usize>,
    pts: Vec<[f64; 2]>,
    lit: f64,
    at: f64,
    c: Centroid,
    tint: u32,
    alpha: f64,
    d: f64,
    len: f64,
}

struct Edge {
    a: usize,
    b: usize,
    fs: Vec<usize>,
    outer: bool,
    lit: f64,
    floor: bool,
    at: f64,
}

struct Feather {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    l: f64,
    at: f64,
}

fn outline() -> Vec<[f64; 2]> {
    OUTLINE.iter().map(|n| V[vi(n)]).collect()
}

fn floor_frost(p: &mut Painter, c: &[u32], t: f64, out: f64, reach: f64) {
    let mut x = -reach;
    while x <= reach {
        let d = (x + 0.5).abs() / reach;
        let arrive = SNAP * (1.0 - d);
        let age = t - arrive;
        if age < 0.0 {
            x += 1.0;
            continue;
        }
        let a = out * clamp01((1.12 - d) / 0.2);
        let g = smooth(0.0, 0.4, age);
        let h = rand!(x, 31);
        let s = if x < 0.0 { -1.0 } else { 1.0 };
        if a <= 0.0 {
            x += 1.0;
            continue;
        }
        p.dot(x, 0.0, if age < 0.05 || h < 0.3 { WHITE } else { c[6] }, a);
        if h < 0.55 {
            let l = js::round(g * (1.0 + rand!(x, 7) * 3.4) * (1.0 - d * 0.55));
            let mut j = 1.0;
            while j <= l {
                p.dot(x, -j, if j == l { WHITE } else { c[5] }, a);
                j += 1.0;
            }
            if l >= 2.0 {
                p.dot(x + s, -l + 1.0, c[6], a);
            }
            if l >= 4.0 {
                p.dot(x - s, -l + 2.0, c[5], a);
            }
        }
        let dd = g * (2.0 + rand!(x, 11) * 4.0) * (1.0 - d * 0.5);
        let mut j = 1.0;
        while j <= dd {
            p.dot(x, j, if rand!(x * 13.0 + j, 5) < 0.07 { WHITE } else if j < 2.0 { c[5] } else if j < 4.0 { c[4] } else { c[3] }, a * (1.05 - j / (dd + 1.0)));
            j += 1.0;
        }
        x += 1.0;
    }
}

fn chop(r: &Rng, pts: Vec<[f64; 2]>, depth: u32, min_area: f64) -> Vec<Vec<[f64; 2]>> {
    let c = centroid(&pts);
    if c.area < min_area || depth > 2 {
        return vec![pts];
    }
    let a = r.range(0.0, PI);
    split_poly(&pts, c.x, c.y, a).into_iter().flat_map(|q| chop(r, q, depth + 1, min_area)).collect()
}

struct Freeze {
    c: Vec<u32>,
    r: Rng,
    ax: f64,
    ay: f64,
    w: usize,
    h: usize,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    panes: Panes,
    ice: Vec<u32>,
    reach: Vec<f32>,
    order: Vec<usize>,
    feathers: Vec<Feather>,
    fid: Vec<i8>,
    facets: Vec<Facet>,
    edges: Vec<Edge>,
    cracks: Vec<Vec<[f64; 3]>>,
    cracks2: Vec<Vec<[f64; 3]>>,
    t: f64,
    formed: usize,
    sealed: bool,
    struck: u8,
    burst: bool,
    white: bool,
    frost: f64,
    glow: f64,
    chunk: f64,
    force: f64,
    shards: usize,
    dust: usize,
    flurry: usize,
    glints: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let a = o.actor().unwrap();
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let panes = Panes::new(Some(Box::new(|_| 0.0)));

    let (w, h) = (a.mask.w, a.mask.h);
    let n = w * h;
    let mask = &*a.mask;
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && mask.data[y as usize * w + x as usize] > 0;
    let pixels = a.pixels.as_deref().unwrap();
    let mut dist = vec![f32::INFINITY; n];
    let mut ice = vec![0u32; n];
    let mut rim = vec![0u8; n];
    let mut open: Vec<usize> = Vec::new();
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if !on(x, y) {
                continue;
            }
            let i = y as usize * w + x as usize;
            rim[i] = if !on(x - 1, y) || !on(x + 1, y) || !on(x, y - 1) { 1 } else { 0 };
            let up = !on(x - 1, y) || !on(x, y - 1);
            let io = ice_of(pixels[i], &c);
            let base = if up { c[js::min(7.0, c.iter().position(|&q| q == io).map_or(-1.0, |p| p as f64) + 1.0) as usize] } else { io };
            ice[i] = mix(base, c[6], 0.2);
            if (y == h as i64 - 1 || !on(x, y + 1)) && y >= h as i64 - 4 {
                dist[i] = r.range(0.0, 1.5) as f32;
                open.push(i);
            }
        }
    }
    let mut done = vec![false; n];
    while !open.is_empty() {
        let mut bi = 0;
        for j in 1..open.len() {
            if dist[open[j]] < dist[open[bi]] {
                bi = j;
            }
        }
        let i = open[bi];
        let last = open.len() - 1;
        open[bi] = open[last];
        open.pop();
        if done[i] {
            continue;
        }
        done[i] = true;
        let x = (i % w) as i64;
        let y = (i / w) as i64;
        for [dx, dy] in [[1i64, 0i64], [-1, 0], [0, -1], [0, 1]] {
            let nx = x + dx;
            let ny = y + dy;
            if !on(nx, ny) {
                continue;
            }
            let j = ny as usize * w + nx as usize;
            let wt = (if rim[j] != 0 { 0.55 } else { 1.0 }) * (if dy < 0 { 1.0 } else { 1.3 }) + r.range(0.0, 1.5);
            if (dist[i] as f64 + wt) < dist[j] as f64 {
                dist[j] = (dist[i] as f64 + wt) as f32;
                open.push(j);
            }
        }
    }
    let mut max_d = 0.0;
    for &d in &dist {
        if (d as f64) < f64::INFINITY {
            max_d = js::max(max_d, d as f64);
        }
    }
    let mut reach = vec![0f32; n];
    let mut order = Vec::new();
    for i in 0..n {
        if (dist[i] as f64) < f64::INFINITY {
            reach[i] = (CLIMB[0] + (CLIMB[1] - CLIMB[0]) * js::pow(dist[i] as f64 / max_d, 0.85)) as f32;
            order.push(i);
        }
    }
    order.sort_by(|&a, &b| (reach[a] as f64 - reach[b] as f64).partial_cmp(&0.0).unwrap());
    let seed = o.num("seed");
    let tufts = o.num("tufts");
    let mut feathers = Vec::new();
    for &i in &order {
        let x = (i % w) as i64;
        let y = (i / w) as i64;
        let fi = i as f64;
        if rim[i] == 0 || rand!(fi, seed, 3) > tufts || y > h as i64 - 3 {
            continue;
        }
        let dx = if !on(x - 1, y) {
            -1.0
        } else if !on(x + 1, y) {
            1.0
        } else if rand!(fi, 9) < 0.5 {
            -1.0
        } else {
            1.0
        };
        let dy = if !on(x, y - 1) || rand!(fi, 4) < 0.5 {
            -1.0
        } else {
            0.0
        };
        feathers.push(Feather { x: a.x + x as f64 + dx, y: a.y + y as f64 + dy, dx, dy, l: 1.0 + (rand!(fi, 7) * 2.6).floor(), at: reach[i] as f64 + 0.04 });
    }

    // the block
    let mut facets: Vec<Facet> = FACET_DEFS
        .iter()
        .map(|&(k, lit, at)| {
            let vs: Vec<usize> = k.split(' ').map(vi).collect();
            let pts: Vec<[f64; 2]> = vs.iter().map(|&v| V[v]).collect();
            Facet { vs, pts, lit, at: SEAL + at, c: Centroid { x: 0.0, y: 0.0, area: 0.0 }, tint: 0, alpha: 0.0, d: 0.0, len: 0.0 }
        })
        .collect();
    let ol = outline();
    let mut fid = vec![-1i8; (BW * (Y1 - Y0)) as usize];
    for y in Y0..Y1 {
        for x in X0..X1 {
            let (fx, fy) = (x as f64, y as f64);
            if !in_poly(&ol, fx + 0.5, fy + 0.5) {
                continue;
            }
            let mut f = facets.iter().position(|ff| in_poly(&ff.pts, fx + 0.5, fy + 0.5)).map_or(-1, |p| p as i64);
            if f < 0 {
                let mut b = 0;
                for (k, ff) in facets.iter().enumerate() {
                    let ck = centroid(&ff.pts);
                    let cb = centroid(&facets[b].pts);
                    b = if js::hypot(ck.x - fx, ck.y - fy) < js::hypot(cb.x - fx, cb.y - fy) { k } else { b };
                }
                f = b as i64;
            }
            fid[((y - Y0) * BW + (x - X0)) as usize] = f as i8;
        }
    }
    for ff in &mut facets {
        ff.c = centroid(&ff.pts);
        ff.tint = c[(3.0 + js::round(ff.lit * 3.0)) as usize];
        ff.alpha = 0.2 + 0.24 * ff.lit;
        ff.d = clamp01((ff.c.x + 0.55 * ff.c.y + 36.0) / 46.0);
        let np = ff.pts.len();
        ff.len = ff.pts.iter().enumerate().fold(0.0, |s, (k, q)| s + js::hypot(ff.pts[(k + 1) % np][0] - q[0], ff.pts[(k + 1) % np][1] - q[1]));
    }
    let mut edges: Vec<Edge> = Vec::new();
    for (fi, ff) in facets.iter().enumerate() {
        let np = ff.vs.len();
        for k in 0..np {
            let av = ff.vs[k];
            let bv = ff.vs[(k + 1) % np];
            match edges.iter_mut().find(|e| (e.a == av && e.b == bv) || (e.a == bv && e.b == av)) {
                Some(e) => e.fs.push(fi),
                None => edges.push(Edge { a: av, b: bv, fs: vec![fi], outer: false, lit: 0.0, floor: false, at: 0.0 }),
            }
        }
    }
    for e in &mut edges {
        let [x0, y0] = V[e.a];
        let [x1, y1] = V[e.b];
        let cc = facets[e.fs[0]].c;
        let mut nx = y1 - y0;
        let mut ny = x0 - x1;
        if nx * ((x0 + x1) / 2.0 - cc.x) + ny * ((y0 + y1) / 2.0 - cc.y) < 0.0 {
            nx = -nx;
            ny = -ny;
        }
        e.outer = e.fs.len() == 1;
        e.lit = (-nx * 0.55 - ny * 0.84) / js::hypot(nx, ny);
        e.floor = y0 == 0.0 && y1 == 0.0;
        e.at = js::min_n(&e.fs.iter().map(|&f| facets[f].at).collect::<Vec<_>>());
    }
    let in_block = |x: f64, y: f64| in_poly(&ol, x, y);
    let cracks = fractures(&r, &in_block, CORE[0], CORE[1], o.num("cracks") as usize, FracOpts { len: 9.0, a0: Some(-2.2), spread: 3.6, ..FracOpts::default() });
    let cracks2 = fractures(&r, &in_block, CORE[0] + 1.0, CORE[1] - 2.0, o.num("long_cracks") as usize, FracOpts { len: 16.0, fork: 0.22, ..FracOpts::default() });

    Box::new(Freeze {
        c,
        r,
        ax: a.x,
        ay: a.y,
        w,
        h,
        ps,
        bits,
        lights: Lights::new(),
        panes,
        ice,
        reach,
        order,
        feathers,
        fid,
        facets,
        edges,
        cracks,
        cracks2,
        t: 0.0,
        formed: 0,
        sealed: false,
        struck: 0,
        burst: false,
        white: false,
        frost: o.num("frost"),
        glow: o.num("glow"),
        chunk: o.num("chunk_size"),
        force: o.num("force"),
        shards: o.num("shards") as usize,
        dust: o.num("dust") as usize,
        flurry: o.num("flurry") as usize,
        glints: o.num("glints") as usize,
    })
}

fn fid_at(fid: &[i8], x: f64, y: f64) -> i64 {
    if x < X0 as f64 || x >= X1 as f64 || y < Y0 as f64 || y >= Y1 as f64 {
        -1
    } else {
        fid[((y - Y0 as f64) * BW as f64 + (x - X0 as f64)) as usize] as i64
    }
}

impl Freeze {
    fn jolt(&self) -> f64 {
        let t = self.t;
        if (CRACK..CRACK + 0.06).contains(&t) {
            1.0
        } else if (CRACK2..FLASH).contains(&t) {
            if (t * 40.0).floor() % 2.0 != 0.0 { 1.0 } else { -1.0 }
        } else {
            0.0
        }
    }
    fn draw_character(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        let hh = self.h as f64;
        let thaw = if t >= BURST { ease::in_quad(seg(t, BURST, BURST + THAW)) * (hh + 2.0) - 2.0 } else { -1.0 };
        for &i in &self.order {
            let age = t - self.reach[i] as f64;
            if age < 0.0 {
                break;
            }
            let x = (i % self.w) as f64;
            let y = (i / self.w) as f64;
            if y < thaw {
                continue;
            }
            p.px(self.ax + x, self.ay + y, if y < thaw + 1.2 && t >= BURST { c[7] } else if age < 0.016 { WHITE } else if age < 0.045 { c[6] } else { self.ice[i] });
            if age < 0.03 {
                p.light(self.ax + x, self.ay + y, c[6], 0.3);
            }
        }
        if t >= BURST {
            return;
        }
        for f in &self.feathers {
            let g = clamp01((t - f.at) / 0.08);
            if g <= 0.0 {
                continue;
            }
            let l = js::round(f.l * g);
            let mut j = 0.0;
            while j < l {
                p.px(f.x + f.dx * j, f.y + f.dy * j, if j == l - 1.0 { WHITE } else { c[6] });
                j += 1.0;
            }
        }
    }
    fn draw_block(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if t >= BURST || t < SEAL - 0.08 {
            return;
        }
        let jx = self.jolt();
        let wh = t >= FLASH;
        let fg: Vec<f64> = self
            .facets
            .iter()
            .map(|ff| SWEEPS.iter().fold(0.0, |g, &s0| js::max(g, js::sin(PI * clamp01((t - s0 - ff.d * 0.32) / 0.13)))) * (0.35 + 0.65 * ff.lit))
            .collect();
        for y in Y0..Y1 {
            for x in X0..X1 {
                let (fx, fy) = (x as f64, y as f64);
                let f = fid_at(&self.fid, fx, fy);
                if f < 0 {
                    continue;
                }
                let ff = &self.facets[f as usize];
                let age = t - ff.at;
                if age < 0.0 {
                    continue;
                }
                if wh {
                    p.px(fx + jx, fy, WHITE);
                    continue;
                }
                if age < 0.03 {
                    p.blend(fx + jx, fy, c[7], 0.55);
                    continue;
                }
                let fresh = 1.0 - clamp01((age - 0.03) / 0.1);
                let g = fg[f as usize];
                p.blend(fx + jx, fy, if fresh > 0.5 || g > 0.5 { c[6] } else { ff.tint }, ff.alpha + 0.25 * fresh + 0.15 * g);
                if g > 0.05 {
                    p.light(fx + jx, fy, c[5], 0.42 * g);
                }
            }
        }
        for e in &self.edges {
            if e.floor || t < e.at {
                continue;
            }
            let [x0, y0] = V[e.a];
            let [x1, y1] = V[e.b];
            let fresh = e.fs.iter().any(|&f| t - self.facets[f].at < 0.1 || fg[f] > 0.6);
            if e.outer && e.lit < 0.0 && !wh {
                p.line(x0 + jx + 1.0, y0, x1 + jx + 1.0, y1, c[1], 1.0);
            }
            if e.outer {
                p.glow_line(x0 + jx, y0, x1 + jx, y1, 5.0, c[4], 0.1);
            }
            let col = if wh {
                c[6]
            } else if fresh {
                WHITE
            } else if e.outer {
                if e.lit > 0.3 {
                    WHITE
                } else if e.lit > -0.2 {
                    c[6]
                } else {
                    c[4]
                }
            } else if (y0 + y1) / 2.0 < -30.0 {
                c[6]
            } else {
                c[5]
            };
            p.line(x0 + jx, y0, x1 + jx, y1, col, 1.0);
        }
        for ff in &self.facets {
            let age = t - ff.at;
            if age < -0.07 || age >= 0.0 {
                continue;
            }
            let mut left = ((age + 0.07) / 0.07) * ff.len;
            let np = ff.pts.len();
            let mut k = 0;
            while k < np && left > 0.0 {
                let [x0, y0] = ff.pts[k];
                let [x1, y1] = ff.pts[(k + 1) % np];
                let l = js::hypot(x1 - x0, y1 - y0);
                let v = js::min(1.0, left / l);
                left -= l;
                p.line(x0 + jx, y0, x0 + jx + (x1 - x0) * v, y0 + (y1 - y0) * v, WHITE, 1.0);
                if v < 1.0 {
                    p.glow(x0 + jx + (x1 - x0) * v, y0 + (y1 - y0) * v, 6.0, c[6], 0.6);
                }
                k += 1;
            }
        }
        if t >= CRACK && !wh {
            draw_fractures(p, &self.cracks, (t - CRACK) * 150.0, c, &DrawFracOpts { ox: jx, ..DrawFracOpts::default() });
        }
        if t >= CRACK2 && !wh {
            draw_fractures(p, &self.cracks2, (t - CRACK2) * 190.0, c, &DrawFracOpts { ox: jx, ..DrawFracOpts::default() });
        }
    }
}

impl Sim for Freeze {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r) = (&self.c, &self.r);
        let (ax, ay, w) = (self.ax, self.ay, self.w);
        let hh = self.h as f64;
        let (frost, chunk, force, shards, dust, flurry, glints) = (self.frost, self.chunk, self.force, self.shards, self.dust, self.flurry, self.glints);
        let ps = &mut self.ps;
        let bits = &mut self.bits;
        let lights = &mut self.lights;
        if t < SNAP {
            for s in [-1.0, 1.0] {
                let x = s * frost * (1.0 - t / SNAP);
                if r.chance(0.12) {
                    ps.spawn(P::VAPOUR, x, -r.range(0.0, 2.0), -s * r.range(40.0, 90.0), -r.range(0.0, 5.0), r.range(0.3, 0.5), c[6], r.range(1.4, 2.4), 0.0, 0);
                }
                if r.chance(0.45) {
                    ps.spawn(P::STREAK, x + s * r.range(0.0, 6.0), -r.range(1.0, 4.0), -s * r.range(50.0, 90.0), 0.0, r.range(0.1, 0.16), if r.chance(0.5) { c[6] } else { c[5] }, 1.0, 0.0, 0);
                }
            }
        }
        if t > CLIMB[0] && t < CLIMB[1] + 0.03 {
            let order = &self.order;
            let reach = &self.reach;
            let mut lo = 0;
            while lo < order.len() && (reach[order[lo]] as f64) < t - 0.06 {
                lo += 1;
            }
            let mut hi = lo;
            while hi < order.len() && reach[order[hi]] as f64 <= t {
                hi += 1;
            }
            if hi > lo && r.chance(0.45) {
                let i = order[r.int(lo as f64, hi as f64 - 1.0) as usize];
                ps.spawn(P::STAR, ax + (i % w) as f64 + 0.5, ay + (i / w) as f64, r.range(-8.0, 8.0), -r.range(0.0, 18.0), r.range(0.2, 0.42), if r.chance(0.5) { c[6] } else { WHITE }, r.range(0.6, 1.9), 0.0, 0);
            }
            if hi > lo && r.chance(0.12) {
                let i = order[r.int(lo as f64, hi as f64 - 1.0) as usize];
                ps.spawn(P::FLAKE, ax + (i % w) as f64, ay + (i / w) as f64, r.range(-20.0, 20.0), -r.range(10.0, 30.0), r.range(0.5, 0.9), c[6], r.range(0.5, 1.2), 0.0, 0);
            }
        }
        while self.formed < self.facets.len() && t >= self.facets[self.formed].at {
            let ff = &self.facets[self.formed];
            self.formed += 1;
            let cc = centroid(&ff.pts);
            for _ in 0..3 {
                let a = js::atan2(cc.y - CORE[1], cc.x - CORE[0]) + r.range(-0.7, 0.7);
                let sp = r.range(50.0, 120.0);
                bits.add(Bit {
                    kind: B::SHARD,
                    x: cc.x,
                    y: cc.y,
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp - 40.0,
                    g: 0.8,
                    drag: 0.8,
                    bounce: 0.3,
                    life: r.range(0.35, 0.7),
                    a: r.range(0.0, TAU),
                    va: r.range(-18.0, 18.0),
                    s: r.range(1.0, 2.2),
                    c: c[r.int(5.0, 7.0) as usize],
                    ..Bit::default()
                });
            }
            if cc.y > -14.0 {
                let sx = if cc.x != 0.0 && !cc.x.is_nan() { cc.x } else { 1.0 };
                ps.spawn(P::VAPOUR, cc.x, -1.0, js::sign(sx) * r.range(10.0, 30.0), -r.range(2.0, 8.0), r.range(0.5, 0.8), c[6], r.range(2.2, 3.4), 0.0, 0);
            }
            ps.spawn(P::STAR, cc.x + r.range(-2.0, 2.0), cc.y + r.range(-2.0, 2.0), 0.0, -4.0, r.range(0.25, 0.45), WHITE, r.range(1.2, 2.2), 0.0, 0);
            lights.add(cc.x, cc.y, 16.0, c[6], 0.4, 0.12);
        }
        if !self.sealed && self.formed == self.facets.len() {
            self.sealed = true;
            lights.add(0.0, -26.0, 70.0, c[5], 0.6, 0.4);
            for _ in 0..5 {
                ps.spawn(P::STAR, r.range(-15.0, 15.0), -r.range(6.0, 44.0), r.range(-6.0, 6.0), -r.range(0.0, 8.0), r.range(0.3, 0.6), if r.chance(0.5) { WHITE } else { c[6] }, r.range(1.0, 2.2), 0.0, 0);
            }
        }
        if self.sealed && t < CRACK2 {
            if r.chance(0.035) {
                let [x, y] = r.pick(&V);
                ps.spawn(P::STAR, x + r.range(-1.0, 1.0), y + r.range(-1.0, 1.0), 0.0, -2.0, r.range(0.3, 0.6), if r.chance(0.6) { c[6] } else { WHITE }, r.range(0.8, 2.2), 0.0, 0);
            }
            if r.chance(0.025) {
                let s = r.sign();
                ps.spawn(P::VAPOUR, s * r.range(12.0, 18.0), -r.range(1.0, 3.0), s * r.range(8.0, 24.0), -r.range(1.0, 5.0), r.range(0.7, 1.1), c[6], r.range(1.8, 3.0), 0.0, 0);
            }
            if r.chance(0.012) {
                ps.spawn(P::FLAKE, r.range(-30.0, 30.0), -r.range(56.0, 76.0), r.range(-4.0, 4.0), r.range(4.0, 10.0), r.range(1.2, 1.8), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.4), 0.0, 0);
            }
        }
        if self.struck == 0 && t >= CRACK {
            self.struck = 1;
            lights.add(CORE[0], CORE[1], 26.0, WHITE, 0.4, 0.1);
            for _ in 0..4 {
                bits.add(Bit {
                    kind: B::SHARD,
                    x: r.range(-14.0, 14.0),
                    y: -r.range(10.0, 40.0),
                    vx: r.range(-40.0, 40.0),
                    vy: -r.range(10.0, 60.0),
                    g: 0.9,
                    drag: 0.6,
                    bounce: 0.3,
                    life: r.range(0.5, 0.9),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(1.0, 2.0),
                    c: c[r.int(5.0, 7.0) as usize],
                    ..Bit::default()
                });
            }
        }
        if self.struck == 1 && t >= CRACK2 {
            self.struck = 2;
            lights.add(CORE[0], CORE[1], 40.0, c[6], 0.35, 0.16);
            for _ in 0..3 {
                ps.spawn(P::STAR, r.range(-12.0, 12.0), -r.range(8.0, 40.0), 0.0, -3.0, r.range(0.15, 0.3), WHITE, r.range(1.0, 2.0), 0.0, 0);
            }
        }
        if !self.white && t >= FLASH {
            self.white = true;
            lights.add(CORE[0], CORE[1], 60.0, WHITE, 0.9, 0.1);
        }
        if !self.burst && t >= BURST {
            self.burst = true;
            lights.add(CORE[0], CORE[1], 64.0, WHITE, 0.85, 0.14);
            lights.add(CORE[0], CORE[1] - 4.0, 72.0, c[4], 0.55, 0.6);
            for ff in &self.facets {
                for part in chop(r, ff.pts.clone(), 0, 20.0 * chunk) {
                    let m = centroid(&part);
                    let dx = m.x - CORE[0];
                    let dy = m.y - CORE[1];
                    let hy = js::hypot(dx, dy);
                    let d = if hy != 0.0 && !hy.is_nan() { hy } else { 1.0 };
                    let sp = r.range(40.0, 85.0) * (1.2 - js::min(0.5, m.area / 120.0)) * force;
                    self.panes.add(Pane {
                        pts: part.iter().map(|&[x, y]| [x - m.x, y - m.y]).collect(),
                        x: m.x,
                        y: m.y,
                        vx: (dx / d) * sp + r.range(-15.0, 15.0),
                        vy: (dy / d) * sp * 0.6 - r.range(90.0, 190.0),
                        a: 0.0,
                        va: r.range(-9.0, 9.0),
                        f: r.range(-0.8, 0.8),
                        vf: r.sign() * r.range(5.0, 13.0),
                        lit: ff.lit,
                        g: 0.85,
                        drag: 0.7,
                        brittle: 1.0,
                        life: r.range(1.0, 1.45),
                        ..Pane::DEFAULT
                    });
                }
            }
            for _ in 0..shards {
                let (mut x, mut y) = (0.0, 0.0);
                let mut k = 0;
                while k < 12 && fid_at(&self.fid, x, y) < 0 {
                    x = r.int(X0 as f64, X1 as f64 - 1.0);
                    y = r.int(Y0 as f64, Y1 as f64 - 1.0);
                    k += 1;
                }
                let dx = x - CORE[0];
                let dy = y - CORE[1];
                let hy = js::hypot(dx, dy);
                let d = if hy != 0.0 && !hy.is_nan() { hy } else { 1.0 };
                let sp = r.range(50.0, 130.0) * force;
                bits.add(Bit {
                    kind: B::SHARD,
                    x,
                    y,
                    vx: (dx / d) * sp,
                    vy: (dy / d) * sp * 0.7 - r.range(60.0, 170.0),
                    g: 0.85,
                    drag: 0.9,
                    bounce: 0.3,
                    life: r.range(0.8, 1.4),
                    a: r.range(0.0, TAU),
                    va: r.range(-22.0, 22.0),
                    s: r.range(1.5, 3.2),
                    c: c[r.int(4.0, 7.0) as usize],
                    ..Bit::default()
                });
            }
            for f in &self.feathers {
                if r.chance(0.5) {
                    bits.add(Bit {
                        kind: B::SHARD,
                        x: f.x,
                        y: f.y,
                        vx: f.dx * r.range(20.0, 70.0),
                        vy: -r.range(20.0, 90.0),
                        g: 0.8,
                        drag: 0.8,
                        bounce: 0.3,
                        life: r.range(0.4, 0.8),
                        a: r.range(0.0, TAU),
                        va: r.range(-20.0, 20.0),
                        s: r.range(1.0, 1.8),
                        c: WHITE,
                        ..Bit::default()
                    });
                }
            }
            for _ in 0..dust {
                let s = r.sign();
                ps.spawn(P::VAPOUR, s * r.range(2.0, 16.0), -r.range(1.0, 6.0), s * r.range(30.0, 90.0), -r.range(4.0, 16.0), r.range(0.6, 1.1), c[6], r.range(2.2, 4.0), 0.0, 0);
            }
            for _ in 0..8 {
                ps.spawn(P::VAPOUR, r.range(-14.0, 14.0), -r.range(8.0, 40.0), r.range(-30.0, 30.0), -r.range(10.0, 30.0), r.range(0.6, 1.0), c[6], r.range(3.0, 5.0), 0.0, 0);
            }
            for _ in 0..flurry {
                let a = r.range(-PI, 0.0);
                let sp = r.range(40.0, 130.0);
                ps.spawn(P::FLAKE, r.range(-10.0, 10.0), CORE[1] + r.range(-12.0, 12.0), js::cos(a) * sp, js::sin(a) * sp, r.range(1.0, 1.5), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.6), 0.0, 0);
            }
            for _ in 0..glints {
                ps.spawn(P::STAR, r.range(-26.0, 26.0), -r.range(6.0, 52.0), r.range(-12.0, 12.0), -r.range(4.0, 16.0), r.range(0.4, 0.8), if r.chance(0.5) { WHITE } else { c[6] }, r.range(1.0, 2.4), 0.0, 0);
            }
        }
        if self.burst && t < BURST + 0.9 && r.chance(0.07) {
            let (bx, by) = if !bits.list.is_empty() {
                let b = &bits.list[r.pick_index(bits.list.len())];
                (b.x, b.y)
            } else {
                r.pick_index(1);
                (0.0, -10.0)
            };
            ps.spawn(P::STAR, bx, by - 1.0, 0.0, -3.0, r.range(0.2, 0.4), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.6, 1.6), 0.0, 0);
        }
        if self.burst && t < BURST + THAW && r.chance(0.12) {
            let y = -hh + ease::in_quad(seg(t, BURST, BURST + THAW)) * hh;
            bits.add(Bit { kind: B::DRIP, x: r.range(-9.0, 9.0), y, vy: 10.0, g: 0.5, life: 0.8, c: c[5], ..Bit::default() });
        }
        ps.update(dt);
        bits.update(dt);
        self.panes.update(dt, |q, ev| {
            if let PaneEv::Land { x, y, .. } = ev {
                for _ in 0..3 {
                    bits.add(Bit {
                        kind: B::SHARD,
                        x: x + r.range(-2.0, 2.0),
                        y: y - 1.0,
                        vx: q.vx * 0.6 + r.range(-50.0, 50.0),
                        vy: -r.range(30.0, 100.0),
                        g: 0.8,
                        drag: 0.6,
                        bounce: 0.35,
                        life: r.range(0.4, 0.8),
                        a: r.range(0.0, TAU),
                        va: r.range(-18.0, 18.0),
                        s: r.range(1.2, 2.4),
                        c: c[r.int(5.0, 7.0) as usize],
                        ..Bit::default()
                    });
                }
                ps.spawn(P::VAPOUR, x, y - 1.0, r.range(-25.0, 25.0), -r.range(2.0, 10.0), r.range(0.4, 0.7), c[6], r.range(1.4, 2.4), 0.0, 0);
                if r.chance(0.4) {
                    ps.spawn(P::STAR, x, y - 2.0, 0.0, -6.0, r.range(0.2, 0.4), WHITE, r.range(0.8, 1.6), 0.0, 0);
                }
            }
        });
        lights.update(dt);
        end_by(t, DUR, &mut [ps, bits, &mut self.panes]);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let out = 1.0 - smooth(MELT[0], MELT[1], t);
        if out > 0.0 {
            floor_frost(p, &self.c, t, out, self.frost);
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        self.draw_character(p);
        self.draw_block(p);
        let hold = smooth(CLIMB[0], SEAL, t) * (1.0 - smooth(BURST, BURST + 0.6, t));
        let crk = smooth(CRACK, FLASH, t);
        if hold > 0.0 {
            p.glow(0.0, -2.0, 34.0, c[4], self.glow * hold * (0.85 + 0.15 * js::sin(t * 3.0)));
            p.glow(CORE[0], CORE[1] - 4.0, 40.0, c[3], (self.glow + 0.1 * crk) * hold);
        }
        if t > CLIMB[0] && t < CLIMB[1] {
            p.glow(0.0, -38.0 * ease::out_quad(seg(t, CLIMB[0], CLIMB[1])), 18.0, c[5], 0.28);
        }
        let top = self.facets[self.facets.len() - 1].at;
        let g = t - top;
        if g > 0.0 && g < 0.3 {
            let p2 = V[vi("p2")];
            sparkle(p, p2[0], p2[1], 8.0 * ease::out_back(js::min(1.0, g / 0.06)) * (1.0 - g / 0.3), c[6], c[4], 0.6);
        }
        if (FLASH..BURST + 0.16).contains(&t) {
            let a = clamp01((t - FLASH) / 0.22);
            flare(p, CORE[0], CORE[1], 34.0 * js::pow(1.0 - a, 1.4), 1.0 - a, c);
        }
        self.panes.draw(p, c);
        self.bits.draw(p);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
