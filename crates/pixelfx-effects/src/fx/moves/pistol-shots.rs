use pixelfx::core::*;
use pixelfx::core::fx::Geometry;
use crate::fx::moves::lib_::cue_reach;
use crate::fx::impacts::hit_spark;
use crate::fx::projectiles::{bullet_tracer as tracer, muzzle_pistol as muzzle};

const SHOTS: [f64; 3] = [0.14, 0.42, 0.7];
const FLY: f64 = 0.12;
const TX: f64 = 180.0;
const BY: f64 = -32.0;
const MX: f64 = 28.0;
const RUN: f64 = TX - MX - 14.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Pistol shots",
        desc: "Three aimed shots: the gun kicks up each time and settles, tracers cross the floor, and the target staggers under each hit.",
        tags: &["move", "gun", "pistol", "projectile", "ranged", "one-shot"],
        geometry,
        duration: 2.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "muzzle_palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "brass": ["#4a2e10", "#8c5c1c", "#d9a441", "#ffe39a"],
            "tracer_palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "tracer_length": 120,
            "spark_palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffe26b", "#fff3a6", "#ffffff"],
            "impact_height": 28,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "muzzle_palette", label: "Muzzle flash colours", group: "Muzzle", help: "Ramp for the flash at the barrel.", kind: ControlKind::Palette },
            Control { key: "brass", label: "Casing colours", group: "Muzzle", help: "Ramp for the ejected brass.", kind: ControlKind::Palette },
            Control { key: "tracer_palette", label: "Tracer colours", group: "Tracer", help: "Ramp for the bullet's streak.", kind: ControlKind::Palette },
            Control { key: "tracer_length", label: "Tracer length", group: "Tracer", help: "How long each bullet streak is, in pixels.", kind: ControlKind::Num { min: 60.0, max: 160.0, step: 2.0 } },
            Control { key: "spark_palette", label: "Impact colours", group: "Impact", help: "Ramp for the spark where each bullet lands.", kind: ControlKind::Palette },
            Control { key: "impact_height", label: "Impact height", group: "Impact", help: "How high above the floor the bullets land, in pixels.", kind: ControlKind::Num { min: 14.0, max: 44.0, step: 1.0 } },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let rest = pose! { ..READY, weapon: "pistol", sa: 0.9, fx: 10, fy: -17, bx: 7, by: -16 };
    let aim = pose! { ..rest, crouch: 3, lean: 2, fx: 18, fy: -28, sa: 0, bx: 12, by: -25, ffx: 11, fbx: -9 };
    let kick = pose! { ..aim, lean: 0, fx: 16, fy: -33, sa: -0.45, by: -28 };
    let mut poses = vec![key(-0.36, rest.clone()), key(-0.06, aim.clone())];
    for t in SHOTS {
        poses.push(key(t, aim.clone()));
        poses.push(key_how(t + 0.001, kick.clone(), "snap"));
        poses.push(key(t + 0.14, aim.clone()));
    }
    poses.push(key(1.2, pose! { ..aim, crouch: 1 }));
    poses.push(key(1.7, rest.clone()));
    poses.push(key(2.6, rest));
    Act {
        targets: vec![TargetDef { x: Some(TX) }],
        poses: Some(poses),
        hits: SHOTS
            .iter()
            .enumerate()
            .map(|(i, &t)| Hit {
                t: t + FLY,
                stop: Some(if i == 2 { 0.08 } else { 0.04 }),
                shake: Some(0.1),
                amp: Some(1.0 + (if i == 2 { 1.0 } else { 0.0 })),
                push: Some(if i % 2 != 0 { -1.8 } else { 2.0 }),
                straw: Some(10.0),
                y: Some(-30.0),
                ..Hit::DEFAULT
            })
            .collect(),
        ..Act::DEFAULT
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    chain(cues(o), o)
}

fn cues(o: &Opts) -> Vec<Cue> {
    let get = |k: &str| o.get(k).expect("option").clone();
    let mut cues = Vec::new();
    for t in SHOTS {
        cues.push(Cue::new(&muzzle::EFFECT).t(t).x(MX).opt("height", -BY).opt("palette", get("muzzle_palette")).opt("brass", get("brass")));
        cues.push(
            Cue::new(&tracer::EFFECT)
                .t(t)
                .until(t + FLY)
                .x_fn(move |u| MX + 4.0 + (u - t) * (RUN / FLY))
                .y(BY)
                .opt("palette", get("tracer_palette"))
                .opt("length", o.num("tracer_length")),
        );
        cues.push(Cue::new(&hit_spark::EFFECT).t(t + FLY).x(TX - 10.0).opt("height", o.num("impact_height")).opt("palette", get("spark_palette")));
    }
    cues
}

fn geometry(o: &Opts) -> Geometry {
    // the three shots differ only in time
    let c = cues(o);
    cue_reach(&c[0], [MX; 2], [0.0; 2])
        .union(cue_reach(&c[1], [MX + 4.0, MX + 4.0 + RUN], [BY; 2]))
        .union(cue_reach(&c[2], [TX - 10.0; 2], [0.0; 2]))
        .geometry()
}
