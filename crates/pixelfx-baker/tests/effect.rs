use std::collections::HashSet;
use std::sync::Arc;

use pixelfx::core::actor::stock_actor;
use pixelfx::core::fx::{CanvasSpec, Control, ControlKind, Effect, Geometry, Meta, Opts, ShapeId, Step};
use pixelfx::core::js::json_parse;
use pixelfx::core::{Layer, Painter};
use pixelfx_baker::{BakeError, CacheKey, EffectId, EffectLook, LookValue, Plan, Shape, plan, start, take_warnings};

const RED: u32 = 0xff00_00ff;

fn dot(p: &mut Painter<'_>, _t: f64, o: &Opts) {
    p.px(0.0, 0.0, RED);
    if o.flag("glow") {
        p.light(0.0, 0.0, 0xffff_ffff, 1.0);
    }
}

/// Four frames; its canvas follows `radius`.
static BLAST: Effect = Effect {
    meta: Meta {
        name: "test-blast",
        duration: 0.1,
        options: r##"{ "radius": 4, "size": 1.5, "spread": 0.2, "palette": ["#ff0000", "#00ff00"], "glow": true, "kind": "ring", "focus": [10, 20], "seed": 3 }"##,
        steps: &[("size", Step::Num(0.5)), ("spread", Step::Num(0.1)), ("palette", Step::Ramp(4))],
        canvas: CanvasSpec::Fixed(|o| {
            let r = o.num("radius");
            Geometry { size: [r * 4.0, r * 2.0], origin: [r * 2.0, r] }
        }),
        ..Meta::DEFAULT
    },
    draw: Some(dot),
    ..Effect::EMPTY
};

static FIXED: Effect = Effect {
    meta: Meta { name: "test-fixed", canvas: pixelfx::fixed!(size: [12.0, 10.0], origin: [6.0, 9.0]), ..Meta::DEFAULT },
    draw: Some(dot),
    ..Effect::EMPTY
};

static BAD_GEOMETRY: Effect = Effect {
    meta: Meta { name: "test-bad-geometry", canvas: CanvasSpec::Fixed(|_| panic!("no canvas")), ..Meta::DEFAULT },
    draw: Some(dot),
    ..Effect::EMPTY
};

fn seeded(p: &mut Painter<'_>, _t: f64, o: &Opts) {
    p.px(o.num("seed"), 0.0, RED);
}

static SEEDED: Effect = Effect {
    meta: Meta { name: "test-seeded", canvas: pixelfx::fixed!(size: [16.0, 4.0], origin: [0.0, 0.0]), options: r#"{ "seed": 3 }"#, ..Meta::DEFAULT },
    draw: Some(seeded),
    ..Effect::EMPTY
};

fn wraps(p: &mut Painter<'_>, _t: f64, o: &Opts) {
    p.px(o.actor().map_or(0.0, |a| a.w), 0.0, RED);
}

static WRAPS: Effect = Effect {
    meta: Meta { name: "test-wraps", canvas: pixelfx::fixed!(size: [16.0, 4.0], origin: [0.0, 0.0]), actor: 1, ..Meta::DEFAULT },
    draw: Some(wraps),
    ..Effect::EMPTY
};

static STRAY_KEYS: Effect =
    Effect { meta: Meta { name: "test-stray-keys", options: r#"{ "n": 1 }"#, ..Meta::DEFAULT }, ..Effect::EMPTY };

fn opts(json: &str) -> Opts {
    Opts::from_json(json_parse(json).unwrap())
}

fn look(fx: &'static Effect, json: &str) -> EffectLook {
    EffectLook::new(fx, &opts(json), None)
}

static POWERED: Effect = Effect {
    meta: Meta {
        name: "test-powered",
        options: r#"{ "power": 1.45, "arms": 6, "tuned": 1.45 }"#,
        controls: &[
            Control { key: "power", label: "Power", group: "Blast", help: "", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.05 } },
            Control { key: "arms", label: "Arms", group: "Blast", help: "", kind: ControlKind::Count { min: 1, max: 12 } },
            Control { key: "tuned", label: "Tuned", group: "Blast", help: "", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.05 } },
        ],
        steps: &[("tuned", Step::Num(0.5))],
        ..Meta::DEFAULT
    },
    ..Effect::EMPTY
};

#[test]
fn a_control_step_rounds_its_option_unless_meta_steps_says_otherwise() {
    let l = look(&POWERED, "{}");
    assert_eq!(l.opts(&POWERED).num("power"), 1.45);
    assert_eq!(l.opts(&POWERED).num("arms"), 6.0);
    assert_eq!(look(&POWERED, r#"{ "power": 1.52, "arms": 6.4 }"#).opts(&POWERED).num("power"), 1.5);
    assert_eq!(look(&POWERED, r#"{ "arms": 6.4 }"#).opts(&POWERED).num("arms"), 6.0);
    // an explicit `meta.steps` entry wins over the control
    assert_eq!(l.opts(&POWERED).num("tuned"), 1.5);
}

static LIT: Effect = Effect {
    meta: Meta {
        name: "test-lit",
        options: r#"{ "blast_glow": 1 }"#,
        controls: &[Control::glow("blast_glow", "Blast")],
        ..Meta::DEFAULT
    },
    ..Effect::EMPTY
};

#[test]
fn a_glow_option_rounds_to_tenths() {
    assert_eq!(look(&LIT, r#"{ "blast_glow": 0.74 }"#).opts(&LIT).num("blast_glow"), 0.7);
    assert_eq!(look(&LIT, r#"{ "blast_glow": 0.76 }"#), look(&LIT, r#"{ "blast_glow": 0.8 }"#));
}

#[test]
fn a_look_rounds_numbers_to_their_step_and_ramps_to_levels() {
    let l = look(&BLAST, r##"{ "radius": 4.4, "size": 1.7, "spread": 0.31, "palette": ["#fe0000", "#10ee08"] }"##);
    assert_eq!(l.get("radius"), Some(&LookValue::Steps(4)));
    assert_eq!(l.get("size"), Some(&LookValue::Steps(3)));
    let o = l.opts(&BLAST);
    assert_eq!(o.num("size"), 1.5);
    // exactly the decimal, as the tool parses `--opts '{"spread": 0.3}'`
    assert_eq!(o.num("spread"), 0.3);
    // four levels per channel: 0xfe and 0xee go to 0xff, 0x10 and 0x08 to 0
    assert_eq!(o.ramp("palette"), [RED, 0xff00_ff00]);
    // options it leaves out keep their defaults
    assert_eq!(o.num("radius"), 4.0);
    assert_eq!(o.num("seed"), 3.0);
    assert!(o.flag("glow"));
    assert_eq!(o.str("kind"), "ring");
    assert_eq!(o.nums("focus"), [10.0, 20.0]);
}

#[test]
fn looks_that_round_alike_are_one_key() {
    let a = look(&BLAST, r##"{ "radius": 4.2, "palette": ["#ff0000", "#00ff00"] }"##);
    let b = look(&BLAST, r##"{ "radius": 3.8, "palette": ["#fe0101", "#00fe00"] }"##);
    assert_eq!(a, b);
    let key = |look| CacheKey { effect: EffectId::of(&BLAST), look, variant: 0 };
    assert_eq!(HashSet::from([key(a), key(b)]).len(), 1);
    assert_ne!(look(&BLAST, r#"{ "radius": 5 }"#), look(&BLAST, r#"{ "radius": 4 }"#));
}

#[test]
fn opts_round_trip_in_meta_options_order() {
    let l = look(&BLAST, r#"{ "radius": 6, "glow": false, "kind": "burst", "focus": [3, 4] }"#);
    assert_eq!(EffectLook::new(&BLAST, &l.opts(&BLAST), None), l);
    let o = l.opts(&BLAST);
    assert_eq!(o.num("radius"), 6.0);
    assert!(!o.flag("glow"));
    assert_eq!(o.str("kind"), "burst");
    assert_eq!(o.nums("focus"), [3.0, 4.0]);
    let keys: Vec<&str> = o.json.as_object().unwrap().iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["radius", "size", "spread", "palette", "glow", "kind", "focus", "seed"]);
}

#[test]
fn unknown_keys_are_dropped_and_warned_once_per_effect() {
    let l = look(&STRAY_KEYS, r#"{ "n": 2, "bogus": 1 }"#);
    assert_eq!(l.get("bogus"), None);
    assert!(l.opts(&STRAY_KEYS).get("bogus").is_none());
    look(&STRAY_KEYS, r#"{ "other": 1 }"#);
    let mine: Vec<String> = take_warnings().into_iter().filter(|w| w.contains("test-stray-keys")).collect();
    assert_eq!(mine.len(), 1, "{mine:?}");
    assert!(mine[0].contains("bogus"));
}

#[test]
fn plan_follows_geometry() {
    let p = plan(&BLAST, &look(&BLAST, r#"{ "radius": 5 }"#), 0).unwrap();
    assert_eq!(p, Plan { size: [20, 10], origin: [10, 5], frames: 4, fps: 30.0, looping: false });
    // a fixed canvas, and the frames of one second at 30 fps
    let p = plan(&FIXED, &look(&FIXED, "{}"), 0).unwrap();
    assert_eq!((p.size, p.origin, p.frames), ([12, 10], [6, 9], 31));
}

#[test]
fn a_bad_geometry_is_an_invalid_plan_and_its_panic_is_contained() {
    assert!(matches!(plan(&BLAST, &look(&BLAST, r#"{ "radius": 0 }"#), 0), Err(BakeError::InvalidPlan(_))));
    assert!(matches!(plan(&BAD_GEOMETRY, &look(&BAD_GEOMETRY, "{}"), 0), Err(BakeError::Panicked(m)) if m.contains("no canvas")));
}

#[test]
fn a_variant_offsets_the_looks_seed() {
    let l = look(&SEEDED, "{}");
    let x = |variant| {
        let mut b = start(&SEEDED, &l, variant);
        b.step();
        b.frame().drawn_box(Layer::Base).unwrap().x
    };
    assert_eq!([x(0), x(1), x(4)], [3, 4, 7]);
}

#[test]
fn the_looks_shape_is_the_actor_and_compares_by_id() {
    let mut actor = stock_actor(1);
    actor.w = 5.0;
    let shape = Shape { id: ShapeId(7), actor: Arc::new(actor) };
    let l = EffectLook::new(&WRAPS, &Opts::new(), Some(shape.clone()));
    let mut b = start(&WRAPS, &l, 0);
    b.step();
    assert_eq!(b.frame().drawn_box(Layer::Base).unwrap().x, 5);
    let same_id = Shape { id: ShapeId(7), actor: Arc::new(stock_actor(2)) };
    assert_eq!(EffectLook::new(&WRAPS, &Opts::new(), Some(same_id)), l);
    assert_ne!(EffectLook::new(&WRAPS, &Opts::new(), Some(Shape { id: ShapeId(8), ..shape })), l);
}
