//! Find effects: `pixelfx list [words...]` (port of tools/list.mjs).
//! Matches ids, names, tags and descriptions; no words lists everything.

use super::fxlib::*;
use pixelfx::core::js::num_to_string as ns;

pub fn run(args: &[String]) -> i32 {
    let words: Vec<String> = args.iter().map(|w| w.to_lowercase()).collect();
    let mut n = 0;
    for id in all_ids() {
        let Ok(fx) = load_effect(&id) else { continue };
        let m = &fx.meta;
        let mut hay = vec![id.as_str(), m.name, m.desc];
        hay.extend(m.tags.iter().copied());
        let hay = hay.join(" ").to_lowercase();
        if !words.iter().all(|w| hay.contains(w.as_str())) {
            continue;
        }
        n += 1;
        let kind = format!("{} {}s", if m.loop_ { "loop" } else { "once" }, ns(m.duration));
        println!(
            "{} {} {} {}{}",
            pad_end(&id, 30),
            pad_end(&kind, 11),
            pad_end(&format!("{}x{}", ns(m.size[0]), ns(m.size[1])), 8),
            if m.actor != 0 { "actor  " } else { "       " },
            m.desc
        );
    }
    println!("\n{n} effect{}", if n == 1 { "" } else { "s" });
    0
}
