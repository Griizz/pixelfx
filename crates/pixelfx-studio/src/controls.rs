//! Controls: the human-facing options an effect declares in `Meta.controls`. This module holds what the panel needs
//! without a window: the definitions as read from the source, their grouping, the values a control accepts, and the
//! palettes a colour ramp can be swapped for.

use crate::knobs::{self, OptionRow};
use pixelfx::core::color::pal;
use serde_json::Value;

/// What values a control takes (`pixelfx::core::ControlKind`, as read from the source text).
#[derive(Clone, Debug, PartialEq)]
pub enum ControlKind {
    Num { min: f64, max: f64, step: f64 },
    Count { min: u32, max: u32 },
    Flag,
    /// A light strength, 0 to 2 in tenths; 0 is off.
    Glow,
    Color,
    Palette,
    Choice(Vec<String>),
}

/// One control as written in `controls: &[Control { .. }]` (`pixelfx::core::Control`, as read from the source text).
#[derive(Clone, Debug, PartialEq)]
pub struct ControlDef {
    /// The `meta.options` key it sets.
    pub key: String,
    pub label: String,
    pub group: String,
    pub help: String,
    pub kind: ControlKind,
}

/// The name a control with no group is shown under.
pub const NO_GROUP: &str = "General";

/// A group of controls as shown together.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    /// Indices into the definitions, in declared order.
    pub controls: Vec<usize>,
}

/// The controls by group: groups in the order they first appear, controls in declared order within each.
pub fn groups(defs: &[ControlDef]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for (i, d) in defs.iter().enumerate() {
        let name = if d.group.is_empty() { NO_GROUP } else { d.group.as_str() };
        match out.iter_mut().find(|g| g.name == name) {
            Some(g) => g.controls.push(i),
            None => out.push(Group { name: name.to_string(), controls: vec![i] }),
        }
    }
    out
}

/// The slider span of a number control.
pub fn num_range(min: f64, max: f64, step: f64) -> knobs::Range {
    knobs::Range { min, max, step }
}

/// The decimals a number control's values are rounded to: those of its step.
pub fn num_decimals(step: f64) -> usize {
    knobs::decimals(&knobs::number_text(step, false))
}

/// `v` brought into what `def` accepts, or None when it is not that kind of value: a number is clamped and rounded
/// to the step, a count is rounded and clamped, a colour or palette must be colours, a choice one of its strings.
/// The same call reads the file's value for display and cleans a value a widget produced.
pub fn fit(def: &ControlDef, v: &Value) -> Option<Value> {
    match (&def.kind, v) {
        (&ControlKind::Num { min, max, step }, Value::Number(n)) => {
            let mut x = n.as_f64()?.clamp(min, max);
            if step > 0.0 {
                x = (min + ((x - min) / step).round() * step).min(max);
            }
            Some(Value::from(knobs::quantize(x, num_decimals(step))))
        }
        (&ControlKind::Count { min, max }, Value::Number(n)) => Some(Value::from((n.as_f64()?.round().clamp(f64::from(min), f64::from(max))) as u32)),
        (ControlKind::Glow, Value::Number(n)) => Some(Value::from(knobs::quantize((n.as_f64()?.clamp(0.0, 2.0) * 10.0).round() / 10.0, 1))),
        (ControlKind::Flag, Value::Bool(_)) => Some(v.clone()),
        (ControlKind::Color, Value::String(s)) => knobs::parse_color(s).map(|_| Value::from(s.to_ascii_lowercase())),
        (ControlKind::Palette, Value::Array(a)) if !a.is_empty() => a.iter().map(|x| x.as_str().filter(|s| knobs::parse_color(s).is_some()).map(|s| Value::from(s.to_ascii_lowercase()))).collect::<Option<Vec<_>>>().map(Value::Array),
        (ControlKind::Choice(list), Value::String(s)) => list.contains(s).then(|| v.clone()),
        _ => None,
    }
}

/// The controls that can be shown: their key is an option of the file whose value is of the control's kind (a
/// control over a missing or differently typed option would drive nothing). Each comes with its option row.
pub fn usable<'a>(defs: &'a [ControlDef], rows: &'a [OptionRow]) -> Vec<(&'a ControlDef, &'a OptionRow)> {
    defs.iter().filter(|d| !knobs::is_seed(&d.key)).filter_map(|d| rows.iter().find(|r| r.key == d.key).filter(|r| fit(d, &r.default).is_some()).map(|r| (d, r))).collect()
}

// ---------------------------------------------------------------------------------------------------------
// Palettes

/// A colour ramp offered for a palette control.
#[derive(Clone, Debug, PartialEq)]
pub struct PaletteChoice {
    /// "default" for the file's own ramp, else the name in `color::pal::ALL`.
    pub name: String,
    pub colors: Vec<String>,
}

/// The file's own ramp first, then every ramp of `color::pal::ALL`.
pub fn palette_choices(default: &[String]) -> Vec<PaletteChoice> {
    let own = PaletteChoice { name: "default".into(), colors: default.to_vec() };
    std::iter::once(own).chain(pal::ALL.iter().map(|(name, list)| PaletteChoice { name: (*name).into(), colors: list.iter().map(|c| (*c).to_string()).collect() })).collect()
}

/// The option value that swaps the whole ramp.
pub fn palette_value(choice: &PaletteChoice) -> Value {
    Value::Array(choice.colors.iter().cloned().map(Value::from).collect())
}

/// The first choice whose ramp is `current`, colours compared without case.
pub fn selected_palette<'a>(choices: &'a [PaletteChoice], current: &[String]) -> Option<&'a PaletteChoice> {
    choices.iter().find(|c| c.colors.len() == current.len() && c.colors.iter().zip(current).all(|(a, b)| a.eq_ignore_ascii_case(b)))
}

/// A ramp option's colours as strings.
pub fn ramp_of(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn def(key: &str, group: &str, kind: ControlKind) -> ControlDef {
        ControlDef { key: key.into(), label: key.to_uppercase(), group: group.into(), help: String::new(), kind }
    }
    const NUM: ControlKind = ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 };

    #[test]
    fn controls_group_by_first_appearance_and_keep_declared_order() {
        let defs = [def("a", "Smoke", ControlKind::Flag), def("b", "Rings", NUM), def("c", "Smoke", ControlKind::Color), def("d", "", ControlKind::Flag), def("e", "Rings", ControlKind::Flag)];
        let g = groups(&defs);
        assert_eq!(g.iter().map(|g| (g.name.as_str(), g.controls.clone())).collect::<Vec<_>>(), [("Smoke", vec![0, 2]), ("Rings", vec![1, 4]), (NO_GROUP, vec![3])]);
        assert!(groups(&[]).is_empty());
    }

    #[test]
    fn a_number_is_clamped_and_rounded_to_its_step() {
        let d = def("k", "", NUM);
        assert_eq!(fit(&d, &json!(0.37)), Some(json!(0.35)));
        assert_eq!(fit(&d, &json!(0.38)), Some(json!(0.4)));
        assert_eq!(fit(&d, &json!(-3)), Some(json!(0.0)));
        assert_eq!(fit(&d, &json!(9.9)), Some(json!(2.0)));
        assert_eq!(fit(&d, &json!(1.1500000001)), Some(json!(1.15)), "no float noise from the multiple");
        // steps that do not divide the range still stop at the maximum
        let odd = def("k", "", ControlKind::Num { min: 0.0, max: 1.0, step: 0.3 });
        assert_eq!(fit(&odd, &json!(1.0)), Some(json!(0.9)));
        assert_eq!(fit(&def("k", "", ControlKind::Num { min: 1.0, max: 9.0, step: 2.0 }), &json!(4.2)), Some(json!(5.0)));
        assert_eq!(fit(&d, &json!("0.5")), None);
    }

    #[test]
    fn a_glow_is_clamped_to_0_to_2_in_tenths() {
        let d = def("g", "", ControlKind::Glow);
        assert_eq!([fit(&d, &json!(2.5)), fit(&d, &json!(0.34)), fit(&d, &json!(-1)), fit(&d, &json!(1))], [Some(json!(2.0)), Some(json!(0.3)), Some(json!(0.0)), Some(json!(1.0))]);
        assert_eq!(fit(&d, &json!(true)), None);
    }

    #[test]
    fn a_count_is_a_whole_number_in_range() {
        let d = def("n", "", ControlKind::Count { min: 1, max: 8 });
        assert_eq!([fit(&d, &json!(3)), fit(&d, &json!(3.6)), fit(&d, &json!(0)), fit(&d, &json!(99))], [Some(json!(3)), Some(json!(4)), Some(json!(1)), Some(json!(8))]);
        assert_eq!(fit(&d, &json!(true)), None);
    }

    #[test]
    fn flags_colours_choices_and_palettes_take_only_their_kind() {
        assert_eq!(fit(&def("f", "", ControlKind::Flag), &json!(true)), Some(json!(true)));
        assert_eq!(fit(&def("f", "", ControlKind::Flag), &json!(1)), None);
        let c = def("c", "", ControlKind::Color);
        assert_eq!(fit(&c, &json!("#FF8800")), Some(json!("#ff8800")));
        assert_eq!(fit(&c, &json!("orange")), None);
        assert_eq!(fit(&c, &json!(["#ff8800"])), None);
        let ch = def("m", "", ControlKind::Choice(vec!["soft".into(), "hard".into()]));
        assert_eq!((fit(&ch, &json!("hard")), fit(&ch, &json!("loud"))), (Some(json!("hard")), None));
        let p = def("p", "", ControlKind::Palette);
        assert_eq!(fit(&p, &json!(["#000000", "#FFFFFF"])), Some(json!(["#000000", "#ffffff"])));
        assert_eq!((fit(&p, &json!([])), fit(&p, &json!(["#000", 3])), fit(&p, &json!("#000000"))), (None, None, None));
    }

    #[test]
    fn only_controls_over_a_matching_option_are_usable() {
        let src = r####"use pixelfx::core::*;
pub static EFFECT: Effect = Effect { meta: Meta { name: "x", options: r##"{ "n": 4, "on": true, "tint": "#ff8800", "seed": 3, "word": "a" }"##, ..Meta::DEFAULT }, draw: Some(draw), ..Effect::EMPTY };
fn draw(p: &mut Painter, t: f64, o: &Opts) {}
"####;
        let m = crate::model::parse(src).unwrap();
        let rows = knobs::option_rows(src, m.options.as_ref().unwrap());
        let defs = [
            def("n", "A", ControlKind::Count { min: 1, max: 9 }),
            def("on", "A", ControlKind::Count { min: 1, max: 9 }), // a bool option, not a count
            def("tint", "B", ControlKind::Color),
            def("missing", "B", ControlKind::Flag),
            def("seed", "B", ControlKind::Count { min: 1, max: 9 }), // the preview's own
            def("word", "B", ControlKind::Choice(vec!["a".into()])),
        ];
        assert_eq!(usable(&defs, &rows).iter().map(|(d, r)| (d.key.as_str(), r.key.as_str())).collect::<Vec<_>>(), [("n", "n"), ("tint", "tint"), ("word", "word")]);
    }

    #[test]
    fn a_palette_swap_offers_the_files_ramp_then_every_named_one() {
        let own = vec!["#000000".to_string(), "#abcdef".to_string()];
        let choices = palette_choices(&own);
        assert_eq!(choices.len(), 1 + pal::ALL.len());
        assert_eq!((choices[0].name.as_str(), &choices[0].colors), ("default", &own));
        let fire = choices.iter().find(|c| c.name == "fire").unwrap();
        assert_eq!(fire.colors.len(), pal::FIRE.len());
        // the swapped option is the named ramp's hex list, whole, and is a valid palette value
        assert_eq!(palette_value(fire), json!(pal::FIRE));
        assert!(fit(&def("p", "", ControlKind::Palette), &palette_value(fire)).is_some());
        // which one is showing: the first match, case aside; none for a ramp of the author's own
        assert_eq!(selected_palette(&choices, &own).map(|c| c.name.as_str()), Some("default"));
        let shouted: Vec<String> = pal::ICE.iter().map(|c| c.to_ascii_uppercase()).collect();
        assert_eq!(selected_palette(&choices, &shouted).map(|c| c.name.as_str()), Some("ice"));
        assert_eq!(selected_palette(&choices, &["#010203".to_string()]), None);
        // a file whose ramp is a named one lists it as the default (first match wins)
        let as_fire: Vec<String> = pal::FIRE.iter().map(|c| (*c).to_string()).collect();
        assert_eq!(selected_palette(&palette_choices(&as_fire), &as_fire).map(|c| c.name.as_str()), Some("default"));
        assert_eq!(ramp_of(&json!(["#000", "#fff"])), ["#000", "#fff"]);
    }
}
