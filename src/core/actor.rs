//! A stock character to try effects on (port of `actor.js`). Previews and the gallery draw it; effects only
//! read its mask through `o.actor()`.

use super::color::hex;
use super::fx::{Effect, Opts};
use super::painter::{Mask, Painter, SpriteOpts};
use std::sync::LazyLock;

pub const HERO: &[&str] = &[
    "....kkkkk...",
    "..kkhhhhhk..",
    ".khhhhhhhhk.",
    ".khhhhhhhhhk",
    ".khhssssshhk",
    ".khsessesshk",
    ".khsessesshk",
    "..ksssssssk.",
    "...kkSSSkk..",
    "..kttttttk..",
    ".kttTttTttk.",
    ".ksttTTttsk.",
    ".kstttttttk.",
    "..kbbbbbbk..",
    "..kppkkppk..",
    "..kppk.kppk.",
    "..kppk.kppk.",
    "..koook.kook",
    "..kkkkk.kkkk",
];
pub const HERO_PAL: &[(char, &str)] = &[
    ('k', "#17121f"), ('h', "#7a4128"), ('s', "#f3c49d"), ('S', "#c98b6c"), ('e', "#17121f"),
    ('t', "#5f6f94"), ('T', "#46536f"), ('b', "#8a5a32"), ('p', "#38334a"), ('o', "#6a4030"),
    // the 2x character's extra detail
    ('H', "#a35d34"), ('w', "#ffffff"), ('m', "#a3564a"), ('g', "#e8c060"), ('L', "#7f90b6"), ('O', "#8f5a3f"), ('P', "#4b4560"),
    // the scarf
    ('c', "#f53cd1"), ('C', "#ff8fe6"), ('D', "#a31f8a"),
];
/// The dummy: a neutral shell that lets any effect's colors do the talking.
pub const DUMMY_PAL: &[(char, &str)] = &[
    ('k', "#0e0c14"), ('A', "#e4e6ec"), ('B', "#b6b9c3"), ('C', "#868995"), ('D', "#5c5e6a"), ('E', "#6e707c"),
    ('F', "#4b4d58"), ('G', "#34353f"), ('J', "#2a2b33"), ('m', "#f53cd1"),
];
/// The same character at twice the size (24 x 38), standing easy: the rest pose of rig, baked.
pub const HERO2: &[&str] = &[
    "...........kkk..........",
    "..........kAABk.........",
    ".........kAAABJk........",
    ".........kABBJJk........",
    ".........kBBBJCDk.......",
    ".........kBCJDDDk.......",
    ".........kkJJJDk........",
    ".......kkkkABBJCkk......",
    "......kAABCJBCCCkDk.....",
    "......kABBCJCCCmDkDk....",
    "......kBBCDDJCDDDkDk....",
    "......kABCDJDDDDDkk.....",
    ".....kAABDkDDDDJkk......",
    ".....kABCDkDDJJGkk......",
    ".....kABCkJJJGGGkk......",
    "....kJJCDkFFFGGGk.......",
    "....kAJJDkJJJGGGk.......",
    "....kJCJJkABBJGGk.......",
    ".....kJCCkBBCDJJJk......",
    ".....kCCCJBBCDJJDk......",
    ".....kCCCDJCCDkJDDk.....",
    "......kCDDJBCDkDDDk.....",
    ".......kDJJJCDkDDDkk....",
    ".......kJBCJCDkDDDkk....",
    ".......kBDJBCDkCDDkk....",
    "........kJJBCDkCDDk.....",
    "........kBBBCDkCCDDk....",
    "........kBBBCDkCCDDk....",
    ".........kBBCDkJDDDk....",
    "........kBJJJJkCJJJk....",
    "........kBBCCDkCCDDk....",
    "........kBBCDDkCDDk.....",
    "........kBBCDkCCDDk.....",
    "........kBCCDkCCDDk.....",
    "........kBCDDkCDDDk.....",
    ".......kJBCJkkkDJkkkk...",
    ".......kAJJAAAAkCCCCCk..",
    "........kkkkkkkkkkkkk...",
];

/// A palette's color for a character (`hex(pal[ch])`, 0 if missing).
pub fn pal_color(pal: &[(char, &str)], ch: char) -> u32 {
    pal.iter().find(|(k, _)| *k == ch).map_or(0, |(_, v)| hex(v))
}

fn mask_of(rows: &[&str]) -> Mask {
    let h = rows.len();
    let w = rows[0].chars().count();
    let mut data = vec![0u8; w * h];
    for (y, r) in rows.iter().enumerate() {
        for (x, ch) in r.chars().enumerate() {
            if ch != '.' {
                data[y * w + x] = 1;
            }
        }
    }
    Mask { w, h, data }
}
fn pixels_of(rows: &[&str], pal: &[(char, &str)]) -> Vec<u32> {
    let w = rows[0].chars().count();
    let mut data = vec![0u32; w * rows.len()];
    for (y, r) in rows.iter().enumerate() {
        for (x, ch) in r.chars().enumerate() {
            data[y * w + x] = if ch == '.' { 0 } else { pal_color(pal, ch) };
        }
    }
    data
}

static MASKS: LazyLock<[Mask; 2]> = LazyLock::new(|| [mask_of(HERO), mask_of(HERO2)]);
static PIXELS: LazyLock<[Vec<u32>; 2]> = LazyLock::new(|| [pixels_of(HERO, HERO_PAL), pixels_of(HERO2, DUMMY_PAL)]);
static SPRITE_PALS: LazyLock<[Vec<(char, u32)>; 2]> = LazyLock::new(|| {
    let conv = |p: &[(char, &str)]| p.iter().map(|&(c, h)| (c, hex(h))).collect::<Vec<_>>();
    [conv(HERO_PAL), conv(DUMMY_PAL)]
});

/// The stand-in character: `{ mask, pixels, x, y (top-left of the mask), w, h, k, head, chest, eyes? }`,
/// in local space with its feet at (0, 0).
#[derive(Clone, Debug)]
pub struct Actor {
    pub mask: &'static Mask,
    /// The character's own colors, row by row (0 where empty); None for an actor without them.
    pub pixels: Option<&'static [u32]>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub k: f64,
    pub head: [f64; 2],
    pub chest: [f64; 2],
    /// Only the 2x actor has eyes.
    pub eyes: Option<[[f64; 2]; 2]>,
}

/// The stock actor at scale k (1: 12 x 19 px, 2: 24 x 38 px). (JS default k = 1.)
pub fn stock_actor(k: u8) -> Actor {
    let i = if k == 2 { 1 } else { 0 };
    let m = &MASKS[i];
    let x = -(m.w as f64 / 2.0).floor();
    let y = -(m.h as f64);
    let k = if k == 2 { 2.0 } else { 1.0 };
    Actor {
        mask: m,
        pixels: Some(&PIXELS[i]),
        x,
        y,
        w: m.w as f64,
        h: m.h as f64,
        k,
        head: [0.0, y],
        chest: [0.0, if k == 2.0 { -26.0 } else { y + 11.0 }],
        eyes: if k == 2.0 { Some([[13.0, 3.0], [15.0, 3.0]]) } else { None },
    }
}

/// Draw the stock actor with its feet at the painter's origin, at alpha a (dithered).
pub fn draw_actor(p: &mut Painter, actor: &Actor, a: f64) {
    if a > 0.0 {
        let two = actor.k == 2.0;
        let (rows, pal) = if two { (HERO2, &SPRITE_PALS[1]) } else { (HERO, &SPRITE_PALS[0]) };
        p.sprite(rows, pal, actor.x, actor.y, &SpriteOpts { a, ..SpriteOpts::default() });
    }
}
/// How visible an effect wants the stand-in character at time t (effects may export actorAlpha).
pub fn actor_alpha_of(effect: &Effect, t: f64, o: &Opts) -> f64 {
    match effect.actor_alpha {
        Some(f) => f(t, o),
        None => 1.0,
    }
}
