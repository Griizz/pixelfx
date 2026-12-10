//! What the editor panels show and write, decided without a window: slider ranges and steps, the option rows, the
//! meta rows, colours, and the source text each edit becomes.

use crate::jsonspan::Kind;
use crate::model::{EffectModel, MetaField, MetaValue, OptionsModel};
use crate::rewrite::TextEdit;
use serde_json::{Map, Value};

// ---------------------------------------------------------------------------------------------------------
// Sliders

/// Decimals of a numeric literal's text (`0.35` 2, `8.0` 1, `1e-3` 3): at least 1, at most 6.
pub fn decimals(text: &str) -> usize {
    let t = text.trim_start_matches('-').trim_end_matches("f64");
    let (mant, exp) = match t.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().unwrap_or(0)),
        None => (t, 0),
    };
    let frac = mant.split_once('.').map_or(0, |(_, f)| f.chars().filter(char::is_ascii_digit).count());
    (frac as i32 - exp).clamp(1, 6) as usize
}

/// `v` rounded to `decimals` decimals, the shortest number that reads back as itself.
pub fn quantize(v: f64, decimals: usize) -> f64 {
    let k = 10f64.powi(decimals as i32);
    (v * k).round() / k
}

/// A slider's span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl Range {
    /// Centred on `value`, as wide each way as the value itself (at least 1), stepping by the literal's last decimal.
    pub fn around(value: f64, decimals: usize) -> Range {
        let half = value.abs().max(1.0);
        Range { min: quantize(value - half, decimals), max: quantize(value + half, decimals), step: 10f64.powi(-(decimals as i32)) }
    }
    /// The same range, widened to hold a typed value.
    pub fn including(self, v: f64) -> Range {
        Range { min: self.min.min(v), max: self.max.max(v), ..self }
    }
}

/// The number as source text: the shortest decimal that reads back the same, with a fractional digit unless `integer`.
pub fn number_text(v: f64, integer: bool) -> String {
    if integer && v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let mut s = format!("{v:?}");
    if !s.contains(['.', 'e']) {
        s.push_str(".0");
    }
    s
}

// ---------------------------------------------------------------------------------------------------------
// Colours

/// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa` as RGBA bytes.
pub fn parse_color(s: &str) -> Option<[u8; 4]> {
    let digits = s.strip_prefix('#')?;
    if !matches!(digits.len(), 3 | 4 | 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let d = &s[1..];
    let nib = |i: usize| u8::from_str_radix(&d[i..=i], 16).ok().map(|n| n * 17);
    let byte = |i: usize| u8::from_str_radix(&d[i..i + 2], 16).ok();
    match d.len() {
        3 => Some([nib(0)?, nib(1)?, nib(2)?, 255]),
        4 => Some([nib(0)?, nib(1)?, nib(2)?, nib(3)?]),
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

/// The colour in the form of `like`: six digits, or eight when `like` carries an alpha (4 or 8 digits).
pub fn color_text_like(like: &str, rgba: [u8; 4]) -> String {
    let alpha = matches!(like.trim_start_matches('#').len(), 4 | 8);
    if alpha {
        format!("#{:02x}{:02x}{:02x}{:02x}", rgba[0], rgba[1], rgba[2], rgba[3])
    } else {
        format!("#{:02x}{:02x}{:02x}", rgba[0], rgba[1], rgba[2])
    }
}

// ---------------------------------------------------------------------------------------------------------
// Options

#[derive(Clone, Debug, PartialEq)]
pub enum OptKind {
    /// A number; `int` when the file writes it without a fraction.
    Number { int: bool },
    Bool,
    Color,
    /// An array of colours.
    Ramp,
    Text,
    /// An array of other things, an object, null: shown, not editable.
    Other,
}

/// One top-level key of `meta.options`.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionRow {
    pub key: String,
    pub kind: OptKind,
    /// The value in the file.
    pub default: Value,
}

/// The rows of the options literal, in file order.
pub fn option_rows(src: &str, o: &OptionsModel) -> Vec<OptionRow> {
    let body = &src[o.body.start..o.body.end];
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(body) else { return Vec::new() };
    o.values
        .iter()
        .filter(|v| !v.path.is_empty() && !v.path.contains(['.', '[']))
        .filter_map(|v| {
            let value = map.get(&v.path)?.clone();
            let kind = match (v.kind, &value) {
                (Kind::Number, _) => OptKind::Number { int: !body[v.start..v.end].contains(['.', 'e', 'E']) },
                (Kind::Bool, _) => OptKind::Bool,
                (Kind::String, Value::String(s)) if parse_color(s).is_some() => OptKind::Color,
                (Kind::String, _) => OptKind::Text,
                (Kind::Array, Value::Array(a)) if !a.is_empty() && a.iter().all(|x| x.as_str().is_some_and(|s| parse_color(s).is_some())) => OptKind::Ramp,
                _ => OptKind::Other,
            };
            Some(OptionRow { key: v.path.clone(), kind, default: value })
        })
        .collect()
}

/// The slider range of a number option: whole steps for an integer, the value's own decimals otherwise. The `seed` runs
/// over the gallery's 1..=9999.
pub fn option_range(row: &OptionRow) -> Option<Range> {
    let OptKind::Number { int } = row.kind else { return None };
    if is_seed(&row.key) {
        return Some(Range { min: 1.0, max: 9999.0, step: 1.0 });
    }
    let v = row.default.as_f64()?;
    Some(if int { Range::around(v, 0) } else { Range::around(v, decimals(&number_text(v, false))) })
}

/// The `seed` option is the preview's seed (`RenderOpts::seed` overrides it), so it is not sent with the options.
pub fn is_seed(key: &str) -> bool {
    key == "seed"
}

/// The options object to send the runner: every key at its current value, but `seed`.
pub fn options_object(rows: &[OptionRow], current: &Map<String, Value>) -> Value {
    Value::Object(rows.iter().filter(|r| !is_seed(&r.key)).map(|r| (r.key.clone(), current.get(&r.key).unwrap_or(&r.default).clone())).collect())
}

/// The edit that makes the value at `path` (`palette[2]`, `lines`) of the options literal `v`, keeping the file's
/// number style.
pub fn option_edit(src: &str, o: &OptionsModel, path: &str, v: &Value) -> Option<TextEdit> {
    let at = o.values.iter().find(|x| x.path == path)?;
    let old = &src[o.body.start + at.start..o.body.start + at.end];
    let text = match (at.kind, v) {
        (Kind::Number, Value::Number(n)) => number_text(n.as_f64()?, !old.contains(['.', 'e', 'E'])),
        (Kind::Bool, Value::Bool(b)) => b.to_string(),
        (Kind::String, Value::String(_)) => serde_json::to_string(v).ok()?,
        // a whole list of colours (a palette swap), in the file's `["#000", "#fff"]` style
        (Kind::Array, Value::Array(a)) if !a.is_empty() && a.iter().all(Value::is_string) => format!("[{}]", a.iter().filter_map(|x| serde_json::to_string(x).ok()).collect::<Vec<_>>().join(", ")),
        _ => return None,
    };
    Some(TextEdit { span: o.body.start + at.start..o.body.start + at.end, text })
}

// ---------------------------------------------------------------------------------------------------------
// Meta

/// The `Meta` fields the editor shows.
pub const META_KEYS: [&str; 5] = ["duration", "fps", "size", "loop_", "layers"];

/// The layer names in draw order.
pub const LAYERS: [&str; 4] = ["Back", "Base", "Front", "Light"];

#[derive(Clone, Debug, PartialEq)]
pub struct MetaRow {
    pub key: &'static str,
    /// The source text of the value.
    pub text: String,
    pub value: MetaValue,
    /// Made of literals the editor can rewrite; a constant or an expression is shown only.
    pub editable: bool,
}

pub fn meta_rows(m: &EffectModel) -> Vec<MetaRow> {
    META_KEYS.iter().filter_map(|k| m.meta_field(k).map(|f| MetaRow { key: k, text: f.text.clone(), value: f.value.clone(), editable: f.value.is_literal() })).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub enum MetaInput {
    Number(f64),
    Bool(bool),
    Size([f64; 2]),
    /// Layer names, any case.
    Layers(Vec<String>),
}

/// The edit that sets a `Meta` field, keeping an integer field integer, and `&[` on a layer list.
pub fn meta_edit(f: &MetaField, input: &MetaInput) -> Option<TextEdit> {
    if !f.value.is_literal() {
        return None;
    }
    let text = match (&f.value, input) {
        (MetaValue::Float(_) | MetaValue::Int(_), MetaInput::Number(v)) if v.is_finite() => number_text(*v, matches!(f.value, MetaValue::Int(_))),
        (MetaValue::Bool(_), MetaInput::Bool(b)) => b.to_string(),
        (MetaValue::Array(a), MetaInput::Size(s)) if a.len() == 2 && a.iter().all(|x| matches!(x, MetaValue::Float(_) | MetaValue::Int(_))) => {
            let el = |i: usize| number_text(s[i], matches!(a[i], MetaValue::Int(_)));
            format!("[{}, {}]", el(0), el(1))
        }
        (MetaValue::Array(a), MetaInput::Layers(names)) if a.iter().all(|x| matches!(x, MetaValue::Path(_))) => {
            let on: Vec<String> = LAYERS.iter().filter(|l| names.iter().any(|n| n.eq_ignore_ascii_case(l))).map(|l| format!("Layer::{l}")).collect();
            if on.is_empty() {
                return None;
            }
            format!("{}[{}]", if f.text.starts_with('&') { "&" } else { "" }, on.join(", "))
        }
        _ => return None,
    };
    (text != f.text).then_some(TextEdit { span: f.span.start..f.span.end, text })
}

// ---------------------------------------------------------------------------------------------------------
// Source text

/// The 0-based line and UTF-16 column of byte `offset` of `text` (an LSP position, which the source view takes).
pub fn position(text: &str, offset: usize) -> (u32, u32) {
    let before = &text[..offset.min(text.len())];
    let line = before.matches('\n').count();
    let col = before.rsplit('\n').next().map_or(0, |l| l.encode_utf16().count());
    (line as u32, col as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::parse;

    const SRC: &str = r####"use pixelfx::core::*;
pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "x",
        size: [72.0, 120.0],
        duration: 2.0,
        loop_: true,
        fps: 30.0,
        options: r##"{ "n": 12, "f": 0.5, "on": true, "tint": "#ff8800", "ramp": ["#000", "#ffffff"], "label": "hi", "seed": 4, "nested": { "a": 1 }, "mix": [1, 2] }"##,
        layers: &[Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};
fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let k = 0.35;
    p.glow(1.0, 2.5, "#ff8800");
    p.disc(8.0, 0x102030);
    helper(p, 3.0);
}
fn helper(p: &mut Painter, r: f64) {
    p.glow(r, 40.0, "#00ff0080");
}
"####;

    #[test]
    fn decimals_follow_the_literal() {
        assert_eq!([decimals("0.35"), decimals("8.0"), decimals("-0.125"), decimals("1e-3"), decimals("2.5e1"), decimals("3.0f64"), decimals("0.123456789"), decimals("1_000.25")], [2, 1, 3, 3, 1, 1, 6, 2]);
    }

    #[test]
    fn quantizing_removes_the_float_noise_of_a_slider() {
        assert_eq!(quantize(f64::from(0.35f32), 2), 0.35);
        assert_eq!(format!("{:?}", quantize(1.0000001, 1)), "1.0");
        assert_eq!(quantize(-0.04, 1), -0.0);
    }

    #[test]
    fn a_slider_is_centred_on_the_value_and_grows_for_a_typed_one() {
        let r = Range::around(0.35, 2);
        assert_eq!((r.min, r.max, r.step), (-0.65, 1.35, 0.01));
        assert_eq!(Range::around(0.0, 1), Range { min: -1.0, max: 1.0, step: 0.1 });
        assert_eq!(Range::around(200.0, 1), Range { min: 0.0, max: 400.0, step: 0.1 });
        assert_eq!(r.including(5.0).max, 5.0);
        assert_eq!(r.including(0.5), r);
    }

    #[test]
    fn numbers_print_the_shortest_round_trip_form() {
        assert_eq!([number_text(8.0, false), number_text(0.35, false), number_text(12.0, true), number_text(12.5, true), number_text(1e-7, false)], ["8.0", "0.35", "12", "12.5", "1e-7"]);
    }

    #[test]
    fn colours_parse_in_every_form_and_keep_the_forms_alpha() {
        assert_eq!(parse_color("#f80"), Some([255, 136, 0, 255]));
        assert_eq!(parse_color("#f808"), Some([255, 136, 0, 136]));
        assert_eq!(parse_color("#ff8800"), Some([255, 136, 0, 255]));
        assert_eq!(parse_color("#ff880040"), Some([255, 136, 0, 64]));
        assert_eq!([parse_color("ff8800"), parse_color("#ff88"), parse_color("#gg8800"), parse_color("#ff88001")], [None, Some([255, 255, 136, 136]), None, None]);
        assert_eq!(color_text_like("#f80", [1, 2, 3, 99]), "#010203");
        assert_eq!(color_text_like("#00ff0080", [1, 2, 3, 99]), "#01020363");
        assert_eq!(color_text_like("#f808", [1, 2, 3, 99]), "#01020363");
    }

    #[test]
    fn option_rows_come_in_file_order_with_their_kinds() {
        let m = parse(SRC).unwrap();
        let rows = option_rows(SRC, m.options.as_ref().unwrap());
        let got: Vec<(&str, OptKind)> = rows.iter().map(|r| (r.key.as_str(), r.kind.clone())).collect();
        assert_eq!(
            got,
            [
                ("n", OptKind::Number { int: true }),
                ("f", OptKind::Number { int: false }),
                ("on", OptKind::Bool),
                ("tint", OptKind::Color),
                ("ramp", OptKind::Ramp),
                ("label", OptKind::Text),
                ("seed", OptKind::Number { int: true }),
                ("nested", OptKind::Other),
                ("mix", OptKind::Other),
            ]
        );
        assert_eq!(rows[3].default, Value::from("#ff8800"));
    }

    #[test]
    fn the_options_sent_to_the_runner_hold_every_key_but_the_seed() {
        let m = parse(SRC).unwrap();
        let rows = option_rows(SRC, m.options.as_ref().unwrap());
        let mut cur = Map::new();
        cur.insert("f".into(), Value::from(0.9));
        let o = options_object(&rows, &cur);
        assert_eq!(o["f"], 0.9);
        assert_eq!(o["n"], 12);
        assert_eq!(o["tint"], "#ff8800");
        assert!(o.get("seed").is_none());
    }

    #[test]
    fn an_option_edit_changes_only_that_value_in_the_files_style() {
        let m = parse(SRC).unwrap();
        let o = m.options.as_ref().unwrap();
        let apply = |path: &str, v: Value| {
            let e = option_edit(SRC, o, path, &v).unwrap();
            crate::rewrite::apply_edits(SRC, &[e]).unwrap()
        };
        assert!(apply("n", Value::from(20)).contains("\"n\": 20,"));
        assert!(apply("n", Value::from(20.5)).contains("\"n\": 20.5,"), "an integer option may take a fraction");
        assert!(apply("f", Value::from(1.0)).contains("\"f\": 1.0,"));
        assert!(apply("on", Value::from(false)).contains("\"on\": false,"));
        assert!(apply("tint", Value::from("#010203")).contains("\"tint\": \"#010203\","));
        assert!(apply("ramp[1]", Value::from("#123456")).contains("[\"#000\", \"#123456\"]"));
        assert!(apply("label", Value::from("a \"q\"")).contains("\"label\": \"a \\\"q\\\"\","));
        // a whole ramp may change its length
        assert!(apply("ramp", serde_json::json!(["#111111", "#222222", "#333333"])).contains("\"ramp\": [\"#111111\", \"#222222\", \"#333333\"],"));
        assert_eq!(option_edit(SRC, o, "ramp", &serde_json::json!([])), None);
        // a kind mismatch or a path that is not there is no edit
        assert_eq!(option_edit(SRC, o, "on", &Value::from(1)), None);
        assert_eq!(option_edit(SRC, o, "missing", &Value::from(1)), None);
        // the rest of the file is byte for byte the same
        let after = apply("f", Value::from(0.25));
        assert_eq!(after.replace("\"f\": 0.25,", "\"f\": 0.5,"), SRC);
    }

    #[test]
    fn meta_rows_show_the_five_fields_and_say_which_can_be_written() {
        let m = parse(SRC).unwrap();
        let rows = meta_rows(&m);
        assert_eq!(rows.iter().map(|r| r.key).collect::<Vec<_>>(), ["duration", "fps", "size", "loop_", "layers"]);
        assert!(rows.iter().all(|r| r.editable));
        // a constant is shown, not editable
        let m2 = parse(&SRC.replace("duration: 2.0", "duration: D")).unwrap();
        assert!(!meta_rows(&m2).iter().find(|r| r.key == "duration").unwrap().editable);
    }

    #[test]
    fn meta_edits_rewrite_one_field_and_keep_its_style() {
        let m = parse(SRC).unwrap();
        let apply = |key: &str, input: MetaInput| {
            let e = meta_edit(m.meta_field(key).unwrap(), &input).unwrap();
            crate::rewrite::apply_edits(SRC, &[e]).unwrap()
        };
        assert!(apply("duration", MetaInput::Number(1.25)).contains("duration: 1.25,"));
        assert!(apply("fps", MetaInput::Number(60.0)).contains("fps: 60.0,"));
        assert!(apply("loop_", MetaInput::Bool(false)).contains("loop_: false,"));
        assert!(apply("size", MetaInput::Size([96.0, 64.5])).contains("size: [96.0, 64.5],"));
        assert!(apply("layers", MetaInput::Layers(vec!["light".into(), "BACK".into(), "Front".into()])).contains("layers: &[Layer::Back, Layer::Front, Layer::Light],"));
        // an integer field stays integer
        let mi = parse(&SRC.replace("fps: 30.0", "fps: 30")).unwrap();
        assert_eq!(meta_edit(mi.meta_field("fps").unwrap(), &MetaInput::Number(24.0)).unwrap().text, "24");
        // no layers is not a state; a wrong input, a constant and no change are not edits
        assert_eq!(meta_edit(m.meta_field("layers").unwrap(), &MetaInput::Layers(vec![])), None);
        assert_eq!(meta_edit(m.meta_field("fps").unwrap(), &MetaInput::Bool(true)), None);
        assert_eq!(meta_edit(m.meta_field("fps").unwrap(), &MetaInput::Number(30.0)), None);
        assert_eq!(meta_edit(m.meta_field("fps").unwrap(), &MetaInput::Number(f64::NAN)), None);
        let mc = parse(&SRC.replace("duration: 2.0", "duration: D")).unwrap();
        assert_eq!(meta_edit(mc.meta_field("duration").unwrap(), &MetaInput::Number(3.0)), None);
    }

    #[test]
    fn a_byte_offset_becomes_an_lsp_position() {
        let t = "ab\ncd\u{e9}f\nx";
        assert_eq!([position(t, 0), position(t, 3), position(t, 7), position(t, 9), position(t, 99)], [(0, 0), (1, 0), (1, 3), (2, 0), (2, 1)]);
    }

    #[test]
    fn option_ranges_follow_the_kind() {
        let m = parse(SRC).unwrap();
        let rows = option_rows(SRC, m.options.as_ref().unwrap());
        let r = |k: &str| option_range(rows.iter().find(|r| r.key == k).unwrap());
        assert_eq!(r("n"), Some(Range { min: 0.0, max: 24.0, step: 1.0 }));
        assert_eq!(r("f"), Some(Range { min: -0.5, max: 1.5, step: 0.1 }));
        assert_eq!(r("seed"), Some(Range { min: 1.0, max: 9999.0, step: 1.0 }));
        assert_eq!(r("on"), None);
        assert_eq!(r("tint"), None);
    }

}
