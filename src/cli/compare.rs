//! Drafts side by side (port of tools/compare.mjs): one row per effect, the same moments in each column, so you can
//! pick the best.
//!
//!   pixelfx compare "arcane/my-spell-*"          -> records/compare.png
//!   pixelfx compare fire/torch fire/campfire --frames 8 --out records/fires.png

use super::fxlib::*;
use pixelfx::core::js;
use pixelfx::core::render::{render_frames, RenderOpts};

pub fn run(args: &[String]) -> i32 {
    let mut flags = Flags::default();
    let mut pats = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i].starts_with("--") {
            let k = args[i][2..].to_string();
            flags.take(&k, args, &mut i);
        } else {
            pats.push(args[i].clone());
        }
        i += 1;
    }
    let ids = resolve_ids(&pats);
    let cols = flags.num_or("frames", 8.0);
    if ids.is_empty() {
        return 1;
    }
    let runs: Vec<_> = ids
        .iter()
        .map(|id| {
            let fx = load_effect(id).unwrap_or_else(|e| panic!("Error: {e}"));
            (id, render_frames(fx, &RenderOpts::default()))
        })
        .collect();
    let w = runs.iter().map(|x| x.1.w).max().unwrap();
    let h = runs.iter().map(|x| x.1.h).max().unwrap();
    let k = size(js::max(1.0, js::min(4.0, (1500.0 / cols / (w as f64 + 6.0)).floor())));
    let (pad, label) = (6usize, 22usize);
    let mut img = Canvas::new(size(pad as f64 + cols * (w * k + pad) as f64), runs.len() * (h * k + label + pad) + pad, [12, 11, 16, 255]);
    for (row, (id, r)) in runs.iter().enumerate() {
        let y = pad + row * (h * k + label + pad);
        img.text(id, pad as i64, y as i64 + 2, 3, LABEL);
        for (c, fi) in pick_frames(r.n, cols).into_iter().enumerate() {
            let x = pad + c * (w * k + pad) + ((w - r.w) * k) / 2;
            img.paste(&upscale(&r.frames[fi].color, r.w, r.h, k), r.w * k, r.h * k, x as i64, (y + label + ((h - r.h) * k) / 2) as i64);
        }
    }
    let out = flags.str("out").map_or_else(|| pjoin(&[&root(), "records", "compare.png"]), String::from);
    save(&out, &img.png());
    println!("{} effects x {} moments -> {out}", runs.len(), js::num_to_string(cols));
    0
}
