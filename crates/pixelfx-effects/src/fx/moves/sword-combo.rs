use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
use crate::fx::melee::{double_slash as double, heavy_cleave as cleave, sword_slash as slash};

const A: f64 = 0.0;
const B: f64 = 0.5;
const C: f64 = 1.04;
const STEP: f64 = 10.0;
const FINISH: f64 = C + 0.335;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Sword combo",
        desc: "Three strokes walking forward: a slash, a crossing double cut, and a two-handed cleave into the floor that throws the target about.",
        tags: &["move", "melee", "sword", "combo", "one-shot"],
        geometry,
        duration: FINISH + 1.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "slash_radius": 42,
            "slash_palette": ["#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#b8c9e8", "#e8f1ff", "#ffffff"],
            "double_radius": 62,
            "double_palette": ["#2a0a22", "#5e1238", "#a01f4e", "#e0386a", "#ff86a6", "#ffd2dd", "#ffffff"],
            "cleave_ring": 46,
            "cleave_slam": 1,
            "cleave_palette": ["#2a0c10", "#5c1414", "#a3241a", "#e0481c", "#ff8a2a", "#ffc23d", "#fff0a0", "#ffffff"],
            "cleave_stone": "#4a3f69",
            "seed": 1
        }"##,
        controls: &[
            Control { key: "slash_radius", label: "First slash radius", group: "Slash", help: "How wide the curve of the first cut is, in pixels.", kind: ControlKind::Num { min: 30.0, max: 50.0, step: 1.0 } },
            Control { key: "slash_palette", label: "First slash colours", group: "Slash", help: "Ramp for the first cut, dark to white.", kind: ControlKind::Palette },
            Control { key: "double_radius", label: "Double cut radius", group: "Double cut", help: "How wide the curve of each crossing cut is, in pixels.", kind: ControlKind::Num { min: 44.0, max: 70.0, step: 1.0 } },
            Control { key: "double_palette", label: "Double cut colours", group: "Double cut", help: "Ramp for the crossing cuts, dark to white.", kind: ControlKind::Palette },
            Control { key: "cleave_ring", label: "Shock ring reach", group: "Cleave", help: "How far the shock runs out along the floor, in pixels.", kind: ControlKind::Num { min: 20.0, max: 60.0, step: 1.0 } },
            Control { key: "cleave_slam", label: "Slam star size", group: "Cleave", help: "How large the white impact star on the floor is.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "cleave_palette", label: "Cleave colours", group: "Cleave", help: "Ramp for the cleave's ember arc, dark to white-hot.", kind: ControlKind::Palette },
            Control { key: "cleave_stone", label: "Debris colour", group: "Cleave", help: "Base colour of the dust and rubble.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

fn until(keys: &[Key], t: f64) -> Vec<Key> {
    keys.iter().filter(|k| k.t <= t).cloned().collect()
}

fn shift_dust(dust: &[Dust], dt: f64) -> Vec<Dust> {
    dust.iter().map(|d| Dust { t: d.t + dt, ..*d }).collect()
}

pub fn act() -> Act {
    let stand = pose! { ..READY, weapon: "sword", fx: 11, fy: -15, sa: 0.38 };
    let (sa, da, ca) = (slash::act(), double::act(), cleave::act());
    let (sp, dp, cp) = (sa.poses.as_deref().unwrap(), da.poses.as_deref().unwrap(), ca.poses.as_deref().unwrap());
    let mut poses = shift_keys(&until(sp, 0.3), A, 0.0, &pose! {});
    let dk: Vec<Key> = until(dp, 0.27).into_iter().filter(|k| k.t >= -0.14).collect();
    poses.extend(shift_keys(&dk, B, STEP, &pose! {}));
    let ck: Vec<Key> = cp.iter().filter(|k| k.t >= -0.3).cloned().collect();
    poses.extend(shift_keys(&ck, C, STEP * 2.0, &pose! { weapon: "sword" }));
    poses.push(key(FINISH + 1.6, pose! { ..stand, x: STEP * 2.0 - 4.0 }));
    let mut hits = shift_hits(&sa.hits, A);
    hits.extend(shift_hits(&da.hits, B));
    hits.extend(shift_hits(&ca.hits, C));
    let mut dust = shift_dust(&sa.dust, A);
    dust.extend(shift_dust(&ca.dust, C).into_iter().map(|d| Dust { x: d.x + STEP * 2.0, ..d }));
    Act {
        targets: vec![TargetDef { x: Some(118.0) }],
        poses: Some(poses),
        hits,
        dust,
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(cues(o), o)
}

fn cues(o: &Opts) -> Vec<Cue> {
    let get = |k: &str| o.get(k).expect("option").clone();
    vec![
        Cue::new(&slash::EFFECT).t(A).opt("radius", o.num("slash_radius")).opt("palette", get("slash_palette")),
        Cue::new(&double::EFFECT).t(B).x(STEP).opt("radius", o.num("double_radius")).opt("palette", get("double_palette")),
        Cue::new(&cleave::EFFECT)
            .t(C)
            .x(STEP * 2.0)
            .opt("ring", o.num("cleave_ring"))
            .opt("slam", o.num("cleave_slam"))
            .opt("palette", get("cleave_palette"))
            .opt("stone", get("cleave_stone")),
    ]
}

fn geometry(o: &Opts) -> Geometry {
    let c = cues(o);
    cue_reach(&c[0], [0.0; 2], [0.0; 2])
        .union(cue_reach(&c[1], [STEP; 2], [0.0; 2]))
        .union(cue_reach(&c[2], [STEP * 2.0; 2], [0.0; 2]))
        .geometry()
}
