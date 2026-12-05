use pixelfx::core::*;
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
        size: [264.0, 150.0],
        origin: [72.0, 130.0],
        duration: FINISH + 1.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{ "seed": 1 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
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
    chain(
        vec![
            Cue::new(&slash::EFFECT).t(A),
            Cue::new(&double::EFFECT).t(B).x(STEP),
            Cue::new(&cleave::EFFECT).t(C).x(STEP * 2.0),
        ],
        o,
    )
}
