//! Review the pixels a change moved, against a git revision: the on-demand replacement for pinned goldens.
//!
//!   pixelfx review                       every effect, against `git merge-base HEAD main`
//!   pixelfx review --base v0.3.1 fire    the fire effects, against a tag
//!   pixelfx review --base HEAD~3 --jobs 4 "magic/portal*"
//!
//! The base revision lives in ONE detached worktree, `target/review/base`, created when missing and moved with
//! `git checkout --detach <sha>` (the files that differ get new mtimes, so cargo rebuilds exactly those); its CLI is
//! built in release (into `target/review/target`) and the current tree is built the same way, so the result never
//! depends on how review was started. Effect ids are the union of both trees' `src/fx` files: an effect only in the
//! base is reported as removed, one only in the current tree as new. Each effect present in both runs
//! `render <id> --sheet --flat`, `render <id> --sheet`, `render <id> --seed 7 --sheet --flat` and, when a built
//! binary says it has an act (its flat render JSON holds `meta.pixelfx.act`), `act <id> --sheet` with both binaries,
//! each in its own sandbox under `target/review/run/{old,new}/<case>/`; an act on one side only is a change. The
//! decoded pixels of every PNG, the file set, the other files' bytes and the exit codes are compared, for the default
//! look and options at the default seed and seed 7 (not every option or seed).
//!
//! Every changed image gets a contact sheet, old | new | diff, in `records/review/`, listed by
//! `records/review/index.html`. Exit 0 when the review ran and every case did, 2 when it ran but a case failed (a
//! side exited non-zero or wrote no files), 1 when it could not run or on a usage error.

use super::fxlib::{all_ids, all_ids_in, pjoin, resolve, root, Canvas, LABEL};
use super::png::decode_png;
use pixelfx::core::js::json_parse;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const USAGE: &str = "usage: pixelfx review [--base <rev>] [--jobs N] [patterns...]";

struct Args {
    base: Option<String>,
    jobs: usize,
    patterns: Vec<String>,
}

fn parse(args: &[String]) -> Option<Args> {
    let mut out = Args { base: None, jobs: std::thread::available_parallelism().map_or(1, |n| n.get()), patterns: Vec::new() };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--base" => out.base = Some(it.next()?.clone()),
            "--jobs" => out.jobs = it.next()?.parse().ok().filter(|&n| n > 0)?,
            f if f.starts_with("--") => return None,
            p => out.patterns.push(p.to_string()),
        }
    }
    Some(out)
}

pub fn run(args: &[String]) -> i32 {
    let Some(args) = parse(args) else {
        eprintln!("{USAGE}");
        return 1;
    };
    match review(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("review: {e}");
            1
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Cases

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Layered,
    Flat,
    Seed,
    ActSheet,
}

/// The non-default seed of the seed case.
const SEED: &str = "7";

#[derive(Clone)]
struct Case {
    id: String,
    kind: Kind,
}

impl Case {
    fn slug(&self) -> String {
        let kind = match self.kind {
            Kind::Layered => "render",
            Kind::Flat => "render-flat",
            Kind::Seed => "render-seed-flat",
            Kind::ActSheet => "actsheet",
        };
        format!("{kind}__{}", self.id.replace('/', "__"))
    }
    fn label(&self) -> String {
        match self.kind {
            Kind::Layered => format!("render {}", self.id),
            Kind::Flat => format!("render --flat {}", self.id),
            Kind::Seed => format!("render --seed {SEED} --flat {}", self.id),
            Kind::ActSheet => format!("act {}", self.id),
        }
    }
    fn args(&self, out: &Path) -> Vec<String> {
        let render = |extra: &[&str]| {
            let mut a = vec!["render".to_string(), self.id.clone(), "--sheet".into(), "--out".into(), out.to_string_lossy().into_owned()];
            a.extend(extra.iter().map(|s| s.to_string()));
            a
        };
        match self.kind {
            Kind::ActSheet => vec!["act".to_string(), self.id.clone(), "--sheet".into()],
            Kind::Layered => render(&[]),
            Kind::Flat => render(&["--flat"]),
            Kind::Seed => render(&["--seed", SEED, "--flat"]),
        }
    }
    /// The directory of a sandbox holding what the case wrote, which its files are named relative to.
    fn outputs(&self, dir: &Path) -> PathBuf {
        match self.kind {
            Kind::ActSheet => dir.join("root/records/act"),
            _ => dir.join("out").join(&self.id),
        }
    }
}

/// `*` globs a pattern's `*`s (any run of characters); without one, the whole id.
fn glob(pat: &str, s: &str) -> bool {
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return pat == s;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if s.len() < first.len() + last.len() || !s.starts_with(first) || !s.ends_with(last) {
        return false;
    }
    let mut rest = &s[first.len()..s.len() - last.len()];
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

/// A pattern as written (`fire/` names the category like `fire`; an `.rs` path under `fx` names its id).
fn pattern_id(p: &str, cwd: &Path, fx: &Path) -> String {
    let p = p.trim_end_matches('/');
    if let Some(stem) = p.strip_suffix(".rs") {
        if let Ok(rel) = cwd.join(stem).strip_prefix(fx) {
            return rel.to_string_lossy().into_owned();
        }
    }
    p.to_string()
}

struct Selection {
    ids: Vec<String>,
    /// patterns that match no effect in either tree
    unmatched: Vec<String>,
}

/// The effects to review: every id of either tree, or those the patterns (exact id, category, glob) name in either
/// tree, so that an effect removed since the base can still be asked for. Sorted when there are no patterns, else in
/// pattern order, without duplicates.
fn select_ids(pats: &[String], head: &[String], base: &[String]) -> Selection {
    let all: BTreeSet<&String> = head.iter().chain(base).collect();
    if pats.is_empty() {
        return Selection { ids: all.into_iter().cloned().collect(), unmatched: Vec::new() };
    }
    let (mut ids, mut unmatched): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for p in pats {
        let hits: Vec<&&String> = all.iter().filter(|id| **id == p || id.starts_with(&format!("{p}/")) || glob(p, id)).collect();
        if hits.is_empty() {
            unmatched.push(p.clone());
        }
        for h in hits {
            if !ids.contains(h) {
                ids.push((*h).clone());
            }
        }
    }
    Selection { ids, unmatched }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Presence {
    Both,
    OnlyOld,
    OnlyNew,
}

fn presence(id: &str, head: &[String], base: &[String]) -> Presence {
    match (head.iter().any(|h| h == id), base.iter().any(|b| b == id)) {
        (true, false) => Presence::OnlyNew,
        (false, true) => Presence::OnlyOld,
        _ => Presence::Both,
    }
}

/// Whether a flat render's JSON says the effect has an act: `meta.pixelfx.act`. None when it is no JSON.
fn has_act(json: &[u8]) -> Option<bool> {
    let j = json_parse(std::str::from_utf8(json).ok()?).ok()?;
    Some(j.get("meta").and_then(|m| m.get("pixelfx")).and_then(|p| p.get("act")).is_some())
}

#[derive(Debug, PartialEq)]
enum ActPlan {
    /// no act on either side
    Skip,
    /// render the act with both binaries and compare
    Compare,
    OnlyOld,
    OnlyNew,
}

/// What each built binary said (`has_act` of its render; None when it said nothing): an act on one side only is
/// itself the change; when a side is silent and the other has one, both run so the failure shows.
fn act_plan(old: Option<bool>, new: Option<bool>) -> ActPlan {
    match (old, new) {
        (Some(true), Some(true)) => ActPlan::Compare,
        (Some(true), Some(false)) => ActPlan::OnlyOld,
        (Some(false), Some(true)) => ActPlan::OnlyNew,
        (Some(true), None) | (None, Some(true)) => ActPlan::Compare,
        _ => ActPlan::Skip,
    }
}

// ---------------------------------------------------------------------------------------------------------
// Comparison

pub struct Image {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

impl Image {
    fn decode(buf: &[u8]) -> Option<Image> {
        decode_png(buf).ok().map(|(w, h, rgba)| Image { w, h, rgba })
    }
}

/// The pixel at (x, y); outside the image it is transparent, so images of two sizes compare on one grid.
fn at(img: Option<&Image>, x: usize, y: usize) -> [u8; 4] {
    match img {
        Some(i) if x < i.w && y < i.h => i.rgba[(y * i.w + x) * 4..][..4].try_into().unwrap(),
        _ => [0; 4],
    }
}

/// Pixels that differ between the images laid on one grid of the larger size.
fn changed_pixels(old: Option<&Image>, new: Option<&Image>) -> usize {
    let w = old.map_or(0, |i| i.w).max(new.map_or(0, |i| i.w));
    let h = old.map_or(0, |i| i.h).max(new.map_or(0, |i| i.h));
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| at(old, x, y) != at(new, x, y)).count()
}

#[derive(Debug, PartialEq)]
pub enum What {
    /// only the old side wrote it
    Removed,
    /// only the new side wrote it
    Added,
    Size { old: (usize, usize), new: (usize, usize) },
    /// same size, this many pixels differ
    Pixels(usize),
    /// not a decodable PNG pair, and the bytes differ
    Bytes,
}

#[derive(Debug, PartialEq)]
pub struct Change {
    pub file: String,
    pub what: What,
}

impl Change {
    fn describe(&self) -> String {
        let f = &self.file;
        match &self.what {
            What::Removed => format!("{f} missing in new"),
            What::Added => format!("{f} only in new"),
            What::Size { old, new } => format!("{f} size {}x{} -> {}x{}", old.0, old.1, new.0, new.1),
            What::Pixels(n) => format!("{f} {n} px"),
            What::Bytes => format!("{f} differs"),
        }
    }
    /// Whether both sides' PNG can be laid out in a contact sheet.
    fn is_image(&self) -> bool {
        self.file.ends_with(".png") && self.what != What::Bytes
    }
}

type Files = BTreeMap<String, Vec<u8>>;

/// How two runs' output files differ. A PNG differs by decoded RGBA, not by encoding; any other file by bytes.
fn diff_files(old: &Files, new: &Files) -> Vec<Change> {
    let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    let mut out = Vec::new();
    for name in names {
        let what = match (old.get(name), new.get(name)) {
            (Some(_), None) => What::Removed,
            (None, Some(_)) => What::Added,
            (Some(a), Some(b)) if a == b => continue,
            (Some(a), Some(b)) => {
                let imgs = if name.ends_with(".png") { Image::decode(a).zip(Image::decode(b)) } else { None };
                let Some((a, b)) = imgs else {
                    out.push(Change { file: name.clone(), what: What::Bytes });
                    continue;
                };
                if (a.w, a.h) != (b.w, b.h) {
                    What::Size { old: (a.w, a.h), new: (b.w, b.h) }
                } else {
                    match changed_pixels(Some(&a), Some(&b)) {
                        0 => continue,
                        n => What::Pixels(n),
                    }
                }
            }
            (None, None) => unreachable!(),
        };
        out.push(Change { file: name.clone(), what });
    }
    out
}

// ---------------------------------------------------------------------------------------------------------
// Contact sheets: old | new | diff

const PAD: usize = 8;
const TITLE: usize = 18;
/// the longer side of a panel is scaled up towards this many pixels, by at most MAX_K
const READABLE: usize = 480;
const MAX_K: usize = 8;
const HIGHLIGHT: [u8; 3] = [255, 0, 255];
/// where a changed pixel is under 3 screen pixels, the ring around it is marked too, so it can be found
const HALO: [u8; 3] = [120, 0, 120];

pub struct Layout {
    /// upscale factor
    pub k: usize,
    /// panel size in image pixels: the larger of the two images each way
    pub pw: usize,
    pub ph: usize,
    pub width: usize,
    pub height: usize,
    /// top of the panels
    pub y: usize,
    /// left of the old, new and diff panels
    pub xs: [usize; 3],
}

pub fn layout(old: (usize, usize), new: (usize, usize)) -> Layout {
    let (pw, ph) = (old.0.max(new.0).max(1), old.1.max(new.1).max(1));
    let k = (READABLE / pw.max(ph)).clamp(1, MAX_K);
    let (cw, ch) = (pw * k, ph * k);
    Layout { k, pw, ph, width: PAD + 3 * (cw + PAD), height: PAD + TITLE + ch + PAD, y: PAD + TITLE, xs: [PAD, 2 * PAD + cw, 3 * PAD + 2 * cw] }
}

fn backdrop(x: usize, y: usize) -> [u8; 3] {
    if (x / 8 + y / 8).is_multiple_of(2) {
        [34, 32, 44]
    } else {
        [24, 22, 32]
    }
}

fn over(src: [u8; 4], bg: [u8; 3]) -> [u8; 3] {
    let a = src[3] as u32;
    [0, 1, 2].map(|c| ((src[c] as u32 * a + bg[c] as u32 * (255 - a) + 127) / 255) as u8)
}

/// One panel's pixels (RGBA, `pw*k` wide): `pixel(x, y)` for each source pixel, upscaled, on the checker.
fn panel(l: &Layout, pixel: impl Fn(usize, usize) -> Option<[u8; 3]>, shade: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
    let (cw, ch) = (l.pw * l.k, l.ph * l.k);
    let mut out = Vec::with_capacity(cw * ch * 4);
    for y in 0..ch {
        for x in 0..cw {
            let (sx, sy) = (x / l.k, y / l.k);
            let rgb = pixel(sx, sy).unwrap_or_else(|| {
                let s = shade(sx, sy);
                over(s, backdrop(x, y))
            });
            out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    out
}

/// The old | new | diff sheet of two versions of one image (either may be missing): panels padded to the larger
/// size on a checker, the diff a dimmed copy with every changed pixel in magenta.
pub fn contact_sheet(old: Option<&Image>, new: Option<&Image>, old_title: &str, new_title: &str) -> (Canvas, Layout) {
    let size = |i: Option<&Image>| i.map_or((0, 0), |i| (i.w, i.h));
    let l = layout(size(old), size(new));
    let mut c = Canvas::new(l.width, l.height, [12, 11, 16, 255]);
    let n = changed_pixels(old, new);
    let titles = [old_title.to_string(), new_title.to_string(), format!("diff {n} px")];
    let side = |img: Option<&Image>| panel(&l, |_, _| None, |x, y| at(img, x, y));
    let changed = |x: usize, y: usize| at(old, x, y) != at(new, x, y);
    let ring = usize::from(l.k < 3);
    let diff = panel(
        &l,
        |x, y| {
            if changed(x, y) {
                return Some(HIGHLIGHT);
            }
            let near = (y.saturating_sub(ring)..=y + ring).any(|yy| (x.saturating_sub(ring)..=x + ring).any(|xx| changed(xx, yy)));
            near.then_some(HALO).filter(|_| ring > 0)
        },
        |x, y| {
            let p = at(new.or(old), x, y);
            // dimmed: the unchanged picture stays recognisable without competing with the highlight
            [p[0] / 3, p[1] / 3, p[2] / 3, p[3]]
        },
    );
    let (cw, ch) = (l.pw * l.k, l.ph * l.k);
    for (i, (px, title)) in [side(old), side(new), diff].iter().zip(&titles).enumerate() {
        c.text(title, l.xs[i] as i64, PAD as i64, 2, LABEL);
        c.put(px, cw, ch, l.xs[i], l.y);
    }
    (c, l)
}

// ---------------------------------------------------------------------------------------------------------
// Running

struct Run {
    /// None when the process was killed by a signal
    exit: Option<i32>,
    stderr: String,
    files: Files,
}

fn first_line(s: &str) -> &str {
    s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim()
}

fn walk(base: &Path, dir: &Path, out: &mut Files) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(base, &p, out);
        } else if let Ok(bytes) = fs::read(&p) {
            out.insert(p.strip_prefix(base).unwrap().to_string_lossy().into_owned(), bytes);
        }
    }
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}
#[cfg(not(unix))]
fn link(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("review needs symlinks (unix)"))
}

/// Run one case with `bin` in a fresh sandbox `dir`: its root holds a link to the tree's `crates` (where the CLI
/// looks the effects up) and gets the act's `records/`, `out/` gets render's.
fn run_side(bin: &Path, tree: &Path, dir: &Path, case: &Case) -> Result<Run, String> {
    let io = |e: std::io::Error| format!("{}: {e}", dir.display());
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir.join("root")).map_err(io)?;
    link(&tree.join("crates"), &dir.join("root/crates")).map_err(io)?;
    let res = Command::new(bin)
        .args(case.args(&dir.join("out")))
        .current_dir(dir)
        .env("PIXELFX_ROOT", dir.join("root"))
        .output()
        .map_err(|e| format!("{}: {e}", bin.display()))?;
    let mut files = Files::new();
    let base = case.outputs(dir);
    walk(&base, &base, &mut files);
    Ok(Run { exit: res.status.code(), stderr: String::from_utf8_lossy(&res.stderr).into_owned(), files })
}

struct Sheet {
    file: String,
    caption: String,
}

struct Outcome {
    label: String,
    /// what differs between the sides
    notes: Vec<String>,
    /// what went wrong on either side: a non-zero exit or no files written
    failures: Vec<String>,
    sheets: Vec<Sheet>,
}

impl Outcome {
    fn new(label: String) -> Outcome {
        Outcome { label, notes: Vec::new(), failures: Vec::new(), sheets: Vec::new() }
    }
}

struct Sides<'a> {
    old_bin: &'a Path,
    old_tree: &'a Path,
    new_bin: &'a Path,
    new_tree: &'a Path,
    run: &'a Path,
    sheets: &'a Path,
    old_sha: &'a str,
}

fn exit_text(e: Option<i32>) -> String {
    e.map_or("killed".into(), |c| c.to_string())
}

struct Verdict {
    notes: Vec<String>,
    failures: Vec<String>,
    changes: Vec<Change>,
}

/// How two runs of one case compare: a side that exited non-zero or wrote no files failed; differing exit codes
/// are a change; with both exiting 0 the files are compared.
fn judge(old: &Run, new: &Run) -> Verdict {
    let mut v = Verdict { notes: Vec::new(), failures: Vec::new(), changes: Vec::new() };
    for (side, r) in [("old", old), ("new", new)] {
        if r.exit != Some(0) {
            v.failures.push(format!("{side} exit {}: {}", exit_text(r.exit), first_line(&r.stderr)));
        } else if r.files.is_empty() {
            v.failures.push(format!("{side} wrote no files"));
        }
    }
    if old.exit != new.exit {
        let why = if old.exit == Some(0) { first_line(&new.stderr) } else { first_line(&old.stderr) };
        let side = if old.exit == Some(0) { "new" } else { "old" };
        v.notes.push(format!("exit {} -> {} ({side}: {why})", exit_text(old.exit), exit_text(new.exit)));
    } else if old.exit == Some(0) {
        v.changes = diff_files(&old.files, &new.files);
        v.notes = v.changes.iter().map(Change::describe).collect();
    }
    v
}

/// Run one case with both binaries and compare. Also what each said about the effect's act (flat case only).
fn review_case(s: &Sides, case: &Case) -> Result<(Outcome, [Option<bool>; 2]), String> {
    let slug = case.slug();
    let (old_dir, new_dir) = (s.run.join("old").join(&slug), s.run.join("new").join(&slug));
    let old = run_side(s.old_bin, s.old_tree, &old_dir, case)?;
    let new = run_side(s.new_bin, s.new_tree, &new_dir, case)?;
    let mut out = Outcome::new(case.label());
    let v = judge(&old, &new);
    out.notes = v.notes;
    out.failures = v.failures;
    for ch in v.changes.iter().filter(|c| c.is_image()) {
        let (a, b) = (old.files.get(&ch.file).and_then(|f| Image::decode(f)), new.files.get(&ch.file).and_then(|f| Image::decode(f)));
        let stem = ch.file.trim_end_matches(".png").replace('/', "__");
        let file = format!("{slug}--{stem}.png");
        let (sheet, _) = contact_sheet(a.as_ref(), b.as_ref(), &format!("old {}", &s.old_sha[..10]), "new");
        fs::create_dir_all(s.sheets).and_then(|_| fs::write(s.sheets.join(&file), sheet.png())).map_err(|e| format!("{file}: {e}"))?;
        out.sheets.push(Sheet { file, caption: format!("{}: {}", out.label, ch.describe()) });
    }
    if out.notes.is_empty() && out.failures.is_empty() {
        let _ = fs::remove_dir_all(&old_dir);
        let _ = fs::remove_dir_all(&new_dir);
    }
    let acts = if case.kind == Kind::Flat {
        let key = format!("{}.json", case.id.rsplit('/').next().unwrap_or(""));
        let say = |r: &Run| r.files.get(&key).and_then(|j| has_act(j));
        [say(&old), say(&new)]
    } else {
        [None, None]
    };
    Ok((out, acts))
}

struct Effect {
    outcomes: Vec<Outcome>,
    acts: usize,
}

/// All cases of one effect. One present in a single tree is just reported; an act is run when a binary has one.
fn review_effect(s: &Sides, id: &str, presence: Presence) -> Result<Effect, String> {
    let only = |what: &str| {
        let mut o = Outcome::new(format!("effect {id}"));
        o.notes.push(what.into());
        Effect { outcomes: vec![o], acts: 0 }
    };
    match presence {
        Presence::OnlyOld => return Ok(only("only in old (removed or renamed)")),
        Presence::OnlyNew => return Ok(only("only in new")),
        Presence::Both => {}
    }
    let case = |kind| Case { id: id.to_string(), kind };
    let (flat, [old_act, new_act]) = review_case(s, &case(Kind::Flat))?;
    let mut out = Effect { outcomes: vec![flat], acts: 0 };
    for kind in [Kind::Layered, Kind::Seed] {
        out.outcomes.push(review_case(s, &case(kind))?.0);
    }
    match act_plan(old_act, new_act) {
        ActPlan::Skip => {}
        ActPlan::Compare => {
            out.acts = 1;
            out.outcomes.push(review_case(s, &case(Kind::ActSheet))?.0);
        }
        ActPlan::OnlyOld | ActPlan::OnlyNew => {
            let side = if act_plan(old_act, new_act) == ActPlan::OnlyOld { "old" } else { "new" };
            let mut o = Outcome::new(case(Kind::ActSheet).label());
            o.notes.push(format!("act only in {side}"));
            out.outcomes.push(o);
        }
    }
    Ok(out)
}

/// The lines to print for the outcomes, changes then failures per case.
fn report_lines(outcomes: &[Outcome]) -> Vec<String> {
    let mut out = Vec::new();
    for o in outcomes {
        if !o.notes.is_empty() {
            out.push(format!("changed {}: {}", o.label, o.notes.join("; ")));
        }
        if !o.failures.is_empty() {
            out.push(format!("failed {}: {}", o.label, o.failures.join("; ")));
        }
    }
    out
}

/// The summary line and the exit code: 2 when any case failed on either side, else 0.
fn summarize(outcomes: &[Outcome], effects: usize, acts: usize) -> (String, i32) {
    let changed = outcomes.iter().filter(|o| !o.notes.is_empty()).count();
    let failed = outcomes.iter().filter(|o| !o.failures.is_empty()).count();
    let tail = if failed > 0 { format!("; {failed} failed") } else { String::new() };
    (format!("{effects} effects, {acts} acts compared; {changed} changed{tail}"), if failed > 0 { 2 } else { 0 })
}

/// Comparing a revision with a clean checkout of itself compares nothing.
fn nothing_to_compare(base: &str, head: &str, porcelain: &str) -> bool {
    base == head && porcelain.trim().is_empty()
}

// ---------------------------------------------------------------------------------------------------------
// git and cargo

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!("git {}: {}", args.join(" "), first_line(&String::from_utf8_lossy(&out.stderr))))
    }
}

fn base_sha(root: &Path, base: Option<&str>) -> Result<String, String> {
    match base {
        Some(rev) => git(root, &["rev-parse", "--verify", &format!("{rev}^{{commit}}")]),
        None => git(root, &["merge-base", "HEAD", "main"]).map_err(|e| format!("{e} (name a base with --base <rev>)")),
    }
}

/// Whether `dir` is a worktree (its own top level) of the repository at `root`, and not a plain directory that
/// merely lies inside some repository.
fn is_worktree_of(root: &Path, dir: &Path) -> bool {
    let canon = |p: &str| fs::canonicalize(p).ok();
    let top = git(dir, &["rev-parse", "--show-toplevel"]).ok().and_then(|t| canon(&t));
    let common = |d: &Path| git(d, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok().and_then(|c| canon(&c));
    top.is_some() && top == fs::canonicalize(dir).ok() && common(dir).is_some() && common(dir) == common(root)
}

/// `dir` as a detached worktree of `sha`: created when missing, moved by `git checkout --detach` when it is one
/// (so the files that change get new mtimes), recreated when it is something else.
fn base_worktree(root: &Path, dir: &Path, sha: &str) -> Result<(), String> {
    if dir.exists() {
        if is_worktree_of(root, dir) {
            return git(dir, &["checkout", "--force", "--detach", sha]).map(|_| ());
        }
        fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let _ = git(root, &["worktree", "prune"]);
    git(root, &["worktree", "add", "--detach", &dir.to_string_lossy(), sha]).map(|_| ())
}

/// Remove the per-revision worktrees `base-<sha>` earlier versions left in `work`.
fn remove_legacy(root: &Path, work: &Path) {
    let Ok(rd) = fs::read_dir(work) else { return };
    for e in rd.flatten() {
        if e.file_name().to_string_lossy().starts_with("base-") {
            let p = e.path();
            if git(root, &["worktree", "remove", "--force", &p.to_string_lossy()]).is_err() {
                let _ = fs::remove_dir_all(&p);
            }
        }
    }
    let _ = git(root, &["worktree", "prune"]);
}

/// `cargo build --release` of the CLI in `dir`; the binary lands in `<target>/release/pixelfx`.
fn build(dir: &Path, target: &Path) -> Result<PathBuf, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(&cargo)
        .args(["build", "--release", "-p", "pixelfx-effects", "--bin", "pixelfx"])
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", target)
        .status()
        .map_err(|e| format!("{}: {e}", cargo.to_string_lossy()))?;
    if !status.success() {
        return Err(format!("building {} failed ({status})", dir.display()));
    }
    Ok(target.join("release/pixelfx"))
}

// ---------------------------------------------------------------------------------------------------------

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn index_html(old_sha: &str, base: Option<&str>, sheets: &[&Sheet]) -> String {
    let rev = base.map_or(String::new(), |r| format!(" ({})", escape(r)));
    let mut h = format!(
        "<!doctype html>\n<meta charset=\"utf-8\">\n<title>pixelfx review</title>\n<style>body{{background:#0c0b10;color:#c8c4d6;font:14px sans-serif;margin:16px}}figure{{margin:0 0 24px}}img{{max-width:100%;image-rendering:pixelated}}figcaption{{margin-bottom:6px}}</style>\n<h1>pixelfx review</h1>\n<p>old: {}{rev}; new: working tree. {} changed images, each old | new | diff.</p>\n",
        escape(old_sha),
        sheets.len()
    );
    for s in sheets {
        h.push_str(&format!("<figure><figcaption>{}</figcaption><img src=\"{}\"></figure>\n", escape(&s.caption), escape(&s.file)));
    }
    h
}

fn review(args: &Args) -> Result<i32, String> {
    let root = PathBuf::from(root());
    let work = root.join("target/review");
    let sha = base_sha(&root, args.base.as_deref())?;
    eprintln!("review: base {sha}");
    if nothing_to_compare(&sha, &git(&root, &["rev-parse", "HEAD"])?, &git(&root, &["status", "--porcelain"])?) {
        eprintln!("review: base is HEAD and the tree is clean: nothing to compare");
    }
    remove_legacy(&root, &work);
    let old_tree = work.join("base");
    base_worktree(&root, &old_tree, &sha)?;

    let fx = |tree: &Path| tree.join("crates/pixelfx-effects/src/fx");
    let (head_ids, base_ids) = (all_ids(), all_ids_in(&fx(&old_tree).to_string_lossy()));
    let cwd = std::env::current_dir().unwrap_or_default();
    let pats: Vec<String> = args.patterns.iter().map(|p| pattern_id(p, &cwd, &fx(&root))).filter(|p| !p.is_empty()).collect();
    let sel = select_ids(&pats, &head_ids, &base_ids);
    for p in &sel.unmatched {
        eprintln!("no effect matches {p}");
    }
    if sel.ids.is_empty() {
        eprintln!("review: no effects to compare");
        return Ok(1);
    }
    let ids = sel.ids;

    let old_bin = build(&old_tree, &work.join("target"))?;
    let new_target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |t| PathBuf::from(resolve(&t.to_string_lossy())));
    let new_bin = build(&root, &new_target)?;
    eprintln!("review: old binary {} (base {})", old_bin.display(), &sha[..10]);
    eprintln!("review: new binary {}", new_bin.display());

    let sheets_dir = PathBuf::from(pjoin(&[&root.to_string_lossy(), "records", "review"]));
    let run_dir = work.join("run");
    let _ = fs::remove_dir_all(&run_dir);
    let _ = fs::remove_dir_all(&sheets_dir);
    for d in [&sheets_dir, &run_dir] {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }

    eprintln!("review: {} effects on {} jobs", ids.len(), args.jobs);
    let sides = Sides { old_bin: &old_bin, old_tree: &old_tree, new_bin: &new_bin, new_tree: &root, run: &run_dir, sheets: &sheets_dir, old_sha: &sha };
    let next = AtomicUsize::new(0);
    let results: Vec<Mutex<Option<Result<Effect, String>>>> = ids.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..args.jobs.min(ids.len()) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(id) = ids.get(i) else { break };
                *results[i].lock().unwrap() = Some(review_effect(&sides, id, presence(id, &head_ids, &base_ids)));
            });
        }
    });

    let effects: Vec<Effect> = results.into_iter().map(|r| r.into_inner().unwrap().expect("every effect ran")).collect::<Result<_, _>>()?;
    let acts = effects.iter().map(|e| e.acts).sum();
    let outcomes: Vec<Outcome> = effects.into_iter().flat_map(|e| e.outcomes).collect();
    for l in report_lines(&outcomes) {
        println!("{l}");
    }
    let sheets: Vec<&Sheet> = outcomes.iter().flat_map(|o| o.sheets.iter()).collect();
    if !sheets.is_empty() {
        let index = sheets_dir.join("index.html");
        fs::write(&index, index_html(&sha, args.base.as_deref(), &sheets)).map_err(|e| format!("{}: {e}", index.display()))?;
        println!("contact sheets: {}", index.display());
    }
    let (line, code) = summarize(&outcomes, ids.len(), acts);
    println!("{line}");
    let _ = fs::remove_dir_all(&run_dir);
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::super::png::encode_png;
    use super::*;

    fn png(w: usize, h: usize, px: &[(usize, usize, [u8; 4])]) -> Vec<u8> {
        let mut rgba = vec![0u8; w * h * 4];
        for &(x, y, c) in px {
            rgba[(y * w + x) * 4..][..4].copy_from_slice(&c);
        }
        encode_png(w, h, &rgba)
    }

    fn files(list: &[(&str, Vec<u8>)]) -> Files {
        list.iter().map(|(n, b)| (n.to_string(), b.clone())).collect()
    }

    const RED: [u8; 4] = [255, 0, 0, 255];

    #[test]
    fn identical_outputs_do_not_differ() {
        let f = files(&[("a.png", png(4, 4, &[(1, 1, RED)])), ("a.json", b"{}".to_vec())]);
        assert_eq!(diff_files(&f, &f.clone()), vec![]);
    }

    #[test]
    fn one_changed_pixel_is_counted_and_named() {
        let old = files(&[("a.png", png(4, 4, &[(1, 1, RED)]))]);
        let new = files(&[("a.png", png(4, 4, &[(1, 1, RED), (3, 0, RED)]))]);
        assert_eq!(diff_files(&old, &new), vec![Change { file: "a.png".into(), what: What::Pixels(1) }]);
    }

    #[test]
    fn a_new_encoding_of_the_same_pixels_is_not_a_change() {
        // same pixels, bytes made different by an extra ancillary chunk after IEND
        let a = png(4, 4, &[(1, 1, RED)]);
        let mut b = a.clone();
        b.extend_from_slice(&[0, 0, 0, 0, b't', b'E', b'X', b't', 0, 0, 0, 0]);
        assert_ne!(a, b);
        assert_eq!(diff_files(&files(&[("a.png", a)]), &files(&[("a.png", b)])), vec![]);
    }

    #[test]
    fn a_different_size_is_a_change_even_with_the_same_visible_pixels() {
        let old = files(&[("a.png", png(4, 4, &[(1, 1, RED)]))]);
        let new = files(&[("a.png", png(5, 4, &[(1, 1, RED)]))]);
        let got = diff_files(&old, &new);
        assert_eq!(got, vec![Change { file: "a.png".into(), what: What::Size { old: (4, 4), new: (5, 4) } }]);
        assert_eq!(got[0].describe(), "a.png size 4x4 -> 5x4");
    }

    #[test]
    fn missing_and_extra_files_are_changes() {
        let old = files(&[("gone.png", png(1, 1, &[])), ("kept.json", b"1".to_vec())]);
        let new = files(&[("kept.json", b"1".to_vec()), ("new.png", png(1, 1, &[]))]);
        assert_eq!(
            diff_files(&old, &new),
            vec![Change { file: "gone.png".into(), what: What::Removed }, Change { file: "new.png".into(), what: What::Added }]
        );
    }

    #[test]
    fn other_files_differ_by_bytes() {
        let old = files(&[("a.json", b"{\"n\":1}".to_vec())]);
        let new = files(&[("a.json", b"{\"n\":2}".to_vec())]);
        assert_eq!(diff_files(&old, &new), vec![Change { file: "a.json".into(), what: What::Bytes }]);
    }

    #[test]
    fn layout_pads_both_images_to_the_larger_size_and_scales_to_readable() {
        let l = layout((10, 4), (6, 8));
        assert_eq!((l.pw, l.ph), (10, 8), "the larger width of one and the larger height of the other");
        assert_eq!(l.k, 8, "480 / 10 is 48, capped at 8");
        let cw = 10 * 8;
        assert_eq!(l.xs, [PAD, 2 * PAD + cw, 3 * PAD + 2 * cw]);
        assert_eq!(l.width, 4 * PAD + 3 * cw, "three panels with a pad before each and after the last");
        assert_eq!(l.height, PAD + TITLE + 8 * 8 + PAD);
        assert_eq!(layout((400, 100), (400, 100)).k, 1, "a big image is not scaled");
        assert_eq!(layout((0, 0), (3, 3)).pw, 3, "a missing side is as large as the other");
    }

    #[test]
    fn the_diff_panel_marks_exactly_the_changed_pixels() {
        let a = Image::decode(&png(4, 3, &[(1, 1, RED)])).unwrap();
        let b = Image::decode(&png(4, 3, &[(1, 1, RED), (2, 2, [0, 255, 0, 255])])).unwrap();
        let (sheet, l) = contact_sheet(Some(&a), Some(&b), "old", "new");
        assert_eq!((sheet.w, sheet.h), (l.width, l.height));
        let px = |panel: usize, x: usize, y: usize| {
            let (sx, sy) = (l.xs[panel] + x * l.k, l.y + y * l.k);
            let i = (sy * sheet.w + sx) * 4;
            sheet.data[i..i + 3].to_vec()
        };
        assert_eq!(px(2, 2, 2), HIGHLIGHT.to_vec(), "changed pixel is highlighted in the diff");
        assert_ne!(px(2, 1, 1), HIGHLIGHT.to_vec(), "unchanged pixel is not");
        assert_eq!(px(1, 2, 2), vec![0, 255, 0], "the new panel shows the new pixel");
        assert_ne!(px(0, 2, 2), vec![0, 255, 0], "the old panel does not");
    }

    #[test]
    fn a_changed_pixel_on_a_small_scale_gets_a_ring_to_find_it_by() {
        let mut big = vec![0u8; 300 * 300 * 4];
        let a = Image { w: 300, h: 300, rgba: big.clone() };
        big[(150 * 300 + 150) * 4..][..4].copy_from_slice(&RED);
        let b = Image { w: 300, h: 300, rgba: big };
        let (sheet, l) = contact_sheet(Some(&a), Some(&b), "old", "new");
        assert_eq!(l.k, 1);
        let px = |x: usize, y: usize| sheet.data[((l.y + y) * sheet.w + l.xs[2] + x) * 4..][..3].to_vec();
        assert_eq!(px(150, 150), HIGHLIGHT.to_vec());
        assert_eq!(px(151, 149), HALO.to_vec());
        assert_ne!(px(153, 150), HALO.to_vec());
        assert_ne!(px(153, 150), HIGHLIGHT.to_vec());
    }

    #[test]
    fn a_missing_side_shows_everything_as_changed() {
        let a = Image::decode(&png(2, 2, &[(0, 0, RED)])).unwrap();
        assert_eq!(changed_pixels(Some(&a), None), 1, "only drawn pixels differ from the transparent side");
        let (sheet, l) = contact_sheet(Some(&a), None, "old", "new");
        let i = (l.y * sheet.w + l.xs[2]) * 4;
        assert_eq!(sheet.data[i..i + 3], HIGHLIGHT);
    }

    #[test]
    fn arguments() {
        let a = |v: &[&str]| parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let ok = a(&["--base", "v1", "--jobs", "3", "fire/", "ice"]).unwrap();
        assert_eq!((ok.base.as_deref(), ok.jobs, ok.patterns.len()), (Some("v1"), 3, 2));
        assert!(a(&[]).is_some_and(|x| x.base.is_none() && x.jobs >= 1));
        for bad in [&["--bogus"][..], &["--base"], &["--jobs"], &["--jobs", "0"], &["--jobs", "x"]] {
            assert!(a(bad).is_none(), "{bad:?}");
        }
    }

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn ids_are_the_union_of_both_trees_so_a_removed_effect_is_still_reviewed() {
        let (head, base) = (ids(&["fire/torch", "ice/new"]), ids(&["fire/candle", "fire/torch"]));
        let all = select_ids(&[], &head, &base);
        assert_eq!(all.ids, ids(&["fire/candle", "fire/torch", "ice/new"]));
        let fire = select_ids(&ids(&["fire", "fire/candle", "melee/*", "ice/n*"]), &head, &base);
        assert_eq!(fire.ids, ids(&["fire/candle", "fire/torch", "ice/new"]), "a category and an exact id of a removed effect, no duplicates");
        assert_eq!(fire.unmatched, ids(&["melee/*"]));
        assert_eq!(presence("fire/candle", &head, &base), Presence::OnlyOld);
        assert_eq!(presence("ice/new", &head, &base), Presence::OnlyNew);
        assert_eq!(presence("fire/torch", &head, &base), Presence::Both);
    }

    #[test]
    fn patterns_name_a_category_a_glob_or_an_rs_path() {
        let fx = Path::new("/r/fx");
        assert_eq!(pattern_id("fire/", Path::new("/x"), fx), "fire");
        assert_eq!(pattern_id("fire/torch.rs", Path::new("/r/fx"), fx), "fire/torch");
        assert_eq!(pattern_id("/r/fx/ice/new.rs", Path::new("/x"), fx), "ice/new");
        assert!(glob("*torch*", "fire/torch") && glob("impacts/hit-*", "impacts/hit-spark") && !glob("hit-*", "impacts/hit-spark"));
    }

    #[test]
    fn an_act_is_decided_by_what_each_binary_wrote() {
        let with = br#"{"meta":{"pixelfx":{"id":"a","act":{"hit":0.5}}}}"#;
        let without = br#"{"meta":{"pixelfx":{"id":"a","name":"act"}}}"#;
        assert_eq!((has_act(with), has_act(without), has_act(b"nope")), (Some(true), Some(false), None));
        assert_eq!(act_plan(Some(true), Some(true)), ActPlan::Compare);
        assert_eq!(act_plan(Some(false), Some(false)), ActPlan::Skip);
        assert_eq!(act_plan(Some(true), Some(false)), ActPlan::OnlyOld, "an act the new build lost");
        assert_eq!(act_plan(Some(false), Some(true)), ActPlan::OnlyNew, "an act the new build gained");
        assert_eq!(act_plan(None, Some(true)), ActPlan::Compare, "a silent side still runs, so its failure shows");
        assert_eq!(act_plan(None, None), ActPlan::Skip);
    }

    fn run_of(exit: i32, stderr: &str, f: &[(&str, &[u8])]) -> Run {
        Run { exit: Some(exit), stderr: stderr.into(), files: f.iter().map(|(n, b)| (n.to_string(), b.to_vec())).collect() }
    }

    #[test]
    fn a_side_that_wrote_nothing_or_failed_is_a_failure_not_a_pass() {
        let ok = run_of(0, "", &[("a.json", b"1")]);
        assert!(judge(&ok, &run_of(0, "", &[("a.json", b"1")])).failures.is_empty());
        let empty = judge(&ok, &run_of(0, "", &[]));
        assert_eq!(empty.failures, ["new wrote no files"]);
        assert_eq!(empty.notes, ["a.json missing in new"], "and the missing file is a change");
        let both = judge(&run_of(0, "", &[]), &run_of(0, "", &[]));
        assert_eq!(both.failures.len(), 2);
        let broke = judge(&ok, &run_of(1, "\nboom\nmore", &[]));
        assert_eq!(broke.failures, ["new exit 1: boom"]);
        assert_eq!(broke.notes, ["exit 0 -> 1 (new: boom)"]);
        let alike = judge(&run_of(1, "x", &[]), &run_of(1, "x", &[]));
        assert!(alike.notes.is_empty() && alike.failures.len() == 2, "failing alike is no change but still fails");
    }

    #[test]
    fn failures_decide_the_exit_code_and_changes_do_not() {
        let changed = Outcome { notes: vec!["a.png 3 px".into()], ..Outcome::new("render x".into()) };
        assert_eq!(summarize(&[changed], 1, 0), ("1 effects, 0 acts compared; 1 changed".into(), 0));
        let failed = Outcome { failures: vec!["new wrote no files".into()], ..Outcome::new("act y".into()) };
        let same = Outcome::new("render y".into());
        let (line, code) = summarize(&[same, failed], 1, 1);
        assert_eq!((line.as_str(), code), ("1 effects, 1 acts compared; 0 changed; 1 failed", 2));
        let both = Outcome { notes: vec!["exit 0 -> 1 (new: boom)".into()], failures: vec!["new exit 1: boom".into()], ..Outcome::new("render z".into()) };
        assert_eq!(report_lines(&[both]), ["changed render z: exit 0 -> 1 (new: boom)", "failed render z: new exit 1: boom"]);
    }

    #[test]
    fn a_clean_tree_at_the_base_has_nothing_to_compare() {
        assert!(nothing_to_compare("abc", "abc", "\n"));
        assert!(!nothing_to_compare("abc", "abc", " M src/x.rs\n"));
        assert!(!nothing_to_compare("abc", "def", ""));
    }

    fn sh(dir: &Path, args: &[&str]) -> String {
        let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"];
        all.extend_from_slice(args);
        git(dir, &all).unwrap()
    }

    #[test]
    fn the_base_worktree_is_created_reused_moved_and_recreated_when_it_is_not_one() {
        let tmp = std::env::temp_dir().join(format!("pfx-review-wt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let repo = tmp.join("repo");
        fs::create_dir_all(&repo).unwrap();
        sh(&repo, &["init", "-q"]);
        let commit = |text: &str| {
            fs::write(repo.join("x.txt"), text).unwrap();
            sh(&repo, &["add", "x.txt"]);
            sh(&repo, &["commit", "-q", "-m", text]);
            sh(&repo, &["rev-parse", "HEAD"])
        };
        let (a, b) = (commit("one"), commit("two"));
        let dir = repo.join("target/review/base");
        let at = |sha: &str| {
            base_worktree(&repo, &dir, sha).unwrap();
            assert_eq!(git(&dir, &["rev-parse", "HEAD"]).unwrap(), sha);
            fs::read_to_string(dir.join("x.txt")).unwrap()
        };
        assert_eq!(at(&a), "one", "created");
        assert!(is_worktree_of(&repo, &dir));
        assert_eq!(at(&a), "one", "reused");
        assert_eq!(at(&b), "two", "moved forward in the same worktree");
        assert_eq!(at(&a), "one", "and back: the file is rewritten, so cargo sees a new mtime");
        assert_eq!(sh(&repo, &["worktree", "list"]).lines().count(), 2, "one worktree besides the repo, however often the base changed");

        // a plain directory inside the repository is not a worktree, though git answers for the repository there
        let plain = repo.join("target/review/plain");
        fs::create_dir_all(&plain).unwrap();
        assert!(!is_worktree_of(&repo, &plain));
        base_worktree(&repo, &plain, &b).unwrap();
        assert!(is_worktree_of(&repo, &plain));
        assert_eq!(fs::read_to_string(plain.join("x.txt")).unwrap(), "two");

        // legacy per-revision worktrees are removed
        let legacy = repo.join("target/review/base-0123456789");
        sh(&repo, &["worktree", "add", "--detach", &legacy.to_string_lossy(), &a]);
        remove_legacy(&repo, &repo.join("target/review"));
        assert!(!legacy.exists());
        assert!(!sh(&repo, &["worktree", "list"]).contains("base-0123456789"));
        let _ = fs::remove_dir_all(&tmp);
    }
}
