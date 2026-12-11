use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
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
        geometry,
        duration: HIT - 0.62 + 5.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "circle_palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"],
            "meteor_palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "meteor_stone": "#4a3f69",
            "meteor_rock": ["#120e16", "#2a2230", "#463a4a", "#6a5a66"],
            "seed": 1
        }"##,
        controls: &[
            Control { key: "circle_palette", label: "Circle colours", group: "Circle", help: "Ramp for the magic circle drawn round him.", kind: ControlKind::Palette },
            Control { key: "meteor_palette", label: "Flame colours", group: "Meteor", help: "Ramp for the fire wrapped round the falling rock and the blast.", kind: ControlKind::Palette },
            Control { key: "meteor_rock", label: "Rock colours", group: "Meteor", help: "Ramp for the rock itself.", kind: ControlKind::Palette },
            Control { key: "meteor_stone", label: "Debris colour", group: "Meteor", help: "Base colour of the dust and rubble.", kind: ControlKind::Color },
        ],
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
    chain(cues(o), o)
}

fn cues(o: &Opts) -> Vec<Cue> {
    let get = |k: &str| o.get(k).expect("option").clone();
    vec![
        Cue::new(&circle::EFFECT).t(0.0).opt("palette", get("circle_palette")),
        Cue::new(&meteor::EFFECT)
            .t(HIT - 0.62)
            .x(TX)
            .opt("palette", get("meteor_palette"))
            .opt("rock", get("meteor_rock"))
            .opt("stone", get("meteor_stone")),
    ]
}

fn geometry(o: &Opts) -> Geometry {
    let c = cues(o);
    cue_reach(&c[0], [0.0; 2], [0.0; 2]).union(cue_reach(&c[1], [TX; 2], [0.0; 2])).geometry()
}
