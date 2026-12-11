use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
use crate::fx::arcane::spell_charge as charge;
use crate::fx::ice::{ice_lance as lance, snowflake_burst as burst};

const THROW: f64 = 0.8;
const FLY: f64 = 0.34;
const HIT: f64 = THROW + FLY;
const TX: f64 = 170.0;
const FROM: f64 = 34.0;
const SPEED: f64 = (TX - FROM) / FLY;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ice lance throw",
        desc: "Frost gathers into a spear in his hand, he throws it like a javelin, and the target ices over in a burst of snowflakes and shivers.",
        tags: &["move", "ice", "spell", "projectile", "one-shot"],
        geometry,
        duration: HIT + 3.2,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "charge_palette": ["#0c1430", "#162c5c", "#1f4f94", "#2f7fcc", "#58b4ec", "#9bdcff", "#d8f4ff", "#ffffff"],
            "lance_length": 40,
            "lance_palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"],
            "burst_count": 9,
            "burst_palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"],
            "seed": 1
        }"##,
        controls: &[
            Control { key: "charge_palette", label: "Charge colours", group: "Charge", help: "Ramp for the glow gathering in his hand.", kind: ControlKind::Palette },
            Control { key: "lance_length", label: "Lance length", group: "Lance", help: "How long the flying ice lance is, in pixels.", kind: ControlKind::Num { min: 24.0, max: 56.0, step: 1.0 } },
            Control { key: "lance_palette", label: "Lance colours", group: "Lance", help: "Ramp for the lance, dark to white.", kind: ControlKind::Palette },
            Control { key: "burst_count", label: "Snowflakes", group: "Burst", help: "Snowflakes thrown out where the lance lands.", kind: ControlKind::Count { min: 4, max: 14 } },
            Control { key: "burst_palette", label: "Burst colours", group: "Burst", help: "Ramp for the snowflakes.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let hold = pose! { ..READY, x: -3, crouch: 4, lean: 2, fx: 18, fy: -22, bx: 11, by: -17, ffx: 10, fbx: -8 };
    let thrown = pose! { ..READY, x: 9, crouch: 4, lean: 6, fx: 19, fy: -24, bx: -6, by: -24, ffx: 13, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(vec![
            key(-0.4, pose! { ..READY, x: -3 }),
            key(0.06, hold.clone()),
            key(THROW - 0.2, hold.clone()),
            key(THROW - 0.03, pose! { ..hold, crouch: 5, lean: -2, fx: 17, bx: 5, by: -20 }),
            key_how(THROW, thrown.clone(), "snap"),
            key(HIT + 0.3, pose! { ..thrown, crouch: 3, lean: 4 }),
            key(HIT + 0.9, pose! { ..READY, x: -3 }),
            key(HIT + 3.2, pose! { ..READY, x: -3 }),
        ]),
        hits: vec![
            Hit { t: HIT, stop: Some(0.13), shake: Some(0.2), amp: Some(2.0), push: Some(2.4), straw: Some(12.0), skin: Skin::Is("ice"), shiver: Some(1.4), y: Some(-26.0), ..Hit::DEFAULT },
            Hit { t: 2.75, push: Some(0.3), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: THROW, x: 13.0, n: Some(6.0), dir: Some(1.0), c: Some("#d8f2ff") }],
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(cues(o), o)
}

fn cues(o: &Opts) -> Vec<Cue> {
    let get = |k: &str| o.get(k).expect("option").clone();
    vec![
        Cue::new(&charge::EFFECT).t(0.06).until(THROW).opt("palette", get("charge_palette")),
        Cue::new(&lance::EFFECT)
            .t(THROW)
            .until(HIT)
            .x_fn(|t| FROM + (t - THROW) * SPEED)
            .y(-24.0)
            .opt("length", o.num("lance_length"))
            .opt("palette", get("lance_palette")),
        Cue::new(&burst::EFFECT).t(HIT).x(TX).y(-26.0).opt("count", o.num("burst_count")).opt("palette", get("burst_palette")),
    ]
}

fn geometry(o: &Opts) -> Geometry {
    let c = cues(o);
    cue_reach(&c[0], [0.0; 2], [0.0; 2])
        .union(cue_reach(&c[1], [FROM, TX], [-24.0; 2]))
        .union(cue_reach(&c[2], [TX; 2], [-26.0; 2]))
        .geometry()
}
