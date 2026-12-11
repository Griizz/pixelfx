use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
use crate::fx::impacts::crit_hit as crit;
use crate::fx::melee::sword_slash as slash;

const CUT: f64 = 0.16;
const HIT: f64 = CUT + 0.06;
const AT: f64 = 116.0;
const TX: f64 = 176.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Dash strike",
        desc: "A crouch, then he's across the floor in a blur of after-images and already cutting: a critical hit, a beat, and he hops back to where he started.",
        tags: &["move", "melee", "sword", "dash", "crit", "one-shot"],
        geometry,
        duration: 2.3,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "slash_radius": 42,
            "slash_thick": 12,
            "slash_glow": 0.5,
            "slash_palette": ["#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#b8c9e8", "#e8f1ff", "#ffffff"],
            "slash_sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "crit_height": 28,
            "crit_palette": ["#2a0510", "#5c0a1c", "#a3142a", "#e0302c", "#ff7a2a", "#ffc23d", "#fff09a", "#ffffff"],
            "seed": 1
        }"##,
        controls: &[
            Control { key: "slash_radius", label: "Slash radius", group: "Slash", help: "How wide the curve of the cut is, in pixels.", kind: ControlKind::Num { min: 30.0, max: 50.0, step: 1.0 } },
            Control { key: "slash_thick", label: "Slash thickness", group: "Slash", help: "How thick the crescent is at its widest.", kind: ControlKind::Num { min: 6.0, max: 16.0, step: 0.5 } },
            Control { key: "slash_glow", label: "Slash glow", group: "Slash", help: "Strength of the light riding the swing.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.02 } },
            Control { key: "slash_palette", label: "Slash colours", group: "Slash", help: "Ramp for the crescent, dark to white.", kind: ControlKind::Palette },
            Control { key: "slash_sparks", label: "Slash spark colours", group: "Slash", help: "Colours of the sparks the cut throws.", kind: ControlKind::Palette },
            Control { key: "crit_height", label: "Crit height", group: "Critical hit", help: "How high above the floor the critical hit lands, in pixels.", kind: ControlKind::Num { min: 14.0, max: 44.0, step: 1.0 } },
            Control { key: "crit_palette", label: "Crit colours", group: "Critical hit", help: "Ramp for the critical hit burst.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let guard = pose! { ..READY, weapon: "sword", fx: 12, fy: -21, sa: -0.85 };
    let low = pose! { ..guard, crouch: 6, lean: 6, fx: -3, fy: -17, sa: 3.05, bx: 9, by: -23, ffx: 11, fbx: -10 };
    let cock = pose! { ..guard, x: AT - 4.0, crouch: 3, lean: -2, fx: -7, fy: -35, sa: -2.65, bx: 9, by: -25, armsFront: true, ffx: 9, fbx: -7 };
    let cut = pose! { ..guard, x: AT, crouch: 2, lean: 3, fx: 16, fy: -37, sa: -1.45, bx: -7, by: -24, ffx: 11, fbx: -10 };
    let down = pose! { ..guard, x: AT + 2.0, crouch: 5, lean: 5, fx: 20, fy: -21, sa: 0.62, bx: -9, by: -24, ffx: 13, fbx: -10, toeB: true };
    let hop = pose! { ..guard, y: -14, crouch: 0, lean: -3, fx: 13, fy: -31, sa: -0.9, bx: -8, by: -28, ffx: 6, ffy: -8, fbx: -6, fby: -6, ghost: 1 };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(-0.5, pose! { ..guard, x: 0 }),
            key(-0.16, pose! { ..low, x: -2 }),
            key(-0.01, pose! { ..low, x: -3, crouch: 6 }),
            key_how(0.0, pose! { ..low, x: 8, ghost: 1 }, "snap"),
            key_how(0.14, pose! { ..low, x: AT - 6.0, ghost: 1 }, "line"),
            key_how(0.145, cock, "snap"),
            key_how(CUT, cut, "snap"),
            key_how(HIT, down.clone(), "snap"),
            key(0.75, pose! { ..down, crouch: 4, lean: 4 }),
            key(1.25, pose! { ..guard, x: AT + 2.0 }),
            key_how(1.32, pose! { ..guard, x: AT + 2.0, crouch: 5, lean: -2 }, "snap"),
            key_how(1.4, pose! { ..hop, x: AT - 28.0 }, "snap"),
            key_how(1.6, pose! { ..hop, x: 22, y: -18 }, "line"),
            key_how(1.74, pose! { ..guard, x: 0, y: 0, crouch: 5 }, "line"),
            key(2.2, pose! { ..guard, x: 0 }),
        ]),
        hits: vec![Hit { t: HIT, stop: Some(0.17), shake: Some(0.26), amp: Some(3.0), push: Some(3.4), straw: Some(32.0), ..Hit::DEFAULT }],
        dust: vec![
            Dust { t: 0.0, x: 0.0, n: Some(8.0), dir: Some(-1.0), c: None },
            Dust { t: 0.14, x: AT - 6.0, n: Some(7.0), dir: None, c: None },
            Dust { t: 1.74, x: 0.0, n: Some(6.0), dir: None, c: None },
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
        Cue::new(&slash::EFFECT)
            .t(CUT)
            .x(AT)
            .opt("radius", o.num("slash_radius"))
            .opt("thick", o.num("slash_thick"))
            .opt("glow", o.num("slash_glow"))
            .opt("palette", get("slash_palette"))
            .opt("sparks", get("slash_sparks")),
        Cue::new(&crit::EFFECT).t(HIT).x(TX - 10.0).opt("height", o.num("crit_height")).opt("palette", get("crit_palette")),
    ]
}

fn geometry(o: &Opts) -> Geometry {
    let c = cues(o);
    cue_reach(&c[0], [AT; 2], [0.0; 2]).union(cue_reach(&c[1], [TX - 10.0; 2], [0.0; 2])).geometry()
}
