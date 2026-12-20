//! The effects that use a helper, as the rows of a small tree: in each folder the subfolders first, then the effects,
//! in the order of the effects list (`scan::name_order` of the file names, so `torch-blue.rs` comes before `torch.rs`).

use crate::scan::name_order;

use std::collections::BTreeMap;

/// One row of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UserRow {
    Folder { name: String, depth: usize },
    /// `direct`: the effect names the helper itself, not through another helper.
    Effect { id: String, name: String, depth: usize, direct: bool },
}

#[derive(Default)]
struct Node {
    folders: BTreeMap<String, Node>,
    effects: BTreeMap<String, (String, bool)>,
}

/// The rows for effect ids (`weapons/guns/smg`) with whether each is a direct user.
pub fn rows(users: &[(String, bool)]) -> Vec<UserRow> {
    let mut root = Node::default();
    for (id, direct) in users {
        let mut node = &mut root;
        let mut parts = id.split('/').peekable();
        while let Some(p) = parts.next() {
            if parts.peek().is_some() {
                node = node.folders.entry(p.to_string()).or_default();
            } else {
                node.effects.insert(p.to_string(), (id.clone(), *direct));
            }
        }
    }
    fn walk(n: &Node, depth: usize, out: &mut Vec<UserRow>) {
        let mut folders: Vec<_> = n.folders.iter().collect();
        folders.sort_by(|a, b| name_order(a.0, b.0));
        for (name, f) in folders {
            out.push(UserRow::Folder { name: name.clone(), depth });
            walk(f, depth + 1, out);
        }
        // effects are files: `torch.rs` sorts after `torch-blue.rs`
        let mut effects: Vec<_> = n.effects.iter().collect();
        effects.sort_by(|a, b| name_order(&format!("{}.rs", a.0), &format!("{}.rs", b.0)));
        for (name, (id, direct)) in effects {
            out.push(UserRow::Effect { id: id.clone(), name: name.clone(), depth, direct: *direct });
        }
    }
    let mut out = Vec::new();
    walk(&root, 0, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(id: &str, direct: bool) -> (String, bool) {
        (id.to_string(), direct)
    }

    #[test]
    fn effects_are_ordered_like_the_effects_list_by_file_name() {
        let got = rows(&[u("fire/torch", true), u("fire/torch-blue", true), u("fire/torch2", true)]);
        let names: Vec<&str> = got.iter().filter_map(|r| if let UserRow::Effect { name, .. } = r { Some(name.as_str()) } else { None }).collect();
        assert_eq!(names, ["torch-blue", "torch", "torch2"]);
        // the effects list sorts the same files the same way
        let root = std::env::temp_dir().join(format!("pixelfx-studio-users-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("fire")).unwrap();
        for n in ["torch", "torch-blue", "torch2"] {
            std::fs::write(root.join(format!("fire/{n}.rs")), "x").unwrap();
        }
        let listed: Vec<String> = crate::scan::scan(&root).into_iter().map(|e| e.name().to_string()).collect();
        assert_eq!(listed, names);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn folders_come_before_effects_at_every_level() {
        let got = rows(&[u("weapons/sword", true), u("weapons/guns/smg", false), u("weapons/guns/ak", true), u("weapons/mace", true), u("fire/torch", true)]);
        let shape: Vec<String> = got
            .iter()
            .map(|r| match r {
                UserRow::Folder { name, depth } => format!("{depth}:{name}/"),
                UserRow::Effect { name, depth, direct, .. } => format!("{depth}:{name}{}", if *direct { "" } else { " via" }),
            })
            .collect();
        assert_eq!(shape, ["0:fire/", "1:torch", "0:weapons/", "1:guns/", "2:ak", "2:smg via", "1:mace", "1:sword"]);
        assert!(got.iter().any(|r| matches!(r, UserRow::Effect { id, .. } if id == "weapons/guns/smg")));
    }
}
