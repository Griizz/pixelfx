//! The preview crate: a generated Cargo crate that holds a copy of one effect file and builds into the runner.
//! Generation, the build (a child `cargo`, killable), and diagnostics mapped back to the original file.

use crate::rewrite::{rewrite, Rewritten, TextEdit};
use crate::scan::EffectEntry;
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

/// How preview-crate positions map back to the original files.
#[derive(Debug)]
struct Mapping {
    effect_path: PathBuf,
    effect_orig: String,
    effect: Rewritten,
    lib_path: Option<PathBuf>,
    lib_orig: String,
    lib: Option<Rewritten>,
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
    fn pick(&self, file: &str) -> Option<(&Path, &str, &Rewritten)> {
        match file {
            "src/effect.rs" => Some((&self.effect_path, &self.effect_orig, &self.effect)),
            "src/lib_.rs" => Some((self.lib_path.as_deref()?, &self.lib_orig, self.lib.as_ref()?)),
            _ => None,
        }
    }

    /// A byte range of a copy to a range of the original file.
    fn map_range(&self, file: &str, start: usize, end: usize) -> Option<(SourceLoc, (usize, usize))> {
        let (path, orig, ins) = self.pick(file)?;
        let (a, b) = (ins.to_original(start, false), ins.to_original(end, true));
        let (line, column) = line_col(orig, a);
        Some((SourceLoc { path: path.to_path_buf(), line, column }, line_col(orig, b.max(a))))
    }

    /// `src/effect.rs:12:5`, a panic location, to the original file.
    fn map_location(&self, loc: &str) -> Option<SourceLoc> {
        let mut it = loc.rsplitn(3, ':');
        let col: usize = it.next()?.parse().ok()?;
        let line: usize = it.next()?.parse().ok()?;
        let file = it.next()?;
        let (_, _, ins) = self.pick(file)?;
        let b = byte_of(&ins.source, line, col);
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

/// Same-line replacements that point an effect file's references at the preview crate's layout.
fn ref_rewrites(src: &str) -> Vec<TextEdit> {
    let mut out = Vec::new();
    let mut find = |from: &str, to: &str, skip: &dyn Fn(&str, usize) -> bool| {
        for (i, _) in src.match_indices(from) {
            if !skip(src, i) {
                out.push(TextEdit { span: i..i + from.len(), text: to.to_string() });
            }
        }
    };
    let ident_before = |s: &str, i: usize| s[..i].chars().next_back().is_some_and(|c| c == '$' || c == '_' || c.is_alphanumeric());
    find("super::lib_", "crate::lib_", &|s, i| s[..i].chars().next_back().is_some_and(|c| c == '_' || c.is_alphanumeric()));
    find("$crate::fx::transitions::lib_::", "$crate::lib_::", &|_, _| false);
    // a chain: `crate::fx::fire::fireball`; `$crate::fx::..` is handled above
    find("crate::fx::", "pixelfx_effects::fx::", &|s, i| ident_before(s, i));
    out.sort_by_key(|e| e.span.start);
    out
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

fn manifest(repo: &Path, package: &str, chains: bool) -> String {
    let root = repo.display().to_string();
    let mut s = format!(
        "[package]\nname = {package:?}\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n\
         # its own workspace: Cargo would otherwise find the repository's above target/\n[workspace]\n\n\
         [dependencies]\npixelfx = {{ path = {root:?} }}\nserde_json = \"1\"\n"
    );
    if chains {
        s.push_str(&format!("pixelfx-effects = {{ path = {:?} }}\n", format!("{root}/crates/pixelfx-effects")));
    }
    // the profile of the registry build (no overflow checks, no debug assertions) with a cheaper optimiser
    s.push_str("\n[profile.dev]\nopt-level = 2\ndebug = false\ndebug-assertions = false\noverflow-checks = false\nincremental = true\n\n[profile.dev.package.\"*\"]\nopt-level = 3\n");
    s
}

/// Write (or refresh) the preview crate of `entry` under `<repo>/target/studio/<category>/<name>/`. Files whose
/// content is unchanged are not touched, so Cargo's incremental state survives.
pub fn generate(repo: &Path, entry: &EffectEntry) -> std::io::Result<Preview> {
    let effect_orig = std::fs::read_to_string(&entry.path)?;
    let lib_orig = match &entry.lib_path {
        Some(p) => std::fs::read_to_string(p)?,
        None => String::new(),
    };
    let effect = rewrite(&effect_orig, &ref_rewrites(&effect_orig));
    let lib = entry.lib_path.as_ref().map(|_| rewrite(&lib_orig, &ref_rewrites(&lib_orig)));
    let chains = effect.source.contains("pixelfx_effects::") || lib.as_ref().is_some_and(|l| l.source.contains("pixelfx_effects::"));

    let dir = studio_dir(repo).join(&entry.id);
    let package = package_name(&entry.id);
    let src = dir.join("src");
    write_if_changed(&dir.join("Cargo.toml"), &manifest(repo, &package, chains))?;
    if !dir.join("Cargo.lock").exists() {
        if let Ok(lock) = std::fs::read(repo.join("Cargo.lock")) {
            std::fs::write(dir.join("Cargo.lock"), lock)?;
        }
    }
    write_if_changed(&src.join("effect.rs"), &effect.source)?;
    if let Some(l) = &lib {
        write_if_changed(&src.join("lib_.rs"), &l.source)?;
    }
    let main = RUNNER_TEMPLATE.replace("@PROTOCOL@", PROTOCOL_PATH).replace("@LIB_MOD@", if lib.is_some() { "mod lib_;" } else { "" });
    write_if_changed(&src.join("main.rs"), &main)?;

    Ok(Preview {
        dir,
        package,
        target_dir: shared_target_dir(repo),
        chains,
        mapping: Arc::new(Mapping { effect_path: entry.path.clone(), effect_orig, effect, lib_path: entry.lib_path.clone(), lib_orig, lib }),
    })
}

impl Preview {
    /// A panic's `src/effect.rs:12:5` as the original file's position.
    pub fn map_location(&self, loc: &str) -> Option<SourceLoc> {
        self.mapping.map_location(loc)
    }

    /// Start `cargo build` of the crate. The child can be killed with `Build::cancel`; Cargo releases its lock when
    /// the process dies.
    pub fn spawn_build(&self) -> std::io::Result<Build> {
        let mut cmd = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        cmd.args(["build", "--message-format=json", "--offline"])
            .current_dir(&self.dir)
            .env("CARGO_TARGET_DIR", &self.target_dir)
            .env("CARGO_TERM_PROGRESS_WHEN", "never")
            .env_remove("CARGO_MANIFEST_DIR")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn()?;
        let out = child.stdout.take().expect("piped");
        let err = child.stderr.take().expect("piped");
        let mapping = self.mapping.clone();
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The effect file.
    Effect,
    /// The category's `_lib.rs`.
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
            d.source = if file == "src/effect.rs" { Source::Effect } else { Source::Lib };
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
pub fn build_preview(repo: &Path, entry: &EffectEntry) -> std::io::Result<PreviewBuild> {
    let preview = generate(repo, entry)?;
    let result = preview.spawn_build()?.finish();
    Ok(PreviewBuild { preview, result })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rewritten(src: &str) -> String {
        rewrite(src, &ref_rewrites(src)).source
    }

    #[test]
    fn references_are_pointed_at_the_preview_crate_on_the_same_line() {
        let src = "use super::lib_::{a, b};\nuse crate::fx::fire::fireball;\nuse crate::fx::explosions::small_explosion as blast;\nfixed!(size: [$crate::fx::transitions::lib_::W, $crate::fx::transitions::lib_::H]),\nlet x = super::lib_::W; // not_super::lib_\n";
        let out = rewritten(src);
        assert_eq!(
            out,
            "use crate::lib_::{a, b};\nuse pixelfx_effects::fx::fire::fireball;\nuse pixelfx_effects::fx::explosions::small_explosion as blast;\nfixed!(size: [$crate::lib_::W, $crate::lib_::H]),\nlet x = crate::lib_::W; // not_super::lib_\n"
        );
        assert_eq!(src.lines().count(), out.lines().count());
    }

    #[test]
    fn positions_map_back_through_the_rewrites() {
        let src = "use crate::fx::fire::fireball;\nlet bad: u8 = true;\n";
        let ins = rewrite(src, &ref_rewrites(src));
        let at = ins.source.find("true").unwrap();
        assert_eq!(ins.to_original(at, false), src.find("true").unwrap());
        // inside the rewritten path it points at the start of the replaced text
        assert_eq!(ins.to_original(ins.source.find("pixelfx_effects").unwrap() + 3, false), 4);
        assert_eq!(line_col(src, src.find("true").unwrap()), (2, 15));
        assert_eq!(byte_of(src, 2, 15), src.find("true").unwrap());
    }

    #[test]
    fn a_manifest_names_the_chain_dependency_only_when_asked() {
        let repo = Path::new("/r");
        let plain = manifest(repo, "studio-a-b", false);
        assert!(plain.contains("[workspace]") && plain.contains("path = \"/r\"") && !plain.contains("pixelfx-effects"));
        assert!(manifest(repo, "studio-a-b", true).contains("pixelfx-effects = { path = \"/r/crates/pixelfx-effects\" }"));
        assert!(plain.contains("opt-level = 2") && plain.contains("[profile.dev.package.\"*\"]\nopt-level = 3"));
    }
}
