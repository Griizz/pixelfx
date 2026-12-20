//! The helper map: which helpers each `_lib.rs` defines and which effects use them.
//!
//! A folder's `_lib.rs` holds the code its effects share; a child folder's `_lib.rs` inherits its parent's with
//! `pub use super::super::lib_::*;`. The map is read from the sources alone, without compiling anything: it is
//! **syntactic**. Names are matched as written (`super::lib_::x`, `super::super::lib_::x`, `lib_::x` after
//! `use super::lib_;`, `crate::fx::<folder>::lib_::x`, `$crate::fx::<folder>::lib_::x`, `use …::lib_::{x, *}`), a glob
//! import counts every identifier of the file that names a helper (a local item of the same name shadows it; a local
//! variable of that name is a false positive), `x!` calls find macros in the libs above the file, and a re-export is
//! followed to the `_lib.rs` that defines the name. References that cannot be resolved this way are ignored. A helper
//! that uses another helper makes the effects of the first users of the second too (`direct` tells which).

use crate::scan::{module_name, Tree};
use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use syn::spanned::Spanned;
use syn::{Item, Type, Visibility};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperKind {
    Fn,
    Const,
    Static,
    Struct,
    Enum,
    Type,
    Trait,
    Macro,
}

impl HelperKind {
    pub fn label(self) -> &'static str {
        match self {
            HelperKind::Fn => "fn",
            HelperKind::Const => "const",
            HelperKind::Static => "static",
            HelperKind::Struct => "struct",
            HelperKind::Enum => "enum",
            HelperKind::Type => "type",
            HelperKind::Trait => "trait",
            HelperKind::Macro => "macro",
        }
    }
}

impl std::fmt::Display for HelperKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// One item a `_lib.rs` defines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Helper {
    pub name: String,
    pub kind: HelperKind,
    /// 1-based line of the item in its file.
    pub line: usize,
    /// Its `///` (or `#[doc]`) text, lines joined with `\n` and trimmed; `None` when it has none.
    pub doc: Option<String>,
    /// The effects that use it, by id; `true` when the effect names it itself, `false` when only through another helper.
    pub users: Vec<(String, bool)>,
}

/// A helper by the folder of its `_lib.rs` (`""` for the effects directory's own) and its name.
type Node = (String, String);

// ---------------------------------------------------------------------------------------------------------
// Tokens

#[derive(Debug)]
enum T {
    Id(String),
    Colon2,
    Colon,
    Dollar,
    Star,
    Comma,
    Bang,
    Dot,
    Group(Delimiter, Vec<T>),
    Other,
}

fn lex(ts: TokenStream) -> Vec<T> {
    let mut out = Vec::new();
    let mut it = ts.into_iter().peekable();
    while let Some(tt) = it.next() {
        out.push(match tt {
            TokenTree::Ident(i) => T::Id(i.to_string().trim_start_matches("r#").to_string()),
            TokenTree::Group(g) => T::Group(g.delimiter(), lex(g.stream())),
            TokenTree::Literal(_) => T::Other,
            TokenTree::Punct(p) => match p.as_char() {
                ':' if p.spacing() == Spacing::Joint && matches!(it.peek(), Some(TokenTree::Punct(q)) if q.as_char() == ':') => {
                    it.next();
                    T::Colon2
                }
                ':' => T::Colon,
                '$' => T::Dollar,
                '*' => T::Star,
                ',' => T::Comma,
                '!' => T::Bang,
                '.' => T::Dot,
                _ => T::Other,
            },
        });
    }
    out
}

/// A path as written, expanded out of `{…}` groups: `use super::lib_::{x, y as z}` is two of them.
#[derive(Debug)]
struct PathUse {
    segs: Vec<String>,
    glob: bool,
    alias: Option<String>,
}

/// Parse the path (or use tree) starting at `ts[i]`, with `prefix` in front of it; returns where it ended.
/// `as` renames only inside a `use` tree (`in_use`); elsewhere it is a cast.
fn parse_path(ts: &[T], i: usize, prefix: &[String], out: &mut Vec<PathUse>, in_use: bool) -> usize {
    let mut j = i;
    if matches!(ts.get(j), Some(T::Dollar)) {
        j += 1;
    }
    // `use {a::b, c}`: a group in front of everything takes the prefix there is
    if let (true, Some(T::Group(Delimiter::Brace, kids))) = (in_use, ts.get(j)) {
        for e in kids.split(|t| matches!(t, T::Comma)) {
            parse_path(e, 0, prefix, out, in_use);
        }
        return j + 1;
    }
    let mut segs = prefix.to_vec();
    let mut any = false;
    loop {
        match ts.get(j) {
            Some(T::Id(n)) => {
                segs.push(n.clone());
                any = true;
                j += 1;
            }
            Some(T::Star) if segs.len() > prefix.len() || !prefix.is_empty() => {
                out.push(PathUse { segs, glob: true, alias: None });
                return j + 1;
            }
            _ => break,
        }
        if matches!(ts.get(j), Some(T::Colon2)) {
            match ts.get(j + 1) {
                Some(T::Group(Delimiter::Brace, kids)) => {
                    for e in kids.split(|t| matches!(t, T::Comma)) {
                        parse_path(e, 0, &segs, out, in_use);
                    }
                    return j + 2;
                }
                Some(T::Star) => {
                    out.push(PathUse { segs, glob: true, alias: None });
                    return j + 2;
                }
                Some(T::Id(_)) => {
                    j += 1;
                    continue;
                }
                _ => {}
            }
        }
        break;
    }
    if !any {
        return j.max(i + 1).min(ts.len().max(i + 1));
    }
    let mut alias = None;
    if let (true, Some(T::Id(a)), Some(T::Id(n))) = (in_use, ts.get(j), ts.get(j + 1)) {
        if a == "as" {
            alias = Some(n.clone());
            j += 2;
        }
    }
    if segs.len() > 1 && segs.last().is_some_and(|s| s == "self") {
        segs.pop();
    }
    out.push(PathUse { segs, glob: false, alias });
    j
}

/// What a token stream mentions: its paths, the identifiers that may name a glob-imported helper, and macro calls.
#[derive(Default)]
struct Walked {
    paths: Vec<PathUse>,
    bare: BTreeSet<String>,
    macros: BTreeSet<String>,
}

fn walk(ts: &[T], w: &mut Walked) {
    let mut i = 0;
    while i < ts.len() {
        match &ts[i] {
            T::Group(_, kids) => {
                walk(kids, w);
                i += 1;
            }
            T::Id(_) | T::Dollar if !matches!(i.checked_sub(1).and_then(|p| ts.get(p)), Some(T::Colon2)) => {
                if matches!(&ts[i], T::Id(k) if k == "use") {
                    i = parse_path(ts, i + 1, &[], &mut w.paths, true).max(i + 1);
                    continue;
                }
                let at = w.paths.len();
                let j = parse_path(ts, i, &[], &mut w.paths, false);
                // a macro call: `name!(…)` (and not the `name` of `macro_rules! name`)
                if let T::Id(n) = &ts[i] {
                    let defining = i >= 2 && matches!(ts[i - 1], T::Bang) && matches!(&ts[i - 2], T::Id(m) if m == "macro_rules");
                    if j == i + 1 && matches!(ts.get(j), Some(T::Bang)) && matches!(ts.get(j + 1), Some(T::Group(..))) && !defining {
                        w.macros.insert(n.clone());
                    }
                }
                // the first segment of an unqualified path may name an imported helper; a field, a method, a
                // parameter or a struct field (`name: …`) does not
                let field = i >= 1 && matches!(ts[i - 1], T::Dot) && !(i >= 2 && matches!(ts[i - 2], T::Dot));
                let after = matches!(ts.get(j), Some(T::Colon));
                let defining = i >= 2 && matches!(ts[i - 1], T::Bang) && matches!(&ts[i - 2], T::Id(m) if m == "macro_rules");
                if let (Some(p), false, false, false) = (w.paths.get(at), field, after, defining) {
                    if let Some(first) = p.segs.first().filter(|f| !matches!(f.as_str(), "crate" | "super" | "self")) {
                        w.bare.insert(first.clone());
                    }
                }
                i = j.max(i + 1);
            }
            _ => i += 1,
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Where a path points

/// The folder of a file and the module names of every folder, to find where a path leads.
struct Home<'a> {
    folder: &'a str,
    /// Folder paths by their module names (`fire_ring` for `fire-ring`).
    modkey: &'a HashMap<String, String>,
}

/// `home` with `up` trailing segments removed; `None` above the effects directory.
fn ancestor(home: &str, up: usize) -> Option<String> {
    let segs: Vec<&str> = if home.is_empty() { Vec::new() } else { home.split('/').collect() };
    segs.len().checked_sub(up).map(|n| segs[..n].join("/"))
}

impl Home<'_> {
    /// The folder whose `lib_` the path `prefix::lib_` names: `super` is the file's own folder, so `super::lib_` is
    /// its folder's, `super::super::lib_` its parent's; `crate::fx::<folders>::lib_` names a folder outright.
    fn lib_folder(&self, prefix: &[String]) -> Option<String> {
        if prefix.is_empty() {
            None
        } else if prefix.iter().all(|s| s == "super") {
            ancestor(self.folder, prefix.len() - 1)
        } else if prefix.len() >= 2 && prefix[0] == "crate" && prefix[1] == "fx" {
            self.modkey.get(&prefix[2..].join("/")).cloned()
        } else {
            None
        }
    }
}

/// What a file's imports bring: names for a folder's `lib_` module, and the folders it glob-imports from.
#[derive(Default)]
struct Scope {
    aliases: HashMap<String, String>,
    globs: BTreeSet<String>,
    /// Names imported from a `lib_` (`use …::lib_::leaf as draw`): exposed name -> (folder, name).
    named: HashMap<String, Node>,
}

fn scope_of(h: &Home, paths: &[PathUse]) -> Scope {
    let mut s = Scope::default();
    for p in paths {
        let Some(j) = p.segs.iter().position(|x| x == "lib_") else { continue };
        let Some(folder) = (if j == 0 { Some(h.folder.to_string()) } else { h.lib_folder(&p.segs[..j]) }) else { continue };
        let rest = &p.segs[j + 1..];
        if rest.is_empty() && p.glob {
            s.globs.insert(folder);
        } else if rest.is_empty() {
            s.aliases.insert(p.alias.clone().unwrap_or_else(|| "lib_".into()), folder);
        } else if let (false, [name]) = (p.glob, rest) {
            s.named.insert(p.alias.clone().unwrap_or_else(|| name.clone()), (folder, name.clone()));
        }
    }
    s
}

/// What a file (or one item of it) refers to, before the names are looked up.
#[derive(Default, Debug)]
struct Raw {
    /// (folder whose `lib_` is named, name).
    explicit: BTreeSet<Node>,
    globs: BTreeSet<String>,
    bare: BTreeSet<String>,
    macros: BTreeSet<String>,
}

fn raw_of(h: &Home, w: Walked, scope: &Scope) -> Raw {
    let mut raw = Raw { globs: scope.globs.clone(), bare: w.bare, macros: w.macros, ..Raw::default() };
    // a named import answers a bare reference before any glob does
    raw.bare.retain(|b| match scope.named.get(b) {
        Some(n) => {
            raw.explicit.insert(n.clone());
            false
        }
        None => true,
    });
    for p in &w.paths {
        match p.segs.iter().position(|x| x == "lib_") {
            Some(j) => {
                let folder = if j == 0 { scope.aliases.get("lib_").cloned().or_else(|| Some(h.folder.to_string())) } else { h.lib_folder(&p.segs[..j]) };
                let Some(folder) = folder else { continue };
                match p.segs.get(j + 1) {
                    Some(name) => {
                        raw.explicit.insert((folder, name.clone()));
                    }
                    None if p.glob => {
                        raw.globs.insert(folder);
                    }
                    None => {}
                }
            }
            None => {
                if let (Some(folder), Some(name)) = (p.segs.first().and_then(|a| scope.aliases.get(a)), p.segs.get(1)) {
                    raw.explicit.insert((folder.clone(), name.clone()));
                }
            }
        }
    }
    raw
}

// ---------------------------------------------------------------------------------------------------------
// The libs

struct Def {
    name: String,
    kind: HelperKind,
    line: usize,
    doc: Option<String>,
    raw: Raw,
}

enum Export {
    Glob(String),
    Named { exposed: String, folder: String, name: String },
}

struct Lib {
    defs: Vec<Def>,
    exports: Vec<Export>,
}

type Libs = BTreeMap<String, Lib>;

/// The `_lib.rs` that defines `name` as seen from the folder's `lib_`, through its re-exports. Explicit re-exports
/// win over globs; `seen` (per lookup) ends cycles.
fn resolve(libs: &Libs, folder: &str, name: &str, macro_only: bool, seen: &mut BTreeSet<(String, String, bool)>) -> Option<Node> {
    if !seen.insert((folder.to_string(), name.to_string(), macro_only)) {
        return None;
    }
    let lib = libs.get(folder)?;
    if lib.defs.iter().any(|d| d.name == name && (!macro_only || d.kind == HelperKind::Macro)) {
        return Some((folder.to_string(), name.to_string()));
    }
    let named = lib.exports.iter().find_map(|e| match e {
        Export::Named { exposed, folder, name: target } if exposed == name => resolve(libs, folder, target, macro_only, seen),
        _ => None,
    });
    named.or_else(|| {
        lib.exports.iter().find_map(|e| match e {
            Export::Glob(f) => resolve(libs, f, name, macro_only, seen),
            Export::Named { .. } => None,
        })
    })
}

/// The helpers `raw` uses. `chain` are the folders whose `lib_` is in scope for macro calls (nearest first);
/// `implicit` a folder searched for plain names as well (a lib's own); `local` names that shadow imports.
fn resolve_raw(libs: &Libs, raw: &Raw, chain: &[String], implicit: Option<&str>, local: &BTreeSet<String>) -> BTreeSet<Node> {
    let mut out = BTreeSet::new();
    for (f, n) in &raw.explicit {
        out.extend(resolve(libs, f, n, false, &mut BTreeSet::new()));
    }
    let scopes: Vec<&str> = implicit.into_iter().chain(raw.globs.iter().map(String::as_str)).collect();
    for n in raw.bare.iter().filter(|n| !local.contains(*n)) {
        out.extend(scopes.iter().find_map(|f| resolve(libs, f, n, false, &mut BTreeSet::new())));
    }
    for n in raw.macros.iter().filter(|n| !local.contains(*n)) {
        out.extend(scopes.iter().copied().chain(chain.iter().map(String::as_str)).find_map(|f| resolve(libs, f, n, true, &mut BTreeSet::new())));
    }
    out
}

/// The item's doc comment: the text of its `///` / `#[doc = ".."]` lines (one leading space dropped), joined with
/// `\n` and trimmed; `None` when there is none or it is blank.
fn doc_of(item: &Item) -> Option<String> {
    let attrs = match item {
        Item::Fn(i) => &i.attrs,
        Item::Const(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        _ => return None,
    };
    let lines: Vec<String> = attrs
        .iter()
        .filter_map(|a| match &a.meta {
            syn::Meta::NameValue(nv) if nv.path.is_ident("doc") => match &nv.value {
                syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) => Some(s.value()),
                _ => None,
            },
            _ => None,
        })
        .flat_map(|t| t.lines().map(|l| l.strip_prefix(' ').unwrap_or(l).to_string()).collect::<Vec<_>>())
        .collect();
    Some(lines.join("\n").trim().to_string()).filter(|d| !d.is_empty())
}

fn kind_of(item: &Item) -> Option<(String, HelperKind)> {
    Some(match item {
        Item::Fn(i) => (i.sig.ident.to_string(), HelperKind::Fn),
        Item::Const(i) => (i.ident.to_string(), HelperKind::Const),
        Item::Static(i) => (i.ident.to_string(), HelperKind::Static),
        Item::Struct(i) => (i.ident.to_string(), HelperKind::Struct),
        Item::Enum(i) => (i.ident.to_string(), HelperKind::Enum),
        Item::Type(i) => (i.ident.to_string(), HelperKind::Type),
        Item::Trait(i) => (i.ident.to_string(), HelperKind::Trait),
        Item::Macro(i) => (i.ident.as_ref()?.to_string(), HelperKind::Macro),
        _ => return None,
    })
}

/// The names a file defines at its top level (read from the tokens: no full parse is needed to shadow an import).
fn local_names(ts: &[T]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (i, t) in ts.iter().enumerate() {
        let T::Id(k) = t else { continue };
        match (k.as_str(), ts.get(i + 1), ts.get(i + 2)) {
            ("fn" | "const" | "static" | "struct" | "enum" | "type" | "trait", Some(T::Id(n)), _) if n != "mut" => {
                out.insert(n.clone());
            }
            ("static", Some(T::Id(m)), Some(T::Id(n))) if m == "mut" => {
                out.insert(n.clone());
            }
            ("macro_rules", Some(T::Bang), Some(T::Id(n))) => {
                out.insert(n.clone());
            }
            _ => {}
        }
    }
    out
}

fn tokens(item: &Item) -> Vec<T> {
    lex(item.to_token_stream())
}

/// Why a `_lib.rs` has no helpers: `Err(None)` when it cannot be read, `Err(Some(..))` (`file:line: message`) when it
/// does not parse.
fn read_lib(folder: &str, path: &Path, modkey: &HashMap<String, String>) -> Result<Lib, Option<String>> {
    let src = std::fs::read_to_string(path).map_err(|_| None)?;
    let file = syn::parse_file(&src).map_err(|e| {
        let name = if folder.is_empty() { "_lib.rs".to_string() } else { format!("{folder}/_lib.rs") };
        Some(format!("{name}:{}: {e}", e.span().start().line))
    })?;
    let h = Home { folder, modkey };
    // the file's imports first: they apply to every item
    let mut use_paths = Vec::new();
    let mut exports = Vec::new();
    for item in &file.items {
        let Item::Use(u) = item else { continue };
        let ts = tokens(item);
        let Some(at) = ts.iter().position(|t| matches!(t, T::Id(k) if k == "use")) else { continue };
        let mut found = Vec::new();
        parse_path(&ts, at + 1, &[], &mut found, true);
        if !matches!(u.vis, Visibility::Inherited) {
            for p in &found {
                let Some(j) = p.segs.iter().position(|x| x == "lib_") else { continue };
                let Some(from) = (if j == 0 { None } else { h.lib_folder(&p.segs[..j]) }) else { continue };
                match (p.glob, &p.segs[j + 1..]) {
                    (true, []) => exports.push(Export::Glob(from)),
                    (false, [name]) => exports.push(Export::Named { exposed: p.alias.clone().unwrap_or_else(|| name.clone()), folder: from, name: name.clone() }),
                    _ => {}
                }
            }
        }
        use_paths.extend(found);
    }
    let scope = scope_of(&h, &use_paths);
    let mut defs: Vec<Def> = Vec::new();
    for item in &file.items {
        let Some((name, kind)) = kind_of(item) else { continue };
        let mut w = Walked::default();
        walk(&tokens(item), &mut w);
        defs.push(Def { name, kind, line: item.span().start().line, doc: doc_of(item), raw: raw_of(&h, w, &scope) });
    }
    // an `impl` block is part of the type it is for
    for item in &file.items {
        let Item::Impl(i) = item else { continue };
        let Type::Path(t) = &*i.self_ty else { continue };
        let Some(seg) = t.path.segments.last() else { continue };
        let Some(def) = defs.iter_mut().find(|d| seg.ident == d.name.as_str()) else { continue };
        let mut w = Walked::default();
        walk(&tokens(item), &mut w);
        let more = raw_of(&h, w, &scope);
        def.raw.explicit.extend(more.explicit);
        def.raw.globs.extend(more.globs);
        def.raw.bare.extend(more.bare);
        def.raw.macros.extend(more.macros);
    }
    Ok(Lib { defs, exports })
}

// ---------------------------------------------------------------------------------------------------------
// The map

/// Which helpers there are and who uses them.
#[derive(Debug, Default)]
pub struct HelperMap {
    /// Every readable `_lib.rs`, in tree order: its folder, its file and its helpers.
    libs: Vec<(String, PathBuf, Vec<Helper>)>,
    /// By effect id: the helpers it uses, grouped by `_lib.rs`, directly or through other helpers.
    used: HashMap<String, Vec<(PathBuf, Vec<String>)>>,
    /// The `_lib.rs` files that do not parse, with `file:line: message`.
    broken: HashMap<PathBuf, String>,
}

impl HelperMap {
    /// Read every `_lib.rs` and effect of the tree. Files that do not parse have no helpers and no uses.
    pub fn build(tree: &Tree) -> HelperMap {
        let modkey: HashMap<String, String> = std::iter::once(&tree.root).chain(tree.folders()).map(|f| (f.path.split('/').filter(|s| !s.is_empty()).map(module_name).collect::<Vec<_>>().join("/"), f.path.clone())).collect();
        let mut libs = Libs::new();
        let mut broken = HashMap::new();
        for (folder, path) in tree.libs() {
            match read_lib(folder, path, &modkey) {
                Ok(l) => {
                    libs.insert(folder.to_string(), l);
                }
                Err(Some(why)) => {
                    broken.insert(path.to_path_buf(), why);
                }
                Err(None) => {}
            }
        }
        // helper -> helper edges
        let chain_of = |folder: &str| -> Vec<String> { (0..=folder.split('/').filter(|s| !s.is_empty()).count()).filter_map(|up| ancestor(folder, up)).collect() };
        let mut edges: HashMap<Node, BTreeSet<Node>> = HashMap::new();
        for (folder, lib) in &libs {
            let chain = chain_of(folder);
            for d in &lib.defs {
                let node = (folder.clone(), d.name.clone());
                let mut to = resolve_raw(&libs, &d.raw, &chain, Some(folder), &BTreeSet::new());
                to.remove(&node);
                edges.insert(node, to);
            }
        }
        // effect -> helpers
        let mut direct_of: Vec<(String, BTreeSet<Node>)> = Vec::new();
        for e in tree.effects() {
            let Ok(src) = std::fs::read_to_string(&e.path) else { continue };
            let Ok(ts) = src.parse::<TokenStream>() else { continue };
            let ts = lex(ts);
            let local = local_names(&ts);
            let h = Home { folder: e.category(), modkey: &modkey };
            let mut w = Walked::default();
            walk(&ts, &mut w);
            let scope = scope_of(&h, &w.paths);
            let raw = raw_of(&h, w, &scope);
            direct_of.push((e.id.clone(), resolve_raw(&libs, &raw, &chain_of(e.category()), None, &local)));
        }
        let mut users: HashMap<Node, Vec<(String, bool)>> = HashMap::new();
        let mut closure_of: HashMap<String, BTreeSet<Node>> = HashMap::new();
        for (id, direct) in &direct_of {
            let mut seen: BTreeSet<Node> = BTreeSet::new();
            let mut todo: Vec<Node> = direct.iter().cloned().collect();
            while let Some(n) = todo.pop() {
                if seen.insert(n.clone()) {
                    todo.extend(edges.get(&n).into_iter().flatten().cloned());
                }
            }
            for n in &seen {
                users.entry(n.clone()).or_default().push((id.clone(), direct.contains(n)));
            }
            closure_of.insert(id.clone(), seen);
        }
        let mut out = HelperMap { broken, ..HelperMap::default() };
        for (folder, path) in tree.libs() {
            let Some(lib) = libs.get(folder) else { continue };
            let mut helpers: Vec<Helper> = lib.defs.iter().map(|d| Helper { name: d.name.clone(), kind: d.kind, line: d.line, doc: d.doc.clone(), users: users.get(&(folder.to_string(), d.name.clone())).cloned().unwrap_or_default() }).collect();
            helpers.sort_by_key(|h| h.line);
            out.libs.push((folder.to_string(), path.to_path_buf(), helpers));
        }
        for (id, nodes) in closure_of {
            let mut by_lib: Vec<(PathBuf, Vec<String>)> = Vec::new();
            for (folder, path, helpers) in &out.libs {
                let names: Vec<String> = helpers.iter().filter(|h| nodes.contains(&(folder.clone(), h.name.clone()))).map(|h| h.name.clone()).collect();
                if !names.is_empty() {
                    by_lib.push((path.clone(), names));
                }
            }
            if !by_lib.is_empty() {
                out.used.insert(id, by_lib);
            }
        }
        out
    }

    /// What the `_lib.rs` at `lib` defines, in file order, with the effects that use each.
    pub fn helpers_of(&self, lib: &Path) -> Vec<Helper> {
        self.libs.iter().find(|(_, p, _)| p == lib).map(|(_, _, h)| h.clone()).unwrap_or_default()
    }

    /// Why the `_lib.rs` at `lib` has no helpers: it does not parse (`file:line: message`).
    pub fn error_of(&self, lib: &Path) -> Option<&str> {
        self.broken.get(lib).map(String::as_str)
    }

    /// The effects that use any helper of the `_lib.rs` at `lib`, sorted.
    fn users_of_lib(&self, lib: &Path) -> Vec<String> {
        let mut ids: Vec<String> = self.libs.iter().filter(|(_, p, _)| p == lib).flat_map(|(_, _, hs)| hs).flat_map(|h| h.users.iter().map(|(id, _)| id.clone())).collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// The helpers effect `id` uses, grouped by `_lib.rs` (tree order), directly or through other helpers.
    pub fn used_by(&self, id: &str) -> Vec<(PathBuf, Vec<String>)> {
        self.used.get(id).cloned().unwrap_or_default()
    }
}

/// The map the window shows, read on a thread of its own: [`HelperMap::build`] parses every effect and takes seconds
/// on a large tree, so the window never waits for it. A new map is built when the tree's revision moves; the previous
/// one is shown until the new one arrives.
pub struct HelperCache {
    map: Arc<HelperMap>,
    /// The revision the map in `map` was read for (`None` before the first one arrives).
    built_for: Option<u64>,
    /// The revision whose map could not be read (the thread died or did not start): `map` is not for it, and it is
    /// not tried again until the tree moves on.
    failed_for: Option<u64>,
    /// How many maps have been swapped in: what a panel compares to know it must draw again.
    gen: u64,
    job: Option<(u64, Receiver<HelperMap>)>,
    /// For each `_lib.rs` that does not parse: the effects that used its helpers while it still did.
    last_users: HashMap<PathBuf, Vec<String>>,
}

impl Default for HelperCache {
    fn default() -> Self {
        HelperCache { map: Arc::new(HelperMap::default()), built_for: None, failed_for: None, gen: 0, job: None, last_users: HashMap::new() }
    }
}

/// How the map stands for a revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapState {
    Current,
    /// Being read, or not yet started.
    Pending,
    /// Reading it failed.
    Failed,
}

/// What becomes of a request that waits for the helpers' map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    /// The map is current and the selection is the one that asked: answer it.
    Answer,
    /// The selection moved to something else since the request.
    SelectionChanged,
    /// The map could not be read.
    MapFailed,
}

/// Whether a request made while `asked` was selected can be answered now, with `shown` selected and the map `state`.
/// `None`: keep waiting.
pub fn release(state: MapState, asked: Option<&str>, shown: Option<&str>) -> Option<Release> {
    if asked != shown {
        return Some(Release::SelectionChanged);
    }
    match state {
        MapState::Current => Some(Release::Answer),
        MapState::Failed => Some(Release::MapFailed),
        MapState::Pending => None,
    }
}

/// The folder of the `_lib.rs` a session key names: `<folder>/_lib`, or `_lib` for the effects directory's own.
/// An effect `fire/foo_lib` is not one.
pub fn lib_folder_of_key(key: &str) -> Option<&str> {
    if key == "_lib" {
        Some("")
    } else {
        key.strip_suffix("/_lib")
    }
}

impl HelperCache {
    pub fn map(&self) -> &HelperMap {
        &self.map
    }

    /// The map was read for revision `rev` (and not for an older one).
    pub fn is_current(&self, rev: u64) -> bool {
        self.built_for == Some(rev)
    }

    pub fn state(&self, rev: u64) -> MapState {
        if self.built_for == Some(rev) {
            MapState::Current
        } else if self.failed_for == Some(rev) {
            MapState::Failed
        } else {
            MapState::Pending
        }
    }

    /// The effects that used the helpers of the `_lib.rs` at `lib` before it stopped parsing.
    pub fn last_users(&self, lib: &Path) -> Vec<String> {
        self.last_users.get(lib).cloned().unwrap_or_default()
    }

    pub fn gen(&self) -> u64 {
        self.gen
    }

    /// Take in a map that is done, and start reading one for `rev` when the map is not for it and none is being read.
    /// True when a new map was swapped in.
    /// The tree is copied only when a worker starts, not on the ticks where the map is current or being read.
    pub fn sync(&mut self, rev: u64, tree: &Tree) -> bool {
        self.sync_tree(rev, || tree.clone())
    }

    fn sync_tree(&mut self, rev: u64, copy: impl FnOnce() -> Tree) -> bool {
        self.sync_with(rev, move |tx| {
            let tree = copy();
            std::thread::Builder::new().name("helper-map".into()).spawn(move || {
                let _ = tx.send(HelperMap::build(&tree));
            }).map(drop)
        })
    }

    fn sync_with(&mut self, rev: u64, start: impl FnOnce(mpsc::Sender<HelperMap>) -> std::io::Result<()>) -> bool {
        let mut swapped = false;
        if let Some((for_rev, rx)) = &self.job {
            match rx.try_recv() {
                Ok(map) => {
                    // what a file that stopped parsing was used by is what its last readable map said
                    let mut last = HashMap::new();
                    for lib in map.broken.keys() {
                        let users = match self.map.broken.contains_key(lib) {
                            true => self.last_users.get(lib).cloned().unwrap_or_default(),
                            false => self.map.users_of_lib(lib),
                        };
                        last.insert(lib.clone(), users);
                    }
                    self.last_users = last;
                    self.map = Arc::new(map);
                    self.built_for = Some(*for_rev);
                    self.failed_for = None;
                    self.gen += 1;
                    self.job = None;
                    swapped = true;
                }
                Err(TryRecvError::Empty) => return false,
                // the thread died: the map stays as it was, it is not for this revision, and this revision is not
                // tried again
                Err(TryRecvError::Disconnected) => {
                    self.failed_for = Some(*for_rev);
                    self.job = None;
                }
            }
        }
        if self.built_for != Some(rev) && self.failed_for != Some(rev) {
            let (tx, rx) = mpsc::channel();
            match start(tx) {
                Ok(()) => self.job = Some((rev, rx)),
                Err(_) => self.failed_for = Some(rev),
            }
        }
        swapped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::tree;
    use crate::testutil::Tmp;

    fn map(tmp: &Tmp, files: &[(&str, &str)]) -> HelperMap {
        for (f, text) in files {
            tmp.put(&format!("fx/{f}"), text);
        }
        HelperMap::build(&tree(&tmp.join("fx")))
    }

    fn users(m: &HelperMap, tmp: &Tmp, lib: &str, name: &str) -> Vec<(String, bool)> {
        m.helpers_of(&tmp.join(format!("fx/{lib}"))).into_iter().find(|h| h.name == name).unwrap_or_else(|| panic!("no helper {name} in {lib}")).users
    }

    fn u(id: &str, direct: bool) -> (String, bool) {
        (id.to_string(), direct)
    }

    #[test]
    fn a_re_export_chain_of_any_depth_resolves_and_a_cycle_ends() {
        let tmp = Tmp::new("hm-deep");
        let mut files: Vec<(String, String)> = vec![("a/_lib.rs".into(), "pub fn leaf() {}\n".into())];
        let mut path = String::from("a");
        for k in 0..40 {
            path.push_str(&format!("/d{k}"));
            files.push((format!("{path}/_lib.rs"), "pub use super::super::lib_::*;\n".into()));
        }
        files.push((format!("{path}/e.rs"), "pub fn n() { super::lib_::leaf() }\n".into()));
        files.push(("c/_lib.rs".into(), "pub use super::super::lib_::*;\npub use crate::fx::c::lib_::*;\n".into()));
        files.push(("c/e.rs".into(), "pub fn n() { super::lib_::nothing() }\n".into()));
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let m = map(&tmp, &refs);
        assert_eq!(users(&m, &tmp, "a/_lib.rs", "leaf"), [u(&format!("{path}/e"), true)]);
    }

    #[test]
    fn a_renamed_import_in_a_lib_attributes_the_users_of_its_caller() {
        let tmp = Tmp::new("hm-alias");
        let m = map(
            &tmp,
            &[
                ("w/_lib.rs", "pub fn leaf() {}\n"),
                ("w/g/_lib.rs", "use super::super::lib_::leaf as draw;\npub fn top() { draw(); }\n"),
                ("w/g/e.rs", "pub fn n() { super::lib_::top() }\n"),
            ],
        );
        assert_eq!(users(&m, &tmp, "w/_lib.rs", "leaf"), [u("w/g/e", false)]);
    }

    #[test]
    fn an_explicit_re_export_beats_a_glob_whatever_the_order() {
        let tmp = Tmp::new("hm-explicit");
        let m = map(
            &tmp,
            &[
                ("w/_lib.rs", "pub fn f() {}\n"),
                ("x/_lib.rs", "pub fn f() {}\n"),
                ("w/g/_lib.rs", "pub use super::super::lib_::*;\npub use crate::fx::x::lib_::f;\n"),
                ("w/g/e.rs", "pub fn n() { super::lib_::f() }\n"),
            ],
        );
        assert_eq!(users(&m, &tmp, "x/_lib.rs", "f"), [u("w/g/e", true)]);
        assert_eq!(users(&m, &tmp, "w/_lib.rs", "f"), []);
    }

    #[test]
    fn a_cast_to_a_helper_type_is_a_use_not_an_alias() {
        let tmp = Tmp::new("hm-cast");
        let m = map(&tmp, &[("w/_lib.rs", "pub type Count = u32;\n"), ("w/e.rs", "pub fn n(v: u8) -> u32 { v as super::lib_::Count }\n")]);
        assert_eq!(users(&m, &tmp, "w/_lib.rs", "Count"), [u("w/e", true)]);
    }

    #[test]
    fn a_lib_lists_what_it_defines_with_kind_and_line() {
        let tmp = Tmp::new("hm-defs");
        let m = map(&tmp, &[(
            "fire/_lib.rs",
            "use super::super::lib_::*;\n\n/// Glow.\npub fn glow() {}\npub const W: f64 = 1.0;\nstatic S: u8 = 0;\npub struct P;\nenum E { A }\ntype Q = u8;\ntrait Tr {}\nmacro_rules! mk { () => {} }\nimpl P { fn new() {} }\n",
        ), ("fire/torch.rs", "")]);
        let got: Vec<(String, HelperKind, usize)> = m.helpers_of(&tmp.join("fx/fire/_lib.rs")).into_iter().map(|h| (h.name, h.kind, h.line)).collect();
        let want = [("glow", HelperKind::Fn, 3), ("W", HelperKind::Const, 5), ("S", HelperKind::Static, 6), ("P", HelperKind::Struct, 7), ("E", HelperKind::Enum, 8), ("Q", HelperKind::Type, 9), ("Tr", HelperKind::Trait, 10), ("mk", HelperKind::Macro, 11)];
        assert_eq!(got, want.iter().map(|(n, k, l)| (n.to_string(), *k, *l)).collect::<Vec<_>>(), "the use and the impl are not helpers");
        assert_eq!(HelperKind::Macro.to_string(), "macro");
    }

    #[test]
    fn a_helpers_doc_comment_is_its_text_and_none_without_one() {
        let tmp = Tmp::new("hm-doc");
        let m = map(&tmp, &[(
            "fire/_lib.rs",
            "/// Draws a flame.\n/// Used by fire effects.\npub fn flame() {}\n/**\n * Block text.\n */\npub const A: u8 = 1;\n#[doc = \"Attr text\"]\npub fn attr() {}\n// plain comment\npub fn bare() {}\n#[derive(Clone)]\n/// After the attribute.\npub struct S;\n",
        )]);
        let got: Vec<(String, Option<String>)> = m.helpers_of(&tmp.join("fx/fire/_lib.rs")).into_iter().map(|h| (h.name, h.doc)).collect();
        let s = |t: &str| Some(t.to_string());
        assert_eq!(
            got,
            [("flame".to_string(), s("Draws a flame.\nUsed by fire effects.")), ("A".to_string(), s("* Block text.")), ("attr".to_string(), s("Attr text")), ("bare".to_string(), None), ("S".to_string(), s("After the attribute."))]
        );
    }

    #[test]
    fn a_child_folder_inherits_its_parents_helpers_and_the_users_are_found_through_the_re_export() {
        let tmp = Tmp::new("hm-inherit");
        let m = map(
            &tmp,
            &[
                ("weapons/_lib.rs", "pub fn base() -> u32 { 1 }\npub fn unused() {}\n"),
                ("weapons/guns/_lib.rs", "pub use super::super::lib_::*;\npub fn own() -> u32 { 2 }\n"),
                ("weapons/guns/smg.rs", "pub fn n() -> u32 { super::lib_::base() + super::lib_::own() }\n"),
                ("weapons/sword.rs", "use super::lib_::base;\npub fn n() -> u32 { base() }\n"),
                ("weapons/guns/pistol.rs", "pub fn n() -> u32 { super::super::lib_::base() }\n"),
                ("fire/torch.rs", "pub fn n() {}\n"),
            ],
        );
        assert_eq!(users(&m, &tmp, "weapons/_lib.rs", "base"), [u("weapons/guns/pistol", true), u("weapons/guns/smg", true), u("weapons/sword", true)]);
        assert_eq!(users(&m, &tmp, "weapons/_lib.rs", "unused"), []);
        assert_eq!(users(&m, &tmp, "weapons/guns/_lib.rs", "own"), [u("weapons/guns/smg", true)]);
        assert_eq!(m.used_by("weapons/guns/smg"), [(tmp.join("fx/weapons/_lib.rs"), vec!["base".to_string()]), (tmp.join("fx/weapons/guns/_lib.rs"), vec!["own".to_string()])]);
        assert!(m.used_by("fire/torch").is_empty());
    }

    #[test]
    fn globs_aliases_and_full_paths_all_count() {
        let tmp = Tmp::new("hm-forms");
        let m = map(
            &tmp,
            &[
                ("fx/_lib.rs", "pub fn a() {}\npub fn b() {}\npub fn c() {}\npub fn d() {}\npub fn e() {}\npub fn f() {}\n"),
                ("fx/glob.rs", "use super::lib_::{a, *};\nfn x() { b(); }\n"),
                ("fx/alias.rs", "use super::lib_;\nuse super::lib_ as l;\nfn x() { lib_::c(); l::d(); }\n"),
                ("fx/full.rs", "fn x() { crate::fx::fx::lib_::e(); }\nmacro_rules! y { () => { $crate::fx::fx::lib_::f() } }\n"),
                ("fx/none.rs", "fn a() {}\nfn x() { let c = 1; let _ = c; }\n"),
            ],
        );
        let who = |name: &str| users(&m, &tmp, "fx/_lib.rs", name).into_iter().map(|(id, _)| id).collect::<Vec<_>>();
        assert_eq!(who("a"), ["fx/glob"], "named in the import");
        assert_eq!(who("b"), ["fx/glob"], "found through the glob");
        assert_eq!(who("c"), ["fx/alias"]);
        assert_eq!(who("d"), ["fx/alias"], "through an alias of the lib_ module");
        assert_eq!(who("e"), ["fx/full"]);
        assert_eq!(who("f"), ["fx/full"], "`$crate` paths count");
    }

    #[test]
    fn a_local_item_shadows_a_glob_imported_helper() {
        let tmp = Tmp::new("hm-shadow");
        let m = map(
            &tmp,
            &[
                ("fx/_lib.rs", "pub fn spark() {}\npub fn glow() {}\n"),
                ("fx/mine.rs", "use super::lib_::*;\nfn spark() {}\nfn x() { spark(); glow(); }\n"),
                ("fx/other.rs", "use super::lib_::*;\nfn x() { obj.spark(); let o = S { glow: 1 }; }\n"),
            ],
        );
        assert_eq!(users(&m, &tmp, "fx/_lib.rs", "spark"), [], "mine.rs has its own; a method or field is not the helper");
        assert_eq!(users(&m, &tmp, "fx/_lib.rs", "glow"), [u("fx/mine", true)]);
    }

    #[test]
    fn a_helper_that_uses_another_helper_makes_its_effects_users_of_it_too() {
        let tmp = Tmp::new("hm-transitive");
        let m = map(
            &tmp,
            &[
                ("a/_lib.rs", "pub fn leaf() {}\npub fn unrelated() {}\n"),
                ("a/b/_lib.rs", "pub use super::super::lib_::*;\npub fn mid() { leaf(); }\npub fn top() { mid(); }\n"),
                ("a/b/e.rs", "use super::lib_::top;\nfn x() { top(); }\n"),
            ],
        );
        assert_eq!(users(&m, &tmp, "a/b/_lib.rs", "top"), [u("a/b/e", true)]);
        assert_eq!(users(&m, &tmp, "a/b/_lib.rs", "mid"), [u("a/b/e", false)]);
        assert_eq!(users(&m, &tmp, "a/_lib.rs", "leaf"), [u("a/b/e", false)], "resolved through the child's re-export to the parent's definition");
        assert_eq!(users(&m, &tmp, "a/_lib.rs", "unrelated"), []);
        assert_eq!(m.used_by("a/b/e").iter().map(|(_, n)| n.clone()).collect::<Vec<_>>(), [vec!["leaf".to_string()], vec!["mid".to_string(), "top".to_string()]]);
    }

    #[test]
    fn macros_are_found_by_their_call_in_the_libs_above_and_in_macro_bodies() {
        let tmp = Tmp::new("hm-macro");
        let m = map(
            &tmp,
            &[
                ("m/_lib.rs", "macro_rules! ring { ($r:expr) => { $crate::fx::m::lib_::radius($r) } }\npub fn radius(r: f64) -> f64 { r }\npub fn other() {}\nmacro_rules! unused { () => {} }\n"),
                ("m/e.rs", "fn x() { ring!(2.0); }\n"),
            ],
        );
        assert_eq!(users(&m, &tmp, "m/_lib.rs", "ring"), [u("m/e", true)]);
        assert_eq!(users(&m, &tmp, "m/_lib.rs", "radius"), [u("m/e", false)], "the macro body names it");
        assert_eq!(users(&m, &tmp, "m/_lib.rs", "unused"), []);
        assert_eq!(users(&m, &tmp, "m/_lib.rs", "other"), []);
    }

    #[test]
    fn hyphenated_folders_are_found_by_their_module_names_and_files_that_do_not_parse_are_skipped() {
        let tmp = Tmp::new("hm-names");
        let m = map(
            &tmp,
            &[
                ("fire-fx/_lib.rs", "pub fn w() {}\n"),
                ("fire-fx/e.rs", "fn x() { crate::fx::fire_fx::lib_::w(); }\n"),
                ("fire-fx/broken.rs", "fn x( {\n"),
                ("bad/_lib.rs", "pub fn (\n"),
                ("bad/e.rs", "fn x() { super::lib_::nothing(); }\n"),
            ],
        );
        assert_eq!(users(&m, &tmp, "fire-fx/_lib.rs", "w"), [u("fire-fx/e", true)]);
        assert!(m.helpers_of(&tmp.join("fx/bad/_lib.rs")).is_empty() && m.used_by("bad/e").is_empty());
    }

    #[test]
    fn the_pixelfx_repository_maps_in_a_moment_and_names_the_users_of_a_real_helper() {
        let fx = crate::scan::fx_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
        let t = tree(&fx);
        let start = std::time::Instant::now();
        let m = HelperMap::build(&t);
        eprintln!("helper map of {} effects: {:?}", t.effects().len(), start.elapsed());
        let cue_reach = m.helpers_of(&fx.join("moves/_lib.rs")).into_iter().find(|h| h.name == "cue_reach").expect("moves/_lib.rs defines cue_reach");
        assert!(cue_reach.users.iter().any(|(id, direct)| id == "moves/earth-stomp" && *direct), "{:?}", cue_reach.users);
        assert!(m.used_by("moves/earth-stomp").iter().any(|(p, names)| p == &fx.join("moves/_lib.rs") && names.iter().any(|n| n == "cue_reach")));
    }

    #[test]
    fn the_cache_reads_in_the_background_and_follows_the_revision() {
        let tmp = Tmp::new("hm-cache");
        tmp.put("fx/a/_lib.rs", "pub fn one() {}\n");
        tmp.put("fx/a/x.rs", "pub fn n() { super::lib_::one() }\n");
        let lib = tmp.join("fx/a/_lib.rs");
        let wait = |c: &mut HelperCache, rev: u64, t: &Tree| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while !c.is_current(rev) || c.job.is_some() {
                c.sync(rev, t);
                assert!(std::time::Instant::now() < until, "the map did not arrive");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let mut cache = HelperCache::default();
        let t = tree(&tmp.join("fx"));
        assert!(cache.map().helpers_of(&lib).is_empty() && !cache.is_current(0));
        wait(&mut cache, 0, &t);
        assert_eq!(cache.map().helpers_of(&lib).len(), 1);
        let first = cache.gen();
        // nothing moved: nothing is read again
        assert!(!cache.sync(0, &t) && cache.gen() == first);
        tmp.put("fx/a/_lib.rs", "pub fn one() {}\npub fn two() {}\n");
        wait(&mut cache, 1, &tree(&tmp.join("fx")));
        assert_eq!(cache.map().helpers_of(&lib).len(), 2);
        assert!(cache.gen() > first);
    }

    #[test]
    fn a_group_in_front_of_a_use_path_takes_part() {
        let tmp = Tmp::new("hm-lead-group");
        let m = map(
            &tmp,
            &[
                ("w/_lib.rs", "pub fn spark() {}\npub fn leaf() {}\n"),
                ("w/e.rs", "use {super::lib_::spark, std::cmp::min};\npub fn n() { spark(); min(1, 2); }\n"),
                ("w/g/_lib.rs", "pub use {super::super::lib_::leaf, std::cmp::min};\n"),
                ("w/g/f.rs", "pub fn n() { super::lib_::leaf() }\n"),
            ],
        );
        assert_eq!(users(&m, &tmp, "w/_lib.rs", "spark"), [u("w/e", true)]);
        assert_eq!(users(&m, &tmp, "w/_lib.rs", "leaf"), [u("w/g/f", true)], "the grouped re-export is followed");
    }

    #[test]
    fn a_glob_imported_inside_a_method_counts_for_its_type() {
        let tmp = Tmp::new("hm-impl-glob");
        let m = map(
            &tmp,
            &[
                ("w/_lib.rs", "pub fn leaf() {}\n"),
                ("w/g/_lib.rs", "pub struct T;\nimpl T { pub fn go(&self) { use super::super::lib_::*; leaf(); } }\n"),
                ("w/g/e.rs", "pub fn n() { super::lib_::T }\n"),
            ],
        );
        assert_eq!(users(&m, &tmp, "w/_lib.rs", "leaf"), [u("w/g/e", false)]);
    }

    #[test]
    fn a_lib_that_stops_parsing_reports_its_error_and_keeps_the_last_users() {
        let tmp = Tmp::new("hm-broken");
        let files = [("w/_lib.rs", "pub fn leaf() {}\n"), ("w/e.rs", "pub fn n() { super::lib_::leaf() }\n")];
        for (f, text) in files {
            tmp.put(&format!("fx/{f}"), text);
        }
        let lib = tmp.join("fx/w/_lib.rs");
        let mut cache = HelperCache::default();
        let sync = |cache: &mut HelperCache, rev: u64| {
            let t = tree(&tmp.join("fx"));
            let map = HelperMap::build(&t);
            cache.sync_with(rev, |tx| {
                tx.send(map).unwrap();
                Ok(())
            });
            cache.sync_with(rev, |_| unreachable!("the map is read"))
        };
        sync(&mut cache, 1);
        assert_eq!(cache.map().error_of(&lib), None);
        tmp.put("fx/w/_lib.rs", "pub fn leaf( {}\n");
        sync(&mut cache, 2);
        let why = cache.map().error_of(&lib).expect("a parse error");
        assert!(why.starts_with("w/_lib.rs:1: "), "{why}");
        assert_eq!(cache.last_users(&lib), ["w/e"]);
        // a second broken revision keeps what the last good one said
        tmp.put("fx/w/_lib.rs", "pub fn leaf( {{\n");
        sync(&mut cache, 3);
        assert_eq!(cache.last_users(&lib), ["w/e"]);
        tmp.put("fx/w/_lib.rs", "pub fn leaf() {}\n");
        sync(&mut cache, 4);
        assert_eq!((cache.map().error_of(&lib), cache.last_users(&lib)), (None, Vec::<String>::new()));
    }

    #[test]
    fn the_tree_is_copied_only_when_a_map_is_started() {
        let tmp = Tmp::new("hm-copy");
        tmp.put("fx/w/_lib.rs", "pub fn leaf() {}\n");
        let t = tree(&tmp.join("fx"));
        let copies = std::cell::Cell::new(0);
        let mut cache = HelperCache::default();
        cache.sync_tree(1, || {
            copies.set(copies.get() + 1);
            t.clone()
        });
        assert_eq!(copies.get(), 1, "a revision nobody has read starts a worker");
        // while it is read, a tick copies nothing
        for _ in 0..3 {
            cache.sync_tree(1, || panic!("copied while the map is being read"));
        }
        // a current map copies nothing either
        let mut cache = HelperCache::default();
        cache.sync_with(1, |tx| {
            tx.send(HelperMap::default()).unwrap();
            Ok(())
        });
        assert!(cache.sync_tree(1, || panic!("copied for a current map")));
        assert!(!cache.sync_tree(1, || panic!("copied for a current map")));
    }

    #[test]
    fn a_map_that_could_not_be_read_is_not_current_and_is_not_tried_twice() {
        let mut cache = HelperCache::default();
        assert_eq!(cache.state(1), MapState::Pending);
        // the thread dies before it answers
        cache.sync_with(1, |tx| {
            drop(tx);
            Ok(())
        });
        assert_eq!(cache.state(1), MapState::Pending, "started");
        cache.sync_with(1, |_| unreachable!("a job is out"));
        assert_eq!((cache.state(1), cache.is_current(1)), (MapState::Failed, false));
        cache.sync_with(1, |_| unreachable!("this revision is not tried again"));
        // a thread that does not start
        cache.sync_with(2, |_| Err(std::io::Error::other("no threads")));
        assert_eq!(cache.state(2), MapState::Failed);
        // the next revision is tried, and a map for it clears the failure
        cache.sync_with(3, |tx| {
            tx.send(HelperMap::default()).unwrap();
            Ok(())
        });
        assert!(cache.sync_with(3, |_| unreachable!()));
        assert_eq!((cache.state(3), cache.state(4)), (MapState::Current, MapState::Pending));
    }

    #[test]
    fn a_waiting_request_is_answered_for_what_asked_and_fails_when_it_cannot_be() {
        let (asked, other) = (Some("w/_lib"), Some("w/e"));
        assert_eq!(release(MapState::Pending, asked, asked), None);
        assert_eq!(release(MapState::Current, asked, asked), Some(Release::Answer));
        assert_eq!(release(MapState::Failed, asked, asked), Some(Release::MapFailed));
        // another selection never receives the answer, even before the map is ready
        assert_eq!(release(MapState::Current, asked, other), Some(Release::SelectionChanged));
        assert_eq!(release(MapState::Pending, asked, other), Some(Release::SelectionChanged));
        assert_eq!(release(MapState::Current, asked, None), Some(Release::SelectionChanged));
    }

    #[test]
    fn only_a_lib_key_names_a_lib() {
        assert_eq!(lib_folder_of_key("_lib"), Some(""));
        assert_eq!(lib_folder_of_key("fire/_lib"), Some("fire"));
        assert_eq!(lib_folder_of_key("a/b/_lib"), Some("a/b"));
        assert_eq!(lib_folder_of_key("fire/foo_lib"), None, "an effect named foo_lib");
        assert_eq!(lib_folder_of_key("fire_lib"), None);
        assert_eq!(lib_folder_of_key("fire/torch"), None);
    }
}
