//! The effects that use a helper, as the rows of a small tree: in each folder the subfolders first, then the effects,
//! names in byte order (the order of the effects list).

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
        for (name, f) in &n.folders {
            out.push(UserRow::Folder { name: name.clone(), depth });
            walk(f, depth + 1, out);
        }
        for (name, (id, direct)) in &n.effects {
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
