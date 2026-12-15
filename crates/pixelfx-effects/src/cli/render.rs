//! Render effects so you can look at them (port of tools/render.mjs).
//!
//!   pixelfx render fire/torch            contact sheet and layers: records/fire/torch/contact.png, layers.png
//!   pixelfx render fire --gif            every fire effect, plus an animated GIF each
//!   pixelfx render "magic/portal*" --mp4 --scale 6
//!   pixelfx render ui/level-up --all     every frame in the contact sheet
//!   pixelfx render fire/torch --opts '{"palette":["#102","#215","#43a","#8cf","#fff"]}'
//!
//! Options: --gif --mp4 --sheet (a transparent PNG per layer, <name>.<layer>.png, a grey
//! <name>.<layer>.emit.png for each layer that emits light, + <name>.json) --all --max N (frames
//! in the contact sheet) --zoom N (contact sheet scale) --scale N (GIF/MP4) --bg dark|ground|sky|light|black|none
//! --seed N --fps N --opts JSON --out DIR --no-actor --loops N (repeat a loop in the GIF/MP4)
//! --flat (one sheet instead of layers: no layers.png, --sheet writes <name>.png + <name>.json)
//!
//! This shows the effect by itself, with the character standing by. `pixelfx act` shows it acted out.

use super::fxlib::*;
use pixelfx::core::bake::Bake;
use pixelfx::core::fx::Opts;
use pixelfx::core::js::{self, Json};
use pixelfx::core::render::{render_frames, RenderOpts};
use pixelfx::core::scene::backdrop;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// `JSON.parse(flags.opts)` as the options object renderFrames spreads (null: none).
pub fn parse_opts(s: &str) -> Result<Option<Opts>, String> {
    match js::json_parse(s).map_err(|e| format!("SyntaxError: {e}"))? {
        Json::Null => Ok(None),
        Json::Obj(m) => Ok(Some(Opts::from_json(Json::Obj(m)))),
        Json::Str(s) => Ok(Some(Opts::from_json(Json::Obj(s.chars().enumerate().map(|(i, c)| (i.to_string(), Json::Str(c.into()))).collect())))),
        Json::Arr(a) => Ok(Some(Opts::from_json(Json::Obj(a.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect())))),
        _ => Ok(Some(Opts::new())),
    }
}

pub fn run(args: &[String]) -> i32 {
    let mut flags = Flags::default();
    let mut ids = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if !a.starts_with("--") {
            ids.push(a.clone());
        } else if ["gif", "mp4", "sheet", "all", "no-actor", "flat"].contains(&&a[2..]) {
            flags.set(&a[2..], Flag::True);
        } else {
            flags.take(&a[2..], args, &mut i);
        }
        i += 1;
    }
    if ids.is_empty() {
        eprintln!("usage: pixelfx render <id|category|pattern>... [--gif] [--mp4] [--sheet] [--all]");
        return 1;
    }
    let out = flags.str("out").map_or_else(|| pjoin(&[&root(), "records"]), String::from);
    let mut failed = 0;
    for id in resolve_ids(&ids) {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
            let fx = load_effect(&id)?;
            let opts = RenderOpts {
                fps: flags.num_if("fps"),
                seed: flags.num_if("seed"),
                bg: flags.str("bg").map(String::from),
                no_actor: flags.on("no-actor"),
                options: if flags.on("opts") { parse_opts(flags.str("opts").unwrap())? } else { None },
                ..RenderOpts::default()
            };
            let r = render_frames(fx, &opts);
            let flat_only = flags.on("flat");
            let dir = pjoin(&[&out, &id]);
            let mut made = Vec::new();
            let max = if flags.on("all") { 400.0 } else { flags.num_or("max", 16.0) };
            made.push(save(&pjoin(&[&dir, "contact.png"]), &contact_sheet(&id, fx, &r, max, flags.num_if("zoom"))));
            if !flat_only {
                let flat = render_frames(fx, &RenderOpts { no_actor: true, ..opts.clone() });
                let kind = flags.str("bg").unwrap_or(fx.meta.bg);
                let bg = (kind != "none").then(|| backdrop(kind, flat.w, flat.h, flat.pivot[1]));
                let max = if flags.on("all") { 400.0 } else { flags.num_or("max", 10.0) };
                let png = layers_preview(&id, Bake::new(fx, &opts), &flat, bg.as_deref(), max, flags.num_if("zoom"));
                made.push(save(&pjoin(&[&dir, "layers.png"]), &png));
            }
            let k = flags.num_or("scale", js::max(2.0, js::min(8.0, (480.0 / js::max(r.w as f64, r.h as f64)).floor())));
            let loops = flags.num_or("loops", if fx.meta.loop_ { 2.0 } else { 1.0 });
            let colors: Vec<&[u8]> = r.frames.iter().map(|f| f.color.as_slice()).collect();
            if flags.on("gif") {
                let file = pjoin(&[&dir, "anim.gif"]);
                if write_video(&file, r.w, r.h, r.fps, &colors, size(k), loops)? {
                    made.push(file);
                }
            }
            if flags.on("mp4") {
                let file = pjoin(&[&dir, "anim.mp4"]);
                if write_video(&file, r.w, r.h, r.fps, &colors, size(k), js::max(loops, if fx.meta.loop_ { 3.0 } else { 1.0 }))? {
                    made.push(file);
                }
            }
            if flags.on("sheet") {
                let name = id.split('/').nth(1).unwrap_or("");
                let json = if flat_only {
                    let (png, json) = sprite_sheet(&id, fx, &r, name, true);
                    made.push(save(&pjoin(&[&dir, &format!("{name}.png")]), &png));
                    json
                } else {
                    let (pngs, json) = layer_sheets(&id, fx, Bake::new(fx, &opts), name);
                    let written: Vec<_> = pngs.iter().map(LayerSheet::listed).collect();
                    remove_stale_layers(&pjoin(&[&dir, name]), &written);
                    for LayerSheet { layer, png, emit } in pngs {
                        made.push(save(&pjoin(&[&dir, &format!("{name}.{}.png", layer.name())]), &png));
                        if let Some(emit) = emit {
                            made.push(save(&pjoin(&[&dir, &format!("{name}.{}.emit.png", layer.name())]), &emit));
                        }
                    }
                    json
                };
                made.push(save(&pjoin(&[&dir, &format!("{name}.json")]), js::json_stringify(&json, 1).as_bytes()));
            }
            Ok(format!("{id}  {} frames  ->  {}", r.n, made.join("  ")))
        }));
        match res {
            Ok(Ok(line)) => println!("{line}"),
            Ok(Err(e)) => {
                failed += 1;
                eprintln!("{id}  FAILED: {e}");
            }
            Err(e) => {
                failed += 1;
                eprintln!("{id}  FAILED: {}", panic_text(&*e));
            }
        }
    }
    if failed > 0 {
        1
    } else {
        0
    }
}
