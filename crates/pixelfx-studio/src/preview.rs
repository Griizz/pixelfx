//! The preview crate: a generated Cargo crate that holds a copy of one effect file and builds into the runner.
//! Generation, the build (a child `cargo`, killable), and diagnostics mapped back to the original file.

use crate::project::{Lib, Project};
use crate::rewrite::{rewrite, Rewritten, TextEdit};
use crate::scan::{module_ident, module_name, EffectEntry};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const RUNNER_TEMPLATE: &str = include_str!("runner_main.rs.tmpl");
const PROTOCOL_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/protocol.rs");

/// `<repo>/target/studio`: the preview crates, history and frames live under it.
pub fn studio_dir(repo: &Path) -> PathBuf {
    repo.join("target/studio")
}

/// The target directory every preview crate builds into, so `pixelfx` compiles once per profile.
pub fn shared_target_dir(repo: &Path) -> PathBuf {
    studio_dir(repo).join("target")
}

/// One original file as the preview crate holds it: rewritten, at `rel` under the crate directory.
#[derive(Debug)]
struct Mapped {
    /// `src/fx/weapons/guns/smg.rs`: how rustc names the copy.
    rel: String,
    path: PathBuf,
    orig: String,
    rewritten: Rewritten,
    /// The effect file; the others are `_lib.rs` files.
    effect: bool,
}

/// How preview-crate positions map back to the original files.
#[derive(Debug)]
struct Mapping {
    files: Vec<Mapped>,
}

/// A position in one of the effect's original files; line 1-based, column 1-based in characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLoc {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
}

fn line_starts(t: &str) -> Vec<usize> {
    std::iter::once(0).chain(t.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i + 1)).collect()
}

fn byte_of(t: &str, line: usize, col: usize) -> usize {
    let starts = line_starts(t);
    let Some(&s) = starts.get(line.wrapping_sub(1)) else { return t.len() };
    s + t[s..].char_indices().nth(col.saturating_sub(1)).map_or(t[s..].len(), |(i, _)| i)
}

fn line_col(t: &str, byte: usize) -> (usize, usize) {
    let byte = byte.min(t.len());
    let line = t[..byte].matches('\n').count() + 1;
    let s = t[..byte].rfind('\n').map_or(0, |i| i + 1);
    (line, t[s..byte].chars().count() + 1)
}

impl Mapping {
    fn pick(&self, file: &str) -> Option<&Mapped> {
        self.files.iter().find(|f| f.rel == file)
    }

    /// A byte range of a copy to a range of the original file.
    fn map_range(&self, file: &str, start: usize, end: usize) -> Option<(SourceLoc, (usize, usize))> {
        let f = self.pick(file)?;
        let (a, b) = (f.rewritten.to_original(start, false), f.rewritten.to_original(end, true));
        let (line, column) = line_col(&f.orig, a);
        Some((SourceLoc { path: f.path.clone(), line, column }, line_col(&f.orig, b.max(a))))
    }

    /// `src/fx/fire/torch.rs:12:5`, a panic location, to the original file.
    fn map_location(&self, loc: &str) -> Option<SourceLoc> {
        let mut it = loc.rsplitn(3, ':');
        let col: usize = it.next()?.parse().ok()?;
        let line: usize = it.next()?.parse().ok()?;
        let file = it.next()?;
        let f = self.pick(file)?;
        let b = byte_of(&f.rewritten.source, line, col);
        self.map_range(file, b, b).map(|(l, _)| l)
    }
}

/// A generated preview crate on disk.
#[derive(Clone, Debug)]
pub struct Preview {
    pub dir: PathBuf,
    pub package: String,
    pub target_dir: PathBuf,
    /// Whether the crate depends on `pixelfx-effects` (the effect chains others).
    pub chains: bool,
    mapping: Arc<Mapping>,
}

/// The package name of an effect's preview crate.
pub fn package_name(id: &str) -> String {
    format!("studio-{}", id.replace('/', "-"))
}

/// What follows `crate::fx::` in `s`: the path's segments (a raw-identifier prefix dropped), and whether it goes on
/// into a `{…}` group.
fn path_after(s: &str) -> (Vec<String>, bool) {
    let mut segs = Vec::new();
    let mut rest = s;
    loop {
        let t = rest.strip_prefix("r#").unwrap_or(rest);
        let n = t.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(t.len());
        if n == 0 {
            return (segs, false);
        }
        segs.push(t[..n].to_string());
        rest = &t[n..];
        match rest.strip_prefix("::") {
            Some(r) if r.starts_with('{') => return (segs, true),
            Some(r) => rest = r,
            None => return (segs, false),
        }
    }
}

/// Whether `crate::fx::<segs>` names something the preview crate holds: the effect itself, or the `lib_` of the
/// effect's folder or of a folder above it. `eff` is the effect's id as module names. A `{…}` group counts when its
/// prefix leads to the effect.
fn in_preview(segs: &[String], braced: bool, eff: &[String]) -> bool {
    on_lib_chain(segs, eff) || if braced { eff.starts_with(segs) } else { segs.starts_with(eff) }
}

/// Whether `segs` goes through the `lib_` of the effect's folder or of a folder above it.
fn on_lib_chain(segs: &[String], eff: &[String]) -> bool {
    let chain = &eff[..eff.len() - 1];
    (0..=chain.len()).any(|k| segs.len() > k && segs[..k] == chain[..k] && segs[k] == "lib_")
}

/// The `{…}` group opening at `open` in `s`: the end of its closing brace and its top-level members.
fn group_members(s: &str, open: usize) -> Option<(usize, Vec<&str>)> {
    let mut depth = 0usize;
    let mut start = open + 1;
    let mut members = Vec::new();
    for (k, c) in s[open..].char_indices().map(|(k, c)| (open + k, c)) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    members.push(&s[start..k]);
                    return Some((k + 1, members.into_iter().filter(|m| !m.trim().is_empty()).collect()));
                }
            }
            ',' if depth == 1 => {
                members.push(&s[start..k]);
                start = k + 1;
            }
            _ => {}
        }
    }
    None
}

/// Splits the members of a `{…}` group after `crate::fx::<prefix>` into those the preview crate holds and those
/// that belong to the effects crate, recursing into nested groups.
fn split_members(prefix: &[String], members: Vec<&str>, eff: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut local, mut remote) = (Vec::new(), Vec::new());
    for m in members {
        let m = m.trim();
        let (rest, braced) = path_after(m);
        let full: Vec<String> = prefix.iter().cloned().chain(rest).collect();
        if braced && !on_lib_chain(&full, eff) {
            let nested = m.find('{').and_then(|open| group_members(m, open).map(|(_, subs)| (open, subs)));
            if let Some((open, subs)) = nested {
                let (l, r) = split_members(&full, subs, eff);
                if r.is_empty() {
                    local.push(m.to_string());
                } else if l.is_empty() {
                    remote.push(m.to_string());
                } else {
                    local.push(format!("{}{{{}}}", &m[..open], l.join(", ")));
                    remote.push(format!("{}{{{}}}", &m[..open], r.join(", ")));
                }
                continue;
            }
        }
        if in_preview(&full, braced, eff) { local.push(m.to_string()) } else { remote.push(m.to_string()) }
    }
    (local, remote)
}

/// The visibility and outer attributes of the `use` whose path starts at `at`, on one line with a trailing space,
/// ready to put in front of another `use`. Empty when `at` does not start a `use` path.
fn use_prefix(src: &str, at: usize) -> String {
    let before = src[..at].trim_end();
    let Some(mut head) = before.strip_suffix("use") else { return String::new() };
    if head.chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return String::new();
    }
    let use_kw = head.len();
    head = head.trim_end();
    if head.ends_with(')') {
        if let Some(open) = head.rfind('(') {
            if let Some(h) = head[..open].strip_suffix("pub") {
                head = h;
            }
        }
    } else if let Some(h) = head.strip_suffix("pub") {
        head = h;
    }
    // outer attributes: `#[…]` groups right before it
    loop {
        let t = head.trim_end();
        if !t.ends_with(']') {
            break;
        }
        let mut depth = 0usize;
        let mut open = None;
        for (k, c) in t.char_indices().rev() {
            match c {
                ']' => depth += 1,
                '[' => {
                    depth -= 1;
                    if depth == 0 {
                        open = Some(k);
                        break;
                    }
                }
                _ => {}
            }
        }
        match open.and_then(|k| t[..k].trim_end().strip_suffix('#')) {
            Some(h) => head = h,
            None => break,
        }
    }
    let words: Vec<&str> = src[head.len()..use_kw].split_whitespace().collect();
    if words.is_empty() { String::new() } else { format!("{} ", words.join(" ")) }
}

/// Same-line replacements for an effect's references. The preview crate mirrors the effect's folders under
/// `crate::fx`, so the effect's own path and the `lib_` of its folder chain resolve as written (`super::lib_`,
/// `super::super::lib_`, `crate::fx::<folder>::lib_`, and `$crate::fx::…` inside macros). Any other `crate::fx::<p>`
/// is a chain to another effect: it goes to the effects crate (`<fx_ident>::fx::<p>`), when there is one to link.
/// A `{…}` group is judged member by member: a mixed group is split into a local `use` and a redirected one.
fn ref_rewrites(src: &str, id: &str, fx_ident: Option<&str>) -> Vec<TextEdit> {
    const CRATE_FX: &str = "crate::fx::";
    let Some(ident) = fx_ident else { return Vec::new() };
    let eff: Vec<String> = id.split('/').map(module_name).collect();
    let mut out = Vec::new();
    for (i, _) in src.match_indices(CRATE_FX) {
        if src[..i].chars().next_back().is_some_and(|c| c == '$' || c == '_' || c.is_alphanumeric()) {
            continue;
        }
        let after = i + CRATE_FX.len();
        let (segs, braced) = path_after(&src[after..]);
        if !braced {
            if !in_preview(&segs, false, &eff) {
                out.push(TextEdit { span: i..after, text: format!("{ident}::fx::") });
            }
            continue;
        }
        if on_lib_chain(&segs, &eff) {
            continue;
        }
        let Some(open) = src[after..].find('{').map(|k| after + k) else { continue };
        let Some((end, members)) = group_members(src, open) else { continue };
        let prefix = &src[after..open];
        let (local, remote) = split_members(&segs, members, &eff);
        if local.is_empty() {
            if !remote.is_empty() {
                out.push(TextEdit { span: i..after, text: format!("{ident}::fx::") });
            }
        } else if !remote.is_empty() {
            let pad = "\n".repeat(src[i..end].matches('\n').count());
            let vis = use_prefix(src, i);
            let text = format!("crate::fx::{prefix}{{{}}}; {vis}use {ident}::fx::{prefix}{{{}}}{pad}", local.join(", "), remote.join(", "));
            out.push(TextEdit { span: i..end, text });
        }
    }
    out
}

/// Whether `src` has a path that starts at the crate `ident` (`ident::…`, not `a::ident::…`, not part of a longer
/// identifier, not in a comment or string).
fn names_crate(src: &str, ident: &str) -> bool {
    use proc_macro2::{TokenStream, TokenTree};
    fn scan(ts: TokenStream, ident: &str) -> bool {
        let toks: Vec<TokenTree> = ts.into_iter().collect();
        for (k, t) in toks.iter().enumerate() {
            match t {
                TokenTree::Group(g) if scan(g.stream(), ident) => return true,
                TokenTree::Ident(id) if *id == ident => {
                    let after = matches!((toks.get(k + 1), toks.get(k + 2)), (Some(TokenTree::Punct(a)), Some(TokenTree::Punct(b))) if a.as_char() == ':' && b.as_char() == ':');
                    // only `::` (a path separator) disqualifies: a single `:` is a type annotation
                    let before = k > 1 && matches!((&toks[k - 2], &toks[k - 1]), (TokenTree::Punct(a), TokenTree::Punct(b)) if a.as_char() == ':' && b.as_char() == ':');
                    if after && !before {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }
    src.parse::<TokenStream>().is_ok_and(|ts| scan(ts, ident))
}

/// Give the preview the project's `Cargo.lock` the first time and again whenever the project's changed since; a lock
/// Cargo extended in the preview meanwhile is left alone otherwise.
fn seed_lock(project_lock: &Path, dir: &Path) -> std::io::Result<()> {
    let Ok(lock) = std::fs::read(project_lock) else { return Ok(()) };
    let seen = dir.join(".project-lock");
    if dir.join("Cargo.lock").exists() && std::fs::read(&seen).is_ok_and(|s| s == lock) {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("Cargo.lock"), &lock)?;
    std::fs::write(seen, lock)
}

fn write_if_changed(path: &Path, contents: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).is_ok_and(|c| c == contents) {
        return Ok(());
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, contents)
}

fn manifest(project: &Project, package: &str, libs: &[&Lib]) -> String {
    let mut s = format!(
        "[package]\nname = {package:?}\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n\
         # its own workspace: Cargo would otherwise find the repository's above target/\n[workspace]\n\n\
         [dependencies]\npixelfx = {}\nserde_json = \"1\"\n",
        project.engine
    );
    for l in libs {
        s.push_str(&format!("{} = {}\n", l.package, l.dep));
    }
    // the profile of the registry build (no overflow checks, no debug assertions) with a cheaper optimiser
    s.push_str("\n[profile.dev]\nopt-level = 2\ndebug = false\ndebug-assertions = false\noverflow-checks = false\nincremental = true\n\n[profile.dev.package.\"*\"]\nopt-level = 3\n");
    s
}

/// The modules of the preview crate: `crate::fx`, with one inline module per folder of the effect's path, each
/// mounting its `_lib.rs` (when it has one) as `lib_`, and the effect in its own folder. The files sit where inline
/// modules put them: `src/fx/<folder>/_lib.rs`, folders named as their modules.
struct Mirror {
    /// `fx { … }` and the `use` that names the effect `effect`.
    source: String,
    /// The effect's file, relative to the crate directory.
    effect_rel: String,
    /// (folder depth, `_lib.rs` relative to the crate directory) for each lib that exists, outermost first.
    lib_rels: Vec<(usize, String)>,
}

fn mirror(id: &str, lib_depths: &[usize]) -> Mirror {
    let segs: Vec<&str> = id.split('/').collect();
    let (name, folders) = segs.split_last().expect("an id has a segment");
    let dirs: Vec<String> = folders.iter().map(|f| module_name(f)).collect();
    let rel = |depth: usize, file: &str| {
        let mut p = String::from("src/fx");
        for d in &dirs[..depth] {
            p.push('/');
            p.push_str(d);
        }
        format!("{p}/{file}")
    };
    let mut source = String::from("mod fx {\n");
    let mut lib_rels = Vec::new();
    for depth in 0..=folders.len() {
        let pad = "    ".repeat(depth + 1);
        if depth > 0 {
            source.push_str(&format!("{}pub mod {} {{\n", "    ".repeat(depth), module_ident(folders[depth - 1])));
        }
        if lib_depths.contains(&depth) {
            source.push_str(&format!("{pad}#[path = \"_lib.rs\"]\n{pad}pub mod lib_;\n"));
            lib_rels.push((depth, rel(depth, "_lib.rs")));
        }
    }
    let file = format!("{}.rs", module_name(name));
    let pad = "    ".repeat(folders.len() + 1);
    source.push_str(&format!("{pad}#[path = {file:?}]\n{pad}pub mod {};\n", module_ident(name)));
    for depth in (1..=folders.len()).rev() {
        source.push_str(&format!("{}}}\n", "    ".repeat(depth)));
    }
    source.push_str("}\n");
    let path: Vec<String> = segs.iter().map(|s| module_ident(s)).collect();
    source.push_str(&format!("use crate::fx::{} as effect;\n", path.join("::")));
    Mirror { source, effect_rel: rel(folders.len(), &file), lib_rels }
}

/// Write (or refresh) the preview crate of `entry` under `<root>/target/studio/<id>/`: the effect and the `_lib.rs`
/// of its folder chain, copied to where `crate::fx::<folder>::…` finds them. Files whose content is unchanged are not
/// touched, so Cargo's incremental state survives. The copies are scratch: never read back.
pub fn generate(project: &Project, entry: &EffectEntry) -> std::io::Result<Preview> {
    let effect_orig = std::fs::read_to_string(&entry.path)?;
    let fx_ident = project.fx_lib.as_ref().map(|l| l.ident.as_str());
    // a lib's folder depth: how many folders of the effect's chain lie above it
    let effect_dir = entry.path.parent();
    let folders = entry.id.split('/').count() - 1;
    let mut libs: Vec<(usize, &Path)> = Vec::new();
    for l in &entry.lib_paths {
        let above = effect_dir.and_then(|d| d.ancestors().position(|a| Some(a) == l.parent()));
        if let Some(depth) = above.and_then(|up| folders.checked_sub(up)) {
            libs.push((depth, l));
        }
    }
    let m = mirror(&entry.id, &libs.iter().map(|(d, _)| *d).collect::<Vec<_>>());
    let mut files = Vec::new();
    let effect = rewrite(&effect_orig, &ref_rewrites(&effect_orig, &entry.id, fx_ident));
    files.push(Mapped { rel: m.effect_rel.clone(), path: entry.path.clone(), orig: effect_orig, rewritten: effect, effect: true });
    for ((_, path), (_, rel)) in libs.iter().zip(&m.lib_rels) {
        let orig = std::fs::read_to_string(path)?;
        let rewritten = rewrite(&orig, &ref_rewrites(&orig, &entry.id, fx_ident));
        files.push(Mapped { rel: rel.clone(), path: path.to_path_buf(), orig, rewritten, effect: false });
    }
    let linked: Vec<&Lib> = [&project.fx_lib, &project.effects_lib]
        .into_iter()
        .flatten()
        .filter(|l| files.iter().any(|f| names_crate(&f.rewritten.source, &l.ident)))
        .collect();
    let chains = !linked.is_empty();

    let dir = studio_dir(&project.root).join(&entry.id);
    let package = package_name(&entry.id);
    write_if_changed(&dir.join("Cargo.toml"), &manifest(project, &package, &linked))?;
    seed_lock(&project.root.join("Cargo.lock"), &dir)?;
    for f in &files {
        write_if_changed(&dir.join(&f.rel), &f.rewritten.source)?;
    }
    let main = RUNNER_TEMPLATE.replace("@PROTOCOL@", PROTOCOL_PATH).replace("@FX_MOD@", &m.source);
    write_if_changed(&dir.join("src/main.rs"), &main)?;

    Ok(Preview { dir, package, target_dir: shared_target_dir(&project.root), chains, mapping: Arc::new(Mapping { files }) })
}

impl Preview {
    /// A panic's `src/fx/fire/torch.rs:12:5` as the original file's position.
    pub fn map_location(&self, loc: &str) -> Option<SourceLoc> {
        self.mapping.map_location(loc)
    }

    /// Start `cargo build` of the crate. The child can be killed with `Build::cancel`; Cargo releases its lock when
    /// the process dies.
    pub fn spawn_build(&self) -> std::io::Result<Build> {
        spawn_cargo("build", &self.dir, &self.target_dir, self.mapping.clone(), &[])
    }
}

/// Start a cargo subcommand with JSON messages. Studio's preview and check builds (every cargo child this function starts) run with `CARGO_INCREMENTAL=1`: cargo
/// does not turn incremental compilation on for a profile by itself here, and a one-line edit would recompile the
/// whole crate.
fn spawn_cargo(sub: &str, dir: &Path, target_dir: &Path, mapping: Arc<Mapping>, extra: &[&str]) -> std::io::Result<Build> {
    let mut cmd = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cmd.arg(sub)
        .args(["--message-format=json", "--offline"])
        .args(extra)
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", target_dir)
        .env("CARGO_INCREMENTAL", "1")
        .env("CARGO_TERM_PROGRESS_WHEN", "never")
        .env_remove("CARGO_MANIFEST_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    let out = child.stdout.take().expect("piped");
    let err = child.stderr.take().expect("piped");
    Ok(Build {
        child,
        started: Instant::now(),
        cancelled: false,
        stdout: std::thread::spawn(move || parse_cargo_output(BufReader::new(out), &mapping)),
        stderr: std::thread::spawn(move || {
            let mut s = String::new();
            let _ = BufReader::new(err).read_to_string(&mut s);
            s
        }),
    })
}

/// `cargo check -p <the effects crate>` in the project's workspace: every effect file and `_lib.rs` of the crate,
/// `index.rs` included, whatever a helper map says about who uses what. Diagnostics carry the real files (absolute).
/// `cancelled` is polled while it runs; true kills the check.
pub fn check_crate(project: &Project, cancelled: impl Fn() -> bool) -> std::io::Result<BuildResult> {
    let mut b = spawn_cargo("check", &project.root, &shared_target_dir(&project.root), Arc::new(Mapping { files: Vec::new() }), &["-p", &project.fx_package])?;
    while b.child.try_wait()?.is_none() {
        if cancelled() {
            b.cancel();
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let mut r = b.finish();
    for d in &mut r.diagnostics {
        if let Some(f) = d.file.as_mut().filter(|f| f.is_relative()) {
            *f = project.root.join(&*f);
        }
        if let Some(f) = &d.file {
            d.source = if !f.starts_with(&project.fx_dir) {
                Source::Other
            } else if f.file_name().is_some_and(|n| n == "_lib.rs") {
                Source::Lib
            } else {
                Source::Effect
            };
        }
    }
    Ok(r)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The effect file.
    Effect,
    /// A `_lib.rs` of the effect's folder chain.
    Lib,
    /// Anything else (the engine, a dependency).
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// `error`, `warning`, ...
    pub level: String,
    pub code: Option<String>,
    pub message: String,
    /// The compiler's own rendering (its line numbers are the original's; its paths are the preview crate's).
    pub rendered: String,
    pub source: Source,
    /// The original file, for `Effect` and `Lib`.
    pub file: Option<PathBuf>,
    /// 1-based; 0 when the message has no position.
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    /// The target's name (`pixelfx`, the package of the preview crate).
    pub name: String,
    /// Reused from an earlier build, not compiled again.
    pub fresh: bool,
}

#[derive(Clone, Debug)]
pub struct BuildResult {
    pub success: bool,
    pub cancelled: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub artifacts: Vec<Artifact>,
    pub executable: Option<PathBuf>,
    /// Cargo's own stderr (progress, "could not compile").
    pub stderr: String,
    pub elapsed: Duration,
}

impl BuildResult {
    pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics.iter().filter(|d| d.level.starts_with("error"))
    }
    pub fn first_error(&self) -> Option<&Diagnostic> {
        self.errors().next()
    }
}

struct Parsed {
    diagnostics: Vec<Diagnostic>,
    artifacts: Vec<Artifact>,
    executable: Option<PathBuf>,
    success: bool,
}

fn parse_cargo_output(r: impl BufRead, mapping: &Mapping) -> Parsed {
    let mut p = Parsed { diagnostics: Vec::new(), artifacts: Vec::new(), executable: None, success: false };
    for line in r.lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        match v.get("reason").and_then(Value::as_str) {
            Some("compiler-message") => {
                if let Some(d) = v.get("message").and_then(|m| diagnostic(m, mapping)) {
                    p.diagnostics.push(d);
                }
            }
            Some("compiler-artifact") => {
                let name = v.pointer("/target/name").and_then(Value::as_str).unwrap_or_default().to_string();
                p.artifacts.push(Artifact { name, fresh: v.get("fresh").and_then(Value::as_bool).unwrap_or(false) });
                let bin = v.pointer("/target/kind").and_then(Value::as_array).is_some_and(|k| k.iter().any(|x| x == "bin"));
                if let (true, Some(exe)) = (bin, v.get("executable").and_then(Value::as_str)) {
                    p.executable = Some(PathBuf::from(exe));
                }
            }
            Some("build-finished") => p.success = v.get("success").and_then(Value::as_bool).unwrap_or(false),
            _ => {}
        }
    }
    p
}

fn diagnostic(m: &Value, mapping: &Mapping) -> Option<Diagnostic> {
    let level = m.get("level")?.as_str()?.to_string();
    if level == "failure-note" {
        return None;
    }
    let message = m.get("message")?.as_str()?.to_string();
    let primary = m.get("spans").and_then(Value::as_array).and_then(|s| s.iter().find(|x| x.get("is_primary") == Some(&Value::Bool(true))));
    let n = |s: &Value, k: &str| s.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut d = Diagnostic {
        level,
        code: m.pointer("/code/code").and_then(Value::as_str).map(str::to_string),
        message,
        rendered: m.get("rendered").and_then(Value::as_str).unwrap_or_default().to_string(),
        source: Source::Other,
        file: None,
        line: 0,
        column: 0,
        end_line: 0,
        end_column: 0,
    };
    if let Some(s) = primary {
        let file = s.get("file_name").and_then(Value::as_str).unwrap_or_default();
        (d.line, d.column, d.end_line, d.end_column) = (n(s, "line_start"), n(s, "column_start"), n(s, "line_end"), n(s, "column_end"));
        if let Some((loc, end)) = mapping.map_range(file, n(s, "byte_start"), n(s, "byte_end")) {
            d.source = if mapping.pick(file).is_some_and(|f| f.effect) { Source::Effect } else { Source::Lib };
            (d.file, d.line, d.column, d.end_line, d.end_column) = (Some(loc.path), loc.line, loc.column, end.0, end.1);
        } else {
            d.file = Some(PathBuf::from(file));
        }
    }
    Some(d)
}

/// A running `cargo build`.
pub struct Build {
    child: Child,
    started: Instant,
    cancelled: bool,
    stdout: JoinHandle<Parsed>,
    stderr: JoinHandle<String>,
}

impl Build {
    /// Kill the build (a newer change superseded it). `finish` still returns, with `cancelled` set.
    pub fn cancel(&mut self) {
        self.cancelled = true;
        let _ = self.child.kill();
    }

    /// Wait for the build to end.
    pub fn finish(mut self) -> BuildResult {
        let status = self.child.wait();
        let p = self.stdout.join().unwrap_or(Parsed { diagnostics: Vec::new(), artifacts: Vec::new(), executable: None, success: false });
        let stderr = self.stderr.join().unwrap_or_default();
        BuildResult {
            success: p.success && status.is_ok_and(|s| s.success()) && !self.cancelled,
            cancelled: self.cancelled,
            diagnostics: p.diagnostics,
            artifacts: p.artifacts,
            executable: p.executable,
            stderr,
            elapsed: self.started.elapsed(),
        }
    }
}

/// The outcome of `build_preview`.
#[derive(Debug)]
pub struct PreviewBuild {
    pub preview: Preview,
    pub result: BuildResult,
}

/// Generate and build the preview crate of `entry`. A file that does not compile is a result with diagnostics.
pub fn build_preview(project: &Project, entry: &EffectEntry) -> std::io::Result<PreviewBuild> {
    let preview = generate(project, entry)?;
    let result = preview.spawn_build()?.finish();
    Ok(PreviewBuild { preview, result })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rewritten(id: &str, src: &str) -> String {
        rewrite(src, &ref_rewrites(src, id, Some("pixelfx_effects"))).source
    }

    #[test]
    fn only_chains_leave_the_preview_crate() {
        let src = "use super::lib_::{a, b};\nuse super::super::lib_::c;\nuse crate::fx::fire::fireball;\nuse crate::fx::explosions::small_explosion as blast;\nfixed!(size: [$crate::fx::transitions::lib_::W, $crate::fx::transitions::lib_::H]),\nuse crate::fx::transitions::lib_::W as w;\nuse crate::fx::fire::lib_::{x, y};\nlet x = crate::fx::fire::torch::EFFECT.meta; // not_crate::fx::a::b\nuse crate::fx::fire::{lib_::q, fireball};\n";
        let out = rewritten("fire/torch", src);
        assert_eq!(
            out,
            "use super::lib_::{a, b};\nuse super::super::lib_::c;\nuse pixelfx_effects::fx::fire::fireball;\nuse pixelfx_effects::fx::explosions::small_explosion as blast;\nfixed!(size: [$crate::fx::transitions::lib_::W, $crate::fx::transitions::lib_::H]),\nuse pixelfx_effects::fx::transitions::lib_::W as w;\nuse crate::fx::fire::lib_::{x, y};\nlet x = crate::fx::fire::torch::EFFECT.meta; // not_crate::fx::a::b\nuse crate::fx::fire::{lib_::q}; use pixelfx_effects::fx::fire::{fireball};\n",
            "the effect's own path and its folder's lib_ stay; `transitions::lib_` is another folder's here"
        );
        assert_eq!(src.lines().count(), out.lines().count());
    }

    #[test]
    fn a_grouped_import_is_judged_member_by_member() {
        let src = "use crate::fx::fire::{\n    lib_::q,\n    fireball,\n};\n";
        let out = rewritten("fire/torch", src);
        assert_eq!(out, "use crate::fx::fire::{lib_::q}; use pixelfx_effects::fx::fire::{fireball}\n\n\n;\n");
        assert_eq!(rewritten("fire/torch", "use crate::fx::fire::{fireball, ember};\n"), "use pixelfx_effects::fx::fire::{fireball, ember};\n");
    }

    #[test]
    fn a_crate_is_linked_only_by_a_path_that_starts_at_it() {
        assert!(names_crate("use fx::fx::a::b;", "fx") && names_crate("let _ = fx::fx::a::B;", "fx"));
        assert!(!names_crate("use pixelfx::core::Rng;\nuse crate::fx::a;\n// fx::x\nlet s = \"fx::y\";\n", "fx"));
        assert!(names_crate("fn draw(x: fx::fx::other::Params) {}", "fx"), "a type annotation's colon is not a path separator");
        assert!(!names_crate("let _ = a::fx::b::C;", "fx"));
    }

    #[test]
    fn nested_group_members_are_routed_one_by_one() {
        let src = "use crate::fx::weapons::{guns::{lib_::q, pistol}};\n";
        assert_eq!(
            rewritten("weapons/guns/smg", src),
            "use crate::fx::weapons::{guns::{lib_::q}}; use pixelfx_effects::fx::weapons::{guns::{pistol}};\n"
        );
        let src = "use crate::fx::weapons::{guns::{pistol, rifle}, lib_::z};\n";
        assert_eq!(
            rewritten("weapons/guns/smg", src),
            "use crate::fx::weapons::{lib_::z}; use pixelfx_effects::fx::weapons::{guns::{pistol, rifle}};\n"
        );
    }

    #[test]
    fn split_imports_keep_visibility_and_attributes() {
        let src = "#[allow(unused)]\n#[cfg(all())]\npub(crate) use crate::fx::fire::{lib_::q, fireball};\n";
        assert_eq!(
            rewritten("fire/torch", src),
            "#[allow(unused)]\n#[cfg(all())]\npub(crate) use crate::fx::fire::{lib_::q}; #[allow(unused)] #[cfg(all())] pub(crate) use pixelfx_effects::fx::fire::{fireball};\n"
        );
        assert_eq!(
            rewritten("fire/torch", "pub use crate::fx::fire::{lib_::q, fireball};\n"),
            "pub use crate::fx::fire::{lib_::q}; pub use pixelfx_effects::fx::fire::{fireball};\n"
        );
    }

    #[test]
    fn a_changed_project_lock_reaches_an_existing_preview() {
        let tmp = crate::testutil::Tmp::new("preview-lock");
        let (lock, dir) = (tmp.put("Cargo.lock", "one"), tmp.join("pv"));
        seed_lock(&lock, &dir).unwrap();
        std::fs::write(dir.join("Cargo.lock"), "one+extended-by-cargo").unwrap();
        seed_lock(&lock, &dir).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("Cargo.lock")).unwrap(), "one+extended-by-cargo");
        std::fs::write(&lock, "two").unwrap();
        seed_lock(&lock, &dir).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("Cargo.lock")).unwrap(), "two");
    }

    #[test]
    fn the_libs_of_every_folder_above_the_effect_resolve_as_written() {
        let src = "use crate::fx::weapons::lib_::a;\nuse crate::fx::weapons::guns::lib_::b;\nuse crate::fx::lib_::c;\nuse crate::fx::weapons::knives::lib_::d;\nuse crate::fx::weapons::guns::pistol;\nuse crate::fx::weapons::guns::smg::EFFECT;\nuse crate::fx::weapons::{guns::smg, sword};\n";
        assert_eq!(
            rewritten("weapons/guns/smg", src),
            "use crate::fx::weapons::lib_::a;\nuse crate::fx::weapons::guns::lib_::b;\nuse crate::fx::lib_::c;\nuse pixelfx_effects::fx::weapons::knives::lib_::d;\nuse pixelfx_effects::fx::weapons::guns::pistol;\nuse crate::fx::weapons::guns::smg::EFFECT;\nuse crate::fx::weapons::{guns::smg}; use pixelfx_effects::fx::weapons::{sword};\n",
        );
        // hyphenated names are modules named with underscores
        assert_eq!(rewritten("fire/fire-ring", "use crate::fx::fire::fire_ring::EFFECT;\nuse crate::fx::fire::r#type;\n"), "use crate::fx::fire::fire_ring::EFFECT;\nuse pixelfx_effects::fx::fire::r#type;\n");
        assert!(ref_rewrites(src, "weapons/guns/smg", None).is_empty(), "without a crate to link nothing is rewritten");
    }

    #[test]
    fn the_effects_folders_are_mirrored_with_each_lib_where_inline_modules_put_it() {
        let m = mirror("weapons/guns/smg", &[0, 1, 2]);
        assert_eq!(
            m.source,
            "mod fx {\n    #[path = \"_lib.rs\"]\n    pub mod lib_;\n    pub mod weapons {\n        #[path = \"_lib.rs\"]\n        pub mod lib_;\n        pub mod guns {\n            #[path = \"_lib.rs\"]\n            pub mod lib_;\n            #[path = \"smg.rs\"]\n            pub mod smg;\n        }\n    }\n}\nuse crate::fx::weapons::guns::smg as effect;\n"
        );
        assert_eq!(m.effect_rel, "src/fx/weapons/guns/smg.rs");
        assert_eq!(m.lib_rels, [(0, "src/fx/_lib.rs".to_string()), (1, "src/fx/weapons/_lib.rs".into()), (2, "src/fx/weapons/guns/_lib.rs".into())]);
        let m = mirror("fire/frost-ring", &[]);
        assert_eq!((m.effect_rel.as_str(), m.source.contains("pub mod lib_")), ("src/fx/fire/frost_ring.rs", false));
        assert!(m.source.contains("#[path = \"frost_ring.rs\"]\n        pub mod frost_ring;") && m.source.ends_with("use crate::fx::fire::frost_ring as effect;\n"));
    }

    #[test]
    fn positions_map_back_through_the_rewrites() {
        let src = "use crate::fx::fire::fireball;\nlet bad: u8 = true;\n";
        let ins = rewrite(src, &ref_rewrites(src, "fire/torch", Some("pixelfx_effects")));
        let at = ins.source.find("true").unwrap();
        assert_eq!(ins.to_original(at, false), src.find("true").unwrap());
        // inside the rewritten path it points at the start of the replaced text
        assert_eq!(ins.to_original(ins.source.find("pixelfx_effects").unwrap() + 3, false), 4);
        assert_eq!(line_col(src, src.find("true").unwrap()), (2, 15));
        assert_eq!(byte_of(src, 2, 15), src.find("true").unwrap());
    }

    #[test]
    fn a_manifest_names_the_chain_dependency_only_when_asked() {
        let p = Project::pixelfx(Path::new("/r"));
        let plain = manifest(&p, "studio-a-b", &[]);
        assert!(plain.contains("[workspace]") && plain.contains("path = \"/r\"") && !plain.contains("pixelfx-effects"));
        let fx = p.fx_lib.as_ref().unwrap();
        assert!(manifest(&p, "studio-a-b", &[fx]).contains("pixelfx-effects = { path = \"/r/crates/pixelfx-effects\" }"));
        assert!(plain.contains("opt-level = 2") && plain.contains("[profile.dev.package.\"*\"]\nopt-level = 3"));
    }

    #[test]
    fn a_game_links_its_own_effects_crate_and_engine() {
        let tmp = crate::testutil::Tmp::new("preview-game");
        let game = crate::testutil::game_project(tmp.path(), true);
        let src = "use crate::fx::demo::dot;\n";
        assert_eq!(rewrite(src, &ref_rewrites(src, "demo/linked", Some("game_fx"))).source, "use game_fx::fx::demo::dot;\n");
        let m = manifest(&game, "studio-a-b", &[game.fx_lib.as_ref().unwrap()]);
        assert!(m.contains("pixelfx = { path = \"/engine\" }") && m.contains(&format!("game-fx = {{ path = {:?} }}", tmp.join("fx").display().to_string())), "{m}");
        let entry = EffectEntry { id: "demo/linked".into(), path: tmp.put("e.rs", src), lib_paths: Vec::new(), draft: false };
        let linked = generate(&game, &entry).unwrap();
        assert!(linked.chains && std::fs::read_to_string(linked.dir.join("src/fx/demo/linked.rs")).unwrap().contains("game_fx::fx::demo::dot"));
        let unlinked = generate(&crate::testutil::game_project(tmp.path(), false), &entry).unwrap();
        assert!(!unlinked.chains, "without a library to link, nothing is rewritten");
        assert_eq!(std::fs::read_to_string(unlinked.dir.join("src/fx/demo/linked.rs")).unwrap(), src);
    }
}
