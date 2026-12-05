use pixelfx::core::*;
use crate::fx::explosions::small_explosion as blast;
use crate::fx::projectiles::{muzzle_shotgun as muzzle, rocket};

const FIRE: f64 = 0.6;
const FLY: f64 = 0.56;
const HIT: f64 = FIRE + FLY;
const TX: f64 = 200.0;
const MY: f64 = -21.0;
const MX: f64 = 34.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Rocket launcher",
        desc: "He drops to one knee, shoulders the tube and fires: the kick shoves him back along the floor, the rocket crawls out on its jet and the target goes up.",
        tags: &["move", "gun", "rocket", "projectile", "explosion", "one-shot"],
        size: [480.0, 244.0],
        origin: [178.0, 198.0],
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
    let rest = pose! { ..READY, weapon: "launcher", two: true, sa: -1, fx: 9, fy: -19 };
    let kneel = pose! { ..READY, weapon: "launcher", two: true, sa: 0, fx: 9, fy: -17, crouch: 6, lean: 2, ffx: 12, fbx: -9 };
    let kicked = pose! { ..kneel, x: -6, sa: -0.12, fx: 4, fy: -19, lean: -4, crouch: 5 };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(-0.52, rest.clone()),
            key(-0.18, kneel.clone()),
            key(FIRE - 0.001, pose! { ..kneel, crouch: 7 }),
            key_how(FIRE, kicked, "snap"),
            key(FIRE + 0.36, pose! { ..kneel, x: -6 }),
            key(HIT + 0.9, pose! { ..kneel, x: -6, crouch: 5, lean: 1 }),
            key(HIT + 1.5, pose! { ..rest, x: -3 }),
            key(HIT + 2.2, pose! { ..rest, x: 0 }),
            key(HIT + 5.4, rest),
        ]),
        hits: vec![
            Hit { t: FIRE, stop: Some(0.06), shake: Some(0.22), amp: Some(2.0), target: false, ..Hit::DEFAULT },
            Hit { t: HIT, stop: Some(0.2), shake: Some(0.45), amp: Some(4.0), push: Some(3.8), straw: Some(44.0), skin: Skin::Is("char"), ..Hit::DEFAULT },
            Hit { t: HIT + 4.8, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: FIRE, x: -16.0, n: Some(10.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(
        vec![
            Cue::new(&muzzle::EFFECT).t(FIRE).x(MX).opt("height", -MY),
            Cue::new(&rocket::EFFECT)
                .t(FIRE)
                .until(HIT)
                .x_fn(|t| MX + 10.0 + js::pow(t - FIRE, 1.5) * ((TX - MX - 16.0) / js::pow(FLY, 1.5)))
                .y(MY),
            Cue::new(&blast::EFFECT).t(HIT).x(TX),
        ],
        o,
    )
}
