//! A unified diff of two texts, in the form `git diff` writes and the diff view parses.

/// What one line of the old text became.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Keep,
    Del,
    Ins,
}

/// Lines of context around each change.
const CONTEXT: usize = 3;
/// Above this many cells the changed middle is shown as wholly replaced instead of being matched line by line.
const MAX_CELLS: usize = 16_000_000;

/// Lines with their terminating `\n` kept, so a missing final newline is a difference.
fn lines(s: &str) -> Vec<&str> {
    s.split_inclusive('\n').collect()
}

/// The edit script turning `a` into `b`: common prefix and suffix are kept, the middle is matched by longest
/// common subsequence.
fn script(a: &[&str], b: &[&str]) -> Vec<Op> {
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (ma, mb) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    let mut ops = vec![Op::Keep; pre];
    if ma.len().saturating_mul(mb.len()) > MAX_CELLS {
        ops.extend(std::iter::repeat_n(Op::Del, ma.len()));
        ops.extend(std::iter::repeat_n(Op::Ins, mb.len()));
    } else {
        // lcs[i][j]: the common subsequence length of ma[i..] and mb[j..]
        let w = mb.len() + 1;
        let mut lcs = vec![0u32; (ma.len() + 1) * w];
        for i in (0..ma.len()).rev() {
            for j in (0..mb.len()).rev() {
                lcs[i * w + j] = if ma[i] == mb[j] { lcs[(i + 1) * w + j + 1] + 1 } else { lcs[(i + 1) * w + j].max(lcs[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < ma.len() || j < mb.len() {
            if i < ma.len() && j < mb.len() && ma[i] == mb[j] {
                ops.push(Op::Keep);
                i += 1;
                j += 1;
            } else if j == mb.len() || (i < ma.len() && lcs[(i + 1) * w + j] >= lcs[i * w + j + 1]) {
                ops.push(Op::Del);
                i += 1;
            } else {
                ops.push(Op::Ins);
                j += 1;
            }
        }
    }
    ops.extend(std::iter::repeat_n(Op::Keep, suf));
    ops
}

fn push_line(out: &mut String, sign: char, line: &str) {
    out.push(sign);
    out.push_str(line);
    if !line.ends_with('\n') {
        out.push_str("\n\\ No newline at end of file\n");
    }
}

/// The unified diff of `path` from `old` to `new`; `None` is a file that does not exist on that side. Empty when the
/// two are the same.
pub fn unified(path: &str, old: Option<&str>, new: Option<&str>) -> String {
    if old == new {
        return String::new();
    }
    let (a, b) = (lines(old.unwrap_or("")), lines(new.unwrap_or("")));
    let ops = script(&a, &b);
    let mut out = format!("diff --git a/{path} b/{path}\n");
    match (old, new) {
        (None, _) => out.push_str("new file mode 100644\n--- /dev/null\n"),
        (_, None) => out.push_str("deleted file mode 100644\n"),
        _ => {}
    }
    if old.is_some() {
        out.push_str(&format!("--- a/{path}\n"));
    }
    out.push_str(&if new.is_some() { format!("+++ b/{path}\n") } else { "+++ /dev/null\n".to_string() });

    let changed: Vec<usize> = ops.iter().enumerate().filter(|(_, o)| **o != Op::Keep).map(|(i, _)| i).collect();
    let mut g = 0;
    while g < changed.len() {
        // a group runs while the unchanged gap to the next change is no wider than both contexts
        let mut e = g;
        while e + 1 < changed.len() && changed[e + 1] - changed[e] - 1 <= 2 * CONTEXT {
            e += 1;
        }
        let start = changed[g].saturating_sub(CONTEXT);
        let end = (changed[e] + 1 + CONTEXT).min(ops.len());
        let (mut ai, mut bi) = (0, 0);
        for op in &ops[..start] {
            ai += usize::from(*op != Op::Ins);
            bi += usize::from(*op != Op::Del);
        }
        let (alen, blen) = ops[start..end].iter().fold((0, 0), |(x, y), op| (x + usize::from(*op != Op::Ins), y + usize::from(*op != Op::Del)));
        let from = |start: usize, len: usize| if len == 0 { start } else { start + 1 };
        out.push_str(&format!("@@ -{},{alen} +{},{blen} @@\n", from(ai, alen), from(bi, blen)));
        for op in &ops[start..end] {
            match op {
                Op::Keep => {
                    push_line(&mut out, ' ', a[ai]);
                    ai += 1;
                    bi += 1;
                }
                Op::Del => {
                    push_line(&mut out, '-', a[ai]);
                    ai += 1;
                }
                Op::Ins => {
                    push_line(&mut out, '+', b[bi]);
                    bi += 1;
                }
            }
        }
        g = e + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_texts_have_no_diff() {
        assert_eq!(unified("a.rs", Some("x\ny\n"), Some("x\ny\n")), "");
        assert_eq!(unified("a.rs", None, None), "");
    }

    #[test]
    fn a_replaced_line_is_one_hunk_with_context() {
        let old = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
        let new = "1\n2\n3\n4\nfive\n6\n7\n8\n9\n";
        assert_eq!(
            unified("a.rs", Some(old), Some(new)),
            "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -2,7 +2,7 @@\n 2\n 3\n 4\n-5\n+five\n 6\n 7\n 8\n"
        );
    }

    #[test]
    fn far_apart_changes_are_separate_hunks_and_near_ones_merge() {
        let old: String = (1..=30).map(|i| format!("{i}\n")).collect();
        let far = old.replace("\n3\n", "\nthree\n").replace("\n27\n", "\ntwenty-seven\n");
        let p = unified("a.rs", Some(&old), Some(&far));
        assert_eq!(p.matches("@@ -").count(), 2, "{p}");
        let near = old.replace("\n3\n", "\nthree\n").replace("\n8\n", "\neight\n");
        let p = unified("a.rs", Some(&old), Some(&near));
        assert_eq!(p.matches("@@ -").count(), 1, "{p}");
        assert!(p.contains("@@ -1,11 +1,11 @@"), "{p}");
    }

    #[test]
    fn inserted_and_deleted_lines_are_counted_on_their_side() {
        let p = unified("a.rs", Some("a\nb\nc\n"), Some("a\nx\ny\nb\nc\n"));
        assert!(p.contains("@@ -1,3 +1,5 @@\n a\n+x\n+y\n b\n c\n"), "{p}");
        let p = unified("a.rs", Some("a\nx\ny\nb\n"), Some("a\nb\n"));
        assert!(p.contains("@@ -1,4 +1,2 @@\n a\n-x\n-y\n b\n"), "{p}");
    }

    #[test]
    fn a_created_and_a_deleted_file() {
        assert_eq!(unified("n.rs", None, Some("a\nb\n")), "diff --git a/n.rs b/n.rs\nnew file mode 100644\n--- /dev/null\n+++ b/n.rs\n@@ -0,0 +1,2 @@\n+a\n+b\n");
        assert_eq!(unified("n.rs", Some("a\n"), None), "diff --git a/n.rs b/n.rs\ndeleted file mode 100644\n--- a/n.rs\n+++ /dev/null\n@@ -1,1 +0,0 @@\n-a\n");
    }

    #[test]
    fn a_missing_final_newline_is_marked() {
        let p = unified("a.rs", Some("a\nb"), Some("a\nb\n"));
        assert!(p.contains("-b\n\\ No newline at end of file\n+b\n"), "{p}");
    }

    #[test]
    fn applying_the_script_gives_the_new_text() {
        // the ops reproduce `b` from `a` for a few shapes, including repeated lines
        for (a, b) in [("a\na\na\n", "a\na\n"), ("x\ny\nz\n", "z\ny\nx\n"), ("", "q\n"), ("q\n", ""), ("a\nb\nc\nd\n", "b\nd\ne\n")] {
            let (la, lb) = (lines(a), lines(b));
            let (mut i, mut j, mut got) = (0, 0, String::new());
            for op in script(&la, &lb) {
                match op {
                    Op::Keep => {
                        got.push_str(la[i]);
                        i += 1;
                        j += 1;
                    }
                    Op::Del => i += 1,
                    Op::Ins => {
                        got.push_str(lb[j]);
                        j += 1;
                    }
                }
            }
            assert_eq!((got.as_str(), i, j), (b, la.len(), lb.len()));
        }
    }
}
