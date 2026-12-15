//! The effect model: what Studio reads out of one effect file with `syn`. Meta fields, the options literal and the
//! controls. Every piece carries the byte span of its source text, so a change goes back into the file as a
//! replacement of those bytes and nothing else.

use crate::controls::{ControlDef, ControlKind};
use crate::jsonspan;
use proc_macro2::{LineColumn, TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::{Expr, ExprStruct, Item, Lit, UnOp};

/// A piece of the source: its bytes, and where it starts (1-based line, 0-based column in characters).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
}

/// A value written in `Meta`, as far as it is a literal.
#[derive(Clone, Debug, PartialEq)]
pub enum MetaValue {
    Str(String),
    Float(f64),
    Int(i64),
    Bool(bool),
    Array(Vec<MetaValue>),
    /// A path such as a constant (`SIZE`, `W`).
    Path(String),
    /// Anything else (an expression, a closure).
    Other,
}

impl MetaValue {
    /// Whether the value is made of literals only, so the editor can rewrite it. A constant reference is shown but its literal lives in a `const` item.
    pub fn is_literal(&self) -> bool {
        match self {
            MetaValue::Str(_) | MetaValue::Float(_) | MetaValue::Int(_) | MetaValue::Bool(_) => true,
            MetaValue::Array(v) => v.iter().all(MetaValue::is_literal),
            MetaValue::Path(_) | MetaValue::Other => false,
        }
    }
}

/// A field of the `Meta { .. }` expression, or of the `screen_meta!` call.
#[derive(Clone, Debug, PartialEq)]
pub struct MetaField {
    pub key: String,
    /// The value's expression.
    pub span: Span,
    pub text: String,
    pub value: MetaValue,
}

/// The `options` raw string: its body (the JSON) and every value in it.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionsModel {
    /// The whole string literal.
    pub literal: Span,
    /// The JSON text between the quotes.
    pub body: Span,
    pub values: Vec<jsonspan::Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffectModel {
    pub meta: Vec<MetaField>,
    /// The meta came from `screen_meta! { .. }`.
    pub meta_macro: bool,
    pub options: Option<OptionsModel>,
    pub has_draw: bool,
    pub has_create: bool,
    /// `meta.controls`, in display order. An entry written in a form this reader does not know is left out.
    pub controls: Vec<ControlDef>,
}

impl EffectModel {
    pub fn meta_field(&self, key: &str) -> Option<&MetaField> {
        self.meta.iter().find(|f| f.key == key)
    }
    /// A sim paints its frames in order; a draw-only effect is a function of time.
    pub fn is_sim(&self) -> bool {
        self.has_create
    }
}

#[derive(Debug)]
pub struct ParseError(pub String);
impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ParseError {}

/// Byte offsets of the lines of a text, to turn `proc_macro2`'s line and column into a byte offset.
struct Offsets<'a> {
    src: &'a str,
    starts: Vec<usize>,
}

impl<'a> Offsets<'a> {
    fn new(src: &'a str) -> Self {
        let mut starts = vec![0];
        starts.extend(src.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i + 1));
        Offsets { src, starts }
    }
    fn byte(&self, lc: LineColumn) -> usize {
        let Some(&s) = self.starts.get(lc.line.wrapping_sub(1)) else { return self.src.len() };
        let rest = &self.src[s..];
        if rest.is_ascii() {
            return s + lc.column.min(rest.len());
        }
        s + rest.char_indices().nth(lc.column).map_or(rest.len(), |(i, _)| i)
    }
    fn span(&self, a: LineColumn, b: LineColumn) -> Span {
        Span { start: self.byte(a), end: self.byte(b), line: a.line, col: a.column, end_line: b.line }
    }
    fn of(&self, node: &impl Spanned) -> Span {
        let s = node.span();
        self.span(s.start(), s.end())
    }
    fn text(&self, s: Span) -> &'a str {
        &self.src[s.start..s.end]
    }
}

pub fn parse(src: &str) -> Result<EffectModel, ParseError> {
    let file = syn::parse_file(src).map_err(|e| {
        let lc = e.span().start();
        ParseError(format!("{}:{}: {e}", lc.line, lc.column + 1))
    })?;
    let off = Offsets::new(src);
    let mut model = EffectModel { meta: Vec::new(), meta_macro: false, options: None, has_draw: false, has_create: false, controls: Vec::new() };
    for item in &file.items {
        if let Item::Static(s) = item {
            if s.ident == "EFFECT" {
                read_effect(&s.expr, &off, &mut model);
            }
        }
    }
    Ok(model)
}

// ---------------------------------------------------------------------------------------------------------
// Meta

fn last_ident(path: &syn::Path) -> String {
    path.segments.last().map(|s| s.ident.to_string()).unwrap_or_default()
}

fn path_text(path: &syn::Path) -> String {
    path.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join("::")
}

fn is_none(e: &Expr) -> bool {
    matches!(e, Expr::Path(p) if p.path.is_ident("None"))
}

fn read_effect(init: &Expr, off: &Offsets, m: &mut EffectModel) {
    let Expr::Struct(s) = init else { return };
    for f in &s.fields {
        let syn::Member::Named(name) = &f.member else { continue };
        match name.to_string().as_str() {
            "draw" => m.has_draw = !is_none(&f.expr),
            "create" => m.has_create = !is_none(&f.expr),
            "meta" => match &f.expr {
                Expr::Struct(ms) => read_meta_struct(ms, off, m),
                Expr::Macro(mac) => {
                    m.meta_macro = true;
                    read_meta_macro(mac.mac.tokens.clone(), off, m);
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn read_meta_struct(s: &ExprStruct, off: &Offsets, m: &mut EffectModel) {
    for f in &s.fields {
        let syn::Member::Named(name) = &f.member else { continue };
        push_field(name.to_string(), &f.expr, off, m);
    }
}

fn read_meta_macro(tokens: TokenStream, off: &Offsets, m: &mut EffectModel) {
    let mut seg: Vec<TokenTree> = Vec::new();
    let flush = |seg: &mut Vec<TokenTree>, m: &mut EffectModel| {
        if let [TokenTree::Ident(k), TokenTree::Punct(c), rest @ ..] = seg.as_slice() {
            if c.as_char() == ':' && !rest.is_empty() {
                let (a, b) = (rest[0].span().start(), rest[rest.len() - 1].span().end());
                let span = off.span(a, b);
                let expr = syn::parse2::<Expr>(rest.iter().cloned().collect()).ok();
                let value = expr.as_ref().map_or(MetaValue::Other, meta_value);
                if let (true, Some(e)) = (k == "controls", &expr) {
                    m.controls = read_controls(e);
                }
                m.meta.push(MetaField { key: k.to_string(), span, text: off.text(span).to_string(), value });
            }
        }
        seg.clear();
    };
    for tt in tokens {
        match &tt {
            TokenTree::Punct(p) if p.as_char() == ',' => flush(&mut seg, m),
            _ => seg.push(tt),
        }
    }
    flush(&mut seg, m);
    read_options(m, off);
}

fn push_field(key: String, e: &Expr, off: &Offsets, m: &mut EffectModel) {
    let span = off.of(e);
    if key == "controls" {
        m.controls = read_controls(e);
    }
    m.meta.push(MetaField { key, span, text: off.text(span).to_string(), value: meta_value(e) });
    if m.meta.last().is_some_and(|f| f.key == "options") {
        read_options(m, off);
    }
}

/// The options model from the `options` field, when its string has no escapes (a raw string always).
fn read_options(m: &mut EffectModel, off: &Offsets) {
    let Some(f) = m.meta.iter().find(|f| f.key == "options") else { return };
    let MetaValue::Str(_) = f.value else { return };
    let t = f.text.as_str();
    let Some(q) = t.find('"') else { return };
    let raw = t.starts_with('r');
    let hashes = t[..q].bytes().filter(|b| *b == b'#').count();
    let close = format!("\"{}", "#".repeat(if raw { hashes } else { 0 }));
    if !t.ends_with(&close) || t.len() < q + 1 + close.len() || (!raw && t.contains('\\')) {
        return;
    }
    let body = Span { start: f.span.start + q + 1, end: f.span.start + t.len() - close.len(), ..f.span };
    let Ok(values) = jsonspan::scan(off.text(body)) else { return };
    m.options = Some(OptionsModel { literal: f.span, body, values });
}

fn meta_value(e: &Expr) -> MetaValue {
    match e {
        Expr::Lit(l) => match &l.lit {
            Lit::Str(s) => MetaValue::Str(s.value()),
            Lit::Float(f) => f.base10_parse().map_or(MetaValue::Other, MetaValue::Float),
            Lit::Int(i) => i.base10_parse().map_or(MetaValue::Other, MetaValue::Int),
            Lit::Bool(b) => MetaValue::Bool(b.value),
            _ => MetaValue::Other,
        },
        Expr::Unary(u) if matches!(u.op, UnOp::Neg(_)) => match meta_value(&u.expr) {
            MetaValue::Float(v) => MetaValue::Float(-v),
            MetaValue::Int(v) => MetaValue::Int(-v),
            _ => MetaValue::Other,
        },
        Expr::Reference(r) => meta_value(&r.expr),
        Expr::Paren(p) => meta_value(&p.expr),
        Expr::Group(g) => meta_value(&g.expr),
        Expr::Array(a) => MetaValue::Array(a.elems.iter().map(meta_value).collect()),
        Expr::Path(p) => MetaValue::Path(path_text(&p.path)),
        _ => MetaValue::Other,
    }
}


// ---------------------------------------------------------------------------------------------------------
// Controls

/// The expression without references, parentheses and invisible groups around it.
fn peel(e: &Expr) -> &Expr {
    match e {
        Expr::Reference(r) => peel(&r.expr),
        Expr::Paren(p) => peel(&p.expr),
        Expr::Group(g) => peel(&g.expr),
        _ => e,
    }
}

/// `meta.controls`: an array (usually `&[..]`) of `Control { key, label, group, help, kind }`.
fn read_controls(e: &Expr) -> Vec<ControlDef> {
    let Expr::Array(a) = peel(e) else { return Vec::new() };
    a.elems.iter().filter_map(control_def).collect()
}

/// `Control::glow("key", "Group")`: the Glow control's call form.
fn glow_def(c: &syn::ExprCall) -> Option<ControlDef> {
    let Expr::Path(f) = peel(&c.func) else { return None };
    let mut names = f.path.segments.iter().rev().map(|s| s.ident.to_string());
    if (names.next()?, names.next()?) != ("glow".to_string(), "Control".to_string()) {
        return None;
    }
    let arg = |i: usize| match c.args.iter().nth(i).map(meta_value) {
        Some(MetaValue::Str(t)) => Some(t),
        _ => None,
    };
    let glow = pixelfx::core::fx::Control::glow("", "");
    Some(ControlDef { key: arg(0)?, label: glow.label.into(), group: arg(1)?, help: glow.help.into(), kind: ControlKind::Glow })
}

fn control_def(e: &Expr) -> Option<ControlDef> {
    if let Expr::Call(c) = peel(e) {
        return glow_def(c);
    }
    let Expr::Struct(s) = peel(e) else { return None };
    if last_ident(&s.path) != "Control" {
        return None;
    }
    let field = |name: &str| s.fields.iter().find(|f| matches!(&f.member, syn::Member::Named(n) if n == name)).map(|f| &f.expr);
    let text = |name: &str| match field(name).map(meta_value) {
        Some(MetaValue::Str(t)) => Some(t),
        _ => None,
    };
    Some(ControlDef { key: text("key")?, label: text("label").unwrap_or_default(), group: text("group").unwrap_or_default(), help: text("help").unwrap_or_default(), kind: control_kind(field("kind")?)? })
}

fn number(e: &Expr) -> Option<f64> {
    match meta_value(e) {
        MetaValue::Float(v) => Some(v),
        MetaValue::Int(v) => Some(v as f64),
        _ => None,
    }
}

fn control_kind(e: &Expr) -> Option<ControlKind> {
    match peel(e) {
        Expr::Path(p) => match last_ident(&p.path).as_str() {
            "Flag" => Some(ControlKind::Flag),
            "Glow" => Some(ControlKind::Glow),
            "Color" => Some(ControlKind::Color),
            "Palette" => Some(ControlKind::Palette),
            _ => None,
        },
        Expr::Struct(s) => {
            let num = |name: &str| s.fields.iter().find(|f| matches!(&f.member, syn::Member::Named(n) if n == name)).and_then(|f| number(&f.expr));
            match last_ident(&s.path).as_str() {
                "Num" => Some(ControlKind::Num { min: num("min")?, max: num("max")?, step: num("step")? }),
                "Count" => {
                    let whole = |v: f64| (v >= 0.0 && v.fract() == 0.0 && v <= f64::from(u32::MAX)).then_some(v as u32);
                    Some(ControlKind::Count { min: whole(num("min")?)?, max: whole(num("max")?)? })
                }
                _ => None,
            }
        }
        Expr::Call(c) => {
            let Expr::Path(p) = peel(&c.func) else { return None };
            let (true, Some(list)) = (last_ident(&p.path) == "Choice", c.args.first()) else { return None };
            let MetaValue::Array(items) = meta_value(list) else { return None };
            items.into_iter().map(|i| if let MetaValue::Str(s) = i { Some(s) } else { None }).collect::<Option<Vec<_>>>().map(ControlKind::Choice)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(rel: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
    }

    const HEAD: &str = "use pixelfx::core::*;\n";
    const CONTROLS: &str = r#"controls: &[
            Control { key: "density", label: "Density", group: "Smoke", help: "How thick it is.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "rings", label: "Rings", group: "Rings", help: "", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "sparks", label: "Sparks", group: "Debris", help: "", kind: ControlKind::Flag },
            Control { key: "tint", label: "Tint", group: "Blast", help: "", kind: ControlKind::Color },
            Control { key: "palette", label: "Palette", group: "Blast", help: "", kind: ControlKind::Palette },
            Control { key: "mode", label: "Mode", group: "Blast", help: "", kind: ControlKind::Choice(&["soft", "hard"]) },
            Control { key: "bias", label: "Bias", group: "", help: "", kind: ControlKind::Num { min: -1.0, max: 1.0, step: 1.0 } },
        ],"#;

    fn with_controls(body: &str) -> String {
        format!("{HEAD}pub static EFFECT: Effect = Effect {{ meta: Meta {{ name: \"x\", options: r##\"{{ \"density\": 1.0 }}\"##, {body} ..Meta::DEFAULT }}, draw: Some(draw), ..Effect::EMPTY }};\nfn draw(p: &mut Painter, t: f64, o: &Opts) {{}}\n")
    }

    #[test]
    fn controls_are_read_in_declared_order_with_every_kind() {
        let m = parse(&with_controls(CONTROLS)).unwrap();
        let got: Vec<(&str, &str, &str, &str)> = m.controls.iter().map(|c| (c.key.as_str(), c.label.as_str(), c.group.as_str(), c.help.as_str())).collect();
        assert_eq!(
            got,
            [("density", "Density", "Smoke", "How thick it is."), ("rings", "Rings", "Rings", ""), ("sparks", "Sparks", "Debris", ""), ("tint", "Tint", "Blast", ""), ("palette", "Palette", "Blast", ""), ("mode", "Mode", "Blast", ""), ("bias", "Bias", "", "")]
        );
        let kinds: Vec<&ControlKind> = m.controls.iter().map(|c| &c.kind).collect();
        assert_eq!(kinds[0], &ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 });
        assert_eq!(kinds[1], &ControlKind::Count { min: 1, max: 6 });
        assert_eq!(&kinds[2..5], [&ControlKind::Flag, &ControlKind::Color, &ControlKind::Palette]);
        assert_eq!(kinds[5], &ControlKind::Choice(vec!["soft".into(), "hard".into()]));
        assert_eq!(kinds[6], &ControlKind::Num { min: -1.0, max: 1.0, step: 1.0 }, "negative and whole-number bounds");
        // the options and the meta field are still read beside it
        assert!(m.options.is_some() && m.meta_field("controls").is_some());
    }

    #[test]
    fn a_glow_control_is_read_in_its_path_and_call_forms() {
        let m = parse(&with_controls(
            r#"controls: &[
                Control { key: "a_glow", label: "Glow", group: "A", help: "", kind: ControlKind::Glow },
                Control::glow("plasma_ball_glow", "Plasma ball"),
                Control::glow("bad", 3),
            ],"#,
        ))
        .unwrap();
        let got: Vec<(&str, &str, &str, &ControlKind)> = m.controls.iter().map(|c| (c.key.as_str(), c.label.as_str(), c.group.as_str(), &c.kind)).collect();
        assert_eq!(got, [("a_glow", "Glow", "A", &ControlKind::Glow), ("plasma_ball_glow", "Glow", "Plasma ball", &ControlKind::Glow)]);
        assert_eq!(m.controls[1].help, pixelfx::core::fx::Control::glow("", "").help);
        assert!(!m.controls[1].help.is_empty());
    }

    #[test]
    fn an_effect_without_controls_has_none_and_an_unknown_entry_is_left_out() {
        assert!(parse(&with_controls("")).unwrap().controls.is_empty());
        let m = parse(&with_controls(
            r#"controls: &[
                Control { key: "a", label: "A", group: "G", help: "", kind: ControlKind::Flag },
                Control { key: "b", label: "B", group: "G", help: "", kind: ControlKind::Slider },
                Control { key: "c", label: "C", group: "G", help: "", kind: ControlKind::Count { min: 1.5, max: 3 } },
                make_control(),
                Control { key: "d", label: "D", group: "G", help: "", kind: ControlKind::Color },
            ],"#,
        ))
        .unwrap();
        assert_eq!(m.controls.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["a", "d"]);
    }

    #[test]
    fn controls_in_the_screen_meta_macro_form_are_read_too() {
        let src = format!(
            "{HEAD}pub static EFFECT: Effect = Effect {{ meta: screen_meta! {{ name: \"x\", duration: D, options: r##\"{{ \"n\": 2 }}\"##, {CONTROLS} }}, draw: Some(draw), ..Effect::EMPTY }};\nfn draw(p: &mut Painter, t: f64, o: &Opts) {{}}\n"
        );
        let m = parse(&src).unwrap();
        assert!(m.meta_macro);
        assert_eq!(m.controls.len(), 7);
        assert_eq!(m.controls[0].key, "density");
    }

    /// A file in the registry's struct-form shape: constants in `fps`, a `create` sim, options with a ramp.
    fn constants_file(controls: &str) -> String {
        format!(
            "{HEAD}const FPS: f64 = 30.0;\npub static EFFECT: Effect = Effect {{\n    meta: Meta {{\n        name: \"Impact frame\",\n        duration: 0.3,\n        fps: FPS,\n        loop_: false,\n        {controls}\n        options: r##\"{{ \"palette\": [\"#000000\", \"#ffffff\"], \"lines\": 64, \"seed\": 19 }}\"##,\n        ..Meta::DEFAULT\n    }},\n    create: Some(create),\n    ..Effect::EMPTY\n}};\nfn create(o: &Opts) -> Box<dyn Sim> {{ todo!() }}\n"
        )
    }

    #[test]
    fn controls_do_not_disturb_the_spans_of_the_other_fields() {
        let src = constants_file(CONTROLS);
        let m = parse(&src).unwrap();
        assert_eq!(m.controls.len(), 7);
        let o = m.options.as_ref().unwrap();
        assert_eq!(&src[o.body.start..o.body.end], r##"{ "palette": ["#000000", "#ffffff"], "lines": 64, "seed": 19 }"##);
    }

    #[test]
    fn meta_struct_form_with_constants() {
        let src = constants_file("");
        let m = parse(&src).unwrap();
        assert!(m.has_create && !m.has_draw && !m.meta_macro);
        assert_eq!(m.meta_field("fps").unwrap().value, MetaValue::Path("FPS".into()));
        assert!(!m.meta_field("fps").unwrap().value.is_literal());
        assert_eq!(m.meta_field("duration").unwrap().value, MetaValue::Float(0.3));
        assert!(m.meta_field("duration").unwrap().value.is_literal());
        assert_eq!(m.meta_field("loop_").unwrap().value, MetaValue::Bool(false));
        assert_eq!(m.meta_field("name").unwrap().value, MetaValue::Str("Impact frame".into()));
        let o = m.options.as_ref().unwrap();
        assert_eq!(&src[o.body.start..o.body.end], r##"{ "palette": ["#000000", "#ffffff"], "lines": 64, "seed": 19 }"##);
        assert!(o.values.iter().any(|v| v.path == "palette[1]"));
    }

    #[test]
    fn screen_meta_macro_form() {
        let src = std::fs::read_to_string(repo("crates/pixelfx-effects/src/fx/transitions/iris.rs")).unwrap();
        let m = parse(&src).unwrap();
        assert!(m.meta_macro);
        assert_eq!(m.meta_field("name").unwrap().value, MetaValue::Str("Iris".into()));
        assert_eq!(m.meta_field("duration").unwrap().value, MetaValue::Path("D".into()));
        let o = m.options.as_ref().unwrap();
        assert!(src[o.body.start..o.body.end].starts_with('{'));
        // the text of every field is the source text of its span
        for f in &m.meta {
            assert_eq!(&src[f.span.start..f.span.end], f.text);
        }
    }

    /// Over every effect file: the meta and options parse, the options values re-scan, and the controls read are
    /// exactly the `Control {` literals and `Control::glow(` calls written, each over an option the file has.
    #[test]
    fn all_244_files_parse_with_their_meta_options_and_controls() {
        let mut macro_files = 0;
        for e in crate::scan::scan(&crate::scan::fx_dir(&repo(""))) {
            let src = std::fs::read_to_string(&e.path).unwrap();
            let m = parse(&src).unwrap_or_else(|err| panic!("{}: {err}", e.id));
            let o = m.options.as_ref().unwrap_or_else(|| panic!("{}", e.id));
            // every JSON value's span, replaced by itself, reproduces the options text
            let body = &src[o.body.start..o.body.end];
            for v in &o.values {
                assert_eq!(jsonspan::replace(body, v, &body[v.start..v.end]), body, "{} {}", e.id, v.path);
            }
            assert!(!o.values.is_empty());
            assert!(m.meta_field("name").is_some(), "{}", e.id);
            macro_files += usize::from(m.meta_macro);
            let written = src.matches("Control {").count() + src.matches("Control::glow(").count();
            assert!(!m.controls.is_empty(), "{}: no controls read", e.id);
            assert_eq!(m.controls.len(), written, "{}: {} controls written, {} read", e.id, written, m.controls.len());
            for c in &m.controls {
                assert!(o.values.iter().any(|v| v.path == c.key), "{}: control `{}` is not an option", e.id, c.key);
            }
        }
        assert!(macro_files > 0, "no `screen_meta!` file was seen");
    }
}
