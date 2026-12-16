mod common;

use common::*;
use pixelfx_studio::fitbox::box_rect;
use pixelfx_studio::protocol::{Plane, RunnerError};
use pixelfx_studio::supervisor::{Outcome, SupEvent, Supervisor};
use serde_json::json;
use std::time::Duration;

const READY: Duration = Duration::from_secs(20);

fn start(name: &str, timeout: Duration) -> (Supervisor, pixelfx_studio::preview::Preview) {
    let (b, exe) = build(&fixture(name));
    let mut sup = Supervisor::spawn(&exe, timeout).unwrap();
    sup.wait_ready(READY).expect("ready");
    (sup, b.preview)
}

fn done(o: Outcome) -> (pixelfx_studio::protocol::Done, Vec<pixelfx_studio::protocol::PlaneFrame>) {
    match o {
        Outcome::Done { done, planes } => (done, planes),
        other => panic!("expected a finished render, got {other:?}"),
    }
}

#[test]
fn a_draw_only_effect_renders_all_frames_and_reports_its_meta() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_draw", Duration::from_secs(30));
    let ready = sup.ready().unwrap().clone();
    assert_eq!((ready.name.as_str(), ready.frames, ready.sim), ("Fixture draw", 6, false));
    assert_eq!((ready.size, ready.fps, ready.loop_), ([32.0, 24.0], 10.0, false));
    let (d, planes) = done(sup.render_blocking(request(1, &[], &[Plane::Composite, Plane::Base, Plane::Light])).unwrap());
    assert_eq!((d.frames, d.superseded, d.layers.clone()), (6, false, vec!["base".to_string(), "light".to_string()]));
    assert_eq!(planes.len(), 6 * 3);
    assert!(planes.iter().all(|p| (p.w, p.h, p.rgba.len()) == (32, 24, 32 * 24 * 4)));
    assert_eq!(planes.iter().filter(|p| p.plane == Plane::Base).map(|p| p.frame).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    // the disc grows with t
    let n: Vec<usize> = planes.iter().filter(|p| p.plane == Plane::Base).map(|p| lit(p).len()).collect();
    assert!(n.windows(2).all(|w| w[0] < w[1]), "{n:?}");
}

#[test]
fn a_layer_empty_in_a_frame_comes_back_as_a_transparent_plane() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_layers", Duration::from_secs(30));
    let (d, planes) = done(sup.render_blocking(request(1, &[], &[Plane::Base, Plane::Light])).unwrap());
    assert_eq!(d.layers, ["base", "light"]);
    assert_eq!(planes.len(), 6 * 2);
    let light: Vec<bool> = (0..6).map(|f| {
        let p = planes.iter().find(|p| p.plane == Plane::Light && p.frame == f).expect("a light plane in every frame");
        assert_eq!(p.rgba.len(), 32 * 24 * 4);
        !lit(p).is_empty()
    }).collect();
    assert!(light[0] && !light[5], "{light:?}");
    assert!(planes.iter().filter(|p| p.plane == Plane::Base).all(|p| !lit(p).is_empty()));
}

#[test]
fn a_draw_only_effect_paints_frames_in_the_order_asked() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_draw", Duration::from_secs(30));
    let (_, all) = done(sup.render_blocking(request(1, &[], &[Plane::Base])).unwrap());
    let (_, some) = done(sup.render_blocking(request(2, &[4, 0, 2, 99], &[Plane::Base])).unwrap());
    assert_eq!(some.iter().map(|p| p.frame).collect::<Vec<_>>(), [4, 0, 2]);
    for p in &some {
        assert_eq!(p.rgba, all[p.frame as usize].rgba, "frame {}", p.frame);
    }
}

#[test]
fn a_sim_paints_frames_in_order() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_sim", Duration::from_secs(30));
    assert!(sup.ready().unwrap().sim);
    let (d, planes) = done(sup.render_blocking(request(1, &[], &[Plane::Base])).unwrap());
    assert_eq!(d.frames, 6);
    for p in &planes {
        // two pixels a frame; the sim moved it in order, whatever the playhead asked for
        assert_eq!(lit(p), [(2 * p.frame as usize, 4)], "frame {}", p.frame);
    }
    // a draw-first order still goes through the frames from the start; the listed ones come back, ascending
    let (_, some) = done(sup.render_blocking(request(2, &[3, 1], &[Plane::Base])).unwrap());
    assert_eq!(some.iter().map(|p| (p.frame, lit(p))).collect::<Vec<_>>(), [(1, vec![(2, 4)]), (3, vec![(6, 4)])]);
}

#[test]
fn new_options_change_the_next_render_without_a_build() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_draw", Duration::from_secs(30));
    let (_, before) = done(sup.render_blocking(request(1, &[0], &[Plane::Base])).unwrap());
    // a number: a bigger disc
    sup.opts(json!({ "radius": 9.0 })).unwrap();
    let (_, after) = done(sup.render_blocking(request(2, &[0], &[Plane::Base])).unwrap());
    assert!(lit(&after[0]).len() > 4 * lit(&before[0]).len(), "{} vs {}", lit(&after[0]).len(), lit(&before[0]).len());
    // a colour: the disc's "#ff8800" to blue
    sup.opts(json!({ "radius": 9.0, "tint": "#0000ff" })).unwrap();
    let (_, blue) = done(sup.render_blocking(request(3, &[0], &[Plane::Base])).unwrap());
    let px = |p: &pixelfx_studio::protocol::PlaneFrame| {
        let i = (12 * 32 + 16) * 4;
        [p.rgba[i], p.rgba[i + 1], p.rgba[i + 2]]
    };
    assert_ne!(px(&after[0]), px(&blue[0]));
    assert!(px(&blue[0])[2] > px(&blue[0])[0]);
    // the options are whole: leaving a key out is the file's default
    sup.opts(json!({})).unwrap();
    let (_, again) = done(sup.render_blocking(request(4, &[0], &[Plane::Base])).unwrap());
    assert_eq!(again[0].rgba, before[0].rgba);
}

#[test]
fn a_panic_is_an_error_event_and_the_runner_survives() {
    if !have_cargo() {
        return;
    }
    let (mut sup, preview) = start("fx_draw", Duration::from_secs(30));
    sup.opts(json!({ "boom": 1 })).unwrap();
    // t = 0 indexes v[0] of an empty Vec
    let Outcome::Panic(RunnerError { id, message, location }) = sup.render_blocking(request(1, &[], &[Plane::Base])).unwrap() else { panic!("no panic") };
    assert_eq!(id, Some(1));
    assert!(message.contains("index out of bounds"), "{message}");
    let loc = preview.map_location(&location.expect("a location")).expect("maps to the effect");
    let src = std::fs::read_to_string(&loc.path).unwrap();
    assert!(src.lines().nth(loc.line - 1).unwrap().contains("v[i]"), "{loc:?}");
    assert!(sup.log().contains("index out of bounds"));
    // the same process renders on
    sup.opts(json!({ "boom": 0 })).unwrap();
    let (d, planes) = done(sup.render_blocking(request(2, &[], &[Plane::Base])).unwrap());
    assert_eq!((d.frames, planes.len()), (6, 6));
}

#[test]
fn a_looping_effect_is_killed_at_the_deadline_and_the_next_render_works() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_draw", Duration::from_millis(1500));
    sup.opts(json!({ "spin": 1 })).unwrap();
    let t = std::time::Instant::now();
    assert!(matches!(sup.render_blocking(request(1, &[], &[Plane::Base])).unwrap(), Outcome::TimedOut));
    assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
    assert!(!sup.is_running());
    // the next change starts a fresh runner from the same executable; the old options are replayed, then replaced
    sup.opts(json!({ "spin": 0 })).unwrap();
    let (d, planes) = done(sup.render_blocking(request(2, &[], &[Plane::Base])).unwrap());
    assert_eq!((d.frames, planes.len()), (6, 6));
}

#[test]
fn a_newer_render_supersedes_a_running_one() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_draw", Duration::from_secs(60));
    sup.opts(json!({ "sleep": 150 })).unwrap();
    sup.render(request(1, &[], &[Plane::Base])).unwrap();
    // wait for the first frame of render 1, then send render 2 for one frame
    loop {
        match sup.poll(Duration::from_secs(20)) {
            Some(SupEvent::Plane(p)) if p.id == 1 => break,
            Some(_) => {}
            None => panic!("no frame"),
        }
    }
    sup.render(request(2, &[0], &[Plane::Base])).unwrap();
    let (mut frames1, mut done1, mut done2) = (1, None, None);
    while done2.is_none() {
        match sup.poll(Duration::from_secs(20)).expect("event") {
            SupEvent::Plane(p) if p.id == 1 => frames1 += 1,
            SupEvent::Done(d) if d.id == 1 => done1 = Some(d),
            SupEvent::Done(d) if d.id == 2 => done2 = Some(d),
            _ => {}
        }
    }
    let d1 = done1.expect("render 1 ended before render 2");
    assert!(d1.superseded && frames1 < 6, "{d1:?} {frames1}");
    assert!(!done2.unwrap().superseded);
}

/// The pixels of a plane inside the canvas of a render with `margin` px round it.
fn inside(p: &pixelfx_studio::protocol::PlaneFrame, margin: usize) -> Vec<u8> {
    let (w, h) = (p.w as usize, p.h as usize);
    (margin..h - margin).flat_map(|y| p.rgba[(y * w + margin) * 4..(y * w + w - margin) * 4].to_vec()).collect()
}

#[test]
fn a_reach_effect_reports_its_canvas_and_the_box_of_its_fit_is_the_canvas() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_reach", Duration::from_secs(30));
    for (opts, reach) in [(json!({}), [10.0; 4]), (json!({ "radius": 20.0 }), [20.0; 4])] {
        sup.opts(opts).unwrap();
        let (d, planes) = done(sup.render_blocking(request(1, &[], &[Plane::Base])).unwrap());
        // the reach is that of the options of this render, before the fit; the fit is the effect's own
        assert_eq!((d.reach, d.fit), (Some(reach), Some([1.2, 1.0])));
        let (w, h) = (planes[0].w as usize, planes[0].h as usize);
        let b = box_rect(reach, [1.2, 1.0], d.origin, 0);
        assert_eq!((b.x, b.y, b.w as usize, b.h as usize), (0, 0, w, h), "the box of the built fit is the canvas");
        // and a larger fit grows it around the same origin without moving the origin
        let big = box_rect(reach, [2.0, 1.0], d.origin, 0);
        assert!(big.x < 0 && big.w as usize > w && big.h as usize == h);
    }
}

#[test]
fn the_box_a_render_reports_holds_every_pixel_drawn_and_a_fixed_canvas_has_no_reach() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_reach", Duration::from_secs(30));
    let (d, planes) = done(sup.render_blocking(request(1, &[], &[Plane::Base])).unwrap());
    let [x, y, w, h] = d.drawn.expect("something was drawn");
    let (xs, ys): (Vec<usize>, Vec<usize>) = planes.iter().flat_map(lit).unzip();
    assert_eq!((x as usize, y as usize), (*xs.iter().min().unwrap(), *ys.iter().min().unwrap()));
    assert_eq!(((x + w) as usize - 1, (y + h) as usize - 1), (*xs.iter().max().unwrap(), *ys.iter().max().unwrap()), "the box is as tight as the pixels");
    // a satellite far out of the canvas is cut off by it, and lands in the margin of a render that has one
    sup.opts(json!({ "wide": 30.0 })).unwrap();
    let mut req = request(2, &[], &[Plane::Base]);
    req.margin = 40;
    let (d, planes) = done(sup.render_blocking(req).unwrap());
    let [x, _, w, _] = d.drawn.unwrap();
    assert_eq!((planes[0].w, planes[0].h), (40 + 80, 36 + 80));
    assert!(x + w > 40 + 40, "drawn passes the right of the canvas: {:?}", d.drawn);

    let (mut sup, _) = start("fx_draw", Duration::from_secs(30));
    let (d, _) = done(sup.render_blocking(request(1, &[], &[Plane::Base])).unwrap());
    assert_eq!((d.reach, d.fit, d.origin), (None, None, [16.0, 12.0]));
}

#[test]
fn a_render_with_a_margin_is_the_same_canvas_with_room_round_it() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_reach", Duration::from_secs(30));
    let planes = [Plane::Base, Plane::Light, Plane::Composite];
    let (_, plain) = done(sup.render_blocking(request(1, &[], &planes)).unwrap());
    let mut req = request(2, &[], &planes);
    req.margin = 7;
    let (d, with) = done(sup.render_blocking(req).unwrap());
    assert_eq!(with.len(), plain.len());
    for (a, b) in plain.iter().zip(&with) {
        assert_eq!((a.frame, a.plane), (b.frame, b.plane));
        assert_eq!((b.w, b.h), (a.w + 14, a.h + 14));
        assert_eq!(inside(b, 7), a.rgba, "frame {} {}: the canvas is what it was without the margin", a.frame, a.plane.name());
    }
    // the drawing is placed with the margin included
    let [x, y, _, _] = d.drawn.unwrap();
    assert!(x >= 7 && y >= 7, "{:?}", d.drawn);

    // the backdrop's ground stays at the effect's origin: the floor's first row is there, in a column nothing reaches
    let mut req = request(3, &[0], &[Plane::Composite]);
    req.bg = "ground".into();
    req.margin = 7;
    let (d, p) = done(sup.render_blocking(req).unwrap());
    let w = p[0].w as usize;
    let at = |y: usize| &p[0].rgba[(y * w) * 4..(y * w) * 4 + 4];
    let ground = 7 + d.origin[1] as usize;
    assert_eq!(at(ground), [0x4a, 0x42, 0x63, 0xff], "the floor's edge");
    assert_eq!(at(ground - 1), [0x15, 0x13, 0x1d, 0xff], "sky above it");
}

#[test]
fn a_glow_blooms_in_the_composite_and_its_emission_plane_and_off_removes_both() {
    if !have_cargo() {
        return;
    }
    let (mut sup, _) = start("fx_glow", Duration::from_secs(30));
    let planes = [Plane::Composite, Plane::EmitBase];
    let (d, on) = done(sup.render_blocking(request(1, &[0], &planes)).unwrap());
    assert_eq!(d.layers, ["base"]);
    sup.opts(json!({ "ember_glow": 0.0 })).unwrap();
    let (_, off) = done(sup.render_blocking(request(2, &[0], &planes)).unwrap());
    let of = |v: &[pixelfx_studio::protocol::PlaneFrame], p| v.iter().find(|f| f.plane == p).unwrap().rgba.clone();
    // the disc is the same; what glow adds is the light around it, which the composite shows and the emission plane greys
    let (lit_on, lit_off) = (lit(&pixelfx_plane(&on, Plane::Composite)), lit(&pixelfx_plane(&off, Plane::Composite)));
    assert!(lit_on.len() > lit_off.len() + 20, "bloom widens the lit area: {} vs {}", lit_on.len(), lit_off.len());
    let strength = |e: &[u8]| e.iter().step_by(4).map(|&b| u32::from(b)).sum::<u32>();
    assert!(strength(&of(&on, Plane::EmitBase)) > 0);
    assert_eq!(strength(&of(&off, Plane::EmitBase)), 0);
}

fn pixelfx_plane(v: &[pixelfx_studio::protocol::PlaneFrame], p: Plane) -> pixelfx_studio::protocol::PlaneFrame {
    v.iter().find(|f| f.plane == p).unwrap().clone()
}
