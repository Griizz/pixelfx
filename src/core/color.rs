//! Colors (port of `color.js`): 32-bit integers laid out like ImageData bytes (R, G, B, A in memory).
//! JS kept them as numbers (often negative int32); here they are `u32` with the same bits.

use super::js;
use super::math::clamp01;
use std::sync::LazyLock;

/// `rgb(r, g, b)`: each channel is `ToInt32(v) & 255` (so floats truncate and wrap, as in JS).
#[inline]
pub fn rgb(r: f64, g: f64, b: f64) -> u32 {
    0xff00_0000 | (((js::i32(b) & 255) as u32) << 16) | (((js::i32(g) & 255) as u32) << 8) | ((js::i32(r) & 255) as u32)
}
#[inline]
pub fn red(c: u32) -> f64 {
    (c & 255) as f64
}
#[inline]
pub fn green(c: u32) -> f64 {
    ((c >> 8) & 255) as f64
}
#[inline]
pub fn blue(c: u32) -> f64 {
    ((c >> 16) & 255) as f64
}

/// JS `parseInt(s, 16)` (NaN when nothing parses).
fn parse_int16(s: &str) -> f64 {
    let s = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let (neg, s) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let s = if s.len() >= 2 && (s.starts_with("0x") || s.starts_with("0X")) { &s[2..] } else { s };
    let mut v = 0.0f64;
    let mut any = false;
    for c in s.chars() {
        match c.to_digit(16) {
            Some(d) => {
                v = v * 16.0 + d as f64;
                any = true;
            }
            None => break,
        }
    }
    if !any {
        f64::NAN
    } else if neg {
        -v
    } else {
        v
    }
}

/// "#rgb" or "#rrggbb" to a color number (JS `hex(string)`; for a number JS returns it unchanged).
pub fn hex(h: &str) -> u32 {
    let mut s = h.replacen('#', "", 1);
    if s.encode_utf16().count() == 3 {
        let c: Vec<char> = s.chars().collect();
        s = [c[0], c[0], c[1], c[1], c[2], c[2]].iter().collect();
    }
    // s.slice(0, 6) counts UTF-16 units; colors are ASCII
    let head: String = s.chars().take(6).collect();
    let v = parse_int16(&head);
    let vi = js::i32(v);
    rgb(((vi >> 16) & 255) as f64, ((vi >> 8) & 255) as f64, (vi & 255) as f64)
}
/// `toHex(c)`: "#rrggbb".
pub fn to_hex(c: u32) -> String {
    format!("#{:02x}{:02x}{:02x}", c & 255, (c >> 8) & 255, (c >> 16) & 255)
}

/// Linear mix of two colors.
pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    let t = clamp01(t);
    rgb(
        red(a) + (red(b) - red(a)) * t,
        green(a) + (green(b) - green(a)) * t,
        blue(a) + (blue(b) - blue(a)) * t,
    )
}
/// Multiply a color's brightness by k.
pub fn scale(c: u32, k: f64) -> u32 {
    rgb(js::min(255.0, red(c) * k), js::min(255.0, green(c) * k), js::min(255.0, blue(c) * k))
}
/// Perceived brightness 0..1.
pub fn luma(c: u32) -> f64 {
    (0.299 * red(c) + 0.587 * green(c) + 0.114 * blue(c)) / 255.0
}

/// A list of hex strings (dark to bright) to color numbers.
pub fn ramp(list: &[&str]) -> Vec<u32> {
    list.iter().map(|s| hex(s)).collect()
}
/// Resample a ramp to exactly n steps, keeping its ends (`fit(r, n)`; r already as colors).
pub fn fit(r: &[u32], n: usize) -> Vec<u32> {
    if r.len() == n {
        return r.to_vec();
    }
    (0..n)
        .map(|i| {
            let k = js::round((i as f64 * (r.len() as f64 - 1.0)) / js::max(1.0, n as f64 - 1.0));
            r[k as usize]
        })
        .collect()
}
/// `fit(list, n)` for a list of hex strings.
pub fn fit_hex(r: &[&str], n: usize) -> Vec<u32> {
    fit(&ramp(r), n)
}
/// The ramp step for t in 0..1, no blending.
pub fn at(r: &[u32], t: f64) -> u32 {
    let i = super::math::clamp((t * r.len() as f64).floor(), 0.0, r.len() as f64 - 1.0);
    // NaN index reads undefined in JS (→ 0 = nothing)
    if i.is_nan() {
        0
    } else {
        r[i as usize]
    }
}
/// Blended color along a ramp (for light, where smooth is right).
pub fn blend(r: &[u32], t: f64) -> u32 {
    let x = clamp01(t) * (r.len() as f64 - 1.0);
    let i = js::min(r.len() as f64 - 2.0, x.floor());
    mix(r[i as usize], r[i as usize + 1], x - i)
}

/// Hue-shifted ramps, dark to bright (`PAL.fire` → `pal::FIRE`). `ramp(pal::FIRE)` gives the colors.
pub mod pal {
    pub const FIRE: &[&str] = &["#1f0b10", "#4a1118", "#8c1d1c", "#cc3a1a", "#f2701f", "#ffae35", "#ffe27a", "#fff8d6"];
    pub const EMBER: &[&str] = &["#1a0a0e", "#3d1012", "#701a14", "#a8301a", "#e0561e", "#ff8a2a", "#ffc46a"];
    pub const LAVA: &[&str] = &["#14060a", "#380a10", "#6e1210", "#ac2410", "#e8501a", "#ff8c2a", "#ffd25a"];
    pub const SMOKE: &[&str] = &["#0e0c12", "#1d1a22", "#2e2a35", "#433e4b", "#5c5664", "#7b7484", "#a39cab"];
    pub const DUST: &[&str] = &["#1c1610", "#33281c", "#4f3f2c", "#6e5a40", "#927a58", "#b89f78", "#dcc8a2"];
    pub const ICE: &[&str] = &["#0c1430", "#162c5c", "#1f4f94", "#2f7fcc", "#58b4ec", "#9bdcff", "#d8f4ff", "#ffffff"];
    pub const WATER: &[&str] = &["#081830", "#0e2e5a", "#14508c", "#1c76bc", "#36a2e0", "#78ccf4", "#c4ecff", "#ffffff"];
    pub const ELECTRIC: &[&str] = &["#0a0f2e", "#172a78", "#2550d0", "#3f8cff", "#7cc8ff", "#c8f0ff", "#ffffff"];
    pub const VOLT: &[&str] = &["#24160a", "#5e3a0c", "#a8680f", "#e8a218", "#ffd23c", "#fff08a", "#ffffff"];
    pub const POISON: &[&str] = &["#0d1a0c", "#173a14", "#265e18", "#3f8a1e", "#6cb82a", "#a8e04a", "#e0ff8a"];
    pub const HOLY: &[&str] = &["#2a1c08", "#5a3e10", "#9a6c18", "#d8a428", "#ffd84a", "#fff09a", "#fffbe6", "#ffffff"];
    pub const HEAL: &[&str] = &["#08201a", "#0f3f2c", "#17663e", "#24924e", "#3ec466", "#7ee88a", "#c8ffc4", "#ffffff"];
    pub const ARCANE: &[&str] = &["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"];
    pub const SHADOW: &[&str] = &["#050308", "#0f0a18", "#1c1230", "#2c1a4a", "#432468", "#5e3290", "#8048b8", "#a970e0"];
    pub const BLOOD: &[&str] = &["#14040a", "#3a0a14", "#6a101c", "#a01824", "#d42a30", "#ff5a50", "#ff9a8a"];
    pub const EARTH: &[&str] = &["#140e0a", "#2a1e14", "#47321e", "#69492a", "#8e6638", "#b88a52", "#dcb47c"];
    pub const STONE: &[&str] = &["#0e0e12", "#1c1c24", "#2c2c38", "#42424f", "#5c5c6b", "#7d7d8c", "#a4a4b2", "#d0d0da"];
    pub const GOLD: &[&str] = &["#1e1206", "#4a2c08", "#86520c", "#c48412", "#f0b424", "#ffe066", "#fff6c4", "#ffffff"];
    pub const LEAF: &[&str] = &["#0c1a0e", "#163418", "#225224", "#357530", "#4f9a3a", "#7cc048", "#b4e070", "#e4ffb0"];
    pub const WOOD: &[&str] = &["#160c06", "#2e1a0c", "#4a2c14", "#6a421e", "#8e5c2c", "#b47c40", "#d8a464"];
    pub const METAL: &[&str] = &["#0c0e14", "#1c2230", "#2e3648", "#4a5468", "#6e7a90", "#9aa6ba", "#d0d8e6", "#ffffff"];
    pub const BONE: &[&str] = &["#1a1814", "#3a352c", "#5e5648", "#8a806c", "#b8ad96", "#e4dcc8", "#fffaf0"];
    pub const NEON: &[&str] = &["#1a0516", "#3d0a33", "#701560", "#b0228f", "#f53cd1", "#ff86e6", "#ffd2f6", "#ffffff"];
    pub const CYBER: &[&str] = &["#041418", "#08303a", "#0c5260", "#108088", "#18b4b0", "#4ce8d8", "#b4fff0", "#ffffff"];
    pub const MATRIX: &[&str] = &["#020a04", "#05200c", "#0a3c16", "#106624", "#1a9a34", "#3cd650", "#a4ffa8", "#e8ffe8"];
    pub const CANDY: &[&str] = &["#ff4a5a", "#ff9a2a", "#ffe03c", "#5ad84a", "#3cc8ff", "#7a6cff", "#f53cd1"];
    pub const NIGHT: &[&str] = &["#07060d", "#0c0a18", "#131026", "#1b1734", "#241f44", "#2f2956"];

    /// `Object.entries(PAL)`, in JS order.
    pub const ALL: &[(&str, &[&str])] = &[
        ("fire", FIRE), ("ember", EMBER), ("lava", LAVA), ("smoke", SMOKE), ("dust", DUST), ("ice", ICE),
        ("water", WATER), ("electric", ELECTRIC), ("volt", VOLT), ("poison", POISON), ("holy", HOLY),
        ("heal", HEAL), ("arcane", ARCANE), ("shadow", SHADOW), ("blood", BLOOD), ("earth", EARTH),
        ("stone", STONE), ("gold", GOLD), ("leaf", LEAF), ("wood", WOOD), ("metal", METAL), ("bone", BONE),
        ("neon", NEON), ("cyber", CYBER), ("matrix", MATRIX), ("candy", CANDY), ("night", NIGHT),
    ];
    /// `PAL[name]`.
    pub fn get(name: &str) -> Option<&'static [&'static str]> {
        ALL.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
    }
}

/// `RAMP[name]`: the PAL ramp as color numbers (computed once).
pub fn ramp_named(name: &str) -> &'static [u32] {
    static RAMPS: LazyLock<Vec<Vec<u32>>> = LazyLock::new(|| pal::ALL.iter().map(|(_, v)| ramp(v)).collect());
    let all = &*RAMPS;
    let i = pal::ALL.iter().position(|(k, _)| *k == name).unwrap_or_else(|| panic!("no PAL ramp {name}"));
    &all[i]
}

/// `hex("#ffffff")`
pub const WHITE: u32 = 0xffff_ffff;
/// `hex("#000000")`
pub const BLACK: u32 = 0xff00_0000;
/// `hex("#0b0a10")`
pub const INK: u32 = 0xff10_0a0b;
/// `hex("#f53cd1")`
pub const PATCH: u32 = 0xffd1_3cf5;
