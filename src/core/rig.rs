//! The character who acts (port of `rig.js`): a real skeleton in 3D, drawn down to pixels. Bones have fixed
//! lengths; a pose only says where the hands and feet should be and how the body is carrying itself; the
//! solver works out every joint, and the renderer shades it into a few flat tones with one clean ink line.
//!
//! Coordinates: x right, y up, z towards the viewer, in pixels, the feet at the origin. Poses are in screen
//! terms (y negative is up), as effects are.

use super::color::hex;
use super::js;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

// ---------------------------------------------------------------------------------------------------------
// Poses: JS objects with optional fields of mixed types. Presence matters (`undefined` vs a value), so a pose
// is a small property list, not a struct.

/// One pose property: a number, a flag, a name, or `Undef` (assigning it deletes the property, as JS
/// `{ ...a, ghost: undefined }` makes it read undefined).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PV {
    Num(f64),
    Bool(bool),
    Str(&'static str),
    Undef,
}
impl From<f64> for PV {
    fn from(v: f64) -> PV {
        PV::Num(v)
    }
}
impl From<i32> for PV {
    fn from(v: i32) -> PV {
        PV::Num(v as f64)
    }
}
impl From<bool> for PV {
    fn from(v: bool) -> PV {
        PV::Bool(v)
    }
}
impl From<&'static str> for PV {
    fn from(v: &'static str) -> PV {
        PV::Str(v)
    }
}
impl PV {
    /// JS truthiness.
    pub fn truthy(&self) -> bool {
        match *self {
            PV::Num(n) => n != 0.0 && !n.is_nan(),
            PV::Bool(b) => b,
            PV::Str(s) => !s.is_empty(),
            PV::Undef => false,
        }
    }
    /// JS ToNumber.
    pub fn num(&self) -> f64 {
        match *self {
            PV::Num(n) => n,
            PV::Bool(b) => b as u8 as f64,
            PV::Str(s) => s.trim().parse().unwrap_or(if s.trim().is_empty() { 0.0 } else { f64::NAN }),
            PV::Undef => f64::NAN,
        }
    }
}

/// A pose: `{ crouch: 3, fx: 11, weapon: "sword", two: true, ... }`. Build with `pose!{...}`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose(pub Vec<(&'static str, PV)>);

impl Pose {
    pub fn new() -> Pose {
        Pose(Vec::new())
    }
    /// `p[k]` (None = undefined).
    pub fn get(&self, k: &str) -> Option<PV> {
        self.0.iter().find(|(n, _)| *n == k).map(|(_, v)| *v)
    }
    pub fn has(&self, k: &str) -> bool {
        self.get(k).is_some()
    }
    /// `p[k] = v` (Undef deletes).
    pub fn set(&mut self, k: &'static str, v: impl Into<PV>) -> &mut Self {
        let v = v.into();
        if v == PV::Undef {
            self.0.retain(|(n, _)| *n != k);
        } else if let Some(slot) = self.0.iter_mut().find(|(n, _)| *n == k) {
            slot.1 = v;
        } else {
            self.0.push((k, v));
        }
        self
    }
    /// `typeof p[k] === "number" ? p[k] : None`
    pub fn num(&self, k: &str) -> Option<f64> {
        match self.get(k) {
            Some(PV::Num(n)) => Some(n),
            _ => None,
        }
    }
    /// `p[k] ?? d`, as a number.
    pub fn num_or(&self, k: &str, d: f64) -> f64 {
        self.get(k).map_or(d, |v| v.num())
    }
    /// `p[k]` as JS arithmetic sees it (undefined → NaN).
    pub fn n(&self, k: &str) -> f64 {
        self.get(k).map_or(f64::NAN, |v| v.num())
    }
    /// `!!p[k]`
    pub fn flag(&self, k: &str) -> bool {
        self.get(k).is_some_and(|v| v.truthy())
    }
    /// `p[k]` if it's a string.
    pub fn str(&self, k: &str) -> Option<&'static str> {
        match self.get(k) {
            Some(PV::Str(s)) => Some(s),
            _ => None,
        }
    }
    /// `{ ...self, ...over }`
    pub fn merged(&self, over: &Pose) -> Pose {
        let mut p = self.clone();
        for &(k, v) in &over.0 {
            p.set(k, v);
        }
        p
    }
    /// A pose from a JSON object. Only the pose properties the rig knows are kept (`POSE_KEYS`); string
    /// values must name a weapon.
    pub fn from_json(j: &js::Json) -> Pose {
        let mut p = Pose::new();
        if let Some(m) = j.as_object() {
            for (k, v) in m {
                let Some(k) = POSE_KEYS.iter().find(|n| **n == k.as_str()) else { continue };
                let v = match v {
                    js::Json::Num(n) => PV::Num(*n),
                    js::Json::Bool(b) => PV::Bool(*b),
                    js::Json::Str(s) => match WEAPONS.iter().find(|w| w.name == s.as_str()) {
                        Some(w) => PV::Str(w.name),
                        None => continue,
                    },
                    _ => continue,
                };
                p.0.push((k, v));
            }
        }
        p
    }
}

/// Every pose property the rig and acts read.
pub const POSE_KEYS: &[&str] = &[
    "x", "y", "lean", "crouch", "yaw", "fx", "fy", "fz", "bx", "by", "bz", "ffx", "ffy", "fbx", "fby", "fzz", "bzz", "hx", "hy",
    "turn", "twist", "armsFront", "weapon", "sa", "two", "wl", "wz", "pull", "nocked", "offWeapon", "sb", "toeF", "toeB", "ghost",
    "face",
];

/// `{ k: v, ... }` as a Pose; `pose!{ ..BASE, k: v }` is `{ ...BASE, k: v }`. Values: numbers (int or f64
/// expressions), bools, `&'static str`, or `PV::Undef`.
#[macro_export]
macro_rules! pose {
    (.. $base:expr $(, $k:ident : $v:expr)* $(,)?) => {{
        let mut p: $crate::core::rig::Pose = ($base).clone();
        $( p.set(stringify!($k), $crate::core::rig::PV::from($v)); )*
        p
    }};
    ($($k:ident : $v:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut p = $crate::core::rig::Pose::new();
        $( p.set(stringify!($k), $crate::core::rig::PV::from($v)); )*
        p
    }};
}

// ---- vectors and turns
type V3 = [f64; 3];
type M3 = [f64; 9];
#[inline]
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
fn mul(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
fn len(a: V3) -> f64 {
    js::hypot_n(&a)
}
#[inline]
fn unit(a: V3) -> V3 {
    let l = len(a);
    mul(a, 1.0 / (if l == 0.0 || l.is_nan() { 1e-6 } else { l }))
}
fn rot_y(t: f64) -> M3 {
    let c = js::cos(t);
    let s = js::sin(t);
    [c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c]
}
fn rot_z(t: f64) -> M3 {
    let c = js::cos(t);
    let s = js::sin(t);
    [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]
}
fn mm(a: M3, b: M3) -> M3 {
    let mut o = [0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            o[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    o
}
#[inline]
fn mv(m: M3, v: V3) -> V3 {
    [m[0] * v[0] + m[1] * v[1] + m[2] * v[2], m[3] * v[0] + m[4] * v[1] + m[5] * v[2], m[6] * v[0] + m[7] * v[1] + m[8] * v[2]]
}
#[inline]
fn tv(m: M3, v: V3) -> V3 {
    [m[0] * v[0] + m[3] * v[1] + m[6] * v[2], m[1] * v[0] + m[4] * v[1] + m[7] * v[2], m[2] * v[0] + m[5] * v[1] + m[8] * v[2]]
}
#[inline]
fn clamp01(v: f64) -> f64 {
    js::max(0.0, js::min(1.0, v))
}

const PI: f64 = std::f64::consts::PI;
const DEG: f64 = PI / 180.0;
const W0: i32 = 24;
const H0: i32 = 38;

// ---- the body's measurements, in pixels
struct Measures {
    pelvis: f64,
    spine1: f64,
    spine2: f64,
    shoulder_up: f64,
    shoulder_out: f64,
    neck_up: f64,
    head_up: f64,
    hip_down: f64,
    hip_out: f64,
    thigh: f64,
    shin: f64,
    upper: f64,
    fore: f64,
    turn: f64,
}
const M: Measures = Measures {
    pelvis: 19.7,
    spine1: 2.8,
    spine2: 4.6,
    shoulder_up: 2.5,
    shoulder_out: 5.9,
    neck_up: 4.0,
    head_up: 3.1,
    hip_down: 1.1,
    hip_out: 2.8,
    thigh: 8.6,
    shin: 8.3,
    upper: 7.6,
    fore: 7.4,
    turn: 36.0 * DEG,
};

/// Standing easy, in screen terms: hands and feet are where they should end up, y negative is up.
pub static STAND: LazyLock<Pose> =
    LazyLock::new(|| pose! { lean: 0, crouch: 0, yaw: 0, fx: -3, fy: -15, bx: 5, by: -15, ffx: -2, ffy: -4, fbx: 3, fby: -4 });
const STAND_FX: f64 = -3.0;
const STAND_BX: f64 = 5.0;

// ---- solving a pose
#[derive(Clone, Copy)]
struct Ik {
    joint: V3,
    end: V3,
    v: V3,
}
fn ik(a: V3, target: V3, l1: f64, l2: f64, pole: V3) -> Ik {
    let mut to = sub(target, a);
    let mut d = len(to);
    let reach = l1 + l2 - 0.02;
    if d > reach {
        to = mul(to, reach / d);
        d = reach;
    }
    let u = unit(to);
    let along = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = js::max(0.0, l1 * l1 - along * along).sqrt();
    let mut v = sub(pole, mul(u, dot(pole, u)));
    v = if len(v) < 1e-4 { unit(cross(u, [0.0, 0.0, 1.0])) } else { unit(v) };
    Ik { joint: add(a, add(mul(u, along), mul(v, h))), end: add(a, to), v }
}
#[derive(Clone, Copy)]
struct Fr {
    t: V3,
    r: M3,
}
fn bone_frame(a: V3, b: V3, pole: V3) -> Fr {
    let x = unit(sub(b, a));
    let mut y = sub(pole, mul(x, dot(pole, x)));
    y = if len(y) < 1e-4 { unit(cross(x, [0.0, 0.0, 1.0])) } else { unit(y) };
    let z = cross(x, y);
    Fr { t: a, r: [x[0], y[0], z[0], x[1], y[1], z[1], x[2], y[2], z[2]] }
}

/// Frame indices, in the JS FRAME_IDS order: pelvis, waist, chest, head, neck, upperN, foreN, upperF, foreF,
/// thighN, shinN, thighF, shinF, footN, footF.
const F_PELVIS: usize = 0;
const F_WAIST: usize = 1;
const F_CHEST: usize = 2;
const F_HEAD: usize = 3;
const F_NECK: usize = 4;
const F_UPPER_N: usize = 5;
const F_FORE_N: usize = 6;
const F_UPPER_F: usize = 7;
const F_FORE_F: usize = 8;
const F_THIGH_N: usize = 9;
const F_SHIN_N: usize = 10;
const F_THIGH_F: usize = 11;
const F_SHIN_F: usize = 12;
const F_FOOT_N: usize = 13;
const F_FOOT_F: usize = 14;

struct Solved {
    b: [Fr; 15],
    w: Option<&'static Weapon>,
    ow: Option<&'static Weapon>,
    q: Pose,
    axis: V3,
    side: V3,
    arm_n: Ik,
    arm_f: Ik,
    leg_n: Ik,
    leg_f: Ik,
    s_n: V3,
    s_f: V3,
    hip_n: V3,
    hip_f: V3,
}

fn weapon_of(q: &Pose, k: &str) -> Option<&'static Weapon> {
    let v = q.get(k)?;
    if !v.truthy() {
        return None;
    }
    let name = match v {
        PV::Str(s) => s.to_string(),
        PV::Num(n) => js::num_to_string(n),
        PV::Bool(b) => b.to_string(),
        PV::Undef => return None,
    };
    WEAPONS.iter().find(|w| w.name == name)
}

fn solve(pose: &Pose) -> Solved {
    let q = STAND.merged(pose);
    let lean = q.n("lean");
    let w = weapon_of(&q, "weapon");
    let ow = weapon_of(&q, "offWeapon");
    let sa = q.num_or("sa", 0.0);
    let wl = q.num_or("wl", 1.0);
    let axis_z = js::max(0.0, 1.0 - wl * wl).sqrt() * q.num_or("wz", 1.0);
    let axis = [js::cos(sa) * wl, -js::sin(sa) * wl, axis_z];
    let side = [-js::sin(sa), -js::cos(sa), 0.0];
    let two = q.flag("two") && w.is_some();
    let near_z = q.num_or("fz", if two { 3.0 } else { 4.5 });
    // how the chest is turned follows the hands
    let fwd = (q.n("fx") - STAND_FX) / 24.0;
    let far_fwd = if two { 0.0 } else { (q.n("bx") - STAND_BX) / 22.0 };
    let mut turn = M.turn + (if fwd >= 0.0 { -44.0 * DEG * js::min(1.0, fwd) } else { 28.0 * DEG * js::min(1.0, -fwd * 1.8) });
    turn += (if far_fwd > 0.0 { 34.0 * DEG * js::min(1.0, far_fwd) } else { 0.0 }) + q.num_or("twist", 0.0) * 4.0 * DEG;
    if q.has("turn") {
        turn = q.n("turn");
    }
    let hip_turn = M.turn + (turn - M.turn) * 0.45;
    let tilt = js::atan2(lean, 13.0);
    let rp = mm(rot_z(-tilt * 0.25), rot_y(-hip_turn));
    let rc = mm(rot_z(-tilt), rot_y(-turn));
    // feet first: the pelvis sinks if that's what it takes for both legs to reach them
    let ankle_n = [q.n("ffx"), -q.n("ffy") - 1.8, q.num_or("fzz", 2.4)];
    let ankle_f = [q.n("fbx"), -q.n("fby") - 1.8, q.num_or("bzz", -2.4)];
    let mut pelvis = [lean * 0.2, M.pelvis - q.n("crouch"), 0.0];
    let hip_at = |pelvis: V3, s: f64| add(pelvis, mv(rp, [0.0, -M.hip_down, s * M.hip_out]));
    let max_leg = (M.thigh + M.shin) * 0.995;
    for (s, a) in [(1.0, ankle_n), (-1.0, ankle_f)] {
        let h = hip_at(pelvis, s);
        let dx = h[0] - a[0];
        let dz = h[2] - a[2];
        let flat = dx * dx + dz * dz;
        if flat < max_leg * max_leg {
            let top = a[1] + (max_leg * max_leg - flat).sqrt();
            if h[1] > top {
                pelvis = [pelvis[0], pelvis[1] - (h[1] - top), pelvis[2]];
            }
        }
    }
    let waist = add(pelvis, [js::sin(tilt * 0.45) * M.spine1, js::cos(tilt * 0.45) * M.spine1, 0.0]);
    let chest = add(waist, [js::sin(tilt) * M.spine2, js::cos(tilt) * M.spine2, 0.0]);
    let neck = add(chest, mv(rc, [0.0, M.neck_up, 0.0]));
    // the head keeps looking where he's going
    let head_turn = M.turn * 0.9 + (turn - M.turn) * 0.35;
    let nod = tilt * 0.35 + q.num_or("hy", 0.0) * 7.0 * DEG;
    let roll = q.num_or("hx", 0.0) * 7.0 * DEG;
    let rh = mm(rot_z(-nod - roll), rot_y(-head_turn));
    let head = add(neck, mv(rh, [0.15, M.head_up, 0.0]));
    // the arms: shoulders reach a little towards a far hand
    let pick = |s: f64, target: V3| {
        let base = add(chest, mv(rc, [0.0, M.shoulder_up, s * M.shoulder_out]));
        let to = sub(target, base);
        let d = len(to);
        add(base, mul(unit(to), js::min(1.8, js::max(0.0, d - 11.0) * 0.35)))
    };
    let near_t = [q.n("fx"), -q.n("fy"), near_z];
    let far_t = if two {
        let wt = w.unwrap().two.unwrap_or(f64::NAN);
        [q.n("fx") + axis[0] * wt, -q.n("fy") + axis[1] * wt, near_z + axis[2] * wt]
    } else {
        [q.n("bx"), -q.n("by"), q.num_or("bz", if q.flag("armsFront") { 5.5 } else { -4.5 })]
    };
    let s_n = pick(1.0, near_t);
    let s_f = pick(-1.0, far_t);
    let pole = |s: f64, t: V3, shoulder: V3, hold: Option<V3>| -> V3 {
        // elbows hang down and back; overhead they go out and forward
        let up = clamp01((t[1] - shoulder[1] + 2.0) / 10.0);
        let base = [-0.55 + up * 1.1, -1.0 + up * 0.9, s * (0.45 + up * 0.5)];
        let Some(hold) = hold else { return base };
        // holding something, the forearm wants to meet the handle side on: try round the circle, keep the best
        let u = unit(sub(t, shoulder));
        let mut best = base;
        let mut score = f64::INFINITY;
        for i in 0..16 {
            let a = (i as f64 / 16.0) * PI * 2.0;
            let x = unit(cross(u, [0.3, 1.0, 0.2]));
            let y = cross(u, x);
            let v = add(mul(x, js::cos(a)), mul(y, js::sin(a)));
            let aa = ik(shoulder, t, M.upper, M.fore, v);
            let f = unit(sub(aa.end, aa.joint));
            let cost = dot(f, hold).abs() * 0.7 + (1.0 - dot(unit(base), v)) * 0.55;
            if cost < score {
                score = cost;
                best = v;
            }
        }
        best
    };
    let hold_n = w.map(|w| if w.across { side } else { axis });
    let hold_f = if two {
        Some(if w.unwrap().across { side } else { axis })
    } else if ow.is_some() {
        let sb = q.num_or("sb", PI);
        Some([js::cos(sb), -js::sin(sb), 0.0])
    } else {
        None
    };
    let arm_n = ik(s_n, near_t, M.upper, M.fore, pole(1.0, near_t, s_n, hold_n));
    let arm_f = ik(s_f, far_t, M.upper, M.fore, pole(-1.0, far_t, s_f, hold_f));
    // the legs: knees forward, a little out
    let knee_pole = |s: f64| mv(rp, [1.0, 0.0, s * 0.35]);
    let hip_n = hip_at(pelvis, 1.0);
    let hip_f = hip_at(pelvis, -1.0);
    let leg_n = ik(hip_n, ankle_n, M.thigh, M.shin, knee_pole(1.0));
    let leg_f = ik(hip_f, ankle_f, M.thigh, M.shin, knee_pole(-1.0));
    let foot_dir = |s: f64| {
        let t = hip_turn * 0.6 + s * 8.0 * DEG;
        [js::cos(t), 0.0, js::sin(t)]
    };
    let fd_n = foot_dir(1.0);
    let fd_f = foot_dir(-1.0);
    let b = [
        Fr { t: pelvis, r: rp },
        Fr { t: waist, r: mm(rot_z(-tilt * 0.6), rot_y(-(turn + hip_turn) / 2.0)) },
        Fr { t: chest, r: rc },
        Fr { t: head, r: rh },
        Fr { t: neck, r: rh },
        bone_frame(s_n, arm_n.joint, arm_n.v),
        bone_frame(arm_n.joint, arm_n.end, arm_n.v),
        bone_frame(s_f, arm_f.joint, arm_f.v),
        bone_frame(arm_f.joint, arm_f.end, arm_f.v),
        bone_frame(hip_n, leg_n.joint, leg_n.v),
        bone_frame(leg_n.joint, leg_n.end, leg_n.v),
        bone_frame(hip_f, leg_f.joint, leg_f.v),
        bone_frame(leg_f.joint, leg_f.end, leg_f.v),
        Fr { t: leg_n.end, r: mm(rot_y(-js::atan2(fd_n[2], fd_n[0])), rot_z(if q.flag("toeF") { -55.0 * DEG } else { 0.0 })) },
        Fr { t: leg_f.end, r: mm(rot_y(-js::atan2(fd_f[2], fd_f[0])), rot_z(if q.flag("toeB") { -55.0 * DEG } else { 0.0 })) },
    ];
    Solved { b, w, ow, q, axis, side, arm_n, arm_f, leg_n, leg_f, s_n, s_f, hip_n, hip_f }
}

// ---- drawing: every part goes through one depth buffer
const BW: i64 = 300;
const BH: i64 = 240;
const OX: i64 = 150;
const OY: i64 = 180;
const GRID: usize = (BW * BH) as usize;

static LIGHT: LazyLock<V3> = LazyLock::new(|| unit([-0.55, 0.72, 0.5]));

struct Grid {
    zb: Vec<f32>,
    tone: Vec<f32>,
    part: Vec<i8>,
    mat: Vec<i8>,
    fr: Vec<i8>,
    col: Vec<u32>,
    tones: Vec<u8>,
    marks: Vec<u32>,
    ringed: Vec<bool>,
    touched: Vec<usize>,
    clip_body: bool,
    clip_weapon: bool,
    cur_frame: i8,
    only_part: i8,
}

impl Grid {
    fn new() -> Grid {
        Grid {
            zb: vec![0.0; GRID],
            tone: vec![0.0; GRID],
            part: vec![0; GRID],
            mat: vec![0; GRID],
            fr: vec![0; GRID],
            col: vec![0; GRID],
            tones: vec![0; GRID],
            marks: vec![0; GRID],
            ringed: vec![false; GRID],
            touched: Vec::new(),
            clip_body: false,
            clip_weapon: false,
            cur_frame: 0,
            only_part: 0,
        }
    }
    /// Clear what an interrupted render left behind, the way `finish` does after a clean one.
    fn reset(&mut self) {
        for &i in &self.touched {
            self.part[i] = 0;
        }
        self.touched.clear();
        self.clip_body = false;
        self.clip_weapon = false;
        self.only_part = 0;
    }
    /// Part at an index that may be outside the grid (None = undefined).
    #[inline]
    fn part_at(&self, j: i64) -> Option<i8> {
        if j < 0 || j >= GRID as i64 {
            None
        } else {
            Some(self.part[j as usize])
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn plot(&mut self, i: i64, z: f64, tone: f64, part: i8, mat: i8, color: u32) {
        if self.only_part != 0 && part != self.only_part {
            return;
        }
        // writes outside the typed arrays are dropped in JS
        if i < 0 || i >= GRID as i64 {
            return;
        }
        let i = i as usize;
        if self.part[i] == 0 {
            self.touched.push(i);
        } else if z <= self.zb[i] as f64 {
            return;
        }
        self.zb[i] = z as f32;
        self.tone[i] = tone as f32;
        self.part[i] = part;
        self.mat[i] = mat;
        self.fr[i] = self.cur_frame;
        self.col[i] = color;
    }
    fn sphere(&mut self, c: V3, r: f64, part: i8, mat: i8) {
        let x0 = (c[0] - r).floor();
        let x1 = (c[0] + r).ceil();
        let y0 = (c[1] - r).floor();
        let y1 = (c[1] + r).ceil();
        let light = *LIGHT;
        let mut wy = y0;
        while wy <= y1 {
            let mut wx = x0;
            while wx <= x1 {
                let dx = wx - c[0];
                let dy = wy - c[1];
                let d2 = dx * dx + dy * dy;
                if !(d2 > r * r || (self.clip_body && wy < 1.5)) {
                    let dz = (r * r - d2).sqrt();
                    let n = [dx / r, dy / r, dz / r];
                    let i = (OY - wy as i64) * BW + (OX + wx as i64);
                    self.plot(i, c[2] + dz, dot(n, light), part, mat, 0);
                }
                wx += 1.0;
            }
            wy += 1.0;
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn sweep(&mut self, a: V3, b: V3, ra: f64, rb: f64, part: i8, mat: i8, bulge: f64) {
        let n = js::max(2.0, (len(sub(b, a)) / 0.4).ceil());
        let mut k = 0.0;
        while k <= n {
            let u = k / n;
            self.sphere(add(a, mul(sub(b, a), u)), ra + (rb - ra) * u + bulge * js::sin(u * PI), part, mat);
            k += 1.0;
        }
    }
    // an ellipsoid with radii r along the axes of frame R, seen along z
    fn ellipsoid(&mut self, c: V3, rm: M3, r: V3, part: i8, mat: i8) {
        let big = js::max_n(&r);
        let x0 = (c[0] - big).floor();
        let x1 = (c[0] + big).ceil();
        let y0 = (c[1] - big).floor();
        let y1 = (c[1] + big).ceil();
        let d = [1.0 / (r[0] * r[0]), 1.0 / (r[1] * r[1]), 1.0 / (r[2] * r[2])];
        // A = R diag(D) R^T
        let mut a = [0.0; 9];
        for i in 0..3 {
            for j in 0..3 {
                a[i * 3 + j] = rm[i * 3] * d[0] * rm[j * 3] + rm[i * 3 + 1] * d[1] * rm[j * 3 + 1] + rm[i * 3 + 2] * d[2] * rm[j * 3 + 2];
            }
        }
        let light = *LIGHT;
        let mut wy = y0;
        while wy <= y1 {
            let mut wx = x0;
            while wx <= x1 {
                if !(self.clip_body && wy < 1.5) {
                    let dx = wx - c[0];
                    let dy = wy - c[1];
                    let qa = a[8];
                    let qb = 2.0 * (a[2] * dx + a[5] * dy);
                    let qc = a[0] * dx * dx + 2.0 * a[1] * dx * dy + a[4] * dy * dy - 1.0;
                    let disc = qb * qb - 4.0 * qa * qc;
                    if disc >= 0.0 {
                        let dz = (-qb + disc.sqrt()) / (2.0 * qa);
                        let n = unit([a[0] * dx + a[1] * dy + a[2] * dz, a[3] * dx + a[4] * dy + a[5] * dz, a[6] * dx + a[7] * dy + a[8] * dz]);
                        self.plot((OY - wy as i64) * BW + (OX + wx as i64), c[2] + dz, dot(n, light), part, mat, 0);
                    }
                }
                wx += 1.0;
            }
            wy += 1.0;
        }
    }
}

thread_local! {
    static GRID_STATE: RefCell<Grid> = RefCell::new(Grid::new());
    static CACHE: RefCell<HashMap<String, Arc<Posed>>> = RefCell::new(HashMap::new());
}

// parts: each has its own number, so edges between them can be seen
#[allow(non_snake_case, non_upper_case_globals, dead_code)]
mod PART {
    pub const pelvis: i8 = 1;
    pub const waist: i8 = 2;
    pub const chest: i8 = 3;
    pub const neck: i8 = 4;
    pub const head: i8 = 5;
    pub const face: i8 = 6;
    pub const upperN: i8 = 7;
    pub const elbowN: i8 = 8;
    pub const foreN: i8 = 9;
    pub const handN: i8 = 10;
    pub const upperF: i8 = 11;
    pub const elbowF: i8 = 12;
    pub const foreF: i8 = 13;
    pub const handF: i8 = 14;
    pub const thighN: i8 = 15;
    pub const kneeN: i8 = 16;
    pub const shinN: i8 = 17;
    pub const footN: i8 = 18;
    pub const thighF: i8 = 19;
    pub const kneeF: i8 = 20;
    pub const shinF: i8 = 21;
    pub const footF: i8 = 22;
    pub const weapon: i8 = 23;
    pub const offWeapon: i8 = 24;
}
const PART_NAMES: [&str; 24] = [
    "pelvis", "waist", "chest", "neck", "head", "face", "upperN", "elbowN", "foreN", "handN", "upperF", "elbowF", "foreF", "handF",
    "thighN", "kneeN", "shinN", "footN", "thighF", "kneeF", "shinF", "footF", "weapon", "offWeapon",
];

fn draw_body(g: &mut Grid, s: &Solved) {
    let b = &s.b;
    g.cur_frame = F_PELVIS as i8;
    g.ellipsoid(add(b[F_PELVIS].t, mv(b[F_PELVIS].r, [0.0, -0.2, 0.0])), b[F_PELVIS].r, [2.9, 2.6, 4.2], PART::pelvis, 0);
    g.cur_frame = F_WAIST as i8;
    g.sweep(b[F_PELVIS].t, b[F_CHEST].t, 3.0, 3.3, PART::waist, 1, 0.0);
    g.cur_frame = F_CHEST as i8;
    g.ellipsoid(add(b[F_CHEST].t, mv(b[F_CHEST].r, [0.2, 0.9, 0.0])), b[F_CHEST].r, [3.4, 4.2, 5.5], PART::chest, 0);
    g.cur_frame = F_NECK as i8;
    g.sweep(b[F_NECK].t, add(b[F_NECK].t, mv(b[F_HEAD].r, [0.0, 1.6, 0.0])), 1.25, 1.15, PART::neck, 1, 0.0);
    g.cur_frame = F_HEAD as i8;
    g.ellipsoid(b[F_HEAD].t, b[F_HEAD].r, [3.0, 3.3, 2.8], PART::head, 0);
    g.ellipsoid(add(b[F_HEAD].t, mv(b[F_HEAD].r, [0.85, -0.45, 0.0])), b[F_HEAD].r, [2.4, 2.7, 2.35], PART::face, 0);
    #[allow(clippy::too_many_arguments)]
    fn arm(g: &mut Grid, a: &Ik, sh: V3, up: i8, el: i8, fo: i8, ha: i8, fu: usize, ff: usize) {
        g.cur_frame = fu as i8;
        g.sphere(sh, 2.5, up, 0);
        g.sweep(sh, a.joint, 2.1, 1.6, up, 0, 0.0);
        g.sphere(a.joint, 1.45, el, 1);
        g.cur_frame = ff as i8;
        g.sweep(a.joint, a.end, 1.6, 1.2, fo, 0, 0.15);
        g.sphere(a.end, 1.9, ha, 0);
    }
    arm(g, &s.arm_n, s.s_n, PART::upperN, PART::elbowN, PART::foreN, PART::handN, F_UPPER_N, F_FORE_N);
    arm(g, &s.arm_f, s.s_f, PART::upperF, PART::elbowF, PART::foreF, PART::handF, F_UPPER_F, F_FORE_F);
    #[allow(clippy::too_many_arguments)]
    fn leg(g: &mut Grid, b: &[Fr; 15], l: &Ik, hip: V3, th: i8, kn: i8, sh: i8, fo: i8, ft: usize, fs: usize, ffoot: usize) {
        g.cur_frame = ft as i8;
        g.sweep(hip, l.joint, 3.2, 2.2, th, 0, 0.0);
        g.sphere(l.joint, 1.9, kn, 1);
        g.cur_frame = fs as i8;
        g.sweep(l.joint, l.end, 2.15, 1.4, sh, 0, 0.4);
        g.cur_frame = ffoot as i8;
        let r = b[ffoot].r;
        let a = b[ffoot].t;
        g.sweep(add(a, mv(r, [-1.5, -0.6, 0.0])), add(a, mv(r, [4.6, -1.1, 0.0])), 1.7, 1.25, fo, 0, 0.0);
    }
    leg(g, b, &s.leg_n, s.hip_n, PART::thighN, PART::kneeN, PART::shinN, PART::footN, F_THIGH_N, F_SHIN_N, F_FOOT_N);
    leg(g, b, &s.leg_f, s.hip_f, PART::thighF, PART::kneeF, PART::shinF, PART::footF, F_THIGH_F, F_SHIN_F, F_FOOT_F);
}

// ---- what they hold: drawn along the handle from the fist, through the same depth buffer
#[derive(Clone, Copy)]
struct Along {
    h: V3,
    axis: V3,
    side: V3,
    n: V3,
    part: i8,
}
impl Along {
    fn new(h: V3, axis: V3, side: V3, part: i8) -> Along {
        Along { h, axis, side, n: cross(axis, side), part }
    }
    /// `T(i, k, c, lift = 0)`
    fn t(&self, g: &mut Grid, i: f64, k: f64, c: u32, lift: f64) {
        let (h, ax, sd, n) = (self.h, self.axis, self.side, self.n);
        let x = h[0] + ax[0] * i + sd[0] * k + n[0] * lift;
        let y = h[1] + ax[1] * i + sd[1] * k + n[1] * lift;
        let z = h[2] + ax[2] * i + sd[2] * k + n[2] * lift;
        let wx = js::round(x);
        let wy = js::round(y);
        if g.clip_weapon && wy < 0.0 {
            return;
        }
        let idx = (OY as f64 - wy) * BW as f64 + (OX as f64 + wx);
        if idx < 0.0 || idx >= GRID as f64 || idx.is_nan() {
            return;
        }
        g.cur_frame = -1;
        g.plot(idx as i64, z + 0.05, 2.0, self.part, 2, c);
    }
    /// `T.at(i, k)`
    fn at(&self, i: f64, k: f64) -> V3 {
        let (h, ax, sd) = (self.h, self.axis, self.side);
        [h[0] + ax[0] * i + sd[0] * k, h[1] + ax[1] * i + sd[1] * k, h[2] + ax[2] * i + sd[2] * k]
    }
}

struct Steel {
    hi: u32,
    a: u32,
    b: u32,
    d: u32,
    gold: u32,
    gold_d: u32,
    grip: u32,
    grip_d: u32,
    wood: u32,
    wood_d: u32,
    dark: u32,
    dark_d: u32,
    olive: u32,
    olive_a: u32,
    olive_d: u32,
}
static STEEL: LazyLock<Steel> = LazyLock::new(|| Steel {
    hi: hex("#ffffff"),
    a: hex("#e8edf6"),
    b: hex("#a4afc6"),
    d: hex("#68748f"),
    gold: hex("#ffd84a"),
    gold_d: hex("#b8862a"),
    grip: hex("#7a3a2a"),
    grip_d: hex("#4a2018"),
    wood: hex("#8a5a32"),
    wood_d: hex("#5a3820"),
    dark: hex("#3a3448"),
    dark_d: hex("#262033"),
    olive: hex("#58663f"),
    olive_a: hex("#7d8c58"),
    olive_d: hex("#3a4529"),
});

/// `for (let v = from; v <= to; v += step) f(v)` with JS float accumulation.
#[inline]
fn steps(from: f64, to: f64, step: f64, mut f: impl FnMut(f64)) {
    let mut v = from;
    while v <= to {
        f(v);
        v += step;
    }
}

fn blade(g: &mut Grid, t: &Along, from: f64, length: f64, w: f64) {
    let s = &*STEEL;
    steps(from, from + length + 0.01, 0.4, |i| {
        let r = i - from;
        let wd = if r > length - 5.0 { js::max(0.0, ((length - r) / 5.0) * w) } else { w };
        steps(-wd, wd + 0.01, 0.4, |k| t.t(g, i, k, if k < -w * 0.4 { s.hi } else if k > w * 0.4 { s.d } else { s.a }, 0.0));
    });
}
#[allow(clippy::too_many_arguments)]
fn haft(g: &mut Grid, t: &Along, from: f64, to: f64, a: u32, d: u32, r: f64) {
    steps(from, to, 0.4, |i| steps(-r, r + 0.01, 0.4, |k| t.t(g, i, k, if k > 0.1 { d } else { a }, 0.0)));
}

/// A weapon: `{ two (where the other hand goes), across (the handle lies across its length), draw }`.
pub struct Weapon {
    pub name: &'static str,
    pub two: Option<f64>,
    pub across: bool,
    draw: fn(&mut Grid, &Along, &Pose, V3),
}

fn draw_sword(g: &mut Grid, t: &Along, q: &Pose, _: V3) {
    let s = &*STEEL;
    let end = if q.flag("two") { -6.5 } else { -2.6 };
    haft(g, t, end, 2.2, s.grip, s.grip_d, 0.8);
    steps(-1.4, 1.4, 0.4, |k| t.t(g, end - 0.4, k, s.gold, 0.0));
    steps(-4.6, 4.6, 0.4, |k| {
        t.t(g, 2.6, k, if k.abs() > 3.8 { s.gold_d } else { s.gold }, 0.0);
        t.t(g, 3.0, k, s.gold_d, 0.0);
    });
    blade(g, t, 3.2, 25.0, 2.2);
}
fn draw_greatsword(g: &mut Grid, t: &Along, _: &Pose, _: V3) {
    let s = &*STEEL;
    haft(g, t, -7.2, 2.2, s.grip, s.grip_d, 0.8);
    steps(-1.8, 1.8, 0.4, |k| t.t(g, -7.6, k, s.gold, 0.0));
    steps(-6.6, 6.6, 0.4, |k| {
        t.t(g, 2.6, k, if k.abs() > 5.6 { s.gold_d } else { s.gold }, 0.0);
        t.t(g, 3.0, k, s.gold_d, 0.0);
    });
    blade(g, t, 3.2, 31.0, 3.0);
    steps(4.0, 28.0, 0.4, |i| t.t(g, i, 0.0, s.b, 0.0));
}
fn draw_dagger(g: &mut Grid, t: &Along, _: &Pose, _: V3) {
    let s = &*STEEL;
    haft(g, t, -2.4, 1.8, s.grip, s.grip_d, 0.8);
    steps(-2.6, 2.6, 0.4, |k| t.t(g, 2.2, k, s.gold_d, 0.0));
    blade(g, t, 2.6, 10.0, 1.3);
}
fn draw_spear(g: &mut Grid, t: &Along, _: &Pose, _: V3) {
    let s = &*STEEL;
    haft(g, t, -18.0, 36.0, s.wood, s.wood_d, 0.5);
    blade(g, t, 36.0, 11.0, 2.0);
    steps(-2.4, 2.4, 0.4, |k| t.t(g, 36.0, k, s.gold_d, 0.0));
}
fn draw_hammer(g: &mut Grid, t: &Along, _: &Pose, _: V3) {
    let s = &*STEEL;
    for lift in [-0.8, 0.0, 0.8] {
        steps(-10.0, 18.0, 0.4, |i| steps(-0.8, 0.81, 0.4, |k| t.t(g, i, k, if k > 0.1 { s.wood_d } else { s.wood }, lift)));
    }
    // the head is a block: its two faces, and the steel between them
    steps(18.0, 28.0, 0.4, |i| {
        steps(-9.0, 9.0, 0.4, |k| {
            let face = if k.abs() > 7.4 {
                if k < 0.0 { s.a } else { s.d }
            } else if i < 20.0 {
                s.hi
            } else if i > 26.4 {
                s.d
            } else if k.abs() < 2.0 {
                s.gold
            } else {
                s.b
            };
            t.t(g, i, k, face, 4.5);
            t.t(g, i, k, face, -4.5);
            if i < 18.4 || i > 27.6 || k.abs() > 8.6 {
                steps(-4.0, 4.0, 0.4, |l| t.t(g, i, k, if k < 0.0 { s.a } else if i > 27.6 { s.d } else { s.b }, l));
            }
        })
    });
}
fn draw_scythe(g: &mut Grid, t: &Along, _: &Pose, _: V3) {
    let s = &*STEEL;
    haft(g, t, -16.0, 31.0, s.dark, s.dark_d, 0.5);
    steps(0.0, 28.0, 0.4, |j| {
        let u = j / 28.0;
        let w = 3.2 * (1.0 - u) + 0.3;
        let b = 31.5 - u * u * 12.0;
        steps(-w, w, 0.4, |k| t.t(g, b + k, j + 0.8, if k > w * 0.3 { s.hi } else if k < -w * 0.4 { s.d } else { s.b }, 0.0));
    });
}
fn draw_claw(g: &mut Grid, t: &Along, _: &Pose, _: V3) {
    let s = &*STEEL;
    for q0 in [-2.4, 0.0, 2.4] {
        steps(2.0, 9.5, 0.4, |i| {
            let u = (i - 2.0) / 7.5;
            let k = q0 + u * u * 1.8;
            t.t(g, i, k, if u > 0.55 { s.hi } else { s.a }, 0.0);
            if u < 0.6 {
                t.t(g, i, k + 0.8, s.d, 0.0);
            }
        });
    }
}
fn draw_bow(g: &mut Grid, t: &Along, q: &Pose, off: V3) {
    let s = &*STEEL;
    steps(-1.0, 1.001, 0.025, |u| {
        let k = u * 17.0;
        let i = 6.0 * (1.0 - u * u) - 1.0;
        t.t(g, i, k, if u.abs() > 0.85 { s.gold_d } else { s.wood }, 0.0);
        t.t(g, i + 0.8, k, s.wood_d, 0.0);
    });
    let tip_a = t.at(-1.0, -17.0);
    let tip_b = t.at(-1.0, 17.0);
    let mid = if q.flag("pull") { off } else { t.at(-1.0, 0.0) };
    let line = |g: &mut Grid, a: V3, b: V3, c: u32| {
        let n = js::max(2.0, (len(sub(b, a)) / 0.4).ceil());
        let mut k = 0.0;
        while k <= n {
            let p = add(a, mul(sub(b, a), k / n));
            let wx = js::round(p[0]);
            let wy = js::round(p[1]);
            let idx = (OY as f64 - wy) * BW as f64 + (OX as f64 + wx);
            g.cur_frame = -1;
            if idx.is_finite() {
                g.plot(idx as i64, p[2] + 0.05, 2.0, PART::weapon, 2, c);
            }
            k += 1.0;
        }
    };
    line(g, tip_a, mid, s.a);
    line(g, tip_b, mid, s.a);
    if q.flag("nocked") {
        let nock = mid;
        let tip = t.at(13.0, 0.0);
        line(g, nock, tip, s.wood);
        steps(9.0, 13.0, 0.4, |i| steps(-(13.0 - i) * 0.45, (13.0 - i) * 0.45, 0.4, |k| t.t(g, i, k, s.hi, 0.0)));
    }
}
fn draw_pistol(g: &mut Grid, t: &Along, _: &Pose, _: V3) {
    let s = &*STEEL;
    steps(-1.0, 9.5, 0.4, |i| steps(-4.2, -2.4, 0.4, |k| t.t(g, i, k, if k < -3.6 { s.a } else if k > -2.9 { s.d } else { s.b }, 0.0)));
    steps(-1.2, 1.2, 0.4, |i| steps(-2.4, 2.4, 0.4, |k| t.t(g, i, k, s.grip_d, 0.0)));
    t.t(g, 9.0, -4.6, s.hi, 0.0);
}
fn draw_launcher(g: &mut Grid, t: &Along, _: &Pose, _: V3) {
    let s = &*STEEL;
    steps(-14.0, 22.0, 0.4, |i| {
        steps(-6.0, -1.0, 0.4, |k| {
            t.t(g, i, k, if k < -4.8 { s.olive_a } else if k > -2.2 { s.olive_d } else if (i - 3.0).abs() < 1.4 { s.gold } else { s.olive }, 0.0)
        })
    });
    steps(-6.8, -0.2, 0.4, |k| {
        t.t(g, 22.4, k, s.b, 0.0);
        t.t(g, -14.4, k, s.d, 0.0);
    });
}
fn draw_handle(g: &mut Grid, t: &Along, _: &Pose, _: V3) {
    let s = &*STEEL;
    haft(g, t, -2.6, 6.0, s.grip, s.grip_d, 0.8);
    steps(-1.6, 1.6, 0.4, |k| {
        t.t(g, -3.0, k, s.gold, 0.0);
        t.t(g, 6.4, k, s.gold, 0.0);
    });
}

/// `WEAPONS`, in JS order. The fist is at i = 0; `two` is where the other hand goes.
pub static WEAPONS: [Weapon; 11] = [
    Weapon { name: "sword", two: Some(-4.4), across: false, draw: draw_sword },
    Weapon { name: "greatsword", two: Some(-4.8), across: false, draw: draw_greatsword },
    Weapon { name: "dagger", two: None, across: false, draw: draw_dagger },
    Weapon { name: "spear", two: Some(-12.0), across: false, draw: draw_spear },
    Weapon { name: "hammer", two: Some(-7.0), across: false, draw: draw_hammer },
    Weapon { name: "scythe", two: Some(-11.0), across: false, draw: draw_scythe },
    Weapon { name: "claw", two: None, across: false, draw: draw_claw },
    Weapon { name: "bow", two: None, across: true, draw: draw_bow },
    Weapon { name: "pistol", two: None, across: true, draw: draw_pistol },
    Weapon { name: "launcher", two: Some(-9.0), across: false, draw: draw_launcher },
    Weapon { name: "handle", two: None, across: false, draw: draw_handle },
];

/// The pixels of a pose, in local space with the feet at (0, 0).
#[derive(Clone, Debug, Default)]
pub struct Posed {
    pub n: usize,
    pub xs: Vec<i32>,
    pub ys: Vec<i32>,
    pub color: Vec<u32>,
    /// which pixel of the standing 24 x 38 character each came from (-1: none)
    pub src: Vec<i32>,
    pub ink: Vec<u8>,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub z: f64,
}

static PAL_C: LazyLock<[u32; 10]> = LazyLock::new(|| {
    let c = |ch| super::actor::pal_color(super::actor::DUMMY_PAL, ch);
    [c('k'), c('A'), c('B'), c('C'), c('D'), c('E'), c('F'), c('G'), c('J'), c('m')]
});

// ---- flat tones, seams, and one clean ink line
fn finish(g: &mut Grid, s: &Solved, rest: &[Fr; 15]) -> Posed {
    let p = &*PAL_C;
    let (ink, seam, mark) = (p[0], p[8], p[9]);
    let shell = [p[1], p[2], p[3], p[4]];
    let core = [p[5], p[6], p[7], p[7]];
    let dim = |part: i8| -> u8 { u8::from((PART::upperF..=PART::handF).contains(&part) || (PART::thighF..=PART::footF).contains(&part)) };
    let tone_of = |v: f64, part: i8| -> u8 {
        let t: u8 = if v > 0.8 { 0 } else if v > 0.42 { 1 } else if v > 0.08 { 2 } else { 3 };
        (t + dim(part)).min(3)
    };
    let touched = std::mem::take(&mut g.touched);
    for &i in &touched {
        g.tones[i] = tone_of(g.tone[i] as f64, g.part[i]);
    }
    // a lone pixel of a tone, with no neighbour like it on the same part, takes its neighbours' tone
    for &i in &touched {
        if g.mat[i] == 2 {
            continue;
        }
        let t = g.tones[i];
        let mut votes = [0u32; 4];
        let mut same = false;
        for d in [-1, 1, -BW, BW] {
            let j = i as i64 + d;
            match g.part_at(j) {
                Some(pj) if pj == g.part[i] => {}
                _ => continue,
            }
            let u = g.tones[j as usize];
            votes[u as usize] += 1;
            if u == t {
                same = true;
            }
        }
        if !same && votes.iter().any(|&v| v > 0) {
            let m = *votes.iter().max().unwrap();
            g.tones[i] = votes.iter().position(|&v| v == m).unwrap() as u8;
        }
    }
    for &i in &touched {
        if g.mat[i] == 2 {
            continue;
        }
        g.col[i] = (if g.mat[i] == 1 { core } else { shell })[g.tones[i] as usize];
    }
    // where two parts meet: a soft seam if they touch, ink if one stands in front of the other
    let mut marked: Vec<usize> = Vec::new();
    for &i in &touched {
        for d in [1, BW] {
            let j = i as i64 + d;
            let Some(pj) = g.part_at(j) else { continue };
            let j = j as usize;
            if pj == 0 || pj == g.part[i] {
                continue;
            }
            let far = if (g.zb[i] as f64) < g.zb[j] as f64 { i } else { j };
            let dz = (g.zb[i] as f64 - g.zb[j] as f64).abs();
            let steel = g.mat[i] == 2 || g.mat[j] == 2;
            if g.mat[far] == 2 && dz < 1.0 {
                continue;
            }
            let is_ink = steel || dz > 2.2;
            if is_ink {
                if g.marks[far] == 0 {
                    marked.push(far);
                }
                g.marks[far] = ink;
            } else if g.marks[far] == 0 {
                marked.push(far);
                g.marks[far] = seam;
            }
        }
    }
    for &i in &marked {
        g.col[i] = g.marks[i];
        g.marks[i] = 0;
    }
    // the mark on his chest, when it's facing us
    let b = &s.b;
    let chest_at = add(b[F_CHEST].t, mv(b[F_CHEST].r, [3.0, 1.6, -1.8]));
    if mv(b[F_CHEST].r, [1.0, 0.0, 0.0])[2] > 0.15 {
        let i = (OY as f64 - js::round(chest_at[1])) * BW as f64 + (OX as f64 + js::round(chest_at[0]));
        if i >= 0.0 && i < GRID as f64 && g.part[i as usize] == PART::chest {
            g.col[i as usize] = mark;
        }
    }
    // the outline, and everything into a small list of pixels
    let mut ring: Vec<(usize, usize)> = Vec::new();
    for &i in &touched {
        for d in [-1, 1, -BW, BW] {
            let j = i as i64 + d;
            if g.part_at(j) == Some(0) && !g.ringed[j as usize] {
                g.ringed[j as usize] = true;
                ring.push((j as usize, i));
            }
        }
    }
    let n = touched.len() + ring.len();
    let mut out = Posed {
        n,
        xs: Vec::with_capacity(n),
        ys: Vec::with_capacity(n),
        color: Vec::with_capacity(n),
        src: Vec::with_capacity(n),
        ink: Vec::with_capacity(n),
        ..Posed::default()
    };
    let src_for = |g: &Grid, i: usize| -> i32 {
        let f = g.fr[i];
        if f < 0 {
            return -1;
        }
        let a = b[f as usize];
        let r0 = rest[f as usize];
        let wx = (i as i64 % BW - OX) as f64;
        let wy = (OY - i as i64 / BW) as f64;
        let pp = [wx, wy, g.zb[i] as f64];
        let lp = tv(a.r, sub(pp, a.t));
        let rp = add(r0.t, mv(r0.r, lp));
        let c = js::round(rp[0]) + 12.0;
        let r = 38.0 - js::round(rp[1]);
        if c < 0.0 || r < 0.0 || c >= W0 as f64 || r >= H0 as f64 {
            -1
        } else {
            (r * W0 as f64 + c) as i32
        }
    };
    let (mut x0, mut y0, mut x1, mut y1) = (1e9f64, 1e9f64, -1e9f64, -1e9f64);
    let mut push = |out: &mut Posed, i: usize, c: u32, s: i32, is_ink: bool| {
        let x = (i as i64 % BW - OX) as i32;
        let y = (i as i64 / BW - OY) as i32;
        out.xs.push(x);
        out.ys.push(y);
        out.color.push(c);
        out.src.push(s);
        out.ink.push(u8::from(is_ink));
        let (xf, yf) = (x as f64, y as f64);
        if xf < x0 {
            x0 = xf;
        }
        if xf > x1 {
            x1 = xf;
        }
        if yf < y0 {
            y0 = yf;
        }
        if yf > y1 {
            y1 = yf;
        }
    };
    for &i in &touched {
        let c = g.col[i];
        push(&mut out, i, c, src_for(g, i), c == ink);
    }
    for &(j, i) in &ring {
        push(&mut out, j, ink, src_for(g, i), true);
        g.ringed[j] = false;
    }
    let mut zs = 0.0;
    for &i in &touched {
        zs += g.zb[i] as f64;
    }
    out.x0 = x0;
    out.y0 = y0;
    out.x1 = x1;
    out.y1 = y1;
    out.z = if touched.is_empty() { 0.0 } else { zs / touched.len() as f64 };
    for &i in &touched {
        g.part[i] = 0;
    }
    let mut touched = touched;
    touched.clear();
    g.touched = touched;
    out
}

// the whole figure turned about the vertical through the feet
fn turn_all(s: &mut Solved, a: f64) {
    let r = rot_y(-a);
    let p = |v: V3| mv(r, v);
    for f in s.b.iter_mut() {
        f.t = p(f.t);
        f.r = mm(r, f.r);
    }
    for a in [&mut s.arm_n, &mut s.arm_f, &mut s.leg_n, &mut s.leg_f] {
        a.joint = p(a.joint);
        a.end = p(a.end);
    }
    s.s_n = p(s.s_n);
    s.s_f = p(s.s_f);
    s.hip_n = p(s.hip_n);
    s.hip_f = p(s.hip_f);
    s.axis = p(s.axis);
    s.side = p(s.side);
}

static REST_FRAMES: LazyLock<[Fr; 15]> = LazyLock::new(|| solve(&Pose::new()).b);

fn whole_turn(q: &Pose) -> f64 {
    q.num_or("yaw", 0.0) + (if q.get("face") == Some(PV::Num(-1.0)) { PI } else { 0.0 })
}

fn render(g: &mut Grid, pose: &Pose) -> Posed {
    let mut s = solve(pose);
    let whole = whole_turn(&s.q);
    let turned = whole != 0.0 && !whole.is_nan();
    if turned {
        turn_all(&mut s, whole);
    }
    let air = s.q.num_or("y", 0.0) < -0.5;
    g.clip_body = !air;
    g.clip_weapon = !air;
    draw_body(g, &s);
    g.clip_body = false;
    if let Some(w) = s.w {
        (w.draw)(g, &Along::new(s.arm_n.end, s.axis, s.side, PART::weapon), &s.q, s.arm_f.end);
    }
    if let Some(ow) = s.ow {
        let sb = s.q.num_or("sb", PI);
        let mut ax = [js::cos(sb), -js::sin(sb), 0.0];
        let mut sd = [-js::sin(sb), -js::cos(sb), 0.0];
        if turned {
            let r = rot_y(-whole);
            ax = mv(r, ax);
            sd = mv(r, sd);
        }
        (ow.draw)(g, &Along::new(s.arm_f.end, ax, sd, PART::offWeapon), &s.q, s.arm_f.end);
    }
    g.clip_weapon = false;
    finish(g, &s, &REST_FRAMES)
}

fn key_of(p: &Pose) -> String {
    let mut s = String::new();
    if p.num_or("y", 0.0) < -0.5 {
        s.push_str("air,");
    }
    let mut keys: Vec<&(&str, PV)> = p.0.iter().collect();
    keys.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    for &&(k, v) in &keys {
        if v == PV::Undef || k == "x" || k == "y" || k == "ghost" {
            continue;
        }
        s.push_str(k);
        match v {
            PV::Num(n) => {
                let r = if matches!(k, "sa" | "sb" | "wl" | "yaw" | "turn") { js::round(n * 20.0) } else { js::round(n) };
                s.push_str(&js::num_to_string(r));
            }
            PV::Bool(b) => s.push_str(if b { "true" } else { "false" }),
            PV::Str(x) => s.push_str(x),
            PV::Undef => {}
        }
        s.push(',');
    }
    s
}

/// How far short of where the pose wants them the hands fall, in px: arms don't stretch.
pub fn shortfall(pose: &Pose) -> f64 {
    let s = solve(pose);
    let q = &s.q;
    let near = len(sub(s.arm_n.end, [q.n("fx"), -q.n("fy"), s.arm_n.end[2]]));
    let far = if q.flag("two") { 0.0 } else { len(sub(s.arm_f.end, [q.n("bx"), -q.n("by"), s.arm_f.end[2]])) };
    js::max(near, far)
}

/// The pixels of a pose, cached by a rounded key exactly as JS caches them (so a near-identical pose reuses
/// the first render, and the cache empties past 6000 entries).
pub fn posed(pose: &Pose) -> Arc<Posed> {
    let key = key_of(pose);
    if let Some(r) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return r;
    }
    let r = Arc::new(GRID_STATE.with(|g| {
        let mut g = g.borrow_mut();
        g.reset();
        render(&mut g, pose)
    }));
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 6000 {
            c.clear();
        }
        c.insert(key, r.clone());
    });
    r
}
/// Empty the posed() cache (a fresh JS process starts with it empty).
pub fn clear_cache() {
    CACHE.with(|c| c.borrow_mut().clear());
}

/// The skeleton of a pose, in the same local space as posed(): x right, y down, feet at (0, 0).
pub struct Skeleton {
    pub joints: Vec<(&'static str, [f64; 3])>,
    pub bones: &'static [(&'static str, &'static str)],
    pub handles: &'static [&'static str],
}

pub fn skeleton(pose: &Pose) -> Skeleton {
    let mut s = solve(pose);
    let whole = whole_turn(&s.q);
    if whole != 0.0 && !whole.is_nan() {
        turn_all(&mut s, whole);
    }
    let b = &s.b;
    let at = |f: &Fr, v: V3| add(f.t, mv(f.r, v));
    let j: [(&'static str, V3); 21] = [
        ("pelvis", b[F_PELVIS].t),
        ("waist", b[F_WAIST].t),
        ("chest", b[F_CHEST].t),
        ("neck", b[F_NECK].t),
        ("head", b[F_HEAD].t),
        ("crown", at(&b[F_HEAD], [0.0, 3.3, 0.0])),
        ("shoulderN", s.s_n),
        ("elbowN", s.arm_n.joint),
        ("handN", s.arm_n.end),
        ("shoulderF", s.s_f),
        ("elbowF", s.arm_f.joint),
        ("handF", s.arm_f.end),
        ("hipN", s.hip_n),
        ("kneeN", s.leg_n.joint),
        ("ankleN", s.leg_n.end),
        ("toeN", at(&b[F_FOOT_N], [4.6, -1.1, 0.0])),
        ("hipF", s.hip_f),
        ("kneeF", s.leg_f.joint),
        ("ankleF", s.leg_f.end),
        ("toeF", at(&b[F_FOOT_F], [4.6, -1.1, 0.0])),
        ("", [0.0; 3]),
    ];
    Skeleton {
        joints: j[..20].iter().map(|&(k, v)| (k, [v[0], -v[1], v[2]])).collect(),
        bones: &[
            ("pelvis", "waist"), ("waist", "chest"), ("chest", "neck"), ("neck", "head"), ("head", "crown"), ("chest", "shoulderN"),
            ("shoulderN", "elbowN"), ("elbowN", "handN"), ("chest", "shoulderF"), ("shoulderF", "elbowF"), ("elbowF", "handF"),
            ("pelvis", "hipN"), ("hipN", "kneeN"), ("kneeN", "ankleN"), ("ankleN", "toeN"), ("pelvis", "hipF"), ("hipF", "kneeF"),
            ("kneeF", "ankleF"), ("ankleF", "toeF"),
        ],
        handles: &["handN", "handF", "ankleN", "ankleF"],
    }
}

/// One part of `posed_parts`.
pub struct PosedPart {
    pub name: &'static str,
    pub part: i8,
    pub posed: Posed,
    pub cx: f64,
    pub cy: f64,
}

/// The figure taken apart: each part drawn alone, with its own outline, and where its middle is.
pub fn posed_parts(pose: &Pose) -> Vec<PosedPart> {
    let mut out = Vec::new();
    GRID_STATE.with(|g| {
        let mut g = g.borrow_mut();
        g.reset();
        for (idx, name) in PART_NAMES.iter().enumerate() {
            let part = idx as i8 + 1;
            g.only_part = part;
            let r = render(&mut g, pose);
            g.only_part = 0;
            if r.n == 0 {
                continue;
            }
            let mut cx = 0.0;
            let mut cy = 0.0;
            for i in 0..r.n {
                cx += r.xs[i] as f64;
                cy += r.ys[i] as f64;
            }
            let n = r.n as f64;
            out.push(PosedPart { name, part, posed: r, cx: cx / n, cy: cy / n });
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pose_after_an_interrupted_render_matches_a_fresh_thread() {
        let pose = Pose::new();
        let fresh = std::thread::spawn(move || format!("{:?}", posed(&pose))).join().unwrap();
        GRID_STATE.with(|g| {
            let mut g = g.borrow_mut();
            for i in [GRID / 2, GRID / 2 + 1, GRID / 3, 17] {
                g.plot(i as i64, 5.0, 0.5, PART::head, 0, 0);
            }
            g.clip_body = true;
            g.clip_weapon = true;
            g.only_part = PART::weapon;
        });
        assert_eq!(format!("{:?}", posed(&Pose::new())), fresh);
    }

    fn cache_len() -> usize {
        CACHE.with(|c| c.borrow().len())
    }
    fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    #[test]
    fn set_replaces_in_place_undef_deletes_and_merged_lays_one_pose_over_another() {
        let mut p = pose! { fx: 1, lean: 2 };
        p.set("fx", 5);
        assert_eq!(p.0, [("fx", PV::Num(5.0)), ("lean", PV::Num(2.0))], "a key keeps its place");
        p.set("lean", PV::Undef);
        assert!(!p.has("lean") && p.get("lean").is_none());
        let over = pose! { fx: 9, crouch: 3 };
        let m = pose! { fx: 1, lean: 2 }.merged(&over);
        assert_eq!((m.n("fx"), m.n("lean"), m.n("crouch")), (9.0, 2.0, 3.0));
        assert_eq!(over, pose! { fx: 9, crouch: 3 }, "the poses merged are left alone");
        // what a missing or differently typed property reads as
        let q = pose! { weapon: "sword", two: true };
        assert!(q.n("missing").is_nan() && q.num_or("missing", 7.0) == 7.0 && !q.flag("missing"));
        assert_eq!((q.num("weapon"), q.str("weapon"), q.str("two"), q.flag("two")), (None, Some("sword"), None, true));
    }

    #[test]
    fn from_json_keeps_only_the_properties_the_rig_reads_and_real_weapons() {
        let j = js::json_parse(r#"{ "fx": 3, "colour": 5, "two": true, "weapon": "sword", "offWeapon": "banana", "lean": [1], "crouch": null }"#).unwrap();
        let p = Pose::from_json(&j);
        assert_eq!(p, pose! { fx: 3, two: true, weapon: "sword" });
        assert_eq!(Pose::from_json(&js::Json::Num(1.0)), Pose::new(), "not an object: no pose");
    }

    #[test]
    fn posed_is_cached_per_pose_and_a_fresh_render_after_clear_cache_is_the_same() {
        let pose = pose! { lean: 3, weapon: "sword" };
        let (a, b) = (posed(&pose), posed(&pose));
        assert!(Arc::ptr_eq(&a, &b), "the same pose is not rendered twice");
        assert_eq!(cache_len(), 1);
        clear_cache();
        assert_eq!(cache_len(), 0);
        let c = posed(&pose);
        assert!(!Arc::ptr_eq(&a, &c));
        assert_eq!(format!("{a:?}"), format!("{c:?}"), "rendering is deterministic");
    }

    #[test]
    fn posed_pixels_are_in_local_space_so_position_and_after_images_do_not_change_them() {
        let base = posed(&pose! { lean: 3 });
        assert!(Arc::ptr_eq(&base, &posed(&pose! { lean: 3, x: 40, y: -0.2, ghost: true })));
        // poses that round to the same lean are one entry, a whole unit apart they are not
        assert!(Arc::ptr_eq(&base, &posed(&pose! { lean: 3.4 })));
        assert!(!Arc::ptr_eq(&base, &posed(&pose! { lean: 4 })));
        // off the ground is another picture of the body
        assert!(!Arc::ptr_eq(&base, &posed(&pose! { lean: 3, y: -12 })));
    }

    #[test]
    fn the_cache_is_emptied_once_it_holds_more_than_6000_poses() {
        let filler = Arc::new(Posed::default());
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            c.clear();
            for i in 0..6000 {
                c.insert(format!("filler{i}"), filler.clone());
            }
        });
        let first = posed(&pose! { lean: 1 });
        assert_eq!(cache_len(), 6001, "6000 entries are kept");
        posed(&pose! { lean: 2 });
        assert_eq!(cache_len(), 1, "one more empties it first");
        assert_eq!(format!("{:?}", posed(&pose! { lean: 1 })), format!("{first:?}"), "what was dropped renders the same again");
    }

    #[test]
    fn posed_stands_on_the_floor_line_and_its_box_holds_every_pixel() {
        let stand = posed(&Pose::new());
        assert_eq!(*stand.ys.iter().max().unwrap(), -1, "the soles are the row just above the floor line y = 0");
        for pose in [Pose::new(), pose! { crouch: 6, lean: 8 }, pose! { fx: 14, fy: -26, bx: -6, by: -10, weapon: "sword" }, pose! { yaw: 0.6, two: true, weapon: "spear" }] {
            let r = posed(&pose);
            assert!(r.n > 0 && [r.xs.len(), r.ys.len(), r.color.len(), r.src.len(), r.ink.len()].iter().all(|&l| l == r.n), "{pose:?}");
            let inside = |v: &[i32], lo: f64, hi: f64| v.iter().all(|&v| v as f64 >= lo && v as f64 <= hi);
            assert!(inside(&r.xs, r.x0, r.x1) && inside(&r.ys, r.y0, r.y1), "{pose:?}: box ({}, {}) - ({}, {})", r.x0, r.y0, r.x1, r.y1);
            assert!(r.color.iter().all(|&c| c != 0), "every pixel has a colour");
        }
    }

    #[test]
    fn crouching_lowers_the_figure_and_the_feet_stay_down() {
        let top = |p: &Pose| *posed(p).ys.iter().min().unwrap();
        let bottom = |p: &Pose| *posed(p).ys.iter().max().unwrap();
        assert!(top(&pose! { crouch: 6 }) > top(&Pose::new()) + 3, "the head is lower");
        assert_eq!(bottom(&pose! { crouch: 6 }), bottom(&Pose::new()));
    }

    #[test]
    fn every_named_weapon_changes_the_picture_and_each_looks_different() {
        let bare = posed(&Pose::new());
        let picture = |p: &Posed| (p.xs.clone(), p.ys.clone(), p.color.clone());
        let mut seen = vec![picture(&bare)];
        for w in WEAPONS.iter() {
            let armed = picture(&posed(&pose! { weapon: w.name }));
            assert!(!seen.contains(&armed), "{} looks like the bare figure or another weapon", w.name);
            seen.push(armed);
        }
    }

    #[test]
    fn bones_keep_their_lengths_in_every_pose_even_when_a_hand_is_out_of_reach() {
        let length = |s: &Skeleton, a: &str, b: &str| {
            let j = |n: &str| s.joints.iter().find(|(k, _)| *k == n).unwrap_or_else(|| panic!("no joint {n}")).1;
            dist(j(a), j(b))
        };
        let rest = skeleton(&Pose::new());
        let bones = [("shoulderN", "elbowN"), ("elbowN", "handN"), ("shoulderF", "elbowF"), ("elbowF", "handF"), ("hipN", "kneeN"), ("kneeN", "ankleN")];
        for pose in [pose! { fx: 20, fy: -30, ffx: 6 }, pose! { fx: 100, fy: -80, bx: -90 }, pose! { lean: 8, crouch: 6, yaw: 0.5, turn: 1.0 }] {
            let s = skeleton(&pose);
            for (a, b) in bones {
                let (want, got) = (length(&rest, a, b), length(&s, a, b));
                assert!((want - got).abs() < 1e-6, "{a}-{b} in {pose:?}: {got}, at rest {want}");
            }
        }
        // every bone and handle joins joints that exist
        let names: Vec<&str> = rest.joints.iter().map(|j| j.0).collect();
        assert!(rest.bones.iter().all(|(a, b)| names.contains(a) && names.contains(b)));
        assert!(rest.handles.iter().all(|h| names.contains(h)));
    }

    #[test]
    fn shortfall_is_how_far_the_arms_fall_short_of_the_hands_wishes() {
        assert_eq!(shortfall(&Pose::new()), 0.0);
        assert!(shortfall(&pose! { fx: 100 }) > 50.0, "arms don't stretch to a hand 100 px away");
    }
}
