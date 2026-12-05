use pixelfx::core::*;
use crate::fx::arcane::spell_charge as charge;
use crate::fx::explosions::small_explosion as blast;
use crate::fx::fire::fireball;

const THROW: f64 = 0.95;
const FLY: f64 = 0.46;
const HIT: f64 = THROW + FLY;
const SPEED: f64 = 340.0;
const TX: f64 = 190.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fireball throw",
        desc: "He gathers fire in his hand, leans back and hurls it: the ball flies, the target takes it in a blast and comes out charred.",
        tags: &["move", "fire", "spell", "projectile", "explosion", "one-shot"],
        size: [356.0, 244.0],
        origin: [64.0, 198.0],
        duration: HIT + 5.4,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "seed": 1 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let hold = pose! { ..READY, x: -3, crouch: 4, lean: 2, fx: 18, fy: -22, bx: 11, by: -17, ffx: 10, fbx: -8 };
    let thrown = pose! { ..READY, x: 9, crouch: 4, lean: 6, fx: 19, fy: -22, bx: -6, by: -24, ffx: 13, fbx: -10, toeB: true };
    let flinch = pose! { turn: 0.9, x: 7, crouch: 5, lean: -3, fx: -4, fy: -36, bx: 5, by: -33, ffx: 4, fbx: -4 };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(-0.42, pose! { ..READY, x: -3 }),
            key(0.08, hold.clone()),
            key(0.5, hold.clone()),
            key(THROW - 0.03, pose! { ..hold, crouch: 5, lean: -2, fx: 17, bx: 5, by: -20 }),
            key_how(THROW, thrown.clone(), "snap"),
            key(HIT - 0.02, pose! { ..thrown, crouch: 3, lean: 4 }),
            key_how(HIT, flinch.clone(), "snap"),
            key(HIT + 0.7, pose! { ..flinch, crouch: 3, lean: -2 }),
            key(HIT + 1.4, pose! { ..READY, x: 4 }),
            key(HIT + 2.1, pose! { ..READY, x: -3 }),
            key(HIT + 5.4, pose! { ..READY, x: -3 }),
        ]),
        hits: vec![
            Hit { t: HIT, stop: Some(0.18), shake: Some(0.38), amp: Some(3.0), push: Some(3.4), straw: Some(34.0), skin: Skin::Is("char"), ..Hit::DEFAULT },
            Hit { t: HIT + 4.8, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: THROW, x: 13.0, n: Some(7.0), dir: Some(1.0), c: None }],
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let palette: Vec<js::Json> = pal::FIRE.iter().map(|&s| js::Json::from(s)).collect();
    chain(
        vec![
            Cue::new(&charge::EFFECT).t(0.08).until(THROW).opt("palette", palette),
            Cue::new(&fireball::EFFECT).t(THROW).until(HIT).x_fn(|t| 28.0 + (t - THROW) * SPEED).y(-22.0),
            Cue::new(&blast::EFFECT).t(HIT).x(TX),
        ],
        o,
    )
}
