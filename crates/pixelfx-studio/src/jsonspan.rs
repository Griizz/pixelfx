//! A JSON scanner that keeps byte spans. `serde_json` gives none, and re-serialising `meta.options` would lose the
//! file's formatting and key order, so write-back replaces a value's bytes in place.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Null,
    Bool,
    Number,
    String,
    Array,
    Object,
}

/// One value of the document and the bytes it occupies (a string includes its quotes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value {
    /// `""` for the root, `palette`, `palette[2]`, `a.b`.
    pub path: String,
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonError {
    pub pos: usize,
    pub msg: &'static str,
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "JSON error at byte {}: {}", self.pos, self.msg)
    }
}
impl std::error::Error for JsonError {}

/// Every value of `text`, parents before their children, in document order.
pub fn scan(text: &str) -> Result<Vec<Value>, JsonError> {
    let mut s = Scanner { b: text.as_bytes(), i: 0, out: Vec::new() };
    s.ws();
    s.value(String::new())?;
    s.ws();
    if s.i != s.b.len() {
        return Err(s.err("trailing characters"));
    }
    Ok(s.out)
}

/// `text` with `value` replaced by `new`.
pub fn replace(text: &str, value: &Value, new: &str) -> String {
    format!("{}{}{}", &text[..value.start], new, &text[value.end..])
}

struct Scanner<'a> {
    b: &'a [u8],
    i: usize,
    out: Vec<Value>,
}

impl Scanner<'_> {
    fn err(&self, msg: &'static str) -> JsonError {
        JsonError { pos: self.i, msg }
    }
    fn ws(&mut self) {
        while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> Result<(), JsonError> {
        if self.b.get(self.i) == Some(&c) {
            self.i += 1;
            Ok(())
        } else {
            Err(self.err("unexpected character"))
        }
    }
    fn word(&mut self, w: &str) -> Result<(), JsonError> {
        if self.b[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            Ok(())
        } else {
            Err(self.err("bad literal"))
        }
    }
    /// A string's bytes, quotes included; returns the decoded text only for keys.
    fn string(&mut self) -> Result<String, JsonError> {
        self.eat(b'"')?;
        let from = self.i;
        loop {
            match self.b.get(self.i) {
                None => return Err(self.err("unterminated string")),
                Some(b'"') => break,
                Some(b'\\') => self.i += 2,
                Some(_) => self.i += 1,
            }
        }
        let raw = std::str::from_utf8(&self.b[from..self.i]).map_err(|_| self.err("invalid UTF-8"))?;
        self.i += 1;
        Ok(raw.to_string())
    }
    fn value(&mut self, path: String) -> Result<(), JsonError> {
        let start = self.i;
        let slot = self.out.len();
        self.out.push(Value { path: path.clone(), kind: Kind::Null, start, end: start });
        let kind = match self.b.get(self.i) {
            Some(b'{') => {
                self.i += 1;
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                } else {
                    loop {
                        self.ws();
                        let key = self.string()?;
                        self.ws();
                        self.eat(b':')?;
                        self.ws();
                        let p = if path.is_empty() { key } else { format!("{path}.{key}") };
                        self.value(p)?;
                        self.ws();
                        match self.b.get(self.i) {
                            Some(b',') => self.i += 1,
                            Some(b'}') => {
                                self.i += 1;
                                break;
                            }
                            _ => return Err(self.err("expected , or }")),
                        }
                    }
                }
                Kind::Object
            }
            Some(b'[') => {
                self.i += 1;
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                } else {
                    let mut n = 0;
                    loop {
                        self.ws();
                        self.value(format!("{path}[{n}]"))?;
                        n += 1;
                        self.ws();
                        match self.b.get(self.i) {
                            Some(b',') => self.i += 1,
                            Some(b']') => {
                                self.i += 1;
                                break;
                            }
                            _ => return Err(self.err("expected , or ]")),
                        }
                    }
                }
                Kind::Array
            }
            Some(b'"') => {
                self.string()?;
                Kind::String
            }
            Some(b't') => {
                self.word("true")?;
                Kind::Bool
            }
            Some(b'f') => {
                self.word("false")?;
                Kind::Bool
            }
            Some(b'n') => {
                self.word("null")?;
                Kind::Null
            }
            Some(c) if c.is_ascii_digit() || *c == b'-' => {
                while self.b.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.' | b'e' | b'E')) {
                    self.i += 1;
                }
                Kind::Number
            }
            _ => return Err(self.err("expected a value")),
        };
        self.out[slot].kind = kind;
        self.out[slot].end = self.i;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r##"{ "palette": ["#000000", "#ffffff"], "lines": 64, "on": true, "n": null, "nest": { "a": -1.5e-3, "b": [] }, "s": "q\"x" }"##;

    fn text<'a>(src: &'a str, v: &Value) -> &'a str {
        &src[v.start..v.end]
    }

    #[test]
    fn spans_and_paths() {
        let vs = scan(DOC).unwrap();
        let get = |p: &str| vs.iter().find(|v| v.path == p).unwrap_or_else(|| panic!("{p}"));
        assert_eq!((get("").kind, text(DOC, get(""))), (Kind::Object, DOC));
        assert_eq!(text(DOC, get("palette")), r##"["#000000", "#ffffff"]"##);
        assert_eq!((get("palette[1]").kind, text(DOC, get("palette[1]"))), (Kind::String, r##""#ffffff""##));
        assert_eq!((get("lines").kind, text(DOC, get("lines"))), (Kind::Number, "64"));
        assert_eq!(get("on").kind, Kind::Bool);
        assert_eq!(get("n").kind, Kind::Null);
        assert_eq!(text(DOC, get("nest.a")), "-1.5e-3");
        assert_eq!((get("nest.b").kind, text(DOC, get("nest.b"))), (Kind::Array, "[]"));
        assert_eq!(text(DOC, get("s")), r#""q\"x""#);
    }

    #[test]
    fn replacing_a_value_by_itself_is_identity_and_one_number_changes_only_its_bytes() {
        let vs = scan(DOC).unwrap();
        for v in &vs {
            assert_eq!(replace(DOC, v, text(DOC, v)), DOC);
        }
        let lines = vs.iter().find(|v| v.path == "lines").unwrap();
        let out = replace(DOC, lines, "7.5");
        assert_eq!(out, DOC.replace("\"lines\": 64", "\"lines\": 7.5"));
        let again = scan(&out).unwrap();
        assert_eq!(again.len(), vs.len());
    }

    #[test]
    fn rejects_bad_documents() {
        for bad in ["", "{", r#"{"a" 1}"#, "[1,]", r#"{"a":1} x"#, "tru"] {
            assert!(scan(bad).is_err(), "{bad:?}");
        }
    }
}
