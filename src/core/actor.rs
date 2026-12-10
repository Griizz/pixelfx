//! A stock character to try effects on (port of `actor.js`). Previews and the gallery draw it; effects only
//! read its mask through `o.actor()`.

use super::color::hex;
use super::fx::{Effect, Opts};
use super::painter::{Mask, Painter, SpriteOpts};
use std::sync::{Arc, LazyLock};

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

static MASKS: LazyLock<[Arc<Mask>; 2]> = LazyLock::new(|| [Arc::new(mask_of(HERO)), Arc::new(mask_of(HERO2))]);
static PIXELS: LazyLock<[Arc<[u32]>; 2]> = LazyLock::new(|| [pixels_of(HERO, HERO_PAL).into(), pixels_of(HERO2, DUMMY_PAL).into()]);
static SPRITE_PALS: LazyLock<[Vec<(char, u32)>; 2]> = LazyLock::new(|| {
    let conv = |p: &[(char, &str)]| p.iter().map(|&(c, h)| (c, hex(h))).collect::<Vec<_>>();
    [conv(HERO_PAL), conv(DUMMY_PAL)]
});

/// The stand-in character: `{ mask, pixels, x, y (top-left of the mask), w, h, k, head, chest, eyes? }`,
/// in local space with its feet at (0, 0).
#[derive(Clone, Debug)]
pub struct Actor {
    pub mask: Arc<Mask>,
    /// The character's own colors, row by row (0 where empty); None for an actor without them.
    pub pixels: Option<Arc<[u32]>>,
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
        mask: m.clone(),
        pixels: Some(PIXELS[i].clone()),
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

/// The stock 1x actor's height (`HERO` rows): the scale unit of `Actor::from_mask`.
const H1: f64 = 19.0;

/// Where effects aim on an actor: scale `k` (1 = stock 1x size), head and chest points and optional eyes,
/// in the actor's local space (feet at (0, 0)).
#[derive(Clone, Debug)]
pub struct Anchors {
    pub k: f64,
    pub head: [f64; 2],
    pub chest: [f64; 2],
    pub eyes: Option<[[f64; 2]; 2]>,
}

impl Actor {
    /// A game-supplied actor shape. `pivot` is the feet point in mask pixels (the stock actors use
    /// `[floor(w / 2), h]`). Without anchors they follow the stock 1x proportions: `k = h / H1`,
    /// head at the top of the mask, chest `11·k` below it, no eyes.
    pub fn from_mask(mask: Mask, pivot: [f64; 2], anchors: Option<Anchors>) -> Actor {
        let (w, h) = (mask.w as f64, mask.h as f64);
        let (x, y) = (-pivot[0], -pivot[1]);
        let Anchors { k, head, chest, eyes } = anchors.unwrap_or_else(|| {
            let k = h / H1;
            Anchors { k, head: [0.0, y], chest: [0.0, y + 11.0 * k], eyes: None }
        });
        Actor { mask: Arc::new(mask), pixels: None, x, y, w, h, k, head, chest, eyes }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fx::{create_frame, painter_for};

    fn pivot(m: &Mask) -> [f64; 2] {
        [(m.w as f64 / 2.0).floor(), m.h as f64]
    }

    #[test]
    fn from_mask_without_anchors_matches_stock_1x() {
        let stock = stock_actor(1);
        assert_eq!(stock.h, H1);
        let m = mask_of(HERO);
        let a = Actor::from_mask(m.clone(), pivot(&m), None);
        assert_eq!((a.x, a.y, a.w, a.h), (stock.x, stock.y, stock.w, stock.h));
        assert_eq!(a.k, stock.k);
        assert_eq!(a.head, stock.head);
        assert_eq!(a.chest, stock.chest);
        assert!(a.eyes.is_none());
    }

    #[test]
    fn from_mask_twice_stock_height_has_k_2() {
        let m = Mask { w: 12, h: 38, data: vec![1; 12 * 38] };
        let a = Actor::from_mask(m.clone(), pivot(&m), None);
        assert_eq!(a.k, 2.0);
        assert_eq!(a.chest, [0.0, -38.0 + 22.0]);
    }

    #[test]
    fn actor_is_send_sync() {
        fn check<T: Send + Sync>() {}
        check::<Actor>();
    }

    const FEET: [f64; 2] = [20.0, 45.0];
    /// The cells of the actor's mask, as (x, y) relative to its feet, row by row.
    fn mask_cells(actor: &Actor) -> Vec<(i32, i32)> {
        let m = &actor.mask;
        let mut out = Vec::new();
        for y in 0..m.h {
            for x in 0..m.w {
                if m.data[y * m.w + x] != 0 {
                    out.push((actor.x as i32 + x as i32, actor.y as i32 + y as i32));
                }
            }
        }
        out.sort_by_key(|&(x, y)| (y, x));
        out
    }

    #[test]
    fn draw_actor_paints_exactly_the_mask_with_the_feet_at_the_origin() {
        for k in [1, 2] {
            let actor = stock_actor(k);
            let mut f = create_frame(40, 50, 0, 0);
            let mut p = painter_for(&mut f);
            p.place(FEET[0], FEET[1], false, 0.0);
            draw_actor(&mut p, &actor, 1.0);
            let lit: Vec<(i32, i32)> = (0..50).flat_map(|y| (0..40).map(move |x| (x, y))).filter(|&(x, y)| f.color[y * 40 + x] != 0).map(|(x, y)| (x as i32 - 20, y as i32 - 45)).collect();
            assert_eq!(lit, mask_cells(&actor), "k = {k}");
            assert!(lit.iter().all(|&(_, y)| y < 0), "k = {k}: the figure stands above its feet");
        }
    }

    #[test]
    fn draw_actor_at_a_part_alpha_draws_a_part_of_the_pixels_and_at_zero_none() {
        let actor = stock_actor(2);
        let place = |a: f64| {
            let mut f = create_frame(40, 50, 0, 0);
            let mut p = painter_for(&mut f);
            p.place(FEET[0], FEET[1], false, 0.0);
            draw_actor(&mut p, &actor, a);
            f.color.iter().enumerate().filter(|(_, &c)| c != 0).map(|(i, _)| i).collect::<Vec<usize>>()
        };
        let (full, half) = (place(1.0), place(0.5));
        assert!(place(0.0).is_empty());
        assert!(!half.is_empty() && half.len() < full.len(), "{} of {} pixels", half.len(), full.len());
        assert!(half.iter().all(|i| full.contains(i)), "the dither keeps pixels of the figure");
    }

    #[test]
    fn anchors_lie_on_the_figure_head_at_its_top_and_chest_and_eyes_on_the_mask() {
        for k in [1, 2] {
            let a = stock_actor(k);
            let on_mask = |p: [f64; 2]| {
                let (col, row) = (p[0] - a.x, p[1] - a.y);
                col >= 0.0 && row >= 0.0 && (col as usize) < a.mask.w && (row as usize) < a.mask.h && a.mask.data[row as usize * a.mask.w + col as usize] != 0
            };
            let cells = mask_cells(&a);
            let top = cells.iter().map(|c| c.1).min().unwrap();
            assert_eq!(a.head[1], top as f64, "k = {k}: the head anchor is at the top of the figure");
            assert!(cells.iter().any(|&(x, y)| y == top && (x as f64 - a.head[0]).abs() <= 3.0), "k = {k}: and over the figure's middle");
            assert!(a.chest[1] > a.head[1] && a.chest[1] < 0.0, "k = {k}: the chest is between the head and the feet");
            assert!(on_mask(a.chest), "k = {k}: chest {:?}", a.chest);
        }
        // the 2x actor has eyes; both sit on the mask (a game's effect aims at them), the 1x actor has none
        let two = stock_actor(2);
        let eyes = two.eyes.expect("the 2x actor has eyes");
        for e in eyes {
            let (col, row) = (e[0] as usize, e[1] as usize);
            assert!(two.mask.data[row * two.mask.w + col] != 0, "eye {e:?} is off the figure");
        }
        assert!(stock_actor(1).eyes.is_none());
    }

    static FADING: Effect = Effect { actor_alpha: Some(|t, o| 1.0 - t * 0.5 + o.num_or("boost", 0.0)), ..Effect::EMPTY };

    #[test]
    fn actor_alpha_is_1_unless_the_effect_says_otherwise_and_then_follows_time_and_options() {
        let mut o = Opts::new();
        assert_eq!(actor_alpha_of(&Effect::EMPTY, 0.7, &o), 1.0);
        assert_eq!(actor_alpha_of(&FADING, 0.5, &o), 0.75);
        o.set("boost", 0.125);
        assert_eq!(actor_alpha_of(&FADING, 0.5, &o), 0.875);
    }
}
