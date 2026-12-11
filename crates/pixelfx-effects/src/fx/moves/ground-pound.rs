use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
use crate::fx::impacts::ground_slam as slam;

const LAND: f64 = 0.62;
const TX: f64 = 80.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ground pound",
        desc: "He coils, leaps out of frame height, hangs, and comes down like a rock: the floor cracks, shock waves race out and throw the target about as they pass.",
        tags: &["move", "impact", "jump", "landing", "shockwave", "one-shot"],
        geometry,
        duration: LAND + 3.2,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "slam_reach": 104,
            "slam_palette": ["#2a1712", "#5e2c1c", "#a4502a", "#e8893a", "#ffc764", "#fff0b4", "#ffffff"],
            "slam_stone": "#4a3f69",
            "seed": 1
        }"##,
        controls: &[
            Control { key: "slam_reach", label: "Shock reach", group: "Shock waves", help: "How far the shock waves race out along the floor, in pixels.", kind: ControlKind::Num { min: 60.0, max: 140.0, step: 1.0 } },
            Control { key: "slam_palette", label: "Impact colours", group: "Colour", help: "Ramp for the cracks and shock waves, dark to white.", kind: ControlKind::Palette },
            Control { key: "slam_stone", label: "Debris colour", group: "Colour", help: "Base colour of the dust and rubble.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let coil = pose! { ..READY, crouch: 8, lean: 4, fx: -6, fy: -14, bx: 3, by: -14, ffx: 8, fbx: -8 };
    let air = pose! { turn: 0.8, crouch: -1, fx: -9, fy: -44, bx: 10, by: -44, ffx: 6, ffy: -8, fbx: -3, fby: -3, toeB: true };
    let top = pose! { ..air, y: -62, fx: -10, fy: -20, bx: 11, by: -20, ffx: 7, ffy: -10, fbx: -4, fby: -10 };
    let down = pose! { turn: 0.8, y: -8, crouch: 0, fx: -5, fy: -40, bx: 6, by: -40, ffx: 3, ffy: -3, fbx: -3, fby: -3, ghost: 1 };
    let hero = pose! { y: 0, crouch: 8, lean: 5, fx: 13, fy: -8, bx: -6, by: -23, ffx: 11, fbx: -10 };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(-0.5, READY.clone()),
            key(-0.16, coil.clone()),
            key(0.0, pose! { ..coil, crouch: 7 }),
            key_how(0.03, pose! { ..air, y: -10, ghost: 1 }, "snap"),
            key_how(0.26, pose! { ..top, y: -60 }, "out"),
            key(0.42, top),
            key_how(LAND - 0.005, pose! { ..down, y: -4 }, "in"),
            key_how(LAND, hero.clone(), "snap"),
            key(LAND + 0.8, pose! { ..hero, crouch: 6 }),
            key(LAND + 1.3, pose! { ..hero, crouch: 5, lean: 3, fx: 13, fy: -15, bx: -5, by: -20 }),
            key(LAND + 1.8, READY.clone()),
            key(LAND + 3.2, READY.clone()),
        ]),
        hits: vec![
            Hit { t: LAND, stop: Some(0.2), shake: Some(0.5), amp: Some(4.0), target: false, ..Hit::DEFAULT },
            Hit { t: LAND + 0.14, stop: Some(0.04), push: Some(3.0), straw: Some(26.0), y: Some(-8.0), ..Hit::DEFAULT },
            Hit { t: LAND + 0.44, push: Some(-1.6), straw: Some(8.0), y: Some(-8.0), flash: Some(0.0), ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: 0.03, x: 0.0, n: Some(8.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(cues(o), o)
}

fn cues(o: &Opts) -> Vec<Cue> {
    let get = |k: &str| o.get(k).expect("option").clone();
    vec![Cue::new(&slam::EFFECT).t(LAND).opt("reach", o.num("slam_reach")).opt("palette", get("slam_palette")).opt("stone", get("slam_stone"))]
}

fn geometry(o: &Opts) -> Geometry {
    cue_reach(&cues(o)[0], [0.0; 2], [0.0; 2]).geometry()
}
