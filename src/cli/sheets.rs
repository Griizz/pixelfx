//! Export sprite sheets for every effect (or some): sheets/<category>/<name>.png + .json, and sheets/index.json
//! (port of tools/sheets.mjs).
//!
//!   pixelfx sheets            everything
//!   pixelfx sheets fire ice   some categories

use super::fxlib::*;
use pixelfx::core::act::act_timing;
use pixelfx::core::js::{self, Json};
use pixelfx::core::render::{render_frames, RenderOpts};
use std::io::Write;

pub fn run(args: &[String]) -> i32 {
    let ids = if !args.is_empty() { resolve_ids(args) } else { all_ids() };
    let out = pjoin(&[&root(), "sheets"]);
    let mut index = Vec::new();
    for id in &ids {
        let fx = load_effect(id).unwrap_or_else(|e| panic!("Error: {e}"));
        let r = render_frames(fx, &RenderOpts { bg: Some("none".into()), ..RenderOpts::default() });
        let name = id.split('/').nth(1).unwrap_or("");
        let (png, json) = sprite_sheet(id, fx, &r, name);
        save(&pjoin(&[&out, &format!("{id}.png")]), &png);
        save(&pjoin(&[&out, &format!("{id}.json")]), js::json_stringify(&json, 1).as_bytes());
        let m = &fx.meta;
        let columns = json.get("meta").and_then(|m| m.get("pixelfx")).and_then(|p| p.get("columns")).cloned().unwrap();
        let mut e = vec![
            ("id", Json::Str(id.clone())),
            ("name", Json::Str(m.name.into())),
            ("desc", Json::Str(m.desc.into())),
            ("tags", Json::Arr(m.tags.iter().map(|t| Json::Str(t.to_string())).collect())),
            ("loop", Json::Bool(m.loop_)),
            ("fps", Json::Num(r.fps)),
            ("frames", Json::Num(r.n as f64)),
            ("frameSize", Json::Arr(vec![Json::Num(m.size[0]), Json::Num(m.size[1])])),
            ("pivot", Json::Arr(vec![Json::Num(m.origin[0]), Json::Num(m.origin[1])])),
            ("columns", columns),
            ("image", Json::Str(format!("{id}.png"))),
        ];
        if let Some(a) = act_timing(fx) {
            e.push(("act", a));
        }
        index.push(Json::Obj(e.into_iter().map(|(k, v)| (k.to_string(), v)).collect()));
        print!(".");
        let _ = std::io::stdout().flush();
    }
    if args.is_empty() {
        let file = pjoin(&[&out, "index.json"]);
        std::fs::write(&file, js::json_stringify(&Json::Arr(index), 1)).unwrap_or_else(|e| panic!("Error: {e}: {file}"));
    }
    println!("\n{} sheets -> sheets/", ids.len());
    0
}
