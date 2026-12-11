use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
use crate::fx::impacts::hit_spark as spark;
use crate::fx::projectiles::arrow;

const LOOSE: f64 = 0.56;
const FLY: f64 = 0.24;
const HIT: f64 = LOOSE + FLY;
const TX: f64 = 180.0;
const FROM: f64 = 30.0;
const SPEED: f64 = (TX - FROM) / FLY;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Arrow shot",
        desc: "He raises the bow, draws to his cheek, holds his breath and looses: the string snaps forward, the arrow crosses the floor and thuds home.",
        tags: &["move", "bow", "arrow", "projectile", "ranged", "one-shot"],
        geometry,
        duration: 1.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "fletching": ["#7a1f2c", "#b8323c", "#e8e2d6", "#ffffff"],
            "wood": ["#3a2414", "#6e4422", "#a8723c", "#d8a868"],
            "steel": ["#2e3648", "#5a6680", "#9aa6ba", "#dfe7f2"],
            "wind": "#b8c8e8",
            "impact_height": 30,
            "spark": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffe26b", "#fff3a6", "#ffffff"],
            "seed": 1
        }"##,
        controls: &[
            Control { key: "fletching", label: "Fletching colours", group: "Arrow", help: "Ramp for the arrow's feathers and tail glow.", kind: ControlKind::Palette },
            Control { key: "wood", label: "Shaft colours", group: "Arrow", help: "Ramp for the wooden shaft.", kind: ControlKind::Palette },
            Control { key: "steel", label: "Head colours", group: "Arrow", help: "Ramp for the steel arrowhead.", kind: ControlKind::Palette },
            Control { key: "wind", label: "Wind streak", group: "Arrow", help: "Colour of the air streaks trailing the arrow.", kind: ControlKind::Color },
            Control { key: "impact_height", label: "Impact height", group: "Impact", help: "How high above the floor the arrow lands, in pixels.", kind: ControlKind::Num { min: 14.0, max: 46.0, step: 1.0 } },
            Control { key: "spark", label: "Impact colours", group: "Impact", help: "Ramp for the hit spark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let rest = pose! { ..READY, weapon: "bow", sa: -0.4, fx: 12, fy: -20, bx: 6, by: -17 };
    let aim = pose! { ..rest, crouch: 3, lean: 1, fx: 18, fy: -28, sa: 0, bx: 10, by: -27, nocked: true, ffx: 11, fbx: -9 };
    let drawn = pose! { ..aim, crouch: 4, lean: -2, fx: 18, bx: -3, by: -29, pull: true };
    let loosed = pose! { ..aim, crouch: 3, lean: 2, fx: 19, fy: -28, bx: -9, by: -32, nocked: false, pull: false };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(-0.44, rest.clone()),
            key(-0.14, aim),
            key(0.16, drawn.clone()),
            key(LOOSE, pose! { ..drawn, crouch: 4 }),
            key_how(LOOSE + 0.002, loosed.clone(), "snap"),
            key(1.1, pose! { ..loosed, bx: -6, by: -25 }),
            key(1.6, rest.clone()),
            key(1.9, rest),
        ]),
        hits: vec![Hit { t: HIT, stop: Some(0.07), shake: Some(0.12), amp: Some(2.0), push: Some(2.2), straw: Some(14.0), y: Some(-28.0), ..Hit::DEFAULT }],
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(cues(o), o)
}

fn cues(o: &Opts) -> Vec<Cue> {
    let get = |k: &str| o.get(k).expect("option").clone();
    vec![
        Cue::new(&arrow::EFFECT)
            .t(LOOSE)
            .until(HIT)
            .x_fn(|t| FROM + (t - LOOSE) * SPEED)
            .y(-28.0)
            .opt("palette", get("fletching"))
            .opt("wood", get("wood"))
            .opt("steel", get("steel"))
            .opt("wind", get("wind")),
        Cue::new(&spark::EFFECT).t(HIT).x(TX - 10.0).opt("height", o.num("impact_height")).opt("palette", get("spark")),
    ]
}

fn geometry(o: &Opts) -> Geometry {
    let c = cues(o);
    cue_reach(&c[0], [FROM, TX], [-28.0, -28.0]).union(cue_reach(&c[1], [TX - 10.0; 2], [0.0; 2])).geometry()
}
