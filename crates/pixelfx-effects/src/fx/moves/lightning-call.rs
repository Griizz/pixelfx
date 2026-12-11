use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
use crate::fx::lightning::lightning_strike as strike;

const BOLT: f64 = 0.76;
const TX: f64 = 130.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Lightning call",
        desc: "An arm goes up, a sigil lights under the target, and on the downswing a thick bolt comes down on it; the target jolts through the aftershocks.",
        tags: &["move", "lightning", "spell", "strike", "one-shot"],
        geometry,
        duration: 3.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "bolt_palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"],
            "bolt_sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"],
            "seed": 1
        }"##,
        controls: &[
            Control { key: "bolt_palette", label: "Bolt colours", group: "Colour", help: "Ramp for the bolt and glow, dark to white.", kind: ControlKind::Palette },
            Control { key: "bolt_sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks thrown off the strike.", kind: ControlKind::Palette },
        ],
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
    chain(cues(o), o)
}

fn cues(o: &Opts) -> Vec<Cue> {
    let get = |k: &str| o.get(k).expect("option").clone();
    vec![Cue::new(&strike::EFFECT).t(0.0).x(TX).opt("palette", get("bolt_palette")).opt("sparks", get("bolt_sparks"))]
}

fn geometry(o: &Opts) -> Geometry {
    cue_reach(&cues(o)[0], [TX; 2], [0.0; 2]).geometry()
}
