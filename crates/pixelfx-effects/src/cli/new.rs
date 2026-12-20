//! Start a new effect from a template: `pixelfx new <category>/<name> [--loop]` (port of tools/new.mjs).
//! Writes crates/pixelfx-effects/src/fx/<category>/<name>.rs and registers it in crates/pixelfx-effects/src/fx/index.rs (rebuild to use it).

use super::fxlib::*;
use pixelfx::core::color::pal;

const ONE_SHOT: &str = "const D: f64 = 0.7;

// how far the drawing reaches from the origin: sparks fly up to 54 px and fall, the glow is 24 px
fn extent(_: &Opts) -> Extent {
    bounds::reach(0.0, -8.0, 80.0)
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    // a one-shot: a hero frame, then everything falls away and is gone by t = duration
    let c = o.ramp(\"palette\");
    if t < 0.06 {
        p.circle(0.0, -8.0, 6.0, WHITE, 1.0);
    }
    burst(14, o.num(\"seed\"), |r, _| {
        let a = r.range(0.0, TAU);
        let sp = r.range(40.0, 90.0);
        let life = r.range(0.3, 0.6);
        if t > life {
            return;
        }
        let [x, y] = fly(0.0, -8.0, js::cos(a) * sp, js::sin(a) * sp, t, 120.0, 2.0);
        p.px(x, y, at(&c[2..], 1.0 - t / life));
        p.light(x, y, c[4], 0.5 * (1.0 - t / life));
    });
    p.glow(0.0, -8.0, 24.0, c[4], 0.5 * (1.0 - seg(t, 0.0, 0.4)));
}
";

const LOOP: &str = "const D: f64 = 1.2;

// how far the drawing reaches from the origin: motes orbit out to 18 px, the glow is 20 px
fn extent(_: &Opts) -> Extent {
    bounds::reach(0.0, -8.0, 24.0)
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    // a loop: everything is a function of the phase, so t = 0 and t = duration match
    let c = o.ramp(\"palette\");
    let ph = t / D;
    cycle(t, D, 12, o.num(\"seed\"), 0.8, |age, life, r, _| {
        let k = age / life;
        let a = r.range(0.0, TAU) + ph * TAU;
        let rad = 6.0 + k * 12.0;
        p.px(js::cos(a) * rad, js::sin(a) * rad - 8.0, at(&c[2..], 1.0 - k));
    });
    p.circle(0.0, -8.0, 4.0 + js::sin(ph * TAU) * 1.5, c[5], 1.0);
    p.glow(0.0, -8.0, 20.0, c[4], 0.35);
}
";

/// `<category>/<name>`; in a project (`nested`) two or more kebab-case segments, the folders any depth.
fn valid(id: &str, nested: bool) -> bool {
    let ok = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if nested {
        id.contains('/') && id.split('/').all(ok)
    } else {
        id.split_once('/').is_some_and(|(c, n)| ok(c) && ok(n))
    }
}

pub fn run(args: &[String]) -> i32 {
    let id = args.first().map(String::as_str).unwrap_or("");
    let lp = args.iter().any(|a| a == "--loop");
    let nested = project_fx_dir().is_some();
    if !valid(id, nested) {
        eprintln!("usage: pixelfx new <category>/<name> [--loop]   (kebab-case)");
        return 1;
    }
    let file = pjoin(&[&fx_dir(), &format!("{id}.rs")]);
    // an empty file is Studio's placeholder for an effect the agent is about to write: the scaffold fills it
    if std::path::Path::new(&file).exists() && !is_draft(&file) {
        eprintln!("{file} already exists");
        return 1;
    }
    // in a project the registry must still compile with the new modules: refuse before writing anything
    if nested {
        let dir = fx_dir();
        let problems: Vec<String> = super::index::new_problems(&dir, id).into_iter().chain(super::index::tree_problems(&dir)).collect();
        if !problems.is_empty() {
            eprintln!("cannot add {id}:\n{}", problems.join("\n"));
            return 1;
        }
    }
    // the tag is the folder the effect is in (the last one when they nest)
    let (folder, base) = id.rsplit_once('/').unwrap();
    let cat = folder.rsplit('/').next().unwrap();
    let mut name = base.replace('-', " ");
    if let Some(f) = name.chars().next() {
        name.replace_range(..f.len_utf8(), &f.to_uppercase().to_string());
    }
    let palette = pal::ARCANE.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
    let src = format!(
        "use pixelfx::core::*;

pub static EFFECT: Effect = Effect {{
    meta: Meta {{
        name: \"{name}\",
        desc: \"One line: what it is, how it moves.\",
        tags: &[\"{cat}\"],
        canvas: reach!(extent),
        duration: D,
        loop_: {lp},
        fps: 30.0,
        bg: \"dark\",
        // palette: PAL.arcane
        options: r##\"{{
            \"palette\": [{palette}],
            \"seed\": 1
        }}\"##,
        controls: &[Control {{ key: \"palette\", label: \"Palette\", group: \"Look\", help: \"\", kind: ControlKind::Palette }}],
        ..Meta::DEFAULT
    }},
    draw: Some(draw),
    ..Effect::EMPTY
}};

{}",
        if lp { LOOP } else { ONE_SHOT }
    );
    save(&file, src.as_bytes());
    if let Err(e) = super::index::write_registry() {
        eprintln!("{e}");
        return 1;
    }
    if project_fx_dir().is_some() {
        println!("wrote {file}");
        return 0;
    }
    println!(
        "wrote {file}\nnext: pixelfx render {id}   then look at records/{id}/contact.png\na character in it? give it an act: see \"Acts\" in docs/AUTHORING.md, then pixelfx act {id}"
    );
    0
}

#[cfg(test)]
mod tests {
    use super::valid;

    #[test]
    fn a_project_id_may_nest_but_the_repository_has_exactly_two_segments() {
        assert!(valid("fire/torch", false) && valid("fire/torch", true));
        assert!(!valid("weapons/guns/smg", false));
        assert!(valid("weapons/guns/smg", true));
        for bad in ["torch", "a//b", "a/B", "a/b/", "/a/b", "a/b_c", ""] {
            assert!(!valid(bad, true), "{bad}");
        }
    }
}
