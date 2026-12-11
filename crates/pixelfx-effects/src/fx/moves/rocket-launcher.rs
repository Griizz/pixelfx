use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
use crate::fx::explosions::small_explosion as blast;
use crate::fx::projectiles::{muzzle_shotgun as muzzle, rocket};

const FIRE: f64 = 0.6;
const FLY: f64 = 0.56;
const HIT: f64 = FIRE + FLY;
const TX: f64 = 200.0;
const MY: f64 = -21.0;
const MX: f64 = 34.0;
const RUN: f64 = TX - MX - 16.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Rocket launcher",
        desc: "He drops to one knee, shoulders the tube and fires: the kick shoves him back along the floor, the rocket crawls out on its jet and the target goes up.",
        tags: &["move", "gun", "rocket", "projectile", "explosion", "one-shot"],
        geometry,
        duration: HIT + 5.4,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "muzzle_palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "rocket_palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "metal": ["#0f0d16", "#25243a", "#3e4058", "#61667f", "#8e97b0", "#c4cce0", "#f2f6ff"],
            "paint": ["#3a0d14", "#7c1a22", "#bd2f2c", "#ec5a45", "#ff9b7e"],
            "blast_size": 1,
            "blast_palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "blast_stone": "#4a3f69",
            "seed": 1
        }"##,
        controls: &[
            Control { key: "muzzle_palette", label: "Muzzle flash colours", group: "Muzzle", help: "Ramp for the flash at the launcher.", kind: ControlKind::Palette },
            Control { key: "rocket_palette", label: "Exhaust colours", group: "Rocket", help: "Ramp for the rocket's exhaust flame.", kind: ControlKind::Palette },
            Control { key: "metal", label: "Body colours", group: "Rocket", help: "Ramp for the rocket's metal body.", kind: ControlKind::Palette },
            Control { key: "paint", label: "Paint colours", group: "Rocket", help: "Ramp for the paint on the rocket's nose and fins.", kind: ControlKind::Palette },
            Control { key: "blast_size", label: "Blast size", group: "Blast", help: "How large the explosion on impact is.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "blast_palette", label: "Blast colours", group: "Blast", help: "Ramp for the explosion, dark to white-hot.", kind: ControlKind::Palette },
            Control { key: "blast_stone", label: "Debris colour", group: "Blast", help: "Base colour of the debris the blast throws.", kind: ControlKind::Color },
        ],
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
    chain(cues(o), o)
}

fn cues(o: &Opts) -> Vec<Cue> {
    let get = |k: &str| o.get(k).expect("option").clone();
    vec![
        Cue::new(&muzzle::EFFECT).t(FIRE).x(MX).opt("height", -MY).opt("palette", get("muzzle_palette")),
        Cue::new(&rocket::EFFECT)
            .t(FIRE)
            .until(HIT)
            .x_fn(|t| MX + 10.0 + js::pow(t - FIRE, 1.5) * (RUN / js::pow(FLY, 1.5)))
            .y(MY)
            .opt("palette", get("rocket_palette"))
            .opt("metal", get("metal"))
            .opt("paint", get("paint")),
        Cue::new(&blast::EFFECT).t(HIT).x(TX).opt("size", o.num("blast_size")).opt("palette", get("blast_palette")).opt("stone", get("blast_stone")),
    ]
}

fn geometry(o: &Opts) -> Geometry {
    let c = cues(o);
    cue_reach(&c[0], [MX; 2], [0.0; 2])
        .union(cue_reach(&c[1], [MX + 10.0, MX + 10.0 + RUN], [MY; 2]))
        .union(cue_reach(&c[2], [TX; 2], [0.0; 2]))
        .geometry()
}
