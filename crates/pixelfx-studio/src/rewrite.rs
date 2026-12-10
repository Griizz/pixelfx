//! Span edits: `apply_edits` writes changed values into a file by byte span, and `rewrite` makes the preview crate's
//! copy of a file by same-line replacements while remembering where each one went, so a compiler position in the
//! copy maps back to the original.

use std::ops::Range;

/// A replacement of `span` of the file by `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit {
    pub span: Range<usize>,
    pub text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum EditError {
    OutOfRange(Range<usize>),
    Overlap(Range<usize>),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::OutOfRange(r) => write!(f, "edit {r:?} is outside the text"),
            EditError::Overlap(r) => write!(f, "edit {r:?} overlaps another"),
        }
    }
}
impl std::error::Error for EditError {}

/// Apply non-overlapping edits, from the end of the file to the start so earlier spans stay valid. Bytes outside
/// the edits are untouched; no edits give back the input.
pub fn apply_edits(src: &str, edits: &[TextEdit]) -> Result<String, EditError> {
    let mut order: Vec<&TextEdit> = edits.iter().collect();
    order.sort_by_key(|e| (e.span.start, e.span.end));
    for e in &order {
        if e.span.start > e.span.end || e.span.end > src.len() || !src.is_char_boundary(e.span.start) || !src.is_char_boundary(e.span.end) {
            return Err(EditError::OutOfRange(e.span.clone()));
        }
    }
    for w in order.windows(2) {
        if w[0].span.end > w[1].span.start {
            return Err(EditError::Overlap(w[1].span.clone()));
        }
    }
    let mut out = src.to_string();
    for e in order.iter().rev() {
        out.replace_range(e.span.clone(), &e.text);
    }
    Ok(out)
}

/// One replaced piece: the original bytes and the bytes they became.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacement {
    pub orig: Range<usize>,
    pub new: Range<usize>,
}

/// A file with some replacements applied.
#[derive(Clone, Debug)]
pub struct Rewritten {
    pub source: String,
    /// In source order.
    pub replacements: Vec<Replacement>,
    /// Length of the original text.
    pub orig_len: usize,
}

/// `src` with `edits` applied (none overlapping), remembering where each replacement landed.
pub fn rewrite(src: &str, edits: &[TextEdit]) -> Rewritten {
    let mut order: Vec<&TextEdit> = edits.iter().collect();
    order.sort_by_key(|e| e.span.start);
    let mut source = String::with_capacity(src.len() + 256);
    let mut replacements = Vec::with_capacity(order.len());
    let mut at = 0;
    for e in order {
        assert!(e.span.start >= at, "overlapping replacements at byte {}", e.span.start);
        source.push_str(&src[at..e.span.start]);
        let start = source.len();
        source.push_str(&e.text);
        replacements.push(Replacement { orig: e.span.clone(), new: start..source.len() });
        at = e.span.end;
    }
    source.push_str(&src[at..]);
    Rewritten { source, replacements, orig_len: src.len() }
}

impl Rewritten {
    /// The offset in the original of an offset in the rewritten text. Inside a replacement the start maps to the
    /// start of the replaced text and the end to its end.
    pub fn to_original(&self, offset: usize, is_end: bool) -> usize {
        let i = self.replacements.partition_point(|r| r.new.end <= offset);
        match self.replacements.get(i) {
            Some(r) if offset >= r.new.start => {
                if is_end {
                    r.orig.end
                } else {
                    r.orig.start
                }
            }
            _ => {
                // every replacement before it changed the text's length
                let grown: isize = self.replacements[..i].iter().map(|r| r.new.len() as isize - r.orig.len() as isize).sum();
                (offset as isize - grown).clamp(0, self.orig_len as isize) as usize
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "let a = 1.5;\nlet b = \"é\";\nlet c = 2.5;\n";

    fn at(needle: &str, text: &str) -> TextEdit {
        let i = SRC.find(needle).unwrap();
        TextEdit { span: i..i + needle.len(), text: text.into() }
    }

    #[test]
    fn no_edits_round_trips_byte_for_byte() {
        assert_eq!(apply_edits(SRC, &[]).unwrap(), SRC);
        assert_eq!(apply_edits(SRC, &[at("1.5", "1.5")]).unwrap(), SRC);
    }

    #[test]
    fn edits_apply_in_any_order_and_change_only_their_bytes() {
        let out = apply_edits(SRC, &[at("2.5", "10.25"), at("1.5", "9.0")]).unwrap();
        assert_eq!(out, "let a = 9.0;\nlet b = \"é\";\nlet c = 10.25;\n");
    }

    #[test]
    fn overlaps_and_ranges_outside_the_text_are_refused() {
        let a = at("1.5", "x");
        let clash = TextEdit { span: a.span.start..a.span.end + 5, text: String::new() };
        assert!(matches!(apply_edits(SRC, &[a, clash]), Err(EditError::Overlap(_))));
        assert!(matches!(apply_edits(SRC, &[TextEdit { span: 0..SRC.len() + 1, text: String::new() }]), Err(EditError::OutOfRange(_))));
        // inside the two bytes of é
        let e = SRC.find('é').unwrap();
        assert!(matches!(apply_edits(SRC, &[TextEdit { span: e + 1..e + 2, text: String::new() }]), Err(EditError::OutOfRange(_))));
    }

    #[test]
    fn rewritten_offsets_map_back_to_the_original() {
        let r = rewrite(SRC, &[at("1.5", "crate::x(1.5)"), at("2.5", "y")]);
        assert_eq!(r.source, "let a = crate::x(1.5);\nlet b = \"é\";\nlet c = y;\n");
        let new = r.source.find("crate::x(1.5)").unwrap();
        // inside a replacement: its start and end map to the replaced text's
        assert_eq!((r.to_original(new + 3, false), r.to_original(new + 3, true)), (SRC.find("1.5").unwrap(), SRC.find("1.5").unwrap() + 3));
        // after it: shifted back by the growth
        let b = r.source.find("let b").unwrap();
        assert_eq!(r.to_original(b, false), SRC.find("let b").unwrap());
        assert_eq!(r.to_original(r.source.len(), true), SRC.len());
    }
}
