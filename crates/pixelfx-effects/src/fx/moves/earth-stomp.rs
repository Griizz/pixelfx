use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
use crate::fx::nature::earth_spike as spike;

const STOMP: f64 = 0.06;
const RAM: f64 = STOMP + 0.43;
const TX: f64 = 112.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Earth stomp",
        desc: "A knee comes up, the boot slams down, the floor heaves under the target and a stone spike rams up through it.",
        tags: &["move", "earth", "spell", "stomp", "one-shot"],
        geometry,
        duration: STOMP + 3.4,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "spike_height": 62,
            "spike_palette": ["#120c0c", "#251917", "#3b2a24", "#553d31", "#715440", "#8f6e52", "#b8966e", "#e6d0a8"],
            "spike_glow": ["#4a1a0c", "#a8401a", "#ff8a2a", "#ffd27a", "#fff4d0"],
            "seed": 1
        }"##,
        controls: &[
            Control { key: "spike_height", label: "Spike height", group: "Spike", help: "How tall the stone spike rams up, in pixels.", kind: ControlKind::Num { min: 30.0, max: 80.0, step: 1.0 } },
            Control { key: "spike_palette", label: "Stone colours", group: "Colour", help: "Ramp for the spike and heaved floor.", kind: ControlKind::Palette },
            Control { key: "spike_glow", label: "Glow colours", group: "Colour", help: "Ramp for the glow in the cracks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let knee = pose! { ..READY, crouch: 1, lean: -3, fx: 3, fy: -34, bx: 11, by: -30, ffx: 9, ffy: -15, fbx: -5 };
    let slam = pose! { ..READY, crouch: 7, lean: 3, fx: 14, fy: -14, bx: -5, by: -18, ffx: 11, fbx: -9 };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(-0.5, READY.clone()),
            key(-0.14, knee.clone()),
            key(STOMP - 0.005, pose! { ..knee, ffy: -17 }),
            key_how(STOMP, slam.clone(), "snap"),
            key(RAM + 0.5, pose! { ..slam, crouch: 5 }),
            key(RAM + 1.1, READY.clone()),
            key(STOMP + 3.4, READY.clone()),
        ]),
        hits: vec![
            Hit { t: STOMP, stop: Some(0.1), shake: Some(0.2), amp: Some(3.0), target: false, ..Hit::DEFAULT },
            Hit { t: RAM, stop: Some(0.14), shake: Some(0.28), amp: Some(3.0), push: Some(-3.2), straw: Some(30.0), y: Some(-10.0), ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: STOMP, x: 11.0, n: Some(9.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(cues(o), o)
}

fn cues(o: &Opts) -> Vec<Cue> {
    let get = |k: &str| o.get(k).expect("option").clone();
    vec![Cue::new(&spike::EFFECT).t(STOMP).x(TX).opt("height", o.num("spike_height")).opt("palette", get("spike_palette")).opt("glow", get("spike_glow"))]
}

fn geometry(o: &Opts) -> Geometry {
    cue_reach(&cues(o)[0], [TX; 2], [0.0; 2]).geometry()
}
