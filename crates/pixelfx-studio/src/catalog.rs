//! Searching the effect list.

use crate::scan::EffectEntry;

/// An effect matches when every whitespace-separated term of `query` is part of its id (any case). An empty query
/// matches everything.
pub fn matches(id: &str, query: &str) -> bool {
    let id = id.to_lowercase();
    query.split_whitespace().all(|t| id.contains(&t.to_lowercase()))
}

/// The command palette's matches, best first: a name that starts with the query, a name that contains it, then any
/// other id match; at most `limit`.
pub fn rank<'a>(entries: &'a [EffectEntry], query: &str, limit: usize) -> Vec<&'a EffectEntry> {
    let q = query.trim().to_lowercase();
    let mut v: Vec<(u8, &EffectEntry)> = entries
        .iter()
        .filter(|e| matches(&e.id, &q))
        .map(|e| {
            let name = e.name().to_lowercase();
            (if name.starts_with(&q) { 0 } else if name.contains(&q) { 1 } else { 2 }, e)
        })
        .collect();
    v.sort_by_key(|(r, _)| *r);
    v.into_iter().take(limit).map(|(_, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn entries(ids: &[&str]) -> Vec<EffectEntry> {
        ids.iter().map(|id| EffectEntry { id: (*id).to_string(), path: PathBuf::new(), lib_paths: Vec::new(), draft: false }).collect()
    }

    #[test]
    fn terms_all_have_to_match_in_any_case() {
        assert!(matches("fire/Fire-Tornado", "tornado"));
        assert!(matches("fire/fire-tornado", "FIRE torn"));
        assert!(!matches("fire/fire-tornado", "ice"));
        assert!(matches("fire/torch", ""));
        assert!(matches("fire/torch", "   "));
    }

    #[test]
    fn the_palette_puts_name_prefixes_first_and_honours_the_limit() {
        let e = entries(&["fire/fire-ring", "ice/ring-of-ice", "arcane/frost-ring", "fire/torch"]);
        let r = rank(&e, "ring", 10);
        assert_eq!(r.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["ice/ring-of-ice", "fire/fire-ring", "arcane/frost-ring"]);
        assert_eq!(rank(&e, "ring", 1).len(), 1);
        assert_eq!(rank(&e, "", 2).len(), 2);
    }
}
