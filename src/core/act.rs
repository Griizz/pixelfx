//! An act: an effect performed (port of `act.js`). The character winds up, lets go and recovers, a target
//! takes the hit, and everything freezes for a moment on contact. Effects describe it as data (`act`).
//! The freeze, the shake, the springy target and poses held on 12 fps steps are how Hollow Crown plays its
//! skills (https://github.com/rehan-remade/hollow-crown), MIT License, Copyright (c) 2026 rehan-remade.

use super::actor::{actor_alpha_of, draw_actor, pal_color, stock_actor, DUMMY_PAL, HERO2};
use super::color::{hex, mix};
use super::fx::{clear_frame, create_frame, create_fx, json_color, painter_for, Effect, Frame, FxInstance, Opts};
use super::js::{self, Json};
use super::math::{clamp, Rng};
use super::painter::Pass;
use super::rig::{posed, Pose, PV, STAND};
use std::sync::LazyLock;

// ---------------------------------------------------------------------------------------------------------
// Act data (`export const act = { onBody, follow, poses, hits, dust, target(s), ghost }`)

/// One key of a pose track: `[t, pose, how]` (how: "out", "in", "line", "snap"; None = smooth).
#[derive(Clone, Debug)]
pub struct Key {
    pub t: f64,
    pub pose: Pose,
    pub how: Option<&'static str>,
}
/// `[t, pose]`
pub fn key(t: f64, pose: Pose) -> Key {
    Key { t, pose, how: None }
}
/// `[t, pose, how]`
pub fn key_how(t: f64, pose: Pose, how: &'static str) -> Key {
    Key { t, pose, how: Some(how) }
}

/// What a hit leaves on the target: `skin` absent, `skin: null` (clears it), or a SKINS name.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Skin {
    #[default]
    Unset,
    Null,
    Is(&'static str),
}

/// A hit: `{ t, stop, shake, amp, target, at, push, straw, flash, skin, shiver, y }`. Fields JS leaves out
/// are None (`..Hit::DEFAULT`).
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f64,
    pub stop: Option<f64>,
    pub shake: Option<f64>,
    pub amp: Option<f64>,
    /// false for `target: false`
    pub target: bool,
    pub at: Option<f64>,
    pub push: Option<f64>,
    pub straw: Option<f64>,
    pub flash: Option<f64>,
    pub skin: Skin,
    pub shiver: Option<f64>,
    pub y: Option<f64>,
}
impl Hit {
    pub const DEFAULT: Hit = Hit {
        t: 0.0,
        stop: None,
        shake: None,
        amp: None,
        target: true,
        at: None,
        push: None,
        straw: None,
        flash: None,
        skin: Skin::Unset,
        shiver: None,
        y: None,
    };
}

/// Dust kicked up off the floor: `{ t, x, n, dir, c }`.
#[derive(Clone, Copy, Debug)]
pub struct Dust {
    pub t: f64,
    pub x: f64,
    pub n: Option<f64>,
    pub dir: Option<f64>,
    pub c: Option<&'static str>,
}

/// A target: `{ x }` (JS default x 66).
#[derive(Clone, Copy, Debug, Default)]
pub struct TargetDef {
    pub x: Option<f64>,
}

/// `export const act`. `target: {..}` and `targets: [..]` both go in `targets`.
#[derive(Clone, Debug)]
pub struct Act {
    pub on_body: bool,
    pub follow: Option<f64>,
    /// `poses` (None when the act has no poses key).
    pub poses: Option<Vec<Key>>,
    pub hits: Vec<Hit>,
    pub dust: Vec<Dust>,
    pub targets: Vec<TargetDef>,
    /// after-image color
    pub ghost: Option<&'static str>,
}
impl Act {
    pub const DEFAULT: Act = Act { on_body: false, follow: None, poses: None, hits: Vec::new(), dust: Vec::new(), targets: Vec::new(), ghost: None };
}

// ---- poses over time
#[inline]
fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}
/// Between two poses: numbers move, everything else changes at the later key.
pub fn lerp_pose(a: &Pose, b: &Pose, u: f64) -> Pose {
    let mut out = STAND.merged(a);
    let bb = STAND.merged(b);
    for &(k, v) in &bb.0 {
        if let PV::Num(vn) = v {
            match out.get(k) {
                Some(PV::Num(on)) => {
                    out.set(k, lerp(on, vn, u));
                }
                None => {
                    out.set(k, vn);
                }
                _ => {}
            }
        }
    }
    // what the later pose doesn't mention eases back to its default
    for k in ["hx", "hy", "lean", "crouch"] {
        if !bb.has(k) {
            if let Some(on) = out.num(k) {
                out.set(k, lerp(on, 0.0, u));
            }
        }
    }
    if !bb.has("wl") {
        if let Some(on) = out.num("wl") {
            out.set("wl", lerp(on, 1.0, u));
        }
    }
    out
}
fn ease_of(how: Option<&str>) -> fn(f64) -> f64 {
    match how {
        Some("out") => |u| 1.0 - (1.0 - u) * (1.0 - u),
        Some("in") => |u| u * u,
        Some("line") => |u| u,
        _ => |u| u * u * (3.0 - 2.0 * u),
    }
}
/// The pose at time t on a track of keys: limbs move in whole 12 fps steps counted from each key; the feet's
/// position over the floor (x, y) stays smooth.
pub fn pose_at(track: &[Key], t: f64) -> Pose {
    if t <= track[0].t {
        return track[0].pose.clone();
    }
    for i in 0..track.len() - 1 {
        let (t0, a) = (track[i].t, &track[i].pose);
        let (t1, b, how) = (track[i + 1].t, &track[i + 1].pose, track[i + 1].how);
        if t >= t1 {
            continue;
        }
        if how == Some("snap") {
            return a.clone();
        }
        let e = ease_of(how);
        let stepped = t0 + ((t - t0) * 12.0 + 1e-6).floor() / 12.0;
        let mut out = lerp_pose(a, b, e((stepped - t0) / (t1 - t0)));
        let u = e((t - t0) / (t1 - t0));
        out.set("x", lerp(a.num_or("x", 0.0), b.num_or("x", 0.0), u));
        out.set("y", lerp(a.num_or("y", 0.0), b.num_or("y", 0.0), u));
        return out;
    }
    track[track.len() - 1].pose.clone()
}

/// Is the body between keys that hardly differ, or past the last?
fn is_held(track: &[Key], t: f64) -> bool {
    if t >= track[track.len() - 1].t || t < track[0].t {
        return true;
    }
    for i in 0..track.len() - 1 {
        if t >= track[i + 1].t {
            continue;
        }
        let a = STAND.merged(&track[i].pose);
        let b = STAND.merged(&track[i + 1].pose);
        return track[i + 1].t - track[i].t > 0.4
            && ["fx", "fy", "bx", "by", "crouch", "lean", "x", "y"].iter().all(|k| (a.num_or(k, 0.0) - b.num_or(k, 0.0)).abs() < 1.5);
    }
    true
}

// ---- the target
const TW: usize = 38;
const TH: usize = 52;

struct TargetPal {
    ink: u32,
    wood: u32,
    wood_l: u32,
    wood_d: u32,
    straw: u32,
    straw_l: u32,
    burlap_d: u32,
    burlap: u32,
    burlap_l: u32,
    red: u32,
    red_l: u32,
    white: u32,
}
static TP: LazyLock<TargetPal> = LazyLock::new(|| TargetPal {
    ink: hex("#0b0a1a"),
    wood: hex("#724c2e"),
    wood_l: hex("#a0703a"),
    wood_d: hex("#4e331f"),
    straw: hex("#d2aa55"),
    straw_l: hex("#f0d98a"),
    burlap_d: hex("#86643a"),
    burlap: hex("#b38b57"),
    burlap_l: hex("#c9a26c"),
    red: hex("#9a2f3c"),
    red_l: hex("#c4434f"),
    white: hex("#ffffff"),
});
static DUST_C: LazyLock<[u32; 4]> = LazyLock::new(|| [hex("#efe7dc"), hex("#c9bfb8"), hex("#8f8693"), hex("#5a5468")]);

static DUMMY: LazyLock<Vec<u32>> = LazyLock::new(|| {
    let tp = &*TP;
    let mut d = vec![0u32; TW * TH];
    let mut px = |d: &mut Vec<u32>, x: i32, y: i32, c: u32| {
        if x >= 0 && y >= 0 && (x as usize) < TW && (y as usize) < TH {
            d[y as usize * TW + x as usize] = c;
        }
    };
    #[allow(clippy::type_complexity)]
    let r = |d: &mut Vec<u32>, px: &mut dyn FnMut(&mut Vec<u32>, i32, i32, u32), x: i32, y: i32, w: i32, h: i32, c: u32| {
        for j in 0..h {
            for i in 0..w {
                px(d, x + i, y + j, c);
            }
        }
    };
    // the post and the crossbar
    r(&mut d, &mut px, 15, 38, 8, 14, tp.ink);
    r(&mut d, &mut px, 16, 34, 6, 18, tp.wood);
    r(&mut d, &mut px, 16, 34, 2, 18, tp.wood_l);
    r(&mut d, &mut px, 20, 34, 2, 18, tp.wood_d);
    r(&mut d, &mut px, 1, 18, 36, 1, tp.ink);
    r(&mut d, &mut px, 1, 23, 36, 1, tp.ink);
    r(&mut d, &mut px, 1, 19, 36, 4, tp.wood);
    r(&mut d, &mut px, 1, 19, 36, 1, tp.wood_l);
    r(&mut d, &mut px, 1, 22, 36, 1, tp.wood_d);
    // straw bursting out of the ends of the arms
    for (bx, s) in [(0, -1), (33, 1)] {
        r(&mut d, &mut px, bx, 17, 5, 8, tp.straw);
        for (dx, dy, c) in [
            (2, 16, tp.straw), (3, 15, tp.straw_l), (1, 17, tp.straw_l), (2, 25, tp.straw), (1, 26, tp.straw_l),
            (3, 25, tp.burlap_d), (2, 19, tp.straw_l), (3, 21, tp.straw_l), (1, 22, tp.burlap_d), (2, 23, tp.straw_l),
        ] {
            px(&mut d, bx + dx, dy, c);
        }
        px(&mut d, if s < 0 { bx - 1 } else { bx + 5 }, 19, tp.straw);
        px(&mut d, if s < 0 { bx - 1 } else { bx + 5 }, 22, tp.straw_l);
    }
    #[allow(clippy::type_complexity)]
    let sack = |d: &mut Vec<u32>, px: &mut dyn FnMut(&mut Vec<u32>, i32, i32, u32), x: i32, y: i32, w: i32, h: i32| {
        r(d, px, x + 1, y, w - 2, 1, tp.ink);
        r(d, px, x + 1, y + h - 1, w - 2, 1, tp.ink);
        r(d, px, x, y + 1, 1, h - 2, tp.ink);
        r(d, px, x + w - 1, y + 1, 1, h - 2, tp.ink);
        r(d, px, x + 1, y + 1, w - 2, h - 2, tp.burlap);
        r(d, px, x + w - 4, y + 1, 3, h - 2, tp.burlap_d);
        r(d, px, x + 1, y + h - 3, w - 2, 2, tp.burlap_d);
        r(d, px, x + 1, y + 1, 1, h - 4, tp.burlap_l);
        r(d, px, x + 1, y + 1, w - 6, 1, tp.burlap_l);
        // the weave
        let mut j = y + 2;
        while j < y + h - 2 {
            let mut i = x + 3 + (j % 2);
            while i < x + w - 4 {
                px(d, i, j, tp.burlap_d);
                i += 4;
            }
            j += 3;
        }
    };
    sack(&mut d, &mut px, 9, 17, 20, 24);
    // the rings on its chest
    for y in 19..36 {
        for x in 11..27 {
            let dd = js::hypot(x as f64 - 18.5, y as f64 - 27.0);
            if (dd > 4.0 && dd < 5.4) || dd < 1.9 {
                px(&mut d, x, y, if x + y < 45 { tp.red_l } else { tp.red });
            }
        }
    }
    // the rope belt, and straw coming out under it
    for x in 10..28 {
        px(&mut d, x, 36, if x & 1 != 0 { tp.wood_l } else { tp.straw });
        px(&mut d, x, 37, if x & 1 != 0 { tp.wood_d } else { tp.wood });
    }
    for (x, y, c) in [
        (11, 41, tp.straw), (12, 42, tp.straw_l), (14, 41, tp.straw_l), (15, 42, tp.straw), (23, 41, tp.straw),
        (24, 42, tp.straw_l), (26, 41, tp.straw), (13, 43, tp.straw), (25, 43, tp.straw),
    ] {
        px(&mut d, x, y, c);
    }
    sack(&mut d, &mut px, 10, 1, 18, 16);
    // X for eyes and a stitched mouth
    for ex in [14, 23] {
        for dd in -2..=2 {
            px(&mut d, ex + dd, 7 + dd, tp.ink);
            px(&mut d, ex - dd, 7 + dd, tp.ink);
        }
    }
    for x in 14..24 {
        px(&mut d, x, 12, if x & 1 != 0 { tp.ink } else { tp.burlap_d });
    }
    for x in [15, 18, 21] {
        px(&mut d, x, 11, tp.ink);
        px(&mut d, x, 13, tp.ink);
    }
    // the rope at its neck, and straw for hair
    for x in 12..26 {
        px(&mut d, x, 16, if x & 1 != 0 { tp.wood_l } else { tp.straw });
        px(&mut d, x, 17, if x & 1 != 0 { tp.wood } else { tp.wood_d });
    }
    for (x, y, c) in [
        (13, 0, tp.straw), (15, 0, tp.straw_l), (18, 0, tp.straw), (21, 0, tp.straw_l), (24, 0, tp.straw), (9, 4, tp.straw),
        (28, 6, tp.straw), (8, 7, tp.straw_l), (29, 3, tp.straw_l),
    ] {
        px(&mut d, x, y, c);
    }
    d
});

/// What a hit can leave on the target: (name, color, how much of it).
pub static SKINS: LazyLock<[(&str, u32, f64); 8]> = LazyLock::new(|| {
    [
        ("flash", TP.white, 1.0),
        ("char", hex("#1a0c0e"), 0.72),
        ("ice", hex("#a8e8ff"), 0.72),
        ("shadow", hex("#3a1a70"), 0.5),
        ("holy", hex("#fff4c0"), 0.5),
        ("red", hex("#ff2040"), 0.45),
        ("shock", hex("#8fd6ff"), 0.6),
        ("poison", hex("#58c43a"), 0.5),
    ]
});
static STRAW: LazyLock<[u32; 5]> = LazyLock::new(|| [TP.straw_l, TP.straw, TP.straw, TP.burlap_d, TP.burlap_d]);

#[derive(Clone, Copy, Debug)]
pub struct Straw {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub age: f64,
    pub life: f64,
    pub big: bool,
}

/// A straw target on a spring: it sways, flashes, takes a skin, shivers and sheds straw.
#[derive(Clone, Debug)]
pub struct Target {
    pub x: f64,
    pub theta: f64,
    pub omega: f64,
    pub flash_t: f64,
    pub skin: Option<&'static str>,
    pub shiver: f64,
    pub clock: f64,
    pub r: Rng,
    pub straw: Vec<Straw>,
}

/// `(x ? ... )` index of a frame pixel, or None where a JS typed-array write would be dropped.
#[inline]
fn pix(px: f64, py: f64, w: f64, h: f64) -> Option<usize> {
    if !(px >= 0.0 && py >= 0.0 && px < w && py < h) {
        return None;
    }
    let i = py * w + px;
    (i == i.trunc()).then_some(i as usize)
}

impl Target {
    /// `new Target(x, seed)` (JS default seed 5).
    pub fn new(x: f64, seed: f64) -> Target {
        Target { x, theta: 0.0, omega: 0.0, flash_t: 0.0, skin: None, shiver: 0.0, clock: 0.0, r: Rng::new(seed), straw: Vec::new() }
    }
    pub fn hit(&mut self, h: &Hit) {
        let push = h.push.unwrap_or(1.2);
        let straw = h.straw.unwrap_or(8.0);
        let flash = h.flash.unwrap_or(0.05);
        let shiver = h.shiver.unwrap_or(0.0);
        let y = h.y.unwrap_or(-26.0);
        self.omega += push;
        self.flash_t = js::max(self.flash_t, flash);
        match h.skin {
            Skin::Unset => {}
            Skin::Null => self.skin = None,
            Skin::Is(s) => self.skin = Some(s),
        }
        if shiver != 0.0 && !shiver.is_nan() {
            self.shiver = shiver;
        }
        let r = &self.r;
        let mut k = 0.0;
        while k < straw {
            let back = r.next() < 0.3;
            let x = self.x + r.range(-3.0, 3.0);
            let yy = y + r.range(-3.0, 3.0);
            let vx = if back { r.range(-60.0, -5.0) } else { r.range(10.0, 130.0) };
            let vy = r.range(-120.0, -5.0);
            let life = r.range(1.2, 2.2);
            let big = r.next() < 0.5;
            self.straw.push(Straw { x, y: yy, vx, vy, age: 0.0, life, big });
            k += 1.0;
        }
    }
    pub fn step(&mut self, dt: f64) {
        self.clock += dt;
        self.omega += (-60.0 * self.theta - 3.4 * self.omega) * dt;
        self.theta = clamp(self.theta + self.omega * dt, -0.4, 0.42);
        if self.flash_t > 0.0 {
            self.flash_t -= dt;
        }
        if self.shiver > 0.0 {
            self.shiver -= dt;
        }
        for s in self.straw.iter_mut() {
            s.age += dt;
            s.vy += 210.0 * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            if s.y >= 0.0 {
                s.y = 0.0;
                s.vx *= 0.2;
                s.vy = 0.0;
            }
        }
        self.straw.retain(|s| s.age < s.life);
    }
    /// Draw into a color buffer W x H with the floor under it at (X, Y).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, c: &mut [u32], w: f64, h: f64, x: f64, y: f64, flip: bool) {
        let tan = js::tan(self.theta);
        let sv = if self.shiver > 0.0 { if js::i32((self.clock * 30.0).floor()) & 1 != 0 { 1.0 } else { -1.0 } } else { 0.0 };
        let name = if self.flash_t > 0.0 { Some("flash") } else { self.skin };
        let sk = name.and_then(|n| SKINS.iter().find(|s| s.0 == n));
        let base = x + (if flip { -self.x - 1.0 } else { self.x });
        let dummy = &*DUMMY;
        for r in 0..TH {
            let o = js::round((TH - 1 - r) as f64 * tan * 0.8) + sv;
            for xx in 0..TW {
                let col = dummy[r * TW + xx];
                if col == 0 {
                    continue;
                }
                let xf = xx as f64;
                let px = base + (if flip { -(xf - 19.0 + o) - 1.0 } else { xf - 19.0 + o });
                let py = y - TH as f64 + r as f64;
                if let Some(i) = pix(px, py, w, h) {
                    c[i] = match sk {
                        Some(s) => mix(col, s.1, s.2),
                        None => col,
                    };
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw_straw(&self, c: &mut [u32], w: f64, h: f64, x: f64, y: f64, flip: bool) {
        for s in &self.straw {
            let col = STRAW[js::min(4.0, ((s.age / s.life) * 5.0).floor()) as usize];
            let lx = js::round(s.x);
            let ly = js::round(s.y) - 1.0;
            for i in 0..(if s.big { 2 } else { 1 }) {
                let i = i as f64;
                let px = x + (if flip { -(lx + i) - 1.0 } else { lx + i });
                let py = y + ly;
                if let Some(j) = pix(px, py, w, h) {
                    c[j] = col;
                }
            }
        }
    }
}

// ---- the act itself
const GHOST_LIFE: f64 = 0.16;

struct Rest {
    mask: Vec<u8>,
    px: Vec<u32>,
    nearest: Vec<i32>,
}
static REST: LazyLock<Rest> = LazyLock::new(|| {
    let mut mask = vec![0u8; 24 * 38];
    let mut pxs = vec![0u32; 24 * 38];
    for (r, row) in HERO2.iter().enumerate() {
        for (c, ch) in row.chars().enumerate() {
            if ch != '.' {
                mask[r * 24 + c] = 1;
                pxs[r * 24 + c] = pal_color(DUMMY_PAL, ch);
            }
        }
    }
    // every cell of the standing sprite, mapped to the nearest cell that's on the body
    let mut nearest = vec![-1i32; 24 * 38];
    for r in 0..38i32 {
        for c in 0..24i32 {
            let mut best = -1;
            let mut bd = 1e9;
            for y in (r - 7).max(0)..(r + 8).min(38) {
                for x in (c - 7).max(0)..(c + 8).min(24) {
                    let d = ((x - c) * (x - c) + (y - r) * (y - r)) as f64;
                    if mask[(y * 24 + x) as usize] != 0 && d < bd {
                        bd = d;
                        best = y * 24 + x;
                    }
                }
            }
            nearest[(r * 24 + c) as usize] = best;
        }
    }
    Rest { mask, px: pxs, nearest }
});

fn lum(c: u32) -> f64 {
    (0.3 * (c & 255) as f64 + 0.59 * ((c >> 8) & 255) as f64 + 0.11 * ((c >> 16) & 255) as f64) / 255.0
}
// an effect's color over the standing body, moved onto a pixel of the pose: its color, at this pixel's own light and shade
fn carry(v: u32, rest: u32, own: u32) -> u32 {
    let lv = lum(v);
    if lv > 0.9 || v >> 24 < 255 {
        return v;
    }
    let k = js::max(0.45, js::min(1.5, lum(own) / js::max(0.08, lum(rest))));
    let ch = |n: u32| js::min(255.0, js::round(((v >> n) & 255) as f64 * k)) as u32;
    0xff00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// When an act's poses begin and end, in effect time (a loop ends when it's told to).
pub fn act_span(effect: &Effect) -> (f64, f64) {
    let a = effect.act.map(|f| f());
    act_span_of(effect, a.as_ref())
}
fn act_span_of(effect: &Effect, a: Option<&Act>) -> (f64, f64) {
    let d = effect.meta.duration;
    let k = a.and_then(|a| a.poses.as_ref());
    let first = k.and_then(|k| k.first()).map_or(0.0, |x| x.t);
    let last = k.and_then(|k| k.last()).map_or(0.0, |x| x.t);
    (js::min(0.0, first), if effect.meta.loop_ { f64::INFINITY } else { js::max(d, last) })
}

#[derive(Clone)]
struct Speck {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    age: f64,
    life: f64,
    big: bool,
    c: u32,
}
struct Ghost {
    q: Pose,
    age: f64,
}

/// `act.draw(frame, { body, target })` switches.
#[derive(Clone, Copy, Debug)]
pub struct ActDraw {
    pub body: bool,
    pub target: bool,
}
impl Default for ActDraw {
    fn default() -> Self {
        ActDraw { body: true, target: true }
    }
}

/// An effect performed: `createAct(mod, o)`.
pub struct ActInstance {
    pub fx: FxInstance,
    pub effect: &'static Effect,
    pub act: Act,
    pub targets: Vec<Target>,
    flip: bool,
    track: Vec<Key>,
    span: (f64, f64),
    x: f64,
    y: f64,
    hits: Vec<Hit>,
    dust: Vec<Dust>,
    r: Rng,
    specks: Vec<Speck>,
    ghosts: Vec<Ghost>,
    gc: u32,
    t: f64,
    stop: f64,
    stopped: bool,
    shake_t: f64,
    shake0: f64,
    amp: f64,
    nh: usize,
    nd: usize,
    loop_n: f64,
    g_acc: f64,
    last: Option<Pose>,
    scratch: Option<(Frame, Frame)>,
}

/// `createAct(mod, o)`: o is the effect's options, with x, y placing the feet. Without an act, it just plays.
pub fn create_act(effect: &'static Effect, o: &Opts) -> ActInstance {
    let a = effect.act.map(|f| f()).unwrap_or(Act::DEFAULT);
    let meta = &effect.meta;
    let mopts = meta.options();
    let flip = o.flag("flip");
    let seed = match o.get("seed") {
        Some(v) if !v.is_null() => o.num("seed"),
        _ => match mopts.get("seed") {
            Some(v) if !v.is_null() => super::fx::to_number(Some(v)),
            _ => 1.0,
        },
    };
    let fx = create_fx(effect, o);
    let track = a.poses.clone().unwrap_or_else(|| vec![key(0.0, STAND.clone())]);
    let span = act_span_of(effect, Some(&a));
    let x = o.num_or("x", 0.0);
    let y = o.num_or("y", 0.0);
    let targets = a.targets.iter().enumerate().map(|(i, g)| Target::new(g.x.unwrap_or(66.0), seed + 4.0 + i as f64)).collect();
    let mut hits = a.hits.clone();
    hits.sort_by(|p, q| (p.t - q.t).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
    let dust = a.dust.clone();
    let r = Rng::new(seed + 9.0);
    // after-images take the effect's own color unless the act names one
    let ramp = match o.get("palette") {
        Some(v) if !v.is_null() => Some(v.clone()),
        _ => mopts.get("palette").cloned(),
    };
    let gc = match a.ghost {
        Some(g) => hex(g),
        None => {
            let pick = ramp.as_ref().and_then(|r| r.as_array()).and_then(|l| l.get((l.len() as f64 * 0.7).floor() as usize));
            match pick {
                Some(v) if !v.is_null() => json_color(v),
                _ => hex("#8fb4ff"),
            }
        }
    };
    let mut out = ActInstance {
        fx,
        effect,
        act: a,
        targets,
        flip,
        track,
        span,
        x,
        y,
        hits,
        dust,
        r,
        specks: Vec::new(),
        ghosts: Vec::new(),
        gc,
        t: span.0,
        stop: 0.0,
        stopped: false,
        shake_t: 0.0,
        shake0: 0.0,
        amp: 0.0,
        nh: 0,
        nd: 0,
        loop_n: 0.0,
        g_acc: 0.0,
        last: None,
        scratch: None,
    };
    out.pose_now();
    out
}

impl ActInstance {
    pub fn t(&self) -> f64 {
        self.t
    }
    /// How far the whole picture is thrown right now, in px.
    pub fn shake(&self) -> [f64; 2] {
        if self.shake_t <= 0.0 {
            return [0.0, 0.0];
        }
        let k = self.amp * (self.shake_t / self.shake0);
        let f = (self.shake_t * 60.0).floor();
        [js::round(js::sin(f * 2.4) * k), js::round(js::cos(f * 3.7) * k * 0.7)]
    }
    pub fn frozen(&self) -> bool {
        self.stop > 0.0
    }
    /// The pose he's in right now.
    pub fn pose(&self) -> Option<&Pose> {
        self.last.as_ref()
    }

    fn pose_now(&mut self) -> Pose {
        let meta = &self.effect.meta;
        let d = meta.duration;
        let mut tt = self.t;
        if meta.loop_ && self.t >= d {
            tt = self.t % d;
        }
        let mut q = pose_at(&self.track, tt);
        // nothing is asked of him: he breathes
        if !meta.loop_ && is_held(&self.track, tt) {
            let up = (js::i32((tt * 3.0).floor()) & 1) as f64;
            let crouch = q.num_or("crouch", 0.0) + up;
            let fy = q.get("fy").map_or(STAND.n("fy"), |v| v.num()) + up;
            let by = q.get("by").map_or(STAND.n("by"), |v| v.num()) + up;
            q = STAND.merged(&q);
            q.set("crouch", crouch);
            q.set("fy", fy);
            q.set("by", by);
        }
        self.last = Some(q.clone());
        q
    }

    pub fn update(&mut self, dt: f64) {
        let meta = self.effect.meta;
        let d = meta.duration;
        if self.shake_t > 0.0 {
            self.shake_t -= dt;
        }
        if self.stop > 0.0 {
            self.stop -= dt;
            return;
        }
        let t0 = self.t;
        self.t += dt;
        let t = self.t;
        if t >= 0.0 {
            self.fx.update(if t0 < 0.0 { t } else { dt });
        }
        if meta.loop_ && t >= d {
            let n = (t / d).floor();
            if n != self.loop_n {
                self.loop_n = n;
                self.nh = 0;
                self.nd = 0;
            }
        }
        let tt = if meta.loop_ && t >= d { t % d } else { t };
        while self.nh < self.hits.len() && self.hits[self.nh].t <= tt {
            let h = self.hits[self.nh];
            if let Some(s) = h.stop.filter(|s| *s != 0.0 && !s.is_nan()) {
                self.stop = js::max(self.stop, s);
            }
            if let Some(s) = h.shake.filter(|s| *s != 0.0 && !s.is_nan()) {
                self.shake_t = s;
                self.shake0 = s;
                self.amp = h.amp.unwrap_or(2.0);
            }
            if h.target {
                for (i, g) in self.targets.iter_mut().enumerate() {
                    if h.at.is_none() || h.at == Some(i as f64) {
                        g.hit(&h);
                    }
                }
            }
            self.nh += 1;
        }
        while self.nd < self.dust.len() && self.dust[self.nd].t <= tt {
            let dd = self.dust[self.nd];
            let n = dd.n.unwrap_or(6.0);
            let r = &self.r;
            let mut i = 0.0;
            while i < n {
                let dir = dd.dir.unwrap_or_else(|| if r.next() < 0.5 { -1.0 } else { 1.0 });
                let x = dd.x + r.range(-3.0, 3.0);
                let y = -1.0 - r.range(0.0, 2.0);
                let vx = dir * r.range(22.0, 90.0);
                let vy = r.range(-34.0, -6.0);
                let life = r.range(0.16, 0.4);
                let big = r.next() < 0.45;
                let c = dd.c.filter(|c| !c.is_empty()).map_or(0, hex);
                self.specks.push(Speck { x, y, vx, vy, age: 0.0, life, big, c });
                i += 1.0;
            }
            self.nd += 1;
        }
        for k in self.specks.iter_mut() {
            k.age += dt;
            k.vx *= 1.0 - 5.0 * dt;
            k.vy += 110.0 * dt;
            k.x += k.vx * dt;
            k.y = js::min(-1.0, k.y + k.vy * dt);
        }
        let mut i = self.specks.len();
        while i > 0 {
            i -= 1;
            if self.specks[i].age >= self.specks[i].life {
                self.specks.remove(i);
            }
        }
        let q = self.pose_now();
        for g in self.targets.iter_mut() {
            g.step(dt);
        }
        // after-images while a key asks for them
        self.g_acc += dt;
        if q.flag("ghost") && self.g_acc >= 1.0 / 30.0 {
            self.g_acc = 0.0;
            self.ghosts.push(Ghost { q, age: 0.0 });
            if self.ghosts.len() > 7 {
                self.ghosts.remove(0);
            }
        }
        for g in self.ghosts.iter_mut() {
            g.age += dt;
        }
        while !self.ghosts.is_empty() && self.ghosts[0].age > GHOST_LIFE {
            self.ghosts.remove(0);
        }
    }

    /// Paint it. `body: false` leaves the character out, `target: false` the target.
    pub fn draw(&mut self, frame: &mut Frame, opts: ActDraw) {
        frame.mark_all();
        let meta = self.effect.meta;
        let d = meta.duration;
        let w = frame.w as f64;
        let h = frame.h as f64;
        let q = match &self.last {
            Some(q) => q.clone(),
            None => self.pose_now(),
        };
        let active = self.t >= 0.0;
        let flip = self.flip;
        let fxx = self.x - frame.ox as f64;
        let fyy = self.y - frame.oy as f64;
        let show_targets = opts.target;
        let draw_targets = |s: &Self, f: &mut Frame| {
            if show_targets {
                for g in &s.targets {
                    g.draw(&mut f.color, w, h, fxx, fyy, flip);
                }
            }
        };
        let draw_straw = |s: &Self, f: &mut Frame| {
            if show_targets {
                for g in &s.targets {
                    g.draw_straw(&mut f.color, w, h, fxx, fyy, flip);
                }
            }
        };
        let draw_dust = |s: &Self, f: &mut Frame| {
            for k in &s.specks {
                let c = if k.c != 0 { k.c } else { DUST_C[js::min(3.0, ((k.age / k.life) * 4.0).floor()) as usize] };
                let lx = js::round(k.x);
                let py = fyy + js::round(k.y);
                for i in 0..(if k.big { 2 } else { 1 }) {
                    let i = i as f64;
                    let px = if flip { fxx - lx - i - 1.0 } else { fxx + lx + i };
                    if let Some(j) = pix(px, py, w, h) {
                        f.color[j] = c;
                    }
                }
            }
        };
        if !opts.body {
            if active {
                self.fx.draw(frame, Some(Pass::Back));
            }
            draw_targets(self, frame);
            if active {
                self.fx.draw(frame, Some(Pass::Front));
            }
            draw_straw(self, frame);
            return;
        }
        let rx = js::round(q.num_or("x", 0.0));
        let ry = js::round(q.num_or("y", 0.0));
        let bx = fxx + (if flip { -rx } else { rx });
        let by = fyy + ry;
        let r = posed(&q);
        let has_ghosts = !self.ghosts.is_empty();
        let paint = |f: &mut Frame, i: usize, color: u32| {
            let xs = r.xs[i] as f64;
            let px = if flip { bx - xs - 1.0 } else { bx + xs };
            let py = by + r.ys[i] as f64;
            if let Some(j) = pix(px, py, w, h) {
                f.color[j] = color;
                // he stays crisp in front of his own after-images
                if has_ghosts {
                    f.light[j] = 0;
                }
            }
        };
        let gc = self.gc;
        let draw_ghosts = |s: &Self, f: &mut Frame| {
            for g in &s.ghosts {
                // after-images are light, not paint
                let gr = posed(&g.q);
                let gqx = js::round(g.q.num_or("x", 0.0));
                let gx = fxx + (if flip { -gqx } else { gqx });
                let gy = fyy + js::round(g.q.num_or("y", 0.0));
                let k = 0.5 * (1.0 - g.age / GHOST_LIFE);
                let r0 = (gc & 255) as f64 * k;
                let g0 = ((gc >> 8) & 255) as f64 * k;
                let b0 = ((gc >> 16) & 255) as f64 * k;
                for i in 0..gr.n {
                    let xs = gr.xs[i] as f64;
                    let px = if flip { gx - xs - 1.0 } else { gx + xs };
                    let py = gy + gr.ys[i] as f64;
                    let Some(j) = pix(px, py, w, h) else { continue };
                    let dd = f.light[j];
                    let cb = js::i32(js::min(255.0, ((dd >> 16) & 255) as f64 + b0)) as u32;
                    let cg = js::i32(js::min(255.0, ((dd >> 8) & 255) as f64 + g0)) as u32;
                    let cr = js::i32(js::min(255.0, (dd & 255) as f64 + r0)) as u32;
                    f.light[j] = 0xff00_0000 | (cb << 16) | (cg << 8) | cr;
                }
            }
        };
        let shadow = |f: &mut Frame| {
            let sy = fyy;
            let cx = fxx + (if flip { -rx } else { rx });
            let hw = 10.0 + (js::i32((q.n("ffx") - q.n("fbx")).abs()) >> 1) as f64 - js::min(8.0, (js::i32(ry.abs()) >> 1) as f64);
            if sy < 0.0 || sy >= h {
                return;
            }
            for dy in 0..2 {
                let dy = dy as f64;
                let mut x = -hw + dy * 2.0;
                while x <= hw - dy * 2.0 {
                    let px = cx + x;
                    if !(px < 0.0 || px >= w || sy + dy >= h) {
                        let i = (sy + dy) * w + px;
                        if i == i.trunc() && i >= 0.0 {
                            let i = i as usize;
                            let c = f.color[i];
                            f.color[i] = (c & 0xffffff) | ((c >> 24).max(110) << 24);
                        }
                    }
                    x += 1.0;
                }
            }
        };
        if !self.act.on_body {
            // the effect doesn't care about the body: back, body, front
            if active {
                self.fx.draw(frame, Some(Pass::Back));
            }
            draw_targets(self, frame);
            shadow(frame);
            draw_ghosts(self, frame);
            #[allow(clippy::needless_range_loop)] // `r.n` bounds the loop, not `r.color.len()`
            for i in 0..r.n {
                paint(frame, i, r.color[i]);
            }
            if active {
                self.fx.draw(frame, Some(Pass::Front));
            }
            draw_straw(self, frame);
            draw_dust(self, frame);
            return;
        }
        // the effect paints the standing body: draw it there, then carry each body pixel to where the pose put it
        let (mut fa, mut fb) = match self.scratch.take() {
            Some((a, b)) if a.w == frame.w && a.h == frame.h => (a, b),
            _ => (create_frame(frame.w, frame.h, frame.ox, frame.oy), create_frame(frame.w, frame.h, frame.ox, frame.oy)),
        };
        clear_frame(&mut fa);
        clear_frame(&mut fb);
        if active {
            self.fx.draw(&mut fa, Some(Pass::Back));
        }
        fb.color.copy_from_slice(&fa.color);
        fb.light.copy_from_slice(&fa.light);
        fb.mark_all();
        let tt = if meta.loop_ { if self.t < 0.0 { 0.0 } else { self.t % d } } else { clamp(self.t, 0.0, d) };
        let alpha = if active { actor_alpha_of(self.effect, tt, &self.fx.options) } else { 1.0 };
        let actor = self.fx.options.actor.clone().unwrap_or_else(|| stock_actor(2));
        {
            let mut p = painter_for(&mut fb);
            p.place(fxx, fyy, flip, 0.0);
            draw_actor(&mut p, &actor, alpha);
        }
        if active {
            self.fx.draw(&mut fb, Some(Pass::Front));
        }
        let follow = self.act.follow.unwrap_or(1.0);
        let lean = q.num_or("lean", 0.0) * follow;
        let cr = q.num_or("crouch", 0.0) * follow;
        // what's up on the body goes with it; what's on the floor stays on the floor
        let shift_of = |ly: f64| {
            let k = clamp((-11.0 - ly) / 7.0, 0.0, 1.0);
            let f = clamp((-1.0 - ly) / 6.0, 0.0, 1.0);
            (js::round(lean * k + rx * f), js::round(cr * k + ry * f))
        };
        let rest_tab = &*REST;
        let rest = |sx: f64, sy: f64| {
            let c = (if flip { fxx - sx - 1.0 } else { sx - fxx }) + 12.0;
            let r0 = sy - fyy + 38.0;
            c >= 0.0 && r0 >= 0.0 && c < 24.0 && r0 < 38.0 && rest_tab.mask[(r0 * 24.0 + c) as usize] == 1
        };
        // copy into the color (light = false) or light (light = true) buffer
        let copy = |f: &mut Frame, light: bool, sx: f64, sy: f64, s: u32| {
            let (dx, dy) = shift_of(sy - fyy);
            let px = sx + (if flip { -dx } else { dx });
            let py = sy + dy;
            let Some(i) = pix(px, py, w, h) else { return };
            if light {
                let d = f.light[i];
                let ch = |n: u32| js::min(255.0, (((d >> n) & 255) + ((s >> n) & 255)) as f64) as u32;
                f.light[i] = 0xff00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0);
            } else if s >> 24 == 255 || f.color[i] == 0 {
                f.color[i] = s;
            } else {
                let k = (s >> 24) as f64 / 255.0;
                let d = f.color[i];
                let ch = |n: u32| js::round(((s >> n) & 255) as f64 * k + ((d >> n) & 255) as f64 * (1.0 - k)) as u32;
                f.color[i] = ((s >> 24).max(d >> 24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0);
            }
        };
        let wi = frame.w;
        let hi = frame.h;
        draw_targets(self, frame);
        shadow(frame);
        for sy in 0..hi {
            for sx in 0..wi {
                let c = fa.color[sy * wi + sx];
                if c != 0 {
                    copy(frame, false, sx as f64, sy as f64, c);
                }
            }
        }
        draw_ghosts(self, frame);
        let rest_index = |s: i32| -> i64 {
            let c = (s % 24) as f64;
            let r0 = (s / 24) as f64;
            let sx = if flip { fxx - (c - 12.0) - 1.0 } else { fxx + c - 12.0 };
            let sy = fyy + r0 - 38.0;
            match pix(sx, sy, w, h) {
                Some(j) => j as i64,
                None => -1,
            }
        };
        for i in 0..r.n {
            let s = if r.src[i] >= 0 { rest_tab.nearest[r.src[i] as usize] } else { -1 };
            if s < 0 {
                if alpha > 0.5 {
                    paint(frame, i, r.color[i]);
                }
                continue;
            }
            let j = rest_index(s);
            let v = if j >= 0 { fb.color[j as usize] } else { rest_tab.px[s as usize] };
            if v == 0 {
                continue;
            }
            // the effect left this bit of body alone, or changed it: carry the change
            let rp = rest_tab.px[s as usize];
            paint(frame, i, if v == rp { r.color[i] } else { carry(v, rp, r.color[i]) });
        }
        for sy in 0..hi {
            for sx in 0..wi {
                let j = sy * wi + sx;
                let (sxf, syf) = (sx as f64, sy as f64);
                if fb.color[j] != 0 && fb.color[j] != fa.color[j] && !rest(sxf, syf) {
                    copy(frame, false, sxf, syf, fb.color[j]);
                }
                if fb.light[j] & 0xffffff != 0 {
                    copy(frame, true, sxf, syf, fb.light[j]);
                }
            }
        }
        draw_straw(self, frame);
        draw_dust(self, frame);
        self.scratch = Some((fa, fb));
    }
    /// Let a loop end: it fades out and done() goes true.
    pub fn stop(&mut self) {
        self.fx.stop();
        self.stopped = true;
    }
    /// One-shots end when the last pose is over.
    pub fn done(&self) -> bool {
        if self.stopped {
            self.fx.done()
        } else {
            self.t >= self.span.1 && self.stop <= 0.0
        }
    }
}

/// An act as plain data (`actTiming(mod)`), for a game with its own character; None without an act.
pub fn act_timing(effect: &Effect) -> Option<Json> {
    let a = effect.act?();
    let (from, to) = act_span_of(effect, Some(&a));
    let d = effect.meta.duration;
    let obj = |m: Vec<(&str, Json)>| Json::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    let hits = a
        .hits
        .iter()
        .map(|h| {
            let mut m = vec![
                ("t", Json::Num(h.t)),
                ("freeze", Json::Num(h.stop.unwrap_or(0.0))),
                ("shake", Json::Num(h.shake.unwrap_or(0.0))),
                ("amp", Json::Num(h.amp.unwrap_or(0.0))),
                ("push", Json::Num(if !h.target { 0.0 } else { h.push.unwrap_or(1.2) })),
            ];
            match h.skin {
                Skin::Unset => {}
                Skin::Null => m.push(("skin", Json::Null)),
                Skin::Is(s) => m.push(("skin", Json::Str(s.into()))),
            }
            if let Some(at) = h.at {
                m.push(("at", Json::Num(at)));
            }
            obj(m)
        })
        .collect();
    let poses = a
        .poses
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|k| obj(vec![("t", Json::Num(k.t)), ("how", Json::Str(k.how.unwrap_or("smooth").into())), ("pose", pose_json(&k.pose))]))
        .collect();
    Some(obj(vec![
        ("windup", Json::Num(-from)),
        ("recovery", Json::Num(if effect.meta.loop_ { 0.0 } else { js::max(0.0, to - d) })),
        ("onBody", Json::Bool(a.on_body)),
        ("targets", Json::Arr(a.targets.iter().map(|g| Json::Num(g.x.unwrap_or(66.0))).collect())),
        ("hits", Json::Arr(hits)),
        ("poses", Json::Arr(poses)),
    ]))
}

/// A pose as a JSON object (its own key order).
pub fn pose_json(p: &Pose) -> Json {
    Json::Obj(
        p.0.iter()
            .filter_map(|&(k, v)| {
                let v = match v {
                    PV::Num(n) => Json::Num(n),
                    PV::Bool(b) => Json::Bool(b),
                    PV::Str(s) => Json::Str(s.into()),
                    PV::Undef => return None,
                };
                Some((k.to_string(), v))
            })
            .collect(),
    )
}

/// The box an act needs in local space, so nothing gets cut off: (x0, y0, x1, y1), sampled over its poses.
pub fn act_bounds(effect: &Effect) -> [f64; 4] {
    let a = effect.act.map(|f| f());
    let [w, h] = effect.meta.size;
    let [ox, oy] = effect.meta.origin;
    let (mut x0, mut y0, mut x1, mut y1) = (-ox, -oy, w - ox, h - oy);
    let mut see = |p: &Pose| {
        let r = posed(p);
        let bx = js::round(p.num_or("x", 0.0));
        let by = js::round(p.num_or("y", 0.0));
        x0 = js::min(x0, r.x0 + bx - 1.0);
        x1 = js::max(x1, r.x1 + bx + 1.0);
        y0 = js::min(y0, r.y0 + by - 1.0);
        y1 = js::max(y1, r.y1 + by + 1.0);
    };
    match a.as_ref().and_then(|a| a.poses.as_ref()) {
        Some(k) => {
            let mut t = k[0].t;
            while t <= k[k.len() - 1].t {
                see(&pose_at(k, t));
                t += 1.0 / 12.0;
            }
            for key in k {
                see(&key.pose);
            }
        }
        None => see(&STAND),
    }
    if let Some(a) = &a {
        for g in &a.targets {
            let tx = g.x.unwrap_or(66.0);
            x0 = js::min(x0, tx - 30.0);
            x1 = js::max(x1, tx + 36.0);
            y0 = js::min(y0, -56.0);
        }
    }
    [x0, y0, x1, y1]
}
