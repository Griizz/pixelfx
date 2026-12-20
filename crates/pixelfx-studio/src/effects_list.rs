//! The effects list without a window: which folders are folded, the rows the list shows for a search, and the chat
//! symbol of each row. The panel only draws [`Row`]s and forwards clicks.

use crate::catalog::matches;
use crate::scan::{Folder, Item, Tree};
use crate::sessions::{aggregate, Symbol};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// What is stored of the list: the folded folders (with the layout, under `target/studio`).
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    version: u32,
    collapsed: BTreeSet<String>,
}

/// Which folders are folded, by folder path (`weapons/guns`).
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

    pub fn is_collapsed(&self, folder: &str) -> bool {
        self.collapsed.contains(folder)
    }

    pub fn toggle(&mut self, folder: &str) {
        if !self.collapsed.remove(folder) {
            self.collapsed.insert(folder.to_string());
        }
    }

    /// Folds or unfolds; true when that changed anything.
    pub fn set(&mut self, folder: &str, collapsed: bool) -> bool {
        if collapsed {
            self.collapsed.insert(folder.to_string())
        } else {
            self.collapsed.remove(folder)
        }
    }

    /// Every folder above `id` unfolds (an effect, or a `_lib` of a folder, opened from elsewhere is shown). `id` is
    /// a path of `/`-joined segments whose last one is not a folder. True when any of them was folded.
    pub fn reveal(&mut self, id: &str) -> bool {
        let mut any = false;
        let mut end = 0;
        while let Some(i) = id[end..].find('/') {
            end += i;
            any |= self.collapsed.remove(&id[..end]);
            end += 1;
        }
        any
    }

    pub fn collapsed(&self) -> impl Iterator<Item = &str> {
        self.collapsed.iter().map(String::as_str)
    }
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Folder {
        /// The folder's path: `weapons/guns`.
        path: String,
        name: String,
        /// 0 for a folder at the top.
        depth: usize,
        /// How many effects the folder lists below it, folders inside included (those the search matches).
        count: usize,
        collapsed: bool,
        /// What a folded folder shows of the chats below it; `None` while it is unfolded.
        symbol: Symbol,
    },
    /// A folder's `_lib.rs`.
    Helper {
        path: PathBuf,
        depth: usize,
        /// The helpers of this file the open effect uses (empty when it uses none, or none is open).
        used_by_open: Vec<String>,
    },
    Effect {
        id: String,
        name: String,
        depth: usize,
        symbol: Symbol,
        open: bool,
        /// The file is empty: the agent has not written the effect yet.
        draft: bool,
    },
}

/// What the rows are made from: the folds, the search, the open effect and what the chats show.
pub struct View<'a> {
    pub folds: &'a Folds,
    pub query: &'a str,
    pub open: Option<&'a str>,
    /// The helpers the open effect uses, by `_lib.rs` file (`HelperMap::used_by`).
    pub used_by_open: &'a [(PathBuf, Vec<String>)],
    /// What the chats show, by effect id (a missing one has none).
    pub symbols: &'a HashMap<String, Symbol>,
}

/// The rows to show: a row for each folder, and under an unfolded one its folders, its `_lib.rs` and its effects, in
/// that order. A search shows the matching effects with the folders above them, unfolded, and no helpers.
pub fn rows(tree: &Tree, v: &View) -> Vec<Row> {
    let searching = !v.query.trim().is_empty();
    let mut out = Vec::new();
    walk(&tree.root, 0, searching, true, v, &mut out);
    out
}

/// Pushes the rows of `f`'s contents when `emit`, and returns how many effects the search matches below `f` and the
/// strongest chat symbol among them: one traversal, each subtree counted once.
fn walk(f: &Folder, depth: usize, searching: bool, emit: bool, v: &View, out: &mut Vec<Row>) -> (usize, Symbol) {
    let (mut total, mut strongest) = (0, Symbol::None);
    // the tree's order: subfolders, then the folder's `_lib.rs`, then its effects
    for i in &f.items {
        let Item::Folder(s) = i else { continue };
        let collapsed = !searching && v.folds.is_collapsed(&s.path);
        let at = out.len();
        if emit {
            // the counts are known after the subtree: a placeholder row is filled in below
            out.push(Row::Folder { path: s.path.clone(), name: s.name().to_string(), depth, count: 0, collapsed, symbol: Symbol::None });
        }
        let (count, symbol) = walk(s, depth + 1, searching, emit && !collapsed, v, out);
        total += count;
        strongest = aggregate([strongest, symbol]);
        if emit {
            if searching && count == 0 {
                out.truncate(at);
            } else if let Row::Folder { count: c, symbol: sy, .. } = &mut out[at] {
                *c = count;
                *sy = if collapsed { symbol } else { Symbol::None };
            }
        }
    }
    if emit && !searching {
        if let Some(lib) = &f.lib {
            let used = v.used_by_open.iter().find(|(p, _)| p == lib).map(|(_, names)| names.clone()).unwrap_or_default();
            out.push(Row::Helper { path: lib.clone(), depth, used_by_open: used });
        }
    }
    for i in &f.items {
        let Item::Effect(e) = i else { continue };
        if matches(&e.id, v.query) {
            total += 1;
            strongest = aggregate([strongest, v.symbols.get(&e.id).copied().unwrap_or(Symbol::None)]);
        }
        if emit && matches(&e.id, v.query) {
            out.push(Row::Effect {
                id: e.id.clone(),
                name: e.name().to_string(),
                depth,
                symbol: v.symbols.get(&e.id).copied().unwrap_or(Symbol::None),
                open: v.open == Some(e.id.as_str()),
                draft: e.draft,
            });
        }
    }
    (total, strongest)
}

/// Where the open effect is in `rows`, to scroll it into view.
pub fn open_index(rows: &[Row]) -> Option<usize> {
    rows.iter().position(|r| matches!(r, Row::Effect { open: true, .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{tree, EffectEntry};
    use crate::testutil::Tmp;

    fn fx(tmp: &Tmp, files: &[&str]) -> Tree {
        for f in files {
            tmp.put(&format!("fx/{f}"), "");
        }
        tree(&tmp.join("fx"))
    }

    fn view<'a>(folds: &'a Folds, query: &'a str, open: Option<&'a str>, used: &'a [(PathBuf, Vec<String>)], symbols: &'a HashMap<String, Symbol>) -> View<'a> {
        View { folds, query, open, used_by_open: used, symbols }
    }

    fn ids(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|r| match r {
                Row::Folder { path, depth, count, collapsed, .. } => format!("{}# {path} ({count}){}", " ".repeat(*depth), if *collapsed { " folded" } else { "" }),
                Row::Helper { path, depth, used_by_open } => format!("{}_lib {}{}", " ".repeat(*depth), path.parent().unwrap().file_name().unwrap().to_string_lossy(), if used_by_open.is_empty() { String::new() } else { format!(" uses {}", used_by_open.join(",")) }),
                Row::Effect { id, depth, .. } => format!("{}{id}", " ".repeat(*depth)),
            })
            .collect()
    }

    const LIST: [&str; 8] = ["explosions/big.rs", "explosions/small.rs", "fire/torch.rs", "fire/ember.rs", "weapons/_lib.rs", "weapons/guns/_lib.rs", "weapons/guns/smg.rs", "weapons/sword.rs"];

    #[test]
    fn folders_nest_with_their_lib_first_and_fold_with_the_effects_below_them() {
        let tmp = Tmp::new("rows-nest");
        std::fs::create_dir_all(tmp.join("fx/empty")).unwrap();
        let t = fx(&tmp, &LIST);
        let mut folds = Folds::default();
        let (none, used) = (HashMap::new(), []);
        let r = rows(&t, &view(&folds, "", None, &used, &none));
        assert_eq!(
            ids(&r),
            ["# empty (0)", "# explosions (2)", " explosions/big", " explosions/small", "# fire (2)", " fire/ember", " fire/torch", "# weapons (2)", " # weapons/guns (1)", "  _lib guns", "  weapons/guns/smg", " _lib weapons", " weapons/sword"]
        );
        // folding a folder hides everything below it, nested folders included, and keeps the count
        folds.toggle("weapons");
        let r = rows(&t, &view(&folds, "", None, &used, &none));
        assert_eq!(ids(&r).last().unwrap(), "# weapons (2) folded");
        assert_eq!(r.len(), 8);
        // a nested fold alone keeps its parent open
        folds.toggle("weapons");
        folds.toggle("weapons/guns");
        let r = rows(&t, &view(&folds, "", None, &used, &none));
        assert_eq!(&ids(&r)[7..], ["# weapons (2)", " # weapons/guns (1) folded", " _lib weapons", " weapons/sword"]);
    }

    #[test]
    fn a_search_shows_its_matches_with_their_folders_whether_folded_or_not_and_no_helpers() {
        let tmp = Tmp::new("rows-search");
        let t = fx(&tmp, &LIST);
        let mut folds = Folds::default();
        folds.toggle("weapons");
        folds.toggle("weapons/guns");
        let (none, used) = (HashMap::new(), []);
        let r = rows(&t, &view(&folds, "smg", None, &used, &none));
        assert_eq!(ids(&r), ["# weapons (1)", " # weapons/guns (1)", "  weapons/guns/smg"], "folded or not, the match is there, with its folder chain");
        assert!(folds.is_collapsed("weapons") && folds.is_collapsed("weapons/guns"), "the search leaves the folds alone");
        assert_eq!(ids(&rows(&t, &view(&folds, "weapons", None, &used, &none))), ["# weapons (2)", " # weapons/guns (1)", "  weapons/guns/smg", " weapons/sword"]);
        assert!(rows(&t, &view(&folds, "zzz", None, &used, &none)).is_empty());
    }

    #[test]
    fn opening_an_effect_from_elsewhere_unfolds_every_folder_above_it_and_it_is_found_in_the_rows() {
        let tmp = Tmp::new("rows-reveal");
        let t = fx(&tmp, &LIST);
        let mut folds = Folds::default();
        folds.toggle("weapons");
        folds.toggle("weapons/guns");
        let (none, used) = (HashMap::new(), []);
        let before = rows(&t, &view(&folds, "", Some("weapons/guns/smg"), &used, &none));
        assert_eq!(open_index(&before), None, "folded away: nothing to scroll to yet");
        assert!(folds.reveal("weapons/guns/smg"));
        assert!(!folds.reveal("weapons/guns/smg"), "already unfolded");
        let after = rows(&t, &view(&folds, "", Some("weapons/guns/smg"), &used, &none));
        assert_eq!(open_index(&after).map(|i| ids(&after)[i].clone()), Some("  weapons/guns/smg".to_string()));
        // the `_lib` row of a folder sits inside it: revealing it unfolds that folder too
        folds.toggle("weapons/guns");
        assert!(folds.reveal("weapons/guns/_lib") && !folds.is_collapsed("weapons/guns"));
    }

    #[test]
    fn a_draft_is_listed_as_an_effect_row_marked_as_one() {
        let tmp = Tmp::new("rows-draft");
        tmp.put("fx/fire/torch.rs", "pub static EFFECT: u8 = 0;\n");
        tmp.put("fx/fire/new.rs", "\n");
        let t = tree(&tmp.join("fx"));
        let r = rows(&t, &view(&Folds::default(), "", None, &[], &HashMap::new()));
        let drafts: Vec<(&str, bool)> = r.iter().filter_map(|r| if let Row::Effect { id, draft, .. } = r { Some((id.as_str(), *draft)) } else { None }).collect();
        assert_eq!(drafts, [("fire/new", true), ("fire/torch", false)]);
    }

    #[test]
    fn a_lib_row_names_the_helpers_the_open_effect_uses() {
        let tmp = Tmp::new("rows-used");
        let t = fx(&tmp, &LIST);
        let used = [(tmp.join("fx/weapons/_lib.rs"), vec!["base".to_string(), "spark".to_string()])];
        let r = rows(&t, &view(&Folds::default(), "", Some("weapons/guns/smg"), &used, &HashMap::new()));
        let lib: Vec<&Row> = r.iter().filter(|r| matches!(r, Row::Helper { .. })).collect();
        assert_eq!(lib.len(), 2);
        // the nested folder's `_lib` comes first: subfolders precede their parent's `_lib`
        assert!(matches!(lib[0], Row::Helper { used_by_open, .. } if used_by_open.is_empty()));
        assert!(matches!(lib[1], Row::Helper { used_by_open, .. } if used_by_open == &["base", "spark"]));
    }

    #[test]
    fn rows_carry_the_chat_symbols_and_a_folded_folder_the_strongest_one_below_it() {
        let tmp = Tmp::new("rows-sym");
        let t = fx(&tmp, &LIST);
        let mut folds = Folds::default();
        let symbols: HashMap<String, Symbol> = [("fire/torch", Symbol::Stored), ("fire/ember", Symbol::Unseen), ("weapons/guns/smg", Symbol::Running)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let used = [];
        let folder_symbols = |folds: &Folds| -> Vec<(String, Symbol)> {
            rows(&t, &view(folds, "", None, &used, &symbols)).into_iter().filter_map(|r| if let Row::Folder { path, symbol, .. } = r { Some((path, symbol)) } else { None }).collect()
        };
        assert!(folder_symbols(&folds).iter().all(|(_, s)| *s == Symbol::None), "an open folder shows nothing of its own");
        folds.toggle("fire");
        folds.toggle("weapons");
        let s = folder_symbols(&folds);
        assert_eq!(s.iter().find(|(p, _)| p == "fire").unwrap().1, Symbol::Unseen, "a stored chat does not outweigh an unseen one");
        assert_eq!(s.iter().find(|(p, _)| p == "weapons").unwrap().1, Symbol::Running, "a folded folder counts what a nested folder holds");
        let effect = rows(&t, &view(&Folds::default(), "", None, &used, &symbols)).into_iter().find_map(|r| match r {
            Row::Effect { id, symbol, .. } if id == "fire/torch" => Some(symbol),
            _ => None,
        });
        assert_eq!(effect, Some(Symbol::Stored));
    }

    #[test]
    fn the_folds_are_kept_with_the_layout_and_a_bad_file_means_none() {
        let tmp = Tmp::new("folds");
        let mut f = Folds::default();
        f.toggle("fire");
        f.toggle("ice");
        f.toggle("ice");
        f.toggle("weapons/guns");
        f.save(tmp.path()).unwrap();
        assert_eq!(path(tmp.path()), tmp.join("target/studio/effects-list.json"));
        assert_eq!(Folds::load(tmp.path()).collapsed().collect::<Vec<_>>(), ["fire", "weapons/guns"]);
        std::fs::write(path(tmp.path()), "{ nope").unwrap();
        assert_eq!(Folds::load(tmp.path()), Folds::default());
        assert_eq!(Folds::load(&tmp.join("other")), Folds::default());
    }

    #[allow(dead_code)]
    fn _entry(_: EffectEntry) {}
}
