use pixelfx::core::*;
use crate::fx::lightning::lightning_strike as strike;

const BOLT: f64 = 0.76;
const TX: f64 = 130.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Lightning call",
        desc: "An arm goes up, a sigil lights under the target, and on the downswing a thick bolt comes down on it; the target jolts through the aftershocks.",
        tags: &["move", "lightning", "spell", "strike", "one-shot"],
        size: [290.0, 266.0],
        origin: [42.0, 231.0],
        duration: 3.0,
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
    let up = pose! { ..READY, crouch: 1, lean: -2, fx: 2, fy: -44, bx: 8, by: -19, ffx: 7, fbx: -5 };
    let down = pose! { ..READY, crouch: 5, lean: 5, fx: 18, fy: -27, bx: -7, by: -24, ffx: 12, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(0.0, READY.clone()),
            key(0.26, up.clone()),
            key(BOLT - 0.04, pose! { ..up, y: -1, crouch: -1 }),
            key_how(BOLT, down.clone(), "snap"),
            key(1.4, pose! { ..down, crouch: 3, lean: 4 }),
            key(2.0, READY.clone()),
            key(3.0, READY.clone()),
        ]),
        hits: vec![
            Hit { t: BOLT, stop: Some(0.14), shake: Some(0.32), amp: Some(3.0), push: Some(2.8), straw: Some(24.0), skin: Skin::Is("shock"), shiver: Some(1.2), ..Hit::DEFAULT },
            Hit { t: 1.04, stop: Some(0.03), push: Some(1.2), straw: Some(8.0), ..Hit::DEFAULT },
            Hit { t: 1.26, stop: Some(0.03), push: Some(-1.0), straw: Some(6.0), ..Hit::DEFAULT },
            Hit { t: 2.5, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: BOLT, x: 14.0, n: Some(6.0), dir: Some(1.0), c: None }],
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(vec![Cue::new(&strike::EFFECT).t(0.0).x(TX)], o)
}
