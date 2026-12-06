use pixelfx::core::*;
use crate::fx::arcane::magic_circle_cast as circle;
use crate::fx::fire::meteor;

const BOLT: f64 = 1.52;
const HIT: f64 = 2.05;
const TX: f64 = 170.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Meteor call",
        desc: "A long chant: a circle draws itself round him, it flares, he points, and a burning rock comes down on the target and flattens the scene.",
        tags: &["move", "fire", "spell", "meteor", "ultimate", "one-shot"],
        size: [380.0, 240.0],
        origin: [92.0, 212.0],
        duration: HIT - 0.62 + 5.0,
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
    let chant = pose! { turn: 1.1, crouch: 1, fx: -1, fy: -26, bx: 2, by: -26, armsFront: true, hy: 1, ffx: -3, fbx: 4 };
    let up = pose! { turn: 1.15, crouch: -1, fx: -7, fy: -44, bx: 8, by: -44, ffx: -3, fbx: 4 };
    let point = pose! { ..READY, crouch: 3, lean: 5, fx: 17, fy: -37, bx: -6, by: -24, ffx: 12, fbx: -9, toeB: true };
    let flinch = pose! { turn: 0.9, x: -3, crouch: 6, lean: -4, fx: -4, fy: -36, bx: 5, by: -33, ffx: 4, fbx: -4 };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(-0.34, READY.clone()),
            key(0.0, chant.clone()),
            key(0.75, pose! { ..chant, crouch: 2 }),
            key(1.4, up.clone()),
            key(BOLT - 0.02, pose! { ..up, y: -1 }),
            key_how(BOLT, point.clone(), "snap"),
            key(HIT - 0.02, pose! { ..point, crouch: 3 }),
            key_how(HIT, flinch.clone(), "snap"),
            key(HIT + 0.9, pose! { ..flinch, crouch: 3, lean: -2 }),
            key(HIT + 1.7, pose! { ..READY, x: 0 }),
            key(HIT + 4.3, READY.clone()),
        ]),
        hits: vec![
            Hit { t: BOLT, stop: Some(0.06), shake: Some(0.16), amp: Some(2.0), target: false, ..Hit::DEFAULT },
            Hit { t: HIT, stop: Some(0.22), shake: Some(0.55), amp: Some(4.0), push: Some(3.8), straw: Some(44.0), skin: Skin::Is("char"), ..Hit::DEFAULT },
            Hit { t: HIT + 3.9, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(
        vec![
            Cue::new(&circle::EFFECT).t(0.0),
            Cue::new(&meteor::EFFECT).t(HIT - 0.62).x(TX),
        ],
        o,
    )
}
