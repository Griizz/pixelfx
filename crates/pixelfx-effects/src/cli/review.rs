//! Review the pixels a change moved, against a git revision: the on-demand replacement for pinned goldens.
//!
//!   pixelfx review                       every effect, against `git merge-base HEAD main`
//!   pixelfx review --base v0.3.1 fire    the fire effects, against a tag
//!   pixelfx review --base HEAD~3 --jobs 4 "magic/portal*"
//!   pixelfx review --aligned fire        after a canvas change: is the old frame rect still pixel-identical?
//!   pixelfx review --canvas --base <pre-crop rev>   the same against a base whose sheets are whole canvases
//!
//! The base revision lives in ONE detached worktree, `target/review/base`, created when missing and moved with
//! `git checkout --detach <sha>` (the files that differ get new mtimes, so cargo rebuilds exactly those); its CLI is
//! built in release (into `target/review/target`) and the current tree is built the same way, so the result never
//! depends on how review was started. Effect ids are the union of both trees' `src/fx` files: an effect only in the
//! base is reported as removed, one only in the current tree as new. Each effect present in both runs
//! `render <id> --sheet --flat`, `render <id> --sheet`, `render <id> --seed 7 --sheet --flat` (seed 8, 9, ... when
//! either tree's effect has that as its default seed) and, when a built binary says it has an act (its flat render
//! JSON holds `meta.pixelfx.act`), `act <id> --sheet` with both binaries, each in its own sandbox under
//! `target/review/run/{old,new}/<case>/`; an act on one side only is a change. The decoded pixels of every PNG, the
//! file set, the other files' bytes and the exit codes are compared, for the default look and options at the default
//! seed and seed 7 (not every option or seed). A pattern that matches no effect is an error (exit 1); a base equal
//! to a clean (tracked files) HEAD is said on the summary line.
//!
//! Every changed image gets a contact sheet, old | new | diff, in `records/review/`, listed by
//! `records/review/index.html`. Exit 0 when the review ran and every case did, 2 when it ran but a case failed (a
//! side exited non-zero or wrote no files), 1 when it could not run or on a usage error.
//!
//! `--aligned` compares sheets by frame instead of as images: each side's JSON (`frameSize`, `pivot`, `frames`,
//! `columns`) cuts its sheet (which must be exactly that grid) into frames and the old frame is laid on the new one
//! with the pivots on each other. The old rect is the old frame (on a cropped base: the drawn box plus its 1px
//! margin). Where a JSON's grid differs between the sides, EVERY PNG of it is aligned, changed or not. A case is
//! `identical inside old rect` when every old-rect pixel is equal; the JSON change goes with it only when all PNGs
//! of the JSON are, else it stays and names its keys. New pixels outside the rect beyond an edge the old sheet was
//! not cut at (its outermost row/column is empty in every frame and layer) are new drawing: a change. Beyond edges
//! it was cut at they are growth: counted, with a contact sheet, no change. The summary reads
//! `K changed (D differ inside old rect ...); A aligned-identical; G grown beyond cut edges only`, A counting only
//! cases with nothing else changed. A different frame count or an unalignable pivot are changes;
//! `contact.png`/`layers.png` have no frame data and are only noted (`preview resized`). Contact sheets lay both
//! sides on the union of the old and new frame cell, so what the picture shows is what was counted.
//!
//! `--canvas` (implies `--aligned`) is for a base whose canvas was smaller than the new one: that canvas clipped what
//! was drawn at its edges, which its sheet need not show (it is cropped to the drawn box, or an act frame with its 6 px
//! pad around the canvas). The old rect is therefore the old canvas itself, recovered from the base build: its size from
//! `list`, its place from matching its whole-canvas contact sheet against the cropped flat sheet (`canvas_rel`). New
//! pixels inside it are changes; a new pixel outside it is growth only where the old frame is transparent, so an act
//! sheet (the canvas plus actor, dummy and a pad) is compared whole. An effect whose canvas cannot be recovered is
//! reported, not guessed, once a sheet of it changed.
//! Only one review runs per tree at a time (`target/review/lock`).

use super::fxlib::{all_ids, all_ids_in, pjoin, resolve, root, Canvas, LABEL};
use super::png::decode_png;
use pixelfx::core::js::{json_parse, Json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const USAGE: &str = "usage: pixelfx review [--base <rev>] [--jobs N] [--aligned | --canvas] [patterns...]";

/// How sheets are compared: as images, by frame with the pivots on each other (`--aligned`), or by frame with the
/// old canvas (`--canvas`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Plain,
    Aligned,
    Canvas,
}

impl Mode {
    fn aligned(self) -> bool {
        self != Mode::Plain
    }
}

struct Args {
    base: Option<String>,
    jobs: usize,
    mode: Mode,
    patterns: Vec<String>,
}

fn parse(args: &[String]) -> Option<Args> {
    let mut out = Args { base: None, jobs: std::thread::available_parallelism().map_or(1, |n| n.get()), mode: Mode::Plain, patterns: Vec::new() };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--base" => out.base = Some(it.next()?.clone()),
            "--aligned" if out.mode == Mode::Plain => out.mode = Mode::Aligned,
            "--aligned" => {}
            "--canvas" => out.mode = Mode::Canvas,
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

/// The seed of the seed case, unless an effect has it as its default: then the next one.
const SEED: u64 = 7;

/// The default `"seed"` of an effect from the options literal of its source, if it has one.
fn default_seed(src: &str) -> Option<u64> {
    let rest = &src[src.find("\"seed\":")? + "\"seed\":".len()..];
    let digits: String = rest.trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The default seed of effect `id` in the tree at `tree`.
fn default_seed_of(tree: &Path, id: &str) -> Option<u64> {
    fs::read_to_string(tree.join("crates/pixelfx-effects/src/fx").join(format!("{id}.rs"))).ok().and_then(|s| default_seed(&s))
}

/// The seed to render the seed case with: `SEED`, or the first one after it that no side has as its default (the
/// case must differ from the default render).
fn alt_seed(defaults: &[Option<u64>]) -> String {
    (SEED..).find(|s| !defaults.contains(&Some(*s))).unwrap_or(SEED).to_string()
}

#[derive(Clone)]
struct Case {
    id: String,
    kind: Kind,
    seed: String,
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
            Kind::Seed => format!("render --seed {} --flat {}", self.seed, self.id),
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
            Kind::Seed => render(&["--seed", &self.seed, "--flat"]),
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
    /// aligned by pivot: every pixel inside the old frame rect is equal; `outside` non-transparent new pixels lie
    /// beyond it, all beyond edges the old sheet was cut at; `margins` are the new frame's left, top, right, bottom
    /// extents around the old rect
    Inside { outside: usize, old: (usize, usize), new: (usize, usize), margins: [i64; 4] },
    /// aligned by pivot: this many pixels inside the old frame rect differ, the first in this frame; `delta` is the
    /// largest difference in any channel (alpha included), `bbox` the left, top, right, bottom of the differing
    /// pixels in old-frame coordinates, over all frames
    InsidePixels { px: usize, frame: usize, delta: u8, bbox: [usize; 4] },
    /// aligned by pivot, inside the old rect equal: this many new pixels lie beyond an edge the old sheet was not
    /// cut at (its outermost row or column is empty in every frame), the first in this frame; `bbox` is their left,
    /// top, right, bottom in old-frame coordinates (negative: before the frame)
    Beyond { px: usize, frame: usize, bbox: [i64; 4] },
    /// the sheets hold different numbers of frames
    Frames { old: usize, new: usize },
    /// the sheets cannot be laid on one another (fractional pivot shift, or an image not matching its JSON)
    Unaligned(String),
    /// a contact.png / layers.png preview, which has no frame data to align
    Preview { resized: bool },
    /// aligned review: a JSON that differs in these keys (dotted paths; `(missing)` on a side without it)
    JsonKeys(Vec<String>),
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
            What::Inside { outside, old, new, margins: [l, t, r, b] } => {
                format!("{f} identical inside old rect (frame {}x{} -> {}x{}, margins l{l} t{t} r{r} b{b}; {outside} new px outside the old canvas or beyond cut edges)", old.0, old.1, new.0, new.1)
            }
            What::InsidePixels { px, frame, delta, bbox: [l, t, r, b] } => {
                format!("{f} pixels differ inside old rect ({px} px, first in frame {frame}, max channel delta {delta}, x{l}..{r} y{t}..{b})")
            }
            What::Beyond { px, frame, bbox: [l, t, r, b] } => {
                format!("{f} {px} new px beyond an edge the old sheet was not cut at (first in frame {frame}, x{l}..{r} y{t}..{b} of the old frame)")
            }
            What::Frames { old, new } => format!("{f} frame count {old} -> {new}"),
            What::Unaligned(why) => format!("{f} cannot be aligned: {why}"),
            What::Preview { resized } => format!("{f} preview {}", if *resized { "resized" } else { "changed" }),
            What::JsonKeys(keys) => format!("{f} differs in {}", keys.join(", ")),
        }
    }
    /// Whether both sides' PNG can be laid out in a contact sheet.
    fn is_image(&self) -> bool {
        self.file.ends_with(".png")
            && matches!(
                self.what,
                What::Removed | What::Added | What::Size { .. } | What::Pixels(_) | What::InsidePixels { .. } | What::Beyond { .. } | What::Frames { .. } | What::Unaligned(_)
            )
    }
    /// What an aligned review reports without counting the case as changed: the old rect is intact, or a preview.
    fn is_info(&self) -> bool {
        matches!(self.what, What::Inside { .. } | What::Preview { .. })
    }
    /// Aligned review, info only: the new sheet shows more than the old one could (beyond edges it was cut at).
    fn is_growth(&self) -> bool {
        matches!(self.what, What::Inside { outside, .. } if outside > 0)
    }
    /// Whether an aligned review found the old rect changed (or could not tell).
    fn is_misaligned(&self) -> bool {
        matches!(self.what, What::InsidePixels { .. } | What::Frames { .. } | What::Unaligned(_))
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
// Aligned comparison: old frame rect against the same rect of the new frame, by pivot

/// How a sprite sheet is cut into frames, from its JSON (`meta.pixelfx`): `frameSize`, `pivot`, `frames`, `columns`.
#[derive(Debug, Clone, PartialEq)]
struct Grid {
    w: usize,
    h: usize,
    pivot: (f64, f64),
    n: usize,
    cols: usize,
}

fn grid_of(json: &[u8]) -> Option<Grid> {
    let j = json_parse(std::str::from_utf8(json).ok()?).ok()?;
    let p = j.get("meta")?.get("pixelfx")?;
    let pair = |k: &str| {
        let a = p.get(k)?.as_array()?;
        Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))
    };
    let count = |k: &str| p.get(k)?.as_f64().filter(|v| *v >= 0.0 && v.fract() == 0.0).map(|v| v as usize);
    let ((w, h), pivot) = (pair("frameSize")?, pair("pivot")?);
    let (w, h) = ((w >= 1.0 && w.fract() == 0.0).then_some(w as usize)?, (h >= 1.0 && h.fract() == 0.0).then_some(h as usize)?);
    let (n, cols) = (count("frames")?, count("columns")?);
    (cols > 0).then_some(Grid { w, h, pivot, n, cols })
}

/// The pixel at (x, y) of an image known to be big enough.
fn px_at(img: &Image, x: usize, y: usize) -> [u8; 4] {
    img.rgba[(y * img.w + x) * 4..][..4].try_into().unwrap()
}

/// Whether the image is exactly the sheet its grid describes: `cols` (at most `n`) frames wide, `ceil(n / cols)` high.
fn matches_grid(img: &Image, g: &Grid) -> bool {
    g.n > 0 && img.w == g.cols.min(g.n) * g.w && img.h == g.n.div_ceil(g.cols) * g.h
}

/// Which edges (left, top, right, bottom) the old sheets were cut at: an outermost row or column of a frame holds a
/// pixel in some frame of some of the sheets (the layer sheets of one JSON share its grid). A drawing cropped to its
/// box plus a 1px margin has none: nothing it drew was cut.
fn cut_sides(sheets: &[&Image], g: &Grid) -> [bool; 4] {
    let mut cut = [false; 4];
    for img in sheets.iter().filter(|i| matches_grid(i, g)) {
        for i in 0..g.n {
            let (ox, oy) = ((i % g.cols) * g.w, (i / g.cols) * g.h);
            for y in 0..g.h {
                for x in 0..g.w {
                    let edge = [x == 0, y == 0, x + 1 == g.w, y + 1 == g.h];
                    if edge.contains(&true) && px_at(img, ox + x, oy + y)[3] != 0 {
                        for (c, e) in cut.iter_mut().zip(edge) {
                            *c |= e;
                        }
                    }
                }
            }
        }
    }
    cut
}

/// Lay each old frame on the new frame with the same pivot and compare: the old frame rect must be equal pixel
/// for pixel (what the new frame lacks of it counts as transparent). The new pixels beyond the rect are counted: those
/// beyond only edges the old sheet was cut at (`cut`: left, top, right, bottom) are what the bigger frame can show
/// now, those beyond an edge it was not cut at are new drawing. `canvas`, the old canvas in the old frame's
/// coordinates (`Mode::Canvas`): a new pixel outside it where the old frame is transparent is also growth.
fn align(old: &Image, og: &Grid, new: &Image, ng: &Grid, cut: [bool; 4], canvas: Option<CanvasRect>) -> What {
    if og.n != ng.n {
        return What::Frames { old: og.n, new: ng.n };
    }
    if !matches_grid(old, og) || !matches_grid(new, ng) {
        return What::Unaligned("image does not match its JSON's frame grid".into());
    }
    let (fx, fy) = (ng.pivot.0 - og.pivot.0, ng.pivot.1 - og.pivot.1);
    if fx.fract() != 0.0 || fy.fract() != 0.0 {
        return What::Unaligned(format!("pivot moves by a fraction ({fx}, {fy})"));
    }
    let (dx, dy) = (fx as i64, fy as i64);
    let (mut diff, mut first, mut grown) = (0, None, 0);
    let (mut delta, mut bbox) = (0u8, [usize::MAX, usize::MAX, 0, 0]);
    let (mut beyond, mut first_beyond, mut bb) = (0, None, [i64::MAX, i64::MAX, i64::MIN, i64::MIN]);
    for i in 0..og.n {
        let (ox, oy) = ((i % og.cols) * og.w, (i / og.cols) * og.h);
        let (nx, ny) = ((i % ng.cols) * ng.w, (i / ng.cols) * ng.h);
        for y in 0..og.h {
            for x in 0..og.w {
                let (tx, ty) = (x as i64 + dx, y as i64 + dy);
                let inside = tx >= 0 && ty >= 0 && (tx as usize) < ng.w && (ty as usize) < ng.h;
                let there = if inside { px_at(new, nx + tx as usize, ny + ty as usize) } else { [0; 4] };
                let was = px_at(old, ox + x, oy + y);
                let outside_canvas = canvas.is_some_and(|c| x < c[0] || y < c[1] || x >= c[2] || y >= c[3]);
                if outside_canvas && was[3] == 0 && there[3] != 0 {
                    grown += 1;
                    continue;
                }
                if was != there {
                    diff += 1;
                    first.get_or_insert(i);
                    delta = delta.max(was.iter().zip(there).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0));
                    bbox = [bbox[0].min(x), bbox[1].min(y), bbox[2].max(x), bbox[3].max(y)];
                }
            }
        }
        for y in 0..ng.h {
            for x in 0..ng.w {
                let (sx, sy) = (x as i64 - dx, y as i64 - dy);
                let (left, top, right, bottom) = (sx < 0, sy < 0, sx >= og.w as i64, sy >= og.h as i64);
                if !(left || top || right || bottom) || px_at(new, nx + x, ny + y)[3] == 0 {
                    continue;
                }
                if (left && !cut[0]) || (top && !cut[1]) || (right && !cut[2]) || (bottom && !cut[3]) {
                    beyond += 1;
                    first_beyond.get_or_insert(i);
                    bb = [bb[0].min(sx), bb[1].min(sy), bb[2].max(sx), bb[3].max(sy)];
                } else {
                    grown += 1;
                }
            }
        }
    }
    if let Some(frame) = first {
        return What::InsidePixels { px: diff, frame, delta, bbox };
    }
    if let Some(frame) = first_beyond {
        return What::Beyond { px: beyond, frame, bbox: bb };
    }
    What::Inside { outside: grown, old: (og.w, og.h), new: (ng.w, ng.h), margins: [dx, dy, ng.w as i64 - og.w as i64 - dx, ng.h as i64 - og.h as i64 - dy] }
}

/// The JSON of the sheet PNG `png`: `<stem>.json`, or without the layer suffix of `<name>.<layer>.png`; an emission
/// sheet `<name>.<layer>.emit.png` has the grid of its layer's.
fn json_name(files: &Files, png: &str) -> Option<String> {
    let stem = png.strip_suffix(".png")?;
    let stem = stem.strip_suffix(".emit").unwrap_or(stem);
    let layerless = stem.rsplit_once('.').map(|(s, _)| s);
    [Some(stem), layerless].into_iter().flatten().map(|s| format!("{s}.json")).find(|j| files.contains_key(j))
}

/// The grid of the sheet PNG `png`, from its JSON.
fn grid_for(files: &Files, png: &str) -> Option<Grid> {
    json_name(files, png).and_then(|j| grid_of(&files[&j]))
}

/// The dotted paths at which two JSON documents differ (an array or scalar is one leaf; a key on one side only
/// reads `(missing in old|new)`), not counting the top-level frame list.
fn json_delta(a: &Json, b: &Json) -> Vec<String> {
    fn get<'a>(m: &'a [(String, Json)], k: &str) -> Option<&'a Json> {
        m.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    fn walk(path: &str, a: Option<&Json>, b: Option<&Json>, out: &mut Vec<String>) {
        match (a, b) {
            (Some(Json::Obj(x)), Some(Json::Obj(y))) => {
                let keys: BTreeSet<&String> = x.iter().chain(y.iter()).map(|(k, _)| k).collect();
                for k in keys {
                    let p = if path.is_empty() { k.to_string() } else { format!("{path}.{k}") };
                    walk(&p, get(x, k), get(y, k), out);
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    out.push(path.to_string());
                }
            }
            (Some(_), None) => out.push(format!("{path} (missing in new)")),
            (None, Some(_)) => out.push(format!("{path} (missing in old)")),
            (None, None) => {}
        }
    }
    let mut out = Vec::new();
    walk("", Some(a), Some(b), &mut out);
    out.retain(|p| p != "frames");
    out
}

/// Whether a path of `json_delta` is what a bigger frame changes: the sheet size, `frameSize`, `pivot`, `columns`.
fn is_frame_data(path: &str) -> bool {
    let p = path.split(' ').next().unwrap_or("");
    p.starts_with("meta.size") || ["meta.pixelfx.frameSize", "meta.pixelfx.pivot", "meta.pixelfx.columns"].contains(&p)
}

fn is_preview(file: &str) -> bool {
    file == "contact.png" || file == "layers.png"
}

/// The old canvas of a look relative to its origin (which is the sheets' pivot): its left, top, right and bottom.
type CanvasRel = [f64; 4];

/// The old canvas inside the grid `on_canvas` cuts: its left, top, right (exclusive) and bottom (exclusive).
type CanvasRect = [usize; 4];

/// The old sheet laid out as the frame and the canvas together: every frame is the bounding box of the old frame and
/// the old canvas (what the sheet lacks of the canvas, its crop having cut only empty pixels away, is transparent;
/// what the frame shows outside the canvas, such as an act's actor, dummy and debris, is kept), the pivot moved with
/// it; also the canvas in that grid. None when the rect is not whole pixels or the sheet is not its grid.
fn on_canvas(old: &Image, og: &Grid, rel: CanvasRel) -> Option<(Image, Grid, CanvasRect)> {
    if !matches_grid(old, og) || rel.iter().chain([&og.pivot.0, &og.pivot.1]).any(|v| v.fract() != 0.0) {
        return None;
    }
    let (cx0, cy0) = ((og.pivot.0 + rel[0]) as i64, (og.pivot.1 + rel[1]) as i64);
    let (cx1, cy1) = ((og.pivot.0 + rel[2]) as i64, (og.pivot.1 + rel[3]) as i64);
    if cx1 <= cx0 || cy1 <= cy0 {
        return None;
    }
    let (x0, y0, x1, y1) = (cx0.min(0), cy0.min(0), cx1.max(og.w as i64), cy1.max(og.h as i64));
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let (cols, rows) = (og.cols.min(og.n), og.n.div_ceil(og.cols));
    let mut rgba = vec![0u8; cols * w * rows * h * 4];
    for i in 0..og.n {
        let (ox, oy) = ((i % og.cols) * og.w, (i / og.cols) * og.h);
        let (nx, ny) = ((i % og.cols) * w, (i / og.cols) * h);
        for y in 0..og.h {
            for x in 0..og.w {
                let (tx, ty) = (nx + (x as i64 - x0) as usize, ny + (y as i64 - y0) as usize);
                rgba[(ty * cols * w + tx) * 4..][..4].copy_from_slice(&px_at(old, ox + x, oy + y));
            }
        }
    }
    let grid = Grid { w, h, pivot: (og.pivot.0 - x0 as f64, og.pivot.1 - y0 as f64), n: og.n, cols: og.cols };
    let rect = [(cx0 - x0) as usize, (cy0 - y0) as usize, (cx1 - x0) as usize, (cy1 - y0) as usize];
    Some((Image { w: cols * w, h: rows * h, rgba }, grid, rect))
}

/// The contact sheet's backdrop, on which it blends every frame (it keeps no alpha).
const CONTACT_BG: [u8; 3] = [12, 11, 16];

/// The old canvas of an effect from what the base build writes: the contact sheet of `render --flat --no-actor --bg
/// none --max <all> --zoom 1` (the frames at the canvas size `size`, blended on `CONTACT_BG`, in the contact sheet's
/// fixed layout) and the flat sprite sheet (cropped to the drawn box plus 1 px). The crop lies in the canvas where
/// what the contact sheet shows drawn (a pixel off the backdrop by 3 or more) is all within the sheet's drawn pixels
/// and what the sheet draws strongly shows on the contact sheet; of several such places the one whose blend of the
/// sheet on the backdrop is clearly (10 %) closest to the contact sheet wins. The canvas is then known relative to
/// the origin, which the sheet's pivot is. None when the layout does not fit or no, or no single, place does.
fn canvas_rel(contact: &Image, size: (usize, usize), sheet: &Image, g: &Grid) -> Option<CanvasRel> {
    let (w, h) = size;
    let cols = ((1600usize.max(w + 16) - 8) / (w + 8)).clamp(1, g.n.max(1));
    let rows = g.n.div_ceil(cols);
    if w == 0 || h == 0 || w < g.w || h < g.h || !matches_grid(sheet, g) || (contact.w, contact.h) != (8 + cols * (w + 8), 30 + rows * (h + 24) + 8) {
        return None;
    }
    let far = |p: [u8; 4]| (0..3).map(|c| p[c].abs_diff(CONTACT_BG[c])).max().unwrap_or(0);
    let on_contact = |i: usize, x: usize, y: usize| px_at(contact, 8 + (i % cols) * (w + 8) + x, 30 + (i / cols) * (h + 24) + 16 + y);
    let on_sheet = |i: usize, x: usize, y: usize| px_at(sheet, (i % g.cols) * g.w + x, (i / g.cols) * g.h + y);
    let (cell, crop) = (w * h, g.w * g.h);
    if g.n.saturating_mul(cell.max(crop)) > u32::MAX as usize {
        return None;
    }
    // what the contact sheet shows drawn (frame-major flat index, and the box they span) and what the sheet draws
    // strongly: only these decide whether a place fits, so a place is tried against them and not against every pixel
    let (mut drawn, mut span) = (Vec::new(), [usize::MAX, usize::MAX, 0, 0]);
    for i in 0..g.n {
        for y in 0..h {
            for x in 0..w {
                if far(on_contact(i, x, y)) >= 3 {
                    drawn.push((i * cell + y * w + x) as u32);
                    span = [span[0].min(x), span[1].min(y), span[2].max(x), span[3].max(y)];
                }
            }
        }
    }
    let mut strong = Vec::new();
    for i in 0..g.n {
        for y in 0..g.h {
            for x in 0..g.w {
                let s = on_sheet(i, x, y);
                if u32::from(s[3]) * u32::from(far(s)) >= 3 * 255 {
                    strong.push((i * crop + y * g.w + x) as u32);
                }
            }
        }
    }
    let fits = |dx: usize, dy: usize| {
        drawn.iter().all(|&k| {
            let (i, r) = (k as usize / cell, k as usize % cell);
            let (x, y) = (r % w, r / w);
            x >= dx && y >= dy && x - dx < g.w && y - dy < g.h && on_sheet(i, x - dx, y - dy)[3] != 0
        }) && strong.iter().all(|&k| {
            let (i, r) = (k as usize / crop, k as usize % crop);
            far(on_contact(i, r % g.w + dx, r / g.w + dy)) != 0
        })
    };
    // the crop must cover every drawn pixel
    let (xs, ys) = if drawn.is_empty() { (0..=w - g.w, 0..=h - g.h) } else { ((span[2] + 1).saturating_sub(g.w)..=span[0].min(w - g.w), (span[3] + 1).saturating_sub(g.h)..=span[1].min(h - g.h)) };
    let places: Vec<(usize, usize)> = ys.flat_map(|dy| xs.clone().map(move |dx| (dx, dy))).filter(|&(dx, dy)| fits(dx, dy)).collect();
    // a drawing that does not pin the crop (a faint or horizontally uniform one) is placed by the colours: the place
    // whose blend of the sheet on the backdrop is closest to what the contact sheet shows, if clearly closest. Only
    // where the sheet is not the backdrop does a place change the error, so that is all that is summed per place
    // (in 255ths, exactly)
    let back: [i64; 3] = CONTACT_BG.map(|b| i64::from(b) * 255);
    let step = (g.n / 12).max(1);
    let mut base = 0i64;
    // (frame, x, y, the sheet's pixel blended on the backdrop) of the sampled frames, where it is not the backdrop
    let mut blends: Vec<(usize, usize, usize, [i64; 3])> = Vec::new();
    for i in (0..g.n).step_by(step) {
        for y in 0..h {
            for x in 0..w {
                let c = on_contact(i, x, y);
                base += (0..3).map(|k| (back[k] - i64::from(c[k]) * 255).abs()).sum::<i64>();
            }
        }
        for y in 0..g.h {
            for x in 0..g.w {
                let s = on_sheet(i, x, y);
                let b: [i64; 3] = std::array::from_fn(|k| back[k] + (i64::from(s[k]) - i64::from(CONTACT_BG[k])) * i64::from(s[3]));
                if s[3] != 0 && b != back {
                    blends.push((i, x, y, b));
                }
            }
        }
    }
    let off = |(dx, dy): (usize, usize)| {
        let mut err = base;
        for &(i, x, y, b) in &blends {
            let c = on_contact(i, x + dx, y + dy);
            err += (0..3).map(|k| (b[k] - i64::from(c[k]) * 255).abs() - (back[k] - i64::from(c[k]) * 255).abs()).sum::<i64>();
        }
        err
    };
    let (dx, dy) = match places[..] {
        [] => return None,
        [one] => one,
        _ => {
            let mut scored: Vec<(i64, (usize, usize))> = places.iter().map(|&p| (off(p), p)).collect();
            scored.sort();
            if scored[1].0 * 10 <= scored[0].0 * 11 {
                return None;
            }
            scored[0].1
        }
    };
    // canvas = sheet + the place; the origin is the pivot + it
    let (ox, oy) = (g.pivot.0 + dx as f64, g.pivot.1 + dy as f64);
    Some([-ox, -oy, w as f64 - ox, h as f64 - oy])
}

/// The canvas size of each effect (default look) from `pixelfx list`.
fn parse_list(out: &str) -> BTreeMap<String, (usize, usize)> {
    let size = |t: &str| t.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
    out.lines().filter_map(|l| {
        let mut it = l.split_whitespace();
        let id = it.next()?;
        // `<loop|once> <duration>s <w>x<h>`
        let dims = it.nth(2).and_then(size)?;
        Some((id.to_string(), dims))
    }).collect()
}

/// The changes of an aligned review. A sheet JSON whose grid (`frameSize`, `pivot`, `columns`, `frames`) differs
/// between the sides has EVERY PNG of it aligned, changed or not (a drawing shifted as a whole writes the same PNG
/// and moves the pivot); else the changed ones are. A PNG's verdict is that of `align`, with the cut sides taken over
/// all PNGs of its JSON. `Mode::Canvas`: the old rect is the old `canvas` (see `on_canvas`), clipped at all four of
/// its edges, and a missing canvas is a finding. A JSON differing in nothing but frame data is dropped when all its
/// PNGs came out `Inside`; any other JSON difference is named by its keys. A changed preview (`contact.png`,
/// `layers.png`) is only noted.
fn align_changes(old: &Files, new: &Files, changes: Vec<Change>, mode: Mode, canvas: Option<CanvasRel>) -> Vec<Change> {
    let changed_png = |f: &str| changes.iter().any(|c| c.file == f && matches!(c.what, What::Size { .. } | What::Pixels(_)));
    let mut groups: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for png in old.keys().filter(|k| new.contains_key(*k) && k.ends_with(".png") && !is_preview(k)) {
        if let Some(j) = json_name(new, png).or_else(|| json_name(old, png)) {
            groups.entry(j).or_default().push(png);
        }
    }
    let mut verdicts: BTreeMap<String, What> = BTreeMap::new();
    let mut settled: BTreeSet<String> = BTreeSet::new();
    for (j, pngs) in &groups {
        let (Some(ga), Some(gb)) = (old.get(j).and_then(|b| grid_of(b)), new.get(j).and_then(|b| grid_of(b))) else { continue };
        let grid_changed = ga != gb;
        if !grid_changed && !pngs.iter().any(|p| changed_png(p)) {
            settled.insert(j.clone());
            continue;
        }
        let imgs: Vec<(&String, Option<Image>, Option<Image>)> = pngs.iter().map(|p| (*p, Image::decode(&old[*p]), Image::decode(&new[*p]))).collect();
        let cut = if mode == Mode::Canvas { [true; 4] } else { cut_sides(&imgs.iter().filter_map(|(_, a, _)| a.as_ref()).collect::<Vec<_>>(), &ga) };
        for (p, a, b) in &imgs {
            if let (Some(a), Some(b)) = (a, b) {
                if grid_changed || changed_png(p) {
                    let what = if mode == Mode::Canvas {
                        match canvas.and_then(|rel| on_canvas(a, &ga, rel)) {
                            Some((a, ga, rect)) => align(&a, &ga, b, &gb, cut, Some(rect)),
                            None => What::Unaligned("old canvas unknown (or not a whole-pixel rect inside the sheet's grid)".into()),
                        }
                    } else {
                        align(a, &ga, b, &gb, cut, None)
                    };
                    verdicts.insert((*p).clone(), what);
                }
            }
        }
        let unchanged = |p: &String| !grid_changed && !changed_png(p);
        if pngs.iter().all(|p| match verdicts.get(*p) {
            Some(w) => matches!(w, What::Inside { .. }),
            None => unchanged(p),
        }) {
            settled.insert(j.clone());
        }
    }
    let mut out: BTreeMap<String, Change> = BTreeMap::new();
    for ch in changes {
        let what = match &ch.what {
            What::Size { .. } | What::Pixels(_) if is_preview(&ch.file) => Some(What::Preview { resized: matches!(ch.what, What::Size { .. }) }),
            What::Size { .. } | What::Pixels(_) => verdicts.remove(&ch.file),
            What::Bytes if ch.file.ends_with(".json") => {
                let parse = |f: &Files| f.get(&ch.file).and_then(|b| std::str::from_utf8(b).ok()).and_then(|s| json_parse(s).ok());
                match (parse(old), parse(new)) {
                    (Some(a), Some(b)) if a == b => continue,
                    (Some(a), Some(b)) => {
                        let delta = json_delta(&a, &b);
                        if delta.iter().all(|p| is_frame_data(p)) && settled.contains(&ch.file) {
                            continue;
                        }
                        Some(What::JsonKeys(if delta.is_empty() { vec!["frames".into()] } else { delta }))
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        let file = ch.file.clone();
        out.insert(file, match what {
            Some(what) => Change { file: ch.file, what },
            None => ch,
        });
    }
    // PNGs that did not change but whose JSON grid did
    for (file, what) in verdicts {
        out.insert(file.clone(), Change { file, what });
    }
    out.into_values().collect()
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
/// aligned sheets: a new pixel outside the old frame rect that differs, and the old rect's outline
const OUTSIDE: [u8; 3] = [0, 220, 255];
const OUTLINE: [u8; 3] = [110, 100, 0];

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

/// Where the old frame lies in each frame of an aligned (new-sized) sheet: the frames are `w` x `h` cells of `cols`
/// columns, the old frame `ow` x `oh` at offset (`dx`, `dy`) in each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OldRect {
    w: usize,
    h: usize,
    dx: i64,
    dy: i64,
    ow: usize,
    oh: usize,
    /// In `Mode::Canvas`: the old canvas in the old frame rect's own coordinates (see `CanvasRect`). A new pixel
    /// outside it where the old frame was transparent is growth, not a change.
    canvas: Option<CanvasRect>,
}

impl OldRect {
    /// The old frame rect's own coordinates of the sheet pixel (x, y), if it lies inside the rect.
    fn local(&self, x: usize, y: usize) -> Option<(usize, usize)> {
        let (lx, ly) = ((x % self.w) as i64 - self.dx, (y % self.h) as i64 - self.dy);
        (lx >= 0 && ly >= 0 && (lx as usize) < self.ow && (ly as usize) < self.oh).then_some((lx as usize, ly as usize))
    }
    /// Whether a changed pixel (x, y), the old one being `was`, is growth: beyond the old rect, or outside the old
    /// canvas where the old frame was transparent. Anything else is a change.
    fn is_growth(&self, x: usize, y: usize, was: [u8; 4]) -> bool {
        match self.local(x, y) {
            None => true,
            Some((lx, ly)) => was[3] == 0 && self.canvas.is_some_and(|c| lx < c[0] || ly < c[1] || lx >= c[2] || ly >= c[3]),
        }
    }
    fn on_outline(&self, x: usize, y: usize) -> bool {
        self.local(x, y).is_some_and(|(lx, ly)| lx == 0 || ly == 0 || lx + 1 == self.ow || ly + 1 == self.oh)
    }
}

/// Both sheets laid on one grid of cells that hold the old and the new frame rect (the cell is the new frame grown
/// by what the old rect reaches beyond it, so nothing of either side is cut), the old frame at the new pivot minus
/// the old pivot, with where the old rect lies in the cell. None when the grids cannot be laid on each other (see
/// `align`).
fn lay_on_union(old: &Image, og: &Grid, new: &Image, ng: &Grid) -> Option<(Image, Image, OldRect)> {
    let (fx, fy) = (ng.pivot.0 - og.pivot.0, ng.pivot.1 - og.pivot.1);
    if og.n != ng.n || !matches_grid(old, og) || !matches_grid(new, ng) || fx.fract() != 0.0 || fy.fract() != 0.0 {
        return None;
    }
    let (dx, dy) = (fx as i64, fy as i64);
    // the cell in new-frame coordinates: from (cx, cy) to (cx + w, cy + h)
    let (cx, cy) = (dx.min(0), dy.min(0));
    let (w, h) = ((dx + og.w as i64).max(ng.w as i64) - cx, (dy + og.h as i64).max(ng.h as i64) - cy);
    let (w, h) = (w as usize, h as usize);
    let (cols, rows) = (ng.cols.min(ng.n), ng.n.div_ceil(ng.cols));
    let (mut a, mut b) = (vec![0u8; cols * w * rows * h * 4], vec![0u8; cols * w * rows * h * 4]);
    let put = |dst: &mut Vec<u8>, i: usize, x: i64, y: i64, p: [u8; 4]| {
        let (sx, sy) = ((i % cols) * w + (x - cx) as usize, (i / cols) * h + (y - cy) as usize);
        dst[(sy * cols * w + sx) * 4..][..4].copy_from_slice(&p);
    };
    for i in 0..og.n {
        let (ox, oy) = ((i % og.cols) * og.w, (i / og.cols) * og.h);
        for y in 0..og.h {
            for x in 0..og.w {
                put(&mut a, i, x as i64 + dx, y as i64 + dy, px_at(old, ox + x, oy + y));
            }
        }
        let (nx, ny) = ((i % ng.cols) * ng.w, (i / ng.cols) * ng.h);
        for y in 0..ng.h {
            for x in 0..ng.w {
                put(&mut b, i, x as i64, y as i64, px_at(new, nx + x, ny + y));
            }
        }
    }
    let rect = OldRect { w, h, dx: dx - cx, dy: dy - cy, ow: og.w, oh: og.h, canvas: None };
    Some((Image { w: cols * w, h: rows * h, rgba: a }, Image { w: cols * w, h: rows * h, rgba: b }, rect))
}

/// `lay_on_union` of the old sheet as `on_canvas` laid it, the rect knowing the old canvas.
fn lay_on_canvas(old: &Image, og: &Grid, canvas: CanvasRect, new: &Image, ng: &Grid) -> Option<(Image, Image, OldRect)> {
    lay_on_union(old, og, new, ng).map(|(a, b, rect)| (a, b, OldRect { canvas: Some(canvas), ..rect }))
}

/// The old | new | diff sheet of two versions of one image (either may be missing): panels padded to the larger
/// size on a checker, the diff a dimmed copy with every changed pixel in magenta.
pub fn contact_sheet(old: Option<&Image>, new: Option<&Image>, old_title: &str, new_title: &str) -> (Canvas, Layout) {
    contact_sheet_in(old, new, old_title, new_title, None)
}

/// `contact_sheet`; with `rect` the images are one grid (old laid on new by pivot, see `lay_on_union`): a changed
/// pixel inside the old rect is magenta, one outside it (or outside its canvas, where the old frame was empty: growth)
/// cyan, and the rect is outlined in the diff panel.
pub fn contact_sheet_in(old: Option<&Image>, new: Option<&Image>, old_title: &str, new_title: &str, rect: Option<&OldRect>) -> (Canvas, Layout) {
    let size = |i: Option<&Image>| i.map_or((0, 0), |i| (i.w, i.h));
    let l = layout(size(old), size(new));
    let mut c = Canvas::new(l.width, l.height, [12, 11, 16, 255]);
    let changed = |x: usize, y: usize| at(old, x, y) != at(new, x, y);
    let n = changed_pixels(old, new);
    let diff_title = match rect {
        Some(r) => {
            let outside = (0..l.ph).flat_map(|y| (0..l.pw).map(move |x| (x, y))).filter(|&(x, y)| changed(x, y) && r.is_growth(x, y, at(old, x, y))).count();
            format!("diff {} px in old rect, {outside} outside", n - outside)
        }
        None => format!("diff {n} px"),
    };
    let titles = [old_title.to_string(), new_title.to_string(), diff_title];
    let side = |img: Option<&Image>| panel(&l, |_, _| None, |x, y| at(img, x, y));
    let ring = usize::from(l.k < 3);
    let diff = panel(
        &l,
        |x, y| {
            if changed(x, y) {
                return Some(if rect.is_some_and(|r| r.is_growth(x, y, at(old, x, y))) { OUTSIDE } else { HIGHLIGHT });
            }
            let near = (y.saturating_sub(ring)..=y + ring).any(|yy| (x.saturating_sub(ring)..=x + ring).any(|xx| changed(xx, yy)));
            if near && ring > 0 {
                return Some(HALO);
            }
            rect.filter(|r| l.k >= 2 && r.on_outline(x, y)).map(|_| OUTLINE)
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

/// What an aligned review found over the PNGs of a case, besides what is a plain change.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Tally {
    /// sheets identical inside the old rect
    inside: usize,
    /// of those, sheets showing new pixels beyond edges the old one was cut at
    grown: usize,
    /// sheets differing inside the old rect, with another frame count, or not alignable
    differ: usize,
    /// sheets with new pixels beyond an edge the old one was not cut at
    beyond: usize,
}

struct Outcome {
    label: String,
    /// what differs between the sides
    notes: Vec<String>,
    /// what an aligned review found that is not a change: sheets identical inside the old rect, resized previews
    info: Vec<String>,
    aligned: Tally,
    /// what went wrong on either side: a non-zero exit or no files written
    failures: Vec<String>,
    sheets: Vec<Sheet>,
}

impl Outcome {
    fn new(label: String) -> Outcome {
        Outcome { label, notes: Vec::new(), info: Vec::new(), aligned: Tally::default(), failures: Vec::new(), sheets: Vec::new() }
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
    mode: Mode,
    /// the canvas size of each effect of the old tree (`--canvas` only)
    sizes: &'a BTreeMap<String, (usize, usize)>,
}

fn exit_text(e: Option<i32>) -> String {
    e.map_or("killed".into(), |c| c.to_string())
}

struct Verdict {
    notes: Vec<String>,
    info: Vec<String>,
    aligned: Tally,
    failures: Vec<String>,
    changes: Vec<Change>,
}

/// How two runs of one case compare: a side that exited non-zero or wrote no files failed; differing exit codes
/// are a change; with both exiting 0 the files are compared (an aligned `mode`: sheets by pivot, see `align_changes`,
/// with the old `canvas` for `Mode::Canvas`).
fn judge(old: &Run, new: &Run, mode: Mode, canvas: Option<CanvasRel>) -> Verdict {
    let mut v = Verdict { notes: Vec::new(), info: Vec::new(), aligned: Tally::default(), failures: Vec::new(), changes: Vec::new() };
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
        if mode.aligned() {
            v.changes = align_changes(&old.files, &new.files, std::mem::take(&mut v.changes), mode, canvas);
            v.info = v.changes.iter().filter(|c| c.is_info()).map(Change::describe).collect();
            let count = |f: &dyn Fn(&Change) -> bool| v.changes.iter().filter(|c| f(c)).count();
            v.aligned = Tally {
                inside: count(&|c| matches!(c.what, What::Inside { .. })),
                grown: count(&Change::is_growth),
                differ: count(&Change::is_misaligned),
                beyond: count(&|c| matches!(c.what, What::Beyond { .. })),
            };
        }
        v.notes = v.changes.iter().filter(|c| !c.is_info()).map(Change::describe).collect();
    }
    v
}

/// The old canvas of effect `id`, relative to its origin, from the old build's flat run (see `canvas_rel`).
fn probe_canvas(s: &Sides, id: &str, flat: &Run) -> Option<CanvasRel> {
    let name = id.rsplit('/').next()?;
    let g = grid_of(flat.files.get(&format!("{name}.json"))?)?;
    let sheet = Image::decode(flat.files.get(&format!("{name}.png"))?)?;
    let size = *s.sizes.get(id)?;
    let dir = s.run.join("old").join(format!("canvas__{}", id.replace('/', "__")));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("root")).ok()?;
    link(&s.old_tree.join("crates"), &dir.join("root/crates")).ok()?;
    let res = Command::new(s.old_bin)
        .args(["render", id, "--flat", "--no-actor", "--bg", "none", "--max", "1000000", "--zoom", "1", "--out"])
        .arg(dir.join("out"))
        .current_dir(&dir)
        .env("PIXELFX_ROOT", dir.join("root"))
        .output()
        .ok()?;
    let contact = if res.status.success() { fs::read(dir.join("out").join(id).join("contact.png")).ok().and_then(|b| Image::decode(&b)) } else { None };
    let _ = fs::remove_dir_all(&dir);
    canvas_rel(&contact?, size, &sheet, &g)
}

/// A case's outcome, what each binary said about the effect's act, and the old canvas known by then.
type CaseRun = (Outcome, [Option<bool>; 2], Option<CanvasRel>);

/// Run one case with both binaries and compare. Also what each said about the effect's act (flat case only) and, for
/// the flat case of a `--canvas` review, the old canvas (`canvas`, once known, is passed to the other cases).
fn review_case(s: &Sides, case: &Case, canvas: Option<CanvasRel>) -> Result<CaseRun, String> {
    let slug = case.slug();
    let (old_dir, new_dir) = (s.run.join("old").join(&slug), s.run.join("new").join(&slug));
    let old = run_side(s.old_bin, s.old_tree, &old_dir, case)?;
    let new = run_side(s.new_bin, s.new_tree, &new_dir, case)?;
    let canvas = canvas.or_else(|| if s.mode == Mode::Canvas && case.kind == Kind::Flat { probe_canvas(s, &case.id, &old) } else { None });
    let mut out = Outcome::new(case.label());
    let v = judge(&old, &new, s.mode, canvas);
    out.notes = v.notes;
    out.info = v.info;
    out.aligned = v.aligned;
    out.failures = v.failures;
    for ch in v.changes.iter().filter(|c| c.is_image() || c.is_growth()) {
        let (a, b) = (old.files.get(&ch.file).and_then(|f| Image::decode(f)), new.files.get(&ch.file).and_then(|f| Image::decode(f)));
        let stem = ch.file.trim_end_matches(".png").replace('/', "__");
        let file = format!("{slug}--{stem}.png");
        let title = format!("old {}", &s.old_sha[..10]);
        // sheets of different sizes or pivots (or of an old canvas) are compared frame on frame, the old laid on the new by pivot
        let (ga, gb) = (grid_for(&old.files, &ch.file), grid_for(&new.files, &ch.file));
        let on_old_canvas = match (&a, &ga, s.mode, canvas) {
            (Some(a), Some(g), Mode::Canvas, Some(rel)) => on_canvas(a, g, rel),
            _ => None,
        };
        let laid = match (&a, &ga, &b, &gb) {
            (_, _, Some(b), Some(gb)) if on_old_canvas.is_some() => on_old_canvas.as_ref().and_then(|(ca, cg, c)| lay_on_canvas(ca, cg, *c, b, gb)),
            (Some(a), Some(ga), Some(b), Some(gb)) if (ga.w, ga.h) != (gb.w, gb.h) || ga.pivot != gb.pivot => lay_on_union(a, ga, b, gb),
            _ => None,
        };
        let (sheet, _) = match &laid {
            Some((a, b, rect)) => contact_sheet_in(Some(a), Some(b), &title, "new", Some(rect)),
            None => contact_sheet(a.as_ref(), b.as_ref(), &title, "new"),
        };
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
    Ok((out, acts, canvas))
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
    let seed = alt_seed(&[default_seed_of(s.old_tree, id), default_seed_of(s.new_tree, id)]);
    let case = |kind| Case { id: id.to_string(), kind, seed: seed.clone() };
    let (flat, [old_act, new_act], canvas) = review_case(s, &case(Kind::Flat), None)?;
    let mut out = Effect { outcomes: vec![flat], acts: 0 };
    for kind in [Kind::Layered, Kind::Seed] {
        out.outcomes.push(review_case(s, &case(kind), canvas)?.0);
    }
    match act_plan(old_act, new_act) {
        ActPlan::Skip => {}
        ActPlan::Compare => {
            out.acts = 1;
            out.outcomes.push(review_case(s, &case(Kind::ActSheet), canvas)?.0);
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

/// The lines to print for the outcomes, changes then aligned findings then failures per case.
fn report_lines(outcomes: &[Outcome]) -> Vec<String> {
    let mut out = Vec::new();
    for o in outcomes {
        if !o.notes.is_empty() {
            out.push(format!("changed {}: {}", o.label, o.notes.join("; ")));
        }
        if !o.info.is_empty() {
            out.push(format!("aligned {}: {}", o.label, o.info.join("; ")));
        }
        if !o.failures.is_empty() {
            out.push(format!("failed {}: {}", o.label, o.failures.join("; ")));
        }
    }
    out
}

/// The summary line and the exit code: 2 when any case failed on either side, else 0. An aligned review says how
/// many of the changed cases differ inside the old rect (or draw beyond an edge the old sheet was not cut at), how
/// many cases are identical inside it with nothing else changed, and how many of those only show more beyond the
/// edges the old sheet was cut at. `same_as_head`: the base is the checked-out revision, so nothing was compared.
fn summarize(outcomes: &[Outcome], effects: usize, acts: usize, mode: Mode, same_as_head: bool) -> (String, i32) {
    let changed = outcomes.iter().filter(|o| !o.notes.is_empty()).count();
    let failed = outcomes.iter().filter(|o| !o.failures.is_empty()).count();
    let count = |f: &dyn Fn(&Outcome) -> bool| outcomes.iter().filter(|o| f(o)).count();
    let mut detail = String::new();
    let mut tail = String::new();
    if mode.aligned() {
        let (differ, beyond) = (count(&|o| o.aligned.differ > 0), count(&|o| o.aligned.beyond > 0));
        detail = format!(" ({differ} differ inside old rect");
        if beyond > 0 {
            detail.push_str(&format!(", {beyond} draw beyond an uncut old edge"));
        }
        detail.push(')');
        let settled = |o: &Outcome| o.notes.is_empty() && o.aligned.inside > 0;
        tail.push_str(&format!("; {} aligned-identical", count(&|o| settled(o) && o.aligned.grown == 0)));
        let grown = count(&|o| settled(o) && o.aligned.grown > 0);
        if grown > 0 {
            tail.push_str(&format!("; {grown} grown beyond cut edges only"));
        }
    }
    if failed > 0 {
        tail.push_str(&format!("; {failed} failed"));
    }
    if same_as_head {
        tail.push_str("; base is HEAD and the tree is clean: nothing to compare");
    }
    (format!("{effects} effects, {acts} acts compared; {changed} changed{detail}{tail}"), if failed > 0 { 2 } else { 0 })
}

/// Comparing a revision with a clean checkout of itself compares nothing.
fn nothing_to_compare(base: &str, head: &str, porcelain: &str) -> bool {
    base == head && porcelain.trim().is_empty()
}

/// Why a selection cannot be reviewed: it names no effect, or one of its patterns matched none (the review would
/// silently skip what was asked for).
fn selection_problem(sel: &Selection) -> Option<String> {
    if sel.ids.is_empty() {
        Some("no effects to compare".into())
    } else if !sel.unmatched.is_empty() {
        Some("a pattern matched no effect".into())
    } else {
        None
    }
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

/// The exclusive lock on `work` (`target/review`) for one review: its base worktree and sandboxes are shared, so two
/// reviews in one tree would delete each other's files mid-case. Held until the returned file is dropped.
fn lock_run(work: &Path) -> Result<fs::File, String> {
    fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
    let path = work.join("lock");
    let file = fs::OpenOptions::new().create(true).write(true).truncate(false).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs::TryLockError::WouldBlock) => Err(format!("another review is running in this tree ({})", path.display())),
        Err(fs::TryLockError::Error(e)) => Err(format!("{}: {e}", path.display())),
    }
}

/// The canvas size of every effect of the tree `tree`, from its build's `list`, run in a sandbox `dir`.
fn old_canvas_sizes(bin: &Path, tree: &Path, dir: &Path) -> Result<BTreeMap<String, (usize, usize)>, String> {
    let io = |e: std::io::Error| format!("{}: {e}", dir.display());
    fs::create_dir_all(dir.join("root")).map_err(io)?;
    link(&tree.join("crates"), &dir.join("root/crates")).map_err(io)?;
    let res = Command::new(bin).arg("list").current_dir(dir).env("PIXELFX_ROOT", dir.join("root")).output().map_err(|e| format!("{}: {e}", bin.display()))?;
    if !res.status.success() {
        return Err(format!("{} list failed ({})", bin.display(), res.status));
    }
    Ok(parse_list(&String::from_utf8_lossy(&res.stdout)))
}

/// What a review found: the lines to print, the index of its contact sheets, the summary line and the exit code.
struct Report {
    lines: Vec<String>,
    index: Option<PathBuf>,
    summary: String,
    code: i32,
}

/// Review `ids` with `jobs` threads, write the contact sheets' `index.html` beside the sheets (`base` as the user
/// named it) and sum up. `same_as_head`: the base is the checked-out revision, nothing to compare.
fn compare(s: &Sides, ids: &[String], head_ids: &[String], base_ids: &[String], jobs: usize, base: Option<&str>, same_as_head: bool) -> Result<Report, String> {
    let next = AtomicUsize::new(0);
    let results: Vec<Mutex<Option<Result<Effect, String>>>> = ids.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..jobs.min(ids.len()) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(id) = ids.get(i) else { break };
                *results[i].lock().unwrap() = Some(review_effect(s, id, presence(id, head_ids, base_ids)));
            });
        }
    });
    let effects: Vec<Effect> = results.into_iter().map(|r| r.into_inner().unwrap().expect("every effect ran")).collect::<Result<_, _>>()?;
    let acts = effects.iter().map(|e| e.acts).sum();
    let outcomes: Vec<Outcome> = effects.into_iter().flat_map(|e| e.outcomes).collect();
    let sheets: Vec<&Sheet> = outcomes.iter().flat_map(|o| o.sheets.iter()).collect();
    let index = if sheets.is_empty() {
        None
    } else {
        let index = s.sheets.join("index.html");
        fs::write(&index, index_html(s.old_sha, base, &sheets)).map_err(|e| format!("{}: {e}", index.display()))?;
        Some(index)
    };
    let (summary, code) = summarize(&outcomes, ids.len(), acts, s.mode, same_as_head);
    Ok(Report { lines: report_lines(&outcomes), index, summary, code })
}

/// Whether the tree is the revision `sha` itself: HEAD, with no tracked file changed (an untracked file is not
/// what a build of a revision sees).
fn tree_unchanged(root: &Path, sha: &str) -> Result<bool, String> {
    Ok(nothing_to_compare(sha, &git(root, &["rev-parse", "HEAD"])?, &git(root, &["status", "--porcelain", "--untracked-files=no"])?))
}

fn review(args: &Args) -> Result<i32, String> {
    let root = PathBuf::from(root());
    let work = root.join("target/review");
    let _lock = lock_run(&work)?;
    let sha = base_sha(&root, args.base.as_deref())?;
    eprintln!("review: base {sha}");
    // untracked files are not what the build sees of a revision: only tracked changes make the tree differ from HEAD
    let same_as_head = tree_unchanged(&root, &sha)?;
    if same_as_head {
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
    if let Some(why) = selection_problem(&sel) {
        eprintln!("review: {why}");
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

    // the canvas size of each effect of the old tree: its sheets are cropped, `list` still says the canvas
    let sizes = if args.mode == Mode::Canvas { old_canvas_sizes(&old_bin, &old_tree, &run_dir.join("list"))? } else { BTreeMap::new() };
    eprintln!("review: {} effects on {} jobs", ids.len(), args.jobs);
    let sides = Sides { old_bin: &old_bin, old_tree: &old_tree, new_bin: &new_bin, new_tree: &root, run: &run_dir, sheets: &sheets_dir, old_sha: &sha, mode: args.mode, sizes: &sizes };
    let report = compare(&sides, &ids, &head_ids, &base_ids, args.jobs, args.base.as_deref(), same_as_head)?;
    for l in &report.lines {
        println!("{l}");
    }
    if let Some(index) = &report.index {
        println!("contact sheets: {}", index.display());
    }
    println!("{}", report.summary);
    let _ = fs::remove_dir_all(&run_dir);
    Ok(report.code)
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
        let ok = a(&["--base", "v1", "--jobs", "3", "--aligned", "fire/", "ice"]).unwrap();
        assert_eq!((ok.base.as_deref(), ok.jobs, ok.mode, ok.patterns.len()), (Some("v1"), 3, Mode::Aligned, 2));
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
        assert!(judge(&ok, &run_of(0, "", &[("a.json", b"1")]), Mode::Plain, None).failures.is_empty());
        let empty = judge(&ok, &run_of(0, "", &[]), Mode::Plain, None);
        assert_eq!(empty.failures, ["new wrote no files"]);
        assert_eq!(empty.notes, ["a.json missing in new"], "and the missing file is a change");
        let both = judge(&run_of(0, "", &[]), &run_of(0, "", &[]), Mode::Plain, None);
        assert_eq!(both.failures.len(), 2);
        let broke = judge(&ok, &run_of(1, "\nboom\nmore", &[]), Mode::Plain, None);
        assert_eq!(broke.failures, ["new exit 1: boom"]);
        assert_eq!(broke.notes, ["exit 0 -> 1 (new: boom)"]);
        let alike = judge(&run_of(1, "x", &[]), &run_of(1, "x", &[]), Mode::Plain, None);
        assert!(alike.notes.is_empty() && alike.failures.len() == 2, "failing alike is no change but still fails");
    }

    #[test]
    fn failures_decide_the_exit_code_and_changes_do_not() {
        let changed = Outcome { notes: vec!["a.png 3 px".into()], ..Outcome::new("render x".into()) };
        assert_eq!(summarize(&[changed], 1, 0, Mode::Plain, false), ("1 effects, 0 acts compared; 1 changed".into(), 0));
        let failed = Outcome { failures: vec!["new wrote no files".into()], ..Outcome::new("act y".into()) };
        let same = Outcome::new("render y".into());
        let (line, code) = summarize(&[same, failed], 1, 1, Mode::Plain, false);
        assert_eq!((line.as_str(), code), ("1 effects, 1 acts compared; 0 changed; 1 failed", 2));
        let both = Outcome { notes: vec!["exit 0 -> 1 (new: boom)".into()], failures: vec!["new exit 1: boom".into()], ..Outcome::new("render z".into()) };
        assert_eq!(report_lines(&[both]), ["changed render z: exit 0 -> 1 (new: boom)", "failed render z: new exit 1: boom"]);
    }

    /// A sheet of `n` frames of w x h in `cols` columns with its JSON: pixels given as (frame, x, y, colour).
    fn sheet(w: usize, h: usize, pivot: (f64, f64), n: usize, cols: usize, px: &[(usize, usize, usize, [u8; 4])]) -> (Vec<u8>, Vec<u8>) {
        let rows = n.div_ceil(cols);
        let mut rgba = vec![0u8; cols * w * rows * h * 4];
        for &(f, x, y, c) in px {
            let (sx, sy) = ((f % cols) * w + x, (f / cols) * h + y);
            rgba[(sy * cols * w + sx) * 4..][..4].copy_from_slice(&c);
        }
        let json = format!(
            r#"{{"frames":[],"meta":{{"size":{{"w":{},"h":{}}},"pixelfx":{{"frames":{n},"frameSize":[{w},{h}],"pivot":[{},{}],"columns":{cols}}}}}}}"#,
            cols * w,
            rows * h,
            pivot.0,
            pivot.1
        );
        (encode_png(cols * w, rows * h, &rgba), json.into_bytes())
    }

    /// What `align_changes` makes of one `a.png` (+ `a.json`) pair; the PNGs must differ.
    fn aligned(old: (Vec<u8>, Vec<u8>), new: (Vec<u8>, Vec<u8>)) -> What {
        let (o, n) = (files(&[("a.png", old.0), ("a.json", old.1)]), files(&[("a.png", new.0), ("a.json", new.1)]));
        let got = align_changes(&o, &n, diff_files(&o, &n), Mode::Aligned, None);
        got.into_iter().find(|c| c.file == "a.png").expect("the sheet is reported").what
    }

    const GREEN: [u8; 4] = [0, 255, 0, 255];

    #[test]
    fn a_grown_canvas_with_an_identical_core_is_identical_inside_and_counts_what_is_outside() {
        // 2 frames of 4x4 pivot (2,2), a pixel each; the new frames are 8x8 with pivot (4,4): the old rect sits at +2,+2
        // the old frames touch their top-left and bottom-right corners: cut on every side
        let core = [(0, 0, 0, RED), (1, 3, 3, GREEN)];
        let old = sheet(4, 4, (2.0, 2.0), 2, 2, &core);
        let grown: Vec<_> = core.iter().map(|&(f, x, y, c)| (f, x + 2, y + 2, c)).chain([(0, 0, 0, RED), (1, 7, 7, RED), (1, 6, 0, GREEN)]).collect();
        let new = sheet(8, 8, (4.0, 4.0), 2, 2, &grown);
        assert_eq!(aligned(old, new), What::Inside { outside: 3, old: (4, 4), new: (8, 8), margins: [2, 2, 2, 2] });
    }

    #[test]
    fn the_grid_of_each_side_is_read_from_its_own_json() {
        // old: 3 frames in 2 columns; new: the same 3 frames in 3 columns on a bigger canvas
        let core = [(0, 0, 0, RED), (2, 3, 3, GREEN)];
        let old = sheet(4, 4, (0.0, 0.0), 3, 2, &core);
        let new = sheet(5, 6, (0.0, 0.0), 3, 3, &core);
        assert_eq!(aligned(old, new), What::Inside { outside: 0, old: (4, 4), new: (5, 6), margins: [0, 0, 1, 2] });
    }

    #[test]
    fn one_changed_pixel_inside_the_old_rect_differs_and_names_its_frame() {
        let old = sheet(4, 4, (2.0, 2.0), 3, 3, &[(0, 1, 1, RED), (2, 0, 0, RED)]);
        let new = sheet(6, 6, (3.0, 3.0), 3, 3, &[(0, 2, 2, RED), (2, 1, 1, GREEN)]);
        assert_eq!(aligned(old, new), What::InsidePixels { px: 1, frame: 2, delta: 255, bbox: [0, 0, 0, 0] });
    }

    #[test]
    fn a_pixel_the_new_canvas_cut_off_counts_as_lost() {
        let old = sheet(4, 4, (0.0, 0.0), 1, 1, &[(0, 3, 3, RED)]);
        let new = sheet(3, 3, (0.0, 0.0), 1, 1, &[]);
        assert_eq!(aligned(old, new), What::InsidePixels { px: 1, frame: 0, delta: 255, bbox: [3, 3, 3, 3] });
    }

    #[test]
    fn a_different_frame_count_differs() {
        let old = sheet(4, 4, (0.0, 0.0), 2, 2, &[(0, 1, 1, RED)]);
        let new = sheet(4, 4, (0.0, 0.0), 3, 3, &[(0, 1, 1, RED)]);
        assert_eq!(aligned(old, new), What::Frames { old: 2, new: 3 });
    }

    #[test]
    fn an_origin_shifted_inconsistently_differs() {
        // the canvas grew by 2 on each side but the pivot says 1: the content no longer sits where the pivot puts it
        let old = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        let new = sheet(8, 8, (3.0, 3.0), 1, 1, &[(0, 3, 3, RED)]);
        assert_eq!(aligned(old, new), What::InsidePixels { px: 2, frame: 0, delta: 255, bbox: [1, 1, 2, 2] }, "the old pixel is missing and a transparent one is not");
        let frac = sheet(8, 8, (2.5, 2.0), 1, 1, &[(0, 3, 3, RED)]);
        let old = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        assert!(matches!(aligned(old, frac), What::Unaligned(_)), "a fractional shift cannot be laid pixel on pixel");
    }

    #[test]
    fn a_faint_pixel_a_bigger_frame_keeps_at_the_old_edge_is_a_difference_that_says_how_faint() {
        // An act whose body carries the effect's light down by its crouch moves what lay above the old frame into it:
        // the grown frame has those pixels (alpha 1), the old frame could not. Aligned right, and still different.
        let old = sheet(4, 4, (2.0, 2.0), 2, 2, &[(0, 1, 1, RED)]);
        let new = sheet(8, 8, (4.0, 4.0), 2, 2, &[(0, 3, 3, RED), (1, 3, 2, [0, 0, 1, 1])]);
        let what = aligned(old, new);
        assert_eq!(what, What::InsidePixels { px: 1, frame: 1, delta: 1, bbox: [1, 0, 1, 0] });
        let ch = Change { file: "a.png".into(), what };
        assert_eq!(ch.describe(), "a.png pixels differ inside old rect (1 px, first in frame 1, max channel delta 1, x1..1 y0..0)");
    }

    #[test]
    fn the_contact_sheet_of_a_grown_canvas_lays_old_on_new_by_pivot_and_colours_inside_and_outside_apart() {
        let old = sheet(4, 4, (2.0, 2.0), 2, 2, &[(0, 1, 1, RED), (1, 2, 2, RED)]);
        // frame 0: the same core at +2,+2 and a new pixel outside the old rect; frame 1: the core pixel changed
        let new = sheet(8, 8, (4.0, 4.0), 2, 2, &[(0, 3, 3, RED), (0, 0, 0, GREEN), (1, 4, 4, GREEN)]);
        let (a, b) = (Image::decode(&old.0).unwrap(), Image::decode(&new.0).unwrap());
        let (ga, gb) = (grid_of(&old.1).unwrap(), grid_of(&new.1).unwrap());
        let (laid, b, rect) = lay_on_union(&a, &ga, &b, &gb).expect("integer pivot shift, same frame count");
        assert_eq!((laid.w, laid.h), (b.w, b.h), "the old sheet is on the new one's grid");
        assert_eq!(px_at(&laid, 3, 3), RED, "old (1,1) of frame 0 lands at new (3,3)");
        assert_eq!(px_at(&laid, 8 + 4, 4), RED, "old (2,2) of frame 1 lands at new (4,4) of its cell");
        assert_eq!(px_at(&laid, 1, 1), [0; 4]);

        let (composed, l) = contact_sheet_in(Some(&laid), Some(&b), "old", "new", Some(&rect));
        let px = |panel: usize, x: usize, y: usize| {
            let (sx, sy) = (l.xs[panel] + x * l.k, l.y + y * l.k);
            let i = (sy * composed.w + sx) * 4;
            composed.data[i..i + 3].to_vec()
        };
        assert_eq!(px(0, 3, 3), vec![255, 0, 0], "the old panel shows the old pixel where the new one has it");
        assert_eq!(px(2, 0, 0), OUTSIDE.to_vec(), "a new pixel outside the old rect");
        assert_eq!(px(2, 12, 4), HIGHLIGHT.to_vec(), "a changed pixel inside it");
        assert_ne!(px(2, 3, 3), HIGHLIGHT.to_vec(), "the unchanged core is not marked");
        assert_ne!(px(2, 3, 3), OUTSIDE.to_vec());
        assert_eq!(px(2, 2, 2), OUTLINE.to_vec(), "the old rect's corner is outlined");
        assert_eq!(px(2, 8 + 2, 2), OUTLINE.to_vec(), "in every frame");
        assert_ne!(px(2, 1, 1), OUTLINE.to_vec(), "and nothing outside it");

        // grids that cannot be laid on each other give no composition
        let frac = sheet(8, 8, (4.5, 4.0), 2, 2, &[]);
        assert!(lay_on_union(&a, &ga, &b, &grid_of(&frac.1).unwrap()).is_none());
    }

    #[test]
    fn a_pivot_shifted_but_identical_sheet_lights_nothing_inside_the_old_rect() {
        // Owner's oracle: when the diff lights more than the sprite has, the frames are not aligned. Old: 3 frames of
        // 4x4 in 2 columns; new: the same 3 frames on 8x8 cells in 3 columns, pivot moved by (2,2) and the sprite
        // with it, plus one new pixel outside the old rect. Each side is cut by its own frameSize and columns.
        let core = [(0, 1, 1, RED), (1, 2, 0, GREEN), (1, 3, 3, RED), (2, 0, 2, GREEN)];
        let old = sheet(4, 4, (2.0, 2.0), 3, 2, &core);
        let moved: Vec<_> = core.iter().map(|&(f, x, y, c)| (f, x + 2, y + 2, c)).chain([(2, 7, 7, RED)]).collect();
        let new = sheet(8, 8, (4.0, 4.0), 3, 3, &moved);
        let (a, b) = (Image::decode(&old.0).unwrap(), Image::decode(&new.0).unwrap());
        let (laid, b, rect) = lay_on_union(&a, &grid_of(&old.1).unwrap(), &b, &grid_of(&new.1).unwrap()).unwrap();
        let (composed, l) = contact_sheet_in(Some(&laid), Some(&b), "old", "new", Some(&rect));
        let diff_panel = |colour: [u8; 3]| {
            (0..l.ph * l.k)
                .flat_map(|y| (0..l.pw * l.k).map(move |x| (x, y)))
                .filter(|&(x, y)| composed.data[((l.y + y) * composed.w + l.xs[2] + x) * 4..][..3] == colour)
                .count()
        };
        assert_eq!(diff_panel(HIGHLIGHT), 0, "nothing inside the old rect is lit");
        assert_eq!(diff_panel(OUTSIDE), l.k * l.k, "only the one new pixel outside it, at the panel's scale");
        // the same sprites laid on without the pivot shift would light the diff
        let unshifted = sheet(8, 8, (4.0, 4.0), 3, 3, &core);
        let c = Image::decode(&unshifted.0).unwrap();
        assert!(changed_pixels(Some(&laid), Some(&c)) > 0);
    }

    #[test]
    fn previews_are_noted_and_the_cases_counts_follow_the_findings() {
        let (a, aj) = sheet(4, 4, (0.0, 0.0), 1, 1, &[(0, 1, 1, RED)]);
        let (b, bj) = sheet(6, 6, (0.0, 0.0), 1, 1, &[(0, 1, 1, RED)]);
        let old = run_of(0, "", &[("a.png", &a), ("a.json", &aj), ("contact.png", &a), ("layers.png", &a)].map(|(n, b)| (n, b.as_slice())));
        let new = run_of(0, "", &[("a.png", &b), ("a.json", &bj), ("contact.png", &b), ("layers.png", &a)].map(|(n, b)| (n, b.as_slice())));
        let plain = judge(&old, &new, Mode::Plain, None);
        assert_eq!(plain.notes.len(), 3, "without --aligned a bigger sheet, its JSON and a preview are all changes");
        let v = judge(&old, &new, Mode::Aligned, None);
        assert!(v.notes.is_empty() && v.failures.is_empty(), "{:?}", v.notes);
        assert_eq!(v.aligned, Tally { inside: 1, ..Tally::default() });
        assert_eq!(v.info.len(), 2);
        assert!(v.info[1].starts_with("contact.png preview resized"), "{:?}", v.info);
        let o = Outcome { info: v.info, aligned: v.aligned, ..Outcome::new("render x".into()) };
        assert_eq!(summarize(&[o], 1, 0, Mode::Aligned, false).0, "1 effects, 0 acts compared; 0 changed (0 differ inside old rect); 1 aligned-identical");
        let (c, cj) = sheet(6, 6, (0.0, 0.0), 1, 1, &[(0, 2, 2, RED)]);
        let moved = judge(&old, &run_of(0, "", &[("a.png", c.as_slice()), ("a.json", cj.as_slice())]), Mode::Aligned, None);
        assert_eq!(moved.aligned, Tally { differ: 1, ..Tally::default() });
        assert_eq!(moved.notes.len(), 4, "the differing sheet, its JSON (not all PNGs are inside), and the previews missing from new: {:?}", moved.notes);
    }

    fn run_with(f: &[(&str, &[u8])]) -> Run {
        run_of(0, "", f)
    }

    #[test]
    fn a_drawing_that_moved_against_its_pivot_is_found_though_its_png_did_not_change() {
        // P1-1: both sides crop to the drawn box, so a drawing shifted as a whole writes the same PNG; only the JSON
        // pivot moves. The old frame laid on the new by pivot no longer matches.
        let (png, old_json) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        let (same, new_json) = sheet(4, 4, (3.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        assert_eq!(png, same, "the PNG is byte-identical");
        let v = judge(&run_with(&[("a.png", &png), ("a.json", &old_json)]), &run_with(&[("a.png", &png), ("a.json", &new_json)]), Mode::Aligned, None);
        assert!(!v.notes.is_empty(), "the moved drawing is a change: {:?}", v.notes);
        assert_eq!(v.aligned.differ, 1);
    }

    #[test]
    fn a_sheet_json_without_a_grid_field_is_a_change_not_frame_data() {
        let (png, old_json) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        let bare = String::from_utf8(old_json.clone()).unwrap().replace(r#","frameSize":[4,4],"pivot":[2,2],"columns":1"#, "");
        assert_ne!(bare.as_bytes(), old_json.as_slice());
        let v = judge(&run_with(&[("a.png", &png), ("a.json", &old_json)]), &run_with(&[("a.png", &png), ("a.json", bare.as_bytes())]), Mode::Aligned, None);
        assert!(!v.notes.is_empty(), "{:?}", v.notes);
    }

    #[test]
    fn a_grid_change_aligns_every_png_of_the_json_and_keeps_the_json_change_unless_all_are_inside() {
        // two layer sheets of one JSON: the grid grows by a margin; Base is identical inside, Front lost its pixel
        let (base_old, old_json) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        let (front_old, _) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 2, 2, GREEN)]);
        let (base_new, new_json) = sheet(8, 8, (4.0, 4.0), 1, 1, &[(0, 3, 3, RED)]);
        let (front_ok, _) = sheet(8, 8, (4.0, 4.0), 1, 1, &[(0, 4, 4, GREEN)]);
        let (front_bad, _) = sheet(8, 8, (4.0, 4.0), 1, 1, &[]);
        let old = run_with(&[("a.base.png", &base_old), ("a.front.png", &front_old), ("a.json", &old_json)]);
        let ok = judge(&old, &run_with(&[("a.base.png", &base_new), ("a.front.png", &front_ok), ("a.json", &new_json)]), Mode::Aligned, None);
        assert!(ok.notes.is_empty(), "all inside: the JSON change goes with them: {:?}", ok.notes);
        let bad = judge(&old, &run_with(&[("a.base.png", &base_new), ("a.front.png", &front_bad), ("a.json", &new_json)]), Mode::Aligned, None);
        assert!(bad.notes.iter().any(|n| n.starts_with("a.front.png pixels differ inside old rect")), "{:?}", bad.notes);
        assert!(bad.notes.iter().any(|n| n.starts_with("a.json")), "the JSON change stays: {:?}", bad.notes);
    }

    #[test]
    fn an_emission_sheet_is_compared_on_the_grid_of_its_layer_and_a_changed_strength_is_a_change() {
        // grey emission sheets of `a.base`: they take the grid from a.json, and the pixels that emit are the drawn ones
        let grey = |v: u8| {
            let mut px = vec![0u8; 16];
            px[5] = v;
            super::super::png::encode_png_gray(4, 4, &px)
        };
        let (_, json) = sheet(4, 4, (2.0, 2.0), 1, 1, &[]);
        let f = files(&[("a.base.emit.png", grey(200)), ("a.json", json.clone())]);
        assert_eq!(json_name(&f, "a.base.emit.png").as_deref(), Some("a.json"));
        assert_eq!(grid_for(&f, "a.base.emit.png").map(|g| g.w), Some(4));
        let same = judge(&run_with(&[("a.base.emit.png", &grey(200)), ("a.json", &json)]), &run_with(&[("a.base.emit.png", &grey(200)), ("a.json", &json)]), Mode::Aligned, None);
        assert!(same.notes.is_empty(), "{:?}", same.notes);
        let v = judge(&run_with(&[("a.base.emit.png", &grey(200)), ("a.json", &json)]), &run_with(&[("a.base.emit.png", &grey(120)), ("a.json", &json)]), Mode::Plain, None);
        assert_eq!(v.notes, ["a.base.emit.png 1 px"]);
    }

    #[test]
    fn new_pixels_beyond_an_edge_the_old_sheet_did_not_touch_are_a_change() {
        // P1-2: the old sheet's outermost rows and columns are empty in every frame, so nothing was cut there
        let (old, oj) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        let (new, nj) = sheet(8, 8, (4.0, 4.0), 1, 1, &[(0, 3, 3, RED), (0, 0, 0, GREEN)]);
        let v = judge(&run_with(&[("a.png", &old), ("a.json", &oj)]), &run_with(&[("a.png", &new), ("a.json", &nj)]), Mode::Aligned, None);
        assert!(v.notes.iter().any(|n| n.starts_with("a.png 1 new px beyond an edge the old sheet was not cut at")), "a PNG change, not only the JSON's: {:?}", v.notes);
        assert_eq!((v.aligned.beyond, v.aligned.grown), (1, 0), "counted as a change, not as growth");
    }

    #[test]
    fn new_pixels_beyond_an_edge_the_old_sheet_was_cut_at_are_only_growth() {
        // the old drawing touches the left edge (cut there); the new pixel lies beyond the left edge only
        let (old, oj) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 0, 1, RED)]);
        let (new, nj) = sheet(8, 8, (4.0, 4.0), 1, 1, &[(0, 2, 3, RED), (0, 1, 3, GREEN)]);
        let v = judge(&run_with(&[("a.png", &old), ("a.json", &oj)]), &run_with(&[("a.png", &new), ("a.json", &nj)]), Mode::Aligned, None);
        assert!(v.notes.is_empty(), "{:?}", v.notes);
        assert!(v.info.iter().any(|i| i.contains("1 new px outside")), "{:?}", v.info);
    }

    #[test]
    fn identical_means_nothing_else_changed_and_the_summary_is_one_number() {
        // P2-1 / T20: a layer sheet lost next to a sheet that is identical inside is a change, not an identical case
        let o = Outcome { notes: vec!["a.back.png missing in new".into()], aligned: Tally { inside: 1, ..Tally::default() }, ..Outcome::new("render x".into()) };
        let fine = Outcome { aligned: Tally { inside: 1, ..Tally::default() }, ..Outcome::new("render y".into()) };
        let differ = Outcome { notes: vec!["a.png pixels differ inside old rect (1 px)".into()], aligned: Tally { differ: 1, ..Tally::default() }, ..Outcome::new("render z".into()) };
        let line = summarize(&[o, fine, differ], 1, 0, Mode::Aligned, false).0;
        assert_eq!(line, "1 effects, 0 acts compared; 2 changed (1 differ inside old rect); 1 aligned-identical");
    }

    #[test]
    fn a_json_change_beyond_frame_data_stays_a_change_in_an_aligned_review() {
        // T1: an aligned review must not drop every changed JSON
        let (png, json) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        let other = String::from_utf8(json.clone()).unwrap().replace(r#"{"frames":[],"#, r#"{"frames":[],"fps":30,"#);
        let v = judge(&run_with(&[("a.png", &png), ("a.json", &json)]), &run_with(&[("a.png", &png), ("a.json", other.as_bytes())]), Mode::Aligned, None);
        assert_eq!(v.notes.len(), 1, "{:?}", v.notes);
        assert!(v.notes[0].starts_with("a.json"));
    }

    #[test]
    fn a_preview_with_changed_pixels_is_only_noted_in_an_aligned_review() {
        // T19
        let a = png(4, 4, &[(1, 1, RED)]);
        let b = png(4, 4, &[(2, 2, RED)]);
        let v = judge(&run_with(&[("contact.png", &a)]), &run_with(&[("contact.png", &b)]), Mode::Aligned, None);
        assert!(v.notes.is_empty(), "{:?}", v.notes);
        assert_eq!(v.info, ["contact.png preview changed"]);
        assert_eq!(judge(&run_with(&[("contact.png", &a)]), &run_with(&[("contact.png", &b)]), Mode::Plain, None).notes, ["contact.png 2 px"]);
    }

    #[test]
    fn a_layer_sheet_takes_its_grid_from_the_json_of_its_name() {
        // T15: `<name>.<layer>.png` has no JSON of its own, `<name>.json` is the one
        let (old, oj) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        let (new, nj) = sheet(8, 8, (4.0, 4.0), 1, 1, &[(0, 3, 3, RED)]);
        assert_eq!(grid_for(&files(&[("a.base.png", old.clone()), ("a.json", oj.clone())]), "a.base.png").map(|g| g.w), Some(4));
        let v = judge(&run_with(&[("a.base.png", &old), ("a.json", &oj)]), &run_with(&[("a.base.png", &new), ("a.json", &nj)]), Mode::Aligned, None);
        assert!(v.notes.is_empty(), "{:?}", v.notes);
        assert_eq!(v.aligned, Tally { inside: 1, ..Tally::default() });
    }

    /// The diff panel's pixels of one colour, counted in screen pixels.
    fn lit(composed: &Canvas, l: &Layout, colour: [u8; 3]) -> usize {
        (0..l.ph * l.k).flat_map(|y| (0..l.pw * l.k).map(move |x| (x, y))).filter(|&(x, y)| composed.data[((l.y + y) * composed.w + l.xs[2] + x) * 4..][..3] == colour).count()
    }

    #[test]
    fn the_contact_sheet_keeps_what_the_new_frame_cut_off_and_counts_what_the_classifier_counts() {
        // P2-2: old 4x4 with a pixel at (3,3), new 3x3 without it, same pivot: one pixel differs inside the old rect
        let old = sheet(4, 4, (0.0, 0.0), 1, 1, &[(0, 3, 3, RED)]);
        let new = sheet(3, 3, (0.0, 0.0), 1, 1, &[]);
        let (a, b) = (Image::decode(&old.0).unwrap(), Image::decode(&new.0).unwrap());
        let (ga, gb) = (grid_of(&old.1).unwrap(), grid_of(&new.1).unwrap());
        assert_eq!(align(&a, &ga, &b, &gb, [false; 4], None), What::InsidePixels { px: 1, frame: 0, delta: 255, bbox: [3, 3, 3, 3] });
        let (laid, b, rect) = lay_on_union(&a, &ga, &b, &gb).unwrap();
        assert_eq!((laid.w, laid.h), (4, 4), "the cell holds the old frame");
        assert_eq!(px_at(&laid, 3, 3), RED);
        let (composed, l) = contact_sheet_in(Some(&laid), Some(&b), "old", "new", Some(&rect));
        assert_eq!(lit(&composed, &l, HIGHLIGHT), l.k * l.k, "the one pixel, inside the old rect");
        assert_eq!(lit(&composed, &l, OUTSIDE), 0);
    }

    #[test]
    fn the_union_cell_grows_by_what_the_old_rect_reaches_beyond_the_new_frame_on_either_side() {
        let a = sheet(4, 4, (1.0, 1.0), 1, 1, &[(0, 0, 0, RED)]);
        let b = sheet(4, 4, (0.0, 0.0), 1, 1, &[(0, 0, 0, GREEN)]);
        let (ia, ib) = (Image::decode(&a.0).unwrap(), Image::decode(&b.0).unwrap());
        // the old pivot is at (1,1), the new at (0,0): the old rect starts one pixel before the new frame
        let (laid, new, rect) = lay_on_union(&ia, &grid_of(&a.1).unwrap(), &ib, &grid_of(&b.1).unwrap()).unwrap();
        assert_eq!((laid.w, laid.h, new.w, new.h), (5, 5, 5, 5));
        assert_eq!((rect.dx, rect.dy), (0, 0));
        assert_eq!(px_at(&laid, 0, 0), RED);
        assert_eq!(px_at(&new, 1, 1), GREEN);
        let (laid, new, rect) = lay_on_union(&ib, &grid_of(&b.1).unwrap(), &ia, &grid_of(&a.1).unwrap()).unwrap();
        assert_eq!((laid.w, new.w, rect.dx), (5, 5, 1));
    }

    #[test]
    fn a_sheet_larger_than_its_grid_cannot_be_aligned() {
        let (old, oj) = sheet(4, 4, (0.0, 0.0), 1, 1, &[(0, 1, 1, RED)]);
        let (new, nj) = sheet(4, 4, (0.0, 0.0), 1, 1, &[(0, 1, 1, GREEN)]);
        let wide = nj.clone();
        let big = String::from_utf8(wide).unwrap().replace(r#""frameSize":[4,4]"#, r#""frameSize":[2,2]"#);
        let v = judge(&run_with(&[("a.png", &old), ("a.json", &oj)]), &run_with(&[("a.png", &new), ("a.json", big.as_bytes())]), Mode::Aligned, None);
        assert!(v.notes.iter().any(|n| n.starts_with("a.png cannot be aligned")), "a 4x4 image is not a 2x2 frame grid: {:?}", v.notes);
    }

    #[test]
    fn the_seed_case_avoids_the_seed_an_effect_has_by_default() {
        assert_eq!(alt_seed(&[None, Some(3)]), "7");
        assert_eq!(alt_seed(&[Some(7), None]), "8");
        assert_eq!(alt_seed(&[Some(8), Some(7)]), "9");
        assert_eq!(default_seed("options: r#\"{ \"size\": 1, \"seed\": 7 }\"#"), Some(7));
        assert_eq!(default_seed(r#"options: "{ "seed":12, "x": 1 }""#), Some(12));
        assert_eq!(default_seed("no options"), None);
        let case = Case { id: "a/b".into(), kind: Kind::Seed, seed: "8".into() };
        assert_eq!(case.label(), "render --seed 8 --flat a/b");
        assert!(case.args(Path::new("out")).windows(2).any(|w| w == ["--seed", "8"]));
    }

    #[test]
    fn a_pattern_that_matches_nothing_stops_the_review() {
        let ids: Vec<String> = ["fire/a", "ice/b"].iter().map(|s| s.to_string()).collect();
        let sel = select_ids(&["fire".into(), "nope".into()], &ids, &ids);
        assert_eq!(selection_problem(&sel).as_deref(), Some("a pattern matched no effect"));
        assert_eq!(selection_problem(&select_ids(&["fire".into()], &ids, &ids)), None);
        assert_eq!(selection_problem(&select_ids(&[], &[], &[])).as_deref(), Some("no effects to compare"));
    }

    #[test]
    fn the_summary_says_when_nothing_was_compared() {
        let o = Outcome::new("render x".into());
        let (line, code) = summarize(&[o], 1, 0, Mode::Plain, true);
        assert_eq!((line.as_str(), code), ("1 effects, 0 acts compared; 0 changed; base is HEAD and the tree is clean: nothing to compare", 0));
    }

    #[test]
    fn a_json_difference_is_named_by_its_keys() {
        let (png, json) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        let other = String::from_utf8(json.clone()).unwrap().replace(r#"{"frames":[],"#, r#"{"frames":[],"fps":30,"#);
        let v = judge(&run_with(&[("a.png", &png), ("a.json", &json)]), &run_with(&[("a.png", &png), ("a.json", other.as_bytes())]), Mode::Aligned, None);
        assert_eq!(v.notes, ["a.json differs in fps (missing in old)"]);
        let bare = String::from_utf8(json.clone()).unwrap().replace(r#","pivot":[2,2]"#, "");
        let v = judge(&run_with(&[("a.png", &png), ("a.json", &json)]), &run_with(&[("a.png", &png), ("a.json", bare.as_bytes())]), Mode::Aligned, None);
        assert_eq!(v.notes, ["a.json differs in meta.pixelfx.pivot (missing in new)"]);
    }

    #[test]
    fn against_a_smaller_canvas_new_pixels_inside_it_are_a_change_and_only_those_beyond_it_are_growth() {
        // old: a 4x4 crop (pivot 2,2) of an 8x8 canvas (rel to the pivot: -4..4) with one drawn pixel; new frame 12x12
        // (pivot 6,6): the old pixel at (5,5), the old canvas spans (2..10) and the old crop (4..8)
        let canvas = Some([-4.0, -4.0, 4.0, 4.0]);
        let (old, oj) = sheet(4, 4, (2.0, 2.0), 1, 1, &[(0, 1, 1, RED)]);
        let o = run_with(&[("a.png", &old), ("a.json", &oj)]);
        let run = |extra: (usize, usize)| {
            let (new, nj) = sheet(12, 12, (6.0, 6.0), 1, 1, &[(0, 5, 5, RED), (0, extra.0, extra.1, GREEN)]);
            judge(&o, &run_with(&[("a.png", &new), ("a.json", &nj)]), Mode::Canvas, canvas)
        };
        let inside = run((3, 3));
        assert!(inside.notes.iter().any(|n| n.starts_with("a.png pixels differ inside old rect")), "inside the old canvas, outside the old drawing: {:?}", inside.notes);
        let beyond = run((0, 0));
        assert!(beyond.notes.is_empty(), "{:?}", beyond.notes);
        assert_eq!(beyond.aligned, Tally { inside: 1, grown: 1, ..Tally::default() });
        assert!(beyond.info[0].contains("1 new px outside"), "{:?}", beyond.info);
        let unknown = judge(&o, &run_with(&[("a.png", &sheet(12, 12, (6.0, 6.0), 1, 1, &[]).0), ("a.json", &sheet(12, 12, (6.0, 6.0), 1, 1, &[]).1)]), Mode::Canvas, None);
        assert!(unknown.notes.iter().any(|n| n.contains("old canvas unknown")), "{:?}", unknown.notes);
        assert!(parse(&["--canvas".to_string()]).is_some_and(|a| a.mode == Mode::Canvas && a.mode.aligned()));
    }

    #[test]
    fn an_act_frames_pad_outside_the_old_canvas_is_growth_not_difference() {
        // the act frame is the canvas plus a pad, and the old canvas clipped at its own edge, inside the frame
        let canvas = Some([-3.0, -3.0, 3.0, 3.0]);
        let (old, oj) = sheet(10, 10, (5.0, 5.0), 1, 1, &[(0, 4, 4, RED)]);
        let (new, nj) = sheet(10, 10, (5.0, 5.0), 1, 1, &[(0, 4, 4, RED), (0, 0, 5, GREEN)]);
        let v = judge(&run_with(&[("a.png", &old), ("a.json", &oj)]), &run_with(&[("a.png", &new), ("a.json", &nj)]), Mode::Canvas, canvas);
        assert!(v.notes.is_empty(), "{:?}", v.notes);
        assert_eq!(v.aligned.grown, 1);
    }

    #[test]
    fn the_canvas_edge_is_the_line_between_a_difference_and_growth_to_the_pixel() {
        // canvas [-3, 3) of a 10 x 10 frame about (5, 5): pixels 2..=7 in both directions
        let canvas = Some([-3.0, -3.0, 3.0, 3.0]);
        let (old, oj) = sheet(10, 10, (5.0, 5.0), 1, 1, &[(0, 4, 4, RED)]);
        let o = run_with(&[("a.png", &old), ("a.json", &oj)]);
        let judged = |x: usize, y: usize| {
            let (new, nj) = sheet(10, 10, (5.0, 5.0), 1, 1, &[(0, 4, 4, RED), (0, x, y, GREEN)]);
            judge(&o, &run_with(&[("a.png", &new), ("a.json", &nj)]), Mode::Canvas, canvas)
        };
        for (x, y) in [(2, 5), (7, 5), (5, 2), (5, 7)] {
            let v = judged(x, y);
            assert!(v.notes.iter().any(|n| n.starts_with("a.png pixels differ inside old rect (1 px")), "({x}, {y}) is on the canvas: {:?}", v.notes);
        }
        for (x, y) in [(1, 5), (8, 5), (5, 1), (5, 8)] {
            let v = judged(x, y);
            assert!(v.notes.is_empty() && v.aligned.grown == 1, "({x}, {y}) is off the canvas: {:?} {}", v.notes, v.aligned.grown);
        }
    }

    #[test]
    fn the_contact_sheet_paints_growth_beyond_the_old_canvas_apart_from_changes() {
        // old frame 10 x 10 about (5, 5), canvas pixels 2..=7; a red pixel on it and a dummy pixel outside it
        let canvas = [-3.0, -3.0, 3.0, 3.0];
        let (old, oj) = sheet(10, 10, (5.0, 5.0), 1, 1, &[(0, 4, 4, RED), (0, 0, 9, RED)]);
        // new: the canvas pixel recoloured, the dummy pixel recoloured, a new one in the old frame beyond the canvas
        let (new, nj) = sheet(10, 10, (5.0, 5.0), 1, 1, &[(0, 4, 4, GREEN), (0, 0, 9, GREEN), (0, 0, 1, GREEN)]);
        let (a, b) = (Image::decode(&old).unwrap(), Image::decode(&new).unwrap());
        let (ga, gb) = (grid_of(&oj).unwrap(), grid_of(&nj).unwrap());
        let (ca, cg, on) = on_canvas(&a, &ga, canvas).unwrap();
        let (laid, b, rect) = lay_on_canvas(&ca, &cg, on, &b, &gb).unwrap();
        let (composed, l) = contact_sheet_in(Some(&laid), Some(&b), "old", "new", Some(&rect));
        let diff = |x: usize, y: usize| {
            let i = ((l.y + y * l.k) * composed.w + l.xs[2] + x * l.k) * 4;
            composed.data[i..i + 3].to_vec()
        };
        assert_eq!(diff(4, 4), HIGHLIGHT.to_vec(), "a recoloured pixel on the canvas is a change");
        assert_eq!(diff(0, 9), HIGHLIGHT.to_vec(), "a recoloured dummy pixel outside the canvas is a change");
        assert_eq!(diff(0, 1), OUTSIDE.to_vec(), "a new pixel outside the canvas, inside the old frame, is growth");
    }

    #[test]
    fn an_act_sheet_is_compared_whole_what_the_old_frame_shows_outside_the_canvas_is_not_dropped() {
        // the actor, the dummy and debris of an act lie outside the effect canvas and the old canvas never clipped them
        let canvas = Some([-3.0, -3.0, 3.0, 3.0]);
        let (old, oj) = sheet(10, 10, (5.0, 5.0), 1, 1, &[(0, 4, 4, RED), (0, 0, 5, RED)]);
        let o = run_with(&[("a.png", &old), ("a.json", &oj)]);
        let judged = |px: &[(usize, usize, usize, [u8; 4])], size: usize, pivot: f64| {
            let (new, nj) = sheet(size, size, (pivot, pivot), 1, 1, px);
            judge(&o, &run_with(&[("a.png", &new), ("a.json", &nj)]), Mode::Canvas, canvas)
        };
        let recoloured = judged(&[(0, 4, 4, RED), (0, 0, 5, GREEN)], 10, 5.0);
        assert!(recoloured.notes.iter().any(|n| n.starts_with("a.png pixels differ inside old rect (1 px")), "{:?}", recoloured.notes);
        // the new, smaller frame cut the old pixel at x -5 off
        let cut_off = judged(&[(0, 2, 2, RED)], 6, 3.0);
        assert!(cut_off.notes.iter().any(|n| n.starts_with("a.png pixels differ inside old rect (1 px")), "{:?}", cut_off.notes);
        // a new pixel where the old frame was empty outside the canvas stays growth, beside an unchanged old one
        let grown = judged(&[(0, 4, 4, RED), (0, 0, 5, RED), (0, 0, 6, GREEN)], 10, 5.0);
        assert!(grown.notes.is_empty(), "{:?}", grown.notes);
        assert_eq!(grown.aligned.grown, 1);
    }

    #[test]
    fn the_old_canvas_is_found_from_a_whole_canvas_contact_sheet_and_the_cropped_sheet() {
        // canvas 10x8, origin (5,6); drawn at canvas (3,2) and (6,5) in frame 0 and (4,3) in frame 1; the crop is the
        // drawn box plus 1 px: offset (2,1), 6x6, pivot (3,5)
        let (w, h, n, cols) = (10usize, 8usize, 2usize, 2usize);
        let (cw, ch) = (8 + cols * (w + 8), 30 + (h + 24) + 8);
        let mut rgba: Vec<u8> = (0..cw * ch).flat_map(|_| [CONTACT_BG[0], CONTACT_BG[1], CONTACT_BG[2], 255]).collect();
        for (f, x, y) in [(0, 3, 2), (0, 6, 5), (1, 4, 3)] {
            rgba[((46 + y) * cw + 8 + f * (w + 8) + x) * 4..][..4].copy_from_slice(&RED);
        }
        let contact = Image { w: cw, h: ch, rgba };
        let (sheet_png, json) = sheet(6, 6, (3.0, 5.0), n, cols, &[(0, 1, 1, RED), (0, 4, 4, RED), (1, 2, 2, RED)]);
        let (img, g) = (Image::decode(&sheet_png).unwrap(), grid_of(&json).unwrap());
        assert_eq!(canvas_rel(&contact, (w, h), &img, &g), Some([-5.0, -6.0, 5.0, 2.0]));
        // a contact sheet of another layout is not guessed at
        let odd = Image { w: cw + 1, h: ch, rgba: vec![0; (cw + 1) * ch * 4] };
        assert_eq!(canvas_rel(&odd, (w, h), &img, &g), None);
    }

    #[test]
    fn a_drawing_too_faint_to_pin_the_crop_is_placed_by_the_closest_colours_or_not_at_all() {
        // canvas 10x6 on the contact sheet's backdrop, one pixel a hair off it at (5,3); the sheet is a 3x3 crop around it
        let (w, h) = (10usize, 6usize);
        let (cw, ch) = (8 + (w + 8), 30 + (h + 24) + 8);
        let bg = [CONTACT_BG[0], CONTACT_BG[1], CONTACT_BG[2], 255];
        let contact = |dots: &[(usize, usize)]| {
            let mut rgba: Vec<u8> = (0..cw * ch).flat_map(|_| bg).collect();
            for &(x, y) in dots {
                rgba[((46 + y) * cw + 8 + x) * 4..][..4].copy_from_slice(&[13, 11, 16, 255]);
            }
            Image { w: cw, h: ch, rgba }
        };
        let (png, json) = sheet(3, 3, (1.0, 1.0), 1, 1, &[(0, 1, 1, [13, 11, 16, 255])]);
        let (img, g) = (Image::decode(&png).unwrap(), grid_of(&json).unwrap());
        assert_eq!(canvas_rel(&contact(&[(5, 3)]), (w, h), &img, &g), Some([-5.0, -3.0, 5.0, 3.0]));
        // nothing on the contact sheet to tell one place from another
        assert_eq!(canvas_rel(&contact(&[]), (w, h), &img, &g), None);
    }

    #[test]
    fn list_sizes_are_read_per_effect() {
        let out = "arcane/arcane-beam             loop 1.2s   264x100  actor  A beam 12x34 here\nice/frost-nova                 once 3.4s   288x192         Frost.\n\n2 effects\n";
        let sizes = parse_list(out);
        assert_eq!(sizes.get("arcane/arcane-beam"), Some(&(264, 100)));
        assert_eq!(sizes.get("ice/frost-nova"), Some(&(288, 192)));
        assert_eq!(sizes.len(), 2);
    }

    #[test]
    fn two_reviews_cannot_run_in_one_tree_at_once() {
        // they share target/review/run: the second would wipe the first one's sandboxes mid-case
        let dir = std::env::temp_dir().join(format!("pfx-review-lock-{}", std::process::id()));
        let first = lock_run(&dir).expect("the first takes the lock");
        let second = lock_run(&dir);
        assert!(second.as_ref().is_err_and(|e| e.contains("another review")), "{:?}", second.err());
        drop(first);
        // Dropping the file releases the lock, but a process another test forks in that instant holds a copy of the
        // descriptor (and so the lock) until its exec closes it: the release is seen within a few milliseconds.
        let released = (0..500).any(|_| lock_run(&dir).is_ok() || {
            std::thread::sleep(std::time::Duration::from_millis(2));
            false
        });
        assert!(released, "released with the first");
        let _ = fs::remove_dir_all(&dir);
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


    // ----- the decision functions the end-to-end test below cannot reach one by one -----

    #[test]
    fn the_top_level_frame_list_is_no_json_difference_but_any_other_frames_key_is() {
        let parse = |s: &str| json_parse(s).unwrap();
        let (a, b) = (parse(r#"{"frames":[1],"meta":{"pixelfx":{"frames":2}}}"#), parse(r#"{"frames":[2],"meta":{"pixelfx":{"frames":3}}}"#));
        assert_eq!(json_delta(&a, &b), ["meta.pixelfx.frames"]);
        assert!(json_delta(&parse(r#"{"frames":[1]}"#), &parse(r#"{"frames":[2]}"#)).is_empty());
    }

    #[test]
    fn the_old_sheet_is_laid_out_as_its_frame_and_the_canvas_together() {
        // a crop inside the canvas becomes the canvas; an act frame holding the canvas stays the whole frame
        let (png, json) = sheet(4, 4, (2.0, 2.0), 2, 2, &[(0, 1, 1, RED), (1, 3, 0, GREEN)]);
        let (img, g) = (Image::decode(&png).unwrap(), grid_of(&json).unwrap());
        let (laid, lg, rect) = on_canvas(&img, &g, [-4.0, -3.0, 4.0, 3.0]).unwrap();
        assert_eq!((lg.w, lg.h, lg.pivot, rect), (8, 6, (4.0, 3.0), [0, 0, 8, 6]));
        assert_eq!(px_at(&laid, 3, 2), RED, "frame 0: the old (1,1) lies at (3,2)");
        assert_eq!(px_at(&laid, 8 + 5, 1), GREEN, "frame 1 starts at x 8: the old (3,0) lies at (5,1)");
        let (frame, fg, rect) = on_canvas(&img, &g, [-1.0, -1.0, 1.0, 1.0]).unwrap();
        assert_eq!((fg.w, fg.h, fg.pivot, rect, frame.w), (4, 4, (2.0, 2.0), [1, 1, 3, 3], 8));
        assert_eq!(px_at(&frame, 1, 1), RED);
        assert!(on_canvas(&img, &g, [-0.5, -1.0, 1.0, 1.0]).is_none(), "a canvas that is not whole pixels");
    }

    #[test]
    fn a_place_where_the_contact_sheet_shows_drawing_the_sheet_lacks_is_no_place_for_the_crop() {
        // canvas 10x6; the sheet is a 3x3 crop with one strong pixel in its middle; the contact sheet shows that
        // pixel at (5,3) and, in the same frame, another next to it where the crop has nothing drawn
        let (w, h) = (10usize, 6usize);
        let (cw, ch) = (8 + (w + 8), 30 + (h + 24) + 8);
        let contact = |dots: &[(usize, usize)]| {
            let mut rgba: Vec<u8> = (0..cw * ch).flat_map(|_| [CONTACT_BG[0], CONTACT_BG[1], CONTACT_BG[2], 255]).collect();
            for &(x, y) in dots {
                rgba[((46 + y) * cw + 8 + x) * 4..][..4].copy_from_slice(&RED);
            }
            Image { w: cw, h: ch, rgba }
        };
        let (png, json) = sheet(3, 3, (1.0, 1.0), 1, 1, &[(0, 1, 1, RED)]);
        let (img, g) = (Image::decode(&png).unwrap(), grid_of(&json).unwrap());
        assert_eq!(canvas_rel(&contact(&[(5, 3)]), (w, h), &img, &g), Some([-5.0, -3.0, 5.0, 3.0]));
        let mut beside = contact(&[(5, 3)]);
        beside.rgba[((46 + 3) * cw + 8 + 6) * 4..][..4].copy_from_slice(&GREEN);
        assert_eq!(canvas_rel(&beside, (w, h), &img, &g), None, "drawing the sheet lacks");
        assert_eq!(canvas_rel(&contact(&[]), (w, h), &img, &g), None, "and the sheet's strong pixel must show");
        // a strong pixel of the sheet the contact sheet does not show rules out the only place that covers the drawing
        let (png, json) = sheet(4, 3, (1.0, 1.0), 1, 1, &[(0, 1, 1, RED), (0, 2, 1, RED), (0, 0, 0, [15, 11, 16, 255])]);
        let (img, g) = (Image::decode(&png).unwrap(), grid_of(&json).unwrap());
        assert_eq!(canvas_rel(&contact(&[(5, 3), (6, 3)]), (w, h), &img, &g), None);
        let (png, json) = sheet(4, 3, (1.0, 1.0), 1, 1, &[(0, 1, 1, RED), (0, 2, 1, RED)]);
        let (img, g) = (Image::decode(&png).unwrap(), grid_of(&json).unwrap());
        assert_eq!(canvas_rel(&contact(&[(5, 3), (6, 3)]), (w, h), &img, &g), Some([-5.0, -3.0, 5.0, 3.0]), "without it the place is found");
    }

    // ----- end to end: stub binaries that "render" by copying fixtures -----

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pfx-review-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(dir: &Path, rel: &str, bytes: &[u8]) {
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// A CLI that answers `list` with `data/list.txt`, an act with `data/<id>/act/*`, the canvas probe (`--no-actor`)
    /// with `data/<id>/contact.png` and any other render with `data/<id>/<layered|flat|seed>/*`.
    fn stub_cli(path: &Path, data: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let script = r#"#!/bin/sh
D='@DATA@'
case "$1" in
list) cat "$D/list.txt" ;;
act) mkdir -p "$PIXELFX_ROOT/records/act" && cp "$D/$2/act"/* "$PIXELFX_ROOT/records/act/" ;;
render)
  id=$2; shift 2; out=; kind=layered; seed=; flat=; probe=
  while [ $# -gt 0 ]; do
    case "$1" in --out) out=$2; shift ;; --seed) seed=1; shift ;; --flat) flat=1 ;; --no-actor) probe=1 ;; esac
    shift
  done
  mkdir -p "$out/$id"
  if [ -n "$probe" ]; then
    cp "$D/$id/contact.png" "$out/$id/contact.png"
  else
    if [ -n "$seed" ]; then kind=seed; elif [ -n "$flat" ]; then kind=flat; fi
    cp "$D/$id/$kind"/* "$out/$id/"
  fi ;;
esac
"#;
        fs::write(path, script.replace("@DATA@", &data.to_string_lossy())).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// `json` saying the effect has an act.
    fn with_act(json: &[u8]) -> Vec<u8> {
        String::from_utf8(json.to_vec()).unwrap().replace("\"pixelfx\":{", "\"pixelfx\":{\"act\":{},").into_bytes()
    }

    /// What an effect `t/<name>` writes under each kind of case: the same sheet in all three renders, the layered one
    /// as its `base` layer, and an act sheet when given.
    fn effect_data(data: &Path, name: &str, sheet: &(Vec<u8>, Vec<u8>), act: Option<&(Vec<u8>, Vec<u8>)>, contact: Option<&[u8]>) {
        let id = format!("t/{name}");
        let json = if act.is_some() { with_act(&sheet.1) } else { sheet.1.clone() };
        for kind in ["flat", "seed"] {
            put(data, &format!("{id}/{kind}/{name}.png"), &sheet.0);
            put(data, &format!("{id}/{kind}/{name}.json"), &json);
        }
        put(data, &format!("{id}/layered/{name}.base.png"), &sheet.0);
        put(data, &format!("{id}/layered/{name}.json"), &json);
        if let Some(act) = act {
            put(data, &format!("{id}/act/t-{name}.sheet.png"), &act.0);
            put(data, &format!("{id}/act/t-{name}.sheet.json"), &act.1);
        }
        if let Some(contact) = contact {
            put(data, &format!("{id}/contact.png"), contact);
        }
    }

    #[test]
    fn a_canvas_review_runs_every_case_of_an_effect_with_the_canvas_found_once_and_writes_what_it_found() {
        let t = scratch("e2e");
        let (old_data, new_data) = (t.join("old-data"), t.join("new-data"));
        let (old_bin, new_bin, old_tree, new_tree, run, sheets) = (t.join("old-cli"), t.join("new-cli"), t.join("old-tree"), t.join("new-tree"), t.join("run"), t.join("sheets"));
        stub_cli(&old_bin, &old_data);
        stub_cli(&new_bin, &new_data);
        for tree in [&old_tree, &new_tree] {
            fs::create_dir_all(tree.join("crates/pixelfx-effects/src/fx")).unwrap();
        }
        let list = "t/e   loop 1s   10x6   actor  d\nt/f   loop 1s   10x6   actor  d\nt/h   loop 1s   10x6   d\n";
        put(&old_data, "list.txt", list.as_bytes());
        // the old canvas is 10x6 with its origin at (5,3); the sheets are the 3x3 crop around the one drawn pixel
        let (cw, ch) = (8 + (10 + 8), 30 + (6 + 24) + 8);
        let mut contact: Vec<u8> = (0..cw * ch).flat_map(|_| [CONTACT_BG[0], CONTACT_BG[1], CONTACT_BG[2], 255]).collect();
        contact[((46 + 3) * cw + 8 + 5) * 4..][..4].copy_from_slice(&RED);
        let contact = encode_png(cw, ch, &contact);
        let crop = sheet(3, 3, (1.0, 1.0), 1, 1, &[(0, 1, 1, RED)]);
        // t/e: new pixels inside the old canvas (change), beyond it (growth), and in the act beyond the canvas but
        // where the old frame showed something (change)
        let old_act = sheet(12, 8, (6.0, 4.0), 1, 1, &[(0, 6, 4, RED), (0, 0, 4, RED)]);
        let new_act = sheet(14, 10, (7.0, 5.0), 1, 1, &[(0, 7, 5, RED), (0, 1, 5, GREEN)]);
        let new_e = sheet(8, 12, (4.0, 6.0), 1, 1, &[(0, 4, 6, RED), (0, 1, 6, GREEN), (0, 4, 1, GREEN)]);
        effect_data(&old_data, "e", &crop, Some(&old_act), Some(&contact));
        effect_data(&new_data, "e", &new_e, Some(&new_act), None);
        // t/f: only growth beyond the old canvas
        let new_f = sheet(12, 12, (6.0, 6.0), 1, 1, &[(0, 6, 6, RED), (0, 6, 1, GREEN)]);
        effect_data(&old_data, "f", &crop, None, Some(&contact));
        effect_data(&new_data, "f", &new_f, None, None);
        // t/h: an act in the old build only
        effect_data(&old_data, "h", &crop, Some(&old_act), None);
        effect_data(&new_data, "h", &crop, None, None);

        let sizes = parse_list(list);
        let side = |mode| Sides { old_bin: &old_bin, old_tree: &old_tree, new_bin: &new_bin, new_tree: &new_tree, run: &run, sheets: &sheets, old_sha: "0123456789abcdef", mode, sizes: &sizes };
        let canvas = side(Mode::Canvas);
        let e = review_effect(&canvas, "t/e", Presence::Both).unwrap();
        let labels: Vec<&str> = e.outcomes.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(labels, ["render --flat t/e", "render t/e", "render --seed 7 --flat t/e", "act t/e"]);
        assert_eq!(e.acts, 1);
        for o in &e.outcomes {
            // the canvas reached every case: nothing is "unknown", and what lay inside it differs
            assert!(o.failures.is_empty(), "{}: {:?}", o.label, o.failures);
            assert!(o.notes.iter().any(|n| n.contains("pixels differ inside old rect")), "{}: {:?}", o.label, o.notes);
            assert!(!o.notes.iter().any(|n| n.contains("canvas unknown")), "{}: {:?}", o.label, o.notes);
            assert!(!o.sheets.is_empty() && o.sheets.iter().all(|s| sheets.join(&s.file).is_file()), "{}: a contact sheet per changed image", o.label);
        }
        // the flat case's contact sheet lays the old CANVAS on the new frame: wider than the new frame, which the
        // 3x3 crop is not
        let (old_img, old_grid) = (Image::decode(&crop.0).unwrap(), grid_of(&crop.1).unwrap());
        let (new_img, new_grid) = (Image::decode(&new_e.0).unwrap(), grid_of(&new_e.1).unwrap());
        let dims = |laid: Option<(Image, Image, OldRect)>| {
            let (a, b, rect) = laid.unwrap();
            let (c, _) = contact_sheet_in(Some(&a), Some(&b), "old 0123456789", "new", Some(&rect));
            (c.w, c.h)
        };
        let (ca, cg, _) = on_canvas(&old_img, &old_grid, [-5.0, -3.0, 5.0, 3.0]).unwrap();
        let (on_canvas_dims, on_crop_dims) = (dims(lay_on_union(&ca, &cg, &new_img, &new_grid)), dims(lay_on_union(&old_img, &old_grid, &new_img, &new_grid)));
        assert_ne!(on_canvas_dims, on_crop_dims, "the fixture tells the canvas from the crop");
        let written = Image::decode(&fs::read(sheets.join(&e.outcomes[0].sheets[0].file)).unwrap()).unwrap();
        assert_eq!((written.w, written.h), on_canvas_dims);

        // only growth: no change, but a contact sheet to look at, counted as grown
        let f = review_effect(&canvas, "t/f", Presence::Both).unwrap();
        assert_eq!(f.outcomes.len(), 3);
        for o in &f.outcomes {
            assert!(o.notes.is_empty() && o.failures.is_empty(), "{}: {:?} {:?}", o.label, o.notes, o.failures);
            assert_eq!(o.aligned.grown, 1, "{}", o.label);
            assert!(!o.sheets.is_empty() && o.sheets.iter().all(|s| sheets.join(&s.file).is_file()), "{}: growth gets its contact sheet", o.label);
        }

        // an act in one build only is itself the change, in every mode
        let h = review_effect(&side(Mode::Plain), "t/h", Presence::Both).unwrap();
        assert!(h.outcomes.iter().any(|o| o.label == "act t/h" && o.notes == ["act only in old"]), "{:?}", h.outcomes.iter().map(|o| (&o.label, &o.notes)).collect::<Vec<_>>());
        assert_eq!(h.acts, 0);

        // the whole run: the report, the index and the summary
        let ids: Vec<String> = ["t/e", "t/f"].map(String::from).to_vec();
        let report = compare(&canvas, &ids, &ids, &ids, 2, Some("main"), false).unwrap();
        assert_eq!(report.summary, "2 effects, 1 acts compared; 4 changed (4 differ inside old rect); 0 aligned-identical; 3 grown beyond cut edges only");
        assert_eq!(report.code, 0);
        assert_eq!(report.lines.iter().filter(|l| l.starts_with("changed ")).count(), 4);
        let index = fs::read_to_string(report.index.expect("an index of the contact sheets")).unwrap();
        assert!(index.contains("render-flat__t__e--e.png") && index.contains("actsheet__t__e--t-e.sheet.png") && index.contains("render-flat__t__f--f.png"), "{index}");
        let same = compare(&canvas, &ids, &ids, &ids, 2, None, true).unwrap();
        assert!(same.summary.ends_with("; base is HEAD and the tree is clean: nothing to compare"), "{}", same.summary);
        let _ = fs::remove_dir_all(&t);
    }

    #[test]
    fn only_tracked_changes_make_the_tree_differ_from_its_base() {
        // untracked files (an index.html of a review, scratch) are not what the build sees of a revision
        let tmp = scratch("clean");
        sh(&tmp, &["init", "-q"]);
        fs::write(tmp.join("x.txt"), "one").unwrap();
        sh(&tmp, &["add", "x.txt"]);
        sh(&tmp, &["commit", "-q", "-m", "one"]);
        let head = sh(&tmp, &["rev-parse", "HEAD"]);
        assert!(tree_unchanged(&tmp, &head).unwrap());
        fs::write(tmp.join("scratch.txt"), "x").unwrap();
        assert!(tree_unchanged(&tmp, &head).unwrap(), "an untracked file is no change");
        fs::write(tmp.join("x.txt"), "two").unwrap();
        assert!(!tree_unchanged(&tmp, &head).unwrap(), "a tracked edit is");
        assert!(!tree_unchanged(&tmp, "0123456789abcdef0123456789abcdef01234567").unwrap(), "and another base is");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_faint_drawing_that_fits_many_places_is_placed_without_scanning_every_pixel_of_each() {
        // 441 places fit (nothing is drawn strongly): scanning the whole canvas of every sampled frame for each took
        // 26 s here, the 100 x 60 crop in a 120 x 80 canvas; the answer must come in well under a second
        let (w, h, n) = (120usize, 80usize, 24usize);
        let (cw, ch) = (8 + (w + 8) * 12, 30 + n.div_ceil(12) * (h + 24) + 8);
        let mut rgba: Vec<u8> = (0..cw * ch).flat_map(|_| [CONTACT_BG[0], CONTACT_BG[1], CONTACT_BG[2], 255]).collect();
        let cols = 12;
        let dots: Vec<(usize, usize, usize)> = (0..n).map(|i| (i, 40 + i, 30)).collect();
        for &(i, x, y) in &dots {
            rgba[((30 + (i / cols) * (h + 24) + 16 + y) * cw + 8 + (i % cols) * (w + 8) + x) * 4..][..4].copy_from_slice(&[13, 11, 16, 255]);
        }
        let contact = Image { w: cw, h: ch, rgba };
        let px: Vec<(usize, usize, usize, [u8; 4])> = dots.iter().map(|&(i, x, y)| (i, x - 10, y - 10, [13, 11, 16, 255])).collect();
        let (png, json) = sheet(100, 60, (10.0, 10.0), n, 12, &px);
        let (img, g) = (Image::decode(&png).unwrap(), grid_of(&json).unwrap());
        let t0 = std::time::Instant::now();
        let r = canvas_rel(&contact, (w, h), &img, &g);
        assert_eq!(r, Some([-20.0, -20.0, 100.0, 60.0]), "the dots move one pixel a frame, which only the crop's true place follows");
        assert!(t0.elapsed() < std::time::Duration::from_secs(5), "{:?}", t0.elapsed());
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
