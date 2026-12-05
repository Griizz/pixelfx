//! `pixelfx build-gallery`: the gallery as a static site in dist/gallery (GitHub Pages or any host), and as one
//! page plus its scripts in dist/page (fonts inlined, for hosts that take a page body).
//!
//!   pixelfx build-gallery
//!
//! The effects run in the browser as the Rust engine compiled to WebAssembly (`crates/pixelfx-effects/src/wasm.rs`):
//! `cargo build --release -p pixelfx-effects --lib --target wasm32-unknown-unknown`, then `wasm-bindgen --target web --out-name pixelfx` into
//! dist/gallery/pkg (pixelfx.js + pixelfx_bg.wasm). Needs the wasm32-unknown-unknown target and the wasm-bindgen CLI
//! of the crate's wasm-bindgen version.
//!
//! - dist/gallery: index.html, style.css, fonts/, app.js (importing ./pkg/pixelfx.js), pkg/.
//! - dist/page: index.html (title, style with the font as a data URI, the body markup), app.js (importing
//!   ./pixelfx.js) and pixelfx.js, the wasm-bindgen glue with the wasm inlined as base64, so it needs no other file.
//!
//! For development, gallery/app.js imports ../dist/gallery/pkg/pixelfx.js: serve the repo (`pixelfx serve`) and open
//! /gallery/ after one `pixelfx build-gallery`; rebuild after changing Rust code.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The import gallery/app.js has in the repo, and what it becomes in dist.
const DEV_IMPORT: &str = "\"../dist/gallery/pkg/pixelfx.js\"";
/// Where the wasm-bindgen glue looks for the wasm by default.
const WASM_URL: &str = "new URL('pixelfx_bg.wasm', import.meta.url)";

pub fn run(args: &[String]) -> i32 {
    if !args.is_empty() {
        eprintln!("usage: pixelfx build-gallery");
        return 1;
    }
    match build(Path::new(&super::fxlib::root())) {
        Ok(msg) => {
            println!("{msg}");
            0
        }
        Err(e) => {
            eprintln!("build-gallery: {e}");
            1
        }
    }
}

fn exec(cmd: &mut Command) -> Result<(), String> {
    let what = format!("{cmd:?}");
    let status = cmd.status().map_err(|e| format!("{what}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed ({status})"))
    }
}

fn read(p: &Path) -> Result<Vec<u8>, String> {
    fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}
fn read_str(p: &Path) -> Result<String, String> {
    fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}
fn write(p: &Path, data: impl AsRef<[u8]>) -> Result<(), String> {
    fs::write(p, data).map_err(|e| format!("{}: {e}", p.display()))
}
fn mkdir(p: &Path) -> Result<(), String> {
    fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    mkdir(to)?;
    for entry in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.display()))?;
        }
    }
    Ok(())
}

fn replace_once(text: &str, from: &str, to: &str, file: &str) -> Result<String, String> {
    match text.matches(from).count() {
        1 => Ok(text.replacen(from, to, 1)),
        n => Err(format!("{file}: expected {from} once, found it {n} times")),
    }
}

fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= c.len() { A[(n >> shift & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn build(root: &Path) -> Result<String, String> {
    let g = root.join("gallery");
    let out = root.join("dist").join("gallery");
    let page = root.join("dist").join("page");
    let pkg = out.join("pkg");
    mkdir(&out)?;
    mkdir(&page)?;

    // the engine, as wasm plus its JS glue
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    exec(Command::new(cargo).current_dir(root).args(["build", "--release", "-p", "pixelfx-effects", "--lib", "--target", "wasm32-unknown-unknown"]))?;
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let wasm = target.join("wasm32-unknown-unknown").join("release").join("pixelfx_effects.wasm");
    exec(Command::new("wasm-bindgen").args(["--target", "web", "--no-typescript", "--out-name", "pixelfx", "--out-dir"]).arg(&pkg).arg(&wasm))?;

    // the site
    let app = read_str(&g.join("app.js"))?;
    write(&out.join("app.js"), replace_once(&app, DEV_IMPORT, "\"./pkg/pixelfx.js\"", "gallery/app.js")?)?;
    copy_dir(&g.join("fonts"), &out.join("fonts"))?;
    write(&out.join("style.css"), read(&g.join("style.css"))?)?;
    write(&out.join("index.html"), read(&g.join("index.html"))?)?;

    // the one-page version: <title> and <style> first, then the body markup, the font as a data URI
    let html = read_str(&g.join("index.html"))?;
    let (Some(b0), Some(b1)) = (html.find("<!--BODY-->"), html.find("<!--/BODY-->")) else {
        return Err("gallery/index.html: no <!--BODY--> … <!--/BODY--> markers".into());
    };
    let body = &html[b0 + 11..b1];
    let font = base64(&read(&g.join("fonts").join("PatchPixel-Regular.woff2"))?);
    let css = read_str(&g.join("style.css"))?.replacen("url(fonts/PatchPixel-Regular.woff2)", &format!("url(data:font/woff2;base64,{font})"), 1);
    let index = [
        "<title>pixelfx</title>",
        "<meta name=\"claude:viewport-fit-sides\" content=\"cover\">",
        "<link rel=\"stylesheet\" href=\"https://fonts.googleapis.com/css2?family=Funnel+Sans:wght@400;500&family=Red+Hat+Mono:wght@400;500&display=swap\">",
        &format!("<style>\n{css}\n</style>"),
        body.trim(),
        "<script type=\"module\" src=\"app.js\"></script>",
    ]
    .join("\n");
    write(&page.join("index.html"), index)?;
    write(&page.join("app.js"), replace_once(&app, DEV_IMPORT, "\"./pixelfx.js\"", "gallery/app.js")?)?;
    let wasm_bytes = read(&pkg.join("pixelfx_bg.wasm"))?;
    let inline = format!("Uint8Array.from(atob(\"{}\"), (c) => c.charCodeAt(0))", base64(&wasm_bytes));
    let glue = read_str(&pkg.join("pixelfx.js"))?;
    write(&page.join("pixelfx.js"), replace_once(&glue, WASM_URL, &inline, "pkg/pixelfx.js")?)?;

    let script = app.len() + glue.len();
    Ok(format!("dist/gallery and dist/page built ({} KB of script, {} KB of wasm)", (script as f64 / 1024.0).round(), (wasm_bytes.len() as f64 / 1024.0).round()))
}
