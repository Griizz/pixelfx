//! The effect tree: the files under the effects directory, found by the CLI's rules. A folder of any depth holds
//! effects (`.rs` files not starting with `_`) and folders; each folder may hold a `_lib.rs` of helpers that the
//! effects below it use (a child folder inherits its parent's with `pub use super::super::lib_::*;`).

use std::path::{Path, PathBuf};

/// Where the effects live, relative to the repository root.
pub const FX_DIR: &str = "crates/pixelfx-effects/src/fx";

/// One effect file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectEntry {
    /// The `/`-joined path under the effects directory, without `.rs`: `fire/torch`, `weapons/guns/smg`.
    pub id: String,
    pub path: PathBuf,
    /// Every `_lib.rs` from the top folder down to the effect's own folder (those that exist), outermost first.
    pub lib_paths: Vec<PathBuf>,
    /// The file is empty or only whitespace: a placeholder the agent has not written yet. Listed and chat-able, but
    /// not an effect (the CLI leaves it out of the registry).
    pub draft: bool,
}

impl EffectEntry {
    /// The folder path: every segment of the id but the last (`weapons/guns`).
    pub fn category(&self) -> &str {
        self.id.rsplit_once('/').map_or("", |(c, _)| c)
    }
    pub fn name(&self) -> &str {
        self.id.rsplit_once('/').map_or(&self.id, |(_, n)| n)
    }
}

/// One folder of the tree and what it holds: subfolders first, then effects, names by their UTF-16 code units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// The `/`-joined path under the effects directory; empty for the effects directory itself.
    pub path: String,
    pub dir: PathBuf,
    /// The folder's own `_lib.rs`, when it has one.
    pub lib: Option<PathBuf>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Folder(Folder),
    Effect(EffectEntry),
}

impl Folder {
    /// The folder's last path segment (empty for the root).
    pub fn name(&self) -> &str {
        self.path.rsplit_once('/').map_or(&self.path, |(_, n)| n)
    }
}

/// Every folder, effect and `_lib.rs` under an effects directory. Folders that hold nothing are in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    pub root: Folder,
}

impl Tree {
    /// Every effect, depth first: a folder's subfolders before its own effects (the tree's order).
    pub fn effects(&self) -> Vec<&EffectEntry> {
        fn walk<'a>(f: &'a Folder, out: &mut Vec<&'a EffectEntry>) {
            for i in &f.items {
                match i {
                    Item::Effect(e) => out.push(e),
                    Item::Folder(s) => walk(s, out),
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &mut out);
        out
    }

    /// Every folder but the effects directory itself, depth first.
    pub fn folders(&self) -> Vec<&Folder> {
        fn walk<'a>(f: &'a Folder, out: &mut Vec<&'a Folder>) {
            for i in &f.items {
                if let Item::Folder(s) = i {
                    out.push(s);
                    walk(s, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &mut out);
        out
    }

    /// Every `_lib.rs` as (its folder's path, its file), the effects directory's first, then depth first.
    pub fn libs(&self) -> Vec<(&str, &Path)> {
        std::iter::once(&self.root).chain(self.folders()).filter_map(|f| f.lib.as_deref().map(|l| (f.path.as_str(), l))).collect()
    }
}

/// The effects directory of a repository checkout.
pub fn fx_dir(repo: &Path) -> PathBuf {
    repo.join(FX_DIR)
}

/// Whether file content is a draft's: nothing but whitespace (the CLI's `is_draft` rule).
pub fn is_draft_bytes(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|t| t.trim().is_empty())
}

/// An ASCII byte that `str::trim` strips (Unicode `White_Space`: unlike `u8::is_ascii_whitespace` it has the vertical
/// tab).
fn is_trimmed_ascii(b: u8) -> bool {
    matches!(b, b'\t' | b'\n' | 0x0B | 0x0C | b'\r' | b' ')
}

/// An effect file with no content but whitespace, of any size. It is read in chunks and the first byte that is not
/// ASCII whitespace ends the read (a non-ASCII one decides by the whole file, as Unicode whitespace is a draft too).
fn is_draft(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let mut buf = [0u8; 8192];
    loop {
        match f.read(&mut buf) {
            Ok(0) => return true,
            Ok(n) => match buf[..n].iter().find(|b| !is_trimmed_ascii(**b)) {
                None => {}
                Some(b) if b.is_ascii() => return false,
                Some(_) => return std::fs::read(path).is_ok_and(|b| is_draft_bytes(&b)),
            },
            Err(_) => return false,
        }
    }
}

/// The order of names in the tree: by their UTF-16 code units (the CLI's `all_ids_in`). It compares file names, so an
/// effect `torch` is `torch.rs` here.
pub fn name_order(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Directory entry names in `name_order`.
fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map_or_else(|_| Vec::new(), |rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
    v.sort_by(|a, b| name_order(a, b));
    v
}

/// The module name of a folder or file name: every character outside `[A-Za-z0-9_]` becomes `_`, and `_` goes in
/// front of a digit (the CLI's `index::ident` without its raw-identifier prefix for keywords).
pub fn module_name(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, '_');
    }
    s
}

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do",
    "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen",
];

/// `module_name` as the registry declares it: a keyword is a raw identifier (the CLI's `index::ident`).
pub fn module_ident(name: &str) -> String {
    let s = module_name(name);
    if KEYWORDS.contains(&s.as_str()) {
        format!("r#{s}")
    } else {
        s
    }
}

/// The tree under `fx_dir` (empty when it is not a directory).
pub fn tree(fx_dir: &Path) -> Tree {
    fn read(dir: &Path, path: &str, libs: &[PathBuf]) -> Folder {
        let lib = Some(dir.join("_lib.rs")).filter(|l| l.is_file());
        let mut chain = libs.to_vec();
        chain.extend(lib.clone());
        let (mut folders, mut effects) = (Vec::new(), Vec::new());
        for n in names(dir) {
            if n.starts_with('_') {
                continue;
            }
            let p = dir.join(&n);
            let child = if path.is_empty() { n.clone() } else { format!("{path}/{n}") };
            // a symlink to a folder is not followed: it could lead back to a parent
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_dir()) {
                folders.push(Item::Folder(read(&p, &child, &chain)));
            } else if let Some(stem) = n.strip_suffix(".rs").filter(|_| !path.is_empty() && std::fs::metadata(&p).is_ok_and(|m| m.is_file())) {
                // a file directly in the effects directory (the registry, `categories.rs`) is not an effect, nor is
                // anything but a regular file (or a link to one): reading a named pipe would block
                let draft = is_draft(&p);
                effects.push(Item::Effect(EffectEntry { id: format!("{path}/{stem}"), path: p, lib_paths: chain.clone(), draft }));
            }
        }
        // the tree's order: subfolders, then the folder's `_lib.rs` (not an item), then effects
        let mut items = folders;
        items.extend(effects);
        Folder { path: path.to_string(), dir: dir.to_path_buf(), lib, items }
    }
    Tree { root: read(fx_dir, "", &[]) }
}

/// Every effect under `fx_dir`, in the tree's order (subfolders first). Drafts are in it, marked.
pub fn scan(fx_dir: &Path) -> Vec<EffectEntry> {
    tree(fx_dir).effects().into_iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pixelfx-studio-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn touch(root: &Path, files: &[&str]) {
        for f in files {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "").unwrap();
        }
    }

    #[test]
    fn a_symlink_back_to_a_parent_is_not_followed() {
        let root = tmp("scan-symlink");
        touch(&root, &["fire/a.rs"]);
        std::os::unix::fs::symlink(&root, root.join("fire/loop")).unwrap();
        let ids: Vec<String> = scan(&root).into_iter().map(|e| e.id).collect();
        assert_eq!(ids, ["fire/a"]);
    }

    #[test]
    fn a_named_pipe_with_an_rs_name_is_not_an_effect_and_does_not_block_the_scan() {
        let root = tmp("scan-fifo");
        touch(&root, &["fire/a.rs"]);
        let made = std::process::Command::new("mkfifo").arg(root.join("fire/pipe.rs")).status().is_ok_and(|s| s.success());
        if !made {
            eprintln!("SKIPPED: mkfifo is unavailable");
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let dir = root.clone();
        std::thread::spawn(move || {
            let _ = tx.send(scan(&dir).into_iter().map(|e| e.id).collect::<Vec<_>>());
        });
        let ids = rx.recv_timeout(std::time::Duration::from_secs(10)).expect("the scan blocked on the pipe");
        assert_eq!(ids, ["fire/a"]);
    }

    #[test]
    fn a_file_of_only_a_vertical_tab_is_a_draft_like_str_trim_says() {
        let root = tmp("scan-vt");
        std::fs::create_dir_all(root.join("fire")).unwrap();
        std::fs::write(root.join("fire/vt.rs"), "\u{0B}").unwrap();
        std::fs::write(root.join("fire/vt-then-code.rs"), "\u{0B}\n x").unwrap();
        std::fs::write(root.join("fire/nbsp.rs"), "\u{0B}\u{A0}\u{2003}").unwrap();
        let got: Vec<(String, bool)> = scan(&root).into_iter().map(|e| (e.id, e.draft)).collect();
        assert_eq!(got, [("fire/nbsp".into(), true), ("fire/vt-then-code".into(), false), ("fire/vt".into(), true)]);
        assert!(is_draft_bytes(b"\x0b") && !is_draft_bytes(b"\x0bx"));
    }

    #[test]
    fn a_large_whitespace_file_is_a_draft() {
        let root = tmp("scan-bigdraft");
        touch(&root, &["fire/a.rs"]);
        std::fs::write(root.join("fire/big.rs"), " \n".repeat(2560)).unwrap();
        std::fs::write(root.join("fire/code.rs"), format!("{}x", " ".repeat(10_000))).unwrap();
        let drafts: Vec<(String, bool)> = scan(&root).into_iter().map(|e| (e.id, e.draft)).collect();
        assert_eq!(drafts, [("fire/a".into(), true), ("fire/big".into(), true), ("fire/code".into(), false)]);
    }

    #[test]
    fn only_effect_files_in_folders() {
        let root = tmp("scan");
        touch(&root, &["fire/torch.rs", "fire/_lib.rs", "fire/_helper.rs", "fire/notes.txt", "fire/a-b.rs", "_private/x.rs", "ice/shard.rs", "index.rs"]);
        let got = scan(&root);
        let ids: Vec<&str> = got.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["fire/a-b", "fire/torch", "ice/shard"]);
        assert_eq!(got[0].lib_paths, [root.join("fire/_lib.rs")]);
        assert!(got[2].lib_paths.is_empty());
        assert_eq!((got[1].category(), got[1].name()), ("fire", "torch"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn folders_nest_to_any_depth_and_each_effect_knows_the_libs_above_it() {
        let root = tmp("scan-nested");
        touch(&root, &["_lib.rs", "weapons/_lib.rs", "weapons/guns/_lib.rs", "weapons/guns/smg.rs", "weapons/sword.rs", "weapons/guns/_hidden/x.rs", "weapons/knives/dagger.rs", "fire/torch.rs", "loose.rs"]);
        std::fs::create_dir_all(root.join("empty/deeper")).unwrap();
        let got = scan(&root);
        let ids: Vec<&str> = got.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["fire/torch", "weapons/guns/smg", "weapons/knives/dagger", "weapons/sword"], "depth first by name; `loose.rs` is not an effect");
        let libs = |id: &str| got.iter().find(|e| e.id == id).unwrap().lib_paths.iter().map(|p| p.strip_prefix(&root).unwrap().display().to_string()).collect::<Vec<_>>();
        assert_eq!(libs("weapons/guns/smg"), ["_lib.rs", "weapons/_lib.rs", "weapons/guns/_lib.rs"]);
        assert_eq!(libs("weapons/knives/dagger"), ["_lib.rs", "weapons/_lib.rs"]);
        assert_eq!(libs("fire/torch"), ["_lib.rs"]);
        let smg = &got[1];
        assert_eq!((smg.category(), smg.name()), ("weapons/guns", "smg"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_empty_or_blank_effect_file_is_a_draft_and_a_folders_subfolders_come_before_its_effects() {
        let root = tmp("scan-draft");
        touch(&root, &["fire/empty.rs"]);
        for (f, text) in [("fire/blank.rs", " \n\t\n"), ("fire/torch.rs", "pub static EFFECT: u8 = 0;\n"), ("fire/sub/deep.rs", "x")] {
            std::fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            std::fs::write(root.join(f), text).unwrap();
        }
        let got = scan(&root);
        assert_eq!(got.iter().map(|e| (e.id.as_str(), e.draft)).collect::<Vec<_>>(), [("fire/sub/deep", false), ("fire/blank", true), ("fire/empty", true), ("fire/torch", false)]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_tree_lists_empty_folders_and_every_lib() {
        let root = tmp("scan-tree");
        touch(&root, &["weapons/_lib.rs", "weapons/guns/smg.rs", "weapons/guns/_lib.rs"]);
        std::fs::create_dir_all(root.join("empty")).unwrap();
        let t = tree(&root);
        assert_eq!(t.folders().iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["empty", "weapons", "weapons/guns"]);
        assert_eq!(t.folders()[0].items, []);
        assert_eq!(t.libs().iter().map(|(f, _)| *f).collect::<Vec<_>>(), ["weapons", "weapons/guns"]);
        assert_eq!(t.effects().len(), 1);
        assert_eq!(t.folders()[2].name(), "guns");
        assert_eq!(tree(&root.join("nope")).effects().len(), 0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn module_names_follow_the_registry() {
        assert_eq!((module_name("frost-ring").as_str(), module_name("3d").as_str()), ("frost_ring", "_3d"));
        assert_eq!((module_ident("type"), module_ident("fire")), ("r#type".to_string(), "fire".to_string()));
    }

    #[test]
    fn ids_equal_the_registry() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ids: Vec<String> = scan(&fx_dir(&repo)).into_iter().map(|e| e.id).collect();
        let reg: Vec<String> = pixelfx_effects::fx::all().iter().map(|(id, _)| id.to_string()).collect();
        assert_eq!(ids, reg);
    }
}
