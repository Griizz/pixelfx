//! Export sprite sheets for every effect (or some): a sheet per layer, sheets/<category>/<name>.<layer>.png, plus
//! <name>.json, and sheets/index.json (port of tools/sheets.mjs).
//!
//!   pixelfx sheets            everything
//!   pixelfx sheets fire ice   some categories
//!   pixelfx sheets --flat     one sheet per effect instead: sheets/<category>/<name>.png + .json

use super::fxlib::*;
use pixelfx::core::act::act_timing;
use pixelfx::core::bake::Bake;
use pixelfx::core::js::{self, Json};
use pixelfx::core::render::{render_frames, RenderOpts};
use std::io::Write;

pub fn run(args: &[String]) -> i32 {
    let layered = !args.iter().any(|a| a == "--flat");
    let ids: Vec<String> = args.iter().filter(|a| *a != "--flat").cloned().collect();
    let all = ids.is_empty();
    let ids = if !all { resolve_ids(&ids) } else { all_ids() };
    let out = pjoin(&[&root(), "sheets"]);
    let mut index = Vec::new();
    let mut failed = 0;
    for id in &ids {
        let fx = load_effect(id).unwrap_or_else(|e| panic!("Error: {e}"));
        let name = id.split('/').nth(1).unwrap_or("");
        let (json, fps, frames, last) = if layered {
            let (pngs, json) = match layer_sheets(id, fx, Bake::new(fx, &RenderOpts::default()), name) {
                Ok(sheets) => sheets,
                Err(e) => {
                    failed += 1;
                    eprintln!("\n{id}  FAILED: {e}");
                    continue;
                }
            };
            let layers: Vec<_> = pngs.iter().map(|(l, _)| *l).collect();
            for (l, png) in pngs {
                save(&pjoin(&[&out, &format!("{id}.{}.png", l.name())]), &png);
            }
            save(&pjoin(&[&out, &format!("{id}.json")]), js::json_stringify(&json, 1).as_bytes());
            let px = json.get("meta").and_then(|m| m.get("pixelfx")).unwrap();
            let (fps, n) = (px.get("fps").cloned().unwrap(), px.get("frames").cloned().unwrap());
            (json, fps, n, ("layers", layers_json(id, &layers)))
        } else {
            let r = render_frames(fx, &RenderOpts { bg: Some("none".into()), ..RenderOpts::default() });
            let (png, json) = sprite_sheet(id, fx, &r, name);
            save(&pjoin(&[&out, &format!("{id}.png")]), &png);
            save(&pjoin(&[&out, &format!("{id}.json")]), js::json_stringify(&json, 1).as_bytes());
            (json, Json::Num(r.fps), Json::Num(r.n as f64), ("image", Json::Str(format!("{id}.png"))))
        };
        let m = &fx.meta;
        let columns = json.get("meta").and_then(|m| m.get("pixelfx")).and_then(|p| p.get("columns")).cloned().unwrap();
        let mut e = vec![
            ("id", Json::Str(id.clone())),
            ("name", Json::Str(m.name.into())),
            ("desc", Json::Str(m.desc.into())),
            ("tags", Json::Arr(m.tags.iter().map(|t| Json::Str(t.to_string())).collect())),
            ("loop", Json::Bool(m.loop_)),
            ("fps", fps),
            ("frames", frames),
            ("frameSize", Json::Arr(vec![Json::Num(m.size[0]), Json::Num(m.size[1])])),
            ("pivot", Json::Arr(vec![Json::Num(m.origin[0]), Json::Num(m.origin[1])])),
            ("columns", columns),
            last,
        ];
        if let Some(a) = act_timing(fx) {
            e.push(("act", a));
        }
        index.push(Json::Obj(e.into_iter().map(|(k, v)| (k.to_string(), v)).collect()));
        print!(".");
        let _ = std::io::stdout().flush();
    }
    if all {
        let file = pjoin(&[&out, "index.json"]);
        std::fs::write(&file, js::json_stringify(&Json::Arr(index), 1)).unwrap_or_else(|e| panic!("Error: {e}: {file}"));
    }
    if layered {
        println!("\n{} layered sheets -> sheets/", ids.len() - failed);
    } else {
        println!("\n{} sheets -> sheets/", ids.len());
    }
    if failed > 0 {
        1
    } else {
        0
    }
}
