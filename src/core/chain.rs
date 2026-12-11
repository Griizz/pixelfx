//! Moves: several effects played as one (port of `chain.js`). A cue says which effect, when, where and for
//! how long; a projectile is just an effect whose x is a function of time.

use super::act::{Hit, Key};
use super::fx::{create_fx, Effect, FxInstance, Opts, Sim};
use super::js::{self, Json};
use super::painter::{Pass, Painter};
use super::rig::{Pose, PV};

/// A cue's offset is rounded to a multiple of 1/OFFSET_GRID px (a power of two, so the rounding and the sum with a
/// whole-pixel origin are exact).
const OFFSET_GRID: f64 = 1_073_741_824.0;

/// A cue's x or y: a number, or a function of the move's time.
pub enum CueNum {
    N(f64),
    F(Box<dyn Fn(f64) -> f64 + Send>),
}
impl CueNum {
    /// The offset at `t`, on a grid of 2^-30 px. `origin + offset` is then exact for any whole-pixel origin, so a
    /// cue lands on the same cells (and its effect measures the same lengths) wherever the move's origin sits:
    /// without the grid the sum rounds by an ulp that depends on the origin's size, and a line a hair under 120 px
    /// long at one origin is 120 at another.
    fn at(&self, t: f64) -> f64 {
        let v = match self {
            CueNum::N(v) => *v,
            CueNum::F(f) => f(t),
        };
        js::round(v * OFFSET_GRID) / OFFSET_GRID
    }
}

/// `{ fx, t, until, x, y, flip, ...options }`. Build with `Cue::new(&fx::EFFECT).t(..).x(..).opt("k", v)`.
pub struct Cue {
    pub fx: &'static Effect,
    pub t: Option<f64>,
    pub until: Option<f64>,
    pub x: Option<CueNum>,
    pub y: Option<CueNum>,
    pub flip: bool,
    /// the rest: that effect's own options, in order
    pub opts: Vec<(String, Json)>,
}
impl Cue {
    pub fn new(fx: &'static Effect) -> Cue {
        Cue { fx, t: None, until: None, x: None, y: None, flip: false, opts: Vec::new() }
    }
    pub fn t(mut self, t: f64) -> Cue {
        self.t = Some(t);
        self
    }
    pub fn until(mut self, t: f64) -> Cue {
        self.until = Some(t);
        self
    }
    pub fn x(mut self, x: f64) -> Cue {
        self.x = Some(CueNum::N(x));
        self
    }
    pub fn y(mut self, y: f64) -> Cue {
        self.y = Some(CueNum::N(y));
        self
    }
    /// x as a function of the move's time.
    pub fn x_fn(mut self, f: impl Fn(f64) -> f64 + Send + 'static) -> Cue {
        self.x = Some(CueNum::F(Box::new(f)));
        self
    }
    pub fn y_fn(mut self, f: impl Fn(f64) -> f64 + Send + 'static) -> Cue {
        self.y = Some(CueNum::F(Box::new(f)));
        self
    }
    pub fn flip(mut self, flip: bool) -> Cue {
        self.flip = flip;
        self
    }
    /// One of the effect's own options.
    pub fn opt(mut self, k: &str, v: impl Into<Json>) -> Cue {
        self.opts.push((k.to_string(), v.into()));
        self
    }
}

struct Live {
    fx: &'static Effect,
    t: f64,
    until: f64,
    x: CueNum,
    y: CueNum,
    flip: bool,
    opts: Opts,
    inst: Option<FxInstance>,
    over: bool,
}

struct Chain {
    list: Vec<Live>,
    t: f64,
}

impl Chain {
    fn each(&mut self, p: &mut Painter, pass: Pass) {
        let (tx, ty, sign) = (p.tx, p.ty, p.fx);
        let t = self.t;
        for c in self.list.iter_mut() {
            if c.over {
                continue;
            }
            let Some(inst) = c.inst.as_mut() else { continue };
            inst.options.set("x", tx + sign * c.x.at(t));
            inst.options.set("y", ty + c.y.at(t));
            inst.options.set("flip", (sign < 0.0) != c.flip);
            // each one places its own painter; ours is left as it was
            inst.draw(p.frame, Some(pass));
        }
    }
}

impl Sim for Chain {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        for c in self.list.iter_mut() {
            if c.over || t < c.t {
                continue;
            }
            match c.inst.as_mut() {
                None => c.inst = Some(create_fx(c.fx, &c.opts)),
                Some(i) => i.update(dt),
            }
            let inst = c.inst.as_ref().unwrap();
            if t >= c.until || (inst.done() && !c.fx.meta.loop_) {
                c.over = true;
            }
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.each(p, Pass::Front);
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.each(p, Pass::Back);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
}

/// `chain(cues)(o)`: the simulation for a list of cues. An effect writes
/// `fn create(o: &Opts) -> Box<dyn Sim> { chain(vec![...], o) }`.
pub fn chain(cues: Vec<Cue>, o: &Opts) -> Box<dyn Sim> {
    let seed0 = o.num_or("seed", 1.0);
    let list = cues
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let mut opts = Opts::new();
            for (k, v) in c.opts {
                opts.json.set(k, v);
            }
            opts.set("seed", seed0 + i as f64);
            Live {
                fx: c.fx,
                t: c.t.unwrap_or(0.0),
                until: c.until.unwrap_or(f64::INFINITY),
                x: c.x.unwrap_or(CueNum::N(0.0)),
                y: c.y.unwrap_or(CueNum::N(0.0)),
                flip: c.flip,
                opts,
                inst: None,
                over: false,
            }
        })
        .collect();
    Box::new(Chain { list, t: 0.0 })
}

/// Reuse an act's keys in a longer move: later by dt, moved along by dx, with `over` laid over each pose.
pub fn shift_keys(keys: &[Key], dt: f64, dx: f64, over: &Pose) -> Vec<Key> {
    keys.iter()
        .map(|k| {
            let x = k.pose.num_or("x", 0.0) + dx;
            let mut p = k.pose.merged(over);
            p.set("x", PV::Num(x));
            Key { t: k.t + dt, pose: p, how: k.how }
        })
        .collect()
}
/// The same for hits.
pub fn shift_hits(hits: &[Hit], dt: f64) -> Vec<Hit> {
    hits.iter().map(|h| Hit { t: h.t + dt, ..*h }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::act::{key, key_how};
    use crate::core::fx::{create_split_frame, Meta};
    use crate::core::painter::Layer;
    use crate::core::testkit::drawn;
    use crate::pose;

    const A: u32 = 0xff00_00ff;
    const B: u32 = 0xff00_ff00;
    const W: usize = 96;
    const ORIGIN: f64 = 32.0;
    const DT: f64 = 1.0 / 60.0;

    /// One pixel on row 0 of local space, at `dx` plus `v` pixels per second of the effect's own time,
    /// in the colour `c`.
    fn dot(p: &mut Painter<'_>, t: f64, o: &Opts) {
        p.px(o.num_or("dx", 0.0) + (t * o.num_or("v", 0.0)).round(), 0.0, o.num_or("c", A as f64) as u32);
    }
    /// A pixel at `dx` plus its seed, so a cue's seed shows where it lands.
    fn seeded(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num_or("dx", 0.0) + o.num("seed"), 0.0, A);
    }
    fn back_dot(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(0.0, 0.0, A);
    }
    fn front_dot(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(1.0, 0.0, B);
    }
    const fn leaf(draw: Option<crate::core::fx::DrawFn>, duration: f64) -> Effect {
        Effect { meta: Meta { name: "leaf", canvas: crate::fixed!(size: [8.0, 8.0], origin: [0.0, 0.0]), duration, ..Meta::DEFAULT }, draw, ..Effect::EMPTY }
    }
    static DOT: Effect = leaf(Some(dot), 2.0);
    static BRIEF_DOT: Effect = leaf(Some(dot), 0.2);
    static SEEDED: Effect = leaf(Some(seeded), 2.0);
    static PASSES: Effect = Effect { draw: Some(front_dot), draw_back: Some(back_dot), ..leaf(None, 2.0) };

    const fn mover(create: fn(&Opts) -> Box<dyn Sim>) -> Effect {
        Effect { meta: Meta { name: "move", canvas: crate::fixed!(size: [8.0, 8.0], origin: [0.0, 0.0]), duration: 2.0, ..Meta::DEFAULT }, create: Some(create), ..Effect::EMPTY }
    }
    static LATE: Effect = mover(|o| chain(vec![Cue::new(&DOT).opt("c", A as f64), Cue::new(&DOT).t(0.5).x(6.0).opt("c", B as f64).opt("v", 300.0)], o));
    static ENDING: Effect = mover(|o| chain(vec![Cue::new(&DOT).until(0.3).opt("c", A as f64), Cue::new(&BRIEF_DOT).x(5.0).opt("c", B as f64)], o));
    static FLYING: Effect = mover(|o| chain(vec![Cue::new(&DOT).x_fn(|t| if t > 0.25 { 12.0 } else { 0.0 }).opt("dx", 3.0)], o));
    static FLIPPED_CUE: Effect = mover(|o| chain(vec![Cue::new(&DOT).x(12.0).flip(true).opt("dx", 3.0)], o));
    static LAYERED: Effect = mover(|o| chain(vec![Cue::new(&PASSES).x(2.0)], o));
    static SEEDS: Effect = mover(|o| chain(vec![Cue::new(&SEEDED), Cue::new(&SEEDED).opt("dx", 20.0), Cue::new(&SEEDED).opt("dx", 40.0)], o));
    static LOOP_DOT: Effect = Effect {
        meta: Meta { name: "leaf", canvas: crate::fixed!(size: [8.0, 8.0], origin: [0.0, 0.0]), duration: 0.2, loop_: true, ..Meta::DEFAULT },
        draw: Some(dot),
        ..Effect::EMPTY
    };
    static LOOPING_CUE: Effect = mover(|o| chain(vec![Cue::new(&LOOP_DOT).until(0.4)], o));
    static RISING: Effect = mover(|o| chain(vec![Cue::new(&DOT).y(-3.0), Cue::new(&DOT).x(5.0).y_fn(|t| if t > 0.25 { 2.0 } else { 0.0 }).opt("c", B as f64)], o));

    /// The move at `secs`, its origin at x = ORIGIN on row `y`, with `opts`.
    fn at_y(fx: &'static Effect, opts: &[(&str, Json)], secs: f64, y: f64) -> FxInstance {
        let mut o = Opts::new();
        o.set("x", ORIGIN).set("y", y);
        for (k, v) in opts {
            o.set(k, v.clone());
        }
        let mut inst = create_fx(fx, &o);
        for _ in 0..(secs / DT).round() as usize {
            inst.update(DT);
        }
        inst
    }
    /// The move at `secs`, its origin at x = ORIGIN on row 0, with `opts`.
    fn at(fx: &'static Effect, opts: &[(&str, Json)], secs: f64) -> FxInstance {
        at_y(fx, opts, secs, 0.0)
    }
    fn dithered(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.circle(0.0, 0.0, 6.0, A, 0.4);
    }
    static DITHERED: Effect = leaf(Some(dithered), 2.0);
    static CUED_DITHER: Effect = mover(|o| chain(vec![Cue::new(&DITHERED).x(3.0).y(1.0)], o));

    #[test]
    fn a_cues_dither_counts_from_the_cues_own_origin() {
        // the cue sits 3 px right and 1 down of the move: its dither is the lone effect's, moved, not the move's
        let lit = |fx: &'static Effect, x: f64| {
            let mut o = Opts::new();
            o.set("x", x).set("y", 16.0);
            let mut f = create_split_frame(W, 32, 0, 0);
            let mut inst = create_fx(fx, &o);
            inst.update(DT);
            inst.draw(&mut f, None);
            f.pixels(Layer::Base).iter().enumerate().filter(|(_, &c)| c != 0).map(|(i, &c)| (i % W, i / W, c)).collect::<Vec<_>>()
        };
        let lone = |x: f64, y: f64| {
            let mut o = Opts::new();
            o.set("x", x).set("y", y);
            let mut f = create_split_frame(W, 32, 0, 0);
            create_fx(&DITHERED, &o).draw(&mut f, None);
            f.pixels(Layer::Base).iter().enumerate().filter(|(_, &c)| c != 0).map(|(i, &c)| (i % W, i / W, c)).collect::<Vec<_>>()
        };
        let base = lone(ORIGIN + 3.0, 17.0);
        assert!(!base.is_empty());
        for dx in 0..3 {
            let want: Vec<_> = base.iter().map(|&(x, y, c)| (x + dx, y, c)).collect();
            assert_eq!(lit(&CUED_DITHER, ORIGIN + dx as f64), want, "move shifted by {dx}");
        }
    }

    /// Every lit pixel of a move whose origin is on row 4 of a frame 9 rows high, as (x, y, colour), row by row.
    fn cells(fx: &'static Effect, opts: &[(&str, Json)], secs: f64) -> Vec<(usize, usize, u32)> {
        let mut f = create_split_frame(W, 9, 0, 0);
        at_y(fx, opts, secs, 4.0).draw(&mut f, None);
        f.pixels(Layer::Base).iter().enumerate().filter(|(_, &c)| c != 0).map(|(i, &c)| (i % W, i / W, c)).collect()
    }
    /// What the layer shows: x and colour of each lit pixel on row 0.
    fn row(inst: &mut FxInstance, layer: Layer) -> Vec<(usize, u32)> {
        let mut f = create_split_frame(W, 1, 0, 0);
        inst.draw(&mut f, None);
        f.pixels(layer).iter().enumerate().filter(|(_, &c)| c != 0).map(|(x, &c)| (x, c)).collect()
    }
    fn base(fx: &'static Effect, opts: &[(&str, Json)], secs: f64) -> Vec<(usize, u32)> {
        row(&mut at(fx, opts, secs), Layer::Base)
    }
    const O: usize = ORIGIN as usize;

    #[test]
    fn a_cue_starts_at_its_offset_with_its_own_clock() {
        assert_eq!(base(&LATE, &[], 0.4), [(O, A)]);
        // 30 steps of 1/60 s make 0.5 s, the second cue's offset: not there a step before, there at it, brand new
        assert_eq!(base(&LATE, &[], 29.0 * DT), [(O, A)]);
        assert_eq!(base(&LATE, &[], 30.0 * DT), [(O, A), (O + 6, B)]);
        // 6 steps on it is 0.1 s old: at 300 px/s it has moved 30 px from its x of 6
        assert_eq!(base(&LATE, &[], 36.0 * DT), [(O, A), (O + 6 + 30, B)]);
    }

    #[test]
    fn a_cue_ends_at_its_until_or_when_its_effect_is_done() {
        assert_eq!(base(&ENDING, &[], 0.1), [(O, A), (O + 5, B)]);
        assert_eq!(base(&ENDING, &[], 0.25), [(O, A)], "the 0.2 s effect is over, the cue running until 0.3 is not");
        assert_eq!(base(&ENDING, &[], 0.4), []);
    }

    #[test]
    fn a_cues_x_can_be_a_function_of_the_moves_time() {
        assert_eq!(base(&FLYING, &[], 0.1), [(O + 3, A)]);
        assert_eq!(base(&FLYING, &[], 0.4), [(O + 12 + 3, A)]);
    }

    #[test]
    fn a_cues_y_can_be_a_number_or_a_function_of_the_moves_time_and_a_flip_leaves_it_be() {
        // the move's origin is on row 4 and y is down: the first cue 3 up, the second at its x of 5 and 0 down, then 2 down
        assert_eq!(cells(&RISING, &[], 0.1), [(O, 1, A), (O + 5, 4, B)]);
        assert_eq!(cells(&RISING, &[], 0.4), [(O, 1, A), (O + 5, 6, B)]);
        let flip = [("flip", Json::Bool(true))];
        assert_eq!(cells(&RISING, &flip, 0.4), [(O - 1, 1, A), (O - 6, 6, B)]);
    }

    // a hair under a half pixel: the sum with a bigger origin rounds up to it, the sum with a smaller one does not
    static HAIR: Effect = mover(|o| chain(vec![Cue::new(&DOT).x_fn(|_| 3.5 - 4e-15).y_fn(|_| 2.5 - 4e-15)], o));

    #[test]
    fn a_cue_lands_on_the_same_cells_wherever_the_moves_origin_is() {
        let lit = |x: f64, y: f64| {
            let mut o = Opts::new();
            o.set("x", x).set("y", y);
            let mut f = create_split_frame(W, 40, 0, 0);
            let mut inst = create_fx(&HAIR, &o);
            inst.update(DT);
            inst.draw(&mut f, None);
            f.pixels(Layer::Base).iter().enumerate().filter(|(_, &c)| c != 0).map(|(i, &c)| (i % W, i / W, c)).collect::<Vec<_>>()
        };
        assert_eq!(lit(ORIGIN, 4.0), [(O + 4, 7, A)]);
        assert_eq!(lit(ORIGIN + 37.0, 4.0 + 23.0), [(O + 37 + 4, 7 + 23, A)]);
    }

    #[test]
    fn the_offset_grid_is_a_power_of_two_so_a_whole_origin_plus_an_offset_is_exact() {
        assert_eq!(OFFSET_GRID.log2().fract(), 0.0);
        for v in [3.5 - 4e-15, 0.1, 1.0 / 3.0, 119.999_999_999_999_99, -7.7] {
            let g = CueNum::N(v).at(0.0);
            for origin in [1.0, 37.0, 300.0, 4096.0] {
                assert_eq!((origin + g) - origin, g, "{origin} + {g}");
            }
        }
    }

    #[test]
    fn a_looping_cue_goes_on_past_its_effects_length_until_its_until() {
        assert_eq!(base(&LOOPING_CUE, &[], 0.1), [(O, A)]);
        assert_eq!(base(&LOOPING_CUE, &[], 0.3), [(O, A)], "the effect is 0.2 s long, but it loops");
        assert_eq!(base(&LOOPING_CUE, &[], 0.5), []);
    }

    #[test]
    fn flipping_the_move_mirrors_where_and_how_its_cues_are_drawn() {
        let flip = [("flip", Json::Bool(true))];
        // a flipped move is the mirror image of the move about the line between cells O - 1 and O
        let mirror = |row: Vec<(usize, u32)>| -> Vec<(usize, u32)> { row.into_iter().map(|(x, c)| (2 * O - 1 - x, c)).collect() };
        // the cue sits 12 px to the right with its art 3 px right of that
        assert_eq!(base(&FLYING, &[], 0.4), [(O + 12 + 3, A)]);
        assert_eq!(base(&FLYING, &flip, 0.4), mirror(base(&FLYING, &[], 0.4)));
        // a cue that is itself flipped mirrors its art about its own place (cell 3 lands on cell -4 of it),
        // not its place; in a flipped move it turns back to face the way the move does
        assert_eq!(base(&FLIPPED_CUE, &[], 0.1), [(O + 12 - 4, A)]);
        assert_eq!(base(&FLIPPED_CUE, &flip, 0.1), mirror(base(&FLIPPED_CUE, &[], 0.1)));
        assert_eq!(base(&FLIPPED_CUE, &flip, 0.1), [(O - 12 + 3, A)]);
    }

    #[test]
    fn cues_keep_the_back_and_front_passes_of_their_effects() {
        let mut inst = at(&LAYERED, &[], 0.1);
        let mut f = create_split_frame(W, 1, 0, 0);
        inst.draw(&mut f, None);
        assert_eq!(drawn(&f), [Layer::Back, Layer::Base]);
        assert_eq!(f.pixels(Layer::Back)[O + 2], A);
        assert_eq!(f.pixels(Layer::Base)[O + 2 + 1], B);
        // each pass of the move draws only that pass of its cues: what goes behind a character, what goes in front
        for (pass, layer) in [(Pass::Back, Layer::Back), (Pass::Front, Layer::Base)] {
            let mut f = create_split_frame(W, 1, 0, 0);
            inst.draw(&mut f, Some(pass));
            assert_eq!(drawn(&f), [layer], "{pass:?}");
        }
    }

    #[test]
    fn each_cue_gets_its_own_options_and_the_next_seed() {
        // seed 10, 11, 12 at x = dx + seed
        let seed = [("seed", Json::Num(10.0))];
        let xs: Vec<usize> = base(&SEEDS, &seed, 0.1).iter().map(|&(x, _)| x).collect();
        assert_eq!(xs, [O + 10, O + 20 + 11, O + 40 + 12]);
    }

    #[test]
    fn shift_keys_moves_every_key_later_and_along_with_over_laid_on_each_pose() {
        let keys = [key_how(0.0, pose! { x: 2, fx: 5 }, "out"), key(1.0, pose! { x: 4, lean: 3 })];
        let moved = shift_keys(&keys, 0.5, 10.0, &pose! { fx: 9, crouch: 2 });
        assert_eq!(moved.iter().map(|k| k.t).collect::<Vec<_>>(), [0.5, 1.5]);
        assert_eq!(moved.iter().map(|k| k.pose.n("x")).collect::<Vec<_>>(), [12.0, 14.0]);
        assert_eq!(moved.iter().map(|k| k.pose.n("fx")).collect::<Vec<_>>(), [9.0, 9.0], "over wins");
        assert_eq!(moved.iter().map(|k| k.pose.n("crouch")).collect::<Vec<_>>(), [2.0, 2.0]);
        assert_eq!(moved[1].pose.n("lean"), 3.0, "what over does not name is kept");
        assert_eq!((moved[0].how, moved[1].how), (Some("out"), None));
        assert_eq!((keys[0].t, keys[0].pose.n("x"), keys[0].pose.n("fx")), (0.0, 2.0, 5.0), "the original is left alone");
    }

    #[test]
    fn shift_hits_moves_only_the_time() {
        let hits = [Hit { t: 0.3, stop: Some(0.05), shake: Some(0.1), amp: Some(2.0), at: Some(1.0), skin: crate::core::act::Skin::Null, ..Hit::DEFAULT }];
        let moved = shift_hits(&hits, 0.7);
        assert_eq!(moved[0].t, 0.3 + 0.7);
        let still = Hit { t: 0.3, ..moved[0] };
        assert_eq!(format!("{still:?}"), format!("{:?}", hits[0]));
    }
}
