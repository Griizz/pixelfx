use pixelfx::core::*;
use crate::fx::holy::smite;

const BOLT: f64 = 0.47;
const TX: f64 = 118.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Holy smite",
        desc: "Both hands go up and a glint marks the target; he brings them down and a bolt of light drops like a hammer, leaving the target blanched.",
        tags: &["move", "holy", "spell", "strike", "one-shot"],
        size: [252.0, 182.0],
        origin: [42.0, 151.0],
        duration: 2.8,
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
    let up = pose! { turn: 1.15, crouch: -1, fx: -7, fy: -44, bx: 8, by: -44, ffx: -3, fbx: 4 };
    let down = pose! { ..READY, crouch: 5, lean: 5, fx: 17, fy: -29, bx: 13, by: -25, ffx: 12, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(-0.42, READY.clone()),
            key(-0.04, up.clone()),
            key(BOLT - 0.01, pose! { ..up, y: -1 }),
            key_how(BOLT, down.clone(), "snap"),
            key(1.1, pose! { ..down, crouch: 3, lean: 3 }),
            key(1.7, READY.clone()),
            key(2.8, READY.clone()),
        ]),
        hits: vec![
            Hit { t: BOLT, stop: Some(0.14), shake: Some(0.32), amp: Some(3.0), push: Some(2.8), straw: Some(24.0), skin: Skin::Is("holy"), y: Some(-30.0), ..Hit::DEFAULT },
            Hit { t: 2.3, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: BOLT, x: 14.0, n: Some(6.0), dir: Some(1.0), c: None }],
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(vec![Cue::new(&smite::EFFECT).t(0.0).x(TX)], o)
}
