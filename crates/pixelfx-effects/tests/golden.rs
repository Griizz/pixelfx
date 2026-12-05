//! Golden parity harness: replays every case captured from the original JS CLI (at commit 5294518, by
//! tests/capture-golden.sh, removed with the JS) against the `pixelfx` binary and compares stdout, stderr,
//! exit code and written files.
//!
//! Text must match exactly after one fixed substitution table (the JS → Rust CLI rename):
//!   `node tools/X.mjs` → `pixelfx X`,   `src/fx/….js` → `src/fx/….rs`.
//! `check`'s timing notes (`slow: N ms a frame`) are ignored on both sides. An image golden kept whole must have
//! the same size, with every 8-bit channel within ±1; one kept as `<file>.pixels` (size and SHA-256 of its
//! decoded RGBA, so the goldens stay small enough to commit) must decode to exactly those pixels. Every output
//! that isn't byte-identical is listed in target/golden-report.txt.
//!
//! GOLDEN_FILTER=<substring> runs only matching cases. GOLDEN_BLESS=1 rewrites every image golden from the current
//! output (a `.pixels` file gets the new size and SHA-256, a whole image is replaced) instead of comparing it; text,
//! stdout, stderr and exit codes are still compared, never blessed.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const BIN: &str = env!("CARGO_BIN_EXE_pixelfx");
/// The effects crate, where the tests and their cases live.
const CRATE: &str = env!("CARGO_MANIFEST_DIR");
/// The workspace root: the effect sources, the root of non-sandbox cases and the shared target directory.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Outcome {
    failures: Vec<String>,
    inexact: Vec<String>,
}

#[test]
fn golden() {
    let dir = Path::new(CRATE).join("tests/golden");
    assert!(dir.is_dir(), "no goldens at {} (they were captured from the JS CLI before it was removed)", dir.display());
    let filter = std::env::var("GOLDEN_FILTER").unwrap_or_default();
    let mut cases: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("args").is_file() && p.file_name().unwrap().to_string_lossy().contains(&filter))
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no golden cases match {filter:?}");

    let next = AtomicUsize::new(0);
    let out = Mutex::new(Outcome { failures: vec![], inexact: vec![] });
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(case) = cases.get(i) else { break };
                let (fails, inexact) = run_case(case);
                let mut o = out.lock().unwrap();
                o.failures.extend(fails);
                o.inexact.extend(inexact);
            });
        }
    });
    let mut o = out.into_inner().unwrap();
    o.failures.sort();
    o.inexact.sort();
    let report = Path::new(ROOT).join("target/golden-report.txt");
    let _ = fs::create_dir_all(report.parent().unwrap());
    let text = format!(
        "{} cases, {} failures, {} outputs not byte-identical (within tolerance)\n\nFAILURES\n{}\n\nNOT BYTE-IDENTICAL\n{}\n",
        cases.len(),
        o.failures.len(),
        o.inexact.len(),
        o.failures.join("\n"),
        o.inexact.join("\n")
    );
    fs::write(&report, &text).unwrap();
    if !o.failures.is_empty() {
        let shown: Vec<_> = o.failures.iter().take(40).cloned().collect();
        panic!("{} golden failures (full list: {}):\n{}", o.failures.len(), report.display(), shown.join("\n"));
    }
}

fn run_case(case: &Path) -> (Vec<String>, Vec<String>) {
    let name = case.file_name().unwrap().to_string_lossy().to_string();
    let mut fails = vec![];
    let mut inexact = vec![];
    let args: Vec<String> = fs::read_to_string(case.join("args")).unwrap().lines().map(String::from).collect();
    let tmp = std::env::temp_dir().join(format!("pfx-golden-rs-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let work = tmp.join("work");
    fs::create_dir_all(&work).unwrap();
    let uses_root = case.join("root").exists();
    let root = if uses_root {
        let r = tmp.join("root");
        let fx = "crates/pixelfx-effects/src/fx";
        copy_tree(&Path::new(ROOT).join(fx), &r.join(fx), &|p| p.extension().map_or(false, |e| e == "rs"));
        // inputs (index's README) were captured from the JS repo: give them the same rename as the expected text
        let input = case.join("input");
        if input.is_dir() {
            copy_tree(&input, &r, &|_| true);
            for f in list_files(&input) {
                let p = r.join(&f);
                if let Ok(text) = fs::read_to_string(&p) {
                    fs::write(&p, substitute(&text)).unwrap();
                }
            }
        }
        fs::create_dir_all(r.join("docs")).unwrap();
        r
    } else {
        PathBuf::from(ROOT)
    };

    let res = Command::new(BIN).args(&args).current_dir(&work).env("PIXELFX_ROOT", &root).output().expect("run pixelfx");
    let norm = |b: &[u8]| {
        let s = String::from_utf8_lossy(b).to_string();
        let s = if uses_root { s.replace(&root.to_string_lossy().to_string(), "<ROOT>") } else { s };
        s.replace(&work.to_string_lossy().to_string(), "<CWD>")
    };
    let is_check = args.first().map_or(false, |a| a == "check");
    let tidy = |s: String| if is_check { drop_slow_notes(&s) } else { s };
    let got_out = tidy(norm(&res.stdout));
    let got_err = norm(&res.stderr);
    let want_out = tidy(substitute(&fs::read_to_string(case.join("stdout")).unwrap()));
    let want_err = substitute(&fs::read_to_string(case.join("stderr")).unwrap());
    if got_out != want_out {
        fails.push(format!("{name}: stdout differs\n{}", first_diff(&want_out, &got_out)));
    }
    if got_err != want_err {
        fails.push(format!("{name}: stderr differs\n{}", first_diff(&want_err, &got_err)));
    }
    let want_exit: i32 = fs::read_to_string(case.join("exit")).unwrap().trim().parse().unwrap();
    if res.status.code() != Some(want_exit) {
        fails.push(format!("{name}: exit {:?}, want {want_exit}", res.status.code()));
    }

    let files = case.join("files");
    for (sub, base) in [("work", work.clone()), ("root", root.clone())] {
        if sub == "root" && !uses_root {
            continue;
        }
        let want_dir = files.join(sub);
        // an image golden is either the file itself or `<file>.pixels` (its size and the SHA-256 of its RGBA)
        let want: BTreeSet<String> = list_files(&want_dir).into_iter().map(|f| f.strip_suffix(".pixels").map_or(f.clone(), String::from)).collect();
        let got: BTreeSet<String> = if sub == "work" {
            list_files(&base)
        } else {
            // only what the JS case captured from the root: records/, sheets/, and index's docs
            ["records", "sheets"].iter().flat_map(|d| list_files(&base.join(d)).into_iter().map(move |f| format!("{d}/{f}"))).chain(
                want.iter().filter(|f| !f.starts_with("records/") && !f.starts_with("sheets/")).cloned(),
            ).collect()
        };
        for f in want.symmetric_difference(&got) {
            fails.push(format!("{name}: {sub}/{f} {}", if want.contains(f) { "missing" } else { "unexpected" }));
        }
        let bless = std::env::var("GOLDEN_BLESS").map_or(false, |v| v == "1");
        for f in want.intersection(&got) {
            let (a, b) = (want_dir.join(f), base.join(f));
            let label = format!("{name}: {sub}/{f}");
            let hashed = want_dir.join(format!("{f}.pixels"));
            if bless && (hashed.is_file() || is_image(&a)) {
                if let Err(e) = bless_image(&hashed, &a, &b) {
                    fails.push(format!("{label}: bless: {e}"));
                }
                continue;
            }
            let res = if hashed.is_file() { compare_hashed(&hashed, &b) } else { compare_file(&a, &b) };
            match res {
                Ok(None) => {}
                Ok(Some(note)) => inexact.push(format!("{label}: {note}")),
                Err(e) => fails.push(format!("{label}: {e}")),
            }
        }
    }
    let _ = fs::remove_dir_all(&tmp);
    (fails, inexact)
}

fn is_image(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()), Some("png" | "gif" | "mp4"))
}

/// GOLDEN_BLESS: a `.pixels` golden gets the output's "W H sha256-of-RGBA"; a whole image golden is replaced.
fn bless_image(hashed: &Path, whole: &Path, got: &Path) -> Result<(), String> {
    if !hashed.is_file() {
        return fs::copy(got, whole).map(|_| ()).map_err(|e| e.to_string());
    }
    let ext = got.extension().and_then(|e| e.to_str()).unwrap_or("");
    let (w, h, px) = if ext == "png" { decode_png(&fs::read(got).unwrap())? } else { ffmpeg_frames(got)? };
    fs::write(hashed, format!("{w} {h} {}\n", sha256_hex(&px))).map_err(|e| e.to_string())
}

/// The JS → Rust CLI rename, applied to the golden text.
fn substitute(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    // `node tools/X.mjs` → `pixelfx X`
    while let Some(i) = rest.find("node tools/") {
        out.push_str(&rest[..i]);
        let after = &rest[i + "node tools/".len()..];
        match after.find(".mjs") {
            Some(j) if after[..j].chars().all(|c| c.is_ascii_alphanumeric() || c == '-') => {
                out.push_str("pixelfx ");
                out.push_str(&after[..j]);
                rest = &after[j + 4..];
            }
            _ => {
                out.push_str("node tools/");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    // `src/fx/<non-space>.js` → `.rs`
    let mut res = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(i) = rest.find("src/fx/") {
        res.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail.find(|c: char| c.is_whitespace() || c == '`' || c == '"' || c == '\'').unwrap_or(tail.len());
        let word = &tail[..end];
        match word.rfind(".js") {
            Some(j) if j + 3 == word.len() || !word[j + 3..].starts_with(|c: char| c.is_ascii_alphanumeric()) => {
                res.push_str(&word[..j]);
                res.push_str(".rs");
                res.push_str(&word[j + 3..]);
            }
            _ => res.push_str(word),
        }
        rest = &tail[end..];
    }
    res.push_str(rest);
    res
}

/// check prints `warn  <id>` blocks with indented notes; timing notes vary run to run. Drop them, and fix up the
/// block header and the summary so a block that only had timing notes reads as it would without them.
fn drop_slow_notes(s: &str) -> String {
    let lines: Vec<&str> = s.lines().collect();
    let mut out: Vec<String> = vec![];
    let mut dropped_warns = 0usize;
    let mut i = 0;
    let summary_ids = lines.iter().rev().find_map(|l| l.split(" effects: ").next().and_then(|n| n.parse::<usize>().ok()));
    let printed_ok = summary_ids.map_or(true, |n| n < 40);
    while i < lines.len() {
        let l = lines[i];
        let is_head = l.starts_with("FAIL  ") || l.starts_with("warn  ") || l.starts_with("ok    ");
        if !is_head {
            out.push(l.to_string());
            i += 1;
            continue;
        }
        let mut notes = vec![];
        let mut j = i + 1;
        while j < lines.len() && lines[j].starts_with("      ") {
            notes.push(lines[j]);
            j += 1;
        }
        let kept: Vec<&str> = notes.iter().copied().filter(|n| !n.trim_start().starts_with("slow: ")).collect();
        let mut head = l.to_string();
        if l.starts_with("warn  ") && kept.is_empty() {
            dropped_warns += 1;
            if printed_ok {
                head = format!("ok    {}", &l[6..]);
            } else {
                i = j;
                continue;
            }
        }
        out.push(head);
        out.extend(kept.iter().map(|s| s.to_string()));
        i = j;
    }
    if dropped_warns > 0 {
        if let Some(last) = out.iter_mut().rev().find(|l| l.contains(" with warnings")) {
            if let Some((pre, post)) = last.rsplit_once(", ") {
                if let Some(n) = post.split(' ').next().and_then(|n| n.parse::<usize>().ok()) {
                    *last = format!("{pre}, {} with warnings", n - dropped_warns);
                }
            }
        }
    }
    let mut r = out.join("\n");
    if s.ends_with('\n') {
        r.push('\n');
    }
    r
}

fn first_diff(want: &str, got: &str) -> String {
    let (w, g): (Vec<_>, Vec<_>) = (want.lines().collect(), got.lines().collect());
    for i in 0..w.len().max(g.len()) {
        if w.get(i) != g.get(i) {
            return format!("  line {}:\n    want: {:?}\n    got:  {:?}", i + 1, w.get(i), g.get(i));
        }
    }
    "  (trailing newline differs)".into()
}

fn list_files(dir: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    fn walk(base: &Path, d: &Path, out: &mut BTreeSet<String>) {
        let Ok(rd) = fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                out.insert(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    walk(dir, dir, &mut out);
    out
}

fn copy_tree(from: &Path, to: &Path, keep: &dyn Fn(&Path) -> bool) {
    for f in list_files(from) {
        let src = from.join(&f);
        if !keep(&src) {
            continue;
        }
        let dst = to.join(&f);
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        fs::copy(&src, &dst).unwrap();
    }
}

/// Ok(None): identical. Ok(Some(note)): within tolerance but not byte-identical. Err: out of tolerance.
fn compare_file(want: &Path, got: &Path) -> Result<Option<String>, String> {
    let (a, b) = (fs::read(want).unwrap(), fs::read(got).unwrap());
    if a == b {
        return Ok(None);
    }
    let ext = want.extension().and_then(|e| e.to_str()).unwrap_or("");
    match ext {
        "png" => {
            let (wa, ha, pa) = decode_png(&a).map_err(|e| format!("golden png: {e}"))?;
            let (wb, hb, pb) = decode_png(&b).map_err(|e| format!("output png: {e}"))?;
            compare_pixels((wa, ha, &pa), (wb, hb, &pb))
        }
        "gif" | "mp4" => {
            let (fa, fb) = (ffmpeg_frames(want)?, ffmpeg_frames(got)?);
            if fa.0 != fb.0 || fa.2.len() != fb.2.len() {
                return Err(format!("video size/frames differ: {:?} vs {:?}", (fa.0, fa.1, fa.2.len()), (fb.0, fb.1, fb.2.len())));
            }
            compare_pixels((fa.0, fa.1 * (fa.2.len() as u32 / (fa.0 * fa.1 * 4).max(1)), &fa.2), (fb.0, fb.1 * (fb.2.len() as u32 / (fb.0 * fb.1 * 4).max(1)), &fb.2))
                .map(|n| Some(n.unwrap_or_else(|| "container bytes differ, frames identical".into())))
        }
        _ => {
            let (sa, sb) = (substitute(&String::from_utf8_lossy(&a)), String::from_utf8_lossy(&b).to_string());
            if sa == sb {
                Ok(None)
            } else {
                Err(format!("text differs\n{}", first_diff(&sa, &sb)))
            }
        }
    }
}

fn compare_pixels(a: (u32, u32, &[u8]), b: (u32, u32, &[u8])) -> Result<Option<String>, String> {
    if (a.0, a.1) != (b.0, b.1) {
        return Err(format!("size {}x{} vs {}x{}", a.0, a.1, b.0, b.1));
    }
    let (mut max, mut n, mut first) = (0u8, 0usize, None);
    for (i, (x, y)) in a.2.iter().zip(b.2).enumerate() {
        let d = x.abs_diff(*y);
        if d > 0 {
            n += 1;
            if first.is_none() {
                first = Some(i);
            }
            max = max.max(d);
        }
    }
    let at = |i: usize| {
        let px = i / 4;
        format!("x {} y {}", px as u32 % a.0, px as u32 / a.0)
    };
    if max > 1 {
        Err(format!("pixels differ: {n} bytes, max delta {max}, first at {}", at(first.unwrap())))
    } else if n > 0 {
        Ok(Some(format!("{n} bytes off by 1, first at {}", at(first.unwrap()))))
    } else {
        Ok(Some("encoding differs, pixels identical".into()))
    }
}

fn decode_png(buf: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if buf.len() < 8 || buf[..8] != [137, 80, 78, 71, 13, 10, 26, 10] {
        return Err("not a png".into());
    }
    let (mut i, mut w, mut h, mut idat) = (8, 0u32, 0u32, vec![]);
    while i + 8 <= buf.len() {
        let len = u32::from_be_bytes(buf[i..i + 4].try_into().unwrap()) as usize;
        let ty = &buf[i + 4..i + 8];
        let data = &buf[i + 8..i + 8 + len];
        match ty {
            b"IHDR" => {
                w = u32::from_be_bytes(data[0..4].try_into().unwrap());
                h = u32::from_be_bytes(data[4..8].try_into().unwrap());
                if data[8] != 8 || data[9] != 6 || data[12] != 0 {
                    return Err("only 8-bit RGBA, non-interlaced".into());
                }
            }
            b"IDAT" => idat.extend_from_slice(data),
            _ => {}
        }
        i += 12 + len;
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).map_err(|e| format!("inflate: {e:?}"))?;
    let stride = w as usize * 4;
    if raw.len() != (stride + 1) * h as usize {
        return Err("bad data length".into());
    }
    let mut out = vec![0u8; stride * h as usize];
    for y in 0..h as usize {
        let f = raw[y * (stride + 1)];
        let line = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        for x in 0..stride {
            let a = if x >= 4 { out[y * stride + x - 4] as i32 } else { 0 };
            let b = if y > 0 { out[(y - 1) * stride + x] as i32 } else { 0 };
            let c = if x >= 4 && y > 0 { out[(y - 1) * stride + x - 4] as i32 } else { 0 };
            let pred = match f {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                }
                _ => return Err(format!("filter {f}")),
            };
            out[y * stride + x] = (line[x] as i32 + pred) as u8;
        }
    }
    Ok((w, h, out))
}

fn ffmpeg_frames(file: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let probe = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0"])
        .arg(file)
        .output()
        .map_err(|e| format!("ffprobe: {e}"))?;
    let dims = String::from_utf8_lossy(&probe.stdout);
    let mut it = dims.trim().split(',').map(|v| v.parse::<u32>().unwrap_or(0));
    let (w, h) = (it.next().unwrap_or(0), it.next().unwrap_or(0));
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(file)
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .output()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    Ok((w, h, out.stdout))
}

/// Compare an output image with a `.pixels` golden: "W H sha256-of-RGBA" (a GIF: every frame, decoded by ffmpeg).
/// The goldens' images all decode to exactly the JS pixels, so this is exact rather than ±1.
fn compare_hashed(golden: &Path, got: &Path) -> Result<Option<String>, String> {
    let line = fs::read_to_string(golden).unwrap();
    let mut it = line.split_whitespace();
    let (w, h, hash) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
    let ext = got.extension().and_then(|e| e.to_str()).unwrap_or("");
    let (gw, gh, px) = if ext == "png" { decode_png(&fs::read(got).unwrap())? } else { ffmpeg_frames(got)? };
    if (gw.to_string(), gh.to_string()) != (w.to_string(), h.to_string()) {
        return Err(format!("size {gw}x{gh}, want {w}x{h}"));
    }
    if sha256_hex(&px) != hash {
        return Err("pixels differ from the golden".into());
    }
    Ok(Some("pixels identical (golden kept as a hash)".into()))
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01,
        0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc,
        0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147,
        0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08,
        0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
        0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[test]
fn sha256_matches_the_standard() {
    assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}
