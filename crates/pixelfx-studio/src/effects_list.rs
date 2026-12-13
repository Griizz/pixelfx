//! The effects list without a window: which categories are folded, the rows the list shows for a search, and the
//! chat symbol of each row. The panel only draws [`Row`]s and forwards clicks.

use crate::catalog::Group;
use crate::sessions::{aggregate, Symbol};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// What is stored of the list: the folded categories (with the layout, under `target/studio`).
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    version: u32,
    collapsed: BTreeSet<String>,
}

/// Which categories are folded.
#[derive(Default, Debug, PartialEq)]
pub struct Folds {
    collapsed: BTreeSet<String>,
}

pub fn path(repo: &Path) -> PathBuf {
    crate::preview::studio_dir(repo).join("effects-list.json")
}

impl Folds {
    /// The folds saved for the repository; none when there are none or the file cannot be read.
    pub fn load(repo: &Path) -> Folds {
        let saved: Option<Saved> = crate::layout_file::load(&path(repo));
        Folds { collapsed: saved.filter(|s| s.version == 1).map(|s| s.collapsed).unwrap_or_default() }
    }

    pub fn save(&self, repo: &Path) -> std::io::Result<()> {
        crate::layout_file::save(&path(repo), &Saved { version: 1, collapsed: self.collapsed.clone() })
    }

    pub fn is_collapsed(&self, category: &str) -> bool {
        self.collapsed.contains(category)
    }

    pub fn toggle(&mut self, category: &str) {
        if !self.collapsed.remove(category) {
            self.collapsed.insert(category.to_string());
        }
    }

    /// Folds or unfolds; true when that changed anything.
    pub fn set(&mut self, category: &str, collapsed: bool) -> bool {
        if collapsed {
            self.collapsed.insert(category.to_string())
        } else {
            self.collapsed.remove(category)
        }
    }

    /// The category of effect `id` unfolds (an effect opened from elsewhere is shown). True when it was folded.
    pub fn reveal(&mut self, id: &str) -> bool {
        let category = id.split_once('/').map_or("", |(c, _)| c);
        self.collapsed.remove(category)
    }

    pub fn collapsed(&self) -> impl Iterator<Item = &str> {
        self.collapsed.iter().map(String::as_str)
    }
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Header {
        category: String,
        /// How many effects the category lists (those the search matches).
        count: usize,
        collapsed: bool,
        /// What a folded header shows of the chats below it; `None` while it is unfolded.
        symbol: Symbol,
    },
    Effect {
        id: String,
        name: String,
        symbol: Symbol,
        open: bool,
    },
}

/// The rows to show: a header for each category, and under an unfolded one its effects. A search shows every match
/// whether its category is folded or not. `symbols` is what the chats show by effect id (a missing one has none).
pub fn rows(groups: &[Group], folds: &Folds, searching: bool, open: Option<&str>, symbols: &HashMap<String, Symbol>) -> Vec<Row> {
    let symbol = |id: &str| symbols.get(id).copied().unwrap_or(Symbol::None);
    let mut out = Vec::new();
    for g in groups {
        let collapsed = !searching && folds.is_collapsed(g.category);
        let below = if collapsed { aggregate(g.entries.iter().map(|e| symbol(&e.id))) } else { Symbol::None };
        out.push(Row::Header { category: g.category.to_string(), count: g.entries.len(), collapsed, symbol: below });
        if !collapsed {
            out.extend(g.entries.iter().map(|e| Row::Effect { id: e.id.clone(), name: e.name().to_string(), symbol: symbol(&e.id), open: open == Some(e.id.as_str()) }));
        }
    }
    out
}

/// Where the open effect is in `rows`, to scroll it into view.
pub fn open_index(rows: &[Row]) -> Option<usize> {
    rows.iter().position(|r| matches!(r, Row::Effect { open: true, .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::group;
    use crate::scan::EffectEntry;
    use crate::testutil::Tmp;

    fn entries(ids: &[&str]) -> Vec<EffectEntry> {
        ids.iter().map(|id| EffectEntry { id: (*id).to_string(), path: PathBuf::new(), lib_path: None }).collect()
    }

    fn ids(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|r| match r {
                Row::Header { category, count, collapsed, .. } => format!("# {category} ({count}){}", if *collapsed { " folded" } else { "" }),
                Row::Effect { id, .. } => id.clone(),
            })
            .collect()
    }

    const LIST: [&str; 5] = ["explosions/big", "explosions/small", "fire/torch", "fire/ember", "ice/lance"];

    #[test]
    fn a_folded_category_hides_its_effects_and_keeps_its_count() {
        let e = entries(&LIST);
        let mut folds = Folds::default();
        let none = HashMap::new();
        assert_eq!(ids(&rows(&group(&e, ""), &folds, false, None, &none)).len(), 3 + 5);
        folds.toggle("explosions");
        let r = rows(&group(&e, ""), &folds, false, None, &none);
        assert_eq!(ids(&r), ["# explosions (2) folded", "# fire (2)", "fire/torch", "fire/ember", "# ice (1)", "ice/lance"]);
        folds.toggle("explosions");
        assert_eq!(ids(&rows(&group(&e, ""), &folds, false, None, &none)).len(), 8);
    }

    #[test]
    fn a_search_shows_its_matches_whether_their_category_is_folded_or_not() {
        let e = entries(&LIST);
        let mut folds = Folds::default();
        folds.toggle("explosions");
        folds.toggle("fire");
        let r = rows(&group(&e, "big"), &folds, true, None, &HashMap::new());
        assert_eq!(ids(&r), ["# explosions (1)", "explosions/big"], "folded or not, the match is there");
        // the folds themselves are not touched by the search
        assert!(folds.is_collapsed("explosions") && folds.is_collapsed("fire"));
        assert_eq!(ids(&rows(&group(&e, ""), &folds, false, None, &HashMap::new())).len(), 2 + 1 + 1);
    }

    #[test]
    fn opening_an_effect_from_elsewhere_unfolds_its_category_and_it_is_found_in_the_rows() {
        let e = entries(&LIST);
        let mut folds = Folds::default();
        folds.toggle("fire");
        let before = rows(&group(&e, ""), &folds, false, Some("fire/ember"), &HashMap::new());
        assert_eq!(open_index(&before), None, "folded away: nothing to scroll to yet");
        assert!(folds.reveal("fire/ember"));
        assert!(!folds.reveal("fire/ember"), "already unfolded");
        let after = rows(&group(&e, ""), &folds, false, Some("fire/ember"), &HashMap::new());
        assert_eq!(open_index(&after).map(|i| ids(&after)[i].clone()), Some("fire/ember".to_string()));
    }

    #[test]
    fn rows_carry_the_chat_symbols_and_a_folded_header_the_strongest_one_below_it() {
        let e = entries(&LIST);
        let mut folds = Folds::default();
        let symbols: HashMap<String, Symbol> = [("fire/torch", Symbol::Stored), ("fire/ember", Symbol::Unseen), ("ice/lance", Symbol::Running)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let sym = |r: &Row| match r {
            Row::Header { symbol, .. } | Row::Effect { symbol, .. } => *symbol,
        };
        let r = rows(&group(&e, ""), &folds, false, None, &symbols);
        assert_eq!(r.iter().map(sym).collect::<Vec<_>>(), [Symbol::None, Symbol::None, Symbol::None, Symbol::None, Symbol::Stored, Symbol::Unseen, Symbol::None, Symbol::Running]);
        folds.toggle("fire");
        folds.toggle("ice");
        let r = rows(&group(&e, ""), &folds, false, None, &symbols);
        let headers: Vec<Symbol> = r.iter().filter(|r| matches!(r, Row::Header { .. })).map(sym).collect();
        assert_eq!(headers, [Symbol::None, Symbol::Unseen, Symbol::Running], "a stored chat does not mark a folded header");
    }

    #[test]
    fn the_folds_are_kept_with_the_layout_and_a_bad_file_means_none() {
        let tmp = Tmp::new("folds");
        let mut f = Folds::default();
        f.toggle("fire");
        f.toggle("ice");
        f.toggle("ice");
        f.save(tmp.path()).unwrap();
        assert_eq!(path(tmp.path()), tmp.join("target/studio/effects-list.json"));
        assert_eq!(Folds::load(tmp.path()).collapsed().collect::<Vec<_>>(), ["fire"]);
        std::fs::write(path(tmp.path()), "{ nope").unwrap();
        assert_eq!(Folds::load(tmp.path()), Folds::default());
        assert_eq!(Folds::load(&tmp.join("other")), Folds::default());
    }
}
