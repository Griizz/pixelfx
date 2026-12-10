//! Many effects playing at once in one grid video, for READMEs and posts (port of tools/montage.mjs).
//!
//!   pixelfx montage out.mp4 --ids fire/torch,ice/frost-nova,... --cols 6 --rows 3
//!   pixelfx montage out.gif --category fire --cols 5 --rows 3 --seconds 4
//!
//! Options: --ids a,b,c | --category c | --pick N (a spread over every category) --cols --rows
//! --cell WxH (art pixels per cell, default 96x80) --scale N --seconds S --fps N --bg kind (default: each effect's)
//! --stagger S (start offsets for one-shots) --rest S (pause before a one-shot replays) --gap N (px between cells)

use super::fxlib::*;
use super::png::encode_png;
use pixelfx::core::act::{act_bounds, create_act, ActDraw, ActInstance};
use pixelfx::core::actor::{actor_alpha_of, draw_actor, stock_actor};
use pixelfx::core::fx::{clear_frame, composite, create_frame, create_fx, painter_for, Bg, Effect, Frame, FxInstance, Opts};
use pixelfx::core::js;
use pixelfx::core::math::rand;
use pixelfx::core::painter::Pass;
use pixelfx::core::render::{canvas, Canvas, RenderOpts};
use pixelfx::core::scene::backdrop;
use pixelfx_effects::fx::categories::CATEGORIES;

struct Cell {
    fx: &'static Effect,
    acted: bool,
    frame: Frame,
    x: f64,
    y: f64,
    bg: Vec<u32>,
    cx: usize,
    cy: usize,
    delay: f64,
    inst: Option<FxInstance>,
    act: Option<ActInstance>,
    ended: f64,
    born: f64,
}

pub fn run(args: &[String]) -> i32 {
    let mut flags = Flags::default();
    let mut out_file: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i].starts_with("--") {
            let k = args[i][2..].to_string();
            flags.take(&k, args, &mut i);
        } else {
            out_file = Some(args[i].clone());
        }
        i += 1;
    }
    let Some(out_file) = out_file.filter(|f| !f.is_empty()) else {
        eprintln!("usage: pixelfx montage <out.mp4|out.gif|out.png> [--ids ...|--category c|--pick N] [--cols 6 --rows 3]");
        return 1;
    };
    let cols = flags.num_or("cols", 6.0);
    let rows = flags.num_or("rows", 3.0);
    let cell: Vec<f64> = flags.str("cell").unwrap_or("96x80").split('x').map(js_number).collect();
    let (cwf, chf) = (cell[0], cell.get(1).copied().unwrap_or(f64::NAN));
    let fps = flags.num_or("fps", 30.0);
    let seconds = flags.num_or("seconds", 5.0);
    let gap = flags.num_or("gap", 2.0);
    let stagger = flags.num_or("stagger", 0.35);
    let rest = flags.num_or("rest", 0.35);
    let mut ids: Vec<String> = if let Some(list) = flags.str("ids") {
        list.split(',').map(String::from).collect()
    } else if let Some(c) = flags.str("category") {
        all_ids().into_iter().filter(|id| id.starts_with(&format!("{c}/"))).collect()
    } else {
        // a spread: round-robin over categories so every one shows up
        let all = all_ids();
        let by: Vec<Vec<&String>> = CATEGORIES.iter().map(|c| all.iter().filter(|id| id.starts_with(&format!("{}/", c.id))).collect()).collect();
        let pick = flags.num_or("pick", cols * rows);
        let mut ids = Vec::new();
        let mut k = 0;
        while (ids.len() as f64) < pick && by.iter().any(|l| l.len() > k) {
            for l in &by {
                if let Some(id) = l.get(k) {
                    if (ids.len() as f64) < pick {
                        ids.push((*id).clone());
                    }
                }
            }
            k += 1;
        }
        ids
    };
    let keep = cols * rows;
    ids.truncate(if keep.is_nan() || keep <= 0.0 { 0 } else { keep.min(ids.len() as f64) as usize });

    let (cw, ch) = (size(cwf), size(chf));
    let ww = cols * cwf + (cols + 1.0) * gap;
    let hh = rows * chf + (rows + 1.0) * gap;
    let (w, h) = (size(ww), size(hh));
    let (gapu, colsu) = (size(gap), size(cols));
    let mut cells: Vec<Cell> = Vec::new();
    let mut place = (0.0, 0.0);
    for (i, id) in ids.iter().enumerate() {
        let fx = load_effect(id).unwrap_or_else(|e| panic!("Error: {e}"));
        let m = &fx.meta;
        // a canvas that fits is centred; a bigger one is cropped round its anchor, keeping a strip of floor in view
        let Canvas { size: [fw, fh], origin: [ox, oy], .. } = canvas(fx, &RenderOpts::default(), m.fps);
        let x = if fw <= cwf { ((cwf - fw) / 2.0).floor() + ox } else { js::round(cwf / 2.0 + ox - fw / 2.0) };
        let y = if fh <= chf { ((chf - fh) / 2.0).floor() + oy } else { chf - js::min(fh - oy, js::round(chf * 0.16)) };
        let kind = flags.str("bg").unwrap_or(m.bg).to_string();
        let bg = backdrop(&kind, cw, ch, y);
        if fx.act.is_some() {
            // an act stands on the floor near the bottom of its cell, with the whole performance in view if it fits
            let b = act_bounds(fx, &RenderOpts::default());
            let bw = b[2] - b[0];
            place = (if bw <= cwf { ((cwf - bw) / 2.0).floor() - b[0] } else { js::round(cwf / 2.0 + (-b[0] - bw / 2.0)) }, chf - 16.0);
        }
        let acted = fx.act.is_some();
        let (xx, yy) = if acted { place } else { (x, y) };
        cells.push(Cell {
            fx,
            acted,
            frame: create_frame(cw, ch, 0, 0),
            x: xx,
            y: yy,
            bg: if acted { backdrop(&kind, cw, ch, yy) } else { bg },
            cx: gapu + (i % colsu) * (cw + gapu),
            cy: gapu + (i / colsu) * (ch + gapu),
            delay: if m.loop_ { 0.0 } else { rand(&[i as f64, 7.0]) * stagger },
            inst: None,
            act: None,
            ended: 0.0,
            born: 0.0,
        });
    }
    let n = js::round(seconds * fps);
    let png = out_file.ends_with(".png");
    let shot = (n * 0.45).floor();
    let mut frames: Vec<Vec<u8>> = Vec::new();
    let mut buf = vec![0u8; cw * ch * 4];
    let mut f = 0.0;
    while f < n {
        let t = f / fps;
        let mut out = vec![0u8; w * h * 4];
        for px in out.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[0, 0, 0, 255]);
        }
        for c in cells.iter_mut() {
            let local = t - c.delay;
            if c.acted {
                if c.act.as_ref().is_none_or(|a| a.done() && t - c.ended > rest) {
                    let mut o = Opts::new();
                    o.set("x", c.x).set("y", c.y);
                    c.act = Some(create_act(c.fx, &o));
                    c.ended = f64::INFINITY;
                }
                clear_frame(&mut c.frame);
                let act = c.act.as_mut().unwrap();
                if local >= 0.0 {
                    act.draw(&mut c.frame, ActDraw::default());
                    act.update(1.0 / fps);
                    if act.done() && c.ended == f64::INFINITY {
                        c.ended = t;
                    }
                }
                composite(&c.frame, &mut buf, Bg::Buf(&c.bg), 1.0);
                let [sx, sy] = if local >= 0.0 { act.shake() } else { [0.0, 0.0] };
                for yy in 0..ch {
                    let from = js::max(0.0, js::min(ch as f64 - 1.0, yy as f64 - sy)) as usize;
                    for xx in 0..cw {
                        let a = (from * cw + js::max(0.0, js::min(cw as f64 - 1.0, xx as f64 - sx)) as usize) * 4;
                        let d = ((c.cy + yy) * w + c.cx + xx) * 4;
                        out[d..d + 3].copy_from_slice(&buf[a..a + 3]);
                    }
                }
                continue;
            }
            let m = &c.fx.meta;
            if c.inst.is_none() || (!m.loop_ && local - c.born > m.duration + rest) {
                let mut o = Opts::new();
                o.set("x", c.x).set("y", c.y);
                c.inst = Some(create_fx(c.fx, &o));
                c.born = js::max(0.0, local);
            }
            clear_frame(&mut c.frame);
            if local >= 0.0 {
                let inst = c.inst.as_mut().unwrap();
                let tt = local - c.born;
                while inst.t() < tt - 1e-6 {
                    inst.update(1.0 / fps);
                }
                inst.draw(&mut c.frame, Some(Pass::Back));
                if m.actor != 0 {
                    let at = if m.loop_ { inst.t() % m.duration } else { js::min(inst.t(), m.duration) };
                    let alpha = actor_alpha_of(c.fx, at, &inst.options);
                    let actor = inst.options.actor.clone().unwrap_or_else(|| stock_actor(1));
                    let mut p = painter_for(&mut c.frame);
                    p.place(c.x, c.y, false, 0.0);
                    draw_actor(&mut p, &actor, alpha);
                }
                inst.draw(&mut c.frame, Some(Pass::Front));
            }
            composite(&c.frame, &mut buf, Bg::Buf(&c.bg), 1.0);
            for yy in 0..ch {
                let d = ((c.cy + yy) * w + c.cx) * 4;
                out[d..d + cw * 4].copy_from_slice(&buf[yy * cw * 4..(yy + 1) * cw * 4]);
            }
        }
        if png {
            if f == shot {
                frames.push(out);
                break;
            }
        } else {
            frames.push(out);
        }
        f += 1.0;
    }
    let scale = flags.num_or("scale", js::max(1.0, (1280.0 / ww).floor()));
    if png {
        let frame = frames.pop().unwrap_or_else(|| panic!("TypeError: Cannot read properties of undefined (reading 'color')"));
        save(&out_file, &encode_png(w, h, &frame));
    } else {
        let list: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
        write_video(&out_file, w, h, fps, &list, size(scale), 1.0).unwrap_or_else(|e| panic!("Error: {e}"));
    }
    println!(
        "{} effects, {}x{} art px x{}, {}s -> {out_file}",
        cells.len(),
        js::num_to_string(ww),
        js::num_to_string(hh),
        js::num_to_string(scale),
        js::num_to_string(seconds)
    );
    0
}
