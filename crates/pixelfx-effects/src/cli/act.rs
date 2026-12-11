//! See an effect acted out: the character, the target, the freeze on contact (port of tools/act.mjs). Motion is
//! what you are judging, so the strip shows consecutive 12 fps steps, not a sample.
//!
//!   pixelfx act melee/sword-slash                strip: records/act/melee-sword-slash.png
//!   pixelfx act melee/sword-slash --mp4          video: records/act/melee-sword-slash.mp4
//!   pixelfx act melee/sword-slash --sheet        the whole act, character and all, as a transparent sprite sheet
//!
//! Options: --from S --to S (strip range) --step S (default 1/12) --cols N --zoom N --bg KIND --out FILE --no-target --seconds S

use super::fxlib::*;
use pixelfx::core::js::{self, Json};
use pixelfx::core::render::{render_act, RenderOpts};

pub fn run(args: &[String]) -> i32 {
    let mut flags = Flags::default();
    let mut pos = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if ["--mp4", "--no-target", "--sheet"].contains(&a.as_str()) {
            flags.set(&a[2..], Flag::True);
        } else if let Some(name) = a.strip_prefix("--") {
            flags.take(name, args, &mut i);
        } else {
            pos.push(a.clone());
        }
        i += 1;
    }
    let root = root();
    for id in resolve_ids(&pos) {
        let fx = load_effect(&id).unwrap_or_else(|e| panic!("Error: {e}"));
        let base = pjoin(&[&root, "records", "act", &id.replacen('/', "-", 1)]);
        if flags.on("sheet") {
            let r = render_act(fx, &RenderOpts { fps: Some(fx.meta.fps), bg: Some("none".into()), no_target: flags.on("no-target"), hold: Some(0.0), ..RenderOpts::default() });
            let name = id.split('/').nth(1).unwrap_or("");
            let (png, mut json) = sprite_sheet(&id, fx, &r, name, false);
            if let Some(Json::Obj(px)) = json.get_mut("meta").and_then(|m| m.get_mut("pixelfx")) {
                if let Some(slot) = px.iter_mut().find(|(k, _)| k == "pivot") {
                    slot.1 = Json::Arr(vec![Json::Num(r.pivot[0]), Json::Num(r.pivot[1])]);
                }
            }
            save(&format!("{base}.sheet.png"), &png);
            save(&format!("{base}.sheet.json"), js::json_stringify(&json, 1).as_bytes());
            println!("{id}  {} frames of {} x {}  ->  {base}.sheet.png", r.n, r.w, r.h);
            continue;
        }
        let r = render_act(
            fx,
            &RenderOpts { fps: Some(60.0), bg: flags.str("bg").map(String::from), no_target: flags.on("no-target"), seconds: flags.num_if("seconds"), ..RenderOpts::default() },
        );
        if flags.on("mp4") {
            let k = flags.num_or("zoom", js::max(2.0, js::min(8.0, (960.0 / js::max(r.w as f64, r.h as f64)).floor())));
            let file = flags.str("out").map_or_else(|| format!("{base}.mp4"), String::from);
            let colors: Vec<&[u8]> = r.frames.iter().map(|f| f.color.as_slice()).collect();
            write_video(&file, r.w, r.h, r.fps, &colors, size(k), 1.0).unwrap_or_else(|e| panic!("Error: {e}"));
            println!("{id}  {} frames  {} s  ->  {file}", r.frames.len(), js::to_fixed(r.frames.len() as f64 / r.fps, 2));
        } else {
            let from = flags.num_or("from", r.frames[0].t);
            let to = flags.num_or("to", r.frames[r.frames.len() - 1].t);
            let step = flags.num_or("step", 1.0 / 12.0);
            let mut list = Vec::new();
            for f in &r.frames {
                if f.t < from - 1e-6 || f.t > to + 1e-6 {
                    continue;
                }
                if f.t + 1e-6 >= from + list.len() as f64 * step {
                    list.push(f);
                }
            }
            let k = size(flags.num_or("zoom", 3.0));
            let cols = flags.num_or("cols", 8.0);
            let rows = (list.len() as f64 / cols).ceil();
            let cols = size(cols);
            let (cw, ch) = (r.w * k + 4, r.h * k + 18);
            let mut img = Canvas::new(cols * cw, size(rows) * ch, [12, 11, 16, 255]);
            for (j, f) in list.iter().enumerate() {
                let (x, y) = (((j % cols) * cw) as i64, ((j / cols) * ch) as i64);
                img.text(&js::to_fixed(f.t, 2), x + 2, y + 3, 2, LABEL);
                img.paste(&upscale(&f.color, r.w, r.h, k), r.w * k, r.h * k, x, y + 16);
            }
            let file = flags.str("out").map_or_else(|| format!("{base}.png"), String::from);
            save(&file, &img.png());
            println!("{id}  {} steps  ->  {file}", list.len());
        }
    }
    0
}
